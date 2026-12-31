//! Configurable persistence policy and hard safety bounds.

use crate::error::PersistenceError;
use serde::{Deserialize, Serialize};

/// Default number of independent manual save slots per adventure namespace.
pub const DEFAULT_MANUAL_SLOT_COUNT: u16 = 3;

/// Maximum permitted manual slot count in any policy (bounds storage enumeration).
pub const MAX_MANUAL_SLOT_COUNT: u16 = 32;

/// Default maximum total portable save envelope size in UTF-8 bytes (1.5 MiB).
pub const DEFAULT_MAX_ENVELOPE_BYTES: usize = 1536 * 1024;

/// Default maximum embedded Core snapshot JSON size in UTF-8 bytes (1 MiB).
pub const DEFAULT_MAX_SNAPSHOT_BYTES: usize = 1024 * 1024;

/// Default maximum extension payload size in UTF-8 bytes (64 KiB).
pub const DEFAULT_MAX_EXTENSIONS_BYTES: usize = 64 * 1024;

/// Default maximum transcript entries preserved in a save envelope.
pub const DEFAULT_MAX_TRANSCRIPT_ENTRIES: usize = 32;

/// Default maximum feedback lines preserved per transcript entry.
pub const DEFAULT_MAX_TRANSCRIPT_LINES_PER_ENTRY: usize = 24;

/// Default maximum characters preserved per individual transcript line.
pub const DEFAULT_MAX_TRANSCRIPT_LINE_CHARS: usize = 1024;

/// Default maximum total transcript UTF-8 bytes preserved in a save envelope (48 KiB).
pub const DEFAULT_MAX_TRANSCRIPT_TOTAL_BYTES: usize = 48 * 1024;

/// Default maximum JSON nesting depth when parsing untrusted save envelopes.
pub const DEFAULT_MAX_JSON_DEPTH: usize = 32;

/// Portable persistence policy controlling slot capacity and strict resource bounds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavePolicy {
    pub manual_slot_count: u16,
    pub max_envelope_bytes: usize,
    pub max_extensions_bytes: usize,
    pub max_json_depth: usize,
    pub max_snapshot_bytes: usize,
    pub max_transcript_entries: usize,
    pub max_transcript_line_chars: usize,
    pub max_transcript_lines_per_entry: usize,
    pub max_transcript_total_bytes: usize,
}

impl Default for SavePolicy {
    fn default() -> Self {
        Self {
            manual_slot_count: DEFAULT_MANUAL_SLOT_COUNT,
            max_envelope_bytes: DEFAULT_MAX_ENVELOPE_BYTES,
            max_extensions_bytes: DEFAULT_MAX_EXTENSIONS_BYTES,
            max_json_depth: DEFAULT_MAX_JSON_DEPTH,
            max_snapshot_bytes: DEFAULT_MAX_SNAPSHOT_BYTES,
            max_transcript_entries: DEFAULT_MAX_TRANSCRIPT_ENTRIES,
            max_transcript_line_chars: DEFAULT_MAX_TRANSCRIPT_LINE_CHARS,
            max_transcript_lines_per_entry: DEFAULT_MAX_TRANSCRIPT_LINES_PER_ENTRY,
            max_transcript_total_bytes: DEFAULT_MAX_TRANSCRIPT_TOTAL_BYTES,
        }
    }
}

impl SavePolicy {
    /// Validate internal consistency of the policy bounds.
    pub fn validate(&self) -> Result<(), PersistenceError> {
        if self.manual_slot_count == 0 || self.manual_slot_count > MAX_MANUAL_SLOT_COUNT {
            return Err(PersistenceError::InvalidPolicy {
                reason: format!(
                    "manual_slot_count must be between 1 and {MAX_MANUAL_SLOT_COUNT}, got {}",
                    self.manual_slot_count
                ),
            });
        }
        if self.max_snapshot_bytes == 0 || self.max_envelope_bytes < self.max_snapshot_bytes {
            return Err(PersistenceError::InvalidPolicy {
                reason: "max_envelope_bytes must be >= max_snapshot_bytes > 0".to_owned(),
            });
        }
        if self.max_extensions_bytes > self.max_envelope_bytes {
            return Err(PersistenceError::InvalidPolicy {
                reason: "max_extensions_bytes must not exceed max_envelope_bytes".to_owned(),
            });
        }
        if self.max_json_depth < 8 {
            return Err(PersistenceError::InvalidPolicy {
                reason: "max_json_depth must be at least 8".to_owned(),
            });
        }
        Ok(())
    }

    /// Ensure a 1-indexed manual slot number is permitted by this policy.
    pub fn validate_manual_slot(&self, slot: u16) -> Result<(), PersistenceError> {
        if slot == 0 || slot > self.manual_slot_count {
            return Err(PersistenceError::SlotOutOfBounds {
                slot,
                max_slots: self.manual_slot_count,
            });
        }
        Ok(())
    }
}
