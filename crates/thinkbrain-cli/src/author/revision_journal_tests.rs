//! M3a.2b feasibility proof: a global bounded journal using ordinary Core IR.
//! This is a test-only transform, not an authoring schema or a Python turn mapping.
use super::{Limits, emit_core};
use serde_json::{Value, json};
use std::collections::VecDeque;
use thinkbrain_core::{Event, Session, StepOutcome, compile_world_bytes};

const SOURCE: &[u8] = include_bytes!("../../../../fixtures/authoring/relay_registry.json");
const MAX_SEQUENCE: i64 = 200;

#[derive(Debug, PartialEq, Eq, Clone)]
struct Entry {
    sequence: i64,
    record: String,
    from: String,
    to: String,
    revision: i64,
}

fn slot(index: usize) -> String {
    format!("journal_slot_{index:02}")
}

fn bounded_int() -> Value {
    json!({"type": "int", "default": 0, "min": 0, "max": MAX_SEQUENCE,
        "overflow_policy": "reject", "underflow_policy": "reject"})
}

fn set_text(prop: &str, value: &str) -> Value {
    json!({"op": "set_prop", "entity": "$slot", "prop": prop, "value": value})
}

// Per-record enum domains intentionally differ. Map each permitted literal to a
// bounded text field; do not attempt an invalid cross-domain enum copy.
fn capture(state: &str, field: &str, dest: &str, values: &[&str]) -> Value {
    let arms: Vec<_> = values
        .iter()
        .map(|v| {
            json!({
                "when": {"op": "prop_eq", "entity": state, "prop": field, "value": v},
                "effects": [set_text(dest, v)]
            })
        })
        .collect();
    json!({"op": "first_match", "arms": arms, "else": [
        {"op": "reject", "code": "journal_value", "text": "Invalid journal value."}
    ]})
}

fn prototype(capacity: usize) -> Vec<u8> {
    assert!((1..=64).contains(&capacity));
    let mut source: Value = serde_json::from_slice(SOURCE).unwrap();
    // Explicit test-world counter bounds, not a change to engine limits.
    source["presets"][0]["max_revisions"] = json!(100);
    source["presets"][1]["max_revisions"] = json!(100);
    let lowered = emit_core(&serde_json::to_vec(&source).unwrap(), &Limits::default()).unwrap();
    let mut core: Value = serde_json::from_slice(&lowered).unwrap();
    core["kinds"]["journal_control_kind"] = json!({"properties": {"sequence": bounded_int()}});
    core["kinds"]["journal_slot_kind"] = json!({"properties": {
        "sequence": bounded_int(), "revision": bounded_int(),
        "record": {"type": "text", "default": "", "max_bytes": 64},
        "from_value": {"type": "text", "default": "", "max_bytes": 64},
        "to_value": {"type": "text", "default": "", "max_bytes": 64}
    }});
    core["relations"]["journal_cursor"] = json!({
        "from_kinds": ["journal_control_kind"], "to_kinds": ["journal_slot_kind"],
        "cardinality": "many_to_one", "mutable": true
    });
    core["relations"]["journal_next"] = json!({
        "from_kinds": ["journal_slot_kind"], "to_kinds": ["journal_slot_kind"],
        "cardinality": "many_to_one", "mutable": false
    });
    let entities = core["entities"].as_array_mut().unwrap();
    entities.push(json!({"id": "journal_control", "kind": "journal_control_kind"}));
    for i in 0..capacity {
        entities.push(json!({"id": slot(i), "kind": "journal_slot_kind"}));
    }
    let initial = core["initial_relations"].as_array_mut().unwrap();
    initial.push(json!({"rel": "journal_cursor", "from": "journal_control", "to": slot(0)}));
    for i in 0..capacity {
        initial
            .push(json!({"rel": "journal_next", "from": slot(i), "to": slot((i + 1) % capacity)}));
    }
    if core.get("blocks").is_none() {
        core["blocks"] = json!({});
    }
    for (record, values) in [
        ("relay", &["isolated", "online", "sealed"][..]),
        ("channel", &["one", "two"][..]),
    ] {
        let state = format!("{record}_record");
        let block = format!("journal_append_{record}");
        core["blocks"][&block] = json!({"params": {"slot": "journal_slot_kind"}, "effects": [
            set_text("record", record),
            capture(&state, "official", "from_value", values),
            capture(&state, "pending", "to_value", values),
            {"op": "copy_prop", "from_entity": state, "from_prop": "revisions",
                "to_entity": "$slot", "to_prop": "revision"},
            {"op": "adjust_int", "entity": "$slot", "prop": "revision", "delta": 1},
            {"op": "adjust_int", "entity": "journal_control", "prop": "sequence", "delta": 1},
            {"op": "copy_prop", "from_entity": "journal_control", "from_prop": "sequence",
                "to_entity": "$slot", "to_prop": "sequence"},
            {"op": "set_rel", "rel": "journal_cursor", "from": "journal_control",
                "to": {"rel_target": "journal_next", "of": "$slot"}}
        ]});
        let commit_id = format!("{record}_commit");
        let action = core["actions"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|a| a["id"] == commit_id.as_str())
            .unwrap();
        let mut patched = 0;
        for rule in action["rules"].as_array_mut().unwrap() {
            let effects = rule["effects"].as_array_mut().unwrap();
            // Only successful-value branches (those that set `official`); absence and guard
            // refusals stay first. The append goes first so it sees the old official value.
            if effects.iter().any(|e| {
                e["op"] == "set_prop" && e["entity"] == state.as_str() && e["prop"] == "official"
            }) {
                effects.insert(
                    0,
                    json!({"op": "call", "block": block, "args": {
                        "slot": {"rel_target": "journal_cursor", "of": "journal_control"}
                    }}),
                );
                patched += 1;
            }
        }
        assert_eq!(patched, values.len());
    }
    let raw = serde_json::to_vec(&core).unwrap();
    // Run the normal raw-Core creator bypass, including strict limits and compiler validation.
    emit_core(&raw, &Limits::default()).unwrap()
}

fn event(id: &str) -> Event {
    Event::PlayerAction {
        action_id: id.to_owned(),
        bindings: Default::default(),
    }
}

fn commit(session: &mut Session, id: &str) {
    let outcome = session.step(event(id));
    assert!(
        matches!(outcome, StepOutcome::Committed { .. }),
        "{id}: {outcome:?}"
    );
}

fn int(value: &thinkbrain_core::Value) -> i64 {
    match value {
        thinkbrain_core::Value::Int(n) => *n,
        other => panic!("expected integer: {other:?}"),
    }
}

fn text(value: &thinkbrain_core::Value) -> String {
    match value {
        thinkbrain_core::Value::Text(s) => s.clone(),
        other => panic!("expected text: {other:?}"),
    }
}

fn history(session: &Session, capacity: usize) -> Vec<Entry> {
    let debug = session.inspect_debug();
    let mut entries = Vec::new();
    for i in 0..capacity {
        let p = &debug.props[&slot(i)];
        let sequence = int(&p["sequence"]);
        if sequence == 0 {
            assert_eq!(int(&p["revision"]), 0);
            assert_eq!(text(&p["record"]), "");
            assert_eq!(text(&p["from_value"]), "");
            assert_eq!(text(&p["to_value"]), "");
        } else {
            entries.push(Entry {
                sequence,
                record: text(&p["record"]),
                from: text(&p["from_value"]),
                to: text(&p["to_value"]),
                revision: int(&p["revision"]),
            });
        }
    }
    entries.sort_by_key(|e| e.sequence);
    let total = int(&debug.props["journal_control"]["sequence"]);
    let next = usize::try_from(total).unwrap() % capacity;
    assert_eq!(
        debug.mutable_rels["journal_cursor"],
        [("journal_control".to_owned(), slot(next))]
    );
    entries
}

fn roundtrip(session: &Session, bytes: &[u8]) -> Session {
    let saved = session.export_snapshot_json().unwrap();
    let mut restored = Session::new(compile_world_bytes(bytes).unwrap(), 42);
    restored.restore_snapshot_bytes(saved.as_bytes()).unwrap();
    assert_eq!(restored.inspect_debug(), session.inspect_debug());
    assert_eq!(restored.observe().unwrap(), session.observe().unwrap());
    assert_eq!(restored.export_snapshot_json().unwrap(), saved);
    restored
}

fn verify_ring(capacity: usize) {
    let bytes = prototype(capacity);
    assert_eq!(prototype(capacity), bytes);
    let mut session = Session::new(compile_world_bytes(&bytes).unwrap(), 42);
    let mut replay = Session::new(compile_world_bytes(&bytes).unwrap(), 42);
    let mut expected = VecDeque::new();
    assert!(history(&session, capacity).is_empty());
    commit(&mut session, "authorise");
    commit(&mut replay, "authorise");

    for i in 0..(capacity * 2 + 5) {
        let (record, from, to, revision) = if i % 2 == 0 {
            let revision = i / 2 + 1;
            let (from, to) = if revision % 2 == 1 {
                ("isolated", "online")
            } else {
                ("online", "isolated")
            };
            ("relay", from, to, revision)
        } else {
            let revision = i / 2 + 1;
            let (from, to) = if revision % 2 == 1 {
                ("one", "two")
            } else {
                ("two", "one")
            };
            ("channel", from, to, revision)
        };
        let draft = format!("{record}_draft_{to}");
        let action = format!("{record}_commit");
        commit(&mut session, &draft);
        commit(&mut replay, &draft);
        if i == capacity * 2 && record == "relay" && to == "online" {
            // Exercise an actual post-append rejection while replacing an occupied slot.
            commit(&mut session, "arm_trip");
            commit(&mut replay, "arm_trip");
            let before = session.inspect_debug();
            let saved = session.export_snapshot_json().unwrap();
            let outcome = session.step(event(&action));
            assert!(matches!(outcome, StepOutcome::Refused(_)), "{outcome:?}");
            assert_eq!(replay.step(event(&action)), outcome);
            assert_eq!(session.inspect_debug(), before);
            assert_eq!(session.export_snapshot_json().unwrap(), saved);
            commit(&mut session, "disarm_trip");
            commit(&mut replay, "disarm_trip");
        }
        commit(&mut session, &action);
        commit(&mut replay, &action);
        expected.push_back(Entry {
            sequence: i64::try_from(i + 1).unwrap(),
            record: record.to_owned(),
            from: from.to_owned(),
            to: to.to_owned(),
            revision: i64::try_from(revision).unwrap(),
        });
        if expected.len() > capacity {
            expected.pop_front();
        }
        assert_eq!(
            history(&session, capacity),
            expected.iter().cloned().collect::<Vec<_>>()
        );
        assert_eq!(session.inspect_debug(), replay.inspect_debug());
        if i == capacity - 1 || i == capacity {
            session = roundtrip(&session, &bytes);
        }
    }
    let final_session = roundtrip(&session, &bytes);
    let obs = serde_json::to_string(&final_session.observe().unwrap()).unwrap();
    assert!(!obs.contains("journal_slot"));
    assert!(!obs.contains("journal_control"));
    assert_eq!(
        history(&final_session, capacity),
        history(&session, capacity)
    );
}

#[test]
fn global_journal_retains_two_entries() {
    verify_ring(2);
}

#[test]
fn global_journal_retains_sixty_four_entries() {
    verify_ring(64);
}
