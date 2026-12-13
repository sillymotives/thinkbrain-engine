//! PALIMPSEST-002 T3: Errata desk read-only purity, atomic multi-draft discard, and
//! save/restore and visibility invariants, against the committed Errata fixtures.
use super::{Adapter, Resolution, play};
use serde_json::Value;
use std::io::Cursor;
use thinkbrain_core::{CompiledWorld, Event, Session, StepOutcome, compile_world_bytes};

const WORLD: &[u8] = include_bytes!("../../../../fixtures/errata/world.json");
const GRAMMAR: &[u8] = include_bytes!("../../../../fixtures/errata/grammar.json");
const ORACLE: &[u8] = include_bytes!("../../../../fixtures/errata/oracle.json");
const RECORDS: [&str; 5] = ["rec101", "rec102", "rec103", "rec104", "rec105"];

/// Commands that must never dispatch a Core event in any state: read routes and diagnostics.
const READ_ONLY: &[&str] = &[
    "ledger",
    "records",
    "read ledger",
    "check ledger",
    "diff",
    "changes",
    "audit",
    "show diff",
    "notebook",
    "insights",
    "deductions",
    "help",
    "?",
    "history",
    "blorp",
    "amend",
    "amend bridge",
    "amend bridge to purple",
    "amend zzz to sound",
    "redact",
    "redact zzz",
    "restore",
    "restore zzz",
    "stamp zzz",
    "take zzz",
    "inspect zzz",
];

/// Record inspection is a fallback read: where a visible item or scenery answers to the
/// same words, that inspection wins (as in Python), and nothing else may dispatch.
const RECORD_INSPECT: &[&str] = &[
    "inspect bridge",
    "examine sluice",
    "x lamps",
    "look at annex",
    "inspect rec-105",
];

fn world() -> CompiledWorld {
    compile_world_bytes(WORLD).unwrap()
}

fn adapter() -> Adapter {
    Adapter::compile(WORLD, GRAMMAR).unwrap()
}

fn act(id: &str) -> Event {
    Event::PlayerAction {
        action_id: id.to_owned(),
        bindings: Default::default(),
    }
}

fn walkthroughs() -> Vec<(String, u64, Vec<String>)> {
    let oracle: Value = serde_json::from_slice(ORACLE).unwrap();
    oracle["walkthroughs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            let commands = w["steps"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| row["skip"].is_null())
                .map(|row| row["command"].as_str().unwrap().to_owned())
                .collect();
            (
                w["name"].as_str().unwrap().to_owned(),
                w["seed"].as_u64().unwrap(),
                commands,
            )
        })
        .collect()
}

fn pending(session: &Session) -> Vec<String> {
    let debug = serde_json::to_value(session.inspect_debug()).unwrap();
    RECORDS
        .iter()
        .map(|r| debug["props"][format!("{r}_record")]["pending"]["value"].to_string())
        .collect()
}

fn play_transcript(session: &mut Session, adapter: &Adapter, commands: &[String]) -> String {
    let mut input = Cursor::new(format!("{}\nq\n", commands.join("\n")).into_bytes());
    let mut out = Vec::new();
    let _ = play(&mut input, &mut out, session, adapter).unwrap();
    String::from_utf8(out).unwrap()
}

/// At every walkthrough checkpoint, read routes and diagnostics resolve without an event, and
/// interleaving them through the real `play` loop changes neither state, step nor RNG.
#[test]
fn read_only_commands_never_dispatch_or_mutate_across_walkthroughs() {
    let adapter = adapter();
    for (name, seed, commands) in walkthroughs() {
        let mut session = Session::new(world(), seed);
        for command in &commands {
            let obs = session.observe().unwrap();
            for phrase in READ_ONLY {
                let resolved = adapter.resolve(phrase, &obs);
                assert!(
                    !matches!(resolved, Resolution::Event(_)),
                    "{name}: `{phrase}` dispatched {resolved:?} before `{command}`"
                );
            }
            for phrase in RECORD_INSPECT {
                if let Resolution::Event(Event::PlayerAction { action_id, .. }) =
                    adapter.resolve(phrase, &obs)
                {
                    assert!(
                        ["inspect_scenery", "inspect_item"].contains(&action_id.as_str()),
                        "{name}: `{phrase}` dispatched {action_id}"
                    );
                }
            }
            if let Resolution::Event(event) = adapter.resolve(command, &obs) {
                session.step(event);
            }
        }

        let mut plain = Session::new(world(), seed);
        play_transcript(&mut plain, &adapter, &commands);
        let mut interleaved = Session::new(world(), seed);
        let mixed: Vec<String> = commands
            .iter()
            .flat_map(|c| READ_ONLY.iter().map(|r| (*r).to_owned()).chain([c.clone()]))
            .collect();
        play_transcript(&mut interleaved, &adapter, &mixed);
        assert_eq!(
            plain.export_snapshot_json().unwrap(),
            interleaved.export_snapshot_json().unwrap(),
            "{name}: read-only commands changed state, step or RNG"
        );
        assert_eq!(plain.inspect_debug(), interleaved.inspect_debug(), "{name}");
    }
}

/// `discard all` is one atomic Core transition: refused with nothing pending (no state, step
/// or RNG change), and otherwise clears every pending draft in a single committed step.
#[test]
fn discard_all_is_atomic_for_empty_single_and_multiple_drafts() {
    let adapter = adapter();
    let mut session = Session::new(world(), 101);
    let obs = session.observe().unwrap();
    assert_eq!(
        adapter.resolve("discard all", &obs),
        Resolution::Event(act("desk_discard_all"))
    );

    // Empty: refused, fully rolled back.
    let before = session.export_snapshot_json().unwrap();
    match session.step(act("desk_discard_all")) {
        StepOutcome::Refused(r) => {
            assert_eq!(r.message, "There are no pending drafts to discard.");
        }
        other => panic!("expected refusal, got {other:?}"),
    }
    assert_eq!(session.export_snapshot_json().unwrap(), before);

    // Single draft.
    assert!(matches!(
        session.step(act("rec101_draft_sound")),
        StepOutcome::Committed { .. }
    ));
    let official = official_values(&session);
    let StepOutcome::Committed {
        step, narrative, ..
    } = session.step(act("desk_discard_all"))
    else {
        panic!("single discard refused");
    };
    assert_eq!(step.0, 2);
    assert_eq!(narrative, ["Discarded 1 pending draft(s)."]);
    assert!(pending(&session).iter().all(|p| p == "\"none\""));
    assert_eq!(official_values(&session), official);

    // Every record drafted at once.
    for draft in [
        "rec101_draft_redacted",
        "rec102_draft_open",
        "rec103_draft_bright",
        "rec104_draft_open",
        "rec105_draft_public_commons",
    ] {
        assert!(
            matches!(session.step(act(draft)), StepOutcome::Committed { .. }),
            "{draft}"
        );
    }
    assert!(pending(&session).iter().all(|p| p != "\"none\""));
    let StepOutcome::Committed {
        step, narrative, ..
    } = session.step(act("desk_discard_all"))
    else {
        panic!("multiple discard refused");
    };
    assert_eq!(step.0, 8, "one committed step for the whole discard");
    assert_eq!(narrative, ["Discarded 5 pending draft(s)."]);
    assert!(pending(&session).iter().all(|p| p == "\"none\""));
    assert_eq!(official_values(&session), official);

    // Save/restore round trip preserves the post-discard state exactly.
    let saved = session.export_snapshot_json().unwrap();
    let mut restored = Session::new(world(), 7);
    restored.restore_snapshot_bytes(saved.as_bytes()).unwrap();
    assert_eq!(restored.export_snapshot_json().unwrap(), saved);
    assert_eq!(restored.observe().unwrap(), session.observe().unwrap());
    assert!(matches!(
        restored.step(act("desk_discard_all")),
        StepOutcome::Refused(_)
    ));
    assert_eq!(restored.export_snapshot_json().unwrap(), saved);
}

fn official_values(session: &Session) -> Vec<String> {
    let debug = serde_json::to_value(session.inspect_debug()).unwrap();
    RECORDS
        .iter()
        .map(|r| debug["props"][format!("{r}_record")]["official"]["value"].to_string())
        .collect()
}

/// Read output never exposes internal entity, action or view identifiers.
#[test]
fn desk_reads_never_print_internal_identifiers() {
    let adapter = adapter();
    let world_json: Value = serde_json::from_slice(WORLD).unwrap();
    let mut hidden: Vec<String> = world_json["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .chain(
            world_json["actions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a["id"].as_str().unwrap().to_owned()),
        )
        .filter(|id| id.contains('_'))
        .collect();
    hidden.sort();
    for (name, seed, commands) in walkthroughs() {
        let mut session = Session::new(world(), seed);
        for command in &commands {
            let obs = session.observe().unwrap();
            for phrase in READ_ONLY
                .iter()
                .chain(RECORD_INSPECT)
                .chain(&["stamp", "discard"])
            {
                if let Resolution::Display(lines) = adapter.resolve(phrase, &obs) {
                    for line in &lines {
                        for id in &hidden {
                            assert!(
                                !line.contains(id.as_str()),
                                "{name}: `{phrase}` printed {id}: {line}"
                            );
                        }
                    }
                }
            }
            if let Resolution::Event(event) = adapter.resolve(command, &obs) {
                session.step(event);
            }
        }
    }
}
