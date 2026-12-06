use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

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
    let drink = json!({"kind":"player_action","action_id":"drink_bartender",
                       "bindings":{"target":"bartender"}});
    let refusal = json!({"kind":"player_action","action_id":"missing"});
    let lick = json!({"kind":"player_action","action_id":"lick_wall",
                      "bindings":{"target":"wall"}});
    events(&a, json!([drink.clone()]));
    events(&b, json!([refusal.clone(), lick.clone()]));
    events(&ab, json!([drink, refusal, lick]));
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
    fs::write(&bad, vec![b' '; 256 * 1024 + 1]).unwrap();
    assert!(
        !invoke(&world, &fresh, &["--events", bad.to_str().unwrap()])
            .status
            .success()
    );
    assert!(!fresh.exists());
}
