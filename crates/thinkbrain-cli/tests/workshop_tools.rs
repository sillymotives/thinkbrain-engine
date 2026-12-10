//! End-to-end tests for HOMECOMING-002 Workshop creator tools:
//! - Surveyor (`check-text`)
//! - Lantern (JSON-path sidecar diagnostics vs player-mode non-disclosure)
//! - Cartographer (`compile --list-actions` / `compile --report`)
//! - Librarian (verified runnable documentation examples)

use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn cli() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_thinkbrain"));
    cmd.current_dir(root());
    cmd
}

fn temp_file(name: &str, content: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "thinkbrain-workshop-{}-{}-{name}",
        std::process::id(),
        id
    ));
    fs::write(&path, content).expect("write temp file");
    path
}

fn run_ok(args: &[&str]) -> String {
    let output = cli().args(args).output().expect("run CLI");
    assert!(
        output.status.success(),
        "expected success for {:?}, got status {:?}\nstdout:\n{}\nstderr:\n{}",
        args,
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("UTF-8 stdout")
}

fn run_raw(args: &[&str]) -> Output {
    cli().args(args).output().expect("run CLI")
}

#[test]
fn surveyor_check_text_reports_budgets_and_runtime_ceilings_in_human_and_json() {
    let human = run_ok(&[
        "check-text",
        "fixtures/authoring/curiosity_workshop.json",
        "--aliases",
        "fixtures/authoring/curiosity_aliases.json",
    ]);
    assert!(human.contains("VALID TEXT SIDECAR curiosity_workshop"));
    assert!(human.contains("schema=thinkbrain-text-exp-0"));
    assert!(human.contains("admission=conservative"));
    assert!(human.contains("Compile-time utilisation (used / limit):"));
    assert!(human.contains("Runtime ceilings (enforced per command, not compile-time totals):"));
    assert!(human.contains("max_match_work_per_command:"));

    let json_out = run_ok(&[
        "check-text",
        "fixtures/authoring/curiosity_workshop.json",
        "--aliases",
        "fixtures/authoring/curiosity_aliases.json",
        "--json",
        "--admission",
        "workshop-experimental",
    ]);
    let report: Value = serde_json::from_str(&json_out).expect("valid JSON");
    assert_eq!(report["valid"], true);
    assert_eq!(report["world_id"], "curiosity_workshop");
    assert_eq!(report["schema_version"], "thinkbrain-text-exp-0");
    assert_eq!(report["admission_tier"], "workshop-experimental");
    assert!(report["source_bytes"]["used"].as_u64().unwrap() > 0);
    assert_eq!(report["source_bytes"]["limit"], 524_288);
    assert!(report["source_nodes"]["used"].as_u64().unwrap() > 0);
    assert_eq!(report["source_nodes"]["limit"], 65_536);
    assert!(report["exact_routes"]["used"].as_u64().unwrap() > 0);
    assert_eq!(report["exact_routes"]["limit"], 1024);
    assert_eq!(
        report["runtime_ceilings"]["max_match_work_per_command"],
        16_384
    );
    assert_eq!(report["runtime_ceilings"]["max_references_per_rule"], 16);
}

#[test]
fn surveyor_check_text_supports_errata_compositional_sidecar() {
    let json_out = run_ok(&[
        "check-text",
        "fixtures/errata/world.json",
        "--aliases",
        "fixtures/errata/grammar.json",
        "--json",
    ]);
    let report: Value = serde_json::from_str(&json_out).expect("valid JSON");
    assert_eq!(report["valid"], true);
    assert_eq!(report["world_id"], "errata_clerk");
    assert_eq!(report["schema_version"], "thinkbrain-text-exp-1");
    assert!(report["exact_routes"]["used"].as_u64().unwrap() > 0);
    assert!(report["lexicon_entries"]["used"].as_u64().unwrap() > 0);
    assert!(report["compiled_patterns"]["used"].as_u64().unwrap() > 0);
    assert!(report["compiled_patterns_slotted"].as_u64().unwrap() > 0);

    // Also exercise phrase groups, reads, selectors, and capture-first diagnostics.
    let rich = temp_file(
        "rich_sidecar.json",
        &serde_json::to_string_pretty(&json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "phrases": { "sip": ["drink", "taste"], "poke": ["poke", "prod"] },
            "lexicon": [{ "phrases": ["bartender", "keeper"], "entity": "bartender" }],
            "patterns": [{ "template": "@sip {target}", "action_id": "drink_bartender" }],
            "reads": [{ "template": "help", "lines": ["Try drinking the bartender."] }],
            "diagnostics": [
                { "template": "@poke {*item}", "lines": ["Nothing happens to {item}."] },
                { "template": "{*item} now", "lines": ["Not now for {item}."] }
            ]
        }))
        .unwrap(),
    );
    let rich_json = run_ok(&[
        "check-text",
        "fixtures/authoring/curiosity_workshop.json",
        "--aliases",
        rich.to_str().unwrap(),
        "--json",
    ]);
    let rich_report: Value = serde_json::from_str(&rich_json).expect("valid rich JSON");
    assert_eq!(rich_report["phrase_groups"]["used"], 2);
    assert_eq!(rich_report["lexicon_entries"]["used"], 2);
    assert_eq!(rich_report["compiled_patterns"]["used"], 2);
    assert_eq!(rich_report["compiled_reads"]["used"], 1);
    assert_eq!(rich_report["compiled_diagnostics"]["used"], 2);
    assert_eq!(rich_report["capture_first_diagnostics"]["used"], 1);
    assert_eq!(rich_report["total_effective_diagnostic_variants"], 3);
    let _ = fs::remove_file(&rich);
}

#[test]
fn lantern_check_text_reports_json_paths_while_play_text_stays_player_safe() {
    let bad_sidecar = temp_file(
        "bad_sidecar.json",
        &serde_json::to_string_pretty(&json!({
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "curiosity_workshop",
            "patterns": [{
                "template": "drink {target}",
                "action_id": "secret\u{1b}[31m_missing_action"
            }]
        }))
        .unwrap(),
    );
    let sidecar_str = bad_sidecar.to_str().unwrap();

    // Creator tool (human): exposes exact JSON path, field name, and sanitizes ANSI escapes.
    let human = run_raw(&[
        "check-text",
        "fixtures/authoring/curiosity_workshop.json",
        "--aliases",
        sidecar_str,
    ]);
    assert_eq!(human.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&human.stderr);
    assert!(stderr.contains("INVALID TEXT SIDECAR (sidecar_compile):"));
    assert!(stderr.contains("$.patterns[0].action_id"));
    assert!(stderr.contains("--list-actions"));
    assert!(!stderr.contains('\u{1b}'));

    // Creator tool (--json): emits structured error with exact path and stage.
    let json_out = run_raw(&[
        "check-text",
        "fixtures/authoring/curiosity_workshop.json",
        "--aliases",
        sidecar_str,
        "--json",
    ]);
    assert_eq!(json_out.status.code(), Some(1));
    let parsed: Value = serde_json::from_slice(&json_out.stdout).expect("structured error JSON");
    assert_eq!(parsed["valid"], false);
    assert_eq!(parsed["stage"], "sidecar_compile");
    assert_eq!(parsed["error"]["path"], "$.patterns[0].action_id");

    // Player tool (`play-text`): never leaks JSON paths, action IDs, or author internals.
    let play = run_raw(&[
        "play-text",
        "fixtures/authoring/curiosity_workshop.json",
        "--aliases",
        sidecar_str,
    ]);
    assert!(!play.status.success());
    let play_stderr = String::from_utf8_lossy(&play.stderr);
    assert!(play_stderr.contains("Use check-text for author diagnostics."));
    assert!(!play_stderr.contains("$.patterns"));
    assert!(!play_stderr.contains("missing_action"));

    let _ = fs::remove_file(&bad_sidecar);
}

#[test]
fn surveyor_check_text_reports_world_compile_diagnostics_and_refuses_bad_cli_args() {
    let bad_world = temp_file(
        "bad_world.json",
        &serde_json::to_string_pretty(&json!({
            "schema_version": "thinkbrain-core-exp-1",
            "world_id": "broken_world",
            "kinds": {},
            "entities": [{ "id": "ghost", "kind": "MissingKind" }],
            "actions": [],
            "views": []
        }))
        .unwrap(),
    );
    let out = run_raw(&[
        "check-text",
        bad_world.to_str().unwrap(),
        "--aliases",
        "fixtures/authoring/curiosity_aliases.json",
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(1));
    let parsed: Value = serde_json::from_slice(&out.stdout).expect("world error JSON");
    assert_eq!(parsed["valid"], false);
    assert_eq!(parsed["stage"], "world_compile");
    assert!(
        !parsed["world_diagnostics"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Missing --aliases flag exits with usage code 2.
    let missing = run_raw(&["check-text", "fixtures/authoring/curiosity_workshop.json"]);
    assert_eq!(missing.status.code(), Some(2));

    let _ = fs::remove_file(&bad_world);
}
