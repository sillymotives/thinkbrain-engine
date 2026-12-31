//! Portable ThinkBrain persistence foundation (`SAVE-001G/H`).
//!
//! Owns save identity, canonical namespace derivation, configurable save policies,
//! slot & status classification, and structured persistence errors with zero platform,
//! filesystem, or async-runtime dependencies.

#![forbid(unsafe_code)]

pub mod error;
pub mod identity;
pub mod policy;
pub mod types;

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
pub use types::{
    CompatibilityExpectation, PhysicalSlot, SaveKey, SaveMetadata, SaveSlot, SaveStatus,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_isolates_profile_publisher_adventure_and_compatibility() {
        let base = SaveIdentity::new("default", "signed:sm-key-1", "secret-that-wasnt", "1")
            .expect("valid base identity");
        let diff_profile = SaveIdentity::new("guest", "signed:sm-key-1", "secret-that-wasnt", "1")
            .expect("valid guest identity");
        let diff_publisher =
            SaveIdentity::new("default", "signed:other-key", "secret-that-wasnt", "1")
                .expect("valid other publisher");
        let diff_adventure = SaveIdentity::new("default", "signed:sm-key-1", "errata-clerk", "1")
            .expect("valid other adventure");
        let diff_compat = SaveIdentity::new("default", "signed:sm-key-1", "secret-that-wasnt", "2")
            .expect("valid v2 compat");

        let hashes = [
            base.namespace_hash(),
            diff_profile.namespace_hash(),
            diff_publisher.namespace_hash(),
            diff_adventure.namespace_hash(),
            diff_compat.namespace_hash(),
        ];
        for (i, a) in hashes.iter().enumerate() {
            assert_eq!(a.len(), 64);
            for (j, b) in hashes.iter().enumerate() {
                if i != j {
                    assert_ne!(a, b, "namespaces {i} and {j} must not collide");
                }
            }
        }
    }

    #[test]
    fn identity_rejects_empty_whitespace_and_path_traversal() {
        assert!(SaveIdentity::new("", "bundled", "lantern_watch", "1").is_err());
        assert!(SaveIdentity::new("default", "bundled", " lantern_watch", "1").is_err());
        assert!(SaveIdentity::new("default", "bundled", "../escape", "1").is_err());
        assert!(SaveIdentity::new("default", "bundled", "a/b", "1").is_err());
        assert!(SaveIdentity::new("default", "bundled", "bad\nline", "1").is_err());
    }

    #[test]
    fn default_policy_enumerates_alternating_autosaves_and_three_manual_slots() {
        let id = SaveIdentity::new("default", "bundled", "lantern_watch", "1").unwrap();
        let policy = SavePolicy::default();
        let keys = SaveKey::all_for_namespace(&id, &policy).unwrap();
        let names: Vec<&str> = keys.iter().map(|k| k.slot_name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "autosave_a",
                "autosave_b",
                "manual_1",
                "manual_2",
                "manual_3"
            ]
        );
        assert!(SaveKey::for_manual(&id, 0, &policy).is_err());
        assert!(SaveKey::for_manual(&id, 4, &policy).is_err());
    }

    #[test]
    fn temporarily_unavailable_and_auth_failure_are_protected_not_empty() {
        assert!(!SaveStatus::Empty.is_protected());
        assert!(!SaveStatus::Valid.is_protected());
        assert!(SaveStatus::Damaged.is_protected());
        assert!(SaveStatus::Incompatible.is_protected());
        assert!(SaveStatus::UnsupportedFormat.is_protected());
        assert!(SaveStatus::TemporarilyUnavailable.is_protected());
        assert!(SaveStatus::AuthenticationFailure.is_protected());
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
