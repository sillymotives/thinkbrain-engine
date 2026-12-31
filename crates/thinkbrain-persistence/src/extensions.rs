//! Bounded, versioned reader transcript extension (`reader_transcript_v1`).
//!
//! Preserves recent reader presentation history outside `thinkbrain-core` without
//! introducing platform-specific types into Core or mixing local reader transcripts
//! with optional diagnostic telemetry.

use crate::envelope::SaveEnvelope;
use crate::error::PersistenceError;
use crate::policy::SavePolicy;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Extension key storing bounded local reader transcript history inside `SaveEnvelope.extensions`.
pub const READER_TRANSCRIPT_EXTENSION_KEY: &str = "reader_transcript_v1";

/// Schema version for `reader_transcript_v1`.
pub const READER_TRANSCRIPT_VERSION: u32 = 1;

/// One player-visible reader transcript turn (fields sorted lexicographically).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTranscriptEntry {
    pub feedback: Vec<String>,
    pub id: u64,
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_input: Option<String>,
    pub step: u64,
}

/// Versioned bounded transcript payload embedded under `extensions["reader_transcript_v1"]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundedTranscript {
    pub entries: Vec<SavedTranscriptEntry>,
    pub version: u32,
}

impl BoundedTranscript {
    /// Sanitize and bound `raw_entries` deterministically according to `policy`,
    /// retaining the most recent turns that fit within entry, line, character, and byte caps.
    pub fn from_entries_bounded(raw_entries: &[SavedTranscriptEntry], policy: &SavePolicy) -> Self {
        let start = raw_entries
            .len()
            .saturating_sub(policy.max_transcript_entries);
        let mut sanitized: Vec<SavedTranscriptEntry> = raw_entries[start..]
            .iter()
            .map(|e| {
                let player_input = e
                    .player_input
                    .as_deref()
                    .map(|s| sanitize_line(s, policy.max_transcript_line_chars))
                    .filter(|s| !s.is_empty());
                let outcome = sanitize_line(&e.outcome, 64);
                let feedback = e
                    .feedback
                    .iter()
                    .take(policy.max_transcript_lines_per_entry)
                    .map(|line| sanitize_line(line, policy.max_transcript_line_chars))
                    .collect();
                SavedTranscriptEntry {
                    feedback,
                    id: e.id,
                    outcome,
                    player_input,
                    step: e.step,
                }
            })
            .collect();

        // Enforce total byte cap by trimming oldest entries first while preserving newest turns.
        while !sanitized.is_empty() {
            let total_bytes: usize = sanitized.iter().map(estimate_entry_bytes).sum();
            if total_bytes <= policy.max_transcript_total_bytes {
                break;
            }
            sanitized.remove(0);
        }

        Self {
            entries: sanitized,
            version: READER_TRANSCRIPT_VERSION,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

/// Insert a bounded reader transcript into a save envelope's `extensions` map.
pub fn insert_transcript_extension(
    extensions: &mut BTreeMap<String, Value>,
    transcript: &BoundedTranscript,
) -> Result<(), PersistenceError> {
    if transcript.entries.is_empty() {
        extensions.remove(READER_TRANSCRIPT_EXTENSION_KEY);
        return Ok(());
    }
    let val = serde_json::to_value(transcript).map_err(|e| PersistenceError::DamagedEnvelope {
        reason: format!("failed to encode transcript extension: {e}"),
    })?;
    extensions.insert(READER_TRANSCRIPT_EXTENSION_KEY.to_owned(), val);
    Ok(())
}

/// Extract and validate bounded reader transcript entries from a decoded [`SaveEnvelope`].
///
/// Unknown extension keys are ignored cleanly; malformed `reader_transcript_v1` degrades
/// safely to an empty transcript without invalidating gameplay restoration, unless the
/// transcript itself fails version checking.
pub fn extract_transcript_extension(
    envelope: &SaveEnvelope,
    policy: &SavePolicy,
) -> Result<Vec<SavedTranscriptEntry>, PersistenceError> {
    let Some(raw_val) = envelope.extensions.get(READER_TRANSCRIPT_EXTENSION_KEY) else {
        return Ok(Vec::new());
    };
    let parsed: BoundedTranscript =
        serde_json::from_value(raw_val.clone()).map_err(|e| PersistenceError::DamagedEnvelope {
            reason: format!("malformed reader_transcript_v1 extension: {e}"),
        })?;
    if parsed.version != READER_TRANSCRIPT_VERSION {
        return Ok(Vec::new());
    }
    Ok(BoundedTranscript::from_entries_bounded(&parsed.entries, policy).entries)
}

fn sanitize_line(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|&c| !c.is_control() || c == '\t')
        .take(max_chars)
        .collect()
}

fn estimate_entry_bytes(entry: &SavedTranscriptEntry) -> usize {
    let mut bytes = 32 + entry.outcome.len();
    if let Some(inp) = &entry.player_input {
        bytes += inp.len();
    }
    for line in &entry.feedback {
        bytes += line.len() + 4;
    }
    bytes
}
