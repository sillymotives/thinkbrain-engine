//! Portable ThinkBrain persistence (`thinkbrain-persistence`).
//!
//! Owns save identity, canonical versioned save envelopes (`thinkbrain-save` v1),
//! crash-consistent alternating-generation autosave planning, manual slot semantics,
//! and host-independent storage contracts with zero platform or async-runtime dependencies.

#![forbid(unsafe_code)]

pub mod envelope;
pub mod error;
pub mod identity;
pub mod policy;
pub mod protocol;
pub mod store;
pub mod types;

pub use envelope::{
    CoreSnapshotHeader, DecodedEnvelopeOutcome, DecodedSave, EnvelopeMigrator, NoOpMigrator,
    SAVE_FORMAT, SAVE_SCHEMA_VERSION, SaveEnvelope, decode_portable_bytes,
    extract_core_snapshot_header,
};
pub use error::PersistenceError;
pub use identity::{
    DEFAULT_COMPATIBILITY_ID, DEFAULT_PROFILE_ID, MAX_IDENTITY_FIELD_BYTES, SaveIdentity,
    sha256_hex,
};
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
    fn canonical_envelope_is_byte_for_byte_deterministic_and_rejects_unknown_versions() {
        let id = SaveIdentity::new("default", "bundled", "lantern_watch", "1").unwrap();
        let policy = SavePolicy::default();
        let snap = sample_snapshot(3, "lantern_watch", &"a".repeat(64));

        let env1 = SaveEnvelope::build_v1(
            id.clone(),
            "Lantern Watch",
            "Parapet",
            1_700_000_000_000,
            1,
            1,
            2,
            &snap,
            BTreeMap::new(),
            &policy,
        )
        .unwrap();
        let env2 = SaveEnvelope::build_v1(
            id.clone(),
            "Lantern Watch",
            "Parapet",
            1_700_000_000_000,
            1,
            1,
            2,
            &snap,
            BTreeMap::new(),
            &policy,
        )
        .unwrap();

        let bytes1 = env1.to_canonical_bytes(&policy).unwrap();
        let bytes2 = env2.to_canonical_bytes(&policy).unwrap();
        assert_eq!(bytes1, bytes2);

        let decoded = decode_portable_bytes(
            &bytes1,
            &id,
            &CompatibilityExpectation {
                expected_world_id: Some("lantern_watch".to_owned()),
                expected_world_digest: Some("a".repeat(64)),
                expected_execution_profile_id: None,
            },
            &policy,
            &NoOpMigrator,
        );
        assert!(matches!(decoded, DecodedEnvelopeOutcome::Valid(_)));

        // Unknown future schema version -> UnsupportedFormat without data loss!
        let future_bytes = String::from_utf8(bytes1)
            .unwrap()
            .replace(r#""schema_version":1"#, r#""schema_version":99"#)
            .into_bytes();
        let future_out = decode_portable_bytes(
            &future_bytes,
            &id,
            &CompatibilityExpectation::default(),
            &policy,
            &NoOpMigrator,
        );
        assert!(matches!(
            future_out,
            DecodedEnvelopeOutcome::UnsupportedFormat {
                schema_version: 99,
                ..
            }
        ));
    }

    #[test]
    fn alternating_autosave_preserves_previous_generation_and_rejects_stale_writes() {
        let id = SaveIdentity::new("default", "bundled", "lantern_watch", "1").unwrap();
        let engine = PersistenceEngine::default();
        let compat = CompatibilityExpectation {
            expected_world_id: Some("lantern_watch".to_owned()),
            expected_world_digest: Some("a".repeat(64)),
            expected_execution_profile_id: Some("tb-profile-v1-test".to_owned()),
        };

        // Start empty
        let mut storage = StorageSnapshot::new();
        for k in engine.required_keys(&id).unwrap() {
            storage.insert(k, SlotReadOutcome::Missing);
        }

        // Gen 1 writes to autosave_a
        let PlanOutcome::Execute(tx1) = engine
            .plan_autosave(
                AutosaveRequest {
                    identity: id.clone(),
                    adventure_title: "Lantern Watch".to_owned(),
                    location_label: "Guardroom".to_owned(),
                    saved_at_ms: 1000,
                    write_seq: 1,
                    transcript_count: 1,
                    core_snapshot_bytes: sample_snapshot(1, "lantern_watch", &"a".repeat(64)),
                    extensions: BTreeMap::new(),
                    allow_replace_protected_autosave: false,
                },
                &storage,
                &compat,
            )
            .unwrap()
        else {
            panic!("expected Execute for gen 1");
        };
        let SaveOperation::WriteAtomic {
            key: k1, data: d1, ..
        } = &tx1.operations[0]
        else {
            panic!("expected WriteAtomic");
        };
        assert_eq!(k1.slot_name, "autosave_a");
        storage.insert(k1.clone(), SlotReadOutcome::Bytes(d1.clone()));

        // Gen 2 writes to autosave_b WITHOUT touching autosave_a!
        let PlanOutcome::Execute(tx2) = engine
            .plan_autosave(
                AutosaveRequest {
                    identity: id.clone(),
                    adventure_title: "Lantern Watch".to_owned(),
                    location_label: "Parapet".to_owned(),
                    saved_at_ms: 2000,
                    write_seq: 2,
                    transcript_count: 2,
                    core_snapshot_bytes: sample_snapshot(2, "lantern_watch", &"a".repeat(64)),
                    extensions: BTreeMap::new(),
                    allow_replace_protected_autosave: false,
                },
                &storage,
                &compat,
            )
            .unwrap()
        else {
            panic!("expected Execute for gen 2");
        };
        let SaveOperation::WriteAtomic {
            key: k2, data: d2, ..
        } = &tx2.operations[0]
        else {
            panic!("expected WriteAtomic");
        };
        assert_eq!(k2.slot_name, "autosave_b");
        assert!(tx2.preserves_previous_generation);
        storage.insert(k2.clone(), SlotReadOutcome::Bytes(d2.clone()));

        // Inspection resolves current = Gen 2 (step 2), previous = Gen 1 (step 1)
        let insp = engine.inspect(&id, &storage, &compat).unwrap();
        assert_eq!(insp.autosave.status, SaveStatus::Valid);
        assert_eq!(insp.autosave.metadata.as_ref().unwrap().step, 2);
        assert_eq!(insp.previous_autosave.status, SaveStatus::Valid);
        assert_eq!(insp.previous_autosave.metadata.as_ref().unwrap().step, 1);

        // Stale write_seq 1 or 2 is rejected!
        let stale = engine
            .plan_autosave(
                AutosaveRequest {
                    identity: id,
                    adventure_title: "Lantern Watch".to_owned(),
                    location_label: "Stale".to_owned(),
                    saved_at_ms: 1500,
                    write_seq: 2,
                    transcript_count: 1,
                    core_snapshot_bytes: sample_snapshot(1, "lantern_watch", &"a".repeat(64)),
                    extensions: BTreeMap::new(),
                    allow_replace_protected_autosave: false,
                },
                &storage,
                &compat,
            )
            .unwrap();
        assert!(matches!(
            stale,
            PlanOutcome::StaleSkipped {
                write_seq: 2,
                current_seq: 2
            }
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
