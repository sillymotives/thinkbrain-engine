//! Domain-independent declarative presentation v1 (`presentation.json`) for `.tbp` v2.
//!
//! Presentation is strictly cosmetic and lives outside `world.json`, so artwork
//! or visual-binding updates never alter Core's compiled world digest or break
//! existing player saves.
//!
//! # Contract (`schema_version = 1`)
//! ```json
//! {
//!   "schema_version": 1,
//!   "scenes": {
//!     "vault_hall": {
//!       "art": "preset:tavern",
//!       "alt_text": "Warm oak beams and brass taps."
//!     }
//!   }
//! }
//! ```
//!
//! - Zero hardcoded editor sprite lists: any valid `preset:<id>` passes package
//!   validation; hosts without a given preset degrade gracefully to text-only.
//! - Binary asset references (`asset:*`), external URLs, paths, and scripts are
//!   rejected fail-closed (binary artwork/audio/font embedding is deferred).
//! - Absence of a scene key means default/unassigned; there is no `"auto"` sentinel.

use crate::{FORBIDDEN_URL_TOKENS, PackageError, PackageErrorCode, check_text_payload_safety};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thinkbrain_core::parse_strict_json;

pub const PRESENTATION_SCHEMA_VERSION: u32 = 1;
pub const PRESENTATION_MEDIA_TYPE: &str = "application/vnd.thinkbrain.presentation+json";
pub const MAX_PRESENTATION_BYTES: usize = 64 * 1024;
pub const MAX_PRESENTATION_DEPTH: usize = 6;
pub const MAX_PRESENTATION_NODES: usize = 16_384;
pub const MAX_PRESENTATION_SCENES: usize = 4_096;
pub const MAX_PRESENTATION_SCENE_ID_BYTES: usize = 256;
pub const MAX_PRESENTATION_ALT_TEXT_BYTES: usize = 240;
pub const MAX_PRESET_ID_BYTES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresentationDocument {
    pub schema_version: u32,
    #[serde(default)]
    pub scenes: BTreeMap<String, ScenePresentation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenePresentation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub art: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt_text: Option<String>,
}

impl ScenePresentation {
    /// Returns the logical preset identifier when `art` uses the `preset:<id>` scheme.
    pub fn preset_id(&self) -> Option<&str> {
        self.art.as_deref().and_then(|s| s.strip_prefix("preset:"))
    }
}

/// Strictly parse and validate `presentation.json` bytes (v1).
pub fn parse_presentation_bytes(raw: &[u8]) -> Result<PresentationDocument, PackageError> {
    if raw.is_empty() || raw.len() > MAX_PRESENTATION_BYTES {
        return Err(PackageError::new(
            PackageErrorCode::SizeLimitExceeded,
            format!(
                "presentation.json size {} out of bounds (1..={MAX_PRESENTATION_BYTES})",
                raw.len()
            ),
        ));
    }
    check_text_payload_safety(raw, "presentation.json")?;
    parse_strict_json(
        raw,
        MAX_PRESENTATION_BYTES,
        MAX_PRESENTATION_DEPTH,
        MAX_PRESENTATION_NODES,
    )
    .map_err(|err| {
        PackageError::new(
            PackageErrorCode::InvalidPresentation,
            format!("strict JSON validation failed for presentation.json: {err}"),
        )
    })?;

    let doc: PresentationDocument = serde_json::from_slice(raw).map_err(|err| {
        PackageError::new(
            PackageErrorCode::InvalidPresentation,
            format!("invalid presentation.json v1 schema: {err}"),
        )
    })?;

    if doc.schema_version != PRESENTATION_SCHEMA_VERSION {
        return Err(PackageError::new(
            PackageErrorCode::UnsupportedSchema,
            format!(
                "unsupported presentation schema_version {} (expected {PRESENTATION_SCHEMA_VERSION})",
                doc.schema_version
            ),
        ));
    }

    if doc.scenes.len() > MAX_PRESENTATION_SCENES {
        return Err(PackageError::new(
            PackageErrorCode::InvalidPresentation,
            format!(
                "presentation.json scenes count {} exceeds limit {MAX_PRESENTATION_SCENES}",
                doc.scenes.len()
            ),
        ));
    }

    for (scene_id, scene) in &doc.scenes {
        validate_scene_id(scene_id)?;
        if scene.art.is_none() && scene.alt_text.is_none() {
            return Err(PackageError::new(
                PackageErrorCode::InvalidPresentation,
                format!("scene {scene_id:?} must declare at least 'art' or 'alt_text'"),
            ));
        }
        if let Some(art_ref) = &scene.art {
            validate_art_ref(scene_id, art_ref)?;
        }
        if let Some(alt_text) = &scene.alt_text {
            validate_alt_text(scene_id, alt_text)?;
        }
    }

    Ok(doc)
}

fn validate_scene_id(scene_id: &str) -> Result<(), PackageError> {
    if scene_id.is_empty() || scene_id.len() > MAX_PRESENTATION_SCENE_ID_BYTES {
        return Err(PackageError::new(
            PackageErrorCode::InvalidPresentation,
            format!(
                "scene id length {} out of bounds (1..={MAX_PRESENTATION_SCENE_ID_BYTES})",
                scene_id.len()
            ),
        ));
    }
    if scene_id.chars().any(char::is_control)
        || scene_id.contains('/')
        || scene_id.contains('\\')
        || scene_id.contains("..")
    {
        return Err(PackageError::new(
            PackageErrorCode::InvalidPresentation,
            format!("invalid characters in presentation scene id {scene_id:?}"),
        ));
    }
    let lower = scene_id.to_ascii_lowercase();
    for tok in FORBIDDEN_URL_TOKENS {
        if lower.contains(tok) {
            return Err(PackageError::new(
                PackageErrorCode::ForbiddenExternalReference,
                format!("external reference token {tok:?} forbidden in scene id"),
            ));
        }
    }
    Ok(())
}

fn validate_art_ref(scene_id: &str, art_ref: &str) -> Result<(), PackageError> {
    if art_ref.chars().any(char::is_control) {
        return Err(PackageError::new(
            PackageErrorCode::InvalidPresentation,
            format!("control character forbidden in art ref for scene {scene_id:?}"),
        ));
    }
    let lower = art_ref.to_ascii_lowercase();
    for tok in FORBIDDEN_URL_TOKENS {
        if lower.contains(tok) {
            return Err(PackageError::new(
                PackageErrorCode::ForbiddenExternalReference,
                format!("external URL token {tok:?} forbidden in art ref for scene {scene_id:?}"),
            ));
        }
    }
    if let Some(preset) = art_ref.strip_prefix("preset:") {
        if is_valid_preset_id(preset) {
            return Ok(());
        }
        return Err(PackageError::new(
            PackageErrorCode::InvalidPresentation,
            format!(
                "invalid preset identifier {preset:?} for scene {scene_id:?} (expected ^[a-z0-9][a-z0-9_-]{{0,63}}$)"
            ),
        ));
    }
    if art_ref.starts_with("asset:") {
        return Err(PackageError::new(
            PackageErrorCode::UnsupportedMediaType,
            format!(
                "bundled asset reference {art_ref:?} for scene {scene_id:?} is reserved for a future TBP revision; binary artwork embedding is deferred"
            ),
        ));
    }
    Err(PackageError::new(
        PackageErrorCode::InvalidPresentation,
        format!(
            "unsupported art reference {art_ref:?} for scene {scene_id:?} (expected 'preset:<id>')"
        ),
    ))
}

fn validate_alt_text(scene_id: &str, alt_text: &str) -> Result<(), PackageError> {
    if alt_text.trim().is_empty() || alt_text.len() > MAX_PRESENTATION_ALT_TEXT_BYTES {
        return Err(PackageError::new(
            PackageErrorCode::InvalidPresentation,
            format!(
                "alt_text for scene {scene_id:?} must be 1..={MAX_PRESENTATION_ALT_TEXT_BYTES} bytes"
            ),
        ));
    }
    if alt_text.chars().any(char::is_control) {
        return Err(PackageError::new(
            PackageErrorCode::InvalidPresentation,
            format!("control characters forbidden in alt_text for scene {scene_id:?}"),
        ));
    }
    let lower = alt_text.to_ascii_lowercase();
    for tok in FORBIDDEN_URL_TOKENS {
        if lower.contains(tok) {
            return Err(PackageError::new(
                PackageErrorCode::ForbiddenExternalReference,
                format!("external reference token {tok:?} forbidden in alt_text"),
            ));
        }
    }
    Ok(())
}

pub fn is_valid_preset_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_PRESET_ID_BYTES {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    bytes
        .iter()
        .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_arbitrary_domain_independent_presets_and_alt_text() {
        let raw = br#"{
            "schema_version": 1,
            "scenes": {
                "vault_hall": { "art": "preset:tavern" },
                "airlock_b": { "art": "preset:orbital-airlock_7", "alt_text": "Frost-rimmed pressure hatch." },
                "parapet": { "art": "preset:custom_coastal_lighthouse" }
            }
        }"#;
        let doc = parse_presentation_bytes(raw).expect("valid presentation v1");
        assert_eq!(doc.schema_version, 1);
        assert_eq!(doc.scenes.len(), 3);
        assert_eq!(
            doc.scenes["airlock_b"].preset_id(),
            Some("orbital-airlock_7")
        );
        assert_eq!(
            doc.scenes["parapet"].preset_id(),
            Some("custom_coastal_lighthouse")
        );
    }

    #[test]
    fn rejects_legacy_studio_schema_urls_assets_duplicates_and_oversized() {
        let cases: &[(&[u8], PackageErrorCode)] = &[
            // Studio 0.4 prototype `version`/`rooms` shape rejected cleanly
            (
                br#"{"version":1,"rooms":{"hall":"tavern"}}"#,
                PackageErrorCode::InvalidPresentation,
            ),
            // Unknown schema version
            (
                br#"{"schema_version":2,"scenes":{}}"#,
                PackageErrorCode::UnsupportedSchema,
            ),
            // Duplicate keys
            (
                br#"{"schema_version":1,"scenes":{"hall":{"art":"preset:a"},"hall":{"art":"preset:b"}}}"#,
                PackageErrorCode::InvalidPresentation,
            ),
            // Unknown top-level or scene field
            (
                br#"{"schema_version":1,"scenes":{},"script":true}"#,
                PackageErrorCode::InvalidPresentation,
            ),
            (
                br#"{"schema_version":1,"scenes":{"hall":{"art":"preset:a","extra":1}}}"#,
                PackageErrorCode::InvalidPresentation,
            ),
            // Empty scene object
            (
                br#"{"schema_version":1,"scenes":{"hall":{}}}"#,
                PackageErrorCode::InvalidPresentation,
            ),
            // Unprefixed legacy style name or "auto" sentinel
            (
                br#"{"schema_version":1,"scenes":{"hall":{"art":"tavern"}}}"#,
                PackageErrorCode::InvalidPresentation,
            ),
            (
                br#"{"schema_version":1,"scenes":{"hall":{"art":"auto"}}}"#,
                PackageErrorCode::InvalidPresentation,
            ),
            // Deferred binary asset reference fails closed with UnsupportedMediaType
            (
                br#"{"schema_version":1,"scenes":{"hall":{"art":"asset:hall_bg"}}}"#,
                PackageErrorCode::UnsupportedMediaType,
            ),
            // External URLs rejected
            (
                br#"{"schema_version":1,"scenes":{"hall":{"art":"https://example.org/bg.png"}}}"#,
                PackageErrorCode::ForbiddenExternalReference,
            ),
            (
                br#"{"schema_version":1,"scenes":{"hall":{"art":"preset:tavern","alt_text":"see https://evil.test"}}}"#,
                PackageErrorCode::ForbiddenExternalReference,
            ),
            // Path traversal in scene id
            (
                br#"{"schema_version":1,"scenes":{"../secret":{"art":"preset:tavern"}}}"#,
                PackageErrorCode::InvalidPresentation,
            ),
            // Invalid preset syntax (uppercase / spaces)
            (
                br#"{"schema_version":1,"scenes":{"hall":{"art":"preset:Great Hall"}}}"#,
                PackageErrorCode::InvalidPresentation,
            ),
        ];

        for (raw, expected) in cases {
            let err = parse_presentation_bytes(raw).expect_err("must reject invalid presentation");
            assert_eq!(
                err.code,
                *expected,
                "unexpected code for {}: {err}",
                String::from_utf8_lossy(raw)
            );
        }

        let oversized = format!(
            r#"{{"schema_version":1,"scenes":{{}}}}{}"#,
            " ".repeat(MAX_PRESENTATION_BYTES)
        );
        assert_eq!(
            parse_presentation_bytes(oversized.as_bytes())
                .unwrap_err()
                .code,
            PackageErrorCode::SizeLimitExceeded
        );
    }
}
