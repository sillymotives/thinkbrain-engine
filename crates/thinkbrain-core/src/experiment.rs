//! Athenaeum stage 2: read-only analysis hooks (feature `athenaeum-instrument`, off by default).
//! Nothing here is used by the engine; it exists to measure what a sparse or derived-immutability
//! representation would save, without changing any format.

use crate::model::{CompiledWorld, Effect, EntityRefExpr};
use crate::session::Session;
use std::collections::{BTreeMap, BTreeSet};

/// Kinds an effect target can have: the literal entity's kind, the parameter's declared kind, or
/// (for `rel_target`) every kind the relation can point to. Conservative, never narrower than truth.
fn target_kinds(
    world: &CompiledWorld,
    params: &BTreeMap<String, String>,
    e: &EntityRefExpr,
) -> Vec<String> {
    match e {
        EntityRefExpr::Literal(id) => world
            .data
            .entities
            .get(id)
            .map(|d| vec![d.kind.clone()])
            .unwrap_or_default(),
        EntityRefExpr::Param(p) => params.get(p).cloned().into_iter().collect::<Vec<_>>(),
        EntityRefExpr::RelTarget { rel, .. } => world
            .data
            .relations
            .get(rel)
            .map(|r| r.to_kinds.iter().cloned().collect::<Vec<_>>())
            .unwrap_or_default(),
    }
}

fn collect(
    world: &CompiledWorld,
    params: &BTreeMap<String, String>,
    effects: &[Effect],
    out: &mut BTreeSet<(String, String)>,
) {
    let mut seen_blocks = BTreeSet::new();
    collect_inner(world, params, effects, out, &mut seen_blocks);
}

fn collect_inner(
    world: &CompiledWorld,
    params: &BTreeMap<String, String>,
    effects: &[Effect],
    out: &mut BTreeSet<(String, String)>,
    seen_blocks: &mut BTreeSet<String>,
) {
    for e in effects {
        let mut add = |e: &EntityRefExpr, prop: &String| {
            for k in target_kinds(world, params, e) {
                out.insert((k, prop.clone()));
            }
        };
        match e {
            Effect::SetProp { entity, prop, .. }
            | Effect::AdjustInt { entity, prop, .. }
            | Effect::AdjustIntByProp { entity, prop, .. }
            | Effect::RollInt { entity, prop, .. } => add(entity, prop),
            Effect::CopyProp {
                to_entity, to_prop, ..
            } => add(to_entity, to_prop),
            Effect::ChooseWeighted { options } => {
                for o in options {
                    collect_inner(world, params, &o.effects, out, seen_blocks);
                }
            }
            Effect::FirstMatch { arms, otherwise } => {
                for a in arms {
                    collect_inner(world, params, &a.effects, out, seen_blocks);
                }
                collect_inner(world, params, otherwise, out, seen_blocks);
            }
            // A block body is walked once, under its own declared parameter kinds. Arguments are
            // kind-checked exactly at the call, so those kinds are what a parameter write can reach.
            Effect::Call { block, .. } => {
                if seen_blocks.insert(block.clone())
                    && let Some(b) = world.data.blocks.get(block)
                {
                    collect_inner(world, &b.params, &b.effects, out, seen_blocks);
                }
            }
            Effect::EmitSelect { .. }
            | Effect::Emit { .. }
            | Effect::EmitCue { .. }
            | Effect::SetRel { .. }
            | Effect::ClearRel { .. }
            | Effect::Reject { .. } => {}
        }
    }
}

impl Session {
    /// EXPERIMENT ONLY. Charge the observe predicate budget by work done through the index rather
    /// than as if every candidate had been scanned. This changes which observations succeed.
    pub fn experimental_set_work_based_observe_charge(&mut self, on: bool) {
        self.index.work_based_charge = on;
    }

    /// `(kind, property)` pairs any action rule or trigger can ever write, derived per kind, so a
    /// writable property on one kind does not mark the same-named property of another kind.
    pub fn experimental_writable_slots(&self) -> BTreeSet<(String, String)> {
        let mut out = BTreeSet::new();
        for a in &self.world.data.actions {
            for r in &a.rules {
                collect(&self.world, &a.params, &r.effects, &mut out);
            }
        }
        let none = BTreeMap::new();
        for t in &self.world.data.triggers {
            collect(&self.world, &none, &t.effects, &mut out);
        }
        out
    }

    /// Writable property names (kind-blind view of the same analysis, kept for comparison).
    pub fn experimental_writable_prop_names(&self) -> BTreeSet<String> {
        self.experimental_writable_slots()
            .into_iter()
            .map(|(_, p)| p)
            .collect()
    }

    /// Number of (entity, property) slots that could ever deviate from the initial world.
    pub fn experimental_possible_deviations(&self) -> usize {
        let w = self.experimental_writable_slots();
        self.world
            .data
            .entities
            .values()
            .map(|e| {
                e.initial_props
                    .keys()
                    .filter(|p| w.contains(&(e.kind.clone(), (*p).clone())))
                    .count()
            })
            .sum()
    }

    /// Number of (entity, property) slots in the dense form.
    pub fn experimental_dense_slots(&self) -> usize {
        self.world
            .data
            .entities
            .values()
            .map(|e| e.initial_props.len())
            .sum()
    }

    /// Number of slots that currently deviate from the initial world (the sparse state's size).
    pub fn experimental_current_deviations(&self) -> usize {
        self.state.props.values().map(|m| m.len()).sum()
    }

    /// Bytes a sparse snapshot (deviating props + mutable relations + counters) would take as
    /// compact JSON. An estimate of size only: no sparse restore path exists.
    pub fn experimental_sparse_snapshot_bytes(&self) -> usize {
        let props: usize = self
            .state
            .props
            .iter()
            .map(|(e, m)| {
                e.len()
                    + 6
                    + m.iter()
                        .map(|(p, v)| p.len() + v.display_text().len() + 8)
                        .sum::<usize>()
            })
            .sum();
        let rels: usize = self
            .state
            .mutable_rels
            .edges
            .iter()
            .map(|(r, s)| r.len() + 6 + s.iter().map(|(a, b)| a.len() + b.len() + 8).sum::<usize>())
            .sum();
        // world_id/digest/profile id/step/rng/ended envelope, same as the dense form.
        400 + props + rels
    }
}
