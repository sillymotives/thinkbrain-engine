//! Independent Relay Registry fixture: verify semantics, composition and rejection.
use super::{Limits, emit_core};
use serde_json::{Value, json};
use thinkbrain_core::{Event, Session, StepOutcome, compile_world_bytes};

const SOURCE: &[u8] = include_bytes!("../../../../fixtures/authoring/relay_registry.json");

fn doc() -> Value {
    serde_json::from_slice(SOURCE).unwrap()
}

fn lower(doc: &Value, limits: &Limits) -> Result<Vec<u8>, String> {
    emit_core(&serde_json::to_vec(doc).unwrap(), limits)
}

fn session() -> Session {
    let bytes = emit_core(SOURCE, &Limits::default()).unwrap();
    Session::new(compile_world_bytes(&bytes).unwrap(), 42)
}

fn event(id: &str, bindings: &[(&str, &str)]) -> Event {
    Event::PlayerAction {
        action_id: id.to_owned(),
        bindings: bindings
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
    }
}

fn committed(s: &mut Session, id: &str, bindings: &[(&str, &str)]) -> Vec<String> {
    match s.step(event(id, bindings)) {
        StepOutcome::Committed { narrative, .. } => narrative,
        other => panic!("expected commit for {id}: {other:?}"),
    }
}

fn refused(s: &mut Session, id: &str, bindings: &[(&str, &str)]) -> String {
    let before = s.export_snapshot_json().unwrap();
    let obs = s.observe().unwrap();
    let message = match s.step(event(id, bindings)) {
        StepOutcome::Refused(r) => r.message,
        other => panic!("expected refusal for {id}: {other:?}"),
    };
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    assert_eq!(s.observe().unwrap(), obs);
    message
}

fn props(s: &Session) -> Value {
    // Effective values via the author/debug view, not the sparse snapshot wire
    // layout, which omits properties still at their declared defaults.
    let mut out = serde_json::Map::new();
    for (entity, fields) in s.inspect_debug().props {
        let fields = fields
            .into_iter()
            .map(|(name, typed)| (name, serde_json::to_value(typed).unwrap()["value"].clone()))
            .collect();
        out.insert(entity, Value::Object(fields));
    }
    Value::Object(out)
}

fn restored(s: &Session) -> Session {
    let mut other = session();
    let bytes = s.export_snapshot_json().unwrap();
    other.restore_snapshot_bytes(bytes.as_bytes()).unwrap();
    assert_eq!(other.export_snapshot_json().unwrap(), bytes);
    assert_eq!(other.observe().unwrap(), s.observe().unwrap());
    other
}

#[test]
fn record_draft_guard_ripple_and_revision_limit_are_atomic() {
    let mut s = session();
    assert_eq!(
        refused(&mut s, "relay_commit", &[]),
        "There is no pending draft for relay."
    );
    assert_eq!(
        refused(&mut s, "relay_draft_sealed", &[]),
        "Cannot draft relay to sealed."
    );
    assert_eq!(
        committed(&mut s, "relay_draft_online", &[]),
        ["Proposed: online."]
    );
    assert_eq!(props(&s)["relay_record"]["official"], "isolated");
    assert_eq!(props(&s)["relay_record"]["pending"], "online");
    assert_eq!(props(&s)["panel"]["relay_on"], false);
    committed(&mut s, "relay_draft_isolated", &[]);
    assert_eq!(props(&s)["relay_record"]["pending"], "none");
    committed(&mut s, "relay_draft_online", &[]);
    committed(&mut s, "relay_discard", &[]);
    assert_eq!(props(&s)["relay_record"]["pending"], "none");
    refused(&mut s, "relay_discard", &[]);
    committed(&mut s, "relay_draft_online", &[]);
    assert_eq!(
        refused(&mut s, "relay_commit", &[]),
        "An operator signature is required."
    );
    committed(&mut s, "authorise", &[]);
    committed(&mut s, "arm_trip", &[]);
    refused(&mut s, "relay_commit", &[]);
    assert_eq!(props(&s)["relay_record"]["pending"], "online");
    assert_eq!(props(&s)["relay_record"]["revisions"], "0");
    assert_eq!(props(&s)["panel"]["relay_on"], false);
    committed(&mut s, "disarm_trip", &[]);
    assert_eq!(committed(&mut s, "relay_commit", &[]), ["Relay energised."]);
    assert_eq!(props(&s)["relay_record"]["official"], "online");
    assert_eq!(props(&s)["relay_record"]["pending"], "none");
    assert_eq!(props(&s)["relay_record"]["revisions"], "1");
    assert_eq!(props(&s)["panel"]["relay_on"], true);

    let mut s = restored(&s);
    committed(&mut s, "relay_restore", &[]);
    assert_eq!(props(&s)["relay_record"]["official"], "online");
    assert_eq!(props(&s)["relay_record"]["pending"], "isolated");
    committed(&mut s, "relay_commit", &[]);
    assert_eq!(props(&s)["relay_record"]["official"], "isolated");
    assert_eq!(props(&s)["relay_record"]["revisions"], "2");
    assert_eq!(props(&s)["panel"]["relay_on"], false);
    committed(&mut s, "relay_draft_online", &[]);
    refused(&mut s, "relay_commit", &[]);
    assert_eq!(props(&s)["relay_record"]["pending"], "online");

    // Different record domains and revision counters remain independent.
    refused(&mut s, "channel_draft_online", &[]);
    committed(&mut s, "channel_draft_two", &[]);
    committed(&mut s, "channel_commit", &[]);
    assert_eq!(props(&s)["channel_record"]["official"], "two");
    assert_eq!(props(&s)["channel_record"]["revisions"], "1");
    assert_eq!(props(&s)["relay_record"]["revisions"], "2");
    assert_eq!(props(&s)["relay_record"]["official"], "isolated");
    restored(&s);
}

#[test]
fn deduction_pairs_are_unordered_local_and_once_only() {
    for (a, b) in [("log", "map"), ("map", "log")] {
        let mut s = session();
        let obs = serde_json::to_string(&s.observe().unwrap()).unwrap();
        assert!(!obs.contains("Sealed maintenance note"));
        assert!(!obs.contains("analysis_insight_maintenance"));
        refused(&mut s, "analysis_compare", &[("a", "log"), ("b", "sealed")]);
        refused(&mut s, "analysis_compare", &[("a", "log"), ("b", "panel")]);
        assert_eq!(
            committed(&mut s, "analysis_compare", &[("a", "log"), ("b", "log")]),
            ["The same sheet proves nothing new."]
        );
        assert_eq!(
            committed(
                &mut s,
                "analysis_compare",
                &[("a", "weather"), ("b", "map")]
            ),
            ["The documents do not agree."]
        );
        assert_eq!(props(&s)["analysis_insight_alignment"]["seen"], false);
        assert_eq!(
            committed(&mut s, "analysis_compare", &[("a", a), ("b", b)]),
            ["The relay timing matches the plan."]
        );
        assert_eq!(props(&s)["analysis_insight_alignment"]["seen"], true);
        assert_eq!(props(&s)["panel"]["confirmed"], true);
        let mut s = restored(&s);
        let before = props(&s);
        assert_eq!(
            committed(&mut s, "analysis_compare", &[("a", b), ("b", a)]),
            ["The alignment is already established."]
        );
        assert_eq!(props(&s), before);
        committed(&mut s, "reveal", &[]);
        committed(&mut s, "arm_trip", &[]);
        refused(&mut s, "analysis_compare", &[("a", "log"), ("b", "sealed")]);
        assert_eq!(props(&s)["analysis_insight_maintenance"]["seen"], false);
        committed(&mut s, "disarm_trip", &[]);
        assert_eq!(
            committed(&mut s, "analysis_compare", &[("a", "sealed"), ("b", "log")]),
            ["A maintenance note explains the bypass."]
        );
        assert_eq!(props(&s)["analysis_insight_maintenance"]["seen"], true);
        restored(&s);
    }
}

#[test]
fn preset_ids_domains_and_pairs_are_validated_before_output() {
    let limits = Limits::default();
    let mut source = doc();
    source["presets"][0]["values"][0]["id"] = json!("none");
    assert!(lower(&source, &limits).unwrap_err().contains("reserved"));
    let mut source = doc();
    source["presets"][0]["values"][1]["id"] = json!("isolated");
    assert!(lower(&source, &limits).unwrap_err().contains("duplicate"));
    let mut source = doc();
    source["presets"][0]["initial"] = json!("not_a_value");
    assert!(lower(&source, &limits).unwrap_err().contains("initial"));
    let mut source = doc();
    source["presets"][0]["max_revisions"] = json!(0);
    assert!(
        lower(&source, &limits)
            .unwrap_err()
            .contains("max_revisions")
    );
    let mut source = doc();
    source["presets"][2]["pairs"][1]["evidence"] = json!(["map", "log"]);
    assert!(
        lower(&source, &limits)
            .unwrap_err()
            .contains("duplicate unordered")
    );
    let mut source = doc();
    source["presets"][2]["pairs"][1]["evidence"] = json!(["log", "log"]);
    assert!(lower(&source, &limits).unwrap_err().contains("self pair"));
    let mut source = doc();
    source["presets"][2]["pairs"][1]["evidence"] = json!(["log", "panel"]);
    assert!(
        lower(&source, &limits)
            .unwrap_err()
            .contains("wrong or missing evidence")
    );
    let mut source = doc();
    source["presets"][2]["pairs"][1]["id"] = json!("alignment");
    assert!(lower(&source, &limits).unwrap_err().contains("duplicate"));
    let mut source = doc();
    source["core"]["entities"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": "relay_record", "kind": "Control"}));
    assert!(lower(&source, &limits).unwrap_err().contains("collision"));
    let mut source = doc();
    source["presets"][0]["unknown"] = json!(true);
    assert!(lower(&source, &limits).is_err());
}

#[test]
fn composition_limits_and_deterministic_lowering() {
    let normal = Limits::default();
    let bytes = emit_core(SOURCE, &normal).unwrap();
    assert_eq!(emit_core(SOURCE, &normal).unwrap(), bytes);
    assert_eq!(emit_core(&bytes, &normal).unwrap(), bytes);
    let core: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(core["actions"].as_array().unwrap().len(), 16);
    assert_eq!(core["entities"].as_array().unwrap().len(), 9);
    let exact = Limits {
        max_actions: 16,
        max_entities: 9,
        ..Limits::default()
    };
    assert!(emit_core(SOURCE, &exact).is_ok());
    let short = Limits {
        max_actions: 15,
        ..Limits::default()
    };
    assert!(
        emit_core(SOURCE, &short)
            .unwrap_err()
            .contains("actions count limit exceeded by preset")
    );
    let short = Limits {
        max_entities: 8,
        ..Limits::default()
    };
    assert!(
        emit_core(SOURCE, &short)
            .unwrap_err()
            .contains("entities count limit exceeded by preset")
    );
    let mut source = doc();
    source["replacements"] = json!([{
        "owner": "relay", "section": "actions", "id": "relay_restore",
        "declaration": {
            "id": "relay_restore", "label": "Custom restore",
            "params": {}, "discover_when": {"op": "false"},
            "rules": [{"effects": [{"op": "emit", "text": "Custom restore."}]}]
        }
    }]);
    assert!(
        lower(&source, &normal)
            .unwrap_err()
            .contains("action requires allow_when")
    );
    source["replacements"][0]["declaration"]["allow_when"] = json!({"op": "true"});
    let bytes = lower(&source, &normal).unwrap();
    let mut s = Session::new(compile_world_bytes(&bytes).unwrap(), 42);
    assert_eq!(committed(&mut s, "relay_restore", &[]), ["Custom restore."]);
    source["replacements"][0]["owner"] = json!("channel");
    assert!(lower(&source, &normal).is_err());
}

/// A small Living Records world: one titled record with named values, a guard flag and
/// Python-style grouped and conditional commit rules.
fn gauge(rules: Value) -> Value {
    json!({
        "schema_version": "thinkbrain-author-exp-1",
        "world_id": "gauge",
        "core": {
            "kinds": {"Desk": {"properties": {
                "flooded": {"type": "bool", "default": false},
                "commits": {"type": "int", "default": 0, "min": 0, "max": 100,
                    "overflow_policy": "reject", "underflow_policy": "reject"}
            }}},
            "entities": [{"id": "desk", "kind": "Desk"}],
            "actions": [{"id": "flood", "label": "flood", "params": {},
                "allow_when": {"op": "true"}, "discover_when": {"op": "true"},
                "rules": [{"effects": [{"op": "set_prop", "entity": "desk", "prop": "flooded", "value": true}]}]}]
        },
        "presets": [{
            "kind": "record", "id": "gate", "name": "REC-9", "title": "Weir Gate",
            "initial": "closed", "max_revisions": 10,
            "values": [{"id": "closed", "name": "CLOSED"}, {"id": "open", "name": "OPEN"},
                {"id": "struck", "name": "STRUCK", "draftable": false}],
            "on_commit": [{"op": "adjust_int", "entity": "desk", "prop": "commits", "delta": 1}],
            "commit_rules": rules
        }]
    })
}

fn gauge_session(rules: Value) -> Session {
    let raw = lower(&gauge(rules), &Limits::default()).unwrap();
    Session::new(compile_world_bytes(&raw).unwrap(), 1)
}

#[test]
fn living_records_messages_use_names_titles_and_python_branches() {
    let mut s = gauge_session(json!([]));
    assert_eq!(
        refused(&mut s, "gate_commit", &[]),
        "There is no pending draft for REC-9 (Weir Gate)."
    );
    assert_eq!(
        refused(&mut s, "gate_discard", &[]),
        "There is no pending draft for REC-9 (Weir Gate)."
    );
    assert_eq!(
        refused(&mut s, "gate_draft_struck", &[]),
        "Cannot draft REC-9 to STRUCK."
    );
    assert_eq!(
        refused(&mut s, "gate_restore", &[]),
        "REC-9 (Weir Gate) already matches its original value (CLOSED)."
    );
    assert_eq!(
        committed(&mut s, "gate_draft_closed", &[]),
        ["REC-9 (Weir Gate) is already officially CLOSED."]
    );
    assert_eq!(
        committed(&mut s, "gate_draft_open", &[]),
        [
            "Drafted REC-9 (Weir Gate): CLOSED -> OPEN.",
            "Commit 'REC-9' to make this amendment official."
        ]
    );
    assert_eq!(
        committed(&mut s, "gate_restore", &[]),
        [
            "Cleared pending draft for REC-9 (Weir Gate); it already matches its original value (CLOSED)."
        ]
    );
    committed(&mut s, "gate_draft_open", &[]);
    assert_eq!(
        committed(&mut s, "gate_discard", &[]),
        ["Discarded pending draft for REC-9 (Weir Gate)."]
    );
    committed(&mut s, "gate_draft_open", &[]);
    assert_eq!(
        committed(&mut s, "gate_commit", &[]),
        ["Committed REC-9 (Weir Gate): CLOSED -> OPEN."]
    );
    assert_eq!(
        committed(&mut s, "gate_restore", &[]),
        [
            "Drafted restoration for REC-9 (Weir Gate): -> CLOSED.",
            "Commit 'REC-9' to enact the restoration."
        ]
    );
    assert_eq!(
        committed(&mut s, "gate_commit", &[]),
        ["Committed REC-9 (Weir Gate): OPEN -> CLOSED."]
    );
    assert_eq!(props(&s)["desk"]["commits"], "2");
    assert_eq!(props(&s)["gate_record"]["revisions"], "2");
}

#[test]
fn commit_rules_follow_group_order_when_and_provisional_state() {
    let flooded = json!({"op": "prop_eq", "entity": "desk", "prop": "flooded", "value": true});
    let rules = json!([
        {"value": "open", "group": "g", "when": flooded,
            "lines": ["Drains the flood."],
            "effects": [{"op": "set_prop", "entity": "desk", "prop": "flooded", "value": false}]},
        {"value": "open", "group": "g", "lines": ["Opens quietly."]},
        // Ungrouped and conditional; sees the provisional state left by the group above.
        {"value": "open", "when": flooded, "lines": ["Still flooded?"]},
        {"lines": ["The ledger clicks."]}
    ]);
    let mut s = gauge_session(rules.clone());
    committed(&mut s, "flood", &[]);
    committed(&mut s, "gate_draft_open", &[]);
    assert_eq!(
        committed(&mut s, "gate_commit", &[]),
        ["Drains the flood.", "The ledger clicks."]
    );
    assert_eq!(props(&s)["desk"]["flooded"], false);
    committed(&mut s, "gate_restore", &[]);
    // CLOSED has only the shared rule with lines, so no default line is added.
    assert_eq!(
        committed(&mut s, "gate_commit", &[]),
        ["The ledger clicks."]
    );
    committed(&mut s, "gate_draft_open", &[]);
    assert_eq!(
        committed(&mut s, "gate_commit", &[]),
        ["Opens quietly.", "The ledger clicks."]
    );
}

#[test]
fn commit_rules_are_validated_when_lowering() {
    let err = |rules: Value| lower(&gauge(rules), &Limits::default()).unwrap_err();
    let when = json!({"op": "prop_eq", "entity": "desk", "prop": "flooded", "value": true});
    assert!(err(json!([{"value": "ajar", "lines": ["x"]}])).contains("undeclared value"));
    assert!(err(json!([
        {"group": "a", "lines": ["1"]}, {"group": "b", "lines": ["2"]}, {"group": "a", "lines": ["3"]}
    ]))
    .contains("contiguous"));
    // Lines that might not print need an explicit unconditional fallback.
    assert!(
        err(json!([{"value": "open", "when": when, "lines": ["x"]}])).contains("may print nothing")
    );
    assert!(lower(
        &gauge(json!([{"value": "open", "when": when, "lines": ["x"]}, {"value": "open", "lines": ["y"]}])),
        &Limits::default()
    )
    .is_ok());
}
