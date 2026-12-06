//! Deep Horizon: opt-in admission and sparse persistence composed on a generated host fixture.
use serde_json::{Value as J, json};
use std::collections::BTreeMap;
use thinkbrain_core::{
    DiagnosticCode, Event, Limits, Session, StepOutcome, compile_world_bytes_with_limits,
};

fn heavy_world(n: usize) -> J {
    let mut properties = serde_json::Map::new();
    for i in 0..12 {
        properties.insert(
            format!("t{i}"),
            json!({"type": "text", "max_bytes": 48, "default": ""}),
        );
    }
    for i in 0..2 {
        properties.insert(
            format!("w{i}"),
            json!({
                "type": "int", "default": 0, "min": 0, "max": 9,
                "overflow_policy": "clamp", "underflow_policy": "clamp"
            }),
        );
    }
    let entities: Vec<J> = (0..n)
        .map(|i| json!({"id": format!("c{i}"), "kind": "Concept"}))
        .collect();
    json!({
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": "deep_horizon",
        "kinds": {"Concept": {"properties": properties}},
        "relations": {},
        "entities": entities,
        "initial_relations": [],
        "actions": [{
            "id": "bump", "label": "Bump", "category": "t",
            "params": {"c": {"kind": "Concept"}},
            "allow_when": {"op": "true"},
            "discover_when": {"op": "false"},
            "rules": [{"effects": [
                {"op": "adjust_int", "entity": "$c", "prop": "w0", "delta": 1},
                {"op": "adjust_int", "entity": "$c", "prop": "w1", "delta": 1}
            ]}]
        }],
        "triggers": [],
        "views": [],
        "endings": []
    })
}

fn bump(id: &str) -> Event {
    Event::PlayerAction {
        action_id: "bump".to_owned(),
        bindings: BTreeMap::from([("c".to_owned(), id.to_owned())]),
    }
}

#[test]
fn sparse_profile_identity_is_independent_of_admission() {
    let raw = serde_json::to_vec(&heavy_world(2)).unwrap();
    let narrow = Limits::default().with_sparse_snapshots();
    let wide = Limits::workshop_open_horizon().with_sparse_snapshots();
    assert_eq!(narrow.execution_profile(), wide.execution_profile());
    let a = compile_world_bytes_with_limits(&raw, narrow).unwrap();
    let b = compile_world_bytes_with_limits(&raw, wide).unwrap();
    let dense = compile_world_bytes_with_limits(&raw, Limits::workshop_open_horizon()).unwrap();
    assert_eq!(a.world_digest(), b.world_digest());
    assert_eq!(a.world_digest(), dense.world_digest());
    assert_eq!(a.execution_profile_id(), b.execution_profile_id());
    assert_ne!(a.execution_profile_id(), dense.execution_profile_id());
    let mut a = Session::new(a, 42);
    let mut b = Session::new(b, 42);
    assert_eq!(a.step(bump("c1")), b.step(bump("c1")));
    assert_eq!(
        a.export_snapshot_json().unwrap(),
        b.export_snapshot_json().unwrap()
    );
}

#[test]
fn fifteen_thousand_heavy_concepts_require_both_opt_ins() {
    let raw = serde_json::to_vec(&heavy_world(15_000)).unwrap();
    let wide = Limits::workshop_open_horizon();
    let sparse = wide.clone().with_sparse_snapshots();
    assert_eq!(sparse.max_snapshot_bytes, 2 * 1024 * 1024);
    assert_eq!(sparse.max_snapshot_nodes, 131_072);
    assert!(
        compile_world_bytes_with_limits(&raw, Limits::default().with_sparse_snapshots()).is_err()
    );
    let dense = compile_world_bytes_with_limits(&raw, wide).unwrap_err();
    assert!(dense.diagnostics.iter().any(|d| {
        d.code == DiagnosticCode::LimitExceeded
            && d.message.contains("worst-case expanded snapshot size")
    }));
    let compiled = compile_world_bytes_with_limits(&raw, sparse).unwrap();
    assert_eq!(compiled.entity_count(), 15_000);
    let mut s = Session::new(compiled.clone(), 42);
    assert!(s.observe().unwrap().affordances.is_empty());
    for id in ["c0", "c14999"] {
        assert!(matches!(s.step(bump(id)), StepOutcome::Committed { .. }));
    }
    let saved = s.export_snapshot_json().unwrap();
    let decoded: J = serde_json::from_str(&saved).unwrap();
    assert_eq!(
        decoded["snapshot_schema_version"],
        "thinkbrain-snapshot-exp-2"
    );
    assert_eq!(
        decoded["props"],
        json!({
            "c0": {"w0": "1", "w1": "1"},
            "c14999": {"w0": "1", "w1": "1"}
        })
    );
    let mut restored = Session::new(compiled, 0);
    restored.restore_snapshot_bytes(saved.as_bytes()).unwrap();
    assert_eq!(restored.export_snapshot_json().unwrap(), saved);
    assert_eq!(restored.step(bump("c14999")), s.step(bump("c14999")));
    assert_eq!(
        restored.export_snapshot_json().unwrap(),
        s.export_snapshot_json().unwrap()
    );
}
