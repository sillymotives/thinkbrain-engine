//! End-to-end qualification of the optional curiosity and text proof slices.
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use thinkbrain_core::{Event, Session, StepOutcome, compile_world_bytes};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/authoring")
        .join(name)
}

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_thinkbrain"))
}

fn core() -> Vec<u8> {
    let output = cli()
        .arg("compile")
        .arg(fixture("curiosity_workshop.json"))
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

const ACTS: [(&str, Option<&str>, usize); 10] = [
    ("greet_beekeeper", Some("beekeeper"), 0),
    ("tend_hive", Some("hive"), 0),
    ("flare_beekeeper", Some("beekeeper"), 0),
    ("inspect_comb", None, 1),
    ("count_petals", None, 1),
    ("greet_dawn", None, 1),
    ("listen_bees", None, 2),
    ("polish_jars", None, 2),
    ("salute_ladder", None, 2),
    ("measure_shadow", None, 2),
];

fn act(id: &str, target: Option<&str>) -> Event {
    Event::PlayerAction {
        action_id: id.to_owned(),
        bindings: target
            .map(|value| {
                [("target".to_owned(), value.to_owned())]
                    .into_iter()
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn progress(session: &Session, acts: usize, domains: usize) {
    let obs = session.observe().unwrap();
    let text = serde_json::to_string(&obs).unwrap();
    assert!(
        text.contains(&format!("Discoveries: {acts} / 10")),
        "{text}"
    );
    assert!(text.contains(&format!("Domains: {domains} / 3")), "{text}");
    assert_eq!(
        obs.affordances.iter().any(|a| a.action_id == "goal"),
        acts >= 8 && domains >= 3
    );
    assert!(!text.contains("greet_beekeeper"));
    assert!(!text.contains("hidden_item"));
}

#[test]
fn every_subset_derives_exact_counts_and_threshold_without_duplicate_state() {
    let bytes = core();
    assert_eq!(bytes, core());
    let world = compile_world_bytes(&bytes).unwrap();
    for mask in 0_u16..(1 << ACTS.len()) {
        let mut session = Session::new(world.clone(), 42);
        let mut domains = [false; 3];
        for (i, (id, target, domain)) in ACTS.iter().enumerate() {
            if mask & (1 << i) != 0 {
                assert!(matches!(
                    session.step(act(id, *target)),
                    StepOutcome::Committed { .. }
                ));
                domains[*domain] = true;
            }
        }
        progress(
            &session,
            mask.count_ones() as usize,
            domains.iter().filter(|seen| **seen).count(),
        );
    }
}

#[test]
fn repeats_and_refusals_preserve_counts_and_restore_replay() {
    let bytes = core();
    let world = compile_world_bytes(&bytes).unwrap();
    let mut a = Session::new(world.clone(), 42);
    let mut b = Session::new(world, 42);
    let first = act(ACTS[0].0, ACTS[0].1);
    let committed = a.step(first.clone());
    assert_eq!(committed, b.step(first.clone()));
    assert!(matches!(&committed, StepOutcome::Committed { .. }));
    progress(&a, 1, 1);
    assert_eq!(a.step(first.clone()), b.step(first));
    progress(&a, 1, 1);
    let before = a.export_snapshot_json().unwrap();
    assert!(matches!(
        a.step(act("refuse", None)),
        StepOutcome::Refused(_)
    ));
    assert_eq!(before, a.export_snapshot_json().unwrap());
    progress(&a, 1, 1);
    b.restore_snapshot_bytes(before.as_bytes()).unwrap();
    for (id, target, _) in ACTS.iter().skip(1) {
        let e = act(id, *target);
        assert_eq!(a.step(e.clone()), b.step(e));
        assert_eq!(a.observe().unwrap(), b.observe().unwrap());
        assert_eq!(
            a.export_snapshot_json().unwrap(),
            b.export_snapshot_json().unwrap()
        );
    }
    progress(&a, 10, 3);
    let debug = a.inspect_debug();
    let flags = &debug.props["curiosity_state"];
    assert_eq!(flags.len(), 10);
    assert!(flags.keys().all(|key| key.starts_with("seen_")));
    assert!(
        flags
            .values()
            .all(|value| *value == thinkbrain_core::Value::Bool(true))
    );
}

fn play(input: &str) -> Output {
    let mut child = cli()
        .arg("play-text")
        .arg(fixture("curiosity_workshop.json"))
        .arg("--aliases")
        .arg(fixture("curiosity_aliases.json"))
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
    child.wait_with_output().unwrap()
}

#[test]
fn text_aliases_are_explicit_visible_and_do_not_advertise_hidden_actions() {
    let output = play(
        "touch hidden\nunknown\nexperiment\n  GREET\tBEEKEEPER \ngreet beekeeper\ntend hive\nuse flare on beekeeper\nput out flare\nuse flare on beekeeper\nrefuse\nq\n",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.matches("Command not understood.").count(), 3);
    assert_eq!(text.matches("Be more specific.").count(), 1);
    assert_eq!(text.matches("Committed step ").count(), 5);
    assert!(text.contains("You greet the beekeeper politely."));
    assert!(text.contains("The beekeeper has already been greeted."));
    assert!(text.contains("The hive hums a low, contented chord."));
    assert!(text.contains("The beekeeper squints at the bright flare."));
    assert!(text.contains("Discoveries: 3 / 10"));
    assert!(text.contains("Domains: 1 / 3"));
    assert!(text.contains("Not completed:"));
    for hidden in [
        "hidden_item",
        "Hidden object",
        "Hidden disclosure",
        "Discard this narrative.",
        "greet_beekeeper",
        "relation_kind_mismatch",
    ] {
        assert!(!text.contains(hidden), "{hidden}");
    }
}

#[test]
fn oversized_text_input_never_executes_its_suffix() {
    let output = play(&format!("{}greet beekeeper\n", "x".repeat(300)));
    assert!(!output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Command too long."));
    assert!(!text.contains("Committed step "));
    assert!(!text.contains("You greet the beekeeper politely."));
}

#[test]
fn babel_compositional_grammar_cli_end_to_end_and_atomic_refusal() {
    let grammar_path = std::env::temp_dir().join(format!(
        "thinkbrain_babel_cli_test_{}.json",
        std::process::id()
    ));
    let grammar = serde_json::json!({
        "schema_version": "thinkbrain-text-exp-1",
        "world_id": "curiosity_workshop",
        "phrases": {
            "sample": ["sample", "taste"],
            "shine": ["shine", "use"]
        },
        "lexicon": [
            {"entity": "beekeeper", "phrases": ["beekeeper", "barkeep"]},
            {"entity": "hive", "phrases": ["hive", "stone hive"]},
            {"entity": "flare", "phrases": ["flare", "flame"]},
            {"entity": "hidden_item", "phrases": ["relic", "hidden"]}
        ],
        "patterns": [
            {
                "template": "@sample [the] {target}",
                "action_id": "greet_beekeeper",
                "slots": {"target": {"allow": ["beekeeper"]}}
            },
            {
                "template": "@sample [the] {target}",
                "action_id": "tend_hive",
                "slots": {"target": {"allow": ["hive"]}},
                "fallback": true
            },
            {
                "template": "@shine [the] {tool} on [the] {target}",
                "action_id": "flare_beekeeper",
                "slots": {
                    "tool": {"allow": ["flare"]},
                    "target": {"allow": ["beekeeper"]}
                }
            },
            {
                "template": "inspect [the] {hidden}",
                "action_id": "inspect_comb",
                "slots": {"hidden": {"allow": ["hidden_item"]}}
            }
        ],
        "routes": []
    });
    std::fs::write(&grammar_path, serde_json::to_vec(&grammar).unwrap()).unwrap();
    let mut child = cli()
        .arg("play-text")
        .arg(fixture("curiosity_workshop.json"))
        .arg("--aliases")
        .arg(&grammar_path)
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
            b"inspect relic\nsample the barkeep\ntaste stone hive\nshine the flame on the barkeep\nq\n",
        )
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let _ = std::fs::remove_file(&grammar_path);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.matches("Command not understood.").count(), 1);
    assert_eq!(text.matches("Committed step ").count(), 3);
    assert!(text.contains("You greet the beekeeper politely."));
    assert!(text.contains("The hive hums a low, contented chord."));
    assert!(text.contains("The beekeeper squints at the bright flare."));
    assert!(text.contains("Discoveries: 3 / 10"));
}
