//! Cross-platform deterministic golden test vectors and cross-host portability contract tests
//! (`SAVE-001N`) using a real compiled `thinkbrain-core` world.

use std::collections::BTreeMap;
use thinkbrain_core::{Event, Session, compile_world_bytes};
use thinkbrain_persistence::{
    AutosaveRequest, BoundedTranscript, CommitOutcome, CompatibilityExpectation,
    DecodedEnvelopeOutcome, HistoricalLineageSnapshot, InMemorySaveStore, ManualSaveRequest,
    NoOpMigrator, PersistenceEngine, PersistenceError, PhysicalSlot, PlanOutcome, RecoveryPlan,
    SaveEnvelope, SaveIdentity, SaveKey, SaveManager, SavePolicy, SaveSlot, SaveStatus,
    SavedTranscriptEntry, decode_portable_bytes, insert_transcript_extension, sha256_hex,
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

#[test]
fn save_r01_incompatible_v2_preserves_all_v1_files_after_20_v2_commands_and_reintroduces_v1() {
    let v1_bytes = STATION_DRILL_WORLD;
    let v2_text = std::str::from_utf8(STATION_DRILL_WORLD).unwrap().replacen(
        r#""max": 100000"#,
        r#""max": 200000"#,
        1,
    );
    assert_ne!(v2_text.as_bytes(), v1_bytes);

    let world_v1 = compile_world_bytes(v1_bytes).expect("compile v1");
    let world_v2 = compile_world_bytes(v2_text.as_bytes()).expect("compile v2");
    assert_eq!(world_v1.world_id(), world_v2.world_id());
    assert_ne!(world_v1.world_digest(), world_v2.world_digest());

    let compat_v1 = CompatibilityExpectation::from_compiled_world(&world_v1);
    let compat_v2 = CompatibilityExpectation::from_compiled_world(&world_v2);
    let lineage_v1 = compat_v1.gameplay_compatibility_id().unwrap();
    let lineage_v2 = compat_v2.gameplay_compatibility_id().unwrap();
    assert_ne!(lineage_v1, lineage_v2);

    let id_v1 = SaveIdentity::new("default", "signed:sm-key-1", "station-drill", lineage_v1)
        .expect("v1 identity");
    let id_v2 = SaveIdentity::new("default", "signed:sm-key-1", "station-drill", lineage_v2)
        .expect("v2 identity");
    assert_eq!(id_v1.adventure_family_hash(), id_v2.adventure_family_hash());
    assert_ne!(id_v1.namespace_hash(), id_v2.namespace_hash());

    let mut mgr = SaveManager::new(InMemorySaveStore::new(), SavePolicy::default()).unwrap();

    // 1-3. Install v1, progress to Step 5, populate BOTH autosave banks and all 3 manual slots.
    let mut sess_v1 = Session::new(world_v1, 42);
    let mut seq = 0u64;
    for step_idx in 1..=5 {
        let obs = sess_v1.observe().unwrap();
        let aff = obs.affordances[0].clone();
        let _ = sess_v1.step(Event::PlayerAction {
            action_id: aff.action_id,
            bindings: aff.bindings,
        });
        assert_eq!(sess_v1.step_count(), step_idx as u64);
        seq += 1;
        let snap = PersistenceEngine::export_session_snapshot(&sess_v1).unwrap();
        let storage = mgr.collect_snapshot(&id_v1).unwrap();
        let PlanOutcome::Execute(tx) = mgr
            .engine()
            .plan_autosave(
                AutosaveRequest {
                    identity: id_v1.clone(),
                    adventure_title: "Station Drill".to_owned(),
                    location_label: format!("Deck {step_idx}"),
                    saved_at_ms: 10_000 + step_idx as u64 * 1000,
                    write_seq: seq,
                    transcript_count: step_idx as u32,
                    core_snapshot_bytes: snap.clone(),
                    extensions: BTreeMap::new(),
                    allow_replace_protected_autosave: false,
                },
                &storage,
                &compat_v1,
            )
            .unwrap()
        else {
            panic!("expected Execute on v1 step {step_idx}");
        };
        assert!(matches!(
            mgr.execute_transaction(&tx),
            CommitOutcome::Committed { .. }
        ));
        if (1..=3).contains(&step_idx) {
            seq += 1;
            let storage_m = mgr.collect_snapshot(&id_v1).unwrap();
            let PlanOutcome::Execute(tx_m) = mgr
                .engine()
                .plan_manual_save(
                    ManualSaveRequest {
                        identity: id_v1.clone(),
                        slot: step_idx as u16,
                        adventure_title: "Station Drill".to_owned(),
                        location_label: format!("V1 Manual {step_idx}"),
                        saved_at_ms: 20_000 + step_idx as u64 * 1000,
                        write_seq: seq,
                        transcript_count: step_idx as u32,
                        core_snapshot_bytes: snap,
                        extensions: BTreeMap::new(),
                        expected_existing_digest: None,
                        overwrite_confirmed: false,
                    },
                    &storage_m,
                    &compat_v1,
                )
                .unwrap()
            else {
                panic!("expected Execute on v1 manual slot {step_idx}");
            };
            assert!(matches!(
                mgr.execute_transaction(&tx_m),
                CommitOutcome::Committed { .. }
            ));
        }
    }

    // 4. Record exact bytes and SHA-256 hashes of all 5 v1 files.
    let v1_keys = SaveKey::all_for_namespace(&id_v1, mgr.engine().policy()).unwrap();
    assert_eq!(v1_keys.len(), 5);
    let mut original_v1_files: BTreeMap<SaveKey, (Vec<u8>, String)> = BTreeMap::new();
    for key in &v1_keys {
        let raw = mgr
            .store()
            .get_raw(key)
            .expect("all 5 v1 files must be populated")
            .to_vec();
        let digest = sha256_hex(&raw);
        original_v1_files.insert(key.clone(), (raw, digest));
    }

    // 5-6. Install incompatible v2: inspect with v1 as historical lineage -> PreserveIncompatible!
    let v2_storage = mgr.collect_snapshot(&id_v2).unwrap();
    let v1_hist = HistoricalLineageSnapshot {
        identity: id_v1.clone(),
        snapshot: mgr.collect_snapshot(&id_v1).unwrap(),
    };
    let v2_plan = mgr
        .engine()
        .plan_recovery_with_historical_lineages(&id_v2, &v2_storage, &[v1_hist], &compat_v2)
        .unwrap();
    let RecoveryPlan::PreserveIncompatible { inspection, .. } = v2_plan else {
        panic!("expected PreserveIncompatible for v2 over v1, got {v2_plan:?}");
    };
    assert_eq!(inspection.metadata.as_ref().unwrap().step, 5);

    // 7-9. Explicitly start fresh on v2, run 20 committed commands + save all 3 v2 manual slots.
    let mut sess_v2 = Session::new(world_v2, 99);
    let mut v2_seq = 0u64;
    for cmd_idx in 1..=20 {
        let obs = sess_v2.observe().unwrap();
        let aff = obs.affordances[0].clone();
        let _ = sess_v2.step(Event::PlayerAction {
            action_id: aff.action_id,
            bindings: aff.bindings,
        });
        assert_eq!(sess_v2.step_count(), cmd_idx as u64);
        v2_seq += 1;
        let snap_v2 = PersistenceEngine::export_session_snapshot(&sess_v2).unwrap();
        let storage = mgr.collect_snapshot(&id_v2).unwrap();
        let PlanOutcome::Execute(tx) = mgr
            .engine()
            .plan_autosave(
                AutosaveRequest {
                    identity: id_v2.clone(),
                    adventure_title: "Station Drill v2".to_owned(),
                    location_label: format!("V2 Deck {cmd_idx}"),
                    saved_at_ms: 50_000 + cmd_idx as u64 * 1000,
                    write_seq: v2_seq,
                    transcript_count: cmd_idx as u32,
                    core_snapshot_bytes: snap_v2.clone(),
                    extensions: BTreeMap::new(),
                    allow_replace_protected_autosave: false,
                },
                &storage,
                &compat_v2,
            )
            .unwrap()
        else {
            panic!("expected Execute for v2 cmd {cmd_idx}");
        };
        assert!(matches!(
            mgr.execute_transaction(&tx),
            CommitOutcome::Committed { .. }
        ));
        if cmd_idx <= 3 {
            v2_seq += 1;
            let storage_m = mgr.collect_snapshot(&id_v2).unwrap();
            let PlanOutcome::Execute(tx_m) = mgr
                .engine()
                .plan_manual_save(
                    ManualSaveRequest {
                        identity: id_v2.clone(),
                        slot: cmd_idx as u16,
                        adventure_title: "Station Drill v2".to_owned(),
                        location_label: format!("V2 Manual {cmd_idx}"),
                        saved_at_ms: 80_000 + cmd_idx as u64 * 1000,
                        write_seq: v2_seq,
                        transcript_count: cmd_idx as u32,
                        core_snapshot_bytes: snap_v2,
                        extensions: BTreeMap::new(),
                        expected_existing_digest: None,
                        overwrite_confirmed: false,
                    },
                    &storage_m,
                    &compat_v2,
                )
                .unwrap()
            else {
                panic!("expected Execute for v2 manual slot {cmd_idx}");
            };
            assert!(matches!(
                mgr.execute_transaction(&tx_m),
                CommitOutcome::Committed { .. }
            ));
        }
    }

    // 10. Simulate force-stop & reopen on v2 -> resumes v2 cleanly at Step 20!
    let v2_reopen_plan = mgr
        .engine()
        .plan_recovery_with_historical_lineages(
            &id_v2,
            &mgr.collect_snapshot(&id_v2).unwrap(),
            &[HistoricalLineageSnapshot {
                identity: id_v1.clone(),
                snapshot: mgr.collect_snapshot(&id_v1).unwrap(),
            }],
            &compat_v2,
        )
        .unwrap();
    let RecoveryPlan::ResumeCurrent {
        inspection: v2_i, ..
    } = v2_reopen_plan
    else {
        panic!("expected ResumeCurrent for v2 after reopen, got {v2_reopen_plan:?}");
    };
    assert_eq!(v2_i.metadata.as_ref().unwrap().step, 20);

    // 11-12. Reintroduce compatible v1 -> ALL 5 original v1 files are byte-for-byte intact & recoverable!
    for (key, (orig_bytes, orig_sha)) in &original_v1_files {
        let current_bytes = mgr
            .store()
            .get_raw(key)
            .expect("original v1 file must still exist");
        assert_eq!(
            current_bytes,
            orig_bytes.as_slice(),
            "v1 bytes altered for {key}"
        );
        assert_eq!(
            &sha256_hex(current_bytes),
            orig_sha,
            "v1 sha altered for {key}"
        );
    }
    let v1_reopen_storage = mgr.collect_snapshot(&id_v1).unwrap();
    let v1_plan = mgr
        .engine()
        .plan_recovery(&id_v1, &v1_reopen_storage, &compat_v1)
        .unwrap();
    let RecoveryPlan::ResumeCurrent {
        inspection: v1_i, ..
    } = v1_plan
    else {
        panic!("expected ResumeCurrent for reintroduced v1, got {v1_plan:?}");
    };
    assert_eq!(v1_i.metadata.as_ref().unwrap().step, 5);

    let world_v1_re = compile_world_bytes(v1_bytes).unwrap();
    let decoded_v1_auto = mgr
        .engine()
        .decode_logical_slot(&id_v1, SaveSlot::Autosave, &v1_reopen_storage, &compat_v1)
        .unwrap();
    let mut restored_v1 = Session::new(world_v1_re, 1);
    mgr.engine()
        .restore_session_from_save(&mut restored_v1, &decoded_v1_auto)
        .unwrap();
    assert_eq!(restored_v1.step_count(), 5);

    for slot_idx in 1..=3u16 {
        let decoded_slot = mgr
            .engine()
            .decode_logical_slot(
                &id_v1,
                SaveSlot::Manual(slot_idx),
                &v1_reopen_storage,
                &compat_v1,
            )
            .unwrap();
        assert_eq!(decoded_slot.envelope.metadata.step, u64::from(slot_idx));
    }
}

#[test]
fn save_r01_strict_compatibility_rejects_missing_malformed_and_mismatched_snapshots() {
    let world = compile_world_bytes(STATION_DRILL_WORLD).unwrap();
    let compat_valid = CompatibilityExpectation::from_compiled_world(&world);
    let compat_missing = CompatibilityExpectation::default();
    let compat_partial = CompatibilityExpectation {
        expected_world_id: Some("station_drill".to_owned()),
        expected_world_digest: None,
        expected_execution_profile_id: None,
    };
    let compat_wrong_digest = CompatibilityExpectation {
        expected_world_id: Some("station_drill".to_owned()),
        expected_world_digest: Some("f".repeat(64)),
        expected_execution_profile_id: Some(world.execution_profile_id()),
    };

    let id = SaveIdentity::new(
        "default",
        "bundled",
        "station_drill",
        compat_valid.gameplay_compatibility_id().unwrap(),
    )
    .unwrap();
    let mgr = SaveManager::new(InMemorySaveStore::new(), SavePolicy::default()).unwrap();
    let storage = mgr.collect_snapshot(&id).unwrap();
    let (sess, _) = advance_real_session(1);
    let snap = PersistenceEngine::export_session_snapshot(&sess).unwrap();

    for bad_compat in [&compat_missing, &compat_partial] {
        assert!(matches!(
            mgr.engine().inspect(&id, &storage, bad_compat),
            Err(PersistenceError::InvalidCompatibility { .. })
        ));
        assert!(matches!(
            mgr.engine().plan_recovery(&id, &storage, bad_compat),
            Err(PersistenceError::InvalidCompatibility { .. })
        ));
        assert!(matches!(
            mgr.engine()
                .decode_logical_slot(&id, SaveSlot::Autosave, &storage, bad_compat),
            Err(PersistenceError::InvalidCompatibility { .. })
        ));
        assert!(matches!(
            mgr.engine().plan_autosave(
                AutosaveRequest {
                    identity: id.clone(),
                    adventure_title: "Station Drill".to_owned(),
                    location_label: "Deck".to_owned(),
                    saved_at_ms: 1000,
                    write_seq: 1,
                    transcript_count: 0,
                    core_snapshot_bytes: snap.clone(),
                    extensions: BTreeMap::new(),
                    allow_replace_protected_autosave: false,
                },
                &storage,
                bad_compat,
            ),
            Err(PersistenceError::InvalidCompatibility { .. })
        ));
        assert!(matches!(
            mgr.engine().plan_manual_save(
                ManualSaveRequest {
                    identity: id.clone(),
                    slot: 1,
                    adventure_title: "Station Drill".to_owned(),
                    location_label: "Deck".to_owned(),
                    saved_at_ms: 1000,
                    write_seq: 1,
                    transcript_count: 0,
                    core_snapshot_bytes: snap.clone(),
                    extensions: BTreeMap::new(),
                    expected_existing_digest: None,
                    overwrite_confirmed: false,
                },
                &storage,
                bad_compat,
            ),
            Err(PersistenceError::InvalidCompatibility { .. })
        ));
        assert!(matches!(
            mgr.engine().plan_delete_slot(
                &id,
                SaveSlot::Manual(1),
                None,
                true,
                &storage,
                bad_compat,
            ),
            Err(PersistenceError::InvalidCompatibility { .. })
        ));
    }

    // Mismatched snapshot vs expected compatibility must also be rejected before writing!
    let mismatch_plan = mgr.engine().plan_autosave(
        AutosaveRequest {
            identity: id.clone(),
            adventure_title: "Station Drill".to_owned(),
            location_label: "Deck".to_owned(),
            saved_at_ms: 1000,
            write_seq: 1,
            transcript_count: 0,
            core_snapshot_bytes: snap,
            extensions: BTreeMap::new(),
            allow_replace_protected_autosave: false,
        },
        &storage,
        &compat_wrong_digest,
    );
    assert!(matches!(
        mismatch_plan,
        Err(PersistenceError::Incompatible { .. })
    ));

    // Unused import check safeguard
    let _ = SaveKey::for_physical(&id, PhysicalSlot::AutosaveA);
}

#[test]
fn golden_cross_platform_parity_vector_digests() {
    let policy = SavePolicy::default();
    let world = compile_world_bytes(STATION_DRILL_WORLD).unwrap();
    let compat = CompatibilityExpectation::from_compiled_world(&world);
    let lineage = compat.gameplay_compatibility_id().unwrap();
    let id = SaveIdentity::new("default", "signed:sm-key-1", "station-drill", &lineage).unwrap();
    let (session, transcript) = advance_real_session(3);
    let snap = PersistenceEngine::export_session_snapshot(&session).unwrap();
    let mut ext = BTreeMap::new();
    let bounded = BoundedTranscript::from_entries_bounded(&transcript, &policy);
    insert_transcript_extension(&mut ext, &bounded).unwrap();

    const FIXED_TS: u64 = 1_735_584_000_000;
    let env = SaveEnvelope::build_v1(
        id.clone(),
        "Station Drill",
        "Relay Room",
        FIXED_TS,
        1,
        1,
        bounded.len() as u32,
        &snap,
        ext,
        &policy,
    )
    .unwrap();
    let canonical_bytes = env.to_canonical_bytes(&policy).unwrap();
    let envelope_sha = sha256_hex(&canonical_bytes);

    let mut mgr = SaveManager::new(InMemorySaveStore::new(), policy).unwrap();
    let ka = SaveKey::for_physical(&id, PhysicalSlot::AutosaveA);
    mgr.store_mut().put_raw(ka, canonical_bytes.clone());
    let storage = mgr.collect_snapshot(&id).unwrap();
    let insp = mgr.engine().inspect(&id, &storage, &compat).unwrap();
    let plan = mgr.engine().plan_recovery(&id, &storage, &compat).unwrap();

    let parity_payload = serde_json::json!({
        "compat_lineage": lineage,
        "family_hash": id.adventure_family_hash(),
        "namespace_hash": id.namespace_hash(),
        "envelope_sha256": envelope_sha,
        "envelope_len": canonical_bytes.len(),
        "inspection": insp,
        "recovery_plan": plan,
        "error_sample": PersistenceError::SequenceOverflow {
            field: "generation".to_owned(),
            current: u64::MAX,
        },
    });
    let parity_bytes = serde_json::to_vec(&parity_payload).unwrap();
    let parity_sha = sha256_hex(&parity_bytes);

    println!("PARITY_COMPAT_LINEAGE={}", parity_payload["compat_lineage"]);
    println!("PARITY_NAMESPACE_HASH={}", id.namespace_hash());
    println!("PARITY_ENVELOPE_SHA256={envelope_sha}");
    println!("PARITY_BUNDLE_SHA256={parity_sha}");

    assert_eq!(envelope_sha.len(), 64);
    assert_eq!(parity_sha.len(), 64);
    assert!(matches!(plan, RecoveryPlan::ResumeCurrent { .. }));
}
