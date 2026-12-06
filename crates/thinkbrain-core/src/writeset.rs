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
            "schema_version": "thinkbrain-core-exp-1",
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
        s.step(act("bump"))
    }

    fn act(id: &str) -> Event {
        let mut b = BTreeMap::new();
        b.insert("c".to_owned(), "c1".to_owned());
        Event::PlayerAction {
            action_id: id.to_owned(),
            bindings: b,
        }
    }

    /// `risky` makes a legal write, draws RNG, emits, and only then writes `z`; the test removes
    /// `z` from the write-set to force the guard. `just_roll` draws once and emits the result.
    fn guard_world() -> serde_json::Value {
        let mut w = world();
        w["kinds"]["C"]["properties"]["z"] = json!({ "type": "int", "default": 0, "min": 0,
            "max": 9, "overflow_policy": "clamp", "underflow_policy": "clamp" });
        w["kinds"]["C"]["properties"]["r"] = json!({ "type": "int", "default": 0, "min": 0,
            "max": 99, "overflow_policy": "clamp", "underflow_policy": "clamp" });
        let acts = w["actions"].as_array_mut().unwrap();
        let mk = |id: &str, effects: serde_json::Value| {
            json!({ "id": id, "category": "t",
            "label": id, "params": { "c": { "kind": "C" } },
            "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
            "rules": [ { "effects": effects } ] })
        };
        acts.push(mk(
            "risky",
            json!([
            { "op": "adjust_int", "entity": "$c", "prop": "n", "delta": 1 },
            { "op": "roll_int", "entity": "$c", "prop": "r", "min": 1, "max": 99 },
            { "op": "emit", "text": "risky emitted" },
            { "op": "adjust_int", "entity": "$c", "prop": "z", "delta": 1 } ]),
        ));
        acts.push(mk(
            "just_roll",
            json!([
            { "op": "roll_int", "entity": "$c", "prop": "r", "min": 1, "max": 99 },
            { "op": "emit", "text": "rolled {$c.r}" } ]),
        ));
        w
    }

    /// Soundness backstop, exercised in release builds too: if the write-set were ever wrong,
    /// the write is refused atomically instead of persisting a slot the snapshot cannot hold.
    /// Strict (GEM-022 M-08): the outcome is `Refused` with the generic player text, the author
    /// diagnostic is `immutable_property_write`, and an EARLIER legal write, the RNG draw and the
    /// emission in the same transaction are all rolled back.
    #[test]
    fn guard_refuses_a_write_outside_the_set_and_leaves_state_untouched() {
        let build = |drop_z: bool| {
            let mut c = compile_world_bytes_with_limits(
                guard_world().to_string().as_bytes(),
                Limits::default(),
            )
            .unwrap();
            assert!(c.writable.allows("C", "z"));
            if drop_z {
                c.writable.by_kind.get_mut("C").unwrap().remove("z");
            }
            Session::new(c, 7)
        };
        let mut broken = build(true);
        let before = broken.export_snapshot_json().unwrap();
        let rep = broken.step_with_diagnostics(act("risky"));
        match &rep.outcome {
            StepOutcome::Refused(r) => {
                assert_eq!(r.code, "action_refused");
                assert_eq!(r.message, "That action could not be completed.");
                assert!(
                    !r.message.contains("immutable"),
                    "player text must be scrubbed"
                );
            }
            other => panic!("a write outside the write-set must be Refused: {other:?}"),
        }
        let diag = rep.diagnostic.expect("author diagnostic present");
        assert_eq!(diag.code, "immutable_property_write");
        assert_eq!(
            broken.export_snapshot_json().unwrap(),
            before,
            "the earlier legal write (n += 1) must be rolled back"
        );
        assert_eq!(
            broken.step_count(),
            0,
            "a refused step does not advance the counter"
        );

        // RNG rollback: the refused step drew a roll before failing. A later roll in the broken
        // session must equal the first roll of an untouched session with the same seed.
        let mut fresh = build(false);
        let roll_of = |s: &mut Session| match s.step(act("just_roll")) {
            StepOutcome::Committed { narrative, .. } => narrative,
            other => panic!("{other:?}"),
        };
        let from_broken = roll_of(&mut broken);
        let from_fresh = roll_of(&mut fresh);
        assert_eq!(
            from_broken, from_fresh,
            "the refused transaction's RNG draw (and its emission) must not leak"
        );
        assert!(
            from_broken.iter().all(|t| t != "risky emitted"),
            "the refused transaction's emission must not leak"
        );
    }

    /// With the write-set intact the same write commits, so the refusal above is the guard, not
    /// the action.
    #[test]
    fn guard_admits_the_write_when_the_set_is_intact() {
        let c = compile_world_bytes_with_limits(world().to_string().as_bytes(), Limits::default())
            .unwrap();
        let mut s = Session::new(c, 1);
        assert!(matches!(bump(&mut s), StepOutcome::Committed { .. }));
    }

    // ---- GEM-022 M-08: every write form, branch shape and target shape is derived and replays ----

    fn int(max: i64) -> serde_json::Value {
        json!({ "type": "int", "default": 0, "min": 0, "max": max,
                "overflow_policy": "clamp", "underflow_policy": "clamp" })
    }

    /// One slot per write form, so the expected write-set is exactly known. `never` is written by
    /// nothing; `dead` only by a rule whose `when` is false; `fm_else` only by a never-taken `else`.
    fn forms_world() -> serde_json::Value {
        let k_props = json!({
            "cp_src": { "type": "int", "default": 3, "min": 0, "max": 9,
                        "overflow_policy": "clamp", "underflow_policy": "clamp" },
            "cp_dst": int(9), "by_src": { "type": "int", "default": 2, "min": 0, "max": 9,
                        "overflow_policy": "clamp", "underflow_policy": "clamp" },
            "by_dst": int(9), "roll": int(9), "cw": int(9), "fm_arm": int(9), "fm_else": int(9),
            "dead": int(9), "never": int(9), "shared": int(9), "only_k": int(9)
        });
        let l_props = json!({ "shared": int(9) });
        let on_k = |op: serde_json::Value| op;
        json!({
            "schema_version": "thinkbrain-core-exp-1", "world_id": "write_forms",
            "kinds": { "K": { "properties": k_props }, "L": { "properties": l_props },
                       "Cursor": {} },
            "relations": {
                // two target kinds: a write through it may land on K or on L
                "pick": { "from_kinds": ["Cursor"], "to_kinds": ["K", "L"],
                          "cardinality": "many_to_one", "mutable": true },
                // symmetric (many_to_many): present so the world carries one; see the test below
                // for why a write THROUGH it cannot compile
                "twin": { "from_kinds": ["K"], "to_kinds": ["K"],
                          "cardinality": "many_to_many", "mutable": true, "symmetric": true }
            },
            "entities": [ { "id": "k1", "kind": "K" }, { "id": "k2", "kind": "K" },
                          { "id": "l1", "kind": "L" }, { "id": "cur", "kind": "Cursor" } ],
            "initial_relations": [ { "rel": "pick", "from": "cur", "to": "l1" },
                                   { "rel": "twin", "from": "k1", "to": "k2" } ],
            "actions": [
              { "id": "go", "category": "t", "label": "go", "params": { "k": { "kind": "K" } },
                "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
                "rules": [
                  { "effects": [
                    on_k(json!({ "op": "copy_prop", "from_entity": "$k", "from_prop": "cp_src",
                                 "to_entity": "$k", "to_prop": "cp_dst" })),
                    { "op": "adjust_int_by_prop", "entity": "$k", "prop": "by_dst",
                      "mode": "add", "by_entity": "$k", "by_prop": "by_src" },
                    { "op": "roll_int", "entity": "$k", "prop": "roll", "min": 1, "max": 5 },
                    { "op": "choose_weighted", "options": [
                        { "weight": 1, "effects": [
                          { "op": "adjust_int", "entity": "$k", "prop": "cw", "delta": 1 } ] } ] },
                    { "op": "first_match",
                      "arms": [ { "when": { "op": "true" }, "effects": [
                          { "op": "adjust_int", "entity": "$k", "prop": "fm_arm", "delta": 1 } ] } ],
                      "else": [
                          { "op": "adjust_int", "entity": "$k", "prop": "fm_else", "delta": 1 } ] }
                  ] },
                  // statically present, dynamically unreachable: must still be writable
                  { "when": { "op": "false" }, "effects": [
                      { "op": "adjust_int", "entity": "$k", "prop": "dead", "delta": 1 } ] }
                ] },
              { "id": "via_pick", "category": "t", "label": "via_pick",
                "params": { "c": { "kind": "Cursor" } },
                "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
                "rules": [ { "effects": [
                  { "op": "set_prop", "entity": { "rel_target": "pick", "of": "$c" },
                    "prop": "shared", "value": 4 } ] } ] },
              { "id": "via_pick_k", "category": "t", "label": "via_pick_k",
                "params": { "c": { "kind": "Cursor" } },
                "allow_when": { "op": "false" }, "discover_when": { "op": "false" },
                "rules": [ { "effects": [
                  { "op": "set_prop", "entity": { "rel_target": "pick", "of": "$c" },
                    "prop": "only_k", "value": 1 } ] } ] }
            ],
            "triggers": [], "views": [], "endings": []
        })
    }

    fn ev(id: &str, param: &str, ent: &str) -> Event {
        Event::PlayerAction {
            action_id: id.to_owned(),
            bindings: BTreeMap::from([(param.to_owned(), ent.to_owned())]),
        }
    }

    #[test]
    fn every_write_form_branch_and_target_shape_is_in_the_derived_set_exactly() {
        let c = compile_world_bytes_with_limits(
            forms_world().to_string().as_bytes(),
            Limits::default(),
        )
        .unwrap();
        let k: std::collections::BTreeSet<String> = [
            "cp_dst", "by_dst", "roll", "cw", "fm_arm", "fm_else", "dead", "shared", "only_k",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        assert_eq!(c.writable.by_kind.get("K"), Some(&k), "K write-set");
        // multi-kind RelTarget: `shared` exists on L too, so L.shared is writable; K-only slots
        // are not (L has no `only_k`), and L has nothing else.
        assert_eq!(
            c.writable.by_kind.get("L"),
            Some(&["shared".to_owned()].into_iter().collect()),
            "L write-set"
        );
        assert!(
            c.writable
                .by_kind
                .get("Cursor")
                .is_none_or(|s| s.is_empty())
        );
        // read-only sources and never-written slots stay out
        for (kind, prop) in [("K", "cp_src"), ("K", "by_src"), ("K", "never")] {
            assert!(
                !c.writable.allows(kind, prop),
                "{kind}.{prop} must be immutable"
            );
        }
    }

    #[test]
    fn every_write_form_replays_deterministically_and_round_trips_a_snapshot() {
        let run = || {
            let c = compile_world_bytes_with_limits(
                forms_world().to_string().as_bytes(),
                Limits::default(),
            )
            .unwrap();
            let mut s = Session::new(c, 11);
            for e in [ev("go", "k", "k1"), ev("via_pick", "c", "cur")] {
                assert!(
                    matches!(s.step(e.clone()), StepOutcome::Committed { .. }),
                    "{e:?} must commit"
                );
            }
            s
        };
        let (a, b) = (run(), run());
        let snap = a.export_snapshot_json().unwrap();
        assert_eq!(
            snap,
            b.export_snapshot_json().unwrap(),
            "same seed, same snapshot"
        );
        // The writes really landed (a no-op world would pass the equality above trivially).
        let v: serde_json::Value = serde_json::from_str(&snap).unwrap();
        let p = &v["props"];
        assert_eq!(p["k1"]["cp_dst"], "3", "copy_prop");
        assert_eq!(p["k1"]["by_dst"], "2", "adjust_int_by_prop");
        assert_eq!(p["k1"]["cw"], "1", "choose_weighted option");
        assert_eq!(p["k1"]["fm_arm"], "1", "first_match arm");
        assert!(p["k1"].get("fm_else").is_none(), "else was not taken");
        assert!(
            p["k1"].get("dead").is_none(),
            "unreachable branch did not run"
        );
        assert!(p["k1"].get("roll").is_some(), "roll_int");
        assert_eq!(
            p["l1"]["shared"], "4",
            "write through a multi-kind rel_target"
        );
        // Restore into a fresh session: canonical-or-reject accepts exactly what we exported.
        let c = compile_world_bytes_with_limits(
            forms_world().to_string().as_bytes(),
            Limits::default(),
        )
        .unwrap();
        let mut t = Session::new(c, 11);
        t.restore_snapshot_bytes(snap.as_bytes()).unwrap();
        assert_eq!(t.export_snapshot_json().unwrap(), snap);
    }

    /// `symmetric` forces many_to_many and `rel_target` needs a one end, so a write through a
    /// symmetric relation is refused at compile time. The write-set's "either end" widening for
    /// symmetric relations is therefore defensive only; this pins that the shape cannot reach it.
    #[test]
    fn a_write_through_a_symmetric_rel_target_is_refused_at_compile_time() {
        let mut w = forms_world();
        w["actions"].as_array_mut().unwrap().push(json!({
            "id": "via_twin", "category": "t", "label": "via_twin",
            "params": { "k": { "kind": "K" } },
            "allow_when": { "op": "true" }, "discover_when": { "op": "true" },
            "rules": [ { "effects": [
                { "op": "set_prop", "entity": { "rel_target": "twin", "of": "$k" },
                  "prop": "shared", "value": 6 } ] } ] }));
        let err = compile_world_bytes_with_limits(w.to_string().as_bytes(), Limits::default())
            .expect_err("symmetric rel_target must not compile");
        let msg = format!("{err:?}");
        assert!(
            msg.contains("rel_target requires one_to_one or many_to_one"),
            "unexpected refusal: {msg}"
        );
    }
}
