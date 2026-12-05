//! Second Pint: independent expected outcomes from the pinned Python conformance slice.
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use thinkbrain_core::{Event, Session, StepOutcome, compile_world_bytes};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/second_pint")
        .join(name)
}

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_thinkbrain"))
}

fn core() -> Vec<u8> {
    let output = cli()
        .arg("compile")
        .arg(fixture("secret.json"))
        .arg("--emit-core")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn event(id: &str, bindings: &[(&str, &str)]) -> Event {
    Event::PlayerAction {
        action_id: id.to_owned(),
        bindings: bindings
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
    }
}

fn play(input: &str) -> String {
    let mut child = cli()
        .arg("play-text")
        .arg(fixture("secret.json"))
        .arg("--aliases")
        .arg(fixture("aliases.json"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let Output {
        status,
        stdout,
        stderr,
    } = child.wait_with_output().unwrap();
    assert!(status.success(), "{}", String::from_utf8_lossy(&stderr));
    let transcript = String::from_utf8(stdout).unwrap();
    assert!(!transcript.contains("Limit:"), "{transcript}");
    assert!(!transcript.contains("Observation could not be displayed."));
    transcript
}

fn contains_all(text: &str, needles: &[&str]) {
    for needle in needles {
        assert!(text.contains(needle), "missing {needle:?}: {text}");
    }
}

const WIN: &str =
    "drink\nnorth\ntake torch\nuse key\nnorth\npound chest\neast\nfight raiders\ntake treasure\n";

#[test]
fn complete_treasure_route_and_principal_deaths() {
    let win = play(WIN);
    contains_all(
        &win,
        &[
            "One drink, one favour",
            "The iron door groans open",
            "pound it like a gorilla",
            "raiders leap",
            "very tense picnic",
            "You win.",
            "The adventure has ended.",
        ],
    );
    assert!(!win.contains("Command not understood."));
    for (script, needle) in [
        ("drink\nnorth\ntake coin\nsouth\ndrink\n", "A second drink"),
        (
            "drink\nnorth\nuse key\nnorth\n",
            "The cave is black as a grave.",
        ),
        (
            "drink\nnorth\ntake torch\nuse key\nnorth\nuse torch\n",
            "smoke and darkness",
        ),
        ("east\nfight raiders\n", "They cut you down"),
        ("fight bartender\n", "bar towel"),
    ] {
        let text = play(script);
        contains_all(&text, &[needle, "The adventure has ended."]);
        assert!(!text.contains("Command not understood."));
    }
}

#[test]
fn blocked_moves_and_treasure_attempts_are_atomic() {
    let bytes = core();
    assert_eq!(bytes, core());
    let world = compile_world_bytes(&bytes).unwrap();
    let mut session = Session::new(world, 42);
    assert!(matches!(
        session.step(event("move", &[("exit", "tavern_north")])),
        StepOutcome::Committed { .. }
    ));
    let before = session.export_snapshot_json().unwrap();
    let blocked = session.step(event("move", &[("exit", "cellar_east")]));
    assert!(matches!(blocked, StepOutcome::Refused(r) if r.message.contains("need the key")));
    assert_eq!(before, session.export_snapshot_json().unwrap());
    assert!(matches!(
        session.step(event("move", &[("exit", "cellar_south")])),
        StepOutcome::Committed { .. }
    ));
    assert!(matches!(
        session.step(event("move", &[("exit", "tavern_east")])),
        StepOutcome::Committed { .. }
    ));
    let before = session.export_snapshot_json().unwrap();
    let guarded = session.step(event("take", &[("item", "hidden_treasure")]));
    assert!(
        matches!(guarded, StepOutcome::Refused(r) if r.message.contains("Deal with them first"))
    );
    assert_eq!(before, session.export_snapshot_json().unwrap());
}

#[test]
fn optional_experiments_do_not_advertise_or_probe_absent_targets() {
    let initial = play("speak kai\nunknown command\nq\n");
    assert_eq!(initial.matches("Command not understood.").count(), 2);
    assert!(!initial.contains("Committed step"));
    assert!(!initial.contains("Lick"));
    let text = play(
        "steal from bartender\nsteal from bartender\nspeak bartender\n\
         north\ntake torch\nsouth\nuse torch on bartender\ndrink bartender\nq\n",
    );
    contains_all(
        &text,
        &[
            "I was WEARING that",
            "You already stole his left boot",
            "My boot.",
            "freezing for twenty years",
            "you want a straw?",
        ],
    );
    assert!(!text.contains("Command not understood."));
}

const CURIOSITY: &str = "inspect chair\nlick wall\npet bartender\n\
north\ninspect cask\nkick wall\nsit on stairs\nsouth\neast\ninspect tree\nlick mud\n";

#[test]
fn curiosity_reveal_and_both_endings() {
    let prefix = play(&format!("{CURIOSITY}look\nq\n"));
    assert!(!prefix.contains("statistically interesting"));
    let reveal = play(&format!("{CURIOSITY}west\nspeak kai\nspeak kai\nq\n"));
    contains_all(
        &reveal,
        &["statistically interesting", "Observe. Advise when asked."],
    );
    assert!(!reveal.contains("Command not understood."));
    for (choice, expected) in [
        ("leave", "You leave with the relic."),
        ("leave with kai", "Further research, then."),
    ] {
        let text = play(&format!(
            "{CURIOSITY}west\nspeak kai\nspeak kai\n{WIN}{choice}\n"
        ));
        contains_all(
            &text,
            &[
                expected,
                "You can: leave or leave with kai.",
                "The adventure has ended.",
            ],
        );
        assert!(!text.contains("Command not understood."));
    }
}

#[test]
fn deterministic_replay_through_restore_includes_wandering() {
    let bytes = core();
    let world = compile_world_bytes(&bytes).unwrap();
    let mut a = Session::new(world.clone(), 42);
    let mut b = Session::new(world, 42);
    let events = [
        event("inspect", &[("target", "chair")]),
        event("lick", &[("target", "tavern_wall")]),
        event("pet", &[("target", "bartender")]),
        event("move", &[("exit", "tavern_north")]),
        event("inspect", &[("target", "cask")]),
        event("kick", &[("target", "cellar_wall")]),
        event("sit", &[("target", "stairs")]),
        event("move", &[("exit", "cellar_south")]),
        event("move", &[("exit", "tavern_east")]),
        event("inspect", &[("target", "tree")]),
        event("lick", &[("target", "mud")]),
        event("move", &[("exit", "forest_west")]),
        event("move", &[("exit", "tavern_north")]),
        event("move", &[("exit", "cellar_south")]),
        event("move", &[("exit", "tavern_east")]),
    ];
    for e in events {
        let expected = a.step(e.clone());
        assert!(matches!(expected, StepOutcome::Committed { .. }));
        assert_eq!(expected, b.step(e));
        assert_eq!(a.observe().unwrap(), b.observe().unwrap());
        let snapshot = a.export_snapshot_json().unwrap();
        assert_eq!(snapshot, b.export_snapshot_json().unwrap());
        b.restore_snapshot_bytes(snapshot.as_bytes()).unwrap();
    }
    let state: serde_json::Value =
        serde_json::from_str(&a.export_snapshot_json().unwrap()).unwrap();
    assert_eq!(state["props"]["player"]["kai_introduced"], true);
    assert_eq!(state["props"]["player"]["kai_moves"], "3");
}

fn production_inventory() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../fixtures/last_orders/production_inventory.json"
    ))
    .unwrap()
}

fn room_text(session: &Session) -> String {
    let observation = session.observe().unwrap();
    let view = observation
        .views
        .iter()
        .find(|view| view.id == "scene")
        .unwrap();
    view.sections
        .iter()
        .filter_map(|section| match section {
            thinkbrain_core::ObservedSection::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn last_orders_production_metadata_and_topology() {
    let inventory = production_inventory();
    let authored: serde_json::Value =
        serde_json::from_slice(&std::fs::read(fixture("secret.json")).unwrap()).unwrap();
    assert_eq!(authored["world_id"], "secret_last_orders");
    let entities = authored["core"]["entities"].as_array().unwrap();
    let edges = authored["core"]["initial_relations"].as_array().unwrap();
    let session = Session::new(compile_world_bytes(&core()).unwrap(), 42);
    let snapshot: serde_json::Value =
        serde_json::from_str(&session.export_snapshot_json().unwrap()).unwrap();
    for (kind, group, count) in [
        ("Room", "rooms", 5),
        ("Item", "items", 6),
        ("Character", "characters", 4),
    ] {
        let mut seen = 0;
        for entity in entities.iter().filter(|entity| entity["kind"] == kind) {
            let id = entity["id"].as_str().unwrap();
            for prop in ["name", "description"] {
                assert_eq!(
                    snapshot["props"][id][prop], inventory[group][id][prop],
                    "{kind} {id}.{prop}"
                );
            }
            seen += 1;
        }
        assert_eq!(seen, count);
    }
    assert_eq!(inventory["items"].as_object().unwrap().len(), 10);
    assert_eq!(inventory["characters"].as_object().unwrap().len(), 5);
    let mut exit_count = 0;
    for (room, spec) in inventory["rooms"].as_object().unwrap() {
        for (direction, destination) in spec["exits"].as_object().unwrap() {
            let matches: Vec<_> = entities
                .iter()
                .filter(|entity| {
                    entity["kind"] == "Exit"
                        && entity["props"]["name"] == direction.as_str()
                        && edges.iter().any(|edge| {
                            edge["rel"] == "exit_from"
                                && edge["from"] == entity["id"]
                                && edge["to"] == room.as_str()
                        })
                        && edges.iter().any(|edge| {
                            edge["rel"] == "exit_to"
                                && edge["from"] == entity["id"]
                                && edge["to"] == *destination
                        })
                })
                .collect();
            assert_eq!(matches.len(), 1, "{room} {direction}");
            exit_count += 1;
        }
    }
    assert_eq!(exit_count, 8);
    assert_eq!(
        entities
            .iter()
            .filter(|entity| entity["kind"] == "Exit")
            .count(),
        exit_count
    );
}

#[test]
fn last_orders_observation_owns_contextual_room_prose() {
    let inventory = production_inventory();
    let world = compile_world_bytes(&core()).unwrap();
    let mut session = Session::new(world, 42);
    let tavern = inventory["rooms"]["tavern"]["description"]
        .as_str()
        .unwrap();
    let cellar = inventory["rooms"]["root_cellar"]["description"]
        .as_str()
        .unwrap();
    assert!(room_text(&session).contains(tavern));
    for e in [
        event("drink", &[]),
        event("move", &[("exit", "tavern_north")]),
    ] {
        assert!(matches!(session.step(e), StepOutcome::Committed { .. }));
    }
    assert!(room_text(&session).contains(cellar));
    assert!(matches!(
        session.step(event("take", &[("item", "torch")])),
        StepOutcome::Committed { .. }
    ));
    assert!(room_text(&session).contains("One torch bracket is conspicuously empty."));
    assert!(matches!(
        session.step(event("use_key", &[("item", "old_key")])),
        StepOutcome::Committed { .. }
    ));
    assert!(
        room_text(&session).contains(
            inventory["rooms"]["cave_entrance"]["description"]
                .as_str()
                .unwrap()
        )
    );
    assert!(matches!(
        session.step(event("move", &[("exit", "mouth_west")])),
        StepOutcome::Committed { .. }
    ));
    let text = room_text(&session);
    assert!(text.contains("the iron door stands open to the east"));
    assert!(text.contains("One torch bracket is conspicuously empty."));
    assert!(!text.contains("a locked iron door waits"));
    assert!(matches!(
        session.step(event("move", &[("exit", "cellar_south")])),
        StepOutcome::Committed { .. }
    ));
    assert!(matches!(
        session.step(event(
            "use_on",
            &[("item", "torch"), ("target", "bartender")]
        )),
        StepOutcome::Committed { .. }
    ));
    assert!(
        room_text(&session)
            .contains("Smoke hangs under the rafters and the room smells strongly of hot wool.")
    );
    let transcript = play("drink\nnorth\ntake torch\nuse key\nwest\nsouth\nq\n");
    contains_all(
        &transcript,
        &[
            "the iron door stands open to the east",
            "One torch bracket is conspicuously empty.",
        ],
    );
    assert!(!transcript.contains("Command not understood."));
}
