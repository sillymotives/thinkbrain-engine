//! Athenaeum stage 2 (experimental): bounded, indexed retrieval of relation neighbours for
//! `observe()`. Built once per `Session` from immutable world data. It changes how candidates are
//! FOUND, never which candidates exist, their order, or what the observation budget is charged
//! (see `Session::indexed_candidates`).

use crate::model::{
    CompiledWorld, DirectEntityRef, EntityRefExpr, ParamScope, PredExpr, RelDef, ViewSectionDef,
};
use crate::state::RelStore;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default)]
pub(crate) struct ObserveIndex {
    /// Entity ids of each kind in the same ascending order a filtered entity-map walk yields.
    pub(crate) kind_ids: BTreeMap<String, Vec<String>>,
    /// Auxiliary pair sets, only for immutable relations an observation can anchor on:
    /// non-symmetric -> `(to, from)`; symmetric -> both `(a, b)` and `(b, a)`.
    aux: BTreeMap<String, BTreeSet<(String, String)>>,
    /// EXPERIMENT ONLY (feature `athenaeum-instrument`): charge observe budget by work done rather
    /// than as if every candidate had been scanned. Off by default; changes budget behaviour.
    pub(crate) work_based_charge: bool,
}

pub(crate) fn mentions_self(e: &EntityRefExpr) -> bool {
    match e {
        EntityRefExpr::Param(p) => p == "self",
        EntityRefExpr::RelTarget { of, .. } => {
            matches!(of.as_ref(), DirectEntityRef::Param(p) if p == "self")
        }
        EntityRefExpr::Literal(_) => false,
    }
}

/// `rel_has(from=$self, to=X)` or `rel_has(from=X, to=$self)` with X independent of `$self`.
/// Returns `(rel, anchor X, candidate_is_from)`.
pub(crate) fn entity_filter_shape(filter: &PredExpr) -> Option<(&str, &EntityRefExpr, bool)> {
    let PredExpr::RelHas { rel, from, to } = filter else {
        return None;
    };
    let is_self = |e: &EntityRefExpr| matches!(e, EntityRefExpr::Param(p) if p == "self");
    if is_self(from) && !mentions_self(to) {
        Some((rel.as_str(), to, true))
    } else if is_self(to) && !mentions_self(from) {
        Some((rel.as_str(), from, false))
    } else {
        None
    }
}

/// Only a TOP-LEVEL single `rel_to` / `rel_from` scope is served by the index; relations that appear
/// only inside `and` scopes are scanned, so they must not pay for an index they never read.
fn want_scope(sc: &ParamScope, out: &mut Vec<(String, bool)>) {
    match sc {
        ParamScope::RelTo { rel, .. } => out.push((rel.clone(), true)),
        ParamScope::RelFrom { rel, .. } => out.push((rel.clone(), false)),
        ParamScope::And(_) | ParamScope::PropEq { .. } => {}
    }
}

impl ObserveIndex {
    pub(crate) fn build(world: &CompiledWorld, immutable: &RelStore) -> Self {
        let mut kind_ids: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (eid, edef) in &world.data.entities {
            kind_ids
                .entry(edef.kind.clone())
                .or_default()
                .push(eid.clone());
        }
        // (relation, candidate_is_from)
        let mut want: Vec<(String, bool)> = Vec::new();
        for a in &world.data.actions {
            a.param_scopes
                .values()
                .for_each(|sc| want_scope(sc, &mut want));
        }
        for v in &world.data.views {
            for sec in &v.sections {
                if let ViewSectionDef::EntityList { filter, .. } = sec
                    && let Some((rel, _, cand_is_from)) = entity_filter_shape(filter)
                {
                    want.push((rel.to_owned(), cand_is_from));
                }
            }
        }
        let mut aux = BTreeMap::new();
        for (rel, cand_is_from) in want {
            let Some(def) = world.data.relations.get(&rel) else {
                continue;
            };
            if def.mutable || aux.contains_key(&rel) {
                continue;
            }
            let Some(edges) = immutable.edges.get(&rel) else {
                continue;
            };
            if def.symmetric {
                let both: BTreeSet<(String, String)> = edges
                    .iter()
                    .flat_map(|(a, b)| [(a.clone(), b.clone()), (b.clone(), a.clone())])
                    .collect();
                aux.insert(rel, both);
            } else if cand_is_from {
                aux.insert(
                    rel,
                    edges.iter().map(|(f, t)| (t.clone(), f.clone())).collect(),
                );
            }
        }
        Self {
            kind_ids,
            aux,
            work_based_charge: false,
        }
    }

    /// Entities `c` such that `rel(c, anchor)` (candidate_is_from) or `rel(anchor, c)`, ascending,
    /// as a LAZY iterator: nothing is collected, so a caller that stops early (for example on a
    /// budget error) never pays for the rest. `None` if the needed auxiliary set was not built
    /// (caller falls back to a full scan).
    pub(crate) fn neighbours<'a>(
        &'a self,
        immutable: &'a RelStore,
        def: &RelDef,
        anchor: &str,
        candidate_is_from: bool,
    ) -> Option<impl Iterator<Item = &'a String> + 'a> {
        let set = if def.symmetric || candidate_is_from {
            self.aux.get(&def.name)?
        } else {
            immutable.edges.get(&def.name)?
        };
        let anchor = anchor.to_owned();
        Some(
            set.range((anchor.clone(), String::new())..)
                .take_while(move |(a, _)| *a == anchor)
                .map(|(_, b)| b),
        )
    }
}
