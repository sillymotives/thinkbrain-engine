//! Open Horizon: declaration capacity is not runtime or persistence capacity.
use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use thinkbrain_core::{
    AdmissionLimits, DiagnosticCode, Event, Limits, ObserveError, Session, StepOutcome,
    compile_world_bytes, compile_world_bytes_with_limits,
};

fn base() -> J {
    json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "open_horizon",
        "kinds": {
            "Control": {"properties": {"changed": {"type": "bool", "default": false}}},
            "Node": {}
        },
        "entities": [{"id": "control", "kind": "Control"}],
        "relations": {},
        "initial_relations": [],
        "actions": [{
            "id": "go",
            "label": "Go",
            "allow_when": {"op": "true"},
            "discover_when": {"op": "true"},
            "rules": [{"effects": [
                {"op": "set_prop", "entity": "control", "prop": "changed", "value": true}
            ]}]
        }],
        "blocks": {},
        "triggers": [],
        "views": [],
        "endings": []
    })
}

fn event(id: &str) -> Event {
    Event::PlayerAction {
        action_id: id.to_owned(),
        bindings: BTreeMap::new(),
    }
}

fn bytes(w: &J) -> Vec<u8> {
    serde_json::to_vec(w).unwrap()
}

#[test]
fn open_horizon_changes_only_admission_and_preserves_small_world_replay() {
    let old = Limits::workshop_experimental();
    let wide = Limits::workshop_open_horizon();
    let admission = wide.admission();
    assert_eq!(
        admission,
        AdmissionLimits {
            max_kinds: 256,
            max_props_per_kind: 128,
            max_entities: 32_768,
            max_relations: 512,
            max_actions: 2_048,
            max_triggers: 2_048,
            max_views: 256,
            max_endings: 128,
            max_blocks: 4_096,
            ..old.admission()
        }
    );
    assert_eq!(wide.execution_profile(), old.execution_profile());
    assert_eq!(
        wide.execution_profile(),
        Limits::default().execution_profile()
    );
    assert_eq!(old.max_entities, 256);
    assert_eq!(Limits::conservative().max_source_bytes, 256 * 1024);
    let raw = bytes(&base());
    let a = compile_world_bytes(&raw).unwrap();
    let b = compile_world_bytes_with_limits(&raw, wide).unwrap();
    assert_eq!(a.world_digest(), b.world_digest());
    assert_eq!(a.execution_profile_id(), b.execution_profile_id());
    let mut a = Session::new(a, 42);
    let mut b = Session::new(b, 42);
    assert_eq!(a.observe().unwrap(), b.observe().unwrap());
    assert_eq!(a.step(event("go")), b.step(event("go")));
    assert_eq!(a.observe().unwrap(), b.observe().unwrap());
    let snapshot = a.export_snapshot_json().unwrap();
    b.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
    assert_eq!(snapshot, b.export_snapshot_json().unwrap());
}

fn declaration_shape(limits: Limits) {
    let mut w = base();
    let a = limits.admission();

    // Dense history is deliberately absent here: test the count ceilings on a
    // cheap shape, not the maximum Cartesian product of all possible resources.
    for i in 1..a.max_entities {
        w["entities"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id": format!("e{i:05}"), "kind": "Node"}));
    }
    for i in 2..a.max_kinds {
        w["kinds"][format!("Kind{i:03}")] = json!({});
    }
    for i in 1..a.max_props_per_kind {
        w["kinds"]["Control"]["properties"][format!("p{i:03}")] =
            json!({"type": "bool", "default": false});
    }
    for i in 0..a.max_relations {
        w["relations"][format!("r{i:03}")] = json!({
            "from_kinds": ["Node"],
            "to_kinds": ["Node"],
            "cardinality": "many_to_one",
            "mutable": false
        });
    }
    for i in 0..a.max_blocks {
        w["blocks"][format!("b{i:04}")] = json!({
            "params": {},
            "effects": [{"op": "emit", "text": "A shared passage."}]
        });
    }
    for i in 1..a.max_actions {
        w["actions"].as_array_mut().unwrap().push(json!({
            "id": format!("a{i:04}"),
            "label": "Read",
            "discover_when": {"op": "false"},
            "allow_when": {"op": "true"},
            "rules": [{"effects": [
                {"op": "call", "block": format!("b{:04}", a.max_blocks - 1), "args": {}}
            ]}]
        }));
    }
    for i in 0..a.max_views {
        w["views"].as_array_mut().unwrap().push(json!({
            "id": format!("v{i:03}"),
            "title": "Entry",
            "sections": [{"kind": "text", "text": "A note."}]
        }));
    }
    for i in 0..a.max_endings {
        w["endings"].as_array_mut().unwrap().push(json!({
            "id": format!("z{i:03}"),
            "when": {"op": "false"},
            "text": "Never reached."
        }));
    }

    let raw = bytes(&w);
    assert!(raw.len() <= a.max_source_bytes);
    assert!(compile_world_bytes_with_limits(&raw, Limits::conservative()).is_err());
    let world = compile_world_bytes_with_limits(&raw, limits.clone()).unwrap();
    assert_eq!(world.entity_count(), a.max_entities);
    assert_eq!(world.kind_count(), a.max_kinds);
    assert_eq!(world.relation_count(), a.max_relations);
    assert_eq!(world.action_count(), a.max_actions);
    assert_eq!(world.view_count(), a.max_views);
    assert_eq!(world.ending_count(), a.max_endings);
    let mut s = Session::new(world, 42);
    assert!(s.observe().is_ok());
    let result = s.step(event(&format!("a{:04}", a.max_actions - 1)));
    match result {
        StepOutcome::Committed { narrative, .. } => {
            assert_eq!(narrative, vec!["A shared passage.".to_owned()]);
        }
        other => panic!("expected last declared action to execute: {other:?}"),
    }
    let save = s.export_snapshot_json().unwrap();
    assert!(save.len() <= Limits::default().max_snapshot_bytes);
    s.restore_snapshot_bytes(save.as_bytes()).unwrap();
    assert_eq!(save, s.export_snapshot_json().unwrap());

    // A count above the explicit envelope must still refuse, not silently truncate.
    w["entities"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": "excess", "kind": "Node"}));
    let failure = compile_world_bytes_with_limits(&bytes(&w), limits).unwrap_err();
    assert!(
        failure
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::LimitExceeded && d.path == "$.entities")
    );
}

#[test]
fn explicit_expanded_declaration_shape_at_ceilings() {
    declaration_shape(Limits::expanded());
}

#[test]
fn explicit_full_horizon_declaration_shape_at_ceilings() {
    declaration_shape(Limits::workshop_open_horizon());
}

#[test]
fn admitted_trigger_population_can_exhaust_execution_budget_atomically() {
    let mut w = base();
    for i in 0..AdmissionLimits::workshop_open_horizon().max_triggers {
        w["triggers"].as_array_mut().unwrap().push(json!({
            "id": format!("t{i:04}"),
            "activation": "becomes_true",
            "when": {"op": "false"},
            "effects": [{"op": "emit", "text": "Never reached."}]
        }));
    }
    let world =
        compile_world_bytes_with_limits(&bytes(&w), Limits::workshop_open_horizon()).unwrap();
    assert_eq!(world.trigger_count(), 2_048);
    let mut s = Session::new(world, 42);
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("go")),
        StepOutcome::BudgetExceeded { .. }
    ));
    assert_eq!(before, s.export_snapshot_json().unwrap());
}

#[test]
fn admitted_views_can_exhaust_observation_budget_without_changing_state() {
    let mut w = base();
    for i in 0..AdmissionLimits::workshop_open_horizon().max_views {
        w["views"].as_array_mut().unwrap().push(json!({
            "id": format!("v{i:03}"),
            "title": "Entry",
            "sections": [{"kind": "text", "text": "x".repeat(256)}]
        }));
    }
    let world =
        compile_world_bytes_with_limits(&bytes(&w), Limits::workshop_open_horizon()).unwrap();
    let s = Session::new(world, 42);
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(s.observe(), Err(ObserveError::BudgetExceeded(_))));
    assert_eq!(before, s.export_snapshot_json().unwrap());
}

#[test]
fn sparse_snapshot_closure_still_rejects_large_writable_history_populations() {
    let mut w = base();
    w["kinds"]["Node"] = json!({
        "properties": {"history": {"type": "text", "max_bytes": 512, "default": ""}}
    });
    for i in 0..1_024 {
        w["entities"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id": format!("e{i:05}"), "kind": "Node"}));
    }
    // The sparse format excludes immutable slots; make history genuinely writable.
    w["actions"].as_array_mut().unwrap().push(json!({
        "id": "write_history",
        "label": "Write history",
        "params": {"node": "Node"},
        "allow_when": {"op": "true"},
        "discover_when": {"op": "false"},
        "rules": [{"effects": [{"op": "set_prop", "entity": "$node", "prop": "history", "value": "x"}]}]
    }));
    let failure =
        compile_world_bytes_with_limits(&bytes(&w), Limits::workshop_open_horizon()).unwrap_err();
    assert!(failure.diagnostics.iter().any(|d| {
        d.code == DiagnosticCode::LimitExceeded
            && d.message.contains("worst-case expanded snapshot size")
    }));
}
