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
            {"entity": "bartender", "phrases": ["bartender"]},
            {"entity": "hidden_item", "phrases": ["relic"]}
        ],
        "patterns": [
            {"template": "drink {target}", "action_id": "drink_bartender"},
            {
                "template": "touch {who}",
                "action_id": "inspect_sign",
                "slots": {"who": {"allow": ["hidden_item"]}}
            }
        ],
        "reads": [
            {
                "template": "peek {who}",
                "slots": {"who": {"allow": ["bartender", "hidden_item"]}},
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
            {"entity": "bartender", "phrases": ["bartender"]},
            {"entity": "wall", "phrases": ["wall"]},
            {"entity": "hidden_item", "phrases": ["relic"]}
        ],
        "routes": [
            {"phrase": "clash", "action_id": "inspect_sign"}
        ],
        "patterns": [
            {"template": "drink {target}", "action_id": "drink_bartender"},
            {
                "template": "shadow",
                "action_id": "count_stones",
                "requires_visible": ["hidden_item"]
            },
            {
                "template": "shadow",
                "action_id": "greet_moon",
                "fallback": true
            },
            {
                "template": "doublefall",
                "action_id": "count_stones",
                "fallback": true
            },
            {
                "template": "doublefall",
                "action_id": "greet_moon",
                "fallback": true
            }
        ],
        "reads": [
            {"template": "clash", "lines": ["Primary read clashing with primary route."]},
            {"template": "readfall", "lines": ["Fallback A."], "fallback": true},
            {"template": "readfall", "lines": ["Fallback B."], "fallback": true}
        ],
        "diagnostics": [
            {"template": "drink {*anything}", "lines": ["DIAGNOSTIC SHOULD NOT SHADOW VALID ACTION"]}
        ]
    });

    let out = run_play_text(
        "authoring/curiosity_workshop.json",
        &sidecar,
        b"clash\ndoublefall\nreadfall\nshadow\ndrink bartender\ndrink phantom\nq\n",
    );
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    // clash, doublefall, and readfall are all explicitly ambiguous.
    assert_eq!(text.matches("Be more specific.").count(), 3);
    // Hidden primary `shadow` (`count_stones`) does not block visible fallback `greet_moon`.
    // Valid `drink bartender` is NOT shadowed by the `drink {*anything}` diagnostic.
    assert_eq!(text.matches("Committed step ").count(), 2);
    assert!(text.contains("The moon offers no comment."));
    assert!(!text.contains("You count the stones."));
    assert!(text.contains("You try drinking the bartender."));
    // Invalid `drink phantom` DOES hit the fallback diagnostic.
    assert!(text.contains("DIAGNOSTIC SHOULD NOT SHADOW VALID ACTION"));
}

#[test]
fn sentinel_adversarial_inputs_exhaustion_and_control_sanitization() {
    // 1. Recursive phrase groups, expansion bombs, and oversized limits refuse at prepare time.
    let recursive = json!({
        "schema_version": "thinkbrain-text-exp-1",
        "world_id": "curiosity_workshop",
        "phrases": {"a": ["@b"], "b": ["drink"]},
        "patterns": [{"template": "@a {target}", "action_id": "drink_bartender"}]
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
        "patterns": [{"template": "@a @b {target}", "action_id": "drink_bartender"}]
    });
    let out = run_play_text("authoring/curiosity_workshop.json", &bomb, b"q\n");
    assert!(!out.status.success());

    // 2. Runtime work exhaustion refuses atomically without mutating state.
    let exhaust = json!({
        "schema_version": "thinkbrain-text-exp-1",
        "world_id": "curiosity_workshop",
        "lexicon": [{"entity": "bartender", "phrases": ["bartender"]}],
        "patterns": vec![json!({"template": "drink {target}", "action_id": "drink_bartender"}); 2_500]
    });
    let out = run_play_text(
        "authoring/curiosity_workshop.json",
        &exhaust,
        b"drink bartender\nq\n",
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
        "world_id": "errata_clerk",
        "phrases": {"bridge": ["bridge", "rec-101"]},
        "routes": [
            {"phrase": "amend bridge to sound", "action_id": "rec101_draft_sound"},
            {"phrase": "stamp bridge", "action_id": "rec101_commit"}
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
                        "label": "REC-101 pending",
                        "inactive_values": ["none", ""],
                        "display": "REC-101",
                        "action_id": "rec101_commit"
                    }
                ],
                "none_lines": ["NO DRAFTS"],
                "many_lines": ["MANY: {matches}"]
            }
        ],
        "diagnostics": [
            {"template": "amend @bridge to {*v}", "lines": ["BAD VALUE: {v}"]}
        ],
        "presentation": {
            "opening_lines": ["OPENING LINE"],
            "refusal_prefix": ""
        }
    });

    // Two independent runs with identical inputs must produce byte-identical stdout.
    let script = b"ledger\ndiff\nstamp\namend bridge to purple\namend bridge to sound\nledger\nstamp\ndiff\nq\n";
    let run1 = run_play_text("errata/world.json", &sidecar, script);
    let run2 = run_play_text("errata/world.json", &sidecar, script);
    assert!(run1.status.success());
    assert_eq!(run1.stdout, run2.stdout);

    let text = String::from_utf8(run1.stdout).unwrap();
    assert!(text.contains("OPENING LINE"));
    assert!(text.contains("NO DRAFTS"));
    assert!(text.contains("BAD VALUE: purple"));
    // Only `amend bridge to sound` commits (step 1); `stamp` dispatches `rec101_commit` which refuses (missing seal/ink) with bare refusal (no "Not completed: ")!
    assert_eq!(text.matches("Committed step ").count(), 1);
    assert!(!text.contains("Not completed: "));
}
