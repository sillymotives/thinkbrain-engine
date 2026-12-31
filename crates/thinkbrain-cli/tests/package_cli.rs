//! End-to-end CLI integration tests for Mission TBP-001:
//! `thinkbrain check`, `thinkbrain inspect`, and `thinkbrain play <adventure.tbp>`.

use ed25519_dalek::SigningKey;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use thinkbrain_package::{PackSpec, PackageAdmissionTier, pack_signed, pack_unsigned};

const LOCKED_DOOR_REL: &str = "../../fixtures/scenarios/locked_door.json";
const LOCKED_DOOR_BYTES: &[u8] = include_bytes!("../../../fixtures/scenarios/locked_door.json");

const LOCKED_DOOR_GRAMMAR: &[u8] = br#"{
  "schema_version": "thinkbrain-text-exp-1",
  "world_id": "locked_door",
  "routes": [
    {"phrase": "take key", "action_id": "take_item", "bindings": {"item": "brass_key"}},
    {"phrase": "unlock door", "action_id": "unlock_door", "bindings": {"door": "iron_door", "key": "brass_key"}},
    {"phrase": "go door", "action_id": "pass_door", "bindings": {"door": "iron_door"}}
  ],
  "reads": [
    {"template": "look", "view": "scene", "show_view_title": false}
  ],
  "presentation": {
    "opening_lines": ["A dim stone cell."],
    "ended_by_id": {"entered_vault": ["You already slipped through the iron door."]}
  }
}"#;

static NEXT_TEMP_ID: AtomicUsize = AtomicUsize::new(1);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Self {
        let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "thinkbrain_tbp_cli_{}_{}_{}",
            tag,
            std::process::id(),
            id
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn write(&self, name: &str, data: &[u8]) -> PathBuf {
        let p = self.path.join(name);
        fs::write(&p, data).expect("write temp file");
        p
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_thinkbrain")
}

fn run_cli(args: &[&str], stdin_data: Option<&str>) -> Output {
    let mut cmd = Command::new(bin());
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    if stdin_data.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }
    let mut child = cmd.spawn().expect("spawn thinkbrain cli");
    if let Some(input) = stdin_data {
        child
            .stdin
            .as_mut()
            .expect("stdin pipe")
            .write_all(input.as_bytes())
            .expect("write stdin");
    }
    child.wait_with_output().expect("wait cli")
}

fn test_signing_key() -> SigningKey {
    SigningKey::from_bytes(&[0x42u8; 32])
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn write_keys_json(dir: &TempDir, filename: &str, sk: &SigningKey, status: &str) -> PathBuf {
    let pub_hex = hex_lower(sk.verifying_key().as_bytes());
    let json = serde_json::json!({
        "registry_version": 1,
        "keys": [{
            "key_id": "pub-2026-cli",
            "algorithm": "Ed25519",
            "purpose": "content-publisher",
            "status": status,
            "public_key_hex": pub_hex,
        }]
    });
    dir.write(filename, serde_json::to_vec(&json).unwrap().as_slice())
}

fn fixture_world_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(LOCKED_DOOR_REL)
}

#[test]
fn check_and_inspect_enforce_trust_admission_and_report_metadata() {
    let tmp = TempDir::new("check_inspect");
    let sk = test_signing_key();
    let keys_path = write_keys_json(&tmp, "trusted_keys.json", &sk, "active");
    let revoked_keys_path = write_keys_json(&tmp, "revoked_keys.json", &sk, "revoked");

    let spec = PackSpec {
        adventure_id: "locked-door",
        release_version: "1.0.0",
        release_sequence: 1,
        admission_tier: PackageAdmissionTier::Conservative,
        title: "The Locked Door",
        publisher: "ThinkBrain Test",
        genre: "Puzzle",
        summary: "A single-room test package.",
        cover_id: "LOCKED_DOOR",
        world_bytes: LOCKED_DOOR_BYTES,
        grammar_bytes: Some(LOCKED_DOOR_GRAMMAR),
        presentation_bytes: None,
        audio_assets: &[],
    };
    let signed_bytes = pack_signed(
        &spec,
        &sk,
        "pub-2026-cli",
        "2026-01-01T00:00:00Z",
        "2035-01-01T00:00:00Z",
    )
    .expect("pack signed");
    let signed_path = tmp.write("locked-door.tbp", &signed_bytes);

    let unsigned_bytes = pack_unsigned(&spec).expect("pack unsigned");
    let unsigned_path = tmp.write("local-draft.tbp", &unsigned_bytes);

    // 1. Signed package passes `check` (human + JSON) and `inspect` (human + JSON).
    let out = run_cli(
        &[
            "check",
            signed_path.to_str().unwrap(),
            "--trusted-keys",
            keys_path.to_str().unwrap(),
            "--ignore-expiry",
        ],
        None,
    );
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("VALID PACKAGE locked-door v1.0.0"));
    assert!(stdout.contains("SIGNED (key_id=pub-2026-cli"));
    assert!(stdout.contains("free-text + choice"));

    let out_json = run_cli(
        &[
            "check",
            signed_path.to_str().unwrap(),
            "--trusted-keys",
            keys_path.to_str().unwrap(),
            "--ignore-expiry",
            "--json",
        ],
        None,
    );
    assert!(out_json.status.success());
    let parsed: serde_json::Value = serde_json::from_slice(&out_json.stdout).unwrap();
    assert_eq!(parsed["valid"], true);
    assert_eq!(parsed["trust"]["kind"], "signed_publisher");
    assert_eq!(parsed["free_text_enabled"], true);
    assert_eq!(parsed["world_id"], "locked_door");

    let inspect_json = run_cli(
        &[
            "inspect",
            signed_path.to_str().unwrap(),
            "--trusted-keys",
            keys_path.to_str().unwrap(),
            "--ignore-expiry",
            "--json",
        ],
        None,
    );
    assert!(inspect_json.status.success());
    let ins: serde_json::Value = serde_json::from_slice(&inspect_json.stdout).unwrap();
    assert_eq!(ins["manifest"]["adventure_id"], "locked-door");
    assert_eq!(ins["inventory"].as_array().unwrap().len(), 2);

    // 2. Signed package with revoked key fails closed EVEN with --allow-unsigned!
    let revoked = run_cli(
        &[
            "check",
            signed_path.to_str().unwrap(),
            "--trusted-keys",
            revoked_keys_path.to_str().unwrap(),
            "--allow-unsigned",
            "--ignore-expiry",
            "--json",
        ],
        None,
    );
    assert!(!revoked.status.success());
    let rev_json: serde_json::Value = serde_json::from_slice(&revoked.stdout).unwrap();
    assert_eq!(rev_json["valid"], false);
    assert_eq!(rev_json["code"], "KEY_REVOKED");

    // 3. Unsigned local package is refused by default, admitted only with --allow-unsigned.
    let refused_unsigned = run_cli(
        &["inspect", unsigned_path.to_str().unwrap(), "--json"],
        None,
    );
    assert!(!refused_unsigned.status.success());
    let ref_json: serde_json::Value = serde_json::from_slice(&refused_unsigned.stdout).unwrap();
    assert_eq!(ref_json["code"], "UNSIGNED_PACKAGE_NOT_ALLOWED");

    let allowed_unsigned = run_cli(
        &[
            "inspect",
            unsigned_path.to_str().unwrap(),
            "--allow-unsigned",
            "--json",
        ],
        None,
    );
    assert!(allowed_unsigned.status.success());
    let allow_json: serde_json::Value = serde_json::from_slice(&allowed_unsigned.stdout).unwrap();
    assert_eq!(allow_json["trust"]["kind"], "unsigned_local");

    // 4. workshop-large package is refused under default conservative admission and admitted with --admission workshop-large.
    let large_spec = PackSpec {
        admission_tier: PackageAdmissionTier::WorkshopLarge,
        ..spec
    };
    let large_pkg = pack_unsigned(&large_spec).unwrap();
    let large_path = tmp.write("large-local.tbp", &large_pkg);

    let refused_large = run_cli(
        &[
            "check",
            large_path.to_str().unwrap(),
            "--allow-unsigned",
            "--json",
        ],
        None,
    );
    assert!(!refused_large.status.success());
    let rl_json: serde_json::Value = serde_json::from_slice(&refused_large.stdout).unwrap();
    assert_eq!(rl_json["code"], "ADMISSION_TIER_NOT_ALLOWED");

    let admitted_large = run_cli(
        &[
            "check",
            "--admission",
            "workshop-large",
            large_path.to_str().unwrap(),
            "--allow-unsigned",
            "--json",
        ],
        None,
    );
    assert!(admitted_large.status.success());
}

#[test]
fn play_package_matches_loose_files_byte_for_byte_in_freetext_and_choice_modes() {
    let tmp = TempDir::new("play_equiv");
    let sk = test_signing_key();
    let keys_path = write_keys_json(&tmp, "trusted_keys.json", &sk, "active");
    let grammar_path = tmp.write("grammar.json", LOCKED_DOOR_GRAMMAR);

    // Free-text .tbp
    let ft_spec = PackSpec {
        adventure_id: "locked-door",
        release_version: "1.0.0",
        release_sequence: 1,
        admission_tier: PackageAdmissionTier::Conservative,
        title: "The Locked Door",
        publisher: "ThinkBrain Test",
        genre: "Puzzle",
        summary: "A single-room test package.",
        cover_id: "LOCKED_DOOR",
        world_bytes: LOCKED_DOOR_BYTES,
        grammar_bytes: Some(LOCKED_DOOR_GRAMMAR),
        presentation_bytes: None,
        audio_assets: &[],
    };
    let ft_pkg = pack_signed(
        &ft_spec,
        &sk,
        "pub-2026-cli",
        "2026-01-01T00:00:00Z",
        "2035-01-01T00:00:00Z",
    )
    .unwrap();
    let ft_path = tmp.write("locked-door-ft.tbp", &ft_pkg);
    // Also test ZIP magic detection when extension is not `.tbp`.
    let renamed_path = tmp.write("adventure_bundle.bin", &ft_pkg);

    let ft_input = "look\ngo door\ntake key?\nunlock door!\ngo door\n";
    let pkg_ft_out = run_cli(
        &[
            "play",
            ft_path.to_str().unwrap(),
            "--seed",
            "42",
            "--trusted-keys",
            keys_path.to_str().unwrap(),
            "--ignore-expiry",
            "--echo-input",
        ],
        Some(ft_input),
    );
    assert!(
        pkg_ft_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&pkg_ft_out.stderr)
    );

    let loose_ft_out = run_cli(
        &[
            "play-text",
            fixture_world_path().to_str().unwrap(),
            "--aliases",
            grammar_path.to_str().unwrap(),
            "--seed",
            "42",
            "--echo-input",
        ],
        Some(ft_input),
    );
    assert!(loose_ft_out.status.success());
    assert_eq!(pkg_ft_out.stdout, loose_ft_out.stdout);

    let renamed_out = run_cli(
        &[
            "play",
            renamed_path.to_str().unwrap(),
            "--seed",
            "42",
            "--trusted-keys",
            keys_path.to_str().unwrap(),
            "--ignore-expiry",
            "--echo-input",
        ],
        Some(ft_input),
    );
    assert!(renamed_out.status.success());
    assert_eq!(renamed_out.stdout, loose_ft_out.stdout);

    // Play a .tbp with presentation.json containing an unavailable custom preset:
    // CLI check/inspect report presentation metadata and `play` degrades cleanly to text-only!
    let pres_bytes = br#"{"schema_version":1,"scenes":{"cell":{"art":"preset:nonexistent_host_preset","alt_text":"A dimly lit stone cell."}}}"#;
    let pres_spec = PackSpec {
        presentation_bytes: Some(pres_bytes),
        ..ft_spec
    };
    let pres_pkg = pack_signed(
        &pres_spec,
        &sk,
        "pub-2026-cli",
        "2026-01-01T00:00:00Z",
        "2035-01-01T00:00:00Z",
    )
    .unwrap();
    let pres_path = tmp.write("locked-door-pres.tbp", &pres_pkg);

    let pres_check = run_cli(
        &[
            "check",
            pres_path.to_str().unwrap(),
            "--trusted-keys",
            keys_path.to_str().unwrap(),
            "--ignore-expiry",
            "--json",
        ],
        None,
    );
    assert!(pres_check.status.success());
    let pres_check_json: serde_json::Value = serde_json::from_slice(&pres_check.stdout).unwrap();
    assert_eq!(pres_check_json["presentation_bytes"], pres_bytes.len());
    assert_eq!(pres_check_json["presentation_scenes"], 1);

    let pres_play_out = run_cli(
        &[
            "play",
            pres_path.to_str().unwrap(),
            "--seed",
            "42",
            "--trusted-keys",
            keys_path.to_str().unwrap(),
            "--ignore-expiry",
            "--echo-input",
        ],
        Some(ft_input),
    );
    assert!(pres_play_out.status.success());
    assert_eq!(pres_play_out.stdout, loose_ft_out.stdout);

    // Choice-only .tbp (unsigned local)
    let choice_spec = PackSpec {
        grammar_bytes: None,
        ..ft_spec
    };
    let choice_pkg = pack_unsigned(&choice_spec).unwrap();
    let choice_path = tmp.write("locked-door-choice.tbp", &choice_pkg);

    let choice_input = "1\n1\n1\n";
    let pkg_choice_out = run_cli(
        &[
            "play",
            choice_path.to_str().unwrap(),
            "--seed",
            "42",
            "--allow-unsigned",
        ],
        Some(choice_input),
    );
    assert!(
        pkg_choice_out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&pkg_choice_out.stderr)
    );

    let loose_choice_out = run_cli(
        &[
            "play",
            fixture_world_path().to_str().unwrap(),
            "--seed",
            "42",
        ],
        Some(choice_input),
    );
    assert!(loose_choice_out.status.success());
    assert_eq!(pkg_choice_out.stdout, loose_choice_out.stdout);
}
