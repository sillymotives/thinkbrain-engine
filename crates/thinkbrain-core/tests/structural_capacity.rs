//! Structural admission boundary probes; no change to execution or persistence budgets.
use serde_json::{Value as J, json};
use std::collections::{BTreeMap, BTreeSet};
use thinkbrain_core::{
    AdmissionLimits, CompiledWorld, DiagnosticCode, Event, Limits, Session, StepOutcome,
    compile_world_bytes_with_limits,
};

#[derive(Clone, Copy, Debug)]
enum Axis {
    Kinds,
    Properties,
    Entities,
    Relations,
    Actions,
    Triggers,
    Views,
    Endings,
    Blocks,
}

impl Axis {
    fn cap(self, a: AdmissionLimits) -> usize {
        match self {
            Self::Kinds => a.max_kinds,
            Self::Properties => a.max_props_per_kind,
            Self::Entities => a.max_entities,
            Self::Relations => a.max_relations,
            Self::Actions => a.max_actions,
            Self::Triggers => a.max_triggers,
            Self::Views => a.max_views,
            Self::Endings => a.max_endings,
            Self::Blocks => a.max_blocks,
        }
    }

    fn set(self, a: &mut AdmissionLimits, n: usize) {
        match self {
            Self::Kinds => a.max_kinds = n,
            Self::Properties => a.max_props_per_kind = n,
            Self::Entities => a.max_entities = n,
            Self::Relations => a.max_relations = n,
            Self::Actions => a.max_actions = n,
            Self::Triggers => a.max_triggers = n,
            Self::Views => a.max_views = n,
            Self::Endings => a.max_endings = n,
            Self::Blocks => a.max_blocks = n,
        }
    }

    fn path(self) -> &'static str {
        match self {
            Self::Kinds => "$.kinds",
            Self::Properties => "$.kinds.Thing.properties",
            Self::Entities => "$.entities",
            Self::Relations => "$.relations",
            Self::Actions => "$.actions",
            Self::Triggers => "$.triggers",
            Self::Views => "$.views",
            Self::Endings => "$.endings",
            Self::Blocks => "$.blocks",
        }
    }
}

fn id(prefix: &str, i: usize) -> String {
    format!("{prefix}{i:04}")
}

fn action(name: &str, effects: J, discover: bool) -> J {
    let discovery = if discover { "true" } else { "false" };
    json!({
        "id": name,
        "label": name,
        "allow_when": {"op": "true"},
        "discover_when": {"op": discovery},
        "rules": [{"effects": effects}]
    })
}

fn boundary_world(axis: Axis, n: usize) -> (Vec<u8>, String) {
    let mut w = json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "capacity_probe",
        "kinds": {"Thing": {"properties": {"p0000": {"type": "bool", "default": false}}}},
        "entities": [{"id": "e0000", "kind": "Thing"}],
        "relations": {},
        "initial_relations": [],
        "actions": [],
        "blocks": {},
        "triggers": [],
        "views": [],
        "endings": []
    });
    let mut entity = "e0000".to_owned();
    let mut prop = "p0000".to_owned();
    let mut action_id = "go".to_owned();
    let mut extra = Vec::new();
    match axis {
        Axis::Kinds => {
            for i in 1..n {
                w["kinds"][id("Kind", i)] = json!({});
            }
        }
        Axis::Properties => {
            for i in 1..n {
                w["kinds"]["Thing"]["properties"][id("p", i)] =
                    json!({"type": "bool", "default": false});
            }
            prop = id("p", n - 1);
        }
        Axis::Entities => {
            for i in 1..n {
                w["entities"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"id": id("e", i), "kind": "Thing"}));
            }
            entity = id("e", n - 1);
        }
        Axis::Relations => {
            for i in 0..n {
                w["relations"][id("r", i)] = json!({
                    "from_kinds": ["Thing"],
                    "to_kinds": ["Thing"],
                    "cardinality": "many_to_one",
                    "mutable": false
                });
            }
        }
        Axis::Actions => {
            for i in 1..n {
                let name = id("a", i);
                w["actions"].as_array_mut().unwrap().push(action(
                    &name,
                    json!([{"op": "set_prop", "entity": "e0000", "prop": "p0000", "value": true}]),
                    false,
                ));
            }
            action_id = id("a", n - 1);
        }
        Axis::Triggers => {
            for i in 0..n {
                w["triggers"].as_array_mut().unwrap().push(json!({
                    "id": id("t", i),
                    "activation": "becomes_true",
                    "when": {"op": "false"},
                    "effects": [{"op": "emit", "text": "Never"}]
                }));
            }
        }
        Axis::Views => {
            for i in 0..n {
                w["views"].as_array_mut().unwrap().push(json!({
                    "id": id("v", i),
                    "title": "View",
                    "sections": [{"kind": "text", "text": "Entry"}]
                }));
            }
        }
        Axis::Endings => {
            for i in 0..n {
                w["endings"].as_array_mut().unwrap().push(json!({
                    "id": id("z", i),
                    "when": {"op": "false"},
                    "text": "Never"
                }));
            }
        }
        Axis::Blocks => {
            for i in 0..n {
                w["blocks"][id("b", i)] = json!({
                    "params": {},
                    "effects": [{"op": "emit", "text": "Shared passage"}]
                });
            }
            extra.push(json!({"op": "call", "block": id("b", n - 1), "args": {}}));
        }
    }
    let mut effects = vec![json!({
        "op": "set_prop", "entity": entity, "prop": prop, "value": true
    })];
    effects.extend(extra);
    w["actions"]
        .as_array_mut()
        .unwrap()
        .insert(0, action("go", json!(effects), true));
    (serde_json::to_vec(&w).unwrap(), action_id)
}

fn event(name: &str) -> Event {
    Event::PlayerAction {
        action_id: name.to_owned(),
        bindings: BTreeMap::new(),
    }
}

fn limits(axis: Axis, n: usize) -> Limits {
    let mut admission = AdmissionLimits::workshop_experimental();
    axis.set(&mut admission, n);
    Limits::from_parts(Limits::conservative().execution_profile(), admission)
}

fn admitted(raw: &[u8], l: Limits) -> CompiledWorld {
    compile_world_bytes_with_limits(raw, l).unwrap()
}

fn check_parity(raw: &[u8], a: Limits, b: Limits, action_id: &str) {
    assert_eq!(a.execution_profile(), b.execution_profile());
    let wa = admitted(raw, a);
    let wb = admitted(raw, b);
    assert_eq!(wa.world_digest(), wb.world_digest());
    assert_eq!(wa.execution_profile_id(), wb.execution_profile_id());
    let mut left = Session::new(wa, 42);
    let mut right = Session::new(wb, 42);
    assert_eq!(left.observe().unwrap(), right.observe().unwrap());
    for _ in 0..2 {
        let outcome = left.step(event(action_id));
        assert!(matches!(outcome, StepOutcome::Committed { .. }));
        assert_eq!(outcome, right.step(event(action_id)));
        assert_eq!(left.observe().unwrap(), right.observe().unwrap());
        let snapshot = left.export_snapshot_json().unwrap();
        assert_eq!(snapshot, right.export_snapshot_json().unwrap());
        right.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
        assert_eq!(snapshot, right.export_snapshot_json().unwrap());
        left.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
        let refused = left.step(event("no_such_action"));
        assert!(matches!(refused, StepOutcome::Refused(_)));
        assert_eq!(refused, right.step(event("no_such_action")));
        assert_eq!(snapshot, left.export_snapshot_json().unwrap());
        assert_eq!(snapshot, right.export_snapshot_json().unwrap());
    }
}

#[test]
fn every_structural_cap_is_independently_bracketed() {
    for axis in [
        Axis::Kinds,
        Axis::Properties,
        Axis::Entities,
        Axis::Relations,
        Axis::Actions,
        Axis::Triggers,
        Axis::Views,
        Axis::Endings,
        Axis::Blocks,
    ] {
        let old = axis.cap(AdmissionLimits::conservative());
        let (raw, action_id) = boundary_world(axis, old);
        check_parity(&raw, Limits::default(), limits(axis, old * 2), &action_id);
        for n in [old + 1, old * 2] {
            let (raw, action_id) = boundary_world(axis, n);
            let rejected = compile_world_bytes_with_limits(&raw, limits(axis, n - 1)).unwrap_err();
            assert!(
                rejected
                    .diagnostics
                    .iter()
                    .any(|d| { d.code == DiagnosticCode::LimitExceeded && d.path == axis.path() }),
                "{axis:?}/{n}: {:?}",
                rejected.diagnostics
            );
            check_parity(&raw, limits(axis, n), limits(axis, n + 1), &action_id);
        }
    }
}

// Preserve the cast fixture's schema, action and view, regenerating the graph.
fn cast_world(n: usize) -> Vec<u8> {
    let mut w: J = serde_json::from_str(include_str!(
        "../../../fixtures/athenaeum/athenaeum_cast_20.json"
    ))
    .unwrap();
    let mut entities = vec![json!({"id": "reader", "kind": "Reader"})];
    let fields = [
        "physics",
        "biology",
        "chemistry",
        "maths",
        "earth",
        "history",
    ];
    for i in 0..n {
        let background = format!("Background of {i:04}. ").repeat(24);
        entities.push(json!({
            "id": id("c", i),
            "kind": "Concept",
            "props": {
                "title": format!("Concept {i:04}"),
                "field": fields[i % fields.len()],
                "history": &background[..400]
            }
        }));
    }
    let mut edges = Vec::new();
    for i in 1..n {
        edges.push(json!({
            "rel": "broader", "from": id("c", i), "to": id("c", (i - 1) / 4)
        }));
    }
    let mut seen = BTreeSet::new();
    for i in 0..n {
        for j in [(i * 7 + 3) % n, (i * 13 + 5) % n] {
            if i != j && seen.insert((i.min(j), i.max(j))) {
                edges.push(json!({
                    "rel": "related", "from": id("c", i.min(j)), "to": id("c", i.max(j))
                }));
            }
        }
    }
    edges.push(json!({"rel": "focus", "from": "reader", "to": "c0000"}));
    w["entities"] = json!(entities);
    w["initial_relations"] = json!(edges);
    serde_json::to_vec(&w).unwrap()
}

#[test]
fn cast_world_dense_snapshot_closure_remains_independent_of_entity_admission() {
    // 549 concepts + Reader need 2,095,532 bytes; 550 + Reader need 2,099,123.
    let raw = cast_world(549);
    let w = admitted(&raw, limits(Axis::Entities, 550));
    let mut s = Session::new(w, 42);
    let result = s.step(Event::PlayerAction {
        action_id: "consult".to_owned(),
        bindings: BTreeMap::from([("concept".to_owned(), "c0548".to_owned())]),
    });
    assert!(matches!(result, StepOutcome::Committed { .. }));
    let snapshot = s.export_snapshot_json().unwrap();
    s.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
    assert_eq!(snapshot, s.export_snapshot_json().unwrap());
    assert!(s.observe().is_ok());

    let rejected =
        compile_world_bytes_with_limits(&cast_world(550), limits(Axis::Entities, 551)).unwrap_err();
    assert!(rejected.diagnostics.iter().any(|d| {
        d.code == DiagnosticCode::LimitExceeded
            && d.message.contains("worst-case expanded snapshot size")
    }));
}
