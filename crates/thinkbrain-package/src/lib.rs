#![forbid(unsafe_code)]
//! Platform-independent ThinkBrain `.tbp` v2 single-file adventure package loader.
//!
//! Operates strictly on in-memory `&[u8]` slices with zero filesystem
//! dependency, enabling identical deterministic verification across native CLI,
//! `wasm32-wasip1`, browser WASM, and Android JNI hosts.
//!
//! # Trust separation
//! - **Signed publisher packages** carry exact outer entries
//!   `{"manifest.json", "manifest.json.sig", "payload.zip"}` and are verified
//!   via strict Ed25519 (`ed25519-dalek::VerifyingKey::verify_strict`) over raw
//!   `manifest.json` bytes **before** parsing JSON or touching `payload.zip`.
//! - **Explicitly unsigned local packages** omit `manifest.json.sig` AND
//!   explicitly set `"unsigned_local": true` in `manifest.json` (with no
//!   `key_id`/`issued_at`/`expires_at`), and are admitted ONLY when
//!   [`LoadPolicy::allow_unsigned`] is `true`.
//! - A failed signed package — or a signed package whose `manifest.json.sig`
//!   has been stripped — is **never** silently downgraded to unsigned.

mod presentation;
mod time;
mod trust;
mod zip_strict;

use ed25519_dalek::{Signer, SigningKey};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use thinkbrain_core::{CompiledWorld, JsonObj, compile_world_bytes_with_limits, parse_strict_json};
use thinkbrain_text::{Adapter, MAX_ALIAS_BYTES, TextBudgetReport};

pub use presentation::{
    MAX_PRESENTATION_ALT_TEXT_BYTES, MAX_PRESENTATION_BYTES, MAX_PRESENTATION_DEPTH,
    MAX_PRESENTATION_NODES, MAX_PRESENTATION_SCENE_ID_BYTES, MAX_PRESENTATION_SCENES,
    MAX_PRESET_ID_BYTES, PRESENTATION_MEDIA_TYPE, PRESENTATION_SCHEMA_VERSION,
    PresentationDocument, ScenePresentation, is_valid_preset_id, parse_presentation_bytes,
};
pub use trust::{
    LoadPolicy, PackageAdmissionTier, PackageTrust, TrustedKeyRegistry, TrustedPublisherKey,
};

pub const PACKAGE_FORMAT: &str = "tbp-v2";
pub const MANIFEST_SCHEMA_VERSION: i64 = 2;
pub const CATALOG_FORMAT: &str = "thinkbrain-catalog-v1";
pub const CATALOG_SCHEMA_VERSION: i64 = 1;

pub const MAX_ENVELOPE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;
pub const MAX_MANIFEST_NODES: usize = 4_096;
pub const MAX_CATALOG_BYTES: usize = 128 * 1024;
pub const MAX_CATALOG_NODES: usize = 8_192;
pub const MAX_GRAMMAR_BYTES: usize = MAX_ALIAS_BYTES;
pub const SIGNATURE_BYTES: usize = 64;
pub const CLOCK_SKEW_SECONDS: i64 = 300;
const MAX_OUTER_ENTRIES: usize = 3;
const MAX_INNER_ENTRIES: usize = 16;

const ALLOWED_COVER_IDS: &[&str] = &[
    "LANTERN_WATCH",
    "LOCKED_DOOR",
    "SECRET_TAVERN",
    "ERRATA_ARCHIVE",
    "ENERGY_BROADCAST",
    "LOCAL_IMPORT",
];

const FORBIDDEN_MAGIC_PREFIXES: &[&[u8]] = &[
    b"\x7fELF",
    b"PK\x03\x04",
    b"dex\n",
    b"\xca\xfe\xba\xbe",
    b"\x00asm",
    b"\x89PNG\r\n\x1a\n",
    b"\xff\xd8\xff",
    b"RIFF",
    b"MZ",
];

const FORBIDDEN_URL_TOKENS: &[&str] = &["http://", "https://", "file://", "javascript:", "data:"];

/// Machine-readable fail-closed error codes aligned with PKG-001 & Android PR #27.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PackageErrorCode {
    InvalidKeyRegistry,
    InvalidSignatureLength,
    UnknownKey,
    KeyRevoked,
    SignatureInvalid,
    KeyIdMismatch,
    UnsignedPackageNotAllowed,
    CannotDowngradeSignedPackage,
    AdmissionTierNotAllowed,
    MalformedEnvelope,
    DuplicateArchiveEntry,
    InvalidEnvelopeStructure,
    EncryptedEntry,
    DirectoryEntryForbidden,
    UnsupportedCompression,
    SpecialFileForbidden,
    CompressionBomb,
    SizeLimitExceeded,
    PathEscape,
    MalformedPayload,
    EntryCountExceeded,
    UndeclaredPayloadFile,
    PayloadSizeMismatch,
    PayloadHashMismatch,
    InvalidUtf8,
    InvalidJson,
    InvalidManifest,
    MissingManifestField,
    UnknownManifestField,
    UnsupportedSchema,
    UnsupportedFormat,
    InvalidAdventureId,
    InvalidReleaseVersion,
    InvalidTimestamp,
    ManifestNotYetValid,
    ManifestExpired,
    InvalidDisplay,
    ForbiddenExternalReference,
    InvalidPayloadSpec,
    InvalidInventory,
    InvalidPresentation,
    NonCanonicalInventory,
    ForbiddenFileType,
    UnsupportedMediaType,
    ForbiddenBinaryContent,
    ContentSizeMismatch,
    ContentHashMismatch,
    CoreCompileFailed,
    TextCompileFailed,
    InvalidCatalog,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackageError {
    pub code: PackageErrorCode,
    pub message: String,
}

impl PackageError {
    pub fn new(code: PackageErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for PackageError {}

/// Declarative inventory roles currently admitted by `.tbp` v2.
///
/// Reserved future binary/localisation roles (`artwork`, `audio`, `localisation`)
/// remain rejected fail-closed until bounded decoders and lazy asset budgets are specified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InventoryRole {
    World,
    Grammar,
    Presentation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InventoryEntry {
    pub path: String,
    pub role: InventoryRole,
    pub media_type: String,
    pub size_bytes: usize,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackageDisplay {
    pub title: String,
    pub publisher: String,
    pub genre: String,
    pub summary: String,
    pub cover_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackageManifest {
    pub adventure_id: String,
    pub release_version: String,
    pub release_sequence: u32,
    pub key_id: Option<String>,
    pub issued_at: Option<String>,
    pub expires_at: Option<String>,
    pub admission_tier: PackageAdmissionTier,
    pub display: PackageDisplay,
    pub inventory: Vec<InventoryEntry>,
}

/// Verified `.tbp` v2 package loaded purely from bytes.
#[derive(Debug, Clone)]
pub struct LoadedPackage {
    pub manifest: PackageManifest,
    pub trust: PackageTrust,
    pub world_bytes: Vec<u8>,
    pub grammar_bytes: Option<Vec<u8>>,
    pub presentation_bytes: Option<Vec<u8>>,
    pub presentation: Option<PresentationDocument>,
}

/// Compiled Core world plus optional `thinkbrain-text` adapter resolved from a `.tbp`.
pub struct CompiledPackage {
    pub manifest: PackageManifest,
    pub trust: PackageTrust,
    pub world: CompiledWorld,
    pub adapter: Option<Adapter>,
    pub presentation: Option<PresentationDocument>,
}

/// Structured report returned by [`LoadedPackage::check_with_report`].
#[derive(Debug, Clone, Serialize)]
pub struct PackageCheckReport {
    pub valid: bool,
    pub world_id: String,
    pub manifest: PackageManifest,
    pub trust: PackageTrust,
    pub free_text_enabled: bool,
    pub world_bytes: usize,
    pub grammar_bytes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presentation_bytes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presentation_scenes: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_report: Option<TextBudgetReport>,
}

impl LoadedPackage {
    pub fn free_text_enabled(&self) -> bool {
        self.grammar_bytes.is_some()
    }

    /// Compile the contained Core world and optional text-adapter grammar using
    /// the package's verified admission tier limits.
    pub fn compile(&self) -> Result<CompiledPackage, PackageError> {
        let world = compile_world_bytes_with_limits(
            &self.world_bytes,
            self.manifest.admission_tier.core_limits(),
        )
        .map_err(|err| {
            PackageError::new(
                PackageErrorCode::CoreCompileFailed,
                format!("Core world compilation failed: {err}"),
            )
        })?;
        let adapter = match &self.grammar_bytes {
            Some(grammar) => {
                let compiled = Adapter::compile_with_limits(
                    &self.world_bytes,
                    grammar,
                    self.manifest.admission_tier.text_limits(),
                )
                .map_err(|err| {
                    PackageError::new(
                        PackageErrorCode::TextCompileFailed,
                        format!("text grammar compilation failed: {err}"),
                    )
                })?;
                Some(compiled)
            }
            None => None,
        };
        Ok(CompiledPackage {
            manifest: self.manifest.clone(),
            trust: self.trust.clone(),
            world,
            adapter,
            presentation: self.presentation.clone(),
        })
    }

    /// Validate and compile the contained Core world and optional grammar,
    /// returning a structured check & budget report.
    pub fn check_with_report(&self) -> Result<PackageCheckReport, PackageError> {
        let world = compile_world_bytes_with_limits(
            &self.world_bytes,
            self.manifest.admission_tier.core_limits(),
        )
        .map_err(|err| {
            PackageError::new(
                PackageErrorCode::CoreCompileFailed,
                format!("Core world compilation failed: {err}"),
            )
        })?;
        let text_report = match &self.grammar_bytes {
            Some(grammar) => {
                let (_adapter, report) = Adapter::compile_with_limits_and_report(
                    &self.world_bytes,
                    grammar,
                    self.manifest.admission_tier.text_limits(),
                    self.manifest.admission_tier.as_str(),
                )
                .map_err(|err| {
                    PackageError::new(
                        PackageErrorCode::TextCompileFailed,
                        format!("text grammar compilation failed: {err}"),
                    )
                })?;
                Some(report)
            }
            None => None,
        };
        let session = thinkbrain_core::Session::new(world, 0);
        let obs = session.observe().map_err(|err| {
            PackageError::new(
                PackageErrorCode::CoreCompileFailed,
                format!("initial world observation failed: {err}"),
            )
        })?;
        Ok(PackageCheckReport {
            valid: true,
            world_id: obs.world_id,
            manifest: self.manifest.clone(),
            trust: self.trust.clone(),
            free_text_enabled: self.grammar_bytes.is_some(),
            world_bytes: self.world_bytes.len(),
            grammar_bytes: self.grammar_bytes.as_ref().map(Vec::len),
            presentation_bytes: self.presentation_bytes.as_ref().map(Vec::len),
            presentation_scenes: self.presentation.as_ref().map(|p| p.scenes.len()),
            text_report,
        })
    }
}

/// Verified entry in a signed `thinkbrain-catalog-v1` Bookshop catalog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CatalogEdition {
    pub adventure_id: String,
    pub title: String,
    pub creator: String,
    pub genre: String,
    pub synopsis: String,
    pub cover_id: String,
    pub is_free: bool,
    pub price_label: String,
    pub free_text_capable: bool,
    pub release_version: String,
    pub release_sequence: u32,
    pub admission_tier: PackageAdmissionTier,
    pub download_path: String,
    pub size_bytes: usize,
    pub sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub play_product_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VerifiedCatalog {
    pub key_id: String,
    pub issued_at: String,
    pub expires_at: String,
    pub editions: Vec<CatalogEdition>,
}

/// Parameters for building a deterministic `.tbp` v2 package.
#[derive(Debug, Clone)]
pub struct PackSpec<'a> {
    pub adventure_id: &'a str,
    pub release_version: &'a str,
    pub release_sequence: u32,
    pub admission_tier: PackageAdmissionTier,
    pub title: &'a str,
    pub publisher: &'a str,
    pub genre: &'a str,
    pub summary: &'a str,
    pub cover_id: &'a str,
    pub world_bytes: &'a [u8],
    pub grammar_bytes: Option<&'a [u8]>,
    pub presentation_bytes: Option<&'a [u8]>,
}

/// Load and verify a `.tbp` v2 package purely from in-memory bytes.
///
/// Enforces PKG-001 mandatory verification order:
/// 1. Outer size & exact ZIP envelope structure.
/// 2. If `manifest.json.sig` is present: Ed25519 verification over raw
///    `manifest.json` bytes **before** parsing JSON or reading `payload.zip`
///    (never downgraded to unsigned on failure).
/// 3. If `manifest.json.sig` is absent: requires `policy.allow_unsigned == true`
///    AND explicit `"unsigned_local": true` in `manifest.json` (stripped signed
///    manifests fail closed with `CannotDowngradeSignedPackage`).
/// 4. Strict manifest schema, admission-tier cap, expiry window, and inventory.
/// 5. Exact `payload.zip` byte length and SHA-256.
/// 6. Inner 1-to-1 inventory extraction with bounded inflate, compression-bomb
///    guard, exact per-file SHA-256, and content-safety checks.
pub fn load_package(raw_bytes: &[u8], policy: &LoadPolicy) -> Result<LoadedPackage, PackageError> {
    if raw_bytes.is_empty() || raw_bytes.len() > MAX_ENVELOPE_BYTES {
        return Err(PackageError::new(
            PackageErrorCode::SizeLimitExceeded,
            format!(
                "outer .tbp size {} out of bounds (1..={MAX_ENVELOPE_BYTES})",
                raw_bytes.len()
            ),
        ));
    }

    let outer = zip_strict::StrictZip::parse(
        raw_bytes,
        MAX_OUTER_ENTRIES,
        PackageErrorCode::MalformedEnvelope,
    )?;
    let names = outer.entry_names();
    let is_signed_envelope = match names.as_slice() {
        ["manifest.json", "manifest.json.sig", "payload.zip"] => true,
        ["manifest.json", "payload.zip"] => false,
        other => {
            return Err(PackageError::new(
                PackageErrorCode::InvalidEnvelopeStructure,
                format!("unexpected outer .tbp entries: {other:?}"),
            ));
        }
    };

    if !is_signed_envelope && !policy.allow_unsigned {
        return Err(PackageError::new(
            PackageErrorCode::UnsignedPackageNotAllowed,
            "unsigned local .tbp packages are not permitted under the active load policy",
        ));
    }

    let manifest_bytes = outer.read_entry(
        "manifest.json",
        MAX_MANIFEST_BYTES,
        PackageErrorCode::MalformedEnvelope,
    )?;

    // For signed packages, verify Ed25519 signature over raw manifest bytes BEFORE parsing JSON.
    let verified_key_id = if is_signed_envelope {
        let sig_meta = outer.entry_meta("manifest.json.sig").ok_or_else(|| {
            PackageError::new(
                PackageErrorCode::InvalidEnvelopeStructure,
                "missing manifest.json.sig",
            )
        })?;
        if sig_meta.uncompressed_size != SIGNATURE_BYTES {
            return Err(PackageError::new(
                PackageErrorCode::InvalidSignatureLength,
                format!("manifest.json.sig must be exact {SIGNATURE_BYTES} bytes"),
            ));
        }
        let sig_bytes = outer.read_entry(
            "manifest.json.sig",
            SIGNATURE_BYTES,
            PackageErrorCode::MalformedEnvelope,
        )?;
        Some(
            policy
                .trusted_keys
                .verify_detached_signature(&manifest_bytes, &sig_bytes)?,
        )
    } else {
        None
    };

    let parsed = parse_strict_json(&manifest_bytes, MAX_MANIFEST_BYTES, 12, MAX_MANIFEST_NODES)
        .map_err(|err| {
            PackageError::new(
                PackageErrorCode::InvalidJson,
                format!("malformed manifest.json: {err}"),
            )
        })?;
    let root = parsed.as_obj().ok_or_else(|| {
        PackageError::new(
            PackageErrorCode::InvalidManifest,
            "manifest.json root must be a JSON object",
        )
    })?;

    // Guard against stripped-signature downgrade attacks on unsigned envelopes.
    if !is_signed_envelope
        && (root.contains_key("key_id")
            || root.contains_key("issued_at")
            || root.contains_key("expires_at")
            || root.get("unsigned_local").and_then(|v| v.as_bool()) != Some(true))
    {
        return Err(PackageError::new(
            PackageErrorCode::CannotDowngradeSignedPackage,
            "package without manifest.json.sig must explicitly set unsigned_local=true and omit signing fields",
        ));
    }

    let expected_keys: &[&str] = if is_signed_envelope {
        &[
            "schema_version",
            "package_format",
            "adventure_id",
            "release_version",
            "release_sequence",
            "key_id",
            "issued_at",
            "expires_at",
            "admission_tier",
            "display",
            "payload",
            "inventory",
        ]
    } else {
        &[
            "schema_version",
            "package_format",
            "unsigned_local",
            "adventure_id",
            "release_version",
            "release_sequence",
            "admission_tier",
            "display",
            "payload",
            "inventory",
        ]
    };
    require_exact_keys(root, expected_keys)?;

    if root.get("schema_version").and_then(|v| v.as_i64()) != Some(MANIFEST_SCHEMA_VERSION) {
        return Err(PackageError::new(
            PackageErrorCode::UnsupportedSchema,
            format!("expected schema_version == {MANIFEST_SCHEMA_VERSION}"),
        ));
    }
    if root.get("package_format").and_then(|v| v.as_str()) != Some(PACKAGE_FORMAT) {
        return Err(PackageError::new(
            PackageErrorCode::UnsupportedFormat,
            format!("expected package_format == {PACKAGE_FORMAT:?}"),
        ));
    }

    let adventure_id = require_str(root, "adventure_id", PackageErrorCode::InvalidAdventureId)?;
    if !is_valid_adventure_id(adventure_id) {
        return Err(PackageError::new(
            PackageErrorCode::InvalidAdventureId,
            format!("invalid adventure_id {adventure_id:?}"),
        ));
    }
    let release_version = require_str(
        root,
        "release_version",
        PackageErrorCode::InvalidReleaseVersion,
    )?;
    if !is_valid_semver(release_version) {
        return Err(PackageError::new(
            PackageErrorCode::InvalidReleaseVersion,
            format!("invalid release_version {release_version:?}"),
        ));
    }
    let seq_i64 = root
        .get("release_sequence")
        .and_then(|v| v.as_i64())
        .filter(|&n| (1..=i64::from(i32::MAX)).contains(&n))
        .ok_or_else(|| {
            PackageError::new(
                PackageErrorCode::InvalidManifest,
                "release_sequence must be an integer in 1..=2147483647",
            )
        })?;
    let release_sequence = seq_i64 as u32;

    let (key_id, issued_at, expires_at) = if let Some(ref verified_kid) = verified_key_id {
        let manifest_kid = require_str(root, "key_id", PackageErrorCode::InvalidManifest)?;
        if manifest_kid != verified_kid {
            return Err(PackageError::new(
                PackageErrorCode::KeyIdMismatch,
                format!("manifest key_id {manifest_kid:?} != verified key {verified_kid:?}"),
            ));
        }
        let issued_raw = require_str(root, "issued_at", PackageErrorCode::InvalidTimestamp)?;
        let expires_raw = require_str(root, "expires_at", PackageErrorCode::InvalidTimestamp)?;
        validate_timestamp_window(
            issued_raw,
            expires_raw,
            policy.now_epoch_seconds,
            policy.enforce_expiry,
        )?;
        (
            Some(manifest_kid.to_owned()),
            Some(issued_raw.to_owned()),
            Some(expires_raw.to_owned()),
        )
    } else {
        (None, None, None)
    };

    let tier_raw = require_str(root, "admission_tier", PackageErrorCode::InvalidManifest)?;
    let admission_tier = PackageAdmissionTier::parse(tier_raw)?;
    if admission_tier > policy.max_admission_tier {
        return Err(PackageError::new(
            PackageErrorCode::AdmissionTierNotAllowed,
            format!(
                "package requires admission tier {:?}, exceeding host policy limit {:?}",
                admission_tier.as_str(),
                policy.max_admission_tier.as_str()
            ),
        ));
    }

    let display_obj = root
        .get("display")
        .and_then(|v| v.as_obj())
        .ok_or_else(|| {
            PackageError::new(PackageErrorCode::InvalidDisplay, "missing display object")
        })?;
    require_exact_keys_with(
        display_obj,
        &["title", "publisher", "genre", "summary", "cover_id"],
        PackageErrorCode::InvalidDisplay,
    )?;
    let display = PackageDisplay {
        title: require_safe_display_str(display_obj, "title", 120)?,
        publisher: require_safe_display_str(display_obj, "publisher", 120)?,
        genre: require_safe_display_str(display_obj, "genre", 80)?,
        summary: require_safe_display_str(display_obj, "summary", 400)?,
        cover_id: {
            let cid = require_str(display_obj, "cover_id", PackageErrorCode::InvalidDisplay)?;
            if !ALLOWED_COVER_IDS.contains(&cid) {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidDisplay,
                    format!("unsupported cover_id {cid:?}"),
                ));
            }
            cid.to_owned()
        },
    };

    let payload_obj = root
        .get("payload")
        .and_then(|v| v.as_obj())
        .ok_or_else(|| {
            PackageError::new(
                PackageErrorCode::InvalidPayloadSpec,
                "missing payload object",
            )
        })?;
    require_exact_keys_with(
        payload_obj,
        &["format", "size_bytes", "sha256"],
        PackageErrorCode::InvalidPayloadSpec,
    )?;
    if payload_obj.get("format").and_then(|v| v.as_str()) != Some("zip") {
        return Err(PackageError::new(
            PackageErrorCode::InvalidPayloadSpec,
            "payload.format must be \"zip\"",
        ));
    }
    let declared_payload_size = payload_obj
        .get("size_bytes")
        .and_then(|v| v.as_i64())
        .and_then(|n| usize::try_from(n).ok())
        .filter(|&n| (22..=MAX_ENVELOPE_BYTES).contains(&n))
        .ok_or_else(|| {
            PackageError::new(
                PackageErrorCode::InvalidPayloadSpec,
                "payload.size_bytes out of bounds",
            )
        })?;
    let declared_payload_sha =
        require_str(payload_obj, "sha256", PackageErrorCode::InvalidPayloadSpec)?;
    if !is_sha256_hex(declared_payload_sha) {
        return Err(PackageError::new(
            PackageErrorCode::InvalidPayloadSpec,
            "payload.sha256 must be 64 lowercase hex characters",
        ));
    }

    let inv_arr = root
        .get("inventory")
        .and_then(|v| v.as_arr())
        .ok_or_else(|| {
            PackageError::new(
                PackageErrorCode::InvalidInventory,
                "missing inventory array",
            )
        })?;
    if inv_arr.is_empty() || inv_arr.len() > MAX_INNER_ENTRIES {
        return Err(PackageError::new(
            PackageErrorCode::InvalidInventory,
            format!("inventory entry count {} out of bounds", inv_arr.len()),
        ));
    }

    let max_world_bytes = admission_tier.max_world_bytes();
    let mut inventory = Vec::with_capacity(inv_arr.len());
    let mut inv_by_path: BTreeMap<String, (usize, String, InventoryRole)> = BTreeMap::new();
    let mut prev_path: Option<&str> = None;

    for entry in inv_arr {
        let obj = entry.as_obj().ok_or_else(|| {
            PackageError::new(
                PackageErrorCode::InvalidInventory,
                "inventory entry must be an object",
            )
        })?;
        require_exact_keys_with(
            obj,
            &["path", "size_bytes", "sha256", "media_type", "role"],
            PackageErrorCode::InvalidInventory,
        )?;
        let path = require_str(obj, "path", PackageErrorCode::InvalidInventory)?;
        if let Some(prev) = prev_path
            && path <= prev
        {
            return Err(PackageError::new(
                PackageErrorCode::NonCanonicalInventory,
                "inventory must be strictly sorted lexicographically by path",
            ));
        }
        prev_path = Some(path);

        let role_str = require_str(obj, "role", PackageErrorCode::InvalidInventory)?;
        let media_type = require_str(obj, "media_type", PackageErrorCode::InvalidInventory)?;
        let size_bytes = obj
            .get("size_bytes")
            .and_then(|v| v.as_i64())
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n >= 1)
            .ok_or_else(|| {
                PackageError::new(
                    PackageErrorCode::InvalidInventory,
                    format!("invalid size_bytes for {path:?}"),
                )
            })?;
        let sha = require_str(obj, "sha256", PackageErrorCode::InvalidInventory)?;
        if !is_sha256_hex(sha) {
            return Err(PackageError::new(
                PackageErrorCode::InvalidInventory,
                format!("invalid sha256 for {path:?}"),
            ));
        }

        let role = match (path, role_str, media_type) {
            ("world.json", "world", "application/vnd.thinkbrain.world+json") => {
                if size_bytes > max_world_bytes {
                    return Err(PackageError::new(
                        PackageErrorCode::SizeLimitExceeded,
                        format!(
                            "world.json size {size_bytes} exceeds {} limit {max_world_bytes}",
                            admission_tier.as_str()
                        ),
                    ));
                }
                InventoryRole::World
            }
            ("grammar.json", "grammar", "application/vnd.thinkbrain.grammar+json") => {
                if size_bytes > MAX_GRAMMAR_BYTES {
                    return Err(PackageError::new(
                        PackageErrorCode::SizeLimitExceeded,
                        format!("grammar.json size {size_bytes} exceeds limit {MAX_GRAMMAR_BYTES}"),
                    ));
                }
                InventoryRole::Grammar
            }
            ("presentation.json", "presentation", PRESENTATION_MEDIA_TYPE) => {
                if size_bytes > MAX_PRESENTATION_BYTES {
                    return Err(PackageError::new(
                        PackageErrorCode::SizeLimitExceeded,
                        format!(
                            "presentation.json size {size_bytes} exceeds limit {MAX_PRESENTATION_BYTES}"
                        ),
                    ));
                }
                InventoryRole::Presentation
            }
            (_, "artwork" | "audio" | "localisation", _) => {
                return Err(PackageError::new(
                    PackageErrorCode::UnsupportedMediaType,
                    format!(
                        "reserved future asset role {role_str:?} ({path:?}) is not yet enabled in tbp-v2"
                    ),
                ));
            }
            ("world.json" | "grammar.json" | "presentation.json", _, _) => {
                return Err(PackageError::new(
                    PackageErrorCode::UnsupportedMediaType,
                    format!(
                        "mismatched role {role_str:?} / media_type {media_type:?} for {path:?}"
                    ),
                ));
            }
            _ => {
                return Err(PackageError::new(
                    PackageErrorCode::ForbiddenFileType,
                    format!("disallowed inventory file {path:?}"),
                ));
            }
        };

        inv_by_path.insert(path.to_owned(), (size_bytes, sha.to_owned(), role));
        inventory.push(InventoryEntry {
            path: path.to_owned(),
            role,
            media_type: media_type.to_owned(),
            size_bytes,
            sha256: sha.to_owned(),
        });
    }
    if !inv_by_path.contains_key("world.json") {
        return Err(PackageError::new(
            PackageErrorCode::InvalidInventory,
            "inventory must include world.json",
        ));
    }

    // Verify exact payload.zip size and SHA-256 before opening inner ZIP.
    let payload_bytes = outer.read_entry(
        "payload.zip",
        declared_payload_size,
        PackageErrorCode::MalformedEnvelope,
    )?;
    if payload_bytes.len() != declared_payload_size {
        return Err(PackageError::new(
            PackageErrorCode::PayloadSizeMismatch,
            format!(
                "payload.zip size {} != declared {declared_payload_size}",
                payload_bytes.len()
            ),
        ));
    }
    let actual_payload_sha = sha256_hex(&payload_bytes);
    if actual_payload_sha != declared_payload_sha {
        return Err(PackageError::new(
            PackageErrorCode::PayloadHashMismatch,
            "payload.zip SHA-256 mismatch",
        ));
    }

    let inner = zip_strict::StrictZip::parse(
        &payload_bytes,
        inv_by_path.len(),
        PackageErrorCode::MalformedPayload,
    )?;
    let inner_names: BTreeSet<&str> = inner.entry_names().into_iter().collect();
    let expected_names: BTreeSet<&str> = inv_by_path.keys().map(String::as_str).collect();
    if inner_names != expected_names {
        return Err(PackageError::new(
            PackageErrorCode::UndeclaredPayloadFile,
            "inner payload.zip entries do not match manifest inventory 1-to-1",
        ));
    }

    let mut world_bytes: Option<Vec<u8>> = None;
    let mut grammar_bytes: Option<Vec<u8>> = None;
    let mut presentation_bytes: Option<Vec<u8>> = None;
    let mut presentation: Option<PresentationDocument> = None;
    for (path, (declared_size, declared_sha, role)) in &inv_by_path {
        let content = inner.read_entry(path, *declared_size, PackageErrorCode::MalformedPayload)?;
        if content.len() != *declared_size {
            return Err(PackageError::new(
                PackageErrorCode::ContentSizeMismatch,
                format!("content size mismatch for {path:?}"),
            ));
        }
        if sha256_hex(&content) != *declared_sha {
            return Err(PackageError::new(
                PackageErrorCode::ContentHashMismatch,
                format!("content SHA-256 mismatch for {path:?}"),
            ));
        }
        check_text_payload_safety(&content, path)?;
        match role {
            InventoryRole::World => world_bytes = Some(content),
            InventoryRole::Grammar => grammar_bytes = Some(content),
            InventoryRole::Presentation => {
                let parsed = parse_presentation_bytes(&content)?;
                presentation = Some(parsed);
                presentation_bytes = Some(content);
            }
        }
    }

    let manifest_sha256 = sha256_hex(&manifest_bytes);
    let trust = match verified_key_id {
        Some(kid) => PackageTrust::SignedPublisher {
            key_id: kid,
            manifest_sha256,
            payload_sha256: actual_payload_sha,
        },
        None => PackageTrust::UnsignedLocal {
            manifest_sha256,
            payload_sha256: actual_payload_sha,
        },
    };

    Ok(LoadedPackage {
        manifest: PackageManifest {
            adventure_id: adventure_id.to_owned(),
            release_version: release_version.to_owned(),
            release_sequence,
            key_id,
            issued_at,
            expires_at,
            admission_tier,
            display,
            inventory,
        },
        trust,
        world_bytes: world_bytes.expect("world.json verified present"),
        grammar_bytes,
        presentation_bytes,
        presentation,
    })
}

/// Verify an Ed25519-signed `thinkbrain-catalog-v1` remote Bookshop catalog
/// (`catalog.json` + 64-byte `catalog.json.sig`) purely from bytes.
pub fn verify_catalog(
    catalog_bytes: &[u8],
    sig_bytes: &[u8],
    registry: &TrustedKeyRegistry,
    now_epoch_seconds: Option<i64>,
    enforce_expiry: bool,
) -> Result<VerifiedCatalog, PackageError> {
    if catalog_bytes.is_empty() || catalog_bytes.len() > MAX_CATALOG_BYTES {
        return Err(PackageError::new(
            PackageErrorCode::SizeLimitExceeded,
            format!(
                "catalog.json size {} exceeds {MAX_CATALOG_BYTES}",
                catalog_bytes.len()
            ),
        ));
    }
    let verified_kid = registry.verify_detached_signature(catalog_bytes, sig_bytes)?;
    let parsed = parse_strict_json(catalog_bytes, MAX_CATALOG_BYTES, 12, MAX_CATALOG_NODES)
        .map_err(|err| {
            PackageError::new(
                PackageErrorCode::InvalidCatalog,
                format!("malformed catalog.json: {err}"),
            )
        })?;
    let root = parsed.as_obj().ok_or_else(|| {
        PackageError::new(
            PackageErrorCode::InvalidCatalog,
            "catalog.json root must be an object",
        )
    })?;
    require_exact_keys_with(
        root,
        &[
            "schema_version",
            "catalog_format",
            "key_id",
            "issued_at",
            "expires_at",
            "editions",
        ],
        PackageErrorCode::InvalidCatalog,
    )?;
    if root.get("schema_version").and_then(|v| v.as_i64()) != Some(CATALOG_SCHEMA_VERSION) {
        return Err(PackageError::new(
            PackageErrorCode::UnsupportedSchema,
            "expected catalog schema_version == 1",
        ));
    }
    if root.get("catalog_format").and_then(|v| v.as_str()) != Some(CATALOG_FORMAT) {
        return Err(PackageError::new(
            PackageErrorCode::UnsupportedFormat,
            "expected catalog_format == \"thinkbrain-catalog-v1\"",
        ));
    }
    if require_str(root, "key_id", PackageErrorCode::InvalidCatalog)? != verified_kid {
        return Err(PackageError::new(
            PackageErrorCode::KeyIdMismatch,
            "catalog key_id does not match signing key",
        ));
    }
    let issued_at = require_str(root, "issued_at", PackageErrorCode::InvalidTimestamp)?;
    let expires_at = require_str(root, "expires_at", PackageErrorCode::InvalidTimestamp)?;
    validate_timestamp_window(issued_at, expires_at, now_epoch_seconds, enforce_expiry)?;

    let arr = root
        .get("editions")
        .and_then(|v| v.as_arr())
        .filter(|a| a.len() <= 64)
        .ok_or_else(|| {
            PackageError::new(
                PackageErrorCode::InvalidCatalog,
                "editions must be an array of at most 64 entries",
            )
        })?;
    let mut seen_ids = BTreeSet::new();
    let mut editions = Vec::with_capacity(arr.len());
    for entry in arr {
        let obj = entry.as_obj().ok_or_else(|| {
            PackageError::new(
                PackageErrorCode::InvalidCatalog,
                "catalog edition must be an object",
            )
        })?;
        let adv_id = require_str(obj, "adventure_id", PackageErrorCode::InvalidCatalog)?;
        if !is_valid_adventure_id(adv_id) || !seen_ids.insert(adv_id.to_owned()) {
            return Err(PackageError::new(
                PackageErrorCode::InvalidCatalog,
                format!("invalid or duplicate adventure_id {adv_id:?}"),
            ));
        }
        let version = require_str(obj, "release_version", PackageErrorCode::InvalidCatalog)?;
        if !is_valid_semver(version) {
            return Err(PackageError::new(
                PackageErrorCode::InvalidCatalog,
                format!("invalid release_version {version:?}"),
            ));
        }
        let seq = obj
            .get("release_sequence")
            .and_then(|v| v.as_i64())
            .filter(|&n| (1..=i64::from(i32::MAX)).contains(&n))
            .ok_or_else(|| {
                PackageError::new(PackageErrorCode::InvalidCatalog, "invalid release_sequence")
            })? as u32;
        let tier = PackageAdmissionTier::parse(require_str(
            obj,
            "admission_tier",
            PackageErrorCode::InvalidCatalog,
        )?)?;
        let dl_path = require_str(obj, "download_path", PackageErrorCode::InvalidCatalog)?;
        if !is_valid_download_path(dl_path) {
            return Err(PackageError::new(
                PackageErrorCode::InvalidCatalog,
                format!("disallowed download_path {dl_path:?}"),
            ));
        }
        let size_bytes = obj
            .get("size_bytes")
            .and_then(|v| v.as_i64())
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| (1..=MAX_ENVELOPE_BYTES).contains(&n))
            .ok_or_else(|| {
                PackageError::new(PackageErrorCode::InvalidCatalog, "invalid size_bytes")
            })?;
        let sha = require_str(obj, "sha256", PackageErrorCode::InvalidCatalog)?;
        if !is_sha256_hex(sha) {
            return Err(PackageError::new(
                PackageErrorCode::InvalidCatalog,
                "invalid sha256",
            ));
        }
        let cover_id = require_str(obj, "cover_id", PackageErrorCode::InvalidCatalog)?;
        if !ALLOWED_COVER_IDS.contains(&cover_id) {
            return Err(PackageError::new(
                PackageErrorCode::InvalidCatalog,
                format!("unsupported cover_id {cover_id:?}"),
            ));
        }
        let is_free = obj
            .get("is_free")
            .and_then(|v| v.as_bool())
            .ok_or_else(|| {
                PackageError::new(PackageErrorCode::InvalidCatalog, "missing is_free")
            })?;
        let free_text_capable = obj
            .get("free_text_capable")
            .and_then(|v| v.as_bool())
            .ok_or_else(|| {
                PackageError::new(
                    PackageErrorCode::InvalidCatalog,
                    "missing free_text_capable",
                )
            })?;
        let play_product_id = match obj.get("play_product_id") {
            None => None,
            Some(v) => match v.as_str() {
                Some(raw) => {
                    let trimmed = raw.trim();
                    if trimmed.is_empty() {
                        None
                    } else if is_valid_play_product_id(trimmed) {
                        Some(trimmed.to_owned())
                    } else {
                        return Err(PackageError::new(
                            PackageErrorCode::InvalidCatalog,
                            format!("invalid play_product_id {trimmed:?}"),
                        ));
                    }
                }
                None => {
                    return Err(PackageError::new(
                        PackageErrorCode::InvalidCatalog,
                        "play_product_id must be a string",
                    ));
                }
            },
        };
        editions.push(CatalogEdition {
            adventure_id: adv_id.to_owned(),
            title: require_safe_display_str(obj, "title", 120)?,
            creator: require_safe_display_str(obj, "creator", 120)?,
            genre: require_safe_display_str(obj, "genre", 80)?,
            synopsis: require_safe_display_str(obj, "synopsis", 400)?,
            cover_id: cover_id.to_owned(),
            is_free,
            price_label: require_safe_display_str(obj, "price_label", 80)?,
            free_text_capable,
            release_version: version.to_owned(),
            release_sequence: seq,
            admission_tier: tier,
            download_path: dl_path.to_owned(),
            size_bytes,
            sha256: sha.to_owned(),
            play_product_id,
        });
    }

    Ok(VerifiedCatalog {
        key_id: verified_kid,
        issued_at: issued_at.to_owned(),
        expires_at: expires_at.to_owned(),
        editions,
    })
}

/// Build a deterministic Ed25519-signed `.tbp` v2 package compatible with
/// Android PR #27 and `scripts/tbp_v2_tool.py`.
pub fn pack_signed(
    spec: &PackSpec<'_>,
    signing_key: &SigningKey,
    key_id: &str,
    issued_at: &str,
    expires_at: &str,
) -> Result<Vec<u8>, PackageError> {
    if !is_valid_key_id(key_id) {
        return Err(PackageError::new(
            PackageErrorCode::InvalidManifest,
            format!("invalid key_id {key_id:?}"),
        ));
    }
    validate_timestamp_window(issued_at, expires_at, None, false)?;
    let (payload_zip, inventory_json) = prepare_pack_payload(spec)?;
    let manifest_val = serde_json::json!({
        "admission_tier": spec.admission_tier.as_str(),
        "adventure_id": spec.adventure_id,
        "display": {
            "cover_id": spec.cover_id,
            "genre": spec.genre,
            "publisher": spec.publisher,
            "summary": spec.summary,
            "title": spec.title,
        },
        "expires_at": expires_at,
        "inventory": inventory_json,
        "issued_at": issued_at,
        "key_id": key_id,
        "package_format": PACKAGE_FORMAT,
        "payload": {
            "format": "zip",
            "sha256": sha256_hex(&payload_zip),
            "size_bytes": payload_zip.len(),
        },
        "release_sequence": spec.release_sequence,
        "release_version": spec.release_version,
        "schema_version": MANIFEST_SCHEMA_VERSION,
    });
    let mut manifest_bytes = serde_json::to_vec(&manifest_val).map_err(|err| {
        PackageError::new(
            PackageErrorCode::InvalidJson,
            format!("manifest serialisation failed: {err}"),
        )
    })?;
    manifest_bytes.push(b'\n');
    let sig = signing_key.sign(&manifest_bytes).to_bytes();
    let outer = zip_strict::write_deterministic_zip(
        &[
            ("manifest.json", &manifest_bytes),
            ("manifest.json.sig", &sig),
            ("payload.zip", &payload_zip),
        ],
        false,
    )?;
    if outer.len() > MAX_ENVELOPE_BYTES {
        return Err(PackageError::new(
            PackageErrorCode::SizeLimitExceeded,
            "packed .tbp exceeds 4 MiB envelope limit",
        ));
    }
    Ok(outer)
}

/// Build a deterministic, explicitly unsigned local `.tbp` v2 package
/// (`{"manifest.json", "payload.zip"}` with `"unsigned_local": true`).
pub fn pack_unsigned(spec: &PackSpec<'_>) -> Result<Vec<u8>, PackageError> {
    let (payload_zip, inventory_json) = prepare_pack_payload(spec)?;
    let manifest_val = serde_json::json!({
        "admission_tier": spec.admission_tier.as_str(),
        "adventure_id": spec.adventure_id,
        "display": {
            "cover_id": spec.cover_id,
            "genre": spec.genre,
            "publisher": spec.publisher,
            "summary": spec.summary,
            "title": spec.title,
        },
        "inventory": inventory_json,
        "package_format": PACKAGE_FORMAT,
        "payload": {
            "format": "zip",
            "sha256": sha256_hex(&payload_zip),
            "size_bytes": payload_zip.len(),
        },
        "release_sequence": spec.release_sequence,
        "release_version": spec.release_version,
        "schema_version": MANIFEST_SCHEMA_VERSION,
        "unsigned_local": true,
    });
    let mut manifest_bytes = serde_json::to_vec(&manifest_val).map_err(|err| {
        PackageError::new(
            PackageErrorCode::InvalidJson,
            format!("manifest serialisation failed: {err}"),
        )
    })?;
    manifest_bytes.push(b'\n');
    let outer = zip_strict::write_deterministic_zip(
        &[
            ("manifest.json", &manifest_bytes),
            ("payload.zip", &payload_zip),
        ],
        false,
    )?;
    if outer.len() > MAX_ENVELOPE_BYTES {
        return Err(PackageError::new(
            PackageErrorCode::SizeLimitExceeded,
            "packed .tbp exceeds 4 MiB envelope limit",
        ));
    }
    Ok(outer)
}

fn prepare_pack_payload(
    spec: &PackSpec<'_>,
) -> Result<(Vec<u8>, Vec<serde_json::Value>), PackageError> {
    if !is_valid_adventure_id(spec.adventure_id) {
        return Err(PackageError::new(
            PackageErrorCode::InvalidAdventureId,
            format!("invalid adventure_id {:?}", spec.adventure_id),
        ));
    }
    if !is_valid_semver(spec.release_version) {
        return Err(PackageError::new(
            PackageErrorCode::InvalidReleaseVersion,
            format!("invalid release_version {:?}", spec.release_version),
        ));
    }
    if spec.release_sequence == 0 || spec.release_sequence > i32::MAX as u32 {
        return Err(PackageError::new(
            PackageErrorCode::InvalidManifest,
            "release_sequence must be 1..=2147483647",
        ));
    }
    validate_safe_display_slice(spec.title, "title", 120)?;
    validate_safe_display_slice(spec.publisher, "publisher", 120)?;
    validate_safe_display_slice(spec.genre, "genre", 80)?;
    validate_safe_display_slice(spec.summary, "summary", 400)?;
    if !ALLOWED_COVER_IDS.contains(&spec.cover_id) {
        return Err(PackageError::new(
            PackageErrorCode::InvalidDisplay,
            format!("unsupported cover_id {:?}", spec.cover_id),
        ));
    }
    let max_world = spec.admission_tier.max_world_bytes();
    if spec.world_bytes.is_empty() || spec.world_bytes.len() > max_world {
        return Err(PackageError::new(
            PackageErrorCode::SizeLimitExceeded,
            format!(
                "world.json size {} out of bounds (1..={max_world})",
                spec.world_bytes.len()
            ),
        ));
    }
    check_text_payload_safety(spec.world_bytes, "world.json")?;

    let mut inner_entries: Vec<(&str, &[u8])> = Vec::new();
    let mut inv_json: Vec<serde_json::Value> = Vec::new();

    if let Some(grammar) = spec.grammar_bytes {
        if grammar.is_empty() || grammar.len() > MAX_GRAMMAR_BYTES {
            return Err(PackageError::new(
                PackageErrorCode::SizeLimitExceeded,
                format!(
                    "grammar.json size {} out of bounds (1..={MAX_GRAMMAR_BYTES})",
                    grammar.len()
                ),
            ));
        }
        check_text_payload_safety(grammar, "grammar.json")?;
        inner_entries.push(("grammar.json", grammar));
        inv_json.push(serde_json::json!({
            "media_type": "application/vnd.thinkbrain.grammar+json",
            "path": "grammar.json",
            "role": "grammar",
            "sha256": sha256_hex(grammar),
            "size_bytes": grammar.len(),
        }));
    }

    if let Some(pres) = spec.presentation_bytes {
        parse_presentation_bytes(pres)?;
        inner_entries.push(("presentation.json", pres));
        inv_json.push(serde_json::json!({
            "media_type": PRESENTATION_MEDIA_TYPE,
            "path": "presentation.json",
            "role": "presentation",
            "sha256": sha256_hex(pres),
            "size_bytes": pres.len(),
        }));
    }

    inner_entries.push(("world.json", spec.world_bytes));
    inv_json.push(serde_json::json!({
        "media_type": "application/vnd.thinkbrain.world+json",
        "path": "world.json",
        "role": "world",
        "sha256": sha256_hex(spec.world_bytes),
        "size_bytes": spec.world_bytes.len(),
    }));

    let payload_zip = zip_strict::write_deterministic_zip(&inner_entries, true)?;
    Ok((payload_zip, inv_json))
}

pub fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut out = String::with_capacity(64);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for b in digest {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn require_exact_keys(obj: &JsonObj, expected: &[&str]) -> Result<(), PackageError> {
    for &key in expected {
        if !obj.contains_key(key) {
            return Err(PackageError::new(
                PackageErrorCode::MissingManifestField,
                format!("missing required manifest field {key:?}"),
            ));
        }
    }
    for key in obj.keys() {
        if !expected.contains(&key.as_str()) {
            return Err(PackageError::new(
                PackageErrorCode::UnknownManifestField,
                format!("unknown manifest field {key:?}"),
            ));
        }
    }
    Ok(())
}

fn require_exact_keys_with(
    obj: &JsonObj,
    expected: &[&str],
    code: PackageErrorCode,
) -> Result<(), PackageError> {
    if obj.len() != expected.len() || !expected.iter().all(|k| obj.contains_key(k)) {
        return Err(PackageError::new(code, "JSON object key set mismatch"));
    }
    Ok(())
}

fn require_str<'a>(
    obj: &'a JsonObj,
    field: &str,
    code: PackageErrorCode,
) -> Result<&'a str, PackageError> {
    obj.get(field)
        .and_then(|v| v.as_str())
        .ok_or_else(|| PackageError::new(code, format!("missing or non-string field {field:?}")))
}

fn require_safe_display_str(
    obj: &JsonObj,
    field: &str,
    max_len: usize,
) -> Result<String, PackageError> {
    let s = require_str(obj, field, PackageErrorCode::InvalidDisplay)?;
    validate_safe_display_slice(s, field, max_len)?;
    Ok(s.to_owned())
}

fn validate_safe_display_slice(s: &str, field: &str, max_len: usize) -> Result<(), PackageError> {
    let char_count = s.chars().count();
    if char_count == 0 || char_count > max_len {
        return Err(PackageError::new(
            PackageErrorCode::InvalidDisplay,
            format!("{field} must be 1..={max_len} characters"),
        ));
    }
    if s.chars().any(|c| c.is_control()) {
        return Err(PackageError::new(
            PackageErrorCode::InvalidDisplay,
            format!("control character forbidden in {field}"),
        ));
    }
    let lower = s.to_lowercase();
    if FORBIDDEN_URL_TOKENS.iter().any(|tok| lower.contains(tok)) {
        return Err(PackageError::new(
            PackageErrorCode::ForbiddenExternalReference,
            format!("external URL token forbidden in {field}"),
        ));
    }
    Ok(())
}

fn validate_timestamp_window(
    issued_raw: &str,
    expires_raw: &str,
    now_epoch_seconds: Option<i64>,
    enforce_expiry: bool,
) -> Result<(), PackageError> {
    let issued = time::parse_iso_utc(issued_raw)
        .map_err(|msg| PackageError::new(PackageErrorCode::InvalidTimestamp, msg))?;
    let expires = time::parse_iso_utc(expires_raw)
        .map_err(|msg| PackageError::new(PackageErrorCode::InvalidTimestamp, msg))?;
    if expires <= issued {
        return Err(PackageError::new(
            PackageErrorCode::InvalidTimestamp,
            "expires_at must be strictly greater than issued_at",
        ));
    }
    if enforce_expiry && let Some(now) = now_epoch_seconds {
        if now.saturating_add(CLOCK_SKEW_SECONDS) < issued {
            return Err(PackageError::new(
                PackageErrorCode::ManifestNotYetValid,
                "manifest issued_at is in the future",
            ));
        }
        if now.saturating_sub(CLOCK_SKEW_SECONDS) > expires {
            return Err(PackageError::new(
                PackageErrorCode::ManifestExpired,
                "manifest has expired",
            ));
        }
    }
    Ok(())
}

fn check_text_payload_safety(data: &[u8], label: &str) -> Result<(), PackageError> {
    if data.contains(&0) {
        return Err(PackageError::new(
            PackageErrorCode::ForbiddenBinaryContent,
            format!("NUL byte forbidden in {label}"),
        ));
    }
    for magic in FORBIDDEN_MAGIC_PREFIXES {
        if data.starts_with(magic) {
            return Err(PackageError::new(
                PackageErrorCode::ForbiddenBinaryContent,
                format!("binary magic header forbidden in {label}"),
            ));
        }
    }
    std::str::from_utf8(data).map_err(|_| {
        PackageError::new(
            PackageErrorCode::InvalidUtf8,
            format!("non-UTF-8 bytes in {label}"),
        )
    })?;
    Ok(())
}

pub(crate) fn is_valid_key_id(s: &str) -> bool {
    let b = s.as_bytes();
    (2..=64).contains(&b.len())
        && matches!(b[0], b'a'..=b'z' | b'0'..=b'9')
        && b.iter()
            .all(|&c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'))
}

fn is_valid_adventure_id(s: &str) -> bool {
    let b = s.as_bytes();
    (3..=64).contains(&b.len())
        && matches!(b[0], b'a'..=b'z' | b'0'..=b'9')
        && matches!(b[b.len() - 1], b'a'..=b'z' | b'0'..=b'9')
        && b.iter()
            .all(|&c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'-'))
}

fn is_valid_semver(s: &str) -> bool {
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (s, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3
        || parts
            .iter()
            .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    if let Some(pre) = pre {
        let idents: Vec<&str> = pre.split('.').collect();
        if idents.is_empty()
            || idents.iter().any(|id| {
                id.is_empty() || !id.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9'))
            })
        {
            return false;
        }
    }
    true
}

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_valid_download_path(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("packages/") else {
        return false;
    };
    let Some(stem) = rest.strip_suffix(".tbp") else {
        return false;
    };
    let b = stem.as_bytes();
    (1..=120).contains(&b.len())
        && matches!(b[0], b'a'..=b'z' | b'0'..=b'9')
        && !stem.contains("..")
        && b.iter()
            .all(|&c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'))
}

fn is_valid_play_product_id(s: &str) -> bool {
    let b = s.as_bytes();
    (2..=100).contains(&b.len())
        && matches!(b[0], b'a'..=b'z' | b'0'..=b'9')
        && b.iter()
            .all(|&c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use thinkbrain_core::{Event, Session, StepOutcome, compile_world_bytes};
    use thinkbrain_text::TextTurnOutcome;

    const LOCKED_DOOR: &[u8] = include_bytes!("../../../fixtures/scenarios/locked_door.json");

    fn locked_door_grammar() -> &'static [u8] {
        br#"{
            "schema_version": "thinkbrain-text-exp-1",
            "world_id": "locked_door",
            "routes": [
                {"phrase": "take key", "action_id": "take_item", "bindings": {"item": "brass_key"}},
                {"phrase": "unlock door", "action_id": "unlock_door", "bindings": {"door": "iron_door", "key": "brass_key"}},
                {"phrase": "go door", "action_id": "pass_door", "bindings": {"door": "iron_door"}}
            ],
            "reads": [
                {"template": "look", "view": "scene", "show_view_title": false}
            ],
            "presentation": {
                "opening_lines": ["A dim stone cell."],
                "ended_by_id": {"entered_vault": ["You already slipped through the iron door."]}
            }
        }"#
    }

    fn test_signing_key() -> SigningKey {
        SigningKey::from_bytes(&[0x42u8; 32])
    }

    fn test_registry(key: &SigningKey, revoked: bool) -> TrustedKeyRegistry {
        let pub_hex = {
            let mut s = String::with_capacity(64);
            for b in key.verifying_key().to_bytes() {
                s.push_str(&format!("{b:02x}"));
            }
            s
        };
        let status = if revoked { "revoked" } else { "active" };
        let json = format!(
            r#"{{"registry_version":1,"keys":[{{"key_id":"pub-2026-test","algorithm":"Ed25519","purpose":"content-publisher","status":"{status}","public_key_hex":"{pub_hex}"}}]}}"#
        );
        TrustedKeyRegistry::from_json_bytes(json.as_bytes()).expect("valid registry")
    }

    fn sample_spec(
        grammar: Option<&'static [u8]>,
        tier: PackageAdmissionTier,
    ) -> PackSpec<'static> {
        PackSpec {
            adventure_id: "locked-door",
            release_version: "1.0.0",
            release_sequence: 1,
            admission_tier: tier,
            title: "Locked Door",
            publisher: "ThinkBrain Workshop",
            genre: "Micro-World",
            summary: "A compact stone cell with a brass key and a bolted iron door.",
            cover_id: "LOCKED_DOOR",
            world_bytes: LOCKED_DOOR,
            grammar_bytes: grammar,
            presentation_bytes: None,
        }
    }

    #[test]
    fn signed_and_unsigned_packages_enforce_strict_trust_separation() {
        let sk = test_signing_key();
        let reg = test_registry(&sk, false);
        let spec = sample_spec(
            Some(locked_door_grammar()),
            PackageAdmissionTier::Conservative,
        );

        let signed_bytes = pack_signed(
            &spec,
            &sk,
            "pub-2026-test",
            "2026-12-17T00:00:00Z",
            "2027-12-17T00:00:00Z",
        )
        .expect("pack signed");
        let policy =
            LoadPolicy::signed_only(reg.clone()).with_now_epoch_seconds(Some(1_797_500_000));
        let loaded = load_package(&signed_bytes, &policy).expect("load signed");
        assert!(loaded.trust.is_signed());
        assert!(loaded.free_text_enabled());
        assert_eq!(loaded.manifest.adventure_id, "locked-door");

        // Unsigned local package refused by signed_only policy, accepted with explicit allow_unsigned.
        let unsigned_bytes = pack_unsigned(&spec).expect("pack unsigned");
        let err = load_package(&unsigned_bytes, &policy).expect_err("refuse unsigned by default");
        assert_eq!(err.code, PackageErrorCode::UnsignedPackageNotAllowed);

        let allow_policy = policy.clone().with_allow_unsigned(true);
        let loaded_unsigned = load_package(&unsigned_bytes, &allow_policy).expect("load unsigned");
        assert!(!loaded_unsigned.trust.is_signed());

        // CRITICAL: failed signed package is NEVER silently downgraded to unsigned, even when allow_unsigned=true!
        let outer =
            zip_strict::StrictZip::parse(&signed_bytes, 3, PackageErrorCode::MalformedEnvelope)
                .unwrap();
        let m_bytes = outer
            .read_entry(
                "manifest.json",
                MAX_MANIFEST_BYTES,
                PackageErrorCode::MalformedEnvelope,
            )
            .unwrap();
        let mut s_bytes = outer
            .read_entry(
                "manifest.json.sig",
                SIGNATURE_BYTES,
                PackageErrorCode::MalformedEnvelope,
            )
            .unwrap();
        let p_bytes = outer
            .read_entry(
                "payload.zip",
                MAX_ENVELOPE_BYTES,
                PackageErrorCode::MalformedEnvelope,
            )
            .unwrap();
        s_bytes[0] ^= 0x01;
        let bad_sig_pkg = zip_strict::write_deterministic_zip(
            &[
                ("manifest.json", &m_bytes),
                ("manifest.json.sig", &s_bytes),
                ("payload.zip", &p_bytes),
            ],
            false,
        )
        .unwrap();
        let bad_sig_err =
            load_package(&bad_sig_pkg, &allow_policy).expect_err("never downgrade bad sig");
        assert_eq!(bad_sig_err.code, PackageErrorCode::SignatureInvalid);

        // CRITICAL: stripping manifest.json.sig from a signed package STILL fails closed under allow_unsigned=true!
        let stripped_pkg = zip_strict::write_deterministic_zip(
            &[("manifest.json", &m_bytes), ("payload.zip", &p_bytes)],
            false,
        )
        .unwrap();
        let stripped_err = load_package(&stripped_pkg, &allow_policy)
            .expect_err("never downgrade stripped signed pkg");
        assert_eq!(
            stripped_err.code,
            PackageErrorCode::CannotDowngradeSignedPackage
        );

        // Revoked key fails closed BEFORE JSON parse.
        let revoked_policy =
            LoadPolicy::signed_only(test_registry(&sk, true)).with_allow_unsigned(true);
        let revoked_err = load_package(&signed_bytes, &revoked_policy).expect_err("revoked key");
        assert_eq!(revoked_err.code, PackageErrorCode::KeyRevoked);
    }

    #[test]
    fn admission_tier_ceiling_and_tampering_fail_closed() {
        let sk = test_signing_key();
        let reg = test_registry(&sk, false);
        let spec = sample_spec(None, PackageAdmissionTier::WorkshopLarge);
        let large_pkg = pack_signed(
            &spec,
            &sk,
            "pub-2026-test",
            "2026-12-17T00:00:00Z",
            "2027-12-17T00:00:00Z",
        )
        .expect("pack workshop-large");

        // Conservative policy refuses workshop-large package.
        let conservative_policy = LoadPolicy::signed_only(reg.clone());
        let err = load_package(&large_pkg, &conservative_policy)
            .expect_err("refuse large under conservative");
        assert_eq!(err.code, PackageErrorCode::AdmissionTierNotAllowed);

        // Opt-in workshop-large policy admits it cleanly.
        let large_policy =
            conservative_policy.with_max_admission_tier(PackageAdmissionTier::WorkshopLarge);
        let loaded = load_package(&large_pkg, &large_policy).expect("admit large");
        assert_eq!(
            loaded.manifest.admission_tier,
            PackageAdmissionTier::WorkshopLarge
        );
        assert!(!loaded.free_text_enabled());
    }

    #[test]
    fn packaged_and_loose_file_gameplay_produce_identical_outcomes() {
        let sk = test_signing_key();
        let reg = test_registry(&sk, false);
        let spec = sample_spec(
            Some(locked_door_grammar()),
            PackageAdmissionTier::Conservative,
        );
        let pkg_bytes = pack_signed(
            &spec,
            &sk,
            "pub-2026-test",
            "2026-12-17T00:00:00Z",
            "2027-12-17T00:00:00Z",
        )
        .unwrap();

        let loaded = load_package(&pkg_bytes, &LoadPolicy::signed_only(reg)).unwrap();
        let compiled = loaded.compile().unwrap();
        let mut pkg_session = Session::new(compiled.world, 42);
        let pkg_adapter = compiled.adapter.expect("free-text adapter");

        let loose_world = compile_world_bytes(LOCKED_DOOR).unwrap();
        let mut loose_session = Session::new(loose_world, 42);
        let loose_adapter = Adapter::compile(LOCKED_DOOR, locked_door_grammar()).unwrap();

        for cmd in [
            "look",
            "go door",
            "take key?",
            "unlock door!",
            "go door",
            "look",
        ] {
            let a = pkg_adapter.execute_turn(&mut pkg_session, cmd);
            let b = loose_adapter.execute_turn(&mut loose_session, cmd);
            assert_eq!(a.outcome, b.outcome, "cmd={cmd}");
            assert_eq!(a.lines, b.lines, "cmd={cmd}");
            assert_eq!(pkg_session.step_count(), loose_session.step_count());
        }
        assert_eq!(
            pkg_session.export_snapshot_json().unwrap(),
            loose_session.export_snapshot_json().unwrap()
        );
        assert_eq!(
            pkg_adapter
                .execute_turn(&mut pkg_session, "take key")
                .outcome,
            TextTurnOutcome::PostEndingDisplay
        );

        // Also verify choice-only package produces identical StepOutcome & snapshot.
        let choice_spec = sample_spec(None, PackageAdmissionTier::Conservative);
        let choice_pkg = pack_unsigned(&choice_spec).unwrap();
        let choice_loaded = load_package(
            &choice_pkg,
            &LoadPolicy::signed_only(TrustedKeyRegistry::empty()).with_allow_unsigned(true),
        )
        .unwrap();
        let choice_compiled = choice_loaded.compile().unwrap();
        assert!(choice_compiled.adapter.is_none());
        let mut s1 = Session::new(choice_compiled.world, 42);
        let mut s2 = Session::new(compile_world_bytes(LOCKED_DOOR).unwrap(), 42);
        let ev = Event::PlayerAction {
            action_id: "take_item".to_owned(),
            bindings: [("item".to_owned(), "brass_key".to_owned())]
                .into_iter()
                .collect(),
        };
        assert!(matches!(s1.step(ev.clone()), StepOutcome::Committed { .. }));
        assert!(matches!(s2.step(ev), StepOutcome::Committed { .. }));
        assert_eq!(
            s1.export_snapshot_json().unwrap(),
            s2.export_snapshot_json().unwrap()
        );
    }

    #[test]
    fn adversarial_zip_tampering_expiry_and_future_assets_fail_closed() {
        let sk = test_signing_key();
        let reg = test_registry(&sk, false);
        let spec = sample_spec(
            Some(locked_door_grammar()),
            PackageAdmissionTier::Conservative,
        );
        let signed_bytes = pack_signed(
            &spec,
            &sk,
            "pub-2026-test",
            "2026-12-17T00:00:00Z",
            "2027-12-17T00:00:00Z",
        )
        .unwrap();

        // 1. Expiry and not-yet-valid checks.
        let past_policy =
            LoadPolicy::signed_only(reg.clone()).with_now_epoch_seconds(Some(1_700_000_000)); // 2023
        assert_eq!(
            load_package(&signed_bytes, &past_policy).unwrap_err().code,
            PackageErrorCode::ManifestNotYetValid
        );
        let future_policy =
            LoadPolicy::signed_only(reg.clone()).with_now_epoch_seconds(Some(1_900_000_000)); // 2030
        assert_eq!(
            load_package(&signed_bytes, &future_policy)
                .unwrap_err()
                .code,
            PackageErrorCode::ManifestExpired
        );
        let ignore_expiry = future_policy.with_enforce_expiry(false);
        assert!(load_package(&signed_bytes, &ignore_expiry).is_ok());

        // 2. Extra outer ZIP entry rejected.
        let outer =
            zip_strict::StrictZip::parse(&signed_bytes, 4, PackageErrorCode::MalformedEnvelope)
                .unwrap();
        let m_bytes = outer
            .read_entry(
                "manifest.json",
                MAX_MANIFEST_BYTES,
                PackageErrorCode::MalformedEnvelope,
            )
            .unwrap();
        let s_bytes = outer
            .read_entry(
                "manifest.json.sig",
                SIGNATURE_BYTES,
                PackageErrorCode::MalformedEnvelope,
            )
            .unwrap();
        let p_bytes = outer
            .read_entry(
                "payload.zip",
                MAX_ENVELOPE_BYTES,
                PackageErrorCode::MalformedEnvelope,
            )
            .unwrap();
        let extra_outer = zip_strict::write_deterministic_zip(
            &[
                ("manifest.json", m_bytes.as_slice()),
                ("manifest.json.sig", s_bytes.as_slice()),
                ("payload.zip", p_bytes.as_slice()),
                ("notes.txt", b"unexpected"),
            ],
            false,
        )
        .unwrap();
        assert_eq!(
            load_package(&extra_outer, &LoadPolicy::signed_only(reg.clone()))
                .unwrap_err()
                .code,
            PackageErrorCode::EntryCountExceeded
        );

        // 3. Tampered payload.zip hash fails closed even with valid signature on manifest.json.
        let mut tampered_payload = p_bytes.clone();
        let last = tampered_payload.len() - 1;
        tampered_payload[last] ^= 0xff;
        let bad_payload_pkg = zip_strict::write_deterministic_zip(
            &[
                ("manifest.json", m_bytes.as_slice()),
                ("manifest.json.sig", s_bytes.as_slice()),
                ("payload.zip", &tampered_payload),
            ],
            false,
        )
        .unwrap();
        assert_eq!(
            load_package(&bad_payload_pkg, &LoadPolicy::signed_only(reg.clone()))
                .unwrap_err()
                .code,
            PackageErrorCode::PayloadHashMismatch
        );

        // 4. Compression bomb (>50x ratio) inside ZIP is rejected before decompression completes.
        let zeros = vec![b' '; 200_000];
        let bomb_zip =
            zip_strict::write_deterministic_zip(&[("world.json", &zeros)], true).unwrap();
        let bomb_parsed =
            zip_strict::StrictZip::parse(&bomb_zip, 16, PackageErrorCode::MalformedPayload)
                .unwrap();
        let bomb_err = bomb_parsed
            .read_entry(
                "world.json",
                4 * 1024 * 1024,
                PackageErrorCode::MalformedPayload,
            )
            .expect_err("compression bomb must be refused");
        assert_eq!(bomb_err.code, PackageErrorCode::CompressionBomb);

        // 5. Path traversal entry in ZIP is rejected.
        let escape_zip =
            zip_strict::write_deterministic_zip(&[("../evil.json", b"{}")], false).unwrap();
        let escape_err =
            zip_strict::StrictZip::parse(&escape_zip, 16, PackageErrorCode::MalformedPayload)
                .err()
                .expect("path traversal must be refused");
        assert_eq!(escape_err.code, PackageErrorCode::PathEscape);

        // 6. Future reserved asset role ("artwork") fails closed with UnsupportedMediaType.
        let cover_bytes = b"fake-artwork-placeholder";
        let future_payload = zip_strict::write_deterministic_zip(
            &[
                ("cover.png", cover_bytes.as_slice()),
                ("world.json", LOCKED_DOOR),
            ],
            true,
        )
        .unwrap();
        let future_manifest_val = serde_json::json!({
            "schema_version": MANIFEST_SCHEMA_VERSION,
            "package_format": PACKAGE_FORMAT,
            "unsigned_local": true,
            "adventure_id": "locked-door",
            "release_version": "1.0.0",
            "release_sequence": 1,
            "admission_tier": "conservative",
            "display": {
                "title": "The Locked Door",
                "publisher": "ThinkBrain",
                "genre": "Mystery",
                "summary": "A small test room.",
                "cover_id": "LOCKED_DOOR",
            },
            "payload": {
                "format": "zip",
                "size_bytes": future_payload.len(),
                "sha256": sha256_hex(&future_payload),
            },
            "inventory": [
                {
                    "path": "cover.png",
                    "role": "artwork",
                    "media_type": "image/png",
                    "size_bytes": cover_bytes.len(),
                    "sha256": sha256_hex(cover_bytes),
                },
                {
                    "path": "world.json",
                    "role": "world",
                    "media_type": "application/vnd.thinkbrain.world+json",
                    "size_bytes": LOCKED_DOOR.len(),
                    "sha256": sha256_hex(LOCKED_DOOR),
                }
            ]
        });
        let future_manifest_bytes = serde_json::to_vec(&future_manifest_val).unwrap();
        let future_pkg = zip_strict::write_deterministic_zip(
            &[
                ("manifest.json", &future_manifest_bytes),
                ("payload.zip", &future_payload),
            ],
            false,
        )
        .unwrap();
        let allow_policy =
            LoadPolicy::signed_only(TrustedKeyRegistry::empty()).with_allow_unsigned(true);
        assert_eq!(
            load_package(&future_pkg, &allow_policy).unwrap_err().code,
            PackageErrorCode::UnsupportedMediaType
        );
    }

    #[test]
    fn signed_catalog_verification_round_trip() {
        let sk = test_signing_key();
        let reg = test_registry(&sk, false);
        let catalog_val = serde_json::json!({
            "schema_version": CATALOG_SCHEMA_VERSION,
            "catalog_format": CATALOG_FORMAT,
            "key_id": "pub-2026-test",
            "issued_at": "2026-12-17T00:00:00Z",
            "expires_at": "2027-12-17T00:00:00Z",
            "editions": [
                {
                    "adventure_id": "locked-door",
                    "title": "The Locked Door",
                    "creator": "ThinkBrain",
                    "genre": "Mystery",
                    "synopsis": "A small test room.",
                    "cover_id": "LOCKED_DOOR",
                    "is_free": true,
                    "price_label": "Free",
                    "free_text_capable": true,
                    "release_version": "1.0.0",
                    "release_sequence": 1,
                    "admission_tier": "conservative",
                    "download_path": "packages/locked-door-1.0.0.tbp",
                    "size_bytes": 1234,
                    "sha256": "a".repeat(64)
                }
            ]
        });
        let catalog_bytes = serde_json::to_vec(&catalog_val).unwrap();
        let sig_bytes = sk.sign(&catalog_bytes).to_bytes();

        let verified = verify_catalog(&catalog_bytes, &sig_bytes, &reg, Some(1_797_500_000), true)
            .expect("catalog verifies");
        assert_eq!(verified.key_id, "pub-2026-test");
        assert_eq!(verified.editions.len(), 1);
        assert_eq!(verified.editions[0].adventure_id, "locked-door");

        // Tampered catalog fails signature verification before JSON parse.
        let mut tampered = catalog_bytes.clone();
        tampered[0] = b' ';
        assert_eq!(
            verify_catalog(&tampered, &sig_bytes, &reg, None, false)
                .unwrap_err()
                .code,
            PackageErrorCode::SignatureInvalid
        );
    }

    #[test]
    fn presentation_v1_preserves_world_digest_and_snapshot_compatibility_across_cosmetic_updates() {
        let sk = test_signing_key();
        let reg = test_registry(&sk, false);
        let policy = LoadPolicy::signed_only(reg).with_now_epoch_seconds(Some(1_797_500_000));

        let pres_v1 = br#"{"schema_version":1,"scenes":{"cell":{"art":"preset:dungeon","alt_text":"Damp stone walls."}}}"#;
        let pres_v2 =
            br#"{"schema_version":1,"scenes":{"cell":{"art":"preset:custom-orbital-airlock_9"}}}"#;

        let spec_a = PackSpec {
            presentation_bytes: Some(pres_v1),
            ..sample_spec(
                Some(locked_door_grammar()),
                PackageAdmissionTier::Conservative,
            )
        };
        let spec_b = PackSpec {
            release_version: "1.0.1",
            release_sequence: 2,
            presentation_bytes: Some(pres_v2),
            ..sample_spec(
                Some(locked_door_grammar()),
                PackageAdmissionTier::Conservative,
            )
        };
        let spec_text_only = PackSpec {
            release_version: "1.0.2",
            release_sequence: 3,
            presentation_bytes: None,
            ..sample_spec(
                Some(locked_door_grammar()),
                PackageAdmissionTier::Conservative,
            )
        };

        let pkg_a_bytes = pack_signed(
            &spec_a,
            &sk,
            "pub-2026-test",
            "2026-12-17T00:00:00Z",
            "2027-12-17T00:00:00Z",
        )
        .expect("pack signed with presentation v1");
        let pkg_b_bytes = pack_signed(
            &spec_b,
            &sk,
            "pub-2026-test",
            "2026-12-17T00:00:00Z",
            "2027-12-17T00:00:00Z",
        )
        .expect("pack signed with presentation v2");
        let pkg_c_bytes = pack_signed(
            &spec_text_only,
            &sk,
            "pub-2026-test",
            "2026-12-17T00:00:00Z",
            "2027-12-17T00:00:00Z",
        )
        .expect("pack signed without presentation");

        let a = load_package(&pkg_a_bytes, &policy).expect("load A");
        let b = load_package(&pkg_b_bytes, &policy).expect("load B");
        let c = load_package(&pkg_c_bytes, &policy).expect("load C");

        // Canonical lexicographic inventory order: grammar.json < presentation.json < world.json
        let paths: Vec<&str> = a
            .manifest
            .inventory
            .iter()
            .map(|e| e.path.as_str())
            .collect();
        assert_eq!(
            paths,
            vec!["grammar.json", "presentation.json", "world.json"]
        );
        assert_eq!(a.world_bytes, b.world_bytes);
        assert_eq!(a.world_bytes, c.world_bytes);
        assert_eq!(
            b.presentation.as_ref().unwrap().scenes["cell"].preset_id(),
            Some("custom-orbital-airlock_9")
        );
        assert!(c.presentation.is_none());

        // Progress session in A, export snapshot, and restore cleanly into both B and C.
        let compiled_a = a.compile().expect("compile A");
        let mut session_a = thinkbrain_core::Session::new(compiled_a.world, 42);
        let adapter_a = compiled_a.adapter.expect("adapter A");
        let _ = adapter_a.execute_turn(&mut session_a, "take key");
        assert_eq!(session_a.step_count(), 1);
        let snap = session_a.export_snapshot_json().expect("export snapshot");

        for (label, loaded) in [("cosmetic update B", b), ("text-only C", c)] {
            let compiled = loaded.compile().expect("compile target");
            let mut restored = thinkbrain_core::Session::new(compiled.world, 999);
            restored
                .restore_snapshot_bytes(snap.as_bytes())
                .unwrap_or_else(|e| panic!("restore failed on {label}: {e}"));
            assert_eq!(restored.step_count(), 1);
            assert_eq!(restored.export_snapshot_json().unwrap(), snap);
        }

        // Negative: invalid presentation fails at pack time.
        let bad_spec = PackSpec {
            presentation_bytes: Some(br#"{"version":1,"rooms":{"cell":"tavern"}}"#),
            ..sample_spec(None, PackageAdmissionTier::Conservative)
        };
        assert_eq!(
            pack_unsigned(&bad_spec).unwrap_err().code,
            PackageErrorCode::InvalidPresentation
        );

        // Negative: deferred binary asset reference fails closed with UnsupportedMediaType.
        let asset_spec = PackSpec {
            presentation_bytes: Some(
                br#"{"schema_version":1,"scenes":{"cell":{"art":"asset:cell_bg"}}}"#,
            ),
            ..sample_spec(None, PackageAdmissionTier::Conservative)
        };
        assert_eq!(
            pack_unsigned(&asset_spec).unwrap_err().code,
            PackageErrorCode::UnsupportedMediaType
        );
    }
}
