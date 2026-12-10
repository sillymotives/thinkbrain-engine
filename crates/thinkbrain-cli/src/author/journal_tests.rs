//! Journal preset: Python parity, ring retention, overflow, rollback, restore,
//! validation and visibility.
use super::journal::inspect::{JournalEntry, TurnMap, journal_entries, journal_sequence};
use super::{Limits, emit_core};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};
use thinkbrain_core::{Event, Session, StepOutcome, compile_world_bytes};

const ORACLE: &[u8] = include_bytes!("../../../../fixtures/authoring/journal_parity_oracle.json");
const J: &str = "registry";

/// The oracle's hydro registry, reduced to what history depends on: two
/// journalled records with badge guards. REG-03, tokens and the tunnel ripple
/// write no history in the oracle trace and are left out.
fn hydro(capacity: usize, max_sequence: i64) -> Value {
    let guard = json!({
        "deny_when": {"op": "prop_eq", "entity": "badge", "prop": "held", "value": false},
        "text": "You need the Operator Badge."
    });
    let record = |id: &str, initial: &str, values: &[&str]| {
        json!({
            "kind": "record", "id": id, "initial": initial, "max_revisions": 100,
            "journal": J, "discover_when": {"op": "true"},
            "values": values.iter().map(|v| json!({"id": v})).collect::<Vec<_>>(),
            "commit_guards": [guard]
        })
    };
    json!({
        "schema_version": "thinkbrain-author-exp-1",
        "world_id": "hydro_registry",
        "core": {
            "kinds": {"Item": {"properties": {"held": {"type": "bool", "default": false}}}},
            "entities": [{"id": "badge", "kind": "Item"}],
            "actions": [{
                "id": "take_badge", "label": "take badge", "params": {},
                "allow_when": {"op": "true"}, "discover_when": {"op": "true"},
                "rules": [{"effects": [
                    {"op": "set_prop", "entity": "badge", "prop": "held", "value": true}
                ]}]
            }]
        },
        "presets": [
            {"kind": "journal", "id": J, "capacity": capacity, "max_sequence": max_sequence},
            record("reg01", "condemned", &["condemned", "sound", "redacted"]),
            record("reg02", "closed", &["closed", "open", "redacted"])
        ]
    })
}

fn lower(doc: &Value) -> Result<Vec<u8>, String> {
    emit_core(&serde_json::to_vec(doc).unwrap(), &Limits::default())
}

fn session_for(doc: &Value) -> Session {
    Session::new(compile_world_bytes(&lower(doc).unwrap()).unwrap(), 40)
}

fn step(s: &mut Session, id: &str) -> StepOutcome {
    s.step(Event::PlayerAction {
        action_id: id.to_owned(),
        bindings: BTreeMap::new(),
    })
}

fn commit(s: &mut Session, id: &str) {
    let outcome = step(s, id);
    assert!(
        matches!(outcome, StepOutcome::Committed { .. }),
        "{id}: {outcome:?}"
    );
}

/// Python command -> Core action. `None`: the command never reaches Core
/// (observation or an unknown verb), but it is still a Python turn.
fn action(command: &str) -> Option<&'static str> {
    Some(match command {
        "stamp spillway" => "reg01_commit",
        "amend spillway to sound" => "reg01_draft_sound",
        "redact spillway" => "reg01_draft_redacted",
        "restore spillway" => "reg01_restore",
        "take badge" => "take_badge",
        "amend valve to open" => "reg02_draft_open",
        "amend valve to closed" => "reg02_draft_closed",
        "stamp valve" => "reg02_commit",
        "discard valve" => "reg02_discard",
        "look" | "dance" => return None,
        other => panic!("unmapped oracle command {other:?}"),
    })
}

fn python_record(id: &str) -> &'static str {
    match id {
        "reg01" => "REG-01",
        "reg02" => "REG-02",
        other => panic!("unknown record {other}"),
    }
}

/// Every committed step of the trace, as (turn, record, from, to, revision).
type Row = (u64, String, String, String, i64);

fn project(entries: &[JournalEntry], turns: &TurnMap) -> Vec<Row> {
    entries
        .iter()
        .map(|e| {
            (
                turns.turn(e.sequence).expect("host saw every commit"),
                python_record(&e.record).to_owned(),
                e.from.to_uppercase(),
                e.to.to_uppercase(),
                e.revision,
            )
        })
        .collect()
}

fn oracle_rows(history: &Value) -> Vec<Row> {
    history
        .as_array()
        .unwrap()
        .iter()
        .map(|h| {
            (
                h["turn"].as_u64().unwrap(),
                h["record"].as_str().unwrap().to_owned(),
                h["from"].as_str().unwrap().to_owned(),
                h["to"].as_str().unwrap().to_owned(),
                h["revision"].as_i64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn history_matches_frozen_python_oracle_with_host_turns() {
    let oracle: Value = serde_json::from_slice(ORACLE).unwrap();
    assert_eq!(
        oracle["oracle"],
        "sillymotives/think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233"
    );
    let runs = oracle["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2);
    for run in runs {
        let cap = usize::try_from(run["history_cap"].as_u64().unwrap()).unwrap();
        let mut s = session_for(&hydro(cap, 1_000));
        let mut turns = TurnMap::default();
        let mut turn = 0_u64;
        for expected in run["steps"].as_array().unwrap() {
            let command = expected["command"].as_str().unwrap();
            // Python counts every command with a verb as a turn.
            turn += 1;
            assert_eq!(expected["turn"].as_u64().unwrap(), turn, "{command}");
            if let Some(id) = action(command) {
                let _ = step(&mut s, id);
            }
            turns.record(&s, J, turn);
            let entries = journal_entries(&s, J);
            assert!(entries.len() <= cap);
            assert_eq!(
                project(&entries, &turns),
                oracle_rows(&expected["history"]),
                "cap {cap}, turn {turn}: {command}"
            );
            assert_eq!(
                journal_sequence(&s, J),
                expected["total_commits"].as_i64().unwrap(),
                "sequence equals Python total commits at turn {turn}"
            );
        }
        // Core's step counts only committed events; Python's turn counts every
        // command. The difference is why turn is mapped by the host.
        let step = s.inspect_debug().step.0;
        assert!(step < turn, "core step {step} vs python turn {turn}");
    }
}

#[test]
fn ring_retains_latest_entries_in_order_across_wraps() {
    for capacity in [1, 3, 64] {
        let mut s = session_for(&hydro(capacity, 1_000));
        commit(&mut s, "take_badge");
        let mut model: VecDeque<JournalEntry> = VecDeque::new();
        let mut revisions = BTreeMap::from([("reg01", 0), ("reg02", 0)]);
        let mut official = BTreeMap::from([("reg01", "condemned"), ("reg02", "closed")]);
        let domains = BTreeMap::from([
            ("reg01", ["condemned", "sound", "redacted"]),
            ("reg02", ["closed", "open", "redacted"]),
        ]);
        let mut cursor = BTreeMap::from([("reg01", 0_usize), ("reg02", 0_usize)]);
        for sequence in 1..=i64::try_from(3 * capacity + 2).unwrap() {
            // Alternate records; always draft a value other than the official one.
            let record = if sequence % 2 == 1 { "reg01" } else { "reg02" };
            let at = cursor.get_mut(record).unwrap();
            *at = (*at + 1) % 3;
            let value = domains[record][*at];
            commit(&mut s, &format!("{record}_draft_{value}"));
            commit(&mut s, &format!("{record}_commit"));
            let revision = revisions.get_mut(record).unwrap();
            *revision += 1;
            model.push_back(JournalEntry {
                sequence,
                record: (*record).to_owned(),
                from: official[record].to_owned(),
                to: (*value).to_owned(),
                revision: *revision,
            });
            official.insert(record, value);
            if model.len() > capacity {
                model.pop_front();
            }
            assert_eq!(journal_entries(&s, J), Vec::from(model.clone()));
        }
    }
}

#[test]
fn sequence_overflow_refuses_the_whole_commit() {
    let mut s = session_for(&hydro(4, 2));
    commit(&mut s, "take_badge");
    for value in ["sound", "redacted"] {
        commit(&mut s, &format!("reg01_draft_{value}"));
        commit(&mut s, "reg01_commit");
    }
    commit(&mut s, "reg02_draft_open");
    let before = s.export_snapshot_json().unwrap();
    let debug = s.inspect_debug();
    // Overflow uses the counter's reject policy: a scrubbed player refusal.
    assert!(matches!(
        step(&mut s, "reg02_commit"),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    assert_eq!(s.inspect_debug(), debug);
    assert_eq!(journal_sequence(&s, J), 2);
}

#[test]
fn rejected_ripple_discards_the_appended_entry() {
    let mut doc = hydro(2, 100);
    doc["presets"][1]["values"][1]["on_commit"] =
        json!([{"op": "reject", "code": "ripple", "text": "The spillway refuses."}]);
    let mut s = session_for(&doc);
    commit(&mut s, "take_badge");
    commit(&mut s, "reg02_draft_open");
    commit(&mut s, "reg02_commit");
    commit(&mut s, "reg01_draft_sound");
    let before = s.export_snapshot_json().unwrap();
    let entries = journal_entries(&s, J);
    assert!(matches!(
        step(&mut s, "reg01_commit"),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    assert_eq!(journal_entries(&s, J), entries);
    assert_eq!(journal_sequence(&s, J), 1);
}

#[test]
fn restore_mid_ring_continues_identically() {
    let doc = hydro(3, 100);
    let bytes = lower(&doc).unwrap();
    let mut s = Session::new(compile_world_bytes(&bytes).unwrap(), 40);
    commit(&mut s, "take_badge");
    let plan = [
        ("reg01", "sound"),
        ("reg02", "open"),
        ("reg01", "redacted"),
        ("reg02", "closed"),
    ];
    for (record, value) in &plan {
        commit(&mut s, &format!("{record}_draft_{value}"));
        commit(&mut s, &format!("{record}_commit"));
    }
    let saved = s.export_snapshot_json().unwrap();
    let mut r = Session::new(compile_world_bytes(&bytes).unwrap(), 40);
    r.restore_snapshot_bytes(saved.as_bytes()).unwrap();
    assert_eq!(r.inspect_debug(), s.inspect_debug());
    assert_eq!(journal_entries(&r, J), journal_entries(&s, J));
    for session in [&mut s, &mut r] {
        commit(session, "reg01_draft_condemned");
        commit(session, "reg01_commit");
    }
    assert_eq!(journal_entries(&r, J), journal_entries(&s, J));
    assert_eq!(
        r.export_snapshot_json().unwrap(),
        s.export_snapshot_json().unwrap()
    );
}

#[test]
fn journal_is_not_player_visible() {
    let mut s = session_for(&hydro(2, 100));
    commit(&mut s, "take_badge");
    commit(&mut s, "reg01_draft_sound");
    commit(&mut s, "reg01_commit");
    let observed = serde_json::to_string(&s.observe().unwrap()).unwrap();
    assert!(!observed.contains("journal"), "{observed}");
}

#[test]
fn lowering_is_deterministic_and_validated() {
    let doc = hydro(4, 50);
    assert_eq!(lower(&doc).unwrap(), lower(&doc).unwrap());
    let core: Value = serde_json::from_slice(&lower(&doc).unwrap()).unwrap();
    assert_eq!(core["blocks"].as_object().unwrap().len(), 2);
    assert_eq!(
        core["entities"].as_array().unwrap().len(),
        1 + 1 + 4 + 2,
        "badge, control, four slots, two record states"
    );

    let error = |doc: &Value| lower(doc).unwrap_err();
    // Journal declared after the record that names it.
    let mut late = doc.clone();
    let presets = late["presets"].as_array_mut().unwrap();
    let journal = presets.remove(0);
    presets.push(journal);
    assert!(
        error(&late).contains("earlier journal preset"),
        "{}",
        error(&late)
    );
    // Unknown journal.
    let mut unknown = doc.clone();
    unknown["presets"][1]["journal"] = json!("ledger");
    assert!(error(&unknown).contains("earlier journal preset"));
    // A record ID is not a journal, even if declared earlier.
    let mut not_journal = doc.clone();
    not_journal["presets"][2]["journal"] = json!("reg01");
    assert!(error(&not_journal).contains("earlier journal preset"));
    for (capacity, max_sequence) in [(0, 10), (1_000, 10), (2, 0), (2, -1)] {
        let mut bad = doc.clone();
        bad["presets"][0]["capacity"] = json!(capacity);
        bad["presets"][0]["max_sequence"] = json!(max_sequence);
        assert!(lower(&bad).is_err(), "{capacity}/{max_sequence}");
    }
    let mut extra = doc.clone();
    extra["presets"][0]["visible"] = json!(true);
    assert!(lower(&extra).is_err());
    // Too many slots for the admission tier is refused, not truncated.
    assert!(
        error(&hydro(300, 10)).contains("entities"),
        "{}",
        error(&hydro(300, 10))
    );
    // A record without a journal generates no block.
    let mut plain = doc;
    plain["presets"][1]
        .as_object_mut()
        .unwrap()
        .remove("journal");
    plain["presets"][2]
        .as_object_mut()
        .unwrap()
        .remove("journal");
    let core: Value = serde_json::from_slice(&lower(&plain).unwrap()).unwrap();
    assert!(core.get("blocks").is_none());
}

#[test]
fn rejected_ripple_over_an_occupied_wrapped_slot_keeps_the_old_entry() {
    // GEM-030: capacity 2, three commits first, so the cursor points at an occupied slot.
    let mut doc = hydro(2, 100);
    doc["presets"][1]["values"][1]["on_commit"] =
        json!([{"op": "reject", "code": "ripple", "text": "The spillway refuses."}]);
    let mut s = session_for(&doc);
    commit(&mut s, "take_badge");
    for value in ["open", "closed", "open"] {
        commit(&mut s, &format!("reg02_draft_{value}"));
        commit(&mut s, "reg02_commit");
    }
    commit(&mut s, "reg01_draft_sound");
    let before = s.export_snapshot_json().unwrap();
    let entries = journal_entries(&s, J);
    assert_eq!(entries.len(), 2);
    assert_eq!(
        entries[0].sequence, 2,
        "slot holding sequence 2 is the next to be overwritten"
    );
    assert!(matches!(
        step(&mut s, "reg01_commit"),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);
    assert_eq!(journal_entries(&s, J), entries);
}

#[test]
fn journalled_records_keep_authored_blocks_and_respect_max_blocks() {
    let mut doc = hydro(2, 100);
    doc["core"]["blocks"] = json!({"chime": {"params": {}, "effects": [
        {"op": "emit", "text": "Chime."}
    ]}});
    doc["core"]["actions"][0]["rules"][0]["effects"]
        .as_array_mut()
        .unwrap()
        .push(json!({"op": "call", "block": "chime", "args": {}}));
    let core: Value = serde_json::from_slice(&lower(&doc).unwrap()).unwrap();
    let blocks = core["blocks"].as_object().unwrap();
    assert!(blocks.contains_key("chime"));
    assert!(blocks.contains_key("reg01_journal_append"));
    assert!(blocks.contains_key("reg02_journal_append"));
    let mut s = session_for(&doc);
    let outcome = step(&mut s, "take_badge");
    assert!(
        matches!(&outcome, StepOutcome::Committed { narrative, .. } if narrative.iter().any(|l| l == "Chime.")),
        "{outcome:?}"
    );
    // Authored blocks count towards max_blocks: 63 authored + 2 journalled records > 64.
    let mut full = hydro(2, 100);
    full["core"]["blocks"] = Value::Object(
        (0..63)
            .map(|i| (format!("b{i:02}"), json!({"params": {}, "effects": []})))
            .collect(),
    );
    assert!(
        lower(&full).unwrap_err().contains("blocks"),
        "{}",
        lower(&full).unwrap_err()
    );
}

#[test]
fn turn_map_forgets_sequences_undone_by_restore() {
    let doc = hydro(4, 100);
    let mut s = session_for(&doc);
    let mut turns = TurnMap::default();
    commit(&mut s, "take_badge");
    commit(&mut s, "reg01_draft_sound");
    let early = s.export_snapshot_json().unwrap();
    commit(&mut s, "reg01_commit");
    turns.record(&s, J, 3);
    commit(&mut s, "reg02_draft_open");
    commit(&mut s, "reg02_commit");
    turns.record(&s, J, 5);
    assert_eq!((turns.turn(1), turns.turn(2)), (Some(3), Some(5)));
    // Restore to before both commits, then commit again on later host turns.
    s.restore_snapshot_bytes(early.as_bytes()).unwrap();
    turns.record(&s, J, 6);
    assert_eq!((turns.turn(1), turns.turn(2)), (None, None));
    commit(&mut s, "reg01_commit");
    turns.record(&s, J, 7);
    assert_eq!(turns.turn(1), Some(7));
}
