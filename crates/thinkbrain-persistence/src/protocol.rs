//! Pure Rust operation-planning persistence protocol and synchronous [`SaveManager`] driver.
//!
//! Uses an alternating dual-bank autosave protocol (`autosave_a` / `autosave_b`) with
//! monotonic generation numbers so every autosave commits in a single atomic host write
//! while preserving the previous known-good generation across any crash boundary.

use crate::envelope::{
    DecodedEnvelopeOutcome, DecodedSave, EnvelopeMigrator, NoOpMigrator, SaveEnvelope,
    decode_portable_bytes,
};
use crate::error::PersistenceError;
use crate::identity::{SaveIdentity, sha256_hex};
use crate::policy::SavePolicy;
use crate::store::{SaveStore, SlotReadOutcome, StorageSnapshot, StoreError};
use crate::types::{
    CompatibilityExpectation, PhysicalSlot, SaveKey, SaveMetadata, SaveSlot, SaveStatus,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Side-effect-free inspection result for a single logical save slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotInspection {
    pub slot: SaveSlot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physical_slot: Option<PhysicalSlot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<SaveKey>,
    pub status: SaveStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metadata: Option<SaveMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_sha256: Option<String>,
    pub size_bytes: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsupported_schema_version: Option<u32>,
}

/// Complete side-effect-free inspection of an adventure namespace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamespaceInspection {
    pub identity: SaveIdentity,
    pub autosave: SlotInspection,
    pub previous_autosave: SlotInspection,
    pub manual_slots: Vec<SlotInspection>,
    pub autosave_a: SlotInspection,
    pub autosave_b: SlotInspection,
    pub highest_generation: u64,
    pub highest_write_seq: u64,
}

impl NamespaceInspection {
    /// True if any slot in this namespace contains non-empty or protected save data.
    pub fn has_any_save_data(&self) -> bool {
        self.autosave.status != SaveStatus::Empty
            || self.previous_autosave.status != SaveStatus::Empty
            || self
                .manual_slots
                .iter()
                .any(|s| s.status != SaveStatus::Empty)
    }

    /// Number of manual slots currently holding non-empty data.
    pub fn occupied_manual_count(&self) -> usize {
        self.manual_slots
            .iter()
            .filter(|s| s.status != SaveStatus::Empty)
            .count()
    }
}

/// Input parameters for planning an automatic checkpoint write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutosaveRequest {
    pub identity: SaveIdentity,
    pub adventure_title: String,
    pub location_label: String,
    pub saved_at_ms: u64,
    pub write_seq: u64,
    pub transcript_count: u32,
    pub core_snapshot_bytes: Vec<u8>,
    pub extensions: BTreeMap<String, Value>,
    /// Must stay `false` during normal gameplay so incompatible/unsupported saves are
    /// never silently clobbered. Set `true` only after explicit player "Start fresh" consent.
    pub allow_replace_protected_autosave: bool,
}

/// Input parameters for planning a manual slot save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualSaveRequest {
    pub identity: SaveIdentity,
    pub slot: u16,
    pub adventure_title: String,
    pub location_label: String,
    pub saved_at_ms: u64,
    pub write_seq: u64,
    pub transcript_count: u32,
    pub core_snapshot_bytes: Vec<u8>,
    pub extensions: BTreeMap<String, Value>,
    /// Expected SHA-256 content digest of the existing valid save shown to the player
    /// in the overwrite confirmation prompt.
    pub expected_existing_digest: Option<String>,
    /// Must be `true` to overwrite an occupied valid slot.
    pub overwrite_confirmed: bool,
}

/// Atomic storage precondition verified by the host immediately before executing `WriteAtomic`.
///
/// Closes the planning-to-commit window against dual-adapter races, stale overwrite
/// confirmations, and delayed plans overtaking a newer committed generation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "sha256", rename_all = "snake_case")]
pub enum WritePrecondition {
    /// Target key must currently be absent (empty).
    MustBeAbsent,
    /// Target key must currently hold portable bytes matching this lowercase SHA-256 hex digest.
    MustMatchSha256(String),
    /// Target key held unreadable/unauthenticated bytes at inspection time; may only be replaced
    /// if it has not been concurrently replaced with valid readable bytes.
    ReplaceUnreadable,
}

/// Atomic storage operation emitted by [`PersistenceEngine`] for host execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum SaveOperation {
    WriteAtomic {
        key: SaveKey,
        data: Vec<u8>,
        content_sha256: String,
        target_slot: SaveSlot,
        generation: u64,
        write_seq: u64,
        precondition: WritePrecondition,
    },
    Remove {
        key: SaveKey,
        target_slot: SaveSlot,
    },
}

/// Host execution result for a single [`SaveOperation`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", content = "error", rename_all = "snake_case")]
pub enum OperationResult {
    Ok,
    Failed(StoreError),
}

/// Planned save transaction returned to the host for synchronous or asynchronous execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveTransaction {
    pub identity: SaveIdentity,
    pub target_slot: Option<SaveSlot>,
    pub operations: Vec<SaveOperation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resulting_metadata: Option<SaveMetadata>,
    pub preserves_previous_generation: bool,
}

/// Result of preparing/planning a storage mutation (strictly separated from execution).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum PlanOutcome {
    /// Host should execute `transaction.operations` in order and report results via `commit_transaction`.
    Execute(SaveTransaction),
    /// A newer committed write sequence already exists; no host write should occur.
    StaleSkipped { write_seq: u64, current_seq: u64 },
    /// Existing valid save requires explicit user confirmation before replacement.
    ConfirmationRequired {
        existing: SlotInspection,
        expected_digest: String,
    },
    /// Operation cannot proceed safely; existing state remains untouched.
    Blocked { error: PersistenceError },
}

/// Authoritative post-execution outcome determined by Rust from host [`OperationResult`]s.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum CommitOutcome {
    Committed {
        slot: SaveSlot,
        key: SaveKey,
        content_sha256: String,
        size_bytes: usize,
        generation: u64,
        write_seq: u64,
    },
    Deleted {
        keys_removed: usize,
    },
    /// One or more operations completed before a subsequent operation failed (e.g. partial deletion).
    PartialFailure {
        completed_operations: usize,
        total_operations: usize,
        error: PersistenceError,
        previous_preserved: bool,
    },
    PreservedOnFailure {
        error: PersistenceError,
        previous_preserved: bool,
    },
}

/// Pure, stateless persistence planner implementing all ThinkBrain save rules.
#[derive(Debug, Clone, Default)]
pub struct PersistenceEngine {
    policy: SavePolicy,
}

impl PersistenceEngine {
    pub fn new(policy: SavePolicy) -> Result<Self, PersistenceError> {
        policy.validate()?;
        Ok(Self { policy })
    }

    pub fn policy(&self) -> &SavePolicy {
        &self.policy
    }

    /// Return all physical keys the host must read before calling `inspect` or planning.
    pub fn required_keys(&self, identity: &SaveIdentity) -> Result<Vec<SaveKey>, PersistenceError> {
        SaveKey::all_for_namespace(identity, &self.policy)
    }

    /// Decode a single physical key's raw outcome into an authoritative [`SlotInspection`]
    /// and optional [`DecodedSave`]. Strictly side-effect free.
    pub(crate) fn inspect_physical_key(
        &self,
        identity: &SaveIdentity,
        slot: SaveSlot,
        physical: PhysicalSlot,
        snapshot: &StorageSnapshot,
        compatibility: &CompatibilityExpectation,
        migrator: &dyn EnvelopeMigrator,
    ) -> (SlotInspection, Option<DecodedSave>) {
        let key = SaveKey::for_physical(identity, physical);
        match snapshot.get(&key) {
            SlotReadOutcome::Missing => (
                SlotInspection {
                    slot,
                    physical_slot: Some(physical),
                    key: Some(key),
                    status: SaveStatus::Empty,
                    metadata: None,
                    content_sha256: None,
                    size_bytes: 0,
                    reason: None,
                    unsupported_schema_version: None,
                },
                None,
            ),
            SlotReadOutcome::AuthenticationFailure(reason) => (
                SlotInspection {
                    slot,
                    physical_slot: Some(physical),
                    key: Some(key),
                    status: SaveStatus::AuthenticationFailure,
                    metadata: None,
                    content_sha256: None,
                    size_bytes: 0,
                    reason: Some(reason),
                    unsupported_schema_version: None,
                },
                None,
            ),
            SlotReadOutcome::KeyUnavailable(reason) => (
                SlotInspection {
                    slot,
                    physical_slot: Some(physical),
                    key: Some(key),
                    status: SaveStatus::AuthenticationFailure,
                    metadata: None,
                    content_sha256: None,
                    size_bytes: 0,
                    reason: Some(format!("host key unavailable: {reason}")),
                    unsupported_schema_version: None,
                },
                None,
            ),
            SlotReadOutcome::TemporarilyUnavailable(reason) => (
                SlotInspection {
                    slot,
                    physical_slot: Some(physical),
                    key: Some(key),
                    status: SaveStatus::TemporarilyUnavailable,
                    metadata: None,
                    content_sha256: None,
                    size_bytes: 0,
                    reason: Some(reason),
                    unsupported_schema_version: None,
                },
                None,
            ),
            SlotReadOutcome::Bytes(raw) => {
                match decode_portable_bytes(&raw, identity, compatibility, &self.policy, migrator) {
                    DecodedEnvelopeOutcome::Valid(decoded) => (
                        SlotInspection {
                            slot,
                            physical_slot: Some(physical),
                            key: Some(key),
                            status: SaveStatus::Valid,
                            metadata: Some(decoded.envelope.metadata.clone()),
                            content_sha256: Some(decoded.content_sha256.clone()),
                            size_bytes: decoded.size_bytes,
                            reason: None,
                            unsupported_schema_version: None,
                        },
                        Some(decoded),
                    ),
                    DecodedEnvelopeOutcome::UnsupportedFormat {
                        schema_version,
                        content_sha256,
                        size_bytes,
                        reason,
                        ..
                    } => (
                        SlotInspection {
                            slot,
                            physical_slot: Some(physical),
                            key: Some(key),
                            status: SaveStatus::UnsupportedFormat,
                            metadata: None,
                            content_sha256: Some(content_sha256),
                            size_bytes,
                            reason: Some(reason),
                            unsupported_schema_version: Some(schema_version),
                        },
                        None,
                    ),
                    DecodedEnvelopeOutcome::Incompatible {
                        metadata,
                        content_sha256,
                        size_bytes,
                        reason,
                    } => (
                        SlotInspection {
                            slot,
                            physical_slot: Some(physical),
                            key: Some(key),
                            status: SaveStatus::Incompatible,
                            metadata,
                            content_sha256: Some(content_sha256),
                            size_bytes,
                            reason: Some(reason),
                            unsupported_schema_version: None,
                        },
                        None,
                    ),
                    DecodedEnvelopeOutcome::Damaged {
                        content_sha256,
                        size_bytes,
                        reason,
                    } => (
                        SlotInspection {
                            slot,
                            physical_slot: Some(physical),
                            key: Some(key),
                            status: SaveStatus::Damaged,
                            metadata: None,
                            content_sha256: Some(content_sha256),
                            size_bytes,
                            reason: Some(reason),
                            unsupported_schema_version: None,
                        },
                        None,
                    ),
                }
            }
        }
    }

    /// Perform a strictly side-effect-free inspection of all slots in `identity`.
    pub fn inspect(
        &self,
        identity: &SaveIdentity,
        snapshot: &StorageSnapshot,
        compatibility: &CompatibilityExpectation,
    ) -> Result<NamespaceInspection, PersistenceError> {
        self.inspect_with_migrator(identity, snapshot, compatibility, &NoOpMigrator)
    }

    /// Side-effect-free inspection using a custom [`EnvelopeMigrator`].
    pub fn inspect_with_migrator(
        &self,
        identity: &SaveIdentity,
        snapshot: &StorageSnapshot,
        compatibility: &CompatibilityExpectation,
        migrator: &dyn EnvelopeMigrator,
    ) -> Result<NamespaceInspection, PersistenceError> {
        identity.validate()?;
        compatibility.validate_strict()?;
        let (insp_a, _) = self.inspect_physical_key(
            identity,
            SaveSlot::Autosave,
            PhysicalSlot::AutosaveA,
            snapshot,
            compatibility,
            migrator,
        );
        let (insp_b, _) = self.inspect_physical_key(
            identity,
            SaveSlot::Autosave,
            PhysicalSlot::AutosaveB,
            snapshot,
            compatibility,
            migrator,
        );

        let (autosave, previous_autosave) = resolve_autosave_pair(&insp_a, &insp_b);

        let mut manual_slots = Vec::with_capacity(usize::from(self.policy.manual_slot_count));
        for idx in 1..=self.policy.manual_slot_count {
            let (insp, _) = self.inspect_physical_key(
                identity,
                SaveSlot::Manual(idx),
                PhysicalSlot::Manual(idx),
                snapshot,
                compatibility,
                migrator,
            );
            manual_slots.push(insp);
        }

        let mut highest_generation = 0u64;
        let mut highest_write_seq = 0u64;
        for bank in [&insp_a, &insp_b] {
            if let Some(m) = &bank.metadata {
                highest_generation = highest_generation.max(m.generation);
                highest_write_seq = highest_write_seq.max(m.write_seq);
            }
        }

        Ok(NamespaceInspection {
            identity: identity.clone(),
            autosave,
            previous_autosave,
            manual_slots,
            autosave_a: insp_a,
            autosave_b: insp_b,
            highest_generation,
            highest_write_seq,
        })
    }

    /// Load and decode a specific logical slot from a [`StorageSnapshot`].
    pub fn decode_logical_slot(
        &self,
        identity: &SaveIdentity,
        slot: SaveSlot,
        snapshot: &StorageSnapshot,
        compatibility: &CompatibilityExpectation,
    ) -> Result<DecodedSave, PersistenceError> {
        identity.validate()?;
        let insp = self.inspect(identity, snapshot, compatibility)?;
        let target_insp = match slot {
            SaveSlot::Autosave => insp.autosave,
            SaveSlot::PreviousAutosave => insp.previous_autosave,
            SaveSlot::Manual(n) => {
                self.policy.validate_manual_slot(n)?;
                insp.manual_slots[usize::from(n - 1)].clone()
            }
        };
        match target_insp.status {
            SaveStatus::Valid => {
                let phys =
                    target_insp
                        .physical_slot
                        .ok_or_else(|| PersistenceError::DamagedEnvelope {
                            reason: "valid slot missing physical key".to_owned(),
                        })?;
                let (_, decoded) = self.inspect_physical_key(
                    identity,
                    slot,
                    phys,
                    snapshot,
                    compatibility,
                    &NoOpMigrator,
                );
                decoded.ok_or_else(|| PersistenceError::DamagedEnvelope {
                    reason: "slot could not be decoded".to_owned(),
                })
            }
            SaveStatus::Empty => Err(PersistenceError::DamagedEnvelope {
                reason: format!("slot {} is empty", slot.logical_id()),
            }),
            SaveStatus::Incompatible => Err(PersistenceError::Incompatible {
                reason: target_insp
                    .reason
                    .unwrap_or_else(|| "incompatible save".to_owned()),
            }),
            SaveStatus::UnsupportedFormat => Err(PersistenceError::UnsupportedFormat {
                format: crate::envelope::SAVE_FORMAT.to_owned(),
                schema_version: target_insp.unsupported_schema_version.unwrap_or(0),
                reason: target_insp
                    .reason
                    .unwrap_or_else(|| "unsupported save version".to_owned()),
            }),
            SaveStatus::AuthenticationFailure => Err(PersistenceError::AuthenticationFailure {
                reason: target_insp
                    .reason
                    .unwrap_or_else(|| "authentication failed".to_owned()),
            }),
            SaveStatus::TemporarilyUnavailable => Err(PersistenceError::TemporarilyUnavailable {
                reason: target_insp
                    .reason
                    .unwrap_or_else(|| "storage temporarily unavailable".to_owned()),
            }),
            SaveStatus::Damaged => Err(PersistenceError::DamagedEnvelope {
                reason: target_insp
                    .reason
                    .unwrap_or_else(|| "damaged save".to_owned()),
            }),
        }
    }

    /// Plan a crash-consistent alternating-generation autosave transaction.
    pub fn plan_autosave(
        &self,
        req: AutosaveRequest,
        snapshot: &StorageSnapshot,
        compatibility: &CompatibilityExpectation,
    ) -> Result<PlanOutcome, PersistenceError> {
        req.identity.validate()?;
        let insp = self.inspect(&req.identity, snapshot, compatibility)?;

        // Never treat temporarily unavailable storage or host key outage as empty.
        if matches!(insp.autosave_a.status, SaveStatus::TemporarilyUnavailable)
            || matches!(insp.autosave_b.status, SaveStatus::TemporarilyUnavailable)
        {
            return Ok(PlanOutcome::Blocked {
                error: PersistenceError::TemporarilyUnavailable {
                    reason: insp
                        .autosave_a
                        .reason
                        .or(insp.autosave_b.reason)
                        .unwrap_or_else(|| "storage temporarily unavailable".to_owned()),
                },
            });
        }
        if !req.allow_replace_protected_autosave {
            for bank in [&insp.autosave_a, &insp.autosave_b] {
                if matches!(
                    bank.status,
                    SaveStatus::Incompatible | SaveStatus::UnsupportedFormat
                ) {
                    return Ok(PlanOutcome::Blocked {
                        error: PersistenceError::ProtectedSlot {
                            reason: bank.reason.clone().unwrap_or_else(|| {
                                "existing autosave is incompatible or unsupported; refusing silent overwrite".to_owned()
                            }),
                        },
                    });
                }
            }
        }

        // Reject counter overflow explicitly before staleness checks so u64::MAX never saturates.
        if insp.highest_write_seq == u64::MAX {
            return Err(PersistenceError::SequenceOverflow {
                field: "write_seq".to_owned(),
                current: u64::MAX,
            });
        }

        // Stale-write protection: never allow an older sequence to overwrite newer progress.
        if req.write_seq <= insp.highest_write_seq && insp.highest_write_seq > 0 {
            return Ok(PlanOutcome::StaleSkipped {
                write_seq: req.write_seq,
                current_seq: insp.highest_write_seq,
            });
        }

        // Select the alternating physical bank that does NOT hold the current valid generation!
        let (target_bank, preserves_previous) = select_next_autosave_bank(&insp);
        let next_generation = insp.highest_generation.checked_add(1).ok_or_else(|| {
            PersistenceError::SequenceOverflow {
                field: "generation".to_owned(),
                current: insp.highest_generation,
            }
        })?;
        let target_insp = match target_bank {
            PhysicalSlot::AutosaveA => &insp.autosave_a,
            PhysicalSlot::AutosaveB => &insp.autosave_b,
            PhysicalSlot::Manual(_) => &insp.autosave_a,
        };
        let precondition = precondition_for_inspection(target_insp);

        let envelope = SaveEnvelope::build_v1(
            req.identity.clone(),
            req.adventure_title,
            req.location_label,
            req.saved_at_ms,
            next_generation,
            req.write_seq,
            req.transcript_count,
            &req.core_snapshot_bytes,
            req.extensions,
            &self.policy,
        )?;
        verify_envelope_matches_compatibility(&envelope, compatibility)?;
        let data = envelope.to_canonical_bytes(&self.policy)?;
        let content_sha256 = sha256_hex(&data);
        let key = SaveKey::for_physical(&req.identity, target_bank);

        Ok(PlanOutcome::Execute(SaveTransaction {
            identity: req.identity,
            target_slot: Some(SaveSlot::Autosave),
            operations: vec![SaveOperation::WriteAtomic {
                key,
                data,
                content_sha256,
                target_slot: SaveSlot::Autosave,
                generation: next_generation,
                write_seq: req.write_seq,
                precondition,
            }],
            resulting_metadata: Some(envelope.metadata),
            preserves_previous_generation: preserves_previous,
        }))
    }

    /// Plan a player-controlled manual slot save with overwrite eligibility & TOCTOU guards.
    pub fn plan_manual_save(
        &self,
        req: ManualSaveRequest,
        snapshot: &StorageSnapshot,
        compatibility: &CompatibilityExpectation,
    ) -> Result<PlanOutcome, PersistenceError> {
        req.identity.validate()?;
        compatibility.validate_strict()?;
        self.policy.validate_manual_slot(req.slot)?;

        let slot = SaveSlot::Manual(req.slot);
        let physical = PhysicalSlot::Manual(req.slot);
        let (existing, _) = self.inspect_physical_key(
            &req.identity,
            slot,
            physical,
            snapshot,
            compatibility,
            &NoOpMigrator,
        );

        match existing.status {
            SaveStatus::Empty => {}
            SaveStatus::Valid => {
                let current_digest = existing.content_sha256.clone().unwrap_or_default();
                if !req.overwrite_confirmed {
                    return Ok(PlanOutcome::ConfirmationRequired {
                        existing,
                        expected_digest: current_digest,
                    });
                }
                if let Some(expected) = &req.expected_existing_digest
                    && *expected != current_digest
                {
                    return Ok(PlanOutcome::Blocked {
                        error: PersistenceError::DigestMismatch {
                            expected: expected.clone(),
                            actual: current_digest,
                        },
                    });
                }
            }
            SaveStatus::TemporarilyUnavailable => {
                return Ok(PlanOutcome::Blocked {
                    error: PersistenceError::TemporarilyUnavailable {
                        reason: existing
                            .reason
                            .unwrap_or_else(|| "storage temporarily unavailable".to_owned()),
                    },
                });
            }
            SaveStatus::AuthenticationFailure => {
                return Ok(PlanOutcome::Blocked {
                    error: PersistenceError::AuthenticationFailure {
                        reason: existing
                            .reason
                            .unwrap_or_else(|| "slot authentication failed".to_owned()),
                    },
                });
            }
            SaveStatus::Damaged | SaveStatus::Incompatible | SaveStatus::UnsupportedFormat => {
                return Ok(PlanOutcome::Blocked {
                    error: PersistenceError::ProtectedSlot {
                        reason: format!(
                            "cannot overwrite {:?} manual slot without explicit deletion first",
                            existing.status
                        ),
                    },
                });
            }
        }

        let next_generation =
            match existing.metadata.as_ref() {
                None => 1,
                Some(m) => m.generation.checked_add(1).ok_or_else(|| {
                    PersistenceError::SequenceOverflow {
                        field: "generation".to_owned(),
                        current: m.generation,
                    }
                })?,
            };
        let precondition = precondition_for_inspection(&existing);

        let envelope = SaveEnvelope::build_v1(
            req.identity.clone(),
            req.adventure_title,
            req.location_label,
            req.saved_at_ms,
            next_generation,
            req.write_seq,
            req.transcript_count,
            &req.core_snapshot_bytes,
            req.extensions,
            &self.policy,
        )?;
        verify_envelope_matches_compatibility(&envelope, compatibility)?;
        let data = envelope.to_canonical_bytes(&self.policy)?;
        let content_sha256 = sha256_hex(&data);
        let key = SaveKey::for_physical(&req.identity, physical);

        Ok(PlanOutcome::Execute(SaveTransaction {
            identity: req.identity,
            target_slot: Some(slot),
            operations: vec![SaveOperation::WriteAtomic {
                key,
                data,
                content_sha256,
                target_slot: slot,
                generation: next_generation,
                write_seq: req.write_seq,
                precondition,
            }],
            resulting_metadata: Some(envelope.metadata),
            preserves_previous_generation: false,
        }))
    }

    /// Plan explicit deletion of a single save slot (with optional TOCTOU digest guard).
    pub fn plan_delete_slot(
        &self,
        identity: &SaveIdentity,
        slot: SaveSlot,
        expected_digest: Option<&str>,
        confirmed: bool,
        snapshot: &StorageSnapshot,
        compatibility: &CompatibilityExpectation,
    ) -> Result<PlanOutcome, PersistenceError> {
        identity.validate()?;
        let insp = self.inspect(identity, snapshot, compatibility)?;
        let target = match slot {
            SaveSlot::Autosave => insp.autosave,
            SaveSlot::PreviousAutosave => insp.previous_autosave,
            SaveSlot::Manual(n) => {
                self.policy.validate_manual_slot(n)?;
                insp.manual_slots[usize::from(n - 1)].clone()
            }
        };
        if target.status == SaveStatus::Empty {
            return Ok(PlanOutcome::Execute(SaveTransaction {
                identity: identity.clone(),
                target_slot: Some(slot),
                operations: Vec::new(),
                resulting_metadata: None,
                preserves_previous_generation: true,
            }));
        }
        if target.status == SaveStatus::TemporarilyUnavailable {
            return Ok(PlanOutcome::Blocked {
                error: PersistenceError::TemporarilyUnavailable {
                    reason: target
                        .reason
                        .unwrap_or_else(|| "storage temporarily unavailable".to_owned()),
                },
            });
        }
        if !confirmed {
            return Ok(PlanOutcome::ConfirmationRequired {
                expected_digest: target.content_sha256.clone().unwrap_or_default(),
                existing: target,
            });
        }
        if let (Some(exp), Some(actual)) = (expected_digest, target.content_sha256.as_deref())
            && !exp.is_empty()
            && exp != actual
        {
            return Ok(PlanOutcome::Blocked {
                error: PersistenceError::DigestMismatch {
                    expected: exp.to_owned(),
                    actual: actual.to_owned(),
                },
            });
        }
        let Some(key) = target.key else {
            return Ok(PlanOutcome::Blocked {
                error: PersistenceError::InvalidTransaction {
                    reason: "target slot has no physical storage key".to_owned(),
                },
            });
        };
        Ok(PlanOutcome::Execute(SaveTransaction {
            identity: identity.clone(),
            target_slot: Some(slot),
            operations: vec![SaveOperation::Remove {
                key,
                target_slot: slot,
            }],
            resulting_metadata: None,
            preserves_previous_generation: true,
        }))
    }

    /// Plan explicit deletion of all save keys in an adventure namespace (e.g., player
    /// confirmed "Remove adventure and delete saves").
    pub fn plan_delete_namespace(
        &self,
        identity: &SaveIdentity,
        confirmed: bool,
    ) -> Result<PlanOutcome, PersistenceError> {
        identity.validate()?;
        if !confirmed {
            return Ok(PlanOutcome::Blocked {
                error: PersistenceError::InvalidTransaction {
                    reason: "namespace deletion requires explicit confirmation".to_owned(),
                },
            });
        }
        let keys = self.required_keys(identity)?;
        let ops = keys
            .into_iter()
            .map(|key| {
                let target_slot = if key.slot_name.starts_with("manual_") {
                    let idx = key
                        .slot_name
                        .trim_start_matches("manual_")
                        .parse::<u16>()
                        .unwrap_or(1);
                    SaveSlot::Manual(idx)
                } else {
                    SaveSlot::Autosave
                };
                SaveOperation::Remove { key, target_slot }
            })
            .collect();
        Ok(PlanOutcome::Execute(SaveTransaction {
            identity: identity.clone(),
            target_slot: None,
            operations: ops,
            resulting_metadata: None,
            preserves_previous_generation: false,
        }))
    }

    /// Evaluate the host's execution results for a planned [`SaveTransaction`] and
    /// determine the authoritative logical outcome.
    pub fn commit_transaction(
        &self,
        tx: &SaveTransaction,
        results: &[OperationResult],
    ) -> CommitOutcome {
        if results.len() != tx.operations.len() {
            return CommitOutcome::PreservedOnFailure {
                error: PersistenceError::InvalidTransaction {
                    reason: format!(
                        "expected {} operation results, received {}",
                        tx.operations.len(),
                        results.len()
                    ),
                },
                previous_preserved: tx.preserves_previous_generation,
            };
        }
        if tx.operations.is_empty() {
            return CommitOutcome::Deleted { keys_removed: 0 };
        }
        let mut completed_operations = 0usize;
        for res in results {
            match res {
                OperationResult::Ok => {
                    completed_operations += 1;
                }
                OperationResult::Failed(err) => {
                    if completed_operations > 0 {
                        return CommitOutcome::PartialFailure {
                            completed_operations,
                            total_operations: tx.operations.len(),
                            error: PersistenceError::from(err.clone()),
                            previous_preserved: tx.preserves_previous_generation,
                        };
                    }
                    return CommitOutcome::PreservedOnFailure {
                        error: PersistenceError::from(err.clone()),
                        previous_preserved: tx.preserves_previous_generation,
                    };
                }
            }
        }
        if let Some(SaveOperation::WriteAtomic {
            key,
            data,
            content_sha256,
            target_slot,
            generation,
            write_seq,
            ..
        }) = tx.operations.last()
        {
            return CommitOutcome::Committed {
                slot: *target_slot,
                key: key.clone(),
                content_sha256: content_sha256.clone(),
                size_bytes: data.len(),
                generation: *generation,
                write_seq: *write_seq,
            };
        }
        CommitOutcome::Deleted {
            keys_removed: tx.operations.len(),
        }
    }
}

/// Resolve physical alternating banks `(autosave_a, autosave_b)` into logical
/// `(current_autosave, previous_autosave)` deterministically.
fn resolve_autosave_pair(
    a: &SlotInspection,
    b: &SlotInspection,
) -> (SlotInspection, SlotInspection) {
    let empty_prev = || SlotInspection {
        slot: SaveSlot::PreviousAutosave,
        physical_slot: None,
        key: None,
        status: SaveStatus::Empty,
        metadata: None,
        content_sha256: None,
        size_bytes: 0,
        reason: None,
        unsupported_schema_version: None,
    };
    let as_current = |s: &SlotInspection| {
        let mut c = s.clone();
        c.slot = SaveSlot::Autosave;
        c
    };
    let as_prev = |s: &SlotInspection| {
        let mut p = s.clone();
        p.slot = SaveSlot::PreviousAutosave;
        p
    };

    // Any TemporarilyUnavailable takes precedence so outage is NEVER mistaken for Empty.
    if a.status == SaveStatus::TemporarilyUnavailable {
        return (as_current(a), as_prev(b));
    }
    if b.status == SaveStatus::TemporarilyUnavailable {
        return (as_current(b), as_prev(a));
    }

    match (a.status, b.status) {
        (SaveStatus::Empty, SaveStatus::Empty) => (as_current(a), empty_prev()),
        (SaveStatus::Valid, SaveStatus::Empty) => (as_current(a), empty_prev()),
        (SaveStatus::Empty, SaveStatus::Valid) => (as_current(b), empty_prev()),
        (SaveStatus::Valid, SaveStatus::Valid) => {
            let gen_a = a.metadata.as_ref().map_or(0, |m| m.generation);
            let gen_b = b.metadata.as_ref().map_or(0, |m| m.generation);
            let seq_a = a.metadata.as_ref().map_or(0, |m| m.write_seq);
            let seq_b = b.metadata.as_ref().map_or(0, |m| m.write_seq);
            if (gen_a, seq_a) >= (gen_b, seq_b) {
                (as_current(a), as_prev(b))
            } else {
                (as_current(b), as_prev(a))
            }
        }
        // One valid and one damaged/auth-failed: surface damaged as current and valid as
        // previous so the recovery engine explicitly offers recovery instead of hiding damage.
        (SaveStatus::Valid, SaveStatus::Damaged | SaveStatus::AuthenticationFailure) => {
            (as_current(b), as_prev(a))
        }
        (SaveStatus::Damaged | SaveStatus::AuthenticationFailure, SaveStatus::Valid) => {
            (as_current(a), as_prev(b))
        }
        // Incompatible / UnsupportedFormat: preserve as current without silent clobber.
        (SaveStatus::Incompatible | SaveStatus::UnsupportedFormat, SaveStatus::Empty) => {
            (as_current(a), empty_prev())
        }
        (SaveStatus::Empty, SaveStatus::Incompatible | SaveStatus::UnsupportedFormat) => {
            (as_current(b), empty_prev())
        }
        (SaveStatus::Incompatible | SaveStatus::UnsupportedFormat, _) => {
            (as_current(a), as_prev(b))
        }
        (_, SaveStatus::Incompatible | SaveStatus::UnsupportedFormat) => {
            (as_current(b), as_prev(a))
        }
        // Empty + Damaged/AuthFailure -> damaged is current, no valid previous.
        (SaveStatus::Empty, _) => (as_current(b), empty_prev()),
        (_, SaveStatus::Empty) => (as_current(a), empty_prev()),
        // Both Damaged / AuthFailure -> preserve both!
        _ => (as_current(a), as_prev(b)),
    }
}

/// Choose which physical bank (`AutosaveA` or `AutosaveB`) receives the next autosave
/// without touching the current highest valid generation.
fn select_next_autosave_bank(insp: &NamespaceInspection) -> (PhysicalSlot, bool) {
    match (insp.autosave_a.status, insp.autosave_b.status) {
        (SaveStatus::Empty, _) => (
            PhysicalSlot::AutosaveA,
            insp.autosave_b.status == SaveStatus::Valid,
        ),
        (_, SaveStatus::Empty) => (
            PhysicalSlot::AutosaveB,
            insp.autosave_a.status == SaveStatus::Valid,
        ),
        (SaveStatus::Valid, SaveStatus::Valid) => {
            let gen_a = insp
                .autosave_a
                .metadata
                .as_ref()
                .map_or(0, |m| m.generation);
            let gen_b = insp
                .autosave_b
                .metadata
                .as_ref()
                .map_or(0, |m| m.generation);
            if gen_a >= gen_b {
                // Keep A (current valid) untouched; write next generation to B!
                (PhysicalSlot::AutosaveB, true)
            } else {
                // Keep B (current valid) untouched; write next generation to A!
                (PhysicalSlot::AutosaveA, true)
            }
        }
        // If one bank is valid and the other is damaged/protected, keep the valid bank untouched!
        (SaveStatus::Valid, _) => (PhysicalSlot::AutosaveB, true),
        (_, SaveStatus::Valid) => (PhysicalSlot::AutosaveA, true),
        _ => (PhysicalSlot::AutosaveA, false),
    }
}

/// Synchronous convenience wrapper driving [`PersistenceEngine`] against any [`SaveStore`].
#[derive(Debug)]
pub struct SaveManager<S: SaveStore> {
    engine: PersistenceEngine,
    store: S,
}

impl<S: SaveStore> SaveManager<S> {
    pub fn new(store: S, policy: SavePolicy) -> Result<Self, PersistenceError> {
        Ok(Self {
            engine: PersistenceEngine::new(policy)?,
            store,
        })
    }

    pub fn engine(&self) -> &PersistenceEngine {
        &self.engine
    }

    pub fn store(&self) -> &S {
        &self.store
    }

    pub fn store_mut(&mut self) -> &mut S {
        &mut self.store
    }

    pub fn collect_snapshot(
        &self,
        identity: &SaveIdentity,
    ) -> Result<StorageSnapshot, PersistenceError> {
        StorageSnapshot::collect_from_store(&self.store, identity, self.engine.policy())
    }

    pub fn inspect(
        &self,
        identity: &SaveIdentity,
        compatibility: &CompatibilityExpectation,
    ) -> Result<NamespaceInspection, PersistenceError> {
        let snap = self.collect_snapshot(identity)?;
        self.engine.inspect(identity, &snap, compatibility)
    }

    pub fn execute_transaction(&mut self, tx: &SaveTransaction) -> CommitOutcome {
        let mut results = Vec::with_capacity(tx.operations.len());
        for op in &tx.operations {
            let res = match op {
                SaveOperation::WriteAtomic {
                    key,
                    data,
                    precondition,
                    ..
                } => match verify_store_precondition(&self.store, key, precondition) {
                    Ok(()) => match self.store.write_atomic(key, data) {
                        Ok(()) => OperationResult::Ok,
                        Err(e) => OperationResult::Failed(e),
                    },
                    Err(e) => OperationResult::Failed(e),
                },
                SaveOperation::Remove { key, .. } => match self.store.remove(key) {
                    Ok(()) => OperationResult::Ok,
                    Err(e) => OperationResult::Failed(e),
                },
            };
            let failed = matches!(res, OperationResult::Failed(_));
            results.push(res);
            if failed {
                // Pad remaining operations as skipped so commit_transaction sees exact failure.
                while results.len() < tx.operations.len() {
                    results.push(OperationResult::Failed(StoreError::Io(
                        "aborted after prior operation failure".to_owned(),
                    )));
                }
                break;
            }
        }
        self.engine.commit_transaction(tx, &results)
    }
}

fn precondition_for_inspection(insp: &SlotInspection) -> WritePrecondition {
    match insp.status {
        SaveStatus::Empty => WritePrecondition::MustBeAbsent,
        SaveStatus::AuthenticationFailure => WritePrecondition::ReplaceUnreadable,
        _ => match &insp.content_sha256 {
            Some(sha) => WritePrecondition::MustMatchSha256(sha.clone()),
            None => WritePrecondition::ReplaceUnreadable,
        },
    }
}

fn verify_store_precondition<S: SaveStore + ?Sized>(
    store: &S,
    key: &SaveKey,
    precondition: &WritePrecondition,
) -> Result<(), StoreError> {
    match precondition {
        WritePrecondition::MustBeAbsent => match store.read(key) {
            Ok(None) => Ok(()),
            Ok(Some(_)) => Err(StoreError::PreconditionFailed(format!(
                "key {key} became occupied between planning and commit"
            ))),
            Err(StoreError::AuthenticationFailure(_)) => Err(StoreError::PreconditionFailed(
                format!("key {key} now holds unreadable bytes written since planning"),
            )),
            Err(e) => Err(e),
        },
        WritePrecondition::MustMatchSha256(expected) => match store.read(key) {
            Ok(Some(existing)) => {
                let actual = sha256_hex(&existing);
                if actual == *expected {
                    Ok(())
                } else {
                    Err(StoreError::PreconditionFailed(format!(
                        "key {key} changed between planning and commit (expected {expected}, actual {actual})"
                    )))
                }
            }
            Ok(None) => Err(StoreError::PreconditionFailed(format!(
                "key {key} was removed between planning and commit"
            ))),
            Err(e) => Err(e),
        },
        WritePrecondition::ReplaceUnreadable => match store.read(key) {
            Ok(None) | Err(StoreError::AuthenticationFailure(_)) => Ok(()),
            Ok(Some(_)) => Err(StoreError::PreconditionFailed(format!(
                "key {key} was replaced with readable bytes between planning and commit"
            ))),
            Err(e) => Err(e),
        },
    }
}

fn verify_envelope_matches_compatibility(
    envelope: &SaveEnvelope,
    compatibility: &CompatibilityExpectation,
) -> Result<(), PersistenceError> {
    if let Some(expected_wid) = &compatibility.expected_world_id
        && envelope.metadata.world_id != *expected_wid
    {
        return Err(PersistenceError::Incompatible {
            reason: format!(
                "snapshot world_id {:?} does not match expected adventure {:?}",
                envelope.metadata.world_id, expected_wid
            ),
        });
    }
    if let Some(expected_dig) = &compatibility.expected_world_digest
        && envelope.metadata.world_digest != *expected_dig
    {
        return Err(PersistenceError::Incompatible {
            reason: "snapshot world_digest does not match active adventure compatibility"
                .to_owned(),
        });
    }
    if let Some(expected_prof) = &compatibility.expected_execution_profile_id
        && !envelope.metadata.execution_profile_id.is_empty()
        && envelope.metadata.execution_profile_id != *expected_prof
    {
        return Err(PersistenceError::Incompatible {
            reason: format!(
                "snapshot execution profile {:?} does not match expected {:?}",
                envelope.metadata.execution_profile_id, expected_prof
            ),
        });
    }
    Ok(())
}
