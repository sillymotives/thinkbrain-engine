//! Authoritative recovery decision engine and Core [`Session`] restoration bridge (`SAVE-001L`).

use crate::envelope::DecodedSave;
use crate::error::PersistenceError;
use crate::extensions::{
    BoundedTranscript, SavedTranscriptEntry, extract_transcript_extension,
    insert_transcript_extension,
};
use crate::identity::SaveIdentity;
use crate::protocol::{
    AutosaveRequest, NamespaceInspection, PersistenceEngine, PlanOutcome, SlotInspection,
};
use crate::store::{SlotReadOutcome, StorageSnapshot};
use crate::types::{CompatibilityExpectation, SaveKey, SaveMetadata, SaveStatus};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use thinkbrain_core::Session;

/// Point-in-time storage snapshot of a sibling historical compatibility lineage belonging
/// to the same adventure family `(profile_id, publisher, adventure_id)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoricalLineageSnapshot {
    pub identity: SaveIdentity,
    pub snapshot: StorageSnapshot,
}

/// Authoritative recovery decision produced by Rust from a side-effect-free inspection.
///
/// Hosts map this enum directly to UI actions and confirmations without reimplementing
/// compatibility, damage, or recovery heuristics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "plan", rename_all = "snake_case")]
pub enum RecoveryPlan {
    /// No autosave exists (and storage is healthy): start a fresh playthrough at Step 0.
    StartFresh,
    /// Valid compatible current autosave exists: resume seamlessly.
    ResumeCurrent {
        key: SaveKey,
        inspection: SlotInspection,
    },
    /// Current autosave is damaged or failed auth, while a valid previous generation exists:
    /// preserve damaged bytes untouched and offer explicit recovery.
    OfferPreviousAutosaveRecovery {
        recovery_key: SaveKey,
        recovery_inspection: SlotInspection,
        damaged_key: SaveKey,
        damaged_status: SaveStatus,
        reason: String,
    },
    /// Both autosave banks are damaged or failed auth: preserve all evidence and offer
    /// explicit player recovery choices (manual slots, start fresh, or delete).
    BothAutosavesDamaged {
        autosave_a: SlotInspection,
        autosave_b: SlotInspection,
        reason: String,
    },
    /// Saved progress belongs to an incompatible gameplay version or adventure: preserve untouched.
    PreserveIncompatible {
        inspection: SlotInspection,
        reason: String,
    },
    /// Saved progress uses a newer/unknown save schema version: preserve untouched.
    PreserveUnsupportedFormat {
        inspection: SlotInspection,
        schema_version: u32,
        reason: String,
    },
    /// Host key material is missing or locked: report unavailable without destructive action.
    HostKeyUnavailable { reason: String },
    /// Underlying storage backend is temporarily unreachable: report failure without destructive action.
    StorageUnavailable { reason: String },
}

/// Successful restoration payload returned after `thinkbrain-core` validates and restores a save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoredSave {
    pub metadata: SaveMetadata,
    pub transcript: Vec<SavedTranscriptEntry>,
    pub content_sha256: String,
}

impl PersistenceEngine {
    /// Determine the authoritative [`RecoveryPlan`] for `identity` from a point-in-time
    /// [`StorageSnapshot`]. Strictly side-effect free.
    pub fn plan_recovery(
        &self,
        identity: &SaveIdentity,
        snapshot: &StorageSnapshot,
        compatibility: &CompatibilityExpectation,
    ) -> Result<RecoveryPlan, PersistenceError> {
        let insp = self.inspect(identity, snapshot, compatibility)?;
        Ok(decide_recovery_plan(&insp, snapshot))
    }

    /// Determine the authoritative [`RecoveryPlan`] for `identity` while also inspecting
    /// sibling historical compatibility lineages for the same adventure family read-only.
    ///
    /// When the active compatibility lineage is empty (`StartFresh`) and a sibling historical
    /// lineage holds saved progress from an incompatible gameplay version, returns
    /// [`RecoveryPlan::PreserveIncompatible`] (or [`RecoveryPlan::PreserveUnsupportedFormat`])
    /// so the host explains the incompatibility while leaving every historical file completely
    /// untouched in its original lineage namespace.
    ///
    /// Once the player explicitly starts fresh and commits progress in the new compatibility
    /// lineage, the active lineage resolves to [`RecoveryPlan::ResumeCurrent`] while historical
    /// lineages remain intact for future recovery if the compatible edition is reintroduced.
    pub fn plan_recovery_with_historical_lineages(
        &self,
        identity: &SaveIdentity,
        snapshot: &StorageSnapshot,
        historical_lineages: &[HistoricalLineageSnapshot],
        compatibility: &CompatibilityExpectation,
    ) -> Result<RecoveryPlan, PersistenceError> {
        let primary = self.plan_recovery(identity, snapshot, compatibility)?;
        if primary != RecoveryPlan::StartFresh || historical_lineages.is_empty() {
            return Ok(primary);
        }

        let family_hash = identity.adventure_family_hash();
        let mut best_incompatible: Option<SlotInspection> = None;
        let mut best_unsupported: Option<SlotInspection> = None;

        for hist in historical_lineages {
            if hist.identity.adventure_family_hash() != family_hash
                || hist.identity.compatibility_id == identity.compatibility_id
            {
                continue;
            }
            let hist_insp = self.inspect(&hist.identity, &hist.snapshot, compatibility)?;
            for key in [
                hist_insp.autosave_a.key.as_ref(),
                hist_insp.autosave_b.key.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                if let SlotReadOutcome::KeyUnavailable(reason) = hist.snapshot.get(key) {
                    return Ok(RecoveryPlan::HostKeyUnavailable { reason });
                }
            }
            if hist_insp.autosave.status == SaveStatus::TemporarilyUnavailable
                || hist_insp.previous_autosave.status == SaveStatus::TemporarilyUnavailable
                || hist_insp
                    .manual_slots
                    .iter()
                    .any(|s| s.status == SaveStatus::TemporarilyUnavailable)
            {
                return Ok(RecoveryPlan::StorageUnavailable {
                    reason: hist_insp
                        .autosave
                        .reason
                        .or(hist_insp.previous_autosave.reason)
                        .unwrap_or_else(|| {
                            "historical save storage is temporarily unavailable".to_owned()
                        }),
                });
            }

            let candidates = std::iter::once(&hist_insp.autosave)
                .chain(std::iter::once(&hist_insp.previous_autosave))
                .chain(hist_insp.manual_slots.iter());
            for slot in candidates {
                match slot.status {
                    SaveStatus::Incompatible => {
                        let is_newer = match &best_incompatible {
                            None => true,
                            Some(prev) => slot_rank(slot) > slot_rank(prev),
                        };
                        if is_newer {
                            best_incompatible = Some(slot.clone());
                        }
                    }
                    SaveStatus::UnsupportedFormat if best_unsupported.is_none() => {
                        best_unsupported = Some(slot.clone());
                    }
                    _ => {}
                }
            }
        }

        if let Some(insp) = best_incompatible {
            let reason = insp.reason.clone().unwrap_or_else(|| {
                "saved progress from an earlier incompatible version of this adventure is preserved"
                    .to_owned()
            });
            return Ok(RecoveryPlan::PreserveIncompatible {
                inspection: insp,
                reason,
            });
        }
        if let Some(insp) = best_unsupported {
            let schema_version = insp.unsupported_schema_version.unwrap_or(0);
            let reason = insp
                .reason
                .clone()
                .unwrap_or_else(|| "save uses an unsupported schema version".to_owned());
            return Ok(RecoveryPlan::PreserveUnsupportedFormat {
                inspection: insp,
                schema_version,
                reason,
            });
        }
        Ok(RecoveryPlan::StartFresh)
    }

    /// Export canonical snapshot bytes directly from an active `thinkbrain-core` [`Session`].
    pub fn export_session_snapshot(session: &Session) -> Result<Vec<u8>, PersistenceError> {
        let json =
            session
                .export_snapshot_json()
                .map_err(|e| PersistenceError::DamagedEnvelope {
                    reason: format!("failed to export core snapshot: {e}"),
                })?;
        Ok(json.into_bytes())
    }

    /// Restore a decoded portable save into an active `thinkbrain-core` [`Session`].
    ///
    /// Guarantees that if Core rejects the snapshot (e.g. world digest mismatch, profile
    /// mismatch, or invariant failure), `session` remains bit-for-bit untouched.
    pub fn restore_session_from_save(
        &self,
        session: &mut Session,
        decoded: &DecodedSave,
    ) -> Result<RestoredSave, PersistenceError> {
        session
            .restore_snapshot_bytes(&decoded.core_snapshot_bytes)
            .map_err(|e| PersistenceError::CoreRestoreFailed {
                reason: e.to_string(),
            })?;
        let transcript = extract_transcript_extension(&decoded.envelope, self.policy())?;
        Ok(RestoredSave {
            metadata: decoded.envelope.metadata.clone(),
            transcript,
            content_sha256: decoded.content_sha256.clone(),
        })
    }

    /// Plan promoting an already-restored save (from a manual slot load or confirmed
    /// previous-autosave recovery) to become the new active `Autosave` generation.
    ///
    /// - Preserves any loaded manual slot completely untouched.
    /// - Writes to the alternating autosave bank so even a crash during promotion
    ///   leaves the prior valid autosave generation intact.
    #[allow(clippy::too_many_arguments)]
    pub fn plan_promote_restored_autosave(
        &self,
        identity: SaveIdentity,
        adventure_title: String,
        location_label: String,
        saved_at_ms: u64,
        write_seq: u64,
        core_snapshot_bytes: Vec<u8>,
        transcript: &[SavedTranscriptEntry],
        extra_extensions: BTreeMap<String, Value>,
        snapshot: &StorageSnapshot,
        compatibility: &CompatibilityExpectation,
    ) -> Result<PlanOutcome, PersistenceError> {
        let mut extensions = extra_extensions;
        let bounded = BoundedTranscript::from_entries_bounded(transcript, self.policy());
        let transcript_count = bounded.len() as u32;
        insert_transcript_extension(&mut extensions, &bounded)?;
        self.plan_autosave(
            AutosaveRequest {
                identity,
                adventure_title,
                location_label,
                saved_at_ms,
                write_seq,
                transcript_count,
                core_snapshot_bytes,
                extensions,
                allow_replace_protected_autosave: true,
            },
            snapshot,
            compatibility,
        )
    }
}

/// Pure decision function mapping a [`NamespaceInspection`] + raw [`StorageSnapshot`]
/// into an exhaustive [`RecoveryPlan`].
pub fn decide_recovery_plan(
    insp: &NamespaceInspection,
    snapshot: &StorageSnapshot,
) -> RecoveryPlan {
    // 1. Check host key outage explicitly across autosave banks first.
    for key in [insp.autosave_a.key.as_ref(), insp.autosave_b.key.as_ref()]
        .into_iter()
        .flatten()
    {
        if let SlotReadOutcome::KeyUnavailable(reason) = snapshot.get(key) {
            return RecoveryPlan::HostKeyUnavailable { reason };
        }
    }

    // 2. Check temporary storage unavailability (never treated as Empty!).
    if insp.autosave.status == SaveStatus::TemporarilyUnavailable
        || insp.previous_autosave.status == SaveStatus::TemporarilyUnavailable
    {
        return RecoveryPlan::StorageUnavailable {
            reason: insp
                .autosave
                .reason
                .clone()
                .or_else(|| insp.previous_autosave.reason.clone())
                .unwrap_or_else(|| "save storage is temporarily unavailable".to_owned()),
        };
    }

    match (insp.autosave.status, insp.previous_autosave.status) {
        (SaveStatus::Empty, SaveStatus::Empty) => RecoveryPlan::StartFresh,
        (SaveStatus::Valid, SaveStatus::Empty | SaveStatus::Valid) => {
            if let Some(key) = insp.autosave.key.clone() {
                RecoveryPlan::ResumeCurrent {
                    key,
                    inspection: insp.autosave.clone(),
                }
            } else {
                RecoveryPlan::StartFresh
            }
        }
        (
            SaveStatus::Damaged | SaveStatus::AuthenticationFailure | SaveStatus::Empty,
            SaveStatus::Valid,
        ) => {
            let recovery_key = insp
                .previous_autosave
                .key
                .clone()
                .unwrap_or_else(|| SaveKey {
                    namespace_hash: insp.identity.namespace_hash(),
                    slot_name: "autosave_a".to_owned(),
                });
            let damaged_key = insp.autosave.key.clone().unwrap_or_else(|| SaveKey {
                namespace_hash: insp.identity.namespace_hash(),
                slot_name: "autosave_b".to_owned(),
            });
            RecoveryPlan::OfferPreviousAutosaveRecovery {
                recovery_key,
                recovery_inspection: insp.previous_autosave.clone(),
                damaged_key,
                damaged_status: insp.autosave.status,
                reason: insp.autosave.reason.clone().unwrap_or_else(|| {
                    "current autosave is damaged; previous autosave is valid".to_owned()
                }),
            }
        }
        (SaveStatus::Incompatible, _) => RecoveryPlan::PreserveIncompatible {
            reason: insp.autosave.reason.clone().unwrap_or_else(|| {
                "saved progress is incompatible with this adventure version".to_owned()
            }),
            inspection: insp.autosave.clone(),
        },
        (SaveStatus::UnsupportedFormat, _) => RecoveryPlan::PreserveUnsupportedFormat {
            schema_version: insp.autosave.unsupported_schema_version.unwrap_or(0),
            reason: insp
                .autosave
                .reason
                .clone()
                .unwrap_or_else(|| "save uses an unsupported schema version".to_owned()),
            inspection: insp.autosave.clone(),
        },
        (
            SaveStatus::Damaged | SaveStatus::AuthenticationFailure,
            SaveStatus::Empty | SaveStatus::Damaged | SaveStatus::AuthenticationFailure,
        ) => RecoveryPlan::BothAutosavesDamaged {
            autosave_a: insp.autosave_a.clone(),
            autosave_b: insp.autosave_b.clone(),
            reason: insp
                .autosave
                .reason
                .clone()
                .unwrap_or_else(|| "no valid autosave generation could be verified".to_owned()),
        },
        // Any remaining mixed edge (e.g. Valid current + Incompatible older bank): resume current safely!
        (SaveStatus::Valid, _) => {
            if let Some(key) = insp.autosave.key.clone() {
                RecoveryPlan::ResumeCurrent {
                    key,
                    inspection: insp.autosave.clone(),
                }
            } else {
                RecoveryPlan::StartFresh
            }
        }
        _ => RecoveryPlan::BothAutosavesDamaged {
            autosave_a: insp.autosave_a.clone(),
            autosave_b: insp.autosave_b.clone(),
            reason: "autosave state requires explicit recovery review".to_owned(),
        },
    }
}

fn slot_rank(slot: &SlotInspection) -> (u8, u64, u64) {
    let slot_priority = match slot.slot {
        crate::types::SaveSlot::Autosave => 3,
        crate::types::SaveSlot::PreviousAutosave => 2,
        crate::types::SaveSlot::Manual(_) => 1,
    };
    let (saved_at_ms, step) = slot
        .metadata
        .as_ref()
        .map_or((0, 0), |m| (m.saved_at_ms, m.step));
    (slot_priority, saved_at_ms, step)
}
