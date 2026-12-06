//! Palimpsest: compiler-derived conservative write-set (`WriteSet`).
//!
//! Computed once at compile time from the validated `WorldData` alone. It is a superset of every
//! `(kind, property)` slot any action rule or trigger could write in any reachable state: all
//! `first_match` arms and `else`, all `choose_weighted` options and every called block are
//! included regardless of runtime reachability. There is no path-sensitive analysis, so it never
//! under-approximates. It is never serialised and never read from input; the release-build guard
//! in `Tx::write_prop` enforces it on every write.

use crate::model::{Effect, EntityRefExpr, WorldData, WriteSet};
use std::collections::{BTreeMap, BTreeSet};

/// Kinds the target of a write can have. Anything that cannot be resolved precisely widens to
/// every kind (never narrows), so an unexpected shape can only cost precision.
fn target_kinds(
    data: &WorldData,
    params: &BTreeMap<String, String>,
    e: &EntityRefExpr,
) -> Vec<String> {
    let all = || data.kinds.keys().cloned().collect::<Vec<_>>();
    match e {
        EntityRefExpr::Literal(id) => data
            .entities
            .get(id)
            .map(|d| vec![d.kind.clone()])
            .unwrap_or_else(all),
        EntityRefExpr::Param(p) => params.get(p).map(|k| vec![k.clone()]).unwrap_or_else(all),
        // Any kind on either end: covers symmetric relations and direction without having to
        // know how the store orders an edge.
        EntityRefExpr::RelTarget { rel, .. } => match data.relations.get(rel) {
            Some(r) => r
                .from_kinds
                .iter()
                .chain(r.to_kinds.iter())
                .cloned()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            None => all(),
        },
    }
}

/// Derive the write-set. Iterative (explicit stack), each block visited once under its own
/// declared formal kinds; the call graph is already validated acyclic.
pub(crate) fn derive_write_set(data: &WorldData) -> WriteSet {
    let mut ws = WriteSet::default();
    let mut visited: BTreeSet<&str> = BTreeSet::new();
    let none = BTreeMap::new();
    let mut work: Vec<(&BTreeMap<String, String>, &[Effect])> = Vec::new();

    for a in &data.actions {
        for r in &a.rules {
            work.push((&a.params, &r.effects));
        }
    }
    for t in &data.triggers {
        work.push((&none, &t.effects));
    }

    while let Some((params, effects)) = work.pop() {
        for e in effects {
            let mut add = |t: &EntityRefExpr, prop: &String| {
                for k in target_kinds(data, params, t) {
                    // A kind without this property cannot hold the slot, so it is not writable.
                    if data
                        .kinds
                        .get(&k)
                        .is_some_and(|kd| kd.properties.contains_key(prop))
                    {
                        ws.by_kind.entry(k).or_default().insert(prop.clone());
                    }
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
                        work.push((params, &o.effects));
                    }
                }
                Effect::FirstMatch { arms, otherwise } => {
                    for a in arms {
                        work.push((params, &a.effects));
                    }
                    work.push((params, otherwise));
                }
                Effect::Call { block, .. } => {
                    if let Some((name, b)) = data.blocks.get_key_value(block)
                        && visited.insert(name.as_str())
                    {
                        work.push((&b.params, &b.effects));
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
    ws
}

#[cfg(test)]
mod tests {
    use crate::{Event, Limits, Session, StepOutcome, compile_world_bytes_with_limits};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn world() -> serde_json::Value {
        json!({
            "schema_version": "thinkbrain-core-exp-0",
            "world_id": "guard",
            "kinds": { "C": { "properties": {
                "n": { "type": "int", "default": 0, "min": 0, "max": 9,
                       "overflow_policy": "clamp", "underflow_policy": "clamp" } } } },
            "relations": {},
            "entities": [ { "id": "c1", "kind": "C" } ],
            "initial_relations": [],
            "actions": [ { "id": "bump", "category": "t", "label": "Bump",
                "params": { "c": { "kind": "C" } },
                "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
                "rules": [ { "effects": [
                    { "op": "adjust_int", "entity": "$c", "prop": "n", "delta": 1 } ] } ] } ],
            "triggers": [], "views": [], "endings": []
        })
    }

    fn bump(s: &mut Session) -> StepOutcome {
        let mut b = BTreeMap::new();
        b.insert("c".to_owned(), "c1".to_owned());
        s.step(Event::PlayerAction {
            action_id: "bump".to_owned(),
            bindings: b,
        })
    }

    /// Soundness backstop, exercised in release builds too: if the write-set were ever wrong,
    /// the write is refused atomically instead of persisting a slot the snapshot cannot hold.
    #[test]
    fn guard_refuses_a_write_outside_the_set_and_leaves_state_untouched() {
        let mut c = compile_world_bytes_with_limits(
            world().to_string().as_bytes(),
            Limits::default().with_sparse_snapshots(),
        )
        .unwrap();
        assert!(c.writable.as_ref().unwrap().allows("C", "n"));
        c.writable
            .as_mut()
            .unwrap()
            .by_kind
            .get_mut("C")
            .unwrap()
            .clear();
        let mut s = Session::new(c, 1);
        let before = s.export_snapshot_json().unwrap();
        let out = bump(&mut s);
        assert!(
            !matches!(out, StepOutcome::Committed { .. }),
            "a write outside the write-set must not commit: {out:?}"
        );
        assert_eq!(s.export_snapshot_json().unwrap(), before);
    }

    #[test]
    fn guard_is_inert_for_a_dense_session() {
        let c = compile_world_bytes_with_limits(world().to_string().as_bytes(), Limits::default())
            .unwrap();
        assert!(c.writable.is_none());
        let mut s = Session::new(c, 1);
        assert!(matches!(bump(&mut s), StepOutcome::Committed { .. }));
    }
}
