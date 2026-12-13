//! Source-pinned Errata conversion candidate. Not a Python save-format port.
use serde_json::Value as J;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use thinkbrain_core::{Event, Session, StepOutcome, compile_world_bytes};

const WORLD: &[u8] = include_bytes!("../../../fixtures/errata/world.json");
const ORACLE: &[u8] = include_bytes!("../../../fixtures/errata/oracle.json");
const DISCOVERIES: &[&str] = &[
    "bridge_collapse_cause",
    "load_water_coupling_bridge",
    "load_water_coupling_sluice",
    "engineering_proof_bridge",
    "engineering_proof_sluice",
    "hidden_corridor_found",
    "tamsin_route",
    "alderman_conspiracy",
    "charter_truth_verified",
];

fn oracle() -> J {
    serde_json::from_slice(ORACLE).unwrap()
}

// Test-only effective-state projection. Never passed to snapshot restore.
fn effective_state(s: &Session) -> J {
    let debug = serde_json::to_value(s.inspect_debug()).unwrap();
    let mut props = serde_json::Map::new();
    for (entity, slots) in debug["props"].as_object().unwrap() {
        let flat: serde_json::Map<String, J> = slots
            .as_object()
            .unwrap()
            .iter()
            .map(|(name, typed)| (name.clone(), typed["value"].clone()))
            .collect();
        props.insert(entity.clone(), J::Object(flat));
    }
    serde_json::json!({
        "props": props,
        "rels": debug["mutable_rels"],
        "step": debug["step"],
        "ended": debug["ended"],
        "rng_seed": debug["rng_seed"],
        "rng_state": debug["rng_state"],
    })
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

fn typed(row: &J) -> Event {
    Event::PlayerAction {
        action_id: row["action_id"].as_str().unwrap().to_owned(),
        bindings: serde_json::from_value::<BTreeMap<String, String>>(row["bindings"].clone())
            .unwrap(),
    }
}

fn sorted_strings(values: &J) -> Vec<String> {
    let mut result: Vec<String> = serde_json::from_value(values.clone()).unwrap();
    result.sort();
    result
}

fn assert_projection(s: &Session, expected: &J, label: &str) {
    let actual = effective_state(s);
    let room = actual["rels"]["located_in"]
        .as_array()
        .unwrap()
        .iter()
        .find(|edge| edge[0] == "player")
        .unwrap();
    assert_eq!(room[1], expected["room"], "{label}: room");

    let mut inventory = actual["rels"]["contained_in"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|edge| edge[1] == "player")
        .map(|edge| edge[0].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    inventory.sort();
    assert_eq!(
        inventory,
        sorted_strings(&expected["inventory"]),
        "{label}: inventory membership"
    );
    for (rid, value) in expected["official"].as_object().unwrap() {
        let id = format!("rec{}_record", &rid[4..]);
        let record = &actual["props"][&id];
        assert_eq!(
            record["official"].as_str().unwrap().to_uppercase(),
            value.as_str().unwrap(),
            "{label}: official {rid}"
        );
        let pending = expected["pending"]
            .get(rid)
            .and_then(J::as_str)
            .unwrap_or("NONE");
        assert_eq!(
            record["pending"].as_str().unwrap().to_uppercase(),
            pending,
            "{label}: pending {rid}"
        );
    }
    let player = &actual["props"]["player"];
    assert_eq!(
        player["total_commits"]
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap(),
        expected["commits"].as_u64().unwrap(),
        "{label}: total commits"
    );
    // Deduction insights live on the deductions preset's insight entities.
    let mut discoveries = DISCOVERIES
        .iter()
        .filter(|id| actual["props"][format!("errata_insight_{id}")]["seen"] == true)
        .map(|id| (*id).to_owned())
        .collect::<Vec<_>>();
    discoveries.sort();
    assert_eq!(
        discoveries,
        sorted_strings(&expected["discoveries"]),
        "{label}: discoveries"
    );
    assert_eq!(actual["ended"], expected["ending"], "{label}: ending");
    for key in ["rng_seed", "rng_state"] {
        assert_eq!(
            actual[key].as_str().unwrap().parse::<u64>().unwrap(),
            expected[key].as_u64().unwrap(),
            "{label}: {key}"
        );
    }
}

#[test]
fn frozen_errata_walkthroughs_typed_projection_and_narrative() {
    let world = compile_world_bytes(WORLD).unwrap();
    let mut checkpoints = 0;
    let mut executed = 0;
    let mut refusals = 0;
    let mut readonly = 0;
    for walk in oracle()["walkthroughs"].as_array().unwrap() {
        let seed = walk["seed"].as_u64().unwrap();
        let mut session = Session::new(world.clone(), seed);
        let mut expected_step = 0u64;
        for row in walk["steps"].as_array().unwrap() {
            checkpoints += 1;
            let label = format!(
                "{} checkpoint {} ({})",
                walk["name"], checkpoints, row["command"]
            );
            let before = session.export_snapshot_json().unwrap();
            let expected_lines: Vec<String> =
                serde_json::from_value(row["expected_lines"].clone()).unwrap();
            if let Some(skip) = row["skip"].as_str() {
                readonly += 1;
                let observation = session.observe().unwrap();
                if skip == "read_only_diff" {
                    assert!(
                        serde_json::to_string(&observation)
                            .unwrap()
                            .contains("Sluice Cellar is FLOODED!")
                    );
                } else {
                    assert!(observation.ended.is_some(), "{label}");
                }
                assert_eq!(before, session.export_snapshot_json().unwrap());
            } else {
                executed += 1;
                let result = session.step(typed(&row["event"]));
                if row["refused"] == true {
                    refusals += 1;
                    match result {
                        StepOutcome::Refused(r) => {
                            assert_eq!(r.message, expected_lines.join("\n"), "{label}");
                        }
                        other => panic!("{label}: expected refusal, got {other:?}"),
                    }
                    assert_eq!(before, session.export_snapshot_json().unwrap());
                } else {
                    match result {
                        StepOutcome::Committed { narrative, .. } => {
                            assert_eq!(narrative, expected_lines, "{label}");
                        }
                        other => panic!("{label}: expected commit, got {other:?}"),
                    }
                    expected_step += 1;
                }
            }
            assert_projection(&session, &row["expected_state"], &label);
            assert_eq!(
                effective_state(&session)["step"]
                    .as_str()
                    .unwrap()
                    .parse::<u64>()
                    .unwrap(),
                expected_step,
                "{label}: normalized Core transaction count"
            );
            let observation = session.observe().unwrap();
            let bytes = session.export_snapshot_json().unwrap();
            let mut restored = Session::new(world.clone(), seed);
            restored.restore_snapshot_bytes(bytes.as_bytes()).unwrap();
            assert_eq!(restored.export_snapshot_json().unwrap(), bytes, "{label}");
            assert_eq!(restored.observe().unwrap(), observation, "{label}");
            session = restored;
        }
    }
    assert_eq!(
        (checkpoints, executed, refusals, readonly),
        (124, 119, 4, 5)
    );
}

#[test]
fn record_guards_and_hidden_targets_are_atomic() {
    let world = compile_world_bytes(WORLD).unwrap();
    let mut s = Session::new(world, 42);
    for (id, bindings) in [
        ("take", vec![("item", "charter_rubbing")]),
        ("speak", vec![("person", "tamsin")]),
        (
            "errata_compare",
            vec![("a", "ev_charter_rubbing"), ("b", "ev_rec_105")],
        ),
        ("rec101_commit", vec![]),
        ("conclude", vec![]),
    ] {
        let before = s.export_snapshot_json().unwrap();
        assert!(matches!(
            s.step(event(id, &bindings)),
            StepOutcome::Refused(_)
        ));
        assert_eq!(s.export_snapshot_json().unwrap(), before);
    }

    assert!(matches!(
        s.step(event("rec101_draft_sound", &[])),
        StepOutcome::Committed { .. }
    ));
    let state = effective_state(&s);
    assert_eq!(state["props"]["rec101_record"]["official"], "condemned");
    assert_eq!(state["props"]["rec101_record"]["pending"], "sound");
    let before = s.export_snapshot_json().unwrap();
    assert!(matches!(
        s.step(event("rec101_commit", &[])),
        StepOutcome::Refused(_)
    ));
    assert_eq!(s.export_snapshot_json().unwrap(), before);

    assert!(matches!(
        s.step(event("rec101_draft_condemned", &[])),
        StepOutcome::Committed { .. }
    ));
    assert_eq!(
        effective_state(&s)["props"]["rec101_record"]["pending"],
        "none"
    );
    assert!(matches!(
        s.step(event("rec101_draft_sound", &[])),
        StepOutcome::Committed { .. }
    ));
    assert!(matches!(
        s.step(event("rec101_discard", &[])),
        StepOutcome::Committed { .. }
    ));
    assert_eq!(
        effective_state(&s)["props"]["rec101_record"]["pending"],
        "none"
    );
}

#[test]
fn errata_cli_quiet_rescue_and_public_commons() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/errata");
    let data = oracle();
    let walks = data["walkthroughs"].as_array().unwrap();
    for index in [0, 3] {
        let walk = &walks[index];
        let commands = walk["steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["skip"].is_null())
            .map(|row| row["command"].as_str().unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        let mut child = Command::new(env!("CARGO_BIN_EXE_thinkbrain"))
            .arg("play-text")
            .arg(root.join("world.json"))
            .arg("--aliases")
            .arg(root.join("aliases.json"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        writeln!(input, "{commands}").unwrap();
        drop(input);
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let transcript = String::from_utf8(output.stdout).unwrap();
        assert!(
            !transcript.contains("Command not understood."),
            "{transcript}"
        );
        assert!(!transcript.contains("Be more specific."), "{transcript}");
        assert!(
            !transcript.contains("Observation could not be displayed."),
            "{transcript}"
        );
        let expected = if index == 0 {
            "THE OPEN LEDGER"
        } else {
            "THE QUIET RESCUE"
        };
        assert!(transcript.contains(expected), "{transcript}");
    }
}

#[test]
fn errata_cli_all_four_endings_with_compositional_sidecar() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/errata");
    let data = oracle();
    let endings = [
        "THE OPEN LEDGER",
        "THE INK-SOVEREIGN",
        "THE PALIMPSEST TOWN",
        "THE QUIET RESCUE",
    ];
    // Routing-only view of the T3 sidecar: the factored grammar must replay the flat
    // aliases byte-for-byte. The full sidecar adds read-only presentation on top.
    let mut routing: J =
        serde_json::from_slice(&std::fs::read(root.join("grammar.json")).unwrap()).unwrap();
    // Phrase groups stay: since T4 they carry record routing (verb and value spellings).
    for key in ["reads", "selectors", "diagnostics", "presentation"] {
        routing.as_object_mut().unwrap().remove(key);
    }
    let routing_path = std::env::temp_dir().join(format!(
        "thinkbrain-errata-routing-{}.json",
        std::process::id()
    ));
    std::fs::write(&routing_path, serde_json::to_vec(&routing).unwrap()).unwrap();
    for (walk, ending) in data["walkthroughs"].as_array().unwrap().iter().zip(endings) {
        let commands = walk["steps"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["skip"].is_null())
            .map(|row| row["command"].as_str().unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        let seed = walk["seed"].as_u64().unwrap().to_string();
        let mut transcripts = Vec::new();
        for sidecar in [
            root.join("aliases.json"),
            routing_path.clone(),
            root.join("grammar.json"),
        ] {
            let full = sidecar.ends_with("grammar.json");
            let mut child = Command::new(env!("CARGO_BIN_EXE_thinkbrain"))
                .arg("play-text")
                .arg(root.join("world.json"))
                .arg("--aliases")
                .arg(&sidecar)
                .arg("--seed")
                .arg(&seed)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let mut input = child.stdin.take().unwrap();
            writeln!(input, "{commands}").unwrap();
            drop(input);
            let out = child.wait_with_output().unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            let transcript = String::from_utf8(out.stdout).unwrap();
            let sidecar = sidecar.display();
            assert!(
                !transcript.contains("Command not understood."),
                "{sidecar}: {transcript}"
            );
            assert!(!transcript.contains("Be more specific."), "{transcript}");
            assert!(transcript.contains(ending), "{sidecar}: {transcript}");
            if full {
                assert!(
                    transcript.contains("=== THE ERRATA CLERK ==="),
                    "{transcript}"
                );
                assert!(!transcript.contains("Not completed: "), "{transcript}");
            }
            transcripts.push(transcript);
        }
        assert_eq!(transcripts[0], transcripts[1], "{ending}");
    }
    std::fs::remove_file(&routing_path).unwrap();
}

/// `author.json` is Errata's hand-maintained source; `world.json` is its committed lowering.
#[test]
fn committed_world_is_the_current_lowering_of_the_author_source() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/errata");
    let out = Command::new(env!("CARGO_BIN_EXE_thinkbrain"))
        .arg("compile")
        .arg(root.join("author.json"))
        .arg("--emit-core")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        out.stdout, WORLD,
        "fixtures/errata/world.json is stale: run `thinkbrain compile fixtures/errata/author.json --emit-core > fixtures/errata/world.json`"
    );
}
