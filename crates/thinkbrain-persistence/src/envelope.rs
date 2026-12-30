//! Canonical portable save envelope (`thinkbrain-save` v1), bounded decoding,
//! compatibility verification, and migration hooks.

use crate::error::PersistenceError;
use crate::identity::{SaveIdentity, sha256_hex};
use crate::policy::SavePolicy;
use crate::types::{CompatibilityExpectation, SaveMetadata};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Canonical portable save format identifier.
pub const SAVE_FORMAT: &str = "thinkbrain-save";

/// Current canonical portable save schema version.
pub const SAVE_SCHEMA_VERSION: u32 = 1;

/// Extension keys forbidden inside save envelopes so restoring a save can never
/// carry, leak, or reactivate optional diagnostics consent or upload credentials.
const FORBIDDEN_EXTENSION_KEYS: &[&str] = &[
    "diagnostics",
    "diagnostics_consent",
    "diagnostics_credentials",
    "diagnostics_id",
    "diagnostics_token",
    "auto_upload",
    "age_group",
];

/// Canonical versioned portable save envelope.
///
/// Struct fields are ordered lexicographically (`extensions`, `format`, `identity`,
/// `metadata`, `schema_version`, `snapshot`) and `serde_json::Map` uses `BTreeMap`,
/// ensuring deterministic, bit-for-bit identical canonical UTF-8 JSON output across
/// Linux, Android, WASM, and WASI for identical inputs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveEnvelope {
    pub extensions: BTreeMap<String, Value>,
    pub format: String,
    pub identity: SaveIdentity,
    pub metadata: SaveMetadata,
    pub schema_version: u32,
    pub snapshot: Value,
}

/// Extension hook for future schema v2+ migrations while preserving strict unknown-version rejection.
pub trait EnvelopeMigrator {
    /// Attempt to migrate an older or alternate schema object into the current [`SaveEnvelope`].
    /// Returning `Ok(None)` signals that no migration exists for `schema_version`.
    fn migrate_to_current(
        &self,
        schema_version: u32,
        raw_object: &serde_json::Map<String, Value>,
    ) -> Result<Option<SaveEnvelope>, PersistenceError>;
}

/// Default migrator performing no implicit migrations (v1 is the first canonical schema).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoOpMigrator;

impl EnvelopeMigrator for NoOpMigrator {
    fn migrate_to_current(
        &self,
        _schema_version: u32,
        _raw_object: &serde_json::Map<String, Value>,
    ) -> Result<Option<SaveEnvelope>, PersistenceError> {
        Ok(None)
    }
}

/// Validated, decoded portable save record ready for metadata display or Core restoration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedSave {
    pub envelope: SaveEnvelope,
    pub core_snapshot_bytes: Vec<u8>,
    pub content_sha256: String,
    pub size_bytes: usize,
}

/// Authoritative classification of raw bytes read from a physical save slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodedEnvelopeOutcome {
    Valid(DecodedSave),
    UnsupportedFormat {
        format: String,
        schema_version: u32,
        content_sha256: String,
        size_bytes: usize,
        reason: String,
    },
    Incompatible {
        metadata: Option<SaveMetadata>,
        content_sha256: String,
        size_bytes: usize,
        reason: String,
    },
    Damaged {
        content_sha256: String,
        size_bytes: usize,
        reason: String,
    },
}

/// Summary fields extracted from a canonical `thinkbrain-core` snapshot JSON object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreSnapshotHeader {
    pub world_id: String,
    pub world_digest: String,
    pub execution_profile_id: String,
    pub step: u64,
    pub ended: bool,
}

/// Parse and extract authoritative gameplay header fields from a Core snapshot JSON value.
pub fn extract_core_snapshot_header(
    snapshot: &Value,
) -> Result<CoreSnapshotHeader, PersistenceError> {
    let obj = snapshot
        .as_object()
        .ok_or_else(|| PersistenceError::DamagedEnvelope {
            reason: "snapshot must be a JSON object".to_owned(),
        })?;
    let world_id = obj
        .get("world_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| PersistenceError::DamagedEnvelope {
            reason: "snapshot missing world_id".to_owned(),
        })?
        .to_owned();
    let world_digest = obj
        .get("world_digest")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| PersistenceError::DamagedEnvelope {
            reason: "snapshot missing world_digest".to_owned(),
        })?
        .to_owned();
    let execution_profile_id = obj
        .get("execution_profile_id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let step = match obj.get("step") {
        Some(Value::Number(n)) => n
            .as_u64()
            .ok_or_else(|| PersistenceError::DamagedEnvelope {
                reason: "snapshot step must be a non-negative integer".to_owned(),
            })?,
        Some(Value::String(s)) => {
            s.parse::<u64>()
                .map_err(|_| PersistenceError::DamagedEnvelope {
                    reason: "snapshot step string is not a valid u64".to_owned(),
                })?
        }
        _ => {
            return Err(PersistenceError::DamagedEnvelope {
                reason: "snapshot missing step".to_owned(),
            });
        }
    };
    let ended = match obj.get("ended") {
        None | Some(Value::Null) => false,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Bool(b)) => *b,
        _ => {
            return Err(PersistenceError::DamagedEnvelope {
                reason: "snapshot ended field has invalid type".to_owned(),
            });
        }
    };
    Ok(CoreSnapshotHeader {
        world_id,
        world_digest,
        execution_profile_id,
        step,
        ended,
    })
}

impl SaveEnvelope {
    /// Construct a validated v1 [`SaveEnvelope`] from canonical Core snapshot JSON bytes.
    #[allow(clippy::too_many_arguments)]
    pub fn build_v1(
        identity: SaveIdentity,
        adventure_title: impl Into<String>,
        location_label: impl Into<String>,
        saved_at_ms: u64,
        generation: u64,
        write_seq: u64,
        transcript_count: u32,
        core_snapshot_bytes: &[u8],
        extensions: BTreeMap<String, Value>,
        policy: &SavePolicy,
    ) -> Result<Self, PersistenceError> {
        identity.validate()?;
        policy.validate()?;
        if core_snapshot_bytes.is_empty() {
            return Err(PersistenceError::DamagedEnvelope {
                reason: "core snapshot bytes must not be empty".to_owned(),
            });
        }
        if core_snapshot_bytes.len() > policy.max_snapshot_bytes {
            return Err(PersistenceError::BoundsExceeded {
                kind: "core_snapshot".to_owned(),
                actual: core_snapshot_bytes.len(),
                limit: policy.max_snapshot_bytes,
            });
        }
        check_json_depth(core_snapshot_bytes, policy.max_json_depth)?;
        let snapshot: Value = serde_json::from_slice(core_snapshot_bytes).map_err(|e| {
            PersistenceError::DamagedEnvelope {
                reason: format!("invalid core snapshot JSON: {e}"),
            }
        })?;
        let header = extract_core_snapshot_header(&snapshot)?;
        validate_extensions(&extensions, policy)?;

        let metadata = SaveMetadata {
            adventure_title: sanitize_short_label(&adventure_title.into(), 128),
            ended: header.ended,
            execution_profile_id: header.execution_profile_id,
            generation,
            location_label: sanitize_short_label(&location_label.into(), 128),
            saved_at_ms,
            step: header.step,
            transcript_count,
            world_digest: header.world_digest,
            world_id: header.world_id,
            write_seq,
        };

        let env = Self {
            extensions,
            format: SAVE_FORMAT.to_owned(),
            identity,
            metadata,
            schema_version: SAVE_SCHEMA_VERSION,
            snapshot,
        };
        // Verify final canonical byte size respects policy envelope cap.
        let bytes = env.to_canonical_bytes(policy)?;
        if bytes.len() > policy.max_envelope_bytes {
            return Err(PersistenceError::BoundsExceeded {
                kind: "save_envelope".to_owned(),
                actual: bytes.len(),
                limit: policy.max_envelope_bytes,
            });
        }
        Ok(env)
    }

    /// Emit deterministic, compact, sorted-key canonical UTF-8 JSON bytes.
    pub fn to_canonical_bytes(&self, policy: &SavePolicy) -> Result<Vec<u8>, PersistenceError> {
        self.identity.validate()?;
        policy.validate()?;
        validate_extensions(&self.extensions, policy)?;
        let bytes = serde_json::to_vec(self).map_err(|e| PersistenceError::DamagedEnvelope {
            reason: format!("failed to serialize canonical save envelope: {e}"),
        })?;
        if bytes.len() > policy.max_envelope_bytes {
            return Err(PersistenceError::BoundsExceeded {
                kind: "save_envelope".to_owned(),
                actual: bytes.len(),
                limit: policy.max_envelope_bytes,
            });
        }
        Ok(bytes)
    }

    /// Extract the embedded Core snapshot as canonical compact UTF-8 JSON bytes suitable for
    /// [`thinkbrain_core::Session::restore_snapshot_bytes`].
    pub fn core_snapshot_bytes(&self, policy: &SavePolicy) -> Result<Vec<u8>, PersistenceError> {
        let bytes =
            serde_json::to_vec(&self.snapshot).map_err(|e| PersistenceError::DamagedEnvelope {
                reason: format!("failed to serialize embedded snapshot: {e}"),
            })?;
        if bytes.len() > policy.max_snapshot_bytes {
            return Err(PersistenceError::BoundsExceeded {
                kind: "core_snapshot".to_owned(),
                actual: bytes.len(),
                limit: policy.max_snapshot_bytes,
            });
        }
        Ok(bytes)
    }
}

/// Boundedly decode and classify portable save bytes without mutating any storage.
pub fn decode_portable_bytes(
    raw: &[u8],
    expected_identity: &SaveIdentity,
    compatibility: &CompatibilityExpectation,
    policy: &SavePolicy,
    migrator: &dyn EnvelopeMigrator,
) -> DecodedEnvelopeOutcome {
    let content_sha256 = sha256_hex(raw);
    let size_bytes = raw.len();

    if raw.is_empty() {
        return DecodedEnvelopeOutcome::Damaged {
            content_sha256,
            size_bytes,
            reason: "save envelope is empty".to_owned(),
        };
    }
    if raw.len() > policy.max_envelope_bytes {
        return DecodedEnvelopeOutcome::Damaged {
            content_sha256,
            size_bytes,
            reason: format!(
                "save envelope size {} exceeds maximum {} bytes",
                raw.len(),
                policy.max_envelope_bytes
            ),
        };
    }
    if let Err(err) = check_json_depth(raw, policy.max_json_depth) {
        return DecodedEnvelopeOutcome::Damaged {
            content_sha256,
            size_bytes,
            reason: err.to_string(),
        };
    }

    let root: Value = match serde_json::from_slice(raw) {
        Ok(v) => v,
        Err(e) => {
            return DecodedEnvelopeOutcome::Damaged {
                content_sha256,
                size_bytes,
                reason: format!("malformed or truncated save JSON: {e}"),
            };
        }
    };
    let Some(obj) = root.as_object() else {
        return DecodedEnvelopeOutcome::Damaged {
            content_sha256,
            size_bytes,
            reason: "save envelope root must be a JSON object".to_owned(),
        };
    };

    let format = match obj.get("format").and_then(Value::as_str) {
        Some(f) => f.to_owned(),
        None => {
            return DecodedEnvelopeOutcome::Damaged {
                content_sha256,
                size_bytes,
                reason: "save envelope missing format field".to_owned(),
            };
        }
    };
    let schema_version = match obj.get("schema_version").and_then(Value::as_u64) {
        Some(v) if v <= u64::from(u32::MAX) => v as u32,
        _ => {
            return DecodedEnvelopeOutcome::Damaged {
                content_sha256,
                size_bytes,
                reason: "save envelope missing valid schema_version".to_owned(),
            };
        }
    };

    if format != SAVE_FORMAT {
        return DecodedEnvelopeOutcome::UnsupportedFormat {
            format: format.clone(),
            schema_version,
            content_sha256,
            size_bytes,
            reason: format!("unsupported save format {format:?}"),
        };
    }

    let envelope: SaveEnvelope = if schema_version == SAVE_SCHEMA_VERSION {
        match serde_json::from_value(root) {
            Ok(env) => env,
            Err(e) => {
                return DecodedEnvelopeOutcome::Damaged {
                    content_sha256,
                    size_bytes,
                    reason: format!("invalid v1 save envelope schema: {e}"),
                };
            }
        }
    } else {
        match migrator.migrate_to_current(schema_version, obj) {
            Ok(Some(migrated)) => migrated,
            Ok(None) => {
                return DecodedEnvelopeOutcome::UnsupportedFormat {
                    format,
                    schema_version,
                    content_sha256,
                    size_bytes,
                    reason: format!(
                        "save uses schema version {schema_version}, which is not supported by this reader (max supported: {SAVE_SCHEMA_VERSION})"
                    ),
                };
            }
            Err(e) => {
                return DecodedEnvelopeOutcome::Damaged {
                    content_sha256,
                    size_bytes,
                    reason: format!("save migration from v{schema_version} failed: {e}"),
                };
            }
        }
    };

    if let Err(e) = envelope.identity.validate() {
        return DecodedEnvelopeOutcome::Damaged {
            content_sha256,
            size_bytes,
            reason: e.to_string(),
        };
    }
    if let Err(e) = validate_extensions(&envelope.extensions, policy) {
        return DecodedEnvelopeOutcome::Damaged {
            content_sha256,
            size_bytes,
            reason: e.to_string(),
        };
    }

    let header = match extract_core_snapshot_header(&envelope.snapshot) {
        Ok(h) => h,
        Err(e) => {
            return DecodedEnvelopeOutcome::Damaged {
                content_sha256,
                size_bytes,
                reason: e.to_string(),
            };
        }
    };
    if header.world_id != envelope.metadata.world_id
        || header.world_digest != envelope.metadata.world_digest
        || header.step != envelope.metadata.step
        || header.ended != envelope.metadata.ended
    {
        return DecodedEnvelopeOutcome::Damaged {
            content_sha256,
            size_bytes,
            reason: "save metadata disagrees with embedded gameplay snapshot".to_owned(),
        };
    }

    let core_snapshot_bytes = match envelope.core_snapshot_bytes(policy) {
        Ok(b) => b,
        Err(e) => {
            return DecodedEnvelopeOutcome::Damaged {
                content_sha256,
                size_bytes,
                reason: e.to_string(),
            };
        }
    };

    // Check namespace identity match (wrong adventure / wrong publisher / wrong compatibility).
    if envelope.identity != *expected_identity {
        return DecodedEnvelopeOutcome::Incompatible {
            metadata: Some(envelope.metadata),
            content_sha256,
            size_bytes,
            reason: format!(
                "save belongs to {}:{} (compat {}) rather than {}:{} (compat {})",
                envelope.identity.publisher,
                envelope.identity.adventure_id,
                envelope.identity.compatibility_id,
                expected_identity.publisher,
                expected_identity.adventure_id,
                expected_identity.compatibility_id,
            ),
        };
    }

    // Check adventure/world compatibility expectations.
    if let Some(expected_wid) = &compatibility.expected_world_id
        && header.world_id != *expected_wid
    {
        return DecodedEnvelopeOutcome::Incompatible {
            metadata: Some(envelope.metadata),
            content_sha256,
            size_bytes,
            reason: format!(
                "save world_id {:?} does not match installed adventure {:?}",
                header.world_id, expected_wid
            ),
        };
    }
    if let Some(expected_dig) = &compatibility.expected_world_digest
        && header.world_digest != *expected_dig
    {
        return DecodedEnvelopeOutcome::Incompatible {
            metadata: Some(envelope.metadata),
            content_sha256,
            size_bytes,
            reason: "save was created with an incompatible gameplay version of this adventure"
                .to_owned(),
        };
    }
    if let Some(expected_prof) = &compatibility.expected_execution_profile_id
        && !header.execution_profile_id.is_empty()
        && header.execution_profile_id != *expected_prof
    {
        return DecodedEnvelopeOutcome::Incompatible {
            metadata: Some(envelope.metadata),
            content_sha256,
            size_bytes,
            reason: format!(
                "save execution profile {:?} does not match active profile {:?}",
                header.execution_profile_id, expected_prof
            ),
        };
    }

    DecodedEnvelopeOutcome::Valid(DecodedSave {
        envelope,
        core_snapshot_bytes,
        content_sha256,
        size_bytes,
    })
}

fn validate_extensions(
    extensions: &BTreeMap<String, Value>,
    policy: &SavePolicy,
) -> Result<(), PersistenceError> {
    for key in extensions.keys() {
        let lower = key.to_ascii_lowercase();
        if FORBIDDEN_EXTENSION_KEYS.contains(&lower.as_str()) {
            return Err(PersistenceError::DamagedEnvelope {
                reason: format!("forbidden extension key {key:?} in save envelope"),
            });
        }
    }
    let ext_bytes =
        serde_json::to_vec(extensions).map_err(|e| PersistenceError::DamagedEnvelope {
            reason: format!("failed to serialize save extensions: {e}"),
        })?;
    if ext_bytes.len() > policy.max_extensions_bytes {
        return Err(PersistenceError::BoundsExceeded {
            kind: "save_extensions".to_owned(),
            actual: ext_bytes.len(),
            limit: policy.max_extensions_bytes,
        });
    }
    Ok(())
}

fn sanitize_short_label(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Fast single-pass UTF-8 JSON nesting depth guard before invoking `serde_json`.
fn check_json_depth(bytes: &[u8], max_depth: usize) -> Result<(), PersistenceError> {
    let mut depth: usize = 0;
    let mut in_string = false;
    let mut escaped = false;
    for &b in bytes {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'{' | b'[' => {
                depth += 1;
                if depth > max_depth {
                    return Err(PersistenceError::BoundsExceeded {
                        kind: "json_depth".to_owned(),
                        actual: depth,
                        limit: max_depth,
                    });
                }
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
    }
    Ok(())
}
