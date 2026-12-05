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
