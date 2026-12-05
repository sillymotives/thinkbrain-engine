//! Standalone source-grounded proof: independent rotation and milestone oracle.
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use thinkbrain_core::{Event, Session, StepOutcome, compile_world_bytes};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/thirst_probe")
        .join(name)
}

fn core() -> Vec<u8> {
    let output = Command::new(env!("CARGO_BIN_EXE_thinkbrain"))
        .arg("compile")
        .arg(fixture("world.json"))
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
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect(),
    }
}

fn committed(session: &mut Session, id: &str) -> Vec<String> {
    match session.step(event(id, &[])) {
        StepOutcome::Committed { narrative, .. } => narrative,
        outcome => panic!("expected committed {id}: {outcome:?}"),
    }
}

fn snapshot(session: &Session) -> serde_json::Value {
    serde_json::from_str(&session.export_snapshot_json().unwrap()).unwrap()
}

fn owns(state: &serde_json::Value) -> bool {
    state["rels"]["contained_in"]
        .as_array()
        .unwrap()
        .contains(&serde_json::json!(["impossible_drink", "player"]))
}

const OPENINGS: [&str; 6] = [
    "You reach for a glass that is emphatically not here.",
    "You raise an imaginary pint to absolutely nobody.",
    "You stare hopefully at your empty hand.",
    "You mime taking a long drink from the surrounding atmosphere.",
    "You check the immediate area for emergency ale. Again.",
    "You perform the ancient ritual of looking thirsty at architecture.",
];
const THOUGHTS: [&str; 7] = [
    "\"Am I an alcoholic?\"",
    "\"Damn... was there something else in that first drink? Kind of want to, er... drink.\"",
    "\"This is becoming less of a request and more of a lifestyle.\"",
    "\"I do understand that drinks normally require... drinks, right?\"",
    "\"Maybe the tavern has ruined beverages everywhere else for me.\"",
    "\"I am beginning to miss that deeply suspicious ale.\"",
    "\"At some point thirst became a side quest.\"",
];

#[test]
fn thousand_attempts_match_independent_rotation_and_milestone_oracle() {
    let world = compile_world_bytes(&core()).unwrap();
    let mut session = Session::new(world.clone(), 42);
    let mut restored = Session::new(world, 42);
    assert!(committed(&mut session, "drink_impossible")[0].contains("do not have"));
    assert!(!owns(&snapshot(&session)));
    for n in 1..=1002 {
        let before = session.export_snapshot_json().unwrap();
        let lines = committed(&mut session, "drink");
        assert_eq!(lines[0], format!("Attempt {n}: {}", OPENINGS[(n - 1) % 6]));
        assert_eq!(lines[1], THOUGHTS[(n - 1) % 7]);
        assert_eq!(
            lines[2],
            "The cellar contains several liquids. Every single one is a terrible candidate."
        );
        assert_eq!(
            lines
                .iter()
                .any(|line| line.contains("[Drink obsession milestone]")),
            [5, 10, 20, 50, 100, 250, 500, 1000].contains(&n)
        );
        let state = snapshot(&session);
        assert_eq!(
            state["props"]["player"]["failed_drink_attempts"],
            n.to_string()
        );
        assert_eq!(
            state["props"]["player"]["opening_phase"],
            (n % 6).to_string()
        );
        assert_eq!(
            state["props"]["player"]["thought_phase"],
            (n % 7).to_string()
        );
        assert_eq!(owns(&state), n >= 20);
        assert!(state["ended"].is_null());
        if [5, 6, 7, 10, 19, 20, 21, 42, 50, 100, 250, 500, 1000, 1002].contains(&n) {
            restored.restore_snapshot_bytes(before.as_bytes()).unwrap();
            assert_eq!(lines, committed(&mut restored, "drink"));
            assert_eq!(
                session.export_snapshot_json().unwrap(),
                restored.export_snapshot_json().unwrap()
            );
        }
        if n == 20 {
            assert!(lines.join("\n").contains("The universe has capitulated."));
        }
        if [50, 100].contains(&n) {
            assert!(lines.join("\n").contains("valid ending"));
        }
        if n == 1000 {
            assert!(lines.join("\n").contains("Please tell me you ran scripts."));
        }
    }
    let lines = committed(&mut session, "drink_impossible");
    assert!(lines.iter().any(|line| line == "You were thirsty."));
    assert!(lines.iter().any(|line| line == "You win."));
    let state = snapshot(&session);
    assert_eq!(state["ended"], "impossible_drink");
    assert_eq!(state["props"]["player"]["victory"], true);
    assert!(!owns(&state));
}

#[test]
fn room_context_and_tavern_boundary() {
    let mut session = Session::new(compile_world_bytes(&core()).unwrap(), 42);
    for (destination, expected) in [
        ("root_cellar", "The cellar contains several liquids."),
        ("cave_entrance", "The cave entrance offers darkness"),
        ("cave_chamber", "The cave contains monsters"),
        ("forest_path", "The forest remains stubbornly unlicensed."),
    ] {
        assert!(matches!(
            session.step(event("travel_probe", &[("destination", destination)])),
            StepOutcome::Committed { .. }
        ));
        assert!(committed(&mut session, "drink")[2].contains(expected));
    }
    assert!(matches!(
        session.step(event("travel_probe", &[("destination", "tavern")])),
        StepOutcome::Committed { .. }
    ));
    let before = session.export_snapshot_json().unwrap();
    assert!(matches!(
        session.step(event("drink", &[])),
        StepOutcome::Refused(r) if r.message.contains("isolated experiment")
    ));
    assert_eq!(before, session.export_snapshot_json().unwrap());
}

#[test]
fn actual_text_route_consumes_the_awarded_drink() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_thinkbrain"))
        .arg("play-text")
        .arg(fixture("world.json"))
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
        .write_all(
            format!(
                "drink impossible\n{}drink impossible\n",
                "drink\n".repeat(20)
            )
            .as_bytes(),
        )
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    for expected in [
        "You do not have an Impossible Drink.",
        "The universe has capitulated.",
        "You were thirsty.",
        "You win.",
        "The adventure has ended.",
    ] {
        assert!(text.contains(expected), "missing {expected:?}: {text}");
    }
    assert!(!text.contains("Command not understood."));
    assert!(!text.contains("Observation could not be displayed."));
}

#[test]
fn restored_phase_boundaries_never_soft_lock_drink() {
    let world = compile_world_bytes(&core()).unwrap();
    let mut session = Session::new(world, 42);
    let initial = snapshot(&session);
    for opening in 0..6 {
        for thought in 0..7 {
            let mut edited = initial.clone();
            edited["props"]["player"]["opening_phase"] =
                serde_json::json!(opening.to_string());
            edited["props"]["player"]["thought_phase"] =
                serde_json::json!(thought.to_string());
            session
                .restore_snapshot_bytes(&serde_json::to_vec(&edited).unwrap())
                .unwrap();
            let lines = committed(&mut session, "drink");
            assert_eq!(lines[0], format!("Attempt 1: {}", OPENINGS[opening]));
            assert_eq!(lines[1], THOUGHTS[thought]);
            let state = snapshot(&session);
            assert_eq!(state["props"]["player"]["failed_drink_attempts"], "1");
            assert_eq!(
                state["props"]["player"]["opening_phase"],
                ((opening + 1) % 6).to_string()
            );
            assert_eq!(
                state["props"]["player"]["thought_phase"],
                ((thought + 1) % 7).to_string()
            );
        }
    }

    for (prop, sentinel) in [("opening_phase", "6"), ("thought_phase", "7")] {
        let mut edited = initial.clone();
        edited["props"]["player"][prop] = serde_json::json!(sentinel);
        let before = session.export_snapshot_json().unwrap();
        assert!(
            session
                .restore_snapshot_bytes(&serde_json::to_vec(&edited).unwrap())
                .is_err()
        );
        assert_eq!(before, session.export_snapshot_json().unwrap());
    }
}
