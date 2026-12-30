//! Core portable persistence domain types: slots, keys, statuses, and metadata.

use crate::error::PersistenceError;
use crate::identity::{MAX_IDENTITY_FIELD_BYTES, SaveIdentity};
use crate::policy::SavePolicy;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Logical save slot within an adventure namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "index", rename_all = "snake_case")]
pub enum SaveSlot {
    /// Latest committed automatic checkpoint.
    Autosave,
    /// Previous known-good automatic checkpoint retained for crash/corruption recovery.
    PreviousAutosave,
    /// Player-controlled manual checkpoint (1-indexed: `1..=policy.manual_slot_count`).
    Manual(u16),
}

impl SaveSlot {
    /// True if this slot is a player-controlled manual slot.
    pub const fn is_manual(self) -> bool {
        matches!(self, Self::Manual(_))
    }

    /// Stable logical slot identifier for UI and diagnostics (never a filesystem path).
    pub fn logical_id(self) -> String {
        match self {
            Self::Autosave => "autosave".to_owned(),
            Self::PreviousAutosave => "previous_autosave".to_owned(),
            Self::Manual(n) => format!("slot_{n}"),
        }
    }
}

/// Physical storage bank for crash-consistent alternating autosaves and manual slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "bank", content = "index", rename_all = "snake_case")]
pub enum PhysicalSlot {
    AutosaveA,
    AutosaveB,
    Manual(u16),
}

impl PhysicalSlot {
    /// Deterministic portable key suffix used inside [`SaveKey`].
    pub fn key_name(self) -> String {
        match self {
            Self::AutosaveA => "autosave_a".to_owned(),
            Self::AutosaveB => "autosave_b".to_owned(),
            Self::Manual(n) => format!("manual_{n}"),
        }
    }

    /// Return the sibling alternating autosave bank, if this is an autosave bank.
    pub const fn other_autosave(self) -> Option<Self> {
        match self {
            Self::AutosaveA => Some(Self::AutosaveB),
            Self::AutosaveB => Some(Self::AutosaveA),
            Self::Manual(_) => None,
        }
    }
}

/// Opaque, filesystem-independent storage key passed across the host boundary.
///
/// Hosts map `(namespace_hash, slot_name)` to their native backend (app-private files,
/// IndexedDB keys, SQLite rows, OPFS handles, etc.) without ever parsing save internals.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SaveKey {
    pub namespace_hash: String,
    pub slot_name: String,
}

impl SaveKey {
    /// Derive the physical [`SaveKey`] for a validated [`SaveIdentity`] and [`PhysicalSlot`].
    pub fn for_physical(identity: &SaveIdentity, physical: PhysicalSlot) -> Self {
        Self {
            namespace_hash: identity.namespace_hash(),
            slot_name: physical.key_name(),
        }
    }

    /// Derive the physical [`SaveKey`] for a 1-indexed manual slot under `policy`.
    pub fn for_manual(
        identity: &SaveIdentity,
        slot: u16,
        policy: &SavePolicy,
    ) -> Result<Self, PersistenceError> {
        policy.validate_manual_slot(slot)?;
        Ok(Self::for_physical(identity, PhysicalSlot::Manual(slot)))
    }

    /// Enumerate all physical storage keys belonging to `identity` under `policy`.
    pub fn all_for_namespace(
        identity: &SaveIdentity,
        policy: &SavePolicy,
    ) -> Result<Vec<Self>, PersistenceError> {
        identity.validate()?;
        policy.validate()?;
        let ns = identity.namespace_hash();
        let mut keys = Vec::with_capacity(2 + usize::from(policy.manual_slot_count));
        keys.push(Self {
            namespace_hash: ns.clone(),
            slot_name: PhysicalSlot::AutosaveA.key_name(),
        });
        keys.push(Self {
            namespace_hash: ns.clone(),
            slot_name: PhysicalSlot::AutosaveB.key_name(),
        });
        for idx in 1..=policy.manual_slot_count {
            keys.push(Self {
                namespace_hash: ns.clone(),
                slot_name: PhysicalSlot::Manual(idx).key_name(),
            });
        }
        Ok(keys)
    }
}

impl fmt::Display for SaveKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.namespace_hash, self.slot_name)
    }
}

/// Authoritative status classification for an inspected save slot.
///
/// Invariant: `TemporarilyUnavailable` and `AuthenticationFailure` are NEVER conflated
/// with `Empty`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveStatus {
    /// Storage definitively reported no save present for this slot.
    Empty,
    /// Authenticated, parsed, schema-supported, and compatible with the target adventure.
    Valid,
    /// Bytes exist but are truncated, corrupted, malformed, or exceed safety bounds.
    Damaged,
    /// Valid envelope, but belongs to an incompatible adventure, world digest, or profile.
    Incompatible,
    /// Host storage backend could not be reached right now (never treated as empty).
    TemporarilyUnavailable,
    /// Host authentication/decryption or key verification failed.
    AuthenticationFailure,
    /// Valid envelope structure using a newer or unknown save format/schema version.
    UnsupportedFormat,
}

impl SaveStatus {
    /// True when the slot holds non-empty data that must be protected against silent overwrite.
    pub const fn is_protected(self) -> bool {
        matches!(
            self,
            Self::Damaged
                | Self::Incompatible
                | Self::UnsupportedFormat
                | Self::AuthenticationFailure
                | Self::TemporarilyUnavailable
        )
    }
}

/// Canonical, presentation-ready metadata stored alongside a gameplay snapshot.
///
/// Fields are sorted lexicographically to guarantee deterministic JSON output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveMetadata {
    pub adventure_title: String,
    pub ended: bool,
    pub execution_profile_id: String,
    pub generation: u64,
    pub location_label: String,
    pub saved_at_ms: u64,
    pub step: u64,
    pub transcript_count: u32,
    pub world_digest: String,
    pub world_id: String,
    pub write_seq: u64,
}

/// Compatibility criteria supplied by the host or compiled world during read-only inspection.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompatibilityExpectation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_world_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_world_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_execution_profile_id: Option<String>,
}

impl CompatibilityExpectation {
    /// Build an exact compatibility expectation directly from a compiled Core world.
    pub fn from_compiled_world(world: &thinkbrain_core::CompiledWorld) -> Self {
        Self {
            expected_world_id: Some(world.world_id().to_owned()),
            expected_world_digest: Some(world.world_digest().to_owned()),
            expected_execution_profile_id: Some(world.execution_profile_id()),
        }
    }

    /// Validate that all three authoritative Core compatibility fields are present and well-formed.
    ///
    /// Rejects missing, empty, padded, oversized, or control-character-bearing expectations
    /// explicitly so hosts can never silently bypass compatibility checks.
    pub fn validate_strict(&self) -> Result<(), PersistenceError> {
        validate_required_compat_field("expected_world_id", self.expected_world_id.as_deref())?;
        validate_required_compat_field(
            "expected_world_digest",
            self.expected_world_digest.as_deref(),
        )?;
        validate_required_compat_field(
            "expected_execution_profile_id",
            self.expected_execution_profile_id.as_deref(),
        )?;
        Ok(())
    }

    /// Derive the deterministic gameplay compatibility lineage ID for this expectation.
    pub fn gameplay_compatibility_id(&self) -> Result<String, PersistenceError> {
        self.validate_strict()?;
        SaveIdentity::gameplay_compatibility_id(
            self.expected_world_digest.as_deref().unwrap_or_default(),
            self.expected_execution_profile_id
                .as_deref()
                .unwrap_or_default(),
        )
    }
}

fn validate_required_compat_field(
    field: &str,
    value: Option<&str>,
) -> Result<(), PersistenceError> {
    let Some(v) = value else {
        return Err(PersistenceError::InvalidCompatibility {
            field: field.to_owned(),
            reason: "required compatibility field is missing".to_owned(),
        });
    };
    if v.is_empty() {
        return Err(PersistenceError::InvalidCompatibility {
            field: field.to_owned(),
            reason: "must not be empty".to_owned(),
        });
    }
    if v.len() > MAX_IDENTITY_FIELD_BYTES {
        return Err(PersistenceError::InvalidCompatibility {
            field: field.to_owned(),
            reason: format!("exceeds {MAX_IDENTITY_FIELD_BYTES} bytes"),
        });
    }
    if v.trim() != v || v.chars().any(|c| c.is_control() || c == '\0') {
        return Err(PersistenceError::InvalidCompatibility {
            field: field.to_owned(),
            reason: "must not contain leading/trailing whitespace or control characters".to_owned(),
        });
    }
    Ok(())
}
