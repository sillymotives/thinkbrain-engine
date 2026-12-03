//! Exercise the real creator executable, not only its formatting helpers.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use thinkbrain_core::{Event, Observation, Session, StepOutcome, StepOutput, compile_world_bytes};

const WORLDS: [(&str, &str); 6] = [
    (
        "fixtures/scenarios/locked_door.json",
        "fixtures/scenarios/locked_door_events.json",
    ),
    (
        "fixtures/scenarios/errant_record.json",
        "fixtures/scenarios/errant_record_events.json",
    ),
    (
        "fixtures/scenarios/the_witness.json",
        "fixtures/scenarios/the_witness_events.json",
    ),
    (
        "fixtures/authoring_trial/trial_world.json",
        "fixtures/authoring_trial/trial_events.json",
    ),
    (
        "fixtures/scenarios/merchants_stall.json",
        "fixtures/scenarios/merchants_stall_events.json",
    ),
    (
        "fixtures/scenarios/the_relay_tape.json",
        "fixtures/scenarios/the_relay_tape_events.json",
    ),
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn cli() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_thinkbrain"));
    cmd.current_dir(root());
    cmd
}

fn stdout(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("CLI emits UTF-8")
}

fn run(args: &[&str]) -> String {
    stdout(cli().args(args).output().expect("run CLI"))
}

fn play(world: &str, input: &str) -> String {
    let mut child = cli()
        .args(["play", world, "--seed", "42"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start play");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input.as_bytes())
        .expect("write choices and close stdin");
    stdout(child.wait_with_output().expect("collect play output"))
}

#[test]
fn all_six_worlds_validate_observe_and_run_in_both_formats() {
    for (world, events) in WORLDS {
        let validated: serde_json::Value =
            serde_json::from_str(&run(&["validate", world, "--json"])).unwrap();
        assert_eq!(validated["valid"], true, "{world}");
        assert!(run(&["validate", world]).starts_with("VALID "));

        let mut session = Session::new(
            compile_world_bytes(&fs::read(root().join(world)).unwrap()).unwrap(),
            42,
        );
        let initial = session.observe().unwrap();
        let observation: Observation =
            serde_json::from_str(&run(&["observe", world, "--seed", "42", "--json"])).unwrap();
        assert_eq!(observation, initial, "{world}");
        let human = run(&["observe", world, "--seed", "42"]);
        assert!(human.contains("Step 0"), "{world}");
        for view in &initial.views {
            assert!(human.contains(&view.title), "{world}: {}", view.title);
        }
        for affordance in &initial.affordances {
            assert!(human.contains(&affordance.label), "{world}");
        }

        let recorded: serde_json::Value = serde_json::from_str(&run(&[
            "run", world, "--events", events, "--seed", "42", "--json",
        ]))
        .unwrap();
        assert_eq!(
            recorded["initial_observation"],
            serde_json::to_value(initial).unwrap()
        );
        let script: Vec<Event> =
            serde_json::from_slice(&fs::read(root().join(events)).unwrap()).unwrap();
        let steps = recorded["steps"].as_array().unwrap();
        assert_eq!(steps.len(), script.len(), "{world}");
        let human = run(&["run", world, "--events", events, "--seed", "42"]);
        let mut remainder = human.as_str();
        for (index, (event, row)) in script.into_iter().zip(steps).enumerate() {
            let report = session.step_with_diagnostics(event.clone());
            assert_eq!(row["event"], serde_json::to_value(event).unwrap());
            assert_eq!(
                row["outcome"],
                serde_json::to_value(&report.outcome).unwrap(),
                "{world}"
            );
            assert_eq!(
                row["observation"],
                serde_json::to_value(session.observe().unwrap()).unwrap()
            );
            if let Some(diagnostic) = report.diagnostic {
                assert_eq!(row["diagnostic"], serde_json::to_value(diagnostic).unwrap());
            } else {
                assert!(row.get("diagnostic").is_none());
            }

            let attempt = format!("Attempt {}:", index + 1);
            let pos = remainder.find(&attempt).expect("attempt heading");
            remainder = &remainder[pos + attempt.len()..];
            // Every committed line and accessible cue appears in order, with no
            // media asset identifiers needed by a text-only player.
            for output in report.outcome.ordered_outputs() {
                let expected = match output {
                    StepOutput::Narrative { text } => text,
                    StepOutput::MediaCue(cue) => {
                        format!("[{}] {}", cue.channel.as_str(), cue.alt_text)
                    }
                };
                let pos = remainder
                    .find(&expected)
                    .unwrap_or_else(|| panic!("{world}: missing output {expected}"));
                remainder = &remainder[pos + expected.len()..];
            }
            match report.outcome {
                StepOutcome::Refused(refusal) => {
                    let expected = format!("Not completed: {}", refusal.message);
                    assert!(remainder.contains(&expected), "{world}");
                }
                StepOutcome::BudgetExceeded { message } => {
                    assert!(remainder.contains(&format!("Limit: {message}")), "{world}");
                }
                StepOutcome::Committed { .. } => {}
            }
        }
        assert!(!human.contains("StepDiagnostic"), "{world}");
        assert!(!human.contains("rng_state"), "{world}");
    }
}

#[test]
fn numbered_play_reaches_ending_without_advancing_on_invalid_input() {
    let (world, events) = WORLDS[0];
    let mut session = Session::new(
        compile_world_bytes(&fs::read(root().join(world)).unwrap()).unwrap(),
        42,
    );
    let script: Vec<Event> =
        serde_json::from_slice(&fs::read(root().join(events)).unwrap()).unwrap();
    let mut input = String::from("0\n999\nnot a number\n");
    for event in script {
        let Event::PlayerAction {
            action_id,
            bindings,
        } = &event;
        let obs = session.observe().unwrap();
        let index = obs
            .affordances
            .iter()
            .position(|a| &a.action_id == action_id && &a.bindings == bindings)
            .expect("scripted action is advertised");
        input.push_str(&(index + 1).to_string());
        input.push('\n');
        session.step(event);
    }
    assert!(session.ended().is_some());
    let transcript = play(world, &input);
    assert_eq!(transcript.matches("Invalid choice.").count(), 3);
    assert!(transcript.contains("Not completed:"));
    assert_eq!(transcript.matches("Committed step ").count(), 3);
    assert!(transcript.contains("Committed step 3."));
    assert!(transcript.contains("You reach the vault."));
    assert!(transcript.ends_with("The adventure has ended.\n"));
}

#[test]
fn play_quit_eof_and_usage_are_clean() {
    for (world, _) in WORLDS {
        let quit = play(world, "q\n");
        assert!(quit.contains("Leaving the adventure."), "{world}");
        assert!(!quit.contains("Committed step "), "{world}");
        let eof = play(world, "");
        assert!(eof.contains("End of input."), "{world}");
        assert!(!eof.contains("Committed step "), "{world}");
    }
    let invalid = cli()
        .args(["play", WORLDS[0].0, "--json"])
        .output()
        .unwrap();
    assert_eq!(invalid.status.code(), Some(2));
    let missing_seed = cli()
        .args(["play", WORLDS[0].0, "--seed"])
        .output()
        .unwrap();
    assert_eq!(missing_seed.status.code(), Some(2));
}

#[test]
fn human_transcript_hides_author_diagnostics_and_rolled_back_cues() {
    let (world, events) = WORLDS[5];
    let transcript = run(&["run", world, "--events", events, "--seed", "42"]);
    assert!(transcript.contains("Not completed:"));
    assert!(!transcript.contains("int_overflow"));
    assert!(!transcript.contains("arc_surge_warn"));
    assert!(!transcript.contains("A sharp electrical crackle surges"));
    assert!(!transcript.contains("A dull clack against an occupied reel spindle."));
    assert!(transcript.contains("[ambience] A warm, steady electrical hum"));
    assert!(transcript.contains("The adventure has ended."));
}
