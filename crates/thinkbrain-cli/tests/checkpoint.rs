use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use thinkbrain_core::Limits;

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "thinkbrain-checkpoint-test-{}-{n}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn world() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/authoring/curiosity_workshop.json")
}

fn invoke(world: &Path, out: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_thinkbrain"))
        .arg("checkpoint")
        .arg(world)
        .arg("--out")
        .arg(out)
        .args(extra)
        .output()
        .unwrap()
}

fn success(out: Output) -> Value {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn events(path: &Path, value: Value) {
    fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
}

#[test]
fn split_checkpoint_replay_is_byte_identical_to_uninterrupted_replay() {
    let tmp = Scratch::new();
    let first = tmp.file("first.json");
    let resumed = tmp.file("resumed.json");
    let continuous = tmp.file("continuous.json");
    let a = tmp.file("a.json");
    let b = tmp.file("b.json");
    let ab = tmp.file("ab.json");
    let greet = json!({"kind":"player_action","action_id":"greet_beekeeper",
                       "bindings":{"target":"beekeeper"}});
    let refusal = json!({"kind":"player_action","action_id":"missing"});
    let tend = json!({"kind":"player_action","action_id":"tend_hive",
                      "bindings":{"target":"hive"}});
    events(&a, json!([greet.clone()]));
    events(&b, json!([refusal.clone(), tend.clone()]));
    events(&ab, json!([greet, refusal, tend]));
    let start = success(invoke(
        &world(),
        &first,
        &["--seed", "42", "--events", a.to_str().unwrap()],
    ));
    assert_eq!(start["committed"], 1);
    let end = success(invoke(
        &world(),
        &resumed,
        &[
            "--load",
            first.to_str().unwrap(),
            "--events",
            b.to_str().unwrap(),
        ],
    ));
    assert_eq!(end["committed"], 1);
    assert_eq!(end["refused"], 1);
    let direct = success(invoke(
        &world(),
        &continuous,
        &["--seed", "42", "--events", ab.to_str().unwrap()],
    ));
    assert_eq!(end["observation"], direct["observation"]);
    assert_eq!(fs::read(resumed).unwrap(), fs::read(continuous).unwrap());
}

#[test]
fn checkpoint_refuses_overwrite_bad_load_and_conflicting_options() {
    let tmp = Scratch::new();
    let initial = tmp.file("initial.json");
    let bad = tmp.file("bad.json");
    let fresh = tmp.file("fresh.json");
    let world = world();
    success(invoke(&world, &initial, &[]));
    let original = fs::read(&initial).unwrap();
    let current: Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(
        current["snapshot_schema_version"],
        "thinkbrain-snapshot-exp-2"
    );

    // Valid JSON is not necessarily a valid canonical save.
    fs::write(&bad, serde_json::to_vec_pretty(&current).unwrap()).unwrap();
    assert!(
        !invoke(&world, &fresh, &["--load", bad.to_str().unwrap()])
            .status
            .success()
    );
    assert!(!fresh.exists());
    let mut retired = current.clone();
    retired["snapshot_schema_version"] = json!("thinkbrain-snapshot-exp-1");
    fs::write(&bad, serde_json::to_vec(&retired).unwrap()).unwrap();
    assert!(
        !invoke(&world, &fresh, &["--load", bad.to_str().unwrap()])
            .status
            .success()
    );
    assert!(!fresh.exists());
    assert_eq!(fs::read(&initial).unwrap(), original);
    assert!(!invoke(&world, &initial, &["--seed", "17"]).status.success());
    assert_eq!(fs::read(&initial).unwrap(), original);

    let mut tampered: Value = serde_json::from_slice(&original).unwrap();
    tampered["world_digest"] = json!("wrong");
    fs::write(&bad, serde_json::to_vec(&tampered).unwrap()).unwrap();
    assert!(
        !invoke(&world, &fresh, &["--load", bad.to_str().unwrap()])
            .status
            .success()
    );
    assert!(!fresh.exists());
    assert!(
        !invoke(
            &world,
            &fresh,
            &["--seed", "1", "--load", initial.to_str().unwrap()]
        )
        .status
        .success()
    );
    assert!(!fresh.exists());

    fs::write(
        &bad,
        b"[{\"kind\":\"player_action\",\"action_id\":\"a\",\"action_id\":\"b\"}]",
    )
    .unwrap();
    assert!(
        !invoke(&world, &fresh, &["--events", bad.to_str().unwrap()])
            .status
            .success()
    );
    assert!(!fresh.exists());
}

#[test]
fn checkpoint_enforces_selected_event_source_byte_limit() {
    let tmp = Scratch::new();
    let input = tmp.file("events.json");
    let world = world();
    for (name, limit, admission) in [
        ("default", Limits::default().max_source_bytes, &[][..]),
        (
            "conservative",
            256 * 1024,
            &["--admission", "conservative"][..],
        ),
    ] {
        // Valid JSON at the byte ceiling must be accepted; a single trailing
        // space above it must fail for size, not for JSON syntax.
        let mut raw = b"[]".to_vec();
        raw.resize(limit, b' ');
        fs::write(&input, &raw).unwrap();
        let mut args = vec!["--events", input.to_str().unwrap()];
        args.extend_from_slice(admission);
        let accepted = tmp.file(&format!("{name}-accepted.json"));
        let report = success(invoke(&world, &accepted, &args));
        assert_eq!(report["committed"], 0);
        assert!(accepted.exists());

        raw.push(b' ');
        fs::write(&input, &raw).unwrap();
        let refused = tmp.file(&format!("{name}-refused.json"));
        let result = invoke(&world, &refused, &args);
        assert!(!result.status.success());
        let stderr = String::from_utf8_lossy(&result.stderr);
        let expected = format!(
            "parsing events: JSON payload size {} exceeds limit {limit}",
            limit + 1
        );
        assert!(stderr.contains(&expected), "{stderr}");
        assert!(!refused.exists());
    }
    assert_no_temporary_files(&tmp);
}

fn assert_no_temporary_files(tmp: &Scratch) {
    assert!(!fs::read_dir(&tmp.0).unwrap().any(|entry| {
        entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".thinkbrain-checkpoint-")
    }));
}

fn rng_stress_world() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/athenaeum/tx_semantics.json")
}

#[test]
fn observation_budget_failure_does_not_publish_a_checkpoint() {
    let tmp = Scratch::new();
    let out = tmp.file("save.json");
    let event_file = tmp.file("roll.json");
    events(
        &event_file,
        json!([{"kind":"player_action","action_id":"roll","bindings":{"c":"cell0"}}]),
    );
    let result = invoke(
        &rng_stress_world(),
        &out,
        &["--seed", "42", "--events", event_file.to_str().unwrap()],
    );
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("total affordance budget (64) exceeded")
    );
    assert!(!out.exists());
    assert_no_temporary_files(&tmp);
}

#[test]
fn rng_state_survives_split_checkpoint_replay() {
    let tmp = Scratch::new();
    // The Athenaeum stress fixture advertises more than 64 affordances.
    // Use a test-local copy that hides its two combinatorial action families.
    // Preserve the RNG action, all action eligibility, and the Core budgets.
    let mut source: Value = serde_json::from_slice(&fs::read(rng_stress_world()).unwrap()).unwrap();
    for action in source["actions"].as_array_mut().unwrap() {
        if matches!(action["id"].as_str(), Some("copy" | "pair")) {
            action["discover_when"] = json!({"op": "false"});
        }
    }
    let world = tmp.file("rng-world.json");
    fs::write(&world, serde_json::to_vec(&source).unwrap()).unwrap();
    let a = tmp.file("a.json");
    let b = tmp.file("b.json");
    let ab = tmp.file("ab.json");
    let first = tmp.file("first.json");
    let resumed = tmp.file("resumed.json");
    let direct = tmp.file("direct.json");
    let roll = json!({"kind":"player_action","action_id":"roll","bindings":{"c":"cell0"}});
    events(&a, json!([roll.clone()]));
    events(&b, json!([roll.clone(), roll.clone()]));
    events(&ab, json!([roll.clone(), roll.clone(), roll]));
    let start = success(invoke(
        &world,
        &first,
        &["--seed", "42", "--events", a.to_str().unwrap()],
    ));
    assert_eq!(start["committed"], 1);
    let first_state: Value = serde_json::from_slice(&fs::read(&first).unwrap()).unwrap();
    assert_ne!(first_state["rng_state"], first_state["rng_seed"]);
    let end = success(invoke(
        &world,
        &resumed,
        &[
            "--load",
            first.to_str().unwrap(),
            "--events",
            b.to_str().unwrap(),
        ],
    ));
    assert_eq!(end["committed"], 2);
    let uninterrupted = success(invoke(
        &world,
        &direct,
        &["--seed", "42", "--events", ab.to_str().unwrap()],
    ));
    assert_eq!(uninterrupted["committed"], 3);
    assert_eq!(end["observation"], uninterrupted["observation"]);
    assert_eq!(fs::read(resumed).unwrap(), fs::read(direct).unwrap());
    assert_no_temporary_files(&tmp);
}

#[test]
fn same_load_and_output_is_refused_and_help_accepts_admission() {
    let tmp = Scratch::new();
    let initial = tmp.file("initial.json");
    success(invoke(&world(), &initial, &[]));
    let original = fs::read(&initial).unwrap();
    assert!(
        !invoke(&world(), &initial, &["--load", initial.to_str().unwrap()])
            .status
            .success()
    );
    assert_eq!(fs::read(&initial).unwrap(), original);
    assert_no_temporary_files(&tmp);
    let out = Command::new(env!("CARGO_BIN_EXE_thinkbrain"))
        .args([
            "checkpoint",
            "--admission",
            "workshop-experimental",
            "--help",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("checkpoint"));
}

#[cfg(unix)]
#[test]
fn dangling_symlink_cannot_be_clobbered_or_followed() {
    let tmp = Scratch::new();
    let dest = tmp.file("dangling.json");
    let missing = tmp.file("missing.json");
    std::os::unix::fs::symlink(&missing, &dest).unwrap();
    assert!(!invoke(&world(), &dest, &[]).status.success());
    assert_eq!(fs::read_link(&dest).unwrap(), missing);
    assert!(!missing.exists());
    assert_no_temporary_files(&tmp);
}

#[test]
fn records_checkpoint_resumes_a_synthetic_walkthrough() {
    // Public counterpart of the private Errata walkthrough resume: split save/restore over the
    // synthetic seed vault (records, deductions, journal, dialogue, items, rooms, an ending).
    let tmp = Scratch::new();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/synthetic/seed_vault");
    let world = root.join("world.json");
    let seed = "7".to_owned();
    let actions: Vec<Value> = [
        ("talk", json!({"person": "ines"})),
        ("study_compare", json!({"a": "lot_card", "b": "germ_log"})),
        ("take", json!({"item": "keeper_seal"})),
        ("lot1_draft_viable", json!({})),
        ("lot1_commit", json!({})),
        ("move", json!({"exit": "hall_north"})),
        ("take", json!({"item": "tray_seven"})),
        ("lot2_draft_vented", json!({})),
        ("lot2_commit", json!({})),
    ]
    .into_iter()
    .map(|(id, bindings)| json!({"kind": "player_action", "action_id": id, "bindings": bindings}))
    .collect();
    let split = actions.len() / 2;
    let a = tmp.file("a.json");
    let b = tmp.file("b.json");
    let ab = tmp.file("ab.json");
    events(&a, json!(&actions[..split]));
    events(&b, json!(&actions[split..]));
    events(&ab, json!(&actions));
    let first = tmp.file("first.json");
    let resumed = tmp.file("resumed.json");
    let direct = tmp.file("direct.json");
    success(invoke(
        &world,
        &first,
        &["--seed", &seed, "--events", a.to_str().unwrap()],
    ));
    let saved = fs::read(&first).unwrap();
    let end = success(invoke(
        &world,
        &resumed,
        &[
            "--load",
            first.to_str().unwrap(),
            "--events",
            b.to_str().unwrap(),
        ],
    ));
    let uninterrupted = success(invoke(
        &world,
        &direct,
        &["--seed", &seed, "--events", ab.to_str().unwrap()],
    ));
    assert_eq!(end["observation"], uninterrupted["observation"]);
    assert_eq!(fs::read(&resumed).unwrap(), fs::read(direct).unwrap());
    assert_eq!(fs::read(&first).unwrap(), saved);
    let final_state: Value = serde_json::from_slice(&fs::read(&resumed).unwrap()).unwrap();
    assert_eq!(final_state["ended"], "morning_truck");
    assert_no_temporary_files(&tmp);
}
