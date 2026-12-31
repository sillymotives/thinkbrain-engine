//! Structured errors for portable ThinkBrain persistence.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Authoritative error classification for portable persistence operations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum PersistenceError {
    /// Invalid identity field (empty, control characters, path separators, or over length bound).
    InvalidIdentity { field: String, reason: String },
    /// Missing or malformed gameplay compatibility expectation supplied by the host.
    InvalidCompatibility { field: String, reason: String },
    /// Invalid policy configuration.
    InvalidPolicy { reason: String },
    /// Manual slot index out of configured policy bounds.
    SlotOutOfBounds { slot: u16, max_slots: u16 },
    /// Save envelope or snapshot exceeded configured size or nesting limits.
    BoundsExceeded {
        kind: String,
        actual: usize,
        limit: usize,
    },
    /// Envelope JSON could not be parsed or failed structural validation.
    DamagedEnvelope { reason: String },
    /// Envelope format string or schema version is unsupported by this build.
    UnsupportedFormat {
        format: String,
        schema_version: u32,
        reason: String,
    },
    /// Save identity or gameplay compatibility check did not match the target adventure.
    Incompatible { reason: String },
    /// Underlying host storage reported an authentication or integrity failure.
    AuthenticationFailure { reason: String },
    /// Underlying host key material is missing or locked.
    HostKeyUnavailable { reason: String },
    /// Underlying host storage is temporarily unavailable (must never be treated as empty).
    TemporarilyUnavailable { reason: String },
    /// Host storage reported exhaustion / disk full.
    StorageExhausted { reason: String },
    /// Host storage I/O failure.
    StorageFailure { reason: String },
    /// Operation attempted to overwrite a protected (`damaged`, `incompatible`, `unsupported_format`) slot.
    ProtectedSlot { reason: String },
    /// Overwriting an occupied slot requires explicit confirmation with the inspected digest.
    ConfirmationRequired { expected_digest: String },
    /// Expected content digest did not match on-disk state (TOCTOU guard).
    DigestMismatch { expected: String, actual: String },
    /// Write sequence was older than or equal to an already committed generation.
    StaleWrite { write_seq: u64, current_seq: u64 },
    /// Monotonic generation or write sequence reached `u64::MAX` and cannot be incremented safely.
    SequenceOverflow { field: String, current: u64 },
    /// Storage precondition (CAS check) failed between planning and execution.
    PreconditionFailed { reason: String },
    /// Multi-key deletion failed midway after removing one or more keys.
    PartialDeletion {
        completed_operations: usize,
        total_operations: usize,
        reason: String,
    },
    /// Core snapshot restoration failed (active session remains untouched).
    CoreRestoreFailed { reason: String },
    /// Invalid operation or transaction state transition.
    InvalidTransaction { reason: String },
}

impl fmt::Display for PersistenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentity { field, reason } => {
                write!(f, "invalid save identity field {field:?}: {reason}")
            }
            Self::InvalidCompatibility { field, reason } => {
                write!(f, "invalid compatibility expectation {field:?}: {reason}")
            }
            Self::InvalidPolicy { reason } => write!(f, "invalid save policy: {reason}"),
            Self::SlotOutOfBounds { slot, max_slots } => {
                write!(f, "manual save slot {slot} out of bounds (1..={max_slots})")
            }
            Self::BoundsExceeded {
                kind,
                actual,
                limit,
            } => write!(f, "{kind} size {actual} exceeds limit {limit}"),
            Self::DamagedEnvelope { reason } => write!(f, "damaged save envelope: {reason}"),
            Self::UnsupportedFormat {
                format,
                schema_version,
                reason,
            } => write!(
                f,
                "unsupported save format {format:?} v{schema_version}: {reason}"
            ),
            Self::Incompatible { reason } => write!(f, "incompatible save: {reason}"),
            Self::AuthenticationFailure { reason } => {
                write!(f, "save authentication failed: {reason}")
            }
            Self::HostKeyUnavailable { reason } => {
                write!(f, "host save key unavailable: {reason}")
            }
            Self::TemporarilyUnavailable { reason } => {
                write!(f, "save storage temporarily unavailable: {reason}")
            }
            Self::StorageExhausted { reason } => write!(f, "save storage exhausted: {reason}"),
            Self::StorageFailure { reason } => write!(f, "save storage failure: {reason}"),
            Self::ProtectedSlot { reason } => write!(f, "protected save slot: {reason}"),
            Self::ConfirmationRequired { expected_digest } => write!(
                f,
                "explicit confirmation required for existing save ({expected_digest})"
            ),
            Self::DigestMismatch { expected, actual } => {
                write!(
                    f,
                    "save digest changed since inspection (expected {expected}, actual {actual})"
                )
            }
            Self::StaleWrite {
                write_seq,
                current_seq,
            } => write!(
                f,
                "stale write sequence {write_seq} <= committed sequence {current_seq}"
            ),
            Self::SequenceOverflow { field, current } => write!(
                f,
                "persistence {field} reached u64::MAX ({current}) and cannot be incremented"
            ),
            Self::PreconditionFailed { reason } => {
                write!(f, "save storage precondition failed: {reason}")
            }
            Self::PartialDeletion {
                completed_operations,
                total_operations,
                reason,
            } => write!(
                f,
                "partial save deletion ({completed_operations}/{total_operations} operations completed): {reason}"
            ),
            Self::CoreRestoreFailed { reason } => {
                write!(f, "core snapshot restore failed: {reason}")
            }
            Self::InvalidTransaction { reason } => {
                write!(f, "invalid persistence transaction: {reason}")
            }
        }
    }
}

impl std::error::Error for PersistenceError {}
