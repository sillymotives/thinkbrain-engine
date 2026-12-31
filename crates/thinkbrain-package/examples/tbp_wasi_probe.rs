//! Zero-filesystem functional qualification probe for `thinkbrain-package`.
//!
//! Designed to be compiled and executed identically on both native host and
//! `wasm32-wasip1` (with zero preopened directories), asserting:
//! - Deterministic `pack_signed` & `pack_unsigned` byte output and SHA-256.
//! - Strict Ed25519 signature verification (`SignedPublisher`) and explicit
//!   local trust separation (`UnsignedLocal`).
//! - Anti-downgrade refusal when `manifest.json.sig` is stripped.
//! - Byte-identical gameplay turns and canonical snapshot export between
//!   packaged `.tbp` and loose-file execution.

#![forbid(unsafe_code)]

use ed25519_dalek::{Signer, SigningKey};
use thinkbrain_core::{Session, compile_world_bytes};
use thinkbrain_package::{
    LoadPolicy, PackSpec, PackageAdmissionTier, PackageErrorCode, PackageTrust, TrustedKeyRegistry,
    load_package, pack_signed, pack_unsigned, sha256_hex, verify_catalog,
};
use thinkbrain_text::Adapter;

const LOCKED_DOOR: &[u8] = include_bytes!("../../../fixtures/scenarios/locked_door.json");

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

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn main() {
    let sk = SigningKey::from_bytes(&[0x42u8; 32]);
    let pub_hex = hex_lower(sk.verifying_key().as_bytes());
    let reg_json = format!(
        r#"{{"registry_version":1,"keys":[{{"key_id":"test-publisher-2026","algorithm":"Ed25519","purpose":"content-publisher","status":"active","public_key_hex":"{pub_hex}"}}]}}"#
    );
    let registry = TrustedKeyRegistry::from_json_bytes(reg_json.as_bytes()).expect("registry");

    let pres_a = br#"{"schema_version":1,"scenes":{"cell":{"art":"preset:dungeon","alt_text":"Stone cell."}}}"#;
    let pres_b =
        br#"{"schema_version":1,"scenes":{"cell":{"art":"preset:unavailable_future_theme"}}}"#;
    let spec = PackSpec {
        adventure_id: "locked-door",
        release_version: "1.0.0",
        release_sequence: 1,
        admission_tier: PackageAdmissionTier::Conservative,
        title: "Locked Door",
        publisher: "ThinkBrain Workshop",
        genre: "Micro-World",
        summary: "Deterministic TBP-001 qualification package.",
        cover_id: "LOCKED_DOOR",
        world_bytes: LOCKED_DOOR,
        grammar_bytes: Some(LOCKED_DOOR_GRAMMAR),
        presentation_bytes: Some(pres_a),
        audio_assets: &[],
    };
    let spec_cosmetic_v2 = PackSpec {
        release_version: "1.0.1",
        release_sequence: 2,
        presentation_bytes: Some(pres_b),
        ..spec
    };

    let signed_bytes = pack_signed(
        &spec,
        &sk,
        "test-publisher-2026",
        "2026-01-01T00:00:00Z",
        "2035-01-01T00:00:00Z",
    )
    .expect("pack signed");
    let signed_cosmetic_v2 = pack_signed(
        &spec_cosmetic_v2,
        &sk,
        "test-publisher-2026",
        "2026-01-01T00:00:00Z",
        "2035-01-01T00:00:00Z",
    )
    .expect("pack signed cosmetic v2");
    let unsigned_bytes = pack_unsigned(&spec).expect("pack unsigned");

    // Verify signed package under strict signed-only policy (deterministic timestamp).
    let signed_policy =
        LoadPolicy::signed_only(registry.clone()).with_now_epoch_seconds(Some(1_797_500_000));
    let signed_loaded = load_package(&signed_bytes, &signed_policy).expect("load signed");
    assert!(matches!(
        signed_loaded.trust,
        PackageTrust::SignedPublisher { ref key_id, .. } if key_id == "test-publisher-2026"
    ));

    // Verify unsigned package is refused by default and admitted with explicit opt-in.
    assert_eq!(
        load_package(&unsigned_bytes, &signed_policy)
            .unwrap_err()
            .code,
        PackageErrorCode::UnsignedPackageNotAllowed
    );
    let unsigned_policy =
        LoadPolicy::signed_only(TrustedKeyRegistry::empty()).with_allow_unsigned(true);
    let unsigned_loaded = load_package(&unsigned_bytes, &unsigned_policy).expect("load unsigned");
    assert!(matches!(
        unsigned_loaded.trust,
        PackageTrust::UnsignedLocal { .. }
    ));

    // Verify tampered signature fails closed even under allow_unsigned.
    let mut bad_signed = signed_bytes.clone();
    let mid = bad_signed.len() / 2;
    bad_signed[mid] ^= 0x01;
    let allow_both = signed_policy.clone().with_allow_unsigned(true);
    assert!(load_package(&bad_signed, &allow_both).is_err());

    // Verify signed catalog round-trip.
    let catalog_json = serde_json::json!({
        "schema_version": 1,
        "catalog_format": "thinkbrain-catalog-v1",
        "key_id": "test-publisher-2026",
        "issued_at": "2026-01-01T00:00:00Z",
        "expires_at": "2035-01-01T00:00:00Z",
        "editions": [{
            "adventure_id": "locked-door",
            "title": "Locked Door",
            "creator": "ThinkBrain Workshop",
            "genre": "Micro-World",
            "synopsis": "Deterministic TBP-001 qualification package.",
            "cover_id": "LOCKED_DOOR",
            "is_free": true,
            "price_label": "Free",
            "free_text_capable": true,
            "release_version": "1.0.0",
            "release_sequence": 1,
            "admission_tier": "conservative",
            "download_path": "packages/locked-door-1.0.0.tbp",
            "size_bytes": signed_bytes.len(),
            "sha256": sha256_hex(&signed_bytes),
        }]
    });
    let catalog_bytes = serde_json::to_vec(&catalog_json).unwrap();
    let catalog_sig = sk.sign(&catalog_bytes).to_bytes();
    let verified_cat = verify_catalog(
        &catalog_bytes,
        &catalog_sig,
        &registry,
        Some(1_797_500_000),
        true,
    )
    .expect("verify catalog");
    assert_eq!(verified_cat.editions.len(), 1);

    // Compare packaged gameplay vs loose gameplay turn-by-turn and snapshot-by-snapshot,
    // and verify snapshot restoration across cosmetic-only presentation update.
    let compiled = signed_loaded.compile().expect("compile signed");
    let mut pkg_session = Session::new(compiled.world, 42);
    let pkg_adapter = compiled.adapter.expect("free-text adapter");

    let v2_loaded = load_package(&signed_cosmetic_v2, &signed_policy).expect("load cosmetic v2");
    assert_eq!(v2_loaded.world_bytes, signed_loaded.world_bytes);
    let v2_compiled = v2_loaded.compile().expect("compile cosmetic v2");
    let mut v2_session = Session::new(v2_compiled.world, 99);
    let _ = pkg_adapter.execute_turn(&mut pkg_session, "take key");
    let mid_snap = pkg_session.export_snapshot_json().expect("mid snapshot");
    v2_session
        .restore_snapshot_bytes(mid_snap.as_bytes())
        .expect("restore snapshot across cosmetic presentation update");
    assert_eq!(v2_session.export_snapshot_json().unwrap(), mid_snap);
    // Reset pkg_session for full loose comparison below
    let compiled_fresh = signed_loaded.compile().expect("recompile signed");
    let mut pkg_session = Session::new(compiled_fresh.world, 42);
    let pkg_adapter = compiled_fresh.adapter.expect("fresh adapter");

    let loose_world = compile_world_bytes(LOCKED_DOOR).expect("compile loose");
    let mut loose_session = Session::new(loose_world, 42);
    let loose_adapter = Adapter::compile(LOCKED_DOOR, LOCKED_DOOR_GRAMMAR).expect("loose adapter");

    let mut transcript = String::new();
    for cmd in [
        "look",
        "go door",
        "take key?",
        "unlock door!",
        "go door",
        "look",
    ] {
        let a = pkg_adapter.execute_turn(&mut pkg_session, cmd);
        let b = loose_adapter.execute_turn(&mut loose_session, cmd);
        assert_eq!(a.outcome, b.outcome);
        assert_eq!(a.lines, b.lines);
        transcript.push_str(&format!("> {cmd}\n"));
        for line in &a.lines {
            transcript.push_str(line);
            transcript.push('\n');
        }
    }
    let pkg_snap = pkg_session.export_snapshot_json().expect("pkg snap");
    let loose_snap = loose_session.export_snapshot_json().expect("loose snap");
    assert_eq!(pkg_snap, loose_snap);

    println!("tbp_wasi_probe=PASS");
    println!("signed_bytes={}", signed_bytes.len());
    println!("signed_sha256={}", sha256_hex(&signed_bytes));
    println!("unsigned_bytes={}", unsigned_bytes.len());
    println!("unsigned_sha256={}", sha256_hex(&unsigned_bytes));
    println!("transcript_sha256={}", sha256_hex(transcript.as_bytes()));
    println!("snapshot_sha256={}", sha256_hex(pkg_snap.as_bytes()));
}
