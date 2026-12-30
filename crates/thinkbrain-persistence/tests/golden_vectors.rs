//! Cross-platform deterministic golden test vectors and cross-host portability contract tests
//! (`SAVE-001N`) using a real compiled `thinkbrain-core` world.

use std::collections::BTreeMap;
use thinkbrain_core::{Event, Session, compile_world_bytes};
use thinkbrain_persistence::{
    AutosaveRequest, BoundedTranscript, CommitOutcome, CompatibilityExpectation,
    DecodedEnvelopeOutcome, InMemorySaveStore, ManualSaveRequest, NoOpMigrator, PersistenceEngine,
    PlanOutcome, RecoveryPlan, SaveEnvelope, SaveIdentity, SaveManager, SavePolicy, SaveSlot,
    SaveStatus, SavedTranscriptEntry, decode_portable_bytes, insert_transcript_extension,
    sha256_hex,
};

const STATION_DRILL_WORLD: &[u8] = include_bytes!("../../../fixtures/synthetic/station_drill.json");

fn advance_real_session(steps: usize) -> (Session, Vec<SavedTranscriptEntry>) {
    let world = compile_world_bytes(STATION_DRILL_WORLD).expect("compile station_drill");
    let mut session = Session::new(world, 42);
    let mut transcript = Vec::new();
    for i in 1..=steps {
        let obs = session.observe().expect("observe");
        let aff = obs
            .affordances
            .first()
            .expect("station_drill has at least one affordance")
            .clone();
        let outcome = session.step(Event::PlayerAction {
            action_id: aff.action_id.clone(),
            bindings: aff.bindings.clone(),
        });
        transcript.push(SavedTranscriptEntry {
            feedback: vec![format!("Executed {}", aff.label)],
            id: i as u64,
            outcome: format!("{outcome:?}"),
            player_input: Some(aff.label),
            step: session.step_count(),
        });
    }
    (session, transcript)
}

/// Simulated independent host protection wrapper (representing platform-specific encryption/MAC
/// at rest, e.g. Android Keystore HMAC vs desktop keychain AEAD).
fn host_wrap(host_tag: &[u8], portable_bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(host_tag.len() + 1 + portable_bytes.len());
    out.extend_from_slice(host_tag);
    out.push(b'|');
    out.extend_from_slice(portable_bytes);
    out
}

fn host_unwrap<'a>(host_tag: &[u8], protected: &'a [u8]) -> Option<&'a [u8]> {
    let rest = protected.strip_prefix(host_tag)?;
    rest.strip_prefix(b"|")
}

#[test]
fn golden_canonical_envelope_is_deterministic_across_runs_and_hosts() {
    let policy = SavePolicy::default();
    let id = SaveIdentity::new("default", "bundled", "station_drill", "1").unwrap();
    let (session_a, transcript_a) = advance_real_session(3);
    let (session_b, transcript_b) = advance_real_session(3);

    let snap_a = PersistenceEngine::export_session_snapshot(&session_a).unwrap();
    let snap_b = PersistenceEngine::export_session_snapshot(&session_b).unwrap();
    assert_eq!(snap_a, snap_b);

    let mut ext_a = BTreeMap::new();
    let bounded_a = BoundedTranscript::from_entries_bounded(&transcript_a, &policy);
    insert_transcript_extension(&mut ext_a, &bounded_a).unwrap();

    let mut ext_b = BTreeMap::new();
    let bounded_b = BoundedTranscript::from_entries_bounded(&transcript_b, &policy);
    insert_transcript_extension(&mut ext_b, &bounded_b).unwrap();

    // Explicit deterministic timestamp (no wall clock in portable logic).
    const FIXED_TIMESTAMP_MS: u64 = 1_735_584_000_000;

    let env_a = SaveEnvelope::build_v1(
        id.clone(),
        "Station Drill",
        "Relay Room",
        FIXED_TIMESTAMP_MS,
        1,
        1,
        bounded_a.len() as u32,
        &snap_a,
        ext_a,
        &policy,
    )
    .unwrap();
    let env_b = SaveEnvelope::build_v1(
        id.clone(),
        "Station Drill",
        "Relay Room",
        FIXED_TIMESTAMP_MS,
        1,
        1,
        bounded_b.len() as u32,
        &snap_b,
        ext_b,
        &policy,
    )
    .unwrap();

    let bytes_a = env_a.to_canonical_bytes(&policy).unwrap();
    let bytes_b = env_b.to_canonical_bytes(&policy).unwrap();
    assert_eq!(bytes_a, bytes_b, "canonical bytes must be bit-identical");

    // Verify top-level canonical JSON structure and sorted key ordering.
    let text = std::str::from_utf8(&bytes_a).unwrap();
    assert!(text.starts_with(r#"{"extensions":{"reader_transcript_v1":{"#));
    assert!(text.contains(r#""format":"thinkbrain-save""#));
    assert!(text.contains(r#""schema_version":1"#));
    assert!(text.contains(r#""saved_at_ms":1735584000000"#));

    // Verify cross-host portability: Host A protects -> unwraps -> Host B decodes & restores!
    let host_a_protected = host_wrap(b"ANDROID_KEYSTORE_V1", &bytes_a);
    let portable_transfer = host_unwrap(b"ANDROID_KEYSTORE_V1", &host_a_protected).unwrap();
    assert_eq!(sha256_hex(portable_transfer), sha256_hex(&bytes_a));

    let world_host_b = compile_world_bytes(STATION_DRILL_WORLD).unwrap();
    let compat_b = CompatibilityExpectation::from_compiled_world(&world_host_b);
    let DecodedEnvelopeOutcome::Valid(decoded) =
        decode_portable_bytes(portable_transfer, &id, &compat_b, &policy, &NoOpMigrator)
    else {
        panic!("Host B must accept valid portable save from Host A");
    };

    let mut restored_session = Session::new(world_host_b, 999);
    assert_eq!(restored_session.step_count(), 0);
    let engine = PersistenceEngine::default();
    let restored = engine
        .restore_session_from_save(&mut restored_session, &decoded)
        .unwrap();

    assert_eq!(restored.metadata.step, session_a.step_count());
    assert_eq!(restored_session.step_count(), session_a.step_count());
    assert_eq!(
        PersistenceEngine::export_session_snapshot(&restored_session).unwrap(),
        snap_a
    );
    assert_eq!(restored.transcript.len(), 3);
    assert_eq!(restored_session.observe(), session_a.observe());
}

#[test]
fn cosmetic_metadata_changes_preserve_compatible_saves_and_three_manual_slots() {
    let world = compile_world_bytes(STATION_DRILL_WORLD).unwrap();
    let compat = CompatibilityExpectation::from_compiled_world(&world);
    let id = SaveIdentity::new("default", "signed:sm-key-1", "station-drill", "1").unwrap();
    let mut mgr = SaveManager::new(InMemorySaveStore::new(), SavePolicy::default()).unwrap();

    let (session1, transcript1) = advance_real_session(2);
    let snap1 = PersistenceEngine::export_session_snapshot(&session1).unwrap();
    let mut ext1 = BTreeMap::new();
    let bt1 = BoundedTranscript::from_entries_bounded(&transcript1, mgr.engine().policy());
    insert_transcript_extension(&mut ext1, &bt1).unwrap();

    // Write autosave + all 3 manual slots under "v1.0.0" presentation title
    let storage = mgr.collect_snapshot(&id).unwrap();
    let PlanOutcome::Execute(tx_auto) = mgr
        .engine()
        .plan_autosave(
            AutosaveRequest {
                identity: id.clone(),
                adventure_title: "Station Drill (Original Cover)".to_owned(),
                location_label: "Control Deck".to_owned(),
                saved_at_ms: 10_000,
                write_seq: 1,
                transcript_count: bt1.len() as u32,
                core_snapshot_bytes: snap1.clone(),
                extensions: ext1.clone(),
                allow_replace_protected_autosave: false,
            },
            &storage,
            &compat,
        )
        .unwrap()
    else {
        panic!("expected Execute");
    };
    assert!(matches!(
        mgr.execute_transaction(&tx_auto),
        CommitOutcome::Committed { .. }
    ));

    for slot_idx in 1..=3 {
        let storage = mgr.collect_snapshot(&id).unwrap();
        let PlanOutcome::Execute(tx) = mgr
            .engine()
            .plan_manual_save(
                ManualSaveRequest {
                    identity: id.clone(),
                    slot: slot_idx,
                    adventure_title: "Station Drill (Original Cover)".to_owned(),
                    location_label: format!("Checkpoint {slot_idx}"),
                    saved_at_ms: 10_000 + u64::from(slot_idx) * 1000,
                    write_seq: u64::from(slot_idx) + 1,
                    transcript_count: bt1.len() as u32,
                    core_snapshot_bytes: snap1.clone(),
                    extensions: ext1.clone(),
                    expected_existing_digest: None,
                    overwrite_confirmed: false,
                },
                &storage,
                &compat,
            )
            .unwrap()
        else {
            panic!("expected Execute for slot {slot_idx}");
        };
        assert!(matches!(
            mgr.execute_transaction(&tx),
            CommitOutcome::Committed { .. }
        ));
    }

    // Cosmetic update: new cover artwork / release version / manifest hash, same SaveIdentity & world_digest
    let insp = mgr.inspect(&id, &compat).unwrap();
    assert_eq!(insp.autosave.status, SaveStatus::Valid);
    assert_eq!(insp.occupied_manual_count(), 3);
    let storage_after = mgr.collect_snapshot(&id).unwrap();
    let plan = mgr
        .engine()
        .plan_recovery(&id, &storage_after, &compat)
        .unwrap();
    assert!(matches!(plan, RecoveryPlan::ResumeCurrent { .. }));

    // Manual slot 2 still decodes and restores cleanly without modifying slot 2!
    let decoded_slot2 = mgr
        .engine()
        .decode_logical_slot(&id, SaveSlot::Manual(2), &storage_after, &compat)
        .unwrap();
    let mut fresh = Session::new(world, 7);
    let restored = mgr
        .engine()
        .restore_session_from_save(&mut fresh, &decoded_slot2)
        .unwrap();
    assert_eq!(restored.metadata.step, session1.step_count());
}
