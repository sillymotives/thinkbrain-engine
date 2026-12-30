//! Exhaustive boundary failure-injection & adversarial contract tests (`SAVE-001O`).
//!
//! Proves the core invariant: a failed save operation NEVER destroys an existing
//! recoverable save across every storage lifecycle boundary.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use thinkbrain_core::{Event, Session, compile_world_bytes};
use thinkbrain_persistence::{
    AutosaveRequest, CommitOutcome, CompatibilityExpectation, InMemorySaveStore, ManualSaveRequest,
    PersistenceEngine, PersistenceError, PhysicalSlot, PlanOutcome, RecoveryPlan, SaveEnvelope,
    SaveIdentity, SaveKey, SaveManager, SavePolicy, SaveSlot, SaveStatus, SaveStore, StoreError,
    WriteFault,
};

const STATION_DRILL_WORLD: &[u8] = include_bytes!("../../../fixtures/synthetic/station_drill.json");

fn make_real_snapshot(steps: usize) -> (Session, Vec<u8>) {
    let world = compile_world_bytes(STATION_DRILL_WORLD).unwrap();
    let mut session = Session::new(world, 42);
    for _ in 0..steps {
        let obs = session.observe().unwrap();
        let aff = obs.affordances[0].clone();
        let _ = session.step(Event::PlayerAction {
            action_id: aff.action_id,
            bindings: aff.bindings,
        });
    }
    let snap = PersistenceEngine::export_session_snapshot(&session).unwrap();
    (session, snap)
}

fn commit_autosave(
    mgr: &mut SaveManager<InMemorySaveStore>,
    id: &SaveIdentity,
    compat: &CompatibilityExpectation,
    step_count: usize,
    write_seq: u64,
    saved_at_ms: u64,
) -> CommitOutcome {
    let (_, snap) = make_real_snapshot(step_count);
    let storage = mgr.collect_snapshot(id).unwrap();
    let PlanOutcome::Execute(tx) = mgr
        .engine()
        .plan_autosave(
            AutosaveRequest {
                identity: id.clone(),
                adventure_title: "Station Drill".to_owned(),
                location_label: format!("Deck {step_count}"),
                saved_at_ms,
                write_seq,
                transcript_count: 0,
                core_snapshot_bytes: snap,
                extensions: BTreeMap::new(),
                allow_replace_protected_autosave: false,
            },
            &storage,
            compat,
        )
        .unwrap()
    else {
        panic!("expected Execute for write_seq {write_seq}");
    };
    mgr.execute_transaction(&tx)
}

#[test]
fn failures_at_every_storage_boundary_preserve_existing_recoverable_saves() {
    let world = compile_world_bytes(STATION_DRILL_WORLD).unwrap();
    let compat = CompatibilityExpectation::from_compiled_world(&world);
    let id = SaveIdentity::new("default", "bundled", "station_drill", "1").unwrap();
    let mut mgr = SaveManager::new(InMemorySaveStore::new(), SavePolicy::default()).unwrap();

    // Baseline Gen 1 committed cleanly at step 1
    assert!(matches!(
        commit_autosave(&mut mgr, &id, &compat, 1, 1, 1000),
        CommitOutcome::Committed { generation: 1, .. }
    ));

    // 1. Fail BEFORE writing Gen 2 -> Gen 1 untouched
    mgr.store_mut()
        .push_write_fault(WriteFault::BeforeWrite(StoreError::Io(
            "before write".to_owned(),
        )));
    assert!(matches!(
        commit_autosave(&mut mgr, &id, &compat, 2, 2, 2000),
        CommitOutcome::PreservedOnFailure {
            previous_preserved: true,
            ..
        }
    ));
    assert_eq!(
        mgr.inspect(&id, &compat)
            .unwrap()
            .autosave
            .metadata
            .unwrap()
            .step,
        1
    );

    // 2. Fail DURING staging Gen 2 -> Gen 1 untouched
    mgr.store_mut()
        .push_write_fault(WriteFault::DuringStaging(StoreError::StorageExhausted(
            "disk full during staging".to_owned(),
        )));
    assert!(matches!(
        commit_autosave(&mut mgr, &id, &compat, 2, 2, 2000),
        CommitOutcome::PreservedOnFailure {
            error: PersistenceError::StorageExhausted { .. },
            previous_preserved: true,
        }
    ));
    assert_eq!(
        mgr.inspect(&id, &compat)
            .unwrap()
            .autosave
            .metadata
            .unwrap()
            .step,
        1
    );

    // 3. Fail AFTER staging before atomic commit -> Gen 1 untouched
    mgr.store_mut()
        .push_write_fault(WriteFault::AfterStagingBeforeCommit(StoreError::Io(
            "power loss after fsync before rename".to_owned(),
        )));
    assert!(matches!(
        commit_autosave(&mut mgr, &id, &compat, 2, 2, 2000),
        CommitOutcome::PreservedOnFailure {
            previous_preserved: true,
            ..
        }
    ));
    assert_eq!(
        mgr.inspect(&id, &compat)
            .unwrap()
            .autosave
            .metadata
            .unwrap()
            .step,
        1
    );

    // 4. Fail DURING final commit -> Gen 1 untouched
    mgr.store_mut()
        .push_write_fault(WriteFault::DuringFinalCommit(StoreError::Io(
            "rename interrupted".to_owned(),
        )));
    assert!(matches!(
        commit_autosave(&mut mgr, &id, &compat, 2, 2, 2000),
        CommitOutcome::PreservedOnFailure {
            previous_preserved: true,
            ..
        }
    ));
    assert_eq!(
        mgr.inspect(&id, &compat)
            .unwrap()
            .autosave
            .metadata
            .unwrap()
            .step,
        1
    );

    // 5. Fail AFTER physical commitment before host acknowledgement -> Gen 2 IS durably recovered!
    mgr.store_mut()
        .push_write_fault(WriteFault::AfterCommitBeforeAck(StoreError::Io(
            "process killed before host ack".to_owned(),
        )));
    assert!(matches!(
        commit_autosave(&mut mgr, &id, &compat, 2, 2, 2000),
        CommitOutcome::PreservedOnFailure { .. }
    ));
    let insp_after_lost_ack = mgr.inspect(&id, &compat).unwrap();
    assert_eq!(insp_after_lost_ack.autosave.status, SaveStatus::Valid);
    assert_eq!(
        insp_after_lost_ack.autosave.metadata.as_ref().unwrap().step,
        2
    );
    assert_eq!(
        insp_after_lost_ack.previous_autosave.status,
        SaveStatus::Valid
    );
    assert_eq!(
        insp_after_lost_ack
            .previous_autosave
            .metadata
            .as_ref()
            .unwrap()
            .step,
        1
    );

    // 6. Hostile/non-atomic corruption during autosave rotation (Gen 3 corrupts target bank A) ->
    //    Gen 2 in bank B is 100% untouched & RecoveryPlan offers recovery!
    mgr.store_mut()
        .push_write_fault(WriteFault::CorruptTargetOnCommit {
            corrupted_bytes: b"half-written-non-atomic-garbage".to_vec(),
            error: StoreError::Io("power cut mid-sector".to_owned()),
        });
    assert!(matches!(
        commit_autosave(&mut mgr, &id, &compat, 3, 3, 3000),
        CommitOutcome::PreservedOnFailure {
            previous_preserved: true,
            ..
        }
    ));
    let storage_corrupt = mgr.collect_snapshot(&id).unwrap();
    let plan = mgr
        .engine()
        .plan_recovery(&id, &storage_corrupt, &compat)
        .unwrap();
    let RecoveryPlan::OfferPreviousAutosaveRecovery {
        recovery_inspection,
        ..
    } = plan
    else {
        panic!("expected OfferPreviousAutosaveRecovery, got {plan:?}");
    };
    assert_eq!(recovery_inspection.metadata.as_ref().unwrap().step, 2);

    // 7. Failure DURING recovery promotion leaves recovered Gen 2 completely untouched!
    let recovered_decoded = mgr
        .engine()
        .decode_logical_slot(&id, SaveSlot::PreviousAutosave, &storage_corrupt, &compat)
        .unwrap();
    let PlanOutcome::Execute(tx_recover) = mgr
        .engine()
        .plan_promote_restored_autosave(
            id.clone(),
            "Station Drill".to_owned(),
            "Deck 2".to_owned(),
            4000,
            4,
            recovered_decoded.core_snapshot_bytes.clone(),
            &[],
            BTreeMap::new(),
            &storage_corrupt,
            &compat,
        )
        .unwrap()
    else {
        panic!("expected recovery promotion transaction");
    };
    mgr.store_mut()
        .push_write_fault(WriteFault::DuringFinalCommit(StoreError::StorageExhausted(
            "disk full during recovery".to_owned(),
        )));
    assert!(matches!(
        mgr.execute_transaction(&tx_recover),
        CommitOutcome::PreservedOnFailure {
            previous_preserved: true,
            ..
        }
    ));
    // Valid Gen 2 is STILL recoverable!
    let still_plan = mgr
        .engine()
        .plan_recovery(&id, &mgr.collect_snapshot(&id).unwrap(), &compat)
        .unwrap();
    assert!(matches!(
        still_plan,
        RecoveryPlan::OfferPreviousAutosaveRecovery { .. }
    ));

    // Retry recovery cleanly -> succeeds and restores healthy dual-bank state!
    assert!(matches!(
        mgr.execute_transaction(&tx_recover),
        CommitOutcome::Committed { .. }
    ));
    let healthy_plan = mgr
        .engine()
        .plan_recovery(&id, &mgr.collect_snapshot(&id).unwrap(), &compat)
        .unwrap();
    assert!(matches!(healthy_plan, RecoveryPlan::ResumeCurrent { .. }));
}

#[test]
fn manual_overwrite_failure_and_failed_manual_load_preserve_existing_slot_and_live_session() {
    let world = compile_world_bytes(STATION_DRILL_WORLD).unwrap();
    let compat = CompatibilityExpectation::from_compiled_world(&world);
    let id = SaveIdentity::new("default", "bundled", "station_drill", "1").unwrap();
    let mut mgr = SaveManager::new(InMemorySaveStore::new(), SavePolicy::default()).unwrap();

    let (_, snap1) = make_real_snapshot(1);
    let (mut live_session, snap3) = make_real_snapshot(3);

    // Save Step 1 into Manual Slot 1
    let PlanOutcome::Execute(tx_s1) = mgr
        .engine()
        .plan_manual_save(
            ManualSaveRequest {
                identity: id.clone(),
                slot: 1,
                adventure_title: "Station Drill".to_owned(),
                location_label: "Deck 1".to_owned(),
                saved_at_ms: 1000,
                write_seq: 1,
                transcript_count: 0,
                core_snapshot_bytes: snap1,
                extensions: BTreeMap::new(),
                expected_existing_digest: None,
                overwrite_confirmed: false,
            },
            &mgr.collect_snapshot(&id).unwrap(),
            &compat,
        )
        .unwrap()
    else {
        panic!("expected Execute");
    };
    let CommitOutcome::Committed {
        content_sha256: orig_sha,
        ..
    } = mgr.execute_transaction(&tx_s1)
    else {
        panic!("expected Committed");
    };

    // Unconfirmed overwrite -> ConfirmationRequired!
    let unconfirmed = mgr
        .engine()
        .plan_manual_save(
            ManualSaveRequest {
                identity: id.clone(),
                slot: 1,
                adventure_title: "Station Drill".to_owned(),
                location_label: "Deck 3".to_owned(),
                saved_at_ms: 3000,
                write_seq: 2,
                transcript_count: 0,
                core_snapshot_bytes: snap3.clone(),
                extensions: BTreeMap::new(),
                expected_existing_digest: None,
                overwrite_confirmed: false,
            },
            &mgr.collect_snapshot(&id).unwrap(),
            &compat,
        )
        .unwrap();
    assert!(matches!(
        unconfirmed,
        PlanOutcome::ConfirmationRequired { .. }
    ));

    // Confirmed overwrite that FAILS during staging -> original Slot 1 bytes preserved byte-for-byte!
    let PlanOutcome::Execute(tx_ow) = mgr
        .engine()
        .plan_manual_save(
            ManualSaveRequest {
                identity: id.clone(),
                slot: 1,
                adventure_title: "Station Drill".to_owned(),
                location_label: "Deck 3".to_owned(),
                saved_at_ms: 3000,
                write_seq: 2,
                transcript_count: 0,
                core_snapshot_bytes: snap3,
                extensions: BTreeMap::new(),
                expected_existing_digest: Some(orig_sha.clone()),
                overwrite_confirmed: true,
            },
            &mgr.collect_snapshot(&id).unwrap(),
            &compat,
        )
        .unwrap()
    else {
        panic!("expected Execute");
    };
    mgr.store_mut()
        .push_write_fault(WriteFault::DuringStaging(StoreError::StorageExhausted(
            "out of space".to_owned(),
        )));
    assert!(matches!(
        mgr.execute_transaction(&tx_ow),
        CommitOutcome::PreservedOnFailure { .. }
    ));
    let slot1_after = mgr.inspect(&id, &compat).unwrap().manual_slots[0].clone();
    assert_eq!(
        slot1_after.content_sha256.as_deref(),
        Some(orig_sha.as_str())
    );
    assert_eq!(slot1_after.metadata.unwrap().step, 1);

    // Failed manual load (tampered world_digest in snapshot) leaves active Session at Step 3 untouched!
    let bad_snap = format!(
        r#"{{"ended":null,"execution_profile_id":"{}","props":{{}},"rels":{{}},"rng_seed":"42","rng_state":"42","snapshot_schema_version":"thinkbrain-snapshot-exp-2","step":"1","world_digest":"{}","world_id":"station_drill"}}"#,
        live_session.world().execution_profile_id(),
        "f".repeat(64)
    )
    .into_bytes();
    let bad_env = SaveEnvelope::build_v1(
        id.clone(),
        "Station Drill",
        "Bad",
        2000,
        1,
        1,
        0,
        &bad_snap,
        BTreeMap::new(),
        mgr.engine().policy(),
    )
    .unwrap();
    let decoded_bad = thinkbrain_persistence::DecodedSave {
        core_snapshot_bytes: bad_env.core_snapshot_bytes(mgr.engine().policy()).unwrap(),
        content_sha256: "0".repeat(64),
        size_bytes: 100,
        envelope: bad_env,
    };
    let live_before = PersistenceEngine::export_session_snapshot(&live_session).unwrap();
    let restore_err = mgr
        .engine()
        .restore_session_from_save(&mut live_session, &decoded_bad);
    assert!(matches!(
        restore_err,
        Err(PersistenceError::CoreRestoreFailed { .. })
    ));
    assert_eq!(
        PersistenceEngine::export_session_snapshot(&live_session).unwrap(),
        live_before,
        "failed restore MUST leave live Session bit-for-bit untouched"
    );
}

#[test]
fn adversarial_inputs_truncation_cross_publisher_oversized_auth_loss_and_adventure_switch() {
    let world = compile_world_bytes(STATION_DRILL_WORLD).unwrap();
    let compat = CompatibilityExpectation::from_compiled_world(&world);
    let id_a = SaveIdentity::new("default", "signed:pub-a", "station-drill", "1").unwrap();
    let id_b = SaveIdentity::new("default", "signed:pub-b", "station-drill", "1").unwrap();
    let id_other = SaveIdentity::new("default", "signed:pub-a", "errata-clerk", "1").unwrap();
    let mut mgr = SaveManager::new(InMemorySaveStore::new(), SavePolicy::default()).unwrap();

    // Commit valid save for Adventure A
    assert!(matches!(
        commit_autosave(&mut mgr, &id_a, &compat, 2, 1, 1000),
        CommitOutcome::Committed { .. }
    ));
    let key_a = SaveKey::for_physical(&id_a, PhysicalSlot::AutosaveA);
    let valid_bytes = mgr.store().get_raw(&key_a).unwrap().to_vec();

    // 1. Truncated envelopes at multiple cut points -> Damaged, never crash!
    for cut in [1, 10, valid_bytes.len() / 2, valid_bytes.len() - 1] {
        let mut trunc_store = InMemorySaveStore::new();
        trunc_store.put_raw(key_a.clone(), valid_bytes[..cut].to_vec());
        let trunc_mgr = SaveManager::new(trunc_store, SavePolicy::default()).unwrap();
        assert_eq!(
            trunc_mgr.inspect(&id_a, &compat).unwrap().autosave.status,
            SaveStatus::Damaged
        );
    }

    // 2. Wrong publisher identity (copying pub-a save into pub-b key) -> Incompatible!
    let key_b = SaveKey::for_physical(&id_b, PhysicalSlot::AutosaveA);
    mgr.store_mut().put_raw(key_b, valid_bytes.clone());
    assert_eq!(
        mgr.inspect(&id_b, &compat).unwrap().autosave.status,
        SaveStatus::Incompatible
    );

    // 3. Wrong adventure identity (copying station-drill save into errata-clerk key) -> Incompatible!
    let key_other = SaveKey::for_physical(&id_other, PhysicalSlot::AutosaveA);
    mgr.store_mut()
        .put_raw(key_other.clone(), valid_bytes.clone());
    assert_eq!(
        mgr.inspect(&id_other, &compat).unwrap().autosave.status,
        SaveStatus::Incompatible
    );

    // 4. Oversized input (> max_envelope_bytes) -> Damaged (never OOM!)
    let mut big_store = InMemorySaveStore::new();
    big_store.put_raw(
        key_a.clone(),
        vec![b' '; mgr.engine().policy().max_envelope_bytes + 64],
    );
    let big_mgr = SaveManager::new(big_store, SavePolicy::default()).unwrap();
    assert_eq!(
        big_mgr.inspect(&id_a, &compat).unwrap().autosave.status,
        SaveStatus::Damaged
    );

    // 5. Failed authentication & lost host keys -> distinct statuses, never treated as Empty!
    mgr.store_mut().set_read_fault(
        key_a.clone(),
        StoreError::AuthenticationFailure("HMAC tag mismatch".to_owned()),
    );
    assert_eq!(
        mgr.inspect(&id_a, &compat).unwrap().autosave.status,
        SaveStatus::AuthenticationFailure
    );
    mgr.store_mut().set_read_fault(
        key_a.clone(),
        StoreError::KeyUnavailable("Android Keystore key permanently invalidated".to_owned()),
    );
    let plan_key = mgr
        .engine()
        .plan_recovery(&id_a, &mgr.collect_snapshot(&id_a).unwrap(), &compat)
        .unwrap();
    assert!(matches!(plan_key, RecoveryPlan::HostKeyUnavailable { .. }));
    mgr.store_mut().clear_read_fault(&key_a);

    // 6. Adventure switching isolation: modifying errata-clerk never touches station-drill!
    let PlanOutcome::Execute(del_other) =
        mgr.engine().plan_delete_namespace(&id_other, true).unwrap()
    else {
        panic!("expected namespace delete");
    };
    assert!(matches!(
        mgr.execute_transaction(&del_other),
        CommitOutcome::Deleted { .. }
    ));
    assert_eq!(
        mgr.inspect(&id_a, &compat).unwrap().autosave.status,
        SaveStatus::Valid
    );
    assert_eq!(
        mgr.inspect(&id_other, &compat).unwrap().autosave.status,
        SaveStatus::Empty
    );
}

#[derive(Clone)]
struct SharedMemoryStore {
    inner: Rc<RefCell<InMemorySaveStore>>,
    fail_on_remove_index: Rc<RefCell<Option<usize>>>,
    remove_count: Rc<RefCell<usize>>,
}

impl SharedMemoryStore {
    fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(InMemorySaveStore::new())),
            fail_on_remove_index: Rc::new(RefCell::new(None)),
            remove_count: Rc::new(RefCell::new(0)),
        }
    }
}

impl SaveStore for SharedMemoryStore {
    fn read(&self, key: &SaveKey) -> Result<Option<Vec<u8>>, StoreError> {
        self.inner.borrow().read(key)
    }

    fn write_atomic(&mut self, key: &SaveKey, data: &[u8]) -> Result<(), StoreError> {
        self.inner.borrow_mut().write_atomic(key, data)
    }

    fn remove(&mut self, key: &SaveKey) -> Result<(), StoreError> {
        let mut count = self.remove_count.borrow_mut();
        *count += 1;
        if self.fail_on_remove_index.borrow().as_ref() == Some(&*count) {
            return Err(StoreError::Io(format!(
                "simulated failure on remove operation #{}",
                *count
            )));
        }
        self.inner.borrow_mut().remove(key)
    }
}

#[test]
fn save_r05_dual_adapter_stale_plan_and_stale_overwrite_rejected_fail_closed() {
    let world = compile_world_bytes(STATION_DRILL_WORLD).unwrap();
    let compat = CompatibilityExpectation::from_compiled_world(&world);
    let id = SaveIdentity::new(
        "default",
        "bundled",
        "station_drill",
        compat.gameplay_compatibility_id().unwrap(),
    )
    .unwrap();

    let shared = SharedMemoryStore::new();
    let mut adapter_a = SaveManager::new(shared.clone(), SavePolicy::default()).unwrap();
    let mut adapter_b = SaveManager::new(shared, SavePolicy::default()).unwrap();

    let (_, snap1) = make_real_snapshot(1);
    let (_, snap2) = make_real_snapshot(2);
    let (_, snap3) = make_real_snapshot(3);

    // Commit Gen 1 via Adapter A
    let PlanOutcome::Execute(tx1) = adapter_a
        .engine()
        .plan_autosave(
            AutosaveRequest {
                identity: id.clone(),
                adventure_title: "Station Drill".to_owned(),
                location_label: "Deck 1".to_owned(),
                saved_at_ms: 1000,
                write_seq: 1,
                transcript_count: 0,
                core_snapshot_bytes: snap1.clone(),
                extensions: BTreeMap::new(),
                allow_replace_protected_autosave: false,
            },
            &adapter_a.collect_snapshot(&id).unwrap(),
            &compat,
        )
        .unwrap()
    else {
        panic!("expected Execute for gen 1");
    };
    assert!(matches!(
        adapter_a.execute_transaction(&tx1),
        CommitOutcome::Committed { generation: 1, .. }
    ));

    // Adapter A plans Gen 2 against Gen 1 storage snapshot...
    let stale_storage_snap = adapter_a.collect_snapshot(&id).unwrap();
    let PlanOutcome::Execute(tx_a_stale) = adapter_a
        .engine()
        .plan_autosave(
            AutosaveRequest {
                identity: id.clone(),
                adventure_title: "Station Drill".to_owned(),
                location_label: "Stale Adapter A".to_owned(),
                saved_at_ms: 2000,
                write_seq: 2,
                transcript_count: 0,
                core_snapshot_bytes: snap2.clone(),
                extensions: BTreeMap::new(),
                allow_replace_protected_autosave: false,
            },
            &stale_storage_snap,
            &compat,
        )
        .unwrap()
    else {
        panic!("expected Execute for adapter A plan");
    };

    // ...meanwhile Adapter B commits Gen 2 AND Gen 3!
    let PlanOutcome::Execute(tx_b2) = adapter_b
        .engine()
        .plan_autosave(
            AutosaveRequest {
                identity: id.clone(),
                adventure_title: "Station Drill".to_owned(),
                location_label: "Adapter B Gen 2".to_owned(),
                saved_at_ms: 2100,
                write_seq: 2,
                transcript_count: 0,
                core_snapshot_bytes: snap2.clone(),
                extensions: BTreeMap::new(),
                allow_replace_protected_autosave: false,
            },
            &adapter_b.collect_snapshot(&id).unwrap(),
            &compat,
        )
        .unwrap()
    else {
        panic!("expected Execute for adapter B gen 2");
    };
    assert!(matches!(
        adapter_b.execute_transaction(&tx_b2),
        CommitOutcome::Committed { generation: 2, .. }
    ));

    // Now Adapter A tries to execute its stale plan targeting autosave_b (which Adapter B populated!)
    let stale_outcome = adapter_a.execute_transaction(&tx_a_stale);
    assert!(
        matches!(
            stale_outcome,
            CommitOutcome::PreservedOnFailure {
                error: PersistenceError::PreconditionFailed { .. },
                previous_preserved: true,
            }
        ),
        "expected PreconditionFailed for dual-adapter stale write, got {stale_outcome:?}"
    );
    // Adapter B's Gen 2 remains intact!
    assert_eq!(
        adapter_b
            .inspect(&id, &compat)
            .unwrap()
            .autosave
            .metadata
            .unwrap()
            .location_label,
        "Adapter B Gen 2"
    );

    // Manual overwrite confirmation becoming stale before execution:
    let PlanOutcome::Execute(tx_m1) = adapter_a
        .engine()
        .plan_manual_save(
            ManualSaveRequest {
                identity: id.clone(),
                slot: 1,
                adventure_title: "Station Drill".to_owned(),
                location_label: "Manual Orig".to_owned(),
                saved_at_ms: 3000,
                write_seq: 3,
                transcript_count: 0,
                core_snapshot_bytes: snap1,
                extensions: BTreeMap::new(),
                expected_existing_digest: None,
                overwrite_confirmed: false,
            },
            &adapter_a.collect_snapshot(&id).unwrap(),
            &compat,
        )
        .unwrap()
    else {
        panic!("expected Execute for manual 1");
    };
    let CommitOutcome::Committed {
        content_sha256: orig_sha,
        ..
    } = adapter_a.execute_transaction(&tx_m1)
    else {
        panic!("expected Committed");
    };

    // Adapter A plans confirmed overwrite against orig_sha...
    let PlanOutcome::Execute(tx_ow_stale) = adapter_a
        .engine()
        .plan_manual_save(
            ManualSaveRequest {
                identity: id.clone(),
                slot: 1,
                adventure_title: "Station Drill".to_owned(),
                location_label: "Stale Overwrite".to_owned(),
                saved_at_ms: 3500,
                write_seq: 4,
                transcript_count: 0,
                core_snapshot_bytes: snap2,
                extensions: BTreeMap::new(),
                expected_existing_digest: Some(orig_sha.clone()),
                overwrite_confirmed: true,
            },
            &adapter_a.collect_snapshot(&id).unwrap(),
            &compat,
        )
        .unwrap()
    else {
        panic!("expected Execute for planned overwrite");
    };

    // ...Adapter B overwrites Slot 1 first with snap3!
    let PlanOutcome::Execute(tx_b_ow) = adapter_b
        .engine()
        .plan_manual_save(
            ManualSaveRequest {
                identity: id.clone(),
                slot: 1,
                adventure_title: "Station Drill".to_owned(),
                location_label: "Fresh Adapter B".to_owned(),
                saved_at_ms: 3600,
                write_seq: 5,
                transcript_count: 0,
                core_snapshot_bytes: snap3,
                extensions: BTreeMap::new(),
                expected_existing_digest: Some(orig_sha),
                overwrite_confirmed: true,
            },
            &adapter_b.collect_snapshot(&id).unwrap(),
            &compat,
        )
        .unwrap()
    else {
        panic!("expected Execute for adapter B overwrite");
    };
    let CommitOutcome::Committed {
        content_sha256: fresh_b_sha,
        ..
    } = adapter_b.execute_transaction(&tx_b_ow)
    else {
        panic!("expected Committed");
    };

    // Adapter A's stale overwrite plan MUST fail closed with PreconditionFailed!
    let stale_ow_outcome = adapter_a.execute_transaction(&tx_ow_stale);
    assert!(matches!(
        stale_ow_outcome,
        CommitOutcome::PreservedOnFailure {
            error: PersistenceError::PreconditionFailed { .. },
            ..
        }
    ));
    let slot1 = adapter_b.inspect(&id, &compat).unwrap().manual_slots[0].clone();
    assert_eq!(slot1.content_sha256.as_deref(), Some(fresh_b_sha.as_str()));
    assert_eq!(slot1.metadata.unwrap().location_label, "Fresh Adapter B");
}

#[test]
fn save_r05_partial_deletion_reports_partial_failure_and_retries_idempotently() {
    let world = compile_world_bytes(STATION_DRILL_WORLD).unwrap();
    let compat = CompatibilityExpectation::from_compiled_world(&world);
    let id = SaveIdentity::new(
        "default",
        "bundled",
        "station_drill",
        compat.gameplay_compatibility_id().unwrap(),
    )
    .unwrap();
    let shared = SharedMemoryStore::new();
    let mut mgr = SaveManager::new(shared.clone(), SavePolicy::default()).unwrap();

    // Populate both autosaves and all 3 manual slots
    let (_, snap1) = make_real_snapshot(1);
    let (_, snap2) = make_real_snapshot(2);
    for (seq, snap) in [(1u64, &snap1), (2u64, &snap2)] {
        let PlanOutcome::Execute(tx) = mgr
            .engine()
            .plan_autosave(
                AutosaveRequest {
                    identity: id.clone(),
                    adventure_title: "Station Drill".to_owned(),
                    location_label: format!("Deck {seq}"),
                    saved_at_ms: seq * 1000,
                    write_seq: seq,
                    transcript_count: 0,
                    core_snapshot_bytes: snap.clone(),
                    extensions: BTreeMap::new(),
                    allow_replace_protected_autosave: false,
                },
                &mgr.collect_snapshot(&id).unwrap(),
                &compat,
            )
            .unwrap()
        else {
            panic!("expected Execute");
        };
        assert!(matches!(
            mgr.execute_transaction(&tx),
            CommitOutcome::Committed { .. }
        ));
    }
    for slot_idx in 1..=3u16 {
        let PlanOutcome::Execute(tx) = mgr
            .engine()
            .plan_manual_save(
                ManualSaveRequest {
                    identity: id.clone(),
                    slot: slot_idx,
                    adventure_title: "Station Drill".to_owned(),
                    location_label: format!("Manual {slot_idx}"),
                    saved_at_ms: 5000 + u64::from(slot_idx),
                    write_seq: 10 + u64::from(slot_idx),
                    transcript_count: 0,
                    core_snapshot_bytes: snap2.clone(),
                    extensions: BTreeMap::new(),
                    expected_existing_digest: None,
                    overwrite_confirmed: false,
                },
                &mgr.collect_snapshot(&id).unwrap(),
                &compat,
            )
            .unwrap()
        else {
            panic!("expected Execute");
        };
        assert!(matches!(
            mgr.execute_transaction(&tx),
            CommitOutcome::Committed { .. }
        ));
    }

    // Inject failure on remove #3 (after 2 keys already removed!)
    *shared.fail_on_remove_index.borrow_mut() = Some(3);
    let PlanOutcome::Execute(del_tx) = mgr.engine().plan_delete_namespace(&id, true).unwrap()
    else {
        panic!("expected Execute");
    };
    let first_attempt = mgr.execute_transaction(&del_tx);
    assert!(
        matches!(
            first_attempt,
            CommitOutcome::PartialFailure {
                completed_operations: 2,
                total_operations: 5,
                error: PersistenceError::StorageFailure { .. },
                ..
            }
        ),
        "expected PartialFailure(2/5), got {first_attempt:?}"
    );
    assert!(mgr.inspect(&id, &compat).unwrap().has_any_save_data());

    // Clear fault and retry -> succeeds idempotently and removes remaining keys!
    *shared.fail_on_remove_index.borrow_mut() = None;
    let retry_attempt = mgr.execute_transaction(&del_tx);
    assert!(matches!(
        retry_attempt,
        CommitOutcome::Deleted { keys_removed: 5 }
    ));
    assert!(!mgr.inspect(&id, &compat).unwrap().has_any_save_data());
}

#[test]
fn save_r05_u64_max_generation_and_write_seq_overflow_fail_closed() {
    let world = compile_world_bytes(STATION_DRILL_WORLD).unwrap();
    let compat = CompatibilityExpectation::from_compiled_world(&world);
    let id = SaveIdentity::new(
        "default",
        "bundled",
        "station_drill",
        compat.gameplay_compatibility_id().unwrap(),
    )
    .unwrap();
    let (_, snap1) = make_real_snapshot(1);

    // 1. Autosave generation == u64::MAX -> SequenceOverflow!
    let mut mgr = SaveManager::new(InMemorySaveStore::new(), SavePolicy::default()).unwrap();
    let env_max_gen = SaveEnvelope::build_v1(
        id.clone(),
        "Station Drill",
        "MaxGen",
        1000,
        u64::MAX,
        10,
        0,
        &snap1,
        BTreeMap::new(),
        mgr.engine().policy(),
    )
    .unwrap()
    .to_canonical_bytes(mgr.engine().policy())
    .unwrap();
    let ka = SaveKey::for_physical(&id, PhysicalSlot::AutosaveA);
    mgr.store_mut().put_raw(ka.clone(), env_max_gen);
    let gen_err = mgr.engine().plan_autosave(
        AutosaveRequest {
            identity: id.clone(),
            adventure_title: "Station Drill".to_owned(),
            location_label: "Next".to_owned(),
            saved_at_ms: 2000,
            write_seq: 11,
            transcript_count: 0,
            core_snapshot_bytes: snap1.clone(),
            extensions: BTreeMap::new(),
            allow_replace_protected_autosave: false,
        },
        &mgr.collect_snapshot(&id).unwrap(),
        &compat,
    );
    assert!(matches!(
        gen_err,
        Err(PersistenceError::SequenceOverflow {
            ref field,
            current: u64::MAX
        }) if field == "generation"
    ));

    // 2. Autosave write_seq == u64::MAX -> SequenceOverflow!
    let env_max_seq = SaveEnvelope::build_v1(
        id.clone(),
        "Station Drill",
        "MaxSeq",
        1000,
        5,
        u64::MAX,
        0,
        &snap1,
        BTreeMap::new(),
        mgr.engine().policy(),
    )
    .unwrap()
    .to_canonical_bytes(mgr.engine().policy())
    .unwrap();
    mgr.store_mut().put_raw(ka, env_max_seq);
    let seq_err = mgr.engine().plan_autosave(
        AutosaveRequest {
            identity: id.clone(),
            adventure_title: "Station Drill".to_owned(),
            location_label: "Next".to_owned(),
            saved_at_ms: 2000,
            write_seq: u64::MAX,
            transcript_count: 0,
            core_snapshot_bytes: snap1.clone(),
            extensions: BTreeMap::new(),
            allow_replace_protected_autosave: false,
        },
        &mgr.collect_snapshot(&id).unwrap(),
        &compat,
    );
    assert!(matches!(
        seq_err,
        Err(PersistenceError::SequenceOverflow {
            ref field,
            current: u64::MAX
        }) if field == "write_seq"
    ));

    // 3. Manual slot generation == u64::MAX -> SequenceOverflow!
    let km1 = SaveKey::for_physical(&id, PhysicalSlot::Manual(1));
    let env_max_m = SaveEnvelope::build_v1(
        id.clone(),
        "Station Drill",
        "MaxManual",
        1000,
        u64::MAX,
        1,
        0,
        &snap1,
        BTreeMap::new(),
        mgr.engine().policy(),
    )
    .unwrap()
    .to_canonical_bytes(mgr.engine().policy())
    .unwrap();
    mgr.store_mut().put_raw(km1, env_max_m);
    let m_err = mgr.engine().plan_manual_save(
        ManualSaveRequest {
            identity: id.clone(),
            slot: 1,
            adventure_title: "Station Drill".to_owned(),
            location_label: "Overwrite".to_owned(),
            saved_at_ms: 2000,
            write_seq: 2,
            transcript_count: 0,
            core_snapshot_bytes: snap1,
            extensions: BTreeMap::new(),
            expected_existing_digest: None,
            overwrite_confirmed: true,
        },
        &mgr.collect_snapshot(&id).unwrap(),
        &compat,
    );
    assert!(matches!(
        m_err,
        Err(PersistenceError::SequenceOverflow {
            ref field,
            current: u64::MAX
        }) if field == "generation"
    ));
}
