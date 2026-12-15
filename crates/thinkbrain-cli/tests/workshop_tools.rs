//! End-to-end tests for HOMECOMING-002 Workshop creator tools:
//! - Surveyor (`check-text`)
//! - Lantern (JSON-path sidecar diagnostics vs player-mode non-disclosure)
//! - Cartographer (`compile --list-actions` / `compile --report`)
//! - Librarian (verified runnable documentation examples)

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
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
fn surveyor_check_text_supports_a_compositional_sidecar() {
    let json_out = run_ok(&[
        "check-text",
        "fixtures/synthetic/seed_vault/world.json",
        "--aliases",
        "fixtures/synthetic/seed_vault/grammar.json",
        "--json",
    ]);
    let report: Value = serde_json::from_str(&json_out).expect("valid JSON");
    assert_eq!(report["valid"], true);
    assert_eq!(report["world_id"], "seed_vault");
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
            "phrases": { "sip": ["greet", "taste"], "poke": ["poke", "prod"] },
            "lexicon": [{ "phrases": ["beekeeper", "keeper"], "entity": "beekeeper" }],
            "patterns": [{ "template": "@sip {target}", "action_id": "greet_beekeeper" }],
            "reads": [{ "template": "help", "lines": ["Try greeting the beekeeper."] }],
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
                "template": "greet {target}",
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

    // A1 regression: wrong schema_version on an exp-1 shaped sidecar with `lexicon`
    // must report `$.schema_version`, never an unknown `lexicon` field.
    let bad_schema = temp_file(
        "bad_schema_sidecar.json",
        &serde_json::to_string_pretty(&json!({
            "schema_version": "thinkbrain-text-exp-99",
            "world_id": "curiosity_workshop",
            "lexicon": [{ "phrase": "beekeeper", "entity": "beekeeper" }],
            "patterns": []
        }))
        .unwrap(),
    );
    let schema_out = run_raw(&[
        "check-text",
        "fixtures/authoring/curiosity_workshop.json",
        "--aliases",
        bad_schema.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(schema_out.status.code(), Some(1));
    let schema_json: Value = serde_json::from_slice(&schema_out.stdout).expect("schema error JSON");
    assert_eq!(schema_json["valid"], false);
    assert_eq!(schema_json["stage"], "sidecar_compile");
    assert_eq!(schema_json["error"]["path"], "$.schema_version");
    assert!(
        schema_json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("invalid alias schema")
    );
    let _ = fs::remove_file(&bad_schema);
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
    assert!(!parsed["world_diagnostics"].as_array().unwrap().is_empty());

    // Missing --aliases flag exits with usage code 2.
    let missing = run_raw(&["check-text", "fixtures/authoring/curiosity_workshop.json"]);
    assert_eq!(missing.status.code(), Some(2));

    let _ = fs::remove_file(&bad_world);
}

#[test]
fn cartographer_list_actions_exposes_preset_provenance_params_and_replacements() {
    // 1. Preset-driven authoring world (record + deductions presets).
    let json_out = run_ok(&[
        "compile",
        "fixtures/authoring/relay_registry.json",
        "--list-actions",
        "--json",
    ]);
    let list: Value = serde_json::from_str(&json_out).expect("valid action list JSON");
    assert_eq!(list["world_id"], "relay_registry");
    assert_eq!(list["input_schema"], "thinkbrain-author-exp-1");
    assert_eq!(list["admission_tier"], "conservative");
    let actions = list["actions"].as_array().unwrap();
    assert_eq!(
        actions.len(),
        list["action_count"].as_u64().unwrap() as usize
    );

    let commit = actions
        .iter()
        .find(|a| a["id"] == "relay_commit")
        .expect("record preset generates relay_commit");
    assert_eq!(commit["owner"], "relay");
    assert_eq!(commit["preset_kind"], "record");
    assert_eq!(commit["replaced"], false);

    let compare = actions
        .iter()
        .find(|a| a["id"] == "analysis_compare")
        .expect("deductions preset generates analysis_compare");
    assert_eq!(compare["owner"], "analysis");
    assert_eq!(compare["preset_kind"], "deductions");
    assert_eq!(compare["params"].as_array().unwrap().len(), 2);

    // 2. Spatial preset with scoped parameter.
    let spatial_json = run_ok(&[
        "compile",
        "fixtures/authoring/spatial_workshop.json",
        "--list-actions",
        "--json",
    ]);
    let spatial_list: Value = serde_json::from_str(&spatial_json).unwrap();
    let move_act = spatial_list["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["preset_kind"] == "spatial")
        .expect("spatial preset action");
    assert_eq!(move_act["params"][0]["scoped"], true);

    // 3. Raw Core world bypass also works cleanly.
    let raw_human = run_ok(&[
        "compile",
        "fixtures/scenarios/locked_door.json",
        "--list-actions",
    ]);
    assert!(raw_human.contains("ACTIONS locked_door"));
    assert!(raw_human.contains("schema=thinkbrain-core-exp-1"));
    assert!(raw_human.contains("owner=core"));

    // 4. Replacement provenance is flagged as replaced=true.
    let mut doc: Value = serde_json::from_str(
        &fs::read_to_string(root().join("fixtures/authoring/spatial_workshop.json")).unwrap(),
    )
    .unwrap();
    let emitted = run_ok(&[
        "compile",
        "fixtures/authoring/spatial_workshop.json",
        "--emit-core",
    ]);
    let emitted_val: Value = serde_json::from_str(&emitted).unwrap();
    let move_id = move_act["id"].as_str().unwrap().to_owned();
    let move_owner = move_act["owner"].as_str().unwrap().to_owned();
    let mut replaced_decl = emitted_val["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == move_id)
        .unwrap()
        .clone();
    replaced_decl["label"] = json!("Custom move through {$exit.name}");
    doc["replacements"] = json!([{
        "owner": move_owner,
        "section": "actions",
        "id": move_id,
        "declaration": replaced_decl
    }]);
    let repl_file = temp_file(
        "replaced_spatial.json",
        &serde_json::to_string_pretty(&doc).unwrap(),
    );
    let repl_json = run_ok(&[
        "compile",
        repl_file.to_str().unwrap(),
        "--list-actions",
        "--json",
    ]);
    let repl_list: Value = serde_json::from_str(&repl_json).unwrap();
    let repl_act = repl_list["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == move_id)
        .unwrap();
    assert_eq!(repl_act["owner"], move_owner);
    assert_eq!(repl_act["preset_kind"], "spatial");
    assert_eq!(repl_act["replaced"], true);
    let _ = fs::remove_file(&repl_file);
}

#[test]
fn cartographer_compile_report_attributes_sizes_and_views_and_rejects_bad_flags() {
    let human = run_ok(&[
        "compile",
        "fixtures/authoring/relay_registry.json",
        "--report",
    ]);
    assert!(human.contains("COMPILE REPORT relay_registry"));
    assert!(human.contains("Attribution by owner / preset"));
    assert!(human.contains("relay (record)"));
    assert!(human.contains("analysis (deductions)"));
    assert!(human.contains("Views (1):"));

    let json_out = run_ok(&[
        "compile",
        "fixtures/authoring/relay_registry.json",
        "--report",
        "--json",
        "--admission",
        "workshop-experimental",
    ]);
    let report: Value = serde_json::from_str(&json_out).expect("valid report JSON");
    assert_eq!(report["world_id"], "relay_registry");
    assert_eq!(report["admission_tier"], "workshop-experimental");
    assert_eq!(report["lowered_bytes"]["limit"], 10 * 1024 * 1024);
    assert!(report["authored_bytes"].as_u64().unwrap() > 0);
    assert!(report["lowered_bytes"]["used"].as_u64().unwrap() > 0);
    assert!(
        report["by_owner"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["owner"] == "relay"
                && o["preset_kind"] == "record"
                && o["bytes"].as_u64().unwrap() > 0)
    );
    assert_eq!(report["views"].as_array().unwrap().len(), 1);
    assert_eq!(report["views"][0]["id"], "desk");
    assert!(report["views"][0]["bytes"].as_u64().unwrap() > 0);

    // Invalid flag combinations exit with usage code 2.
    assert_eq!(
        run_raw(&[
            "compile",
            "fixtures/authoring/relay_registry.json",
            "--emit-core",
            "--json"
        ])
        .status
        .code(),
        Some(2)
    );
    assert_eq!(
        run_raw(&[
            "compile",
            "fixtures/authoring/relay_registry.json",
            "--list-actions",
            "--report"
        ])
        .status
        .code(),
        Some(2)
    );
}

#[test]
fn librarian_lantern_watch_starter_example_passes_full_workshop_workflow() {
    let author = "fixtures/examples/lantern_watch/author.json";
    let grammar = "fixtures/examples/lantern_watch/grammar.json";
    let events = "fixtures/examples/lantern_watch/events.json";

    // 1. compile --emit-core + validate
    let core_json = run_ok(&["compile", author, "--emit-core"]);
    let core_file = temp_file("lantern_watch_core.json", &core_json);
    let val_out: Value = serde_json::from_str(&run_ok(&[
        "validate",
        core_file.to_str().unwrap(),
        "--json",
    ]))
    .unwrap();
    assert_eq!(val_out["valid"], true);
    assert_eq!(val_out["world_id"], "lantern_watch");

    // 2. compile --list-actions & --report
    let actions: Value =
        serde_json::from_str(&run_ok(&["compile", author, "--list-actions", "--json"])).unwrap();
    assert_eq!(actions["action_count"], 8);
    let report: Value =
        serde_json::from_str(&run_ok(&["compile", author, "--report", "--json"])).unwrap();
    assert_eq!(report["views"].as_array().unwrap().len(), 2);

    // 3. check-text
    let check: Value = serde_json::from_str(&run_ok(&[
        "check-text",
        author,
        "--aliases",
        grammar,
        "--json",
    ]))
    .unwrap();
    assert_eq!(check["valid"], true);
    assert_eq!(check["compiled_selectors"]["used"], 1);
    assert_eq!(check["capture_first_diagnostics"]["used"], 1);

    // 4. run typed events to ending
    let run_json: Value = serde_json::from_str(&run_ok(&[
        "run",
        core_file.to_str().unwrap(),
        "--events",
        events,
        "--seed",
        "42",
        "--json",
    ]))
    .unwrap();
    let steps = run_json["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 5);
    assert_eq!(steps[4]["observation"]["ended"], "harbour_warned");

    // 5. split checkpoint save/restore matches uninterrupted run
    let all_events: Vec<Value> =
        serde_json::from_str(&fs::read_to_string(root().join(events)).unwrap()).unwrap();
    let part1 = temp_file(
        "lw_part1.json",
        &serde_json::to_string(&all_events[..2]).unwrap(),
    );
    let part2 = temp_file(
        "lw_part2.json",
        &serde_json::to_string(&all_events[2..]).unwrap(),
    );
    let save1 = std::env::temp_dir().join(format!(
        "thinkbrain-lw-save1-{}-{}.json",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let save2 = std::env::temp_dir().join(format!(
        "thinkbrain-lw-save2-{}-{}.json",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_file(&save1);
    let _ = fs::remove_file(&save2);

    let cp1: Value = serde_json::from_str(&run_ok(&[
        "checkpoint",
        author,
        "--seed",
        "42",
        "--events",
        part1.to_str().unwrap(),
        "--out",
        save1.to_str().unwrap(),
    ]))
    .unwrap();
    assert_eq!(cp1["committed"], 2);

    let cp2: Value = serde_json::from_str(&run_ok(&[
        "checkpoint",
        author,
        "--load",
        save1.to_str().unwrap(),
        "--events",
        part2.to_str().unwrap(),
        "--out",
        save2.to_str().unwrap(),
    ]))
    .unwrap();
    assert_eq!(cp2["committed"], 3);
    assert_eq!(cp2["observation"], steps[4]["observation"]);

    // 6. interactive play-text exercises reads, scoped slots, diagnostics, selector, and ending
    let script = concat!(
        "help\n",
        "inventory\n",
        "stamp\n",
        "take tinderbox\n",
        "light brass lantern\n",
        "lantern please\n",
        "take brass lantern\n",
        "light lantern\n",
        "go up\n",
        "light lantern\n",
        "draft lit\n",
        "stamp\n",
        "look\n",
        "q\n"
    );
    let mut child = cli()
        .args(["play-text", author, "--aliases", grammar, "--seed", "42"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn play-text");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(script.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "play-text failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let transcript = String::from_utf8(out.stdout).unwrap();
    assert!(transcript.contains("Lantern Watch — light the Brass Lantern"));
    assert!(transcript.contains("Carrying:\nTinderbox"));
    assert!(transcript.contains("No pending draft in the signal log to stamp."));
    assert!(transcript.contains("You are already carrying the tinderbox."));
    assert!(transcript.contains("You are not carrying any 'brass lantern' to light."));
    assert!(transcript.contains("Politeness is appreciated, but try a verb before 'lantern'."));
    assert!(transcript.contains("Carry the Brass Lantern up to the Parapet"));
    assert!(transcript.contains("The Brass Lantern flares bright against the harbour mist."));
    assert!(transcript.contains("You ink the signal log: harbour beacon lit."));
    assert!(transcript.contains("Watch complete: The harbour watch answers your lantern"));

    let _ = fs::remove_file(&core_file);
    let _ = fs::remove_file(&part1);
    let _ = fs::remove_file(&part2);
    let _ = fs::remove_file(&save1);
    let _ = fs::remove_file(&save2);
}

#[test]
fn librarian_world_core_authoring_guide_lamp_example_validates_and_runs() {
    let guide = fs::read_to_string(root().join("docs/WORLD-CORE-AUTHORING-GUIDE.md")).unwrap();
    let mut blocks = Vec::new();
    let mut rest = guide.as_str();
    while let Some(start) = rest.find("```json\n") {
        let after = &rest[start + "```json\n".len()..];
        let end = after.find("\n```").expect("closing fence");
        blocks.push(&after[..end]);
        rest = &after[end + 4..];
    }
    let lamp_world = blocks
        .iter()
        .find(|b| b.contains("\"world_id\": \"signal_lamp\""))
        .expect("lamp.json block in WORLD-CORE-AUTHORING-GUIDE.md");
    let lamp_events = blocks
        .iter()
        .find(|b| b.contains("\"action_id\": \"ignite\""))
        .expect("lamp_events.json block in WORLD-CORE-AUTHORING-GUIDE.md");

    let world_file = temp_file("guide_lamp.json", lamp_world);
    let events_file = temp_file("guide_lamp_events.json", lamp_events);
    let validated: Value = serde_json::from_str(&run_ok(&[
        "validate",
        world_file.to_str().unwrap(),
        "--json",
    ]))
    .unwrap();
    assert_eq!(validated["valid"], true);
    assert_eq!(validated["world_id"], "signal_lamp");

    let run_out: Value = serde_json::from_str(&run_ok(&[
        "run",
        world_file.to_str().unwrap(),
        "--events",
        events_file.to_str().unwrap(),
        "--seed",
        "42",
        "--json",
    ]))
    .unwrap();
    let steps = run_out["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0]["observation"]["ended"], "beacon_lit");
    assert_eq!(steps[1]["outcome"]["status"], "refused");
    assert_eq!(steps[1]["outcome"]["code"], "already_ended");

    let _ = fs::remove_file(&world_file);
    let _ = fs::remove_file(&events_file);
}

#[test]
fn quill_signal_chime_documented_blocks_first_match_and_cue_rollback() {
    let author = "fixtures/examples/signal_chime/author.json";
    let events = "fixtures/examples/signal_chime/events.json";
    let core = run_ok(&["compile", author, "--emit-core"]);
    let file = temp_file("signal_chime_core.json", &core);
    let path = file.to_str().unwrap();
    let valid: Value = serde_json::from_str(&run_ok(&["validate", path, "--json"])).unwrap();
    assert_eq!(valid["valid"], true);
    let args = ["run", path, "--events", events, "--seed", "42", "--json"];
    let output = run_ok(&args);
    assert_eq!(output, run_ok(&args));
    let report: Value = serde_json::from_str(&output).unwrap();
    let steps = report["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 3);
    assert_eq!(steps[0]["outcome"]["status"], "refused");
    assert_eq!(steps[0]["observation"], report["initial_observation"]);
    assert!(!output.contains("cancelled_click"));
    assert_eq!(steps[1]["outcome"]["status"], "committed");
    assert_eq!(steps[1]["outcome"]["media_cues"], json!([]));
    assert_eq!(steps[1]["observation"]["step"], "1");
    assert!(output.contains("One signal remains."));
    assert_eq!(steps[2]["outcome"]["status"], "committed");
    assert_eq!(steps[2]["observation"]["step"], "2");
    assert_eq!(steps[2]["observation"]["ended"], "signal_complete");
    let cues = steps[2]["outcome"]["media_cues"].as_array().unwrap();
    assert_eq!(cues.len(), 1);
    assert_eq!(cues[0]["asset_id"], "signal_chime");
    let _ = fs::remove_file(&file);
}

#[test]
fn quill_optional_phrase_diagnostics_identify_brackets_not_slots() {
    let author = "fixtures/examples/lantern_watch/author.json";
    let source = fs::read_to_string(root().join("fixtures/examples/lantern_watch/grammar.json"))
        .unwrap();
    for section in ["patterns", "diagnostics"] {
        let mut grammar: Value = serde_json::from_str(&source).unwrap();
        grammar[section][0]["template"] = json!("@take [to the] {item}");
        let file = temp_file("optional_phrase.json", &grammar.to_string());
        let out = run_raw(&[
            "check-text",
            author,
            "--aliases",
            file.to_str().unwrap(),
            "--json",
        ]);
        assert!(!out.status.success());
        let result: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert!(result["error"]["path"].as_str().unwrap().contains(section));
        assert!(
            result["error"]["message"]
                .as_str()
                .unwrap()
                .contains("optional literals must be single whole tokens")
        );
        let _ = fs::remove_file(&file);
    }
}

#[test]
fn quill_text_playtest_echo_and_opening_order() {
    let author = "fixtures/examples/lantern_watch/author.json";
    let grammar = "fixtures/examples/lantern_watch/grammar.json";
    let mut child = cli()
        .args([
            "play-text",
            author,
            "--aliases",
            grammar,
            "--seed",
            "42",
            "--echo-input",
            "--compact",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"stamp\nhelp\n\x1b[31munknown\nq\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let transcript = String::from_utf8(output.stdout).unwrap();
    assert!(
        transcript.find("Lantern Watch").unwrap()
            < transcript.find("lantern_watch | Step 0").unwrap()
    );
    assert!(transcript.contains("Input: stamp"));
    assert!(transcript.contains("Input: help"));
    assert!(transcript.contains("Input: q"));
    assert!(!transcript.contains('\u{1b}'));
    assert_eq!(transcript.matches("lantern_watch | Step 0").count(), 1);
}

#[test]
fn quill_human_replay_reports_ending_only_once_after_post_ending_refusal() {
    let core = run_ok(&[
        "compile",
        "fixtures/examples/signal_chime/author.json",
        "--emit-core",
    ]);
    let file = temp_file("signal_chime_core_human.json", &core);
    let events = temp_file(
        "signal_chime_post_ending.json",
        r#"[{"kind":"player_action","action_id":"ring"},{"kind":"player_action","action_id":"ring"},{"kind":"player_action","action_id":"ring"}]"#,
    );
    let transcript = run_ok(&[
        "run",
        file.to_str().unwrap(),
        "--events",
        events.to_str().unwrap(),
        "--seed",
        "42",
    ]);
    assert_eq!(transcript.matches("The adventure has ended.").count(), 1);
    assert!(transcript.contains("Attempt 3:"));
    let _ = fs::remove_file(&file);
    let _ = fs::remove_file(&events);
}

#[test]
fn quill_shared_tick_includes_owner_checked_generated_movement() {
    let author = "fixtures/authoring/spatial_workshop.json";
    let mut doc: Value =
        serde_json::from_str(&fs::read_to_string(root().join(author)).unwrap()).unwrap();
    let emitted: Value = serde_json::from_str(&run_ok(&["compile", author, "--emit-core"]))
        .unwrap();
    let mut movement = emitted["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["id"] == "map_move")
        .unwrap()
        .clone();
    doc["core"]["kinds"]["Clock"] = json!({
        "properties": {
            "remaining": {
                "type": "int", "default": 3, "min": 0, "max": 3,
                "overflow_policy": "reject", "underflow_policy": "reject"
            }
        }
    });
    doc["core"]["entities"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"clock","kind":"Clock"}));
    doc["core"]["blocks"] = json!({
        "tick": {
            "effects": [
                {"op":"adjust_int","entity":"clock","prop":"remaining","delta":-1}
            ]
        }
    });
    doc["core"]["views"] = json!([{
        "id":"clock_status",
        "title":"Clock",
        "sections":[{
            "kind":"property_list",
            "title":"Time",
            "entries":[{"entity":"clock","prop":"remaining","label":"Remaining"}]
        }]
    }]);
    let tick = json!({"op":"call","block":"tick"});
    doc["core"]["actions"][0]["rules"][0]["effects"]
        .as_array_mut()
        .unwrap()
        .push(tick.clone());
    movement["rules"]
        .as_array_mut()
        .unwrap()
        .last_mut()
        .unwrap()["effects"]
        .as_array_mut()
        .unwrap()
        .push(tick);
    doc["replacements"] = json!([{
        "owner":"map",
        "section":"actions",
        "id":"map_move",
        "declaration":movement
    }]);
    let source = temp_file("timed_spatial.json", &doc.to_string());
    let core = run_ok(&["compile", source.to_str().unwrap(), "--emit-core"]);
    let core_file = temp_file("timed_spatial_core.json", &core);
    let events = temp_file(
        "timed_spatial_events.json",
        r#"[{"kind":"player_action","action_id":"map_move","bindings":{"exit":"map_exit_north"}},{"kind":"player_action","action_id":"raise_gate"},{"kind":"player_action","action_id":"map_move","bindings":{"exit":"map_exit_north"}}]"#,
    );
    let output: Value = serde_json::from_str(&run_ok(&[
        "run",
        core_file.to_str().unwrap(),
        "--events",
        events.to_str().unwrap(),
        "--seed",
        "42",
        "--json",
    ]))
    .unwrap();
    let steps = output["steps"].as_array().unwrap();
    assert_eq!(steps[0]["outcome"]["status"], "refused");
    assert_eq!(steps[0]["observation"], output["initial_observation"]);
    for (index, remaining) in [(1, "2"), (2, "1")] {
        assert_eq!(steps[index]["outcome"]["status"], "committed");
        let clock = steps[index]["observation"]["views"]
            .as_array()
            .unwrap()
            .iter()
            .find(|view| view["id"] == "clock_status")
            .unwrap();
        assert_eq!(clock["sections"][0]["entries"][0]["value"], remaining);
    }
    for file in [source, core_file, events] {
        let _ = fs::remove_file(file);
    }
}
