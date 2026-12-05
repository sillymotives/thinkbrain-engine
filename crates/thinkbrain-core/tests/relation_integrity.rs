//! Relation clearing must have the same endpoint type guarantees as setting.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use thinkbrain_core::{DiagnosticCode, Event, Session, StepOutcome, compile_world_bytes};

fn action(id: &str, params: Value, effects: Vec<Value>) -> Value {
    json!({
        "id": id,
        "label": id,
        "params": params,
        "allow_when": {"op": "true"},
        "discover_when": {"op": "false"},
        "rules": [{"effects": effects}]
    })
}

fn clear(from: Value, to: Option<Value>) -> Value {
    let mut effect = json!({"op": "clear_rel", "rel": "links", "from": from});
    if let Some(to) = to {
        effect["to"] = to;
    }
    effect
}

fn target(cursor: &str) -> Value {
    json!({"rel_target": "selected", "of": cursor})
}

fn act(id: &str, bindings: &[(&str, &str)]) -> Event {
    Event::PlayerAction {
        action_id: id.to_owned(),
        bindings: bindings
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect::<BTreeMap<_, _>>(),
    }
}

fn world(actions: Vec<Value>) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "schema_version": "thinkbrain-core-exp-0",
        "world_id": "relation_integrity",
        "kinds": {
            "Source": {"properties": {
                "flag": {"type": "bool", "default": false},
                "roll": {"type": "int", "default": 0, "min": 0, "max": 100}
            }},
            "Target": {},
            "Other": {},
            "Cursor": {}
        },
        "relations": {
            "links": {
                "from_kinds": ["Source"], "to_kinds": ["Target"],
                "cardinality": "many_to_many", "mutable": true
            },
            "selected": {
                "from_kinds": ["Cursor"], "to_kinds": ["Source", "Target", "Other"],
                "cardinality": "many_to_one", "mutable": true
            },
            "other_only": {
                "from_kinds": ["Cursor"], "to_kinds": ["Other"],
                "cardinality": "many_to_one", "mutable": false
            }
        },
        "entities": [
            {"id": "s1", "kind": "Source"},
            {"id": "s2", "kind": "Source"},
            {"id": "t1", "kind": "Target"},
            {"id": "t2", "kind": "Target"},
            {"id": "bad", "kind": "Other"},
            {"id": "from_cursor", "kind": "Cursor"},
            {"id": "to_cursor", "kind": "Cursor"},
            {"id": "empty_cursor", "kind": "Cursor"}
        ],
        "initial_relations": [
            {"rel": "links", "from": "s1", "to": "t1"},
            {"rel": "links", "from": "s1", "to": "t2"},
            {"rel": "selected", "from": "from_cursor", "to": "bad"},
            {"rel": "selected", "from": "to_cursor", "to": "bad"},
            {"rel": "other_only", "from": "from_cursor", "to": "bad"}
        ],
        "actions": actions
    }))
    .unwrap()
}

#[test]
fn rejects_impossible_endpoint_kinds_at_compile_time() {
    let disjoint = json!({"rel_target": "other_only", "of": "from_cursor"});
    let cases = [
        (json!({}), clear(json!("bad"), None), ".from"),
        (
            json!({}),
            clear(json!("bad"), Some(json!("t1"))),
            ".from",
        ),
        (
            json!({"source": "Other"}),
            clear(json!("$source"), None),
            ".from",
        ),
        (
            json!({"source": "Other"}),
            clear(json!("$source"), Some(json!("t1"))),
            ".from",
        ),
        (json!({}), clear(disjoint.clone(), None), ".from"),
        (
            json!({}),
            clear(disjoint.clone(), Some(json!("t1"))),
            ".from",
        ),
        (
            json!({}),
            clear(json!("s1"), Some(json!("bad"))),
            ".to",
        ),
        (
            json!({"target": "Other"}),
            clear(json!("s1"), Some(json!("$target"))),
            ".to",
        ),
        (
            json!({}),
            clear(json!("s1"), Some(disjoint)),
            ".to",
        ),
    ];
    for (params, effect, endpoint) in cases {
        let bytes = world(vec![action("clear", params, vec![effect])]);
        let error = compile_world_bytes(&bytes).expect_err("impossible kind must not compile");
        assert!(
            error.diagnostics.iter().any(|diagnostic| {
                diagnostic.code == DiagnosticCode::TypeMismatch
                    && diagnostic.path.ends_with(endpoint)
            }),
            "{:?}",
            error.diagnostics
        );
    }
}

#[test]
fn dynamic_wrong_kinds_fail_even_when_the_edge_is_absent() {
    let effects = [
        clear(target("from_cursor"), None),
        clear(target("from_cursor"), Some(json!("t1"))),
        clear(json!("s2"), Some(target("to_cursor"))),
    ];
    for effect in effects {
        let bytes = world(vec![action("clear", json!({}), vec![effect])]);
        let mut session = Session::new(compile_world_bytes(&bytes).unwrap(), 42);
        let baseline = session.export_snapshot_json().unwrap();
        let report = session.step_with_diagnostics(act("clear", &[]));
        assert!(matches!(
            &report.outcome,
            StepOutcome::Refused(refusal) if refusal.code == "action_refused"
        ));
        assert_eq!(
            report.diagnostic.as_ref().map(|d| d.code.as_str()),
            Some("relation_kind_mismatch")
        );
        assert!(report.outcome.ordered_outputs().is_empty());
        assert_eq!(session.export_snapshot_json().unwrap(), baseline);
    }
}

#[test]
fn dynamic_mismatch_rolls_back_provisional_state_rng_edges_and_outputs() {
    // The selected endpoint starts valid but changes kind during this very action.
    let bytes = world(vec![
        action(
            "select_valid",
            json!({}),
            vec![json!({
                "op": "set_rel", "rel": "selected", "from": "to_cursor", "to": "t1"
            })],
        ),
        action(
            "reject",
            json!({}),
            vec![
                json!({"op": "set_prop", "entity": "s1", "prop": "flag", "value": true}),
                json!({"op": "roll_int", "entity": "s1", "prop": "roll", "min": 1, "max": 100}),
                clear(json!("s1"), Some(json!("t2"))),
                json!({"op": "set_rel", "rel": "selected", "from": "to_cursor", "to": "bad"}),
                json!({"op": "emit", "text": "Provisional secret"}),
                json!({"op": "emit_cue", "asset_id": "provisional", "channel": "sfx",
                       "alt_text": "A provisional sound"}),
                clear(json!("s2"), Some(target("to_cursor"))),
            ],
        ),
    ]);
    let mut session = Session::new(compile_world_bytes(&bytes).unwrap(), 42);
    assert!(matches!(
        session.step(act("select_valid", &[])),
        StepOutcome::Committed { .. }
    ));
    let baseline = session.export_snapshot_json().unwrap();
    let observation = session.observe().unwrap();
    let report = session.step_with_diagnostics(act("reject", &[]));
    assert!(matches!(
        &report.outcome,
        StepOutcome::Refused(refusal) if refusal.code == "action_refused"
            && !refusal.message.contains("bad")
            && !refusal.message.contains("Provisional")
    ));
    assert_eq!(
        report.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("relation_kind_mismatch")
    );
    assert!(report.outcome.ordered_outputs().is_empty());
    assert_eq!(session.step_count(), 1);
    assert_eq!(session.export_snapshot_json().unwrap(), baseline);
    assert_eq!(session.observe().unwrap(), observation);
}

#[test]
fn valid_endpoints_commit_when_present_or_absent_and_when_dynamically_resolved() {
    let bytes = world(vec![
        action(
            "select",
            json!({}),
            vec![
                json!({"op": "set_rel", "rel": "selected", "from": "from_cursor", "to": "s1"}),
                json!({"op": "set_rel", "rel": "selected", "from": "to_cursor", "to": "t1"}),
            ],
        ),
        action(
            "clear_pair",
            json!({"source": "Source", "target": "Target"}),
            vec![clear(json!("$source"), Some(json!("$target")))],
        ),
        action(
            "clear_all",
            json!({"source": "Source"}),
            vec![clear(json!("$source"), None)],
        ),
        action(
            "clear_dynamic_pair",
            json!({}),
            vec![clear(
                target("from_cursor"),
                Some(target("to_cursor")),
            )],
        ),
        action(
            "clear_dynamic_all",
            json!({}),
            vec![clear(target("from_cursor"), None)],
        ),
    ]);
    let mut session = Session::new(compile_world_bytes(&bytes).unwrap(), 42);
    let script = [
        act("select", &[]),
        act("clear_pair", &[("source", "s2"), ("target", "t1")]),
        act("clear_all", &[("source", "s2")]),
        act("clear_dynamic_pair", &[]),
        act("clear_dynamic_pair", &[]),
        act("clear_dynamic_all", &[]),
        act("clear_dynamic_all", &[]),
    ];
    for (i, event) in script.into_iter().enumerate() {
        let before = session.inspect_debug();
        let report = session.step_with_diagnostics(event);
        assert!(matches!(report.outcome, StepOutcome::Committed { .. }));
        assert!(report.diagnostic.is_none());
        assert_eq!(session.step_count(), (i + 1) as u64);
        let after = session.inspect_debug();
        assert_eq!(before.rng_state, after.rng_state);
        assert_eq!(before.props, after.props);
        if [1, 2, 4, 6].contains(&i) {
            assert_eq!(before.mutable_rels, after.mutable_rels);
        }
        if i == 3 {
            assert_eq!(
                after.mutable_rels["links"],
                vec![("s1".to_owned(), "t2".to_owned())]
            );
        }
        if i >= 5 {
            assert!(after.mutable_rels["links"].is_empty());
        }
    }
}

#[test]
fn unresolved_reference_and_immutable_relation_keep_existing_refusals() {
    let bytes = world(vec![action(
        "clear",
        json!({}),
        vec![clear(target("empty_cursor"), None)],
    )]);
    let mut session = Session::new(compile_world_bytes(&bytes).unwrap(), 42);
    let baseline = session.export_snapshot_json().unwrap();
    let report = session.step_with_diagnostics(act("clear", &[]));
    assert_eq!(
        report.diagnostic.as_ref().map(|d| d.code.as_str()),
        Some("absent_relation_target")
    );
    assert_eq!(session.export_snapshot_json().unwrap(), baseline);

    let invalid = world(vec![action(
        "clear",
        json!({}),
        vec![json!({"op": "clear_rel", "rel": "other_only", "from": "from_cursor"})],
    )]);
    let error = compile_world_bytes(&invalid).expect_err("immutable relation");
    assert!(
        error
            .diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::ImmutableMutation)
    );
}
