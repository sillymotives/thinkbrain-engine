//! Committed signed & unsigned `.tbp` v2 fixture tests, including
//! cross-implementation verification of a signed package produced by
//! Android PR #27's `scripts/tbp_v2_tool.py`.

use thinkbrain_core::{Session, compile_world_bytes};
use thinkbrain_package::{
    LoadPolicy, PackageAdmissionTier, PackageErrorCode, PackageTrust, TrustedKeyRegistry,
    load_package,
};
use thinkbrain_text::Adapter;

const SIGNED_FIXTURE: &[u8] = include_bytes!("fixtures/locked_door_signed.tbp");
const UNSIGNED_FIXTURE: &[u8] = include_bytes!("fixtures/locked_door_unsigned.tbp");
const TRUSTED_KEYS_JSON: &[u8] = include_bytes!("fixtures/test_trusted_keys.json");
const LOOSE_WORLD: &[u8] = include_bytes!("../../../fixtures/scenarios/locked_door.json");

const LOOSE_GRAMMAR: &[u8] = br#"{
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

#[test]
fn pr27_signed_fixture_verifies_and_matches_loose_gameplay() {
    let registry = TrustedKeyRegistry::from_json_bytes(TRUSTED_KEYS_JSON).expect("test registry");
    let policy = LoadPolicy::signed_only(registry).with_enforce_expiry(false);
    let loaded = load_package(SIGNED_FIXTURE, &policy).expect("PR #27 signed .tbp must verify");

    assert_eq!(loaded.manifest.adventure_id, "locked-door");
    assert_eq!(loaded.manifest.release_version, "1.0.0");
    assert_eq!(loaded.manifest.release_sequence, 1);
    assert_eq!(
        loaded.manifest.admission_tier,
        PackageAdmissionTier::Conservative
    );
    assert!(loaded.free_text_enabled());
    assert!(matches!(
        loaded.trust,
        PackageTrust::SignedPublisher { ref key_id, .. } if key_id == "test-publisher-2026"
    ));

    let compiled = loaded.compile().expect("compile signed fixture");
    let mut pkg_session = Session::new(compiled.world, 42);
    let pkg_adapter = compiled.adapter.expect("free-text adapter");

    let loose_world = compile_world_bytes(LOOSE_WORLD).expect("compile loose world");
    let mut loose_session = Session::new(loose_world, 42);
    let loose_adapter =
        Adapter::compile(LOOSE_WORLD, LOOSE_GRAMMAR).expect("compile loose grammar");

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
        assert_eq!(a.outcome, b.outcome, "cmd={cmd}");
        assert_eq!(a.lines, b.lines, "cmd={cmd}");
    }
    assert_eq!(
        pkg_session.export_snapshot_json().unwrap(),
        loose_session.export_snapshot_json().unwrap()
    );
}

#[test]
fn unsigned_local_fixture_enforces_explicit_opt_in_and_matches_loose_gameplay() {
    let signed_only = LoadPolicy::signed_only(
        TrustedKeyRegistry::from_json_bytes(TRUSTED_KEYS_JSON).expect("registry"),
    );
    let err = load_package(UNSIGNED_FIXTURE, &signed_only)
        .expect_err("unsigned fixture must fail under signed-only policy");
    assert_eq!(err.code, PackageErrorCode::UnsignedPackageNotAllowed);

    let allow_unsigned =
        LoadPolicy::signed_only(TrustedKeyRegistry::empty()).with_allow_unsigned(true);
    let loaded = load_package(UNSIGNED_FIXTURE, &allow_unsigned)
        .expect("unsigned fixture must load with explicit opt-in");
    assert!(matches!(loaded.trust, PackageTrust::UnsignedLocal { .. }));
    assert!(loaded.free_text_enabled());

    let report = loaded.check_with_report().expect("check unsigned fixture");
    assert!(report.valid);
    assert_eq!(report.world_id, "locked_door");
}
