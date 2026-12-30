//! Portable ThinkBrain persistence (`thinkbrain-persistence`).
//!
//! Owns save identity, canonical versioned save envelopes (`thinkbrain-save` v1),
//! crash-consistent alternating-generation autosave planning, manual slot semantics,
//! bounded transcript extensions, authoritative recovery selection, and host-independent
//! storage contracts with zero platform or async-runtime dependencies.

#![forbid(unsafe_code)]

pub mod envelope;
pub mod error;
pub mod extensions;
pub mod identity;
pub mod memory_store;
pub mod policy;
pub mod protocol;
pub mod recovery;
pub mod store;
pub mod types;

pub use envelope::{
    CoreSnapshotHeader, DecodedEnvelopeOutcome, DecodedSave, EnvelopeMigrator, NoOpMigrator,
    SAVE_FORMAT, SAVE_SCHEMA_VERSION, SaveEnvelope, decode_portable_bytes,
    extract_core_snapshot_header,
};
pub use error::PersistenceError;
pub use extensions::{
    BoundedTranscript, READER_TRANSCRIPT_EXTENSION_KEY, READER_TRANSCRIPT_VERSION,
    SavedTranscriptEntry, extract_transcript_extension, insert_transcript_extension,
};
pub use identity::{
    DEFAULT_COMPATIBILITY_ID, DEFAULT_PROFILE_ID, MAX_IDENTITY_FIELD_BYTES, SaveIdentity,
    sha256_hex,
};
pub use memory_store::{InMemorySaveStore, WriteFault};
pub use policy::{
    DEFAULT_MANUAL_SLOT_COUNT, DEFAULT_MAX_ENVELOPE_BYTES, DEFAULT_MAX_EXTENSIONS_BYTES,
    DEFAULT_MAX_JSON_DEPTH, DEFAULT_MAX_SNAPSHOT_BYTES, DEFAULT_MAX_TRANSCRIPT_ENTRIES,
    DEFAULT_MAX_TRANSCRIPT_LINE_CHARS, DEFAULT_MAX_TRANSCRIPT_LINES_PER_ENTRY,
    DEFAULT_MAX_TRANSCRIPT_TOTAL_BYTES, MAX_MANUAL_SLOT_COUNT, SavePolicy,
};
pub use protocol::{
    AutosaveRequest, CommitOutcome, ManualSaveRequest, NamespaceInspection, OperationResult,
    PersistenceEngine, PlanOutcome, SaveManager, SaveOperation, SaveTransaction, SlotInspection,
    WritePrecondition,
};
pub use recovery::{HistoricalLineageSnapshot, RecoveryPlan, RestoredSave, decide_recovery_plan};
pub use store::{SaveStore, SlotReadOutcome, StorageSnapshot, StoreError};
pub use types::{
    CompatibilityExpectation, PhysicalSlot, SaveKey, SaveMetadata, SaveSlot, SaveStatus,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn sample_snapshot(step: u64, world_id: &str, digest: &str) -> Vec<u8> {
        format!(
            r#"{{"ended":null,"execution_profile_id":"tb-profile-v1-test","props":{{}},"rels":{{}},"rng_seed":"42","rng_state":"42","snapshot_schema_version":"thinkbrain-snapshot-exp-2","step":"{step}","world_digest":"{digest}","world_id":"{world_id}"}}"#
        )
        .into_bytes()
    }

    #[test]
    fn bounded_transcript_caps_entries_and_forbids_diagnostic_extension_keys() {
        let policy = SavePolicy::default();
        let raw: Vec<SavedTranscriptEntry> = (1..=45)
            .map(|i| SavedTranscriptEntry {
                feedback: vec![format!("Turn {i} feedback")],
                id: i,
                outcome: "committed".to_owned(),
                player_input: Some(format!("cmd {i}")),
                step: i,
            })
            .collect();
        let bounded = BoundedTranscript::from_entries_bounded(&raw, &policy);
        assert_eq!(bounded.len(), 32);
        assert_eq!(bounded.entries.first().unwrap().id, 14);
        assert_eq!(bounded.entries.last().unwrap().id, 45);

        let mut ext = BTreeMap::new();
        insert_transcript_extension(&mut ext, &bounded).unwrap();
        let id = SaveIdentity::new("default", "bundled", "lantern_watch", "1").unwrap();
        let env = SaveEnvelope::build_v1(
            id.clone(),
            "Lantern Watch",
            "Parapet",
            1_700_000_000_000,
            1,
            1,
            bounded.len() as u32,
            &sample_snapshot(45, "lantern_watch", &"a".repeat(64)),
            ext,
            &policy,
        )
        .unwrap();
        let extracted = extract_transcript_extension(&env, &policy).unwrap();
        assert_eq!(extracted.len(), 32);
        assert_eq!(
            extracted.last().unwrap().player_input.as_deref(),
            Some("cmd 45")
        );

        // Forbidden diagnostic extension key must be rejected!
        let mut bad_ext = BTreeMap::new();
        bad_ext.insert(
            "diagnostics_consent".to_owned(),
            serde_json::json!({ "auto_upload": true }),
        );
        let rejected = SaveEnvelope::build_v1(
            id,
            "Lantern Watch",
            "Parapet",
            1_700_000_000_000,
            1,
            1,
            0,
            &sample_snapshot(1, "lantern_watch", &"a".repeat(64)),
            bad_ext,
            &policy,
        );
        assert!(matches!(
            rejected,
            Err(PersistenceError::DamagedEnvelope { .. })
        ));
    }

    #[test]
    fn recovery_matrix_covers_every_required_situation() {
        let id = SaveIdentity::new("default", "bundled", "lantern_watch", "1").unwrap();
        let engine = PersistenceEngine::default();
        let compat = CompatibilityExpectation {
            expected_world_id: Some("lantern_watch".to_owned()),
            expected_world_digest: Some("a".repeat(64)),
            expected_execution_profile_id: Some("tb-profile-v1-test".to_owned()),
        };
        let empty_storage = || {
            let mut s = StorageSnapshot::new();
            for k in engine.required_keys(&id).unwrap() {
                s.insert(k, SlotReadOutcome::Missing);
            }
            s
        };

        // 1. Empty -> StartFresh
        assert_eq!(
            engine
                .plan_recovery(&id, &empty_storage(), &compat)
                .unwrap(),
            RecoveryPlan::StartFresh
        );

        // 2. Valid current -> ResumeCurrent
        let mut s_valid = empty_storage();
        let env1 = SaveEnvelope::build_v1(
            id.clone(),
            "Lantern Watch",
            "Guardroom",
            1000,
            1,
            1,
            0,
            &sample_snapshot(1, "lantern_watch", &"a".repeat(64)),
            BTreeMap::new(),
            engine.policy(),
        )
        .unwrap()
        .to_canonical_bytes(engine.policy())
        .unwrap();
        let ka = SaveKey::for_physical(&id, PhysicalSlot::AutosaveA);
        let kb = SaveKey::for_physical(&id, PhysicalSlot::AutosaveB);
        s_valid.insert(ka.clone(), SlotReadOutcome::Bytes(env1.clone()));
        assert!(matches!(
            engine.plan_recovery(&id, &s_valid, &compat).unwrap(),
            RecoveryPlan::ResumeCurrent { .. }
        ));

        // 3. Damaged current + valid previous -> OfferPreviousAutosaveRecovery
        s_valid.insert(kb.clone(), SlotReadOutcome::Bytes(b"corrupted".to_vec()));
        assert!(matches!(
            engine.plan_recovery(&id, &s_valid, &compat).unwrap(),
            RecoveryPlan::OfferPreviousAutosaveRecovery { .. }
        ));

        // 4. Both damaged -> BothAutosavesDamaged
        let mut s_both = empty_storage();
        s_both.insert(ka.clone(), SlotReadOutcome::Bytes(b"bad-a".to_vec()));
        s_both.insert(kb.clone(), SlotReadOutcome::Bytes(b"bad-b".to_vec()));
        assert!(matches!(
            engine.plan_recovery(&id, &s_both, &compat).unwrap(),
            RecoveryPlan::BothAutosavesDamaged { .. }
        ));

        // 5. Incompatible digest -> PreserveIncompatible
        let mut s_incompat = empty_storage();
        let env_old = SaveEnvelope::build_v1(
            id.clone(),
            "Lantern Watch",
            "Guardroom",
            1000,
            1,
            1,
            0,
            &sample_snapshot(1, "lantern_watch", &"b".repeat(64)),
            BTreeMap::new(),
            engine.policy(),
        )
        .unwrap()
        .to_canonical_bytes(engine.policy())
        .unwrap();
        s_incompat.insert(ka.clone(), SlotReadOutcome::Bytes(env_old));
        assert!(matches!(
            engine.plan_recovery(&id, &s_incompat, &compat).unwrap(),
            RecoveryPlan::PreserveIncompatible { .. }
        ));

        // 6. Unsupported schema version -> PreserveUnsupportedFormat
        let mut s_future = empty_storage();
        let future_bytes = String::from_utf8(env1)
            .unwrap()
            .replace(r#""schema_version":1"#, r#""schema_version":2"#)
            .into_bytes();
        s_future.insert(ka.clone(), SlotReadOutcome::Bytes(future_bytes));
        assert!(matches!(
            engine.plan_recovery(&id, &s_future, &compat).unwrap(),
            RecoveryPlan::PreserveUnsupportedFormat {
                schema_version: 2,
                ..
            }
        ));

        // 7. Missing host key -> HostKeyUnavailable
        let mut s_key = empty_storage();
        s_key.insert(
            ka.clone(),
            SlotReadOutcome::KeyUnavailable("Keystore key invalidated".to_owned()),
        );
        assert!(matches!(
            engine.plan_recovery(&id, &s_key, &compat).unwrap(),
            RecoveryPlan::HostKeyUnavailable { .. }
        ));

        // 8. Storage unavailable -> StorageUnavailable (NEVER StartFresh!)
        let mut s_unavail = empty_storage();
        s_unavail.insert(
            ka,
            SlotReadOutcome::TemporarilyUnavailable("IndexedDB locked".to_owned()),
        );
        assert!(matches!(
            engine.plan_recovery(&id, &s_unavail, &compat).unwrap(),
            RecoveryPlan::StorageUnavailable { .. }
        ));
    }

    #[test]
    fn gameplay_compatibility_lineage_and_strict_validation_enforce_isolation() {
        let compat_v1 = CompatibilityExpectation {
            expected_world_id: Some("lantern_watch".to_owned()),
            expected_world_digest: Some("a".repeat(64)),
            expected_execution_profile_id: Some("tb-profile-v1".to_owned()),
        };
        let compat_v2 = CompatibilityExpectation {
            expected_world_id: Some("lantern_watch".to_owned()),
            expected_world_digest: Some("b".repeat(64)),
            expected_execution_profile_id: Some("tb-profile-v1".to_owned()),
        };
        let c1 = compat_v1.gameplay_compatibility_id().unwrap();
        let c2 = compat_v2.gameplay_compatibility_id().unwrap();
        assert_ne!(c1, c2);
        assert!(c1.starts_with("g1-"));

        let id_v1 = SaveIdentity::new("default", "signed:sm", "lantern-watch", c1).unwrap();
        let id_v2 = id_v1.with_compatibility_id(c2).unwrap();
        assert_eq!(id_v1.adventure_family_hash(), id_v2.adventure_family_hash());
        assert_ne!(id_v1.namespace_hash(), id_v2.namespace_hash());

        // Missing or malformed required compatibility expectations must fail explicitly.
        assert!(matches!(
            CompatibilityExpectation::default().validate_strict(),
            Err(PersistenceError::InvalidCompatibility { .. })
        ));
        let bad_pad = CompatibilityExpectation {
            expected_world_id: Some(" lantern_watch ".to_owned()),
            expected_world_digest: Some("a".repeat(64)),
            expected_execution_profile_id: Some("tb-profile-v1".to_owned()),
        };
        assert!(matches!(
            bad_pad.validate_strict(),
            Err(PersistenceError::InvalidCompatibility { .. })
        ));
    }
}
