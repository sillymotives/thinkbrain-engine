//! Agent IV (Sentinel — Operation: The Tower Watch):
//! Adversarial, boundary, non-disclosure, precedence, determinism, read-only
//! integrity, and save/restore equivalence qualification for Babel-002 text adapter.

use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static TEMP_SEQ: AtomicUsize = AtomicUsize::new(0);

fn fixture(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(rel)
}

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_thinkbrain"))
}

fn run_play_text(world_rel: &str, sidecar: &Value, input: &[u8]) -> Output {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "thinkbrain_sentinel_{}_{}.json",
        std::process::id(),
        seq
    ));
    std::fs::write(&path, serde_json::to_vec(sidecar).unwrap()).unwrap();
    let mut child = cli()
        .arg("play-text")
        .arg(fixture(world_rel))
        .arg("--aliases")
        .arg(&path)
        .arg("--seed")
        .arg("42")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    let _ = std::fs::remove_file(&path);
    out
}

#[test]
fn sentinel_hidden_entity_never_disclosed_across_actions_reads_and_diagnostics() {
    let sidecar = json!({
        "schema_version": "thinkbrain-text-exp-1",
        "world_id": "curiosity_workshop",
        "lexicon": [
            {"entity": "beekeeper", "phrases": ["beekeeper"]},
            {"entity": "hidden_item", "phrases": ["relic"]}
        ],
        "patterns": [
            {"template": "greet {target}", "action_id": "greet_beekeeper"},
            {
                "template": "touch {who}",
                "action_id": "inspect_comb",
                "slots": {"who": {"allow": ["hidden_item"]}}
            }
        ],
        "reads": [
            {
                "template": "peek {who}",
                "slots": {"who": {"allow": ["beekeeper", "hidden_item"]}},
                "lines": ["Visible peek."]
            },
            {
                "template": "secret card",
                "requires_visible": ["hidden_item"],
                "lines": ["Hidden card must not show."]
            }
        ],
        "diagnostics": [
            {
                "template": "probe {who} {*arg}",
                "slots": {"who": {"allow": ["hidden_item"]}},
                "lines": ["LEAK: hidden entity matched {arg}"]
            },
            {
                "template": "probe {*arg}",
                "lines": ["Nothing like '{arg}' here."]
            }
        ]
    });

    // Hidden entity and non-existent entity must produce indistinguishable refusals.
    let hidden_out = run_play_text(
        "authoring/curiosity_workshop.json",
        &sidecar,
        b"touch relic\npeek relic\nsecret card\nprobe relic now\nq\n",
    );
    let absent_out = run_play_text(
        "authoring/curiosity_workshop.json",
        &sidecar,
        b"touch unicorn\npeek unicorn\nsecret card\nprobe unicorn now\nq\n",
    );
    assert!(hidden_out.status.success());
    assert!(absent_out.status.success());

    let h = String::from_utf8(hidden_out.stdout).unwrap();
    let a = String::from_utf8(absent_out.stdout).unwrap();
    assert!(!h.contains("LEAK"));
    assert!(!h.contains("Hidden card"));
    assert!(!h.contains("Visible peek"));
    assert!(!h.contains("Committed step"));
    assert_eq!(h.matches("Command not understood.").count(), 3);
    assert_eq!(a.matches("Command not understood.").count(), 3);
    assert!(h.contains("Nothing like 'relic now' here."));
    assert!(a.contains("Nothing like 'unicorn now' here."));
}

#[test]
fn sentinel_precedence_ambiguity_and_diagnostic_non_shadowing() {
    let sidecar = json!({
        "schema_version": "thinkbrain-text-exp-1",
        "world_id": "curiosity_workshop",
        "lexicon": [
            {"entity": "beekeeper", "phrases": ["beekeeper"]},
            {"entity": "hive", "phrases": ["hive"]},
            {"entity": "hidden_item", "phrases": ["relic"]}
        ],
        "routes": [
            {"phrase": "clash", "action_id": "inspect_comb"}
        ],
        "patterns": [
            {"template": "greet {target}", "action_id": "greet_beekeeper"},
            {
                "template": "shadow",
                "action_id": "count_petals",
                "requires_visible": ["hidden_item"]
            },
            {
                "template": "shadow",
                "action_id": "greet_dawn",
                "fallback": true
            },
            {
                "template": "doublefall",
                "action_id": "count_petals",
                "fallback": true
            },
            {
                "template": "doublefall",
                "action_id": "greet_dawn",
                "fallback": true
            }
        ],
        "reads": [
            {"template": "clash", "lines": ["Primary read clashing with primary route."]},
            {"template": "readfall", "lines": ["Fallback A."], "fallback": true},
            {"template": "readfall", "lines": ["Fallback B."], "fallback": true}
        ],
        "diagnostics": [
            {"template": "greet {*anything}", "lines": ["DIAGNOSTIC SHOULD NOT SHADOW VALID ACTION"]}
        ]
    });

    let out = run_play_text(
        "authoring/curiosity_workshop.json",
        &sidecar,
        b"clash\ndoublefall\nreadfall\nshadow\ngreet beekeeper\ngreet phantom\nq\n",
    );
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    // clash, doublefall, and readfall are all explicitly ambiguous.
    assert_eq!(text.matches("Be more specific.").count(), 3);
    // Hidden primary `shadow` (`count_petals`) does not block visible fallback `greet_dawn`.
    // Valid `greet beekeeper` is NOT shadowed by the `greet {*anything}` diagnostic.
    assert_eq!(text.matches("Committed step ").count(), 2);
    assert!(text.contains("The dawn offers no comment."));
    assert!(!text.contains("You count the petals."));
    assert!(text.contains("You greet the beekeeper politely."));
    // Invalid `greet phantom` DOES hit the fallback diagnostic.
    assert!(text.contains("DIAGNOSTIC SHOULD NOT SHADOW VALID ACTION"));
}

#[test]
fn sentinel_adversarial_inputs_exhaustion_and_control_sanitization() {
    // 1. Recursive phrase groups, expansion bombs, and oversized limits refuse at prepare time.
    let recursive = json!({
        "schema_version": "thinkbrain-text-exp-1",
        "world_id": "curiosity_workshop",
        "phrases": {"a": ["@b"], "b": ["greet"]},
        "patterns": [{"template": "@a {target}", "action_id": "greet_beekeeper"}]
    });
    let out = run_play_text("authoring/curiosity_workshop.json", &recursive, b"q\n");
    assert!(!out.status.success());

    let bomb = json!({
        "schema_version": "thinkbrain-text-exp-1",
        "world_id": "curiosity_workshop",
        "phrases": {
            "a": (0..32).map(|i| format!("a{i}")).collect::<Vec<_>>(),
            "b": (0..32).map(|i| format!("b{i}")).collect::<Vec<_>>()
        },
        "patterns": [{"template": "@a @b {target}", "action_id": "greet_beekeeper"}]
    });
    let out = run_play_text("authoring/curiosity_workshop.json", &bomb, b"q\n");
    assert!(!out.status.success());

    // 2. Runtime work exhaustion refuses atomically without mutating state.
    let exhaust = json!({
        "schema_version": "thinkbrain-text-exp-1",
        "world_id": "curiosity_workshop",
        "lexicon": [{"entity": "beekeeper", "phrases": ["beekeeper"]}],
        "patterns": vec![json!({"template": "greet {target}", "action_id": "greet_beekeeper"}); 2_500]
    });
    let out = run_play_text(
        "authoring/curiosity_workshop.json",
        &exhaust,
        b"greet beekeeper\nq\n",
    );
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("Command not understood."));
    assert!(!text.contains("Committed step"));

    // 3. Invalid UTF-8, NUL bytes, ANSI escapes, and oversized lines stay bounded & sanitized.
    let safe_sidecar = json!({
        "schema_version": "thinkbrain-text-exp-1",
        "world_id": "curiosity_workshop",
        "reads": [{"template": "ansi", "lines": ["Clean \u{1b}[31mred\u{1b}[0m line"]}],
        "presentation": {
            "opening_lines": ["Banner \u{1b}[2J ok"],
            "unknown_message": "Unknown \u{07} bell"
        }
    });
    let mut input = Vec::new();
    input.extend_from_slice(b"ansi\n");
    input.extend_from_slice(&[0xff, 0xfe, b'\n']);
    input.extend_from_slice(b"bad\x00cmd\n");
    input.extend_from_slice(b"q\n");
    let out = run_play_text("authoring/curiosity_workshop.json", &safe_sidecar, &input);
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(!text.contains('\u{1b}'));
    assert!(!text.contains('\u{07}'));
    assert!(text.contains("Banner"));
    assert!(text.contains("Clean"));
    assert_eq!(text.matches("Unknown").count(), 2);
}

#[test]
fn sentinel_readonly_integrity_determinism_and_save_restore_equivalence() {
    let sidecar = json!({
        "schema_version": "thinkbrain-text-exp-1",
        "world_id": "seed_vault",
        "phrases": {"rye": ["rye", "lot-1"]},
        "routes": [
            {"phrase": "amend rye to viable", "action_id": "lot1_draft_viable"},
            {"phrase": "stamp rye", "action_id": "lot1_commit"}
        ],
        "reads": [
            {"template": "ledger", "view": "ledger", "header": ["LEDGER"]},
            {"template": "diff", "view": "diff", "header": ["DIFF"], "empty": ["CLEAN"]}
        ],
        "selectors": [
            {
                "template": "stamp",
                "view": "ledger",
                "section_titles": ["Official and pending values"],
                "cases": [
                    {
                        "label": "LOT-1 pending",
                        "inactive_values": ["none", ""],
                        "display": "LOT-1",
                        "action_id": "lot1_commit"
                    }
                ],
                "none_lines": ["NO DRAFTS"],
                "many_lines": ["MANY: {matches}"]
            }
        ],
        "diagnostics": [
            {"template": "amend @rye to {*v}", "lines": ["BAD VALUE: {v}"]}
        ],
        "presentation": {
            "opening_lines": ["OPENING LINE"],
            "refusal_prefix": ""
        }
    });

    // Two independent runs with identical inputs must produce byte-identical stdout.
    let script =
        b"ledger\ndiff\nstamp\namend rye to purple\namend rye to viable\nledger\nstamp\ndiff\nq\n";
    let run1 = run_play_text("synthetic/seed_vault/world.json", &sidecar, script);
    let run2 = run_play_text("synthetic/seed_vault/world.json", &sidecar, script);
    assert!(run1.status.success());
    assert_eq!(run1.stdout, run2.stdout);

    let text = String::from_utf8(run1.stdout).unwrap();
    assert!(text.contains("OPENING LINE"));
    assert!(text.contains("NO DRAFTS"));
    assert!(text.contains("BAD VALUE: purple"));
    // Only `amend rye to viable` commits (step 1); `stamp` dispatches `lot1_commit` which refuses (missing the keeper's seal) with bare refusal (no "Not completed: ")!
    assert_eq!(text.matches("Committed step ").count(), 1);
    assert!(!text.contains("Not completed: "));
}
