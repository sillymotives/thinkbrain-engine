//! `record_desk` on the independent Relay Registry fixture: views, atomic discard-all,
//! literal author text, and validation before any output.
use super::{Limits, emit_core};
use serde_json::{Value, json};
use thinkbrain_core::{Event, Session, StepOutcome, compile_world_bytes};

const SOURCE: &[u8] = include_bytes!("../../../../fixtures/authoring/relay_registry.json");

fn with_desk(desk: Value) -> Value {
    let mut doc: Value = serde_json::from_slice(SOURCE).unwrap();
    doc["presets"].as_array_mut().unwrap().push(desk);
    doc
}

fn lower(doc: &Value) -> Result<Vec<u8>, String> {
    emit_core(&serde_json::to_vec(doc).unwrap(), &Limits::default())
}

fn desk() -> Value {
    json!({
        "kind": "record_desk", "id": "board", "records": ["relay", "channel"],
        "ledger": {"id": "board_ledger", "title": "Board"},
        "inspect": {"id": "board_records", "title": "Records"},
        "pending": {"id": "board_pending", "title": "Pending"},
        "discard_none_text": "Nothing {pending} here.",
        "discard_done_text": "Cleared {count} of {total}."
    })
}

fn act(id: &str) -> Event {
    Event::PlayerAction {
        action_id: id.to_owned(),
        bindings: Default::default(),
    }
}

fn texts(s: &Session, view: &str) -> Vec<(Option<String>, String)> {
    let obs = serde_json::to_value(s.observe().unwrap()).unwrap();
    let v = obs["views"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == view)
        .unwrap()
        .clone();
    v["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|sec| {
            let title = sec["title"].as_str().map(str::to_owned);
            let body = sec
                .get("text")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| sec["entries"].to_string());
            (title, body)
        })
        .collect()
}

#[test]
fn desk_views_and_discard_all_are_atomic_on_an_independent_world() {
    let bytes = lower(&with_desk(desk())).unwrap();
    let mut s = Session::new(compile_world_bytes(&bytes).unwrap(), 42);

    // Empty desk: refused with literal author text, fully rolled back.
    let before = s.export_snapshot_json().unwrap();
    match s.step(act("board_discard_all")) {
        StepOutcome::Refused(r) => assert_eq!(r.message, "Nothing {pending} here."),
        other => panic!("expected refusal: {other:?}"),
    }
    assert_eq!(s.export_snapshot_json().unwrap(), before);

    // Ledger shows the pending draft beside the official value; inspection is titled.
    assert!(matches!(
        s.step(act("relay_draft_online")),
        StepOutcome::Committed { .. }
    ));
    let ledger = texts(&s, "board_ledger");
    assert_eq!(ledger.len(), 2);
    assert!(ledger[0].1.ends_with("[DRAFT -> online]"), "{ledger:?}");
    assert!(!ledger[1].1.contains("DRAFT"), "{ledger:?}");
    let records = texts(&s, "board_records");
    assert!(records.iter().all(|(t, _)| t.is_some()));
    assert!(
        records
            .iter()
            .any(|(_, b)| b.starts_with("Pending draft: "))
    );

    // Two drafts discarded in one committed step; officials untouched.
    assert!(matches!(
        s.step(act("channel_draft_two")),
        StepOutcome::Committed { .. }
    ));
    let StepOutcome::Committed {
        step, narrative, ..
    } = s.step(act("board_discard_all"))
    else {
        panic!("discard all refused");
    };
    assert_eq!(step.0, 3);
    assert_eq!(narrative, ["Cleared 2 of {total}."]);
    let pending = texts(&s, "board_pending");
    assert_eq!(pending[0].0.as_deref(), Some("Pending drafts"));
    assert!(!pending[0].1.contains("online") && !pending[0].1.contains("two"));
    assert!(
        texts(&s, "board_ledger")
            .iter()
            .all(|(_, b)| !b.contains("DRAFT"))
    );

    // Save/restore keeps the desk state exactly.
    let saved = s.export_snapshot_json().unwrap();
    let mut other = Session::new(compile_world_bytes(&bytes).unwrap(), 1);
    other.restore_snapshot_bytes(saved.as_bytes()).unwrap();
    assert_eq!(other.export_snapshot_json().unwrap(), saved);
    assert_eq!(other.observe().unwrap(), s.observe().unwrap());
}

#[test]
fn desk_is_validated_before_output_and_is_deterministic() {
    let reject = |patch: Value| {
        let mut d = desk();
        for (k, v) in patch.as_object().unwrap() {
            d[k] = v.clone();
        }
        lower(&with_desk(d)).unwrap_err()
    };
    assert!(reject(json!({"records": []})).contains("at least one record"));
    assert!(reject(json!({"records": ["relay", "relay"]})).contains("twice"));
    assert!(reject(json!({"records": ["ghost"]})).contains("earlier record preset"));
    assert!(reject(json!({"discard_done_text": "Done."})).contains("{count}"));
    assert!(reject(json!({"unknown_field": 1})).contains("unknown"));

    // A desk declared before its records is rejected: presets lower in order.
    let mut doc: Value = serde_json::from_slice(SOURCE).unwrap();
    doc["presets"].as_array_mut().unwrap().insert(0, desk());
    assert!(lower(&doc).unwrap_err().contains("earlier record preset"));

    // Opting out of discard-all adds no action, entity or kind.
    let mut d = desk();
    d["discard_all"] = json!(false);
    let world: Value = serde_json::from_slice(&lower(&with_desk(d)).unwrap()).unwrap();
    assert!(
        !world["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == "board_discard_all")
    );
    assert!(
        !world["entities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["id"] == "board_desk")
    );

    assert_eq!(
        lower(&with_desk(desk())).unwrap(),
        lower(&with_desk(desk())).unwrap()
    );
}

#[test]
fn record_names_titles_and_value_names_are_literal_in_core_templates() {
    let mut doc: Value = serde_json::from_slice(SOURCE).unwrap();
    let relay = doc["presets"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|p| p["id"] == "relay")
        .unwrap();
    relay["name"] = json!("Relay {panel.trip}");
    relay["title"] = json!("Bay }{");
    relay["values"][0]["name"] = json!("{isolated}");
    let mut d = desk();
    d["records"] = json!(["relay"]);
    doc["presets"].as_array_mut().unwrap().push(d);
    let bytes = lower(&doc).unwrap();
    let mut s = Session::new(compile_world_bytes(&bytes).unwrap(), 42);
    // Default refusal text carries the full name; it must print verbatim.
    match s.step(act("relay_commit")) {
        StepOutcome::Refused(r) => assert_eq!(
            r.message,
            "There is no pending draft for Relay {panel.trip} (Bay }{)."
        ),
        other => panic!("expected refusal: {other:?}"),
    }
    // Drafting the official value prints the escaped value name.
    let StepOutcome::Committed { narrative, .. } = s.step(act("relay_draft_isolated")) else {
        panic!("draft refused");
    };
    assert_eq!(
        narrative,
        ["Relay {panel.trip} (Bay }{) is already officially {isolated}."]
    );
    assert!(
        texts(&s, "board_ledger")[0]
            .1
            .starts_with("Relay {panel.trip} — Bay }{: ")
    );
}
