//! Exercise authoring through the real creator CLI and core replay contract.

use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use thinkbrain_core::{
    Event, Session, StepOutcome, compile_world_bytes, compile_world_bytes_with_limits,
};

const SOURCE: &str = include_str!("../../../fixtures/authoring/spatial_workshop.json");
const HANDWRITTEN: &str = include_str!("../../../fixtures/authoring/spatial_workshop_core.json");

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_thinkbrain"))
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/authoring")
        .join(name)
}

// Local temp input only, with exclusive creation and cleanup even on failure.
struct InputFile(PathBuf);

impl Drop for InputFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn compile_input(raw: &[u8]) -> Output {
    compile_input_with(raw, &[])
}

fn temp_input(raw: &[u8]) -> InputFile {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (path, mut file) = loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "thinkbrain-author-test-{}-{n}.json",
            std::process::id()
        ));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => break (InputFile(path), file),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(err) => panic!("temp input: {err}"),
        }
    };
    file.write_all(raw).unwrap();
    drop(file);
    path
}

fn compile_input_with(raw: &[u8], extra: &[&str]) -> Output {
    let path = temp_input(raw);
    cli()
        .arg("compile")
        .arg(&path.0)
        .arg("--emit-core")
        .args(extra)
        .output()
        .unwrap()
}

fn emit(raw: &[u8]) -> Vec<u8> {
    let result = compile_input(raw);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

fn rejected(raw: &[u8]) {
    let result = compile_input(raw);
    assert!(!result.status.success());
    assert!(result.stdout.is_empty(), "partial core output");
    assert!(!result.stderr.is_empty());
}

fn event(action: &str, exit: Option<&str>) -> Event {
    Event::PlayerAction {
        action_id: action.to_owned(),
        bindings: exit
            .map(|id| [("exit".to_owned(), id.to_owned())].into_iter().collect())
            .unwrap_or_default(),
    }
}

#[test]
fn handwritten_core_and_lowering_have_identical_replay_and_snapshots() {
    let bytes = emit(SOURCE.as_bytes());
    assert_eq!(bytes, emit(SOURCE.as_bytes()));
    let generated = compile_world_bytes(&bytes).unwrap();
    let expected = compile_world_bytes(HANDWRITTEN.as_bytes()).unwrap();
    assert_eq!(generated.world_digest(), expected.world_digest());
    let mut a = Session::new(generated, 42);
    let mut b = Session::new(expected, 42);
    let start = a.observe().unwrap();
    let visible = serde_json::to_string(&start).unwrap();
    assert!(visible.contains("north gate"));
    assert!(!visible.contains("secret hatch"));
    assert!(!visible.contains("map_exit_hatch"));
    assert!(!visible.contains("south passage"));
    let baseline = a.export_snapshot_json().unwrap();
    let blocked = event("map_move", Some("map_exit_north"));
    let refusal = a.step(blocked.clone());
    assert!(matches!(&refusal, StepOutcome::Refused(r) if r.message == "The gate is closed."));
    assert_eq!(refusal, b.step(blocked));
    assert_eq!(a.export_snapshot_json().unwrap(), baseline);
    assert_eq!(a.observe().unwrap(), start);

    let wrong_room = event("map_move", Some("map_exit_south"));
    let wrong = a.step(wrong_room.clone());
    assert!(matches!(wrong, StepOutcome::Refused(_)));
    assert_eq!(wrong, b.step(wrong_room));
    assert_eq!(a.export_snapshot_json().unwrap(), baseline);

    let script = [
        event("raise_gate", None),
        event("map_move", Some("map_exit_north")),
        event("map_move", Some("map_exit_south")),
        // Explicit typed experimentation is still allowed; discovery is not eligibility.
        event("map_move", Some("map_exit_hatch")),
    ];
    for (index, action) in script.into_iter().enumerate() {
        let first = a.step(action.clone());
        assert!(matches!(first, StepOutcome::Committed { .. }));
        assert_eq!(first, b.step(action));
        let observed = a.observe().unwrap();
        assert_eq!(observed, b.observe().unwrap());
        let rendered = serde_json::to_string(&observed).unwrap();
        if index == 0 {
            assert!(rendered.contains("The gate is raised."));
        } else if index == 1 {
            assert!(rendered.contains("Vault: A room of ledgers."));
            assert!(!rendered.contains("north gate"));
        } else if index == 3 {
            assert!(rendered.contains("Annex: A secret annex."));
        }
        let snap = a.export_snapshot_json().unwrap();
        assert_eq!(snap, b.export_snapshot_json().unwrap());
        let mut restored = Session::new(compile_world_bytes(&bytes).unwrap(), 0);
        restored.restore_snapshot_bytes(snap.as_bytes()).unwrap();
        assert_eq!(restored.observe().unwrap(), observed);
        a = restored;
    }
}

#[test]
fn raw_bypass_and_whole_declaration_override_are_explicit() {
    let output = cli()
        .arg("compile")
        .arg(fixture("spatial_workshop_core.json"))
        .arg("--emit-core")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, HANDWRITTEN.as_bytes());
    let mut doc: Value = serde_json::from_str(SOURCE).unwrap();
    doc["replacements"] = json!([{
        "owner": "map", "section": "views", "id": "map_scene",
        "declaration": {"id": "map_scene", "title": "Custom", "sections": [
            {"kind": "text", "fallback": "A completely different authored view."}
        ]}
    }]);
    let lowered = emit(&serde_json::to_vec(&doc).unwrap());
    let session = Session::new(compile_world_bytes(&lowered).unwrap(), 42);
    assert_eq!(session.observe().unwrap().views[0].title, "Custom");
    doc["replacements"][0]["owner"] = json!("someone_else");
    rejected(&serde_json::to_vec(&doc).unwrap());
    doc["replacements"][0]["owner"] = json!("map");
    let duplicate = doc["replacements"][0].clone();
    doc["replacements"].as_array_mut().unwrap().push(duplicate);
    rejected(&serde_json::to_vec(&doc).unwrap());
}

#[test]
fn composed_instances_and_raw_fragments_remain_independent() {
    let mut doc: Value = serde_json::from_str(SOURCE).unwrap();
    let mut other = doc["presets"][0].clone();
    other["id"] = json!("other");
    doc["presets"].as_array_mut().unwrap().push(other);
    let bytes = emit(&serde_json::to_vec(&doc).unwrap());
    let mut session = Session::new(compile_world_bytes(&bytes).unwrap(), 42);
    assert_eq!(session.observe().unwrap().views.len(), 2);
    assert!(matches!(
        session.step(event("raise_gate", None)),
        StepOutcome::Committed { .. }
    ));
    assert!(matches!(
        session.step(event("map_move", Some("map_exit_north"))),
        StepOutcome::Committed { .. }
    ));
    let obs = session.observe().unwrap();
    assert!(
        serde_json::to_string(&obs.views[0])
            .unwrap()
            .contains("Vault")
    );
    assert!(
        serde_json::to_string(&obs.views[1])
            .unwrap()
            .contains("gate is raised")
    );
}

#[test]
fn strict_input_collisions_unknown_fields_and_limits_fail_closed() {
    let original: Value = serde_json::from_str(SOURCE).unwrap();
    rejected(br#"{"schema_version":"thinkbrain-author-exp-1","schema_version":"thinkbrain-author-exp-1"}"#);
    let mut retired = original.clone();
    retired["schema_version"] = json!("thinkbrain-author-exp-0");
    rejected(&serde_json::to_vec(&retired).unwrap());
    rejected(&vec![
        b' ';
        thinkbrain_core::Limits::default().max_source_bytes + 1
    ]);

    let mut bad = original.clone();
    bad["presets"][0]["unknown"] = json!(true);
    rejected(&serde_json::to_vec(&bad).unwrap());
    let mut bad = original.clone();
    bad["presets"][0]["exits"][0]["to"] = json!("missing_room");
    rejected(&serde_json::to_vec(&bad).unwrap());
    let mut bad = original.clone();
    bad["presets"][0]["id"] = json!("Invalid ID");
    rejected(&serde_json::to_vec(&bad).unwrap());
    let mut bad = original.clone();
    let duplicate = bad["presets"][0].clone();
    bad["presets"].as_array_mut().unwrap().push(duplicate);
    rejected(&serde_json::to_vec(&bad).unwrap());
    let mut bad = original.clone();
    bad["core"]["entities"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": "map_player", "kind": "Switch"}));
    rejected(&serde_json::to_vec(&bad).unwrap());
    let mut bad = original.clone();
    bad["presets"][0]["exits"][0]["discover_when"] = json!({"op": "unknown"});
    rejected(&serde_json::to_vec(&bad).unwrap());
    let mut bad = original.clone();
    bad["presets"][0]["rooms"] = json!(
        (0..256)
            .map(|n| json!({"id": format!("r{n}"), "name": "Room", "description": "Room"}))
            .collect::<Vec<_>>()
    );
    rejected(&serde_json::to_vec(&bad).unwrap());

    // The generated-node and entity limits are exercised, each with its own explicit limits and
    // an assertion on the specific rejection reason, in `author::tests` (not here, where a
    // rejection for some unrelated reason would also pass).
}

fn padded(raw: &str, to: usize) -> Vec<u8> {
    let mut v = raw.as_bytes().to_vec();
    assert!(v.len() < to);
    v.resize(to, b' ');
    v
}

#[test]
fn admission_profile_is_explicit_and_applied_to_reading_and_compilation() {
    let defaults = thinkbrain_core::Limits::default();
    assert_eq!(defaults, thinkbrain_core::Limits::conservative());
    assert_eq!(defaults.max_source_bytes, 256 * 1024);
    assert_eq!(defaults.max_json_nodes, 20_000);
    let expanded = thinkbrain_core::Limits::expanded();
    let formerly_too_big = padded(HANDWRITTEN, defaults.max_source_bytes + 1);
    assert!(!compile_input(&formerly_too_big).status.success());
    let old_refusal = compile_input_with(&formerly_too_big, &["--admission", "conservative"]);
    assert!(!old_refusal.status.success());
    assert!(String::from_utf8_lossy(&old_refusal.stderr).contains("exceeds limit 262144"));
    let explicit = compile_input_with(&formerly_too_big, &["--admission", "expanded"]);
    assert!(explicit.status.success());
    assert_eq!(explicit.stdout, formerly_too_big);
    let workshop = thinkbrain_core::Limits::workshop_experimental();
    let at_expanded = padded(HANDWRITTEN, expanded.max_source_bytes);
    assert!(
        compile_input_with(&at_expanded, &["--admission", "expanded"])
            .status
            .success()
    );
    let over_conservative = padded(HANDWRITTEN, expanded.max_source_bytes + 1);
    let expanded_refusal = compile_input_with(&over_conservative, &["--admission", "expanded"]);
    assert!(!expanded_refusal.status.success());
    assert!(String::from_utf8_lossy(&expanded_refusal.stderr).contains("exceeds limit 1048576"));
    assert!(over_conservative.len() <= workshop.max_source_bytes);

    // Default: refused for the byte limit, and the refusal names that limit.
    let refused = compile_input(&over_conservative);
    assert!(!refused.status.success());
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(stderr.contains("exceeds limit 262144"), "{stderr}");
    let explicit = compile_input_with(&over_conservative, &["--admission", "conservative"]);
    assert!(!explicit.status.success());

    // Explicit workshop admission accepts the same bytes, and the output is the same world.
    let accepted = compile_input_with(
        &over_conservative,
        &["--admission", "workshop-experimental"],
    );
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    let baseline = compile_input(HANDWRITTEN.as_bytes());
    assert!(baseline.status.success());
    assert_eq!(accepted.stdout.len(), over_conservative.len());
    // The raw bypass returns the bytes unchanged, so the padded output is only loadable under the
    // same explicit admission. Under the conservative default it is refused for size.
    assert!(compile_world_bytes(&accepted.stdout).is_err());
    let horizon = compile_input_with(
        &over_conservative,
        &["--admission", "workshop-open-horizon"],
    );
    assert!(horizon.status.success());
    assert_eq!(horizon.stdout, accepted.stdout);
    let a = compile_world_bytes_with_limits(&accepted.stdout, workshop.clone()).unwrap();
    let b = compile_world_bytes(&baseline.stdout).unwrap();
    assert_eq!(a.world_digest(), b.world_digest());
    assert_eq!(a.execution_profile_id(), b.execution_profile_id());

    // Beyond even the workshop ceiling is still refused.
    let too_big = padded(HANDWRITTEN, workshop.max_source_bytes + 1);
    let r = compile_input_with(&too_big, &["--admission", "workshop-experimental"]);
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("exceeds limit 10485760"));
}

#[test]
fn unsupported_admission_profile_is_refused_not_substituted() {
    let out = compile_input_with(HANDWRITTEN.as_bytes(), &["--admission", "huge"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("unsupported admission profile"), "{stderr}");
    assert!(stderr.contains("not substituted"), "{stderr}");
    let missing = compile_input_with(HANDWRITTEN.as_bytes(), &["--admission"]);
    assert_eq!(missing.status.code(), Some(2));
    let twice = compile_input_with(
        HANDWRITTEN.as_bytes(),
        &[
            "--admission",
            "conservative",
            "--admission",
            "workshop-experimental",
        ],
    );
    assert_eq!(twice.status.code(), Some(2));
}

#[test]
fn raw_exp1_and_text_player_share_the_selected_admission() {
    let source = include_str!("../../../fixtures/rules_shared/dance.json");
    let original = compile_input(source.as_bytes());
    assert!(
        original.status.success(),
        "{}",
        String::from_utf8_lossy(&original.stderr)
    );
    assert_eq!(original.stdout, source.as_bytes());

    let padded = padded(
        source,
        thinkbrain_core::Limits::default().max_source_bytes + 1,
    );
    rejected(&padded);
    let workshop = compile_input_with(&padded, &["--admission", "workshop-experimental"]);
    assert!(workshop.status.success());
    assert_eq!(workshop.stdout, padded);

    let world = temp_input(&padded);
    let aliases = temp_input(
        &serde_json::to_vec(&json!({
            "schema_version": "thinkbrain-text-exp-0",
            "world_id": "dance_fixture",
            "routes": [
                {"phrase": "challenge bartender to dance-off", "action_id": "challenge"},
                {"phrase": "dance with bartender", "action_id": "dance"},
                {"phrase": "dance a jig", "action_id": "jig"},
                {"phrase": "boogie", "action_id": "boogie"}
            ]
        }))
        .unwrap(),
    );
    let play = |extra: &[&str]| {
        let mut child = cli()
            .arg("play-text")
            .arg(&world.0)
            .arg("--aliases")
            .arg(&aliases.0)
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A rejected preparation can close stdin before the write.
        let _ = child.stdin.take().unwrap().write_all(
            b"challenge bartender to dance-off\ndance with bartender\ndance a jig\nboogie\nq\n",
        );
        child.wait_with_output().unwrap()
    };
    let default = play(&[]);
    assert!(!default.status.success());
    assert!(default.stdout.is_empty());
    let accepted = play(&["--admission", "workshop-experimental"]);
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    let transcript = String::from_utf8(accepted.stdout).unwrap();
    assert_eq!(transcript.matches("Committed step ").count(), 4);
    assert!(transcript.contains("The defeated bartender slides the old cellar key"));
    assert!(!transcript.contains("Command not understood."));
}
