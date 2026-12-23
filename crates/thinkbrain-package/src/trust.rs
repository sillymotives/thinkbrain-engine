//! Cryptographic publisher key registry, trust states, and load policy.
//!
//! Enforces strict separation between authenticated publisher packages
//! (`PackageTrust::SignedPublisher`) and explicitly unsigned local adventures
//! (`PackageTrust::UnsignedLocal`). A failed signed package is never silently
//! downgraded to unsigned.

use crate::{PackageError, PackageErrorCode, SIGNATURE_BYTES, is_valid_key_id};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Serialize;
use std::collections::BTreeSet;
use thinkbrain_core::{Limits, parse_strict_json};
use thinkbrain_text::TextAdmissionLimits;

const MAX_KEY_REGISTRY_BYTES: usize = 64 * 1024;
const MAX_KEY_REGISTRY_NODES: usize = 2_048;

/// Admission tier declared in a `.tbp` v2 manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackageAdmissionTier {
    Conservative,
    WorkshopLarge,
}

impl PackageAdmissionTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Conservative => "conservative",
            Self::WorkshopLarge => "workshop-large",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, PackageError> {
        match raw {
            "conservative" => Ok(Self::Conservative),
            "workshop-large" => Ok(Self::WorkshopLarge),
            other => Err(PackageError::new(
                PackageErrorCode::InvalidManifest,
                format!("unsupported admission_tier {other:?}"),
            )),
        }
    }

    pub fn core_limits(self) -> Limits {
        match self {
            Self::Conservative => Limits::conservative(),
            Self::WorkshopLarge => Limits::workshop_large(),
        }
    }

    pub fn text_limits(self) -> TextAdmissionLimits {
        match self {
            Self::Conservative => TextAdmissionLimits::conservative(),
            Self::WorkshopLarge => TextAdmissionLimits::workshop_large(),
        }
    }

    pub fn max_world_bytes(self) -> usize {
        self.core_limits().max_source_bytes
    }
}

/// Verified trust classification of a loaded `.tbp` v2 package.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PackageTrust {
    SignedPublisher {
        key_id: String,
        manifest_sha256: String,
        payload_sha256: String,
    },
    UnsignedLocal {
        manifest_sha256: String,
        payload_sha256: String,
    },
}

impl PackageTrust {
    pub fn is_signed(&self) -> bool {
        matches!(self, Self::SignedPublisher { .. })
    }

    pub fn manifest_sha256(&self) -> &str {
        match self {
            Self::SignedPublisher {
                manifest_sha256, ..
            }
            | Self::UnsignedLocal {
                manifest_sha256, ..
            } => manifest_sha256,
        }
    }

    pub fn payload_sha256(&self) -> &str {
        match self {
            Self::SignedPublisher { payload_sha256, .. }
            | Self::UnsignedLocal { payload_sha256, .. } => payload_sha256,
        }
    }
}

/// One pinned Ed25519 publisher key entry.
#[derive(Debug, Clone)]
pub struct TrustedPublisherKey {
    pub key_id: String,
    pub verifying_key: VerifyingKey,
    pub revoked: bool,
}

/// Pinned local registry of trusted (and revoked) Ed25519 content-publisher keys.
#[derive(Debug, Clone, Default)]
pub struct TrustedKeyRegistry {
    keys: Vec<TrustedPublisherKey>,
}

impl TrustedKeyRegistry {
    pub fn empty() -> Self {
        Self { keys: Vec::new() }
    }

    pub fn from_keys(keys: Vec<TrustedPublisherKey>) -> Result<Self, PackageError> {
        let mut seen = BTreeSet::new();
        for key in &keys {
            if !is_valid_key_id(&key.key_id) || !seen.insert(key.key_id.as_str()) {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidKeyRegistry,
                    format!("invalid or duplicate key_id {:?}", key.key_id),
                ));
            }
        }
        Ok(Self { keys })
    }

    pub fn from_json_bytes(raw: &[u8]) -> Result<Self, PackageError> {
        let parsed = parse_strict_json(raw, MAX_KEY_REGISTRY_BYTES, 8, MAX_KEY_REGISTRY_NODES)
            .map_err(|err| {
                PackageError::new(
                    PackageErrorCode::InvalidKeyRegistry,
                    format!("malformed trusted_keys.json: {err}"),
                )
            })?;
        let root = parsed.as_obj().ok_or_else(|| {
            PackageError::new(
                PackageErrorCode::InvalidKeyRegistry,
                "trusted_keys.json root must be an object",
            )
        })?;
        if root.len() != 2 || !root.contains_key("registry_version") || !root.contains_key("keys") {
            return Err(PackageError::new(
                PackageErrorCode::InvalidKeyRegistry,
                "trusted_keys.json must have exact keys {registry_version, keys}",
            ));
        }
        if root.get("registry_version").and_then(|v| v.as_i64()) != Some(1) {
            return Err(PackageError::new(
                PackageErrorCode::InvalidKeyRegistry,
                "expected registry_version == 1",
            ));
        }
        let arr = root
            .get("keys")
            .and_then(|v| v.as_arr())
            .filter(|a| !a.is_empty())
            .ok_or_else(|| {
                PackageError::new(
                    PackageErrorCode::InvalidKeyRegistry,
                    "keys must be a non-empty array",
                )
            })?;
        let mut keys = Vec::with_capacity(arr.len());
        let mut seen = BTreeSet::new();
        for entry in arr {
            let obj = entry.as_obj().ok_or_else(|| {
                PackageError::new(
                    PackageErrorCode::InvalidKeyRegistry,
                    "key registry entry must be an object",
                )
            })?;
            let key_id = obj.get("key_id").and_then(|v| v.as_str()).ok_or_else(|| {
                PackageError::new(PackageErrorCode::InvalidKeyRegistry, "missing key_id")
            })?;
            if !is_valid_key_id(key_id) || !seen.insert(key_id.to_owned()) {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidKeyRegistry,
                    format!("invalid or duplicate key_id {key_id:?}"),
                ));
            }
            if obj.get("algorithm").and_then(|v| v.as_str()) != Some("Ed25519")
                || obj.get("purpose").and_then(|v| v.as_str()) != Some("content-publisher")
            {
                return Err(PackageError::new(
                    PackageErrorCode::InvalidKeyRegistry,
                    format!("unsupported algorithm or purpose for key {key_id:?}"),
                ));
            }
            let revoked = match obj.get("status").and_then(|v| v.as_str()) {
                Some("active") => false,
                Some("revoked") => true,
                other => {
                    return Err(PackageError::new(
                        PackageErrorCode::InvalidKeyRegistry,
                        format!("invalid key status {other:?} for {key_id:?}"),
                    ));
                }
            };
            let pub_hex = obj
                .get("public_key_hex")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    PackageError::new(
                        PackageErrorCode::InvalidKeyRegistry,
                        format!("missing public_key_hex for {key_id:?}"),
                    )
                })?;
            let pub_bytes = decode_hex_32(pub_hex).ok_or_else(|| {
                PackageError::new(
                    PackageErrorCode::InvalidKeyRegistry,
                    format!("expected 64-char lowercase hex Ed25519 key for {key_id:?}"),
                )
            })?;
            let verifying_key = VerifyingKey::from_bytes(&pub_bytes).map_err(|_| {
                PackageError::new(
                    PackageErrorCode::InvalidKeyRegistry,
                    format!("invalid Ed25519 public key point for {key_id:?}"),
                )
            })?;
            keys.push(TrustedPublisherKey {
                key_id: key_id.to_owned(),
                verifying_key,
                revoked,
            });
        }
        Ok(Self { keys })
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Verify a raw 64-byte Ed25519 detached signature over unmodified bytes
    /// BEFORE parsing JSON. Revoked keys fail closed with `KeyRevoked`.
    pub fn verify_detached_signature(
        &self,
        raw_message: &[u8],
        sig_bytes: &[u8],
    ) -> Result<String, PackageError> {
        if sig_bytes.len() != SIGNATURE_BYTES {
            return Err(PackageError::new(
                PackageErrorCode::InvalidSignatureLength,
                format!("expected {SIGNATURE_BYTES}-byte Ed25519 signature"),
            ));
        }
        if self.keys.is_empty() {
            return Err(PackageError::new(
                PackageErrorCode::UnknownKey,
                "no trusted publisher keys are loaded",
            ));
        }
        let sig_arr: [u8; SIGNATURE_BYTES] = sig_bytes.try_into().map_err(|_| {
            PackageError::new(
                PackageErrorCode::InvalidSignatureLength,
                "invalid signature length",
            )
        })?;
        let signature = Signature::from_bytes(&sig_arr);
        for key in &self.keys {
            if key
                .verifying_key
                .verify_strict(raw_message, &signature)
                .is_ok()
            {
                if key.revoked {
                    return Err(PackageError::new(
                        PackageErrorCode::KeyRevoked,
                        format!("publisher key {:?} has been revoked", key.key_id),
                    ));
                }
                return Ok(key.key_id.clone());
            }
        }
        Err(PackageError::new(
            PackageErrorCode::SignatureInvalid,
            "Ed25519 signature did not verify against any trusted publisher key",
        ))
    }
}

/// Caller-selected verification policy for `load_package`.
#[derive(Debug, Clone)]
pub struct LoadPolicy {
    pub trusted_keys: TrustedKeyRegistry,
    /// When `false` (the default), unsigned local `.tbp` files are refused.
    /// Even when `true`, a package carrying a signature or signed manifest
    /// fields is NEVER silently downgraded to unsigned.
    pub allow_unsigned: bool,
    /// Optional wall-clock Unix epoch seconds for `issued_at`/`expires_at` checks.
    pub now_epoch_seconds: Option<i64>,
    /// Enforce manifest `issued_at`/`expires_at` when `now_epoch_seconds` is `Some`.
    pub enforce_expiry: bool,
    /// Maximum admission tier this host is willing to admit (default: `Conservative`).
    pub max_admission_tier: PackageAdmissionTier,
}

impl LoadPolicy {
    /// Default conservative, signed-only policy.
    pub fn signed_only(trusted_keys: TrustedKeyRegistry) -> Self {
        Self {
            trusted_keys,
            allow_unsigned: false,
            now_epoch_seconds: None,
            enforce_expiry: true,
            max_admission_tier: PackageAdmissionTier::Conservative,
        }
    }

    /// Explicitly opt in to loading unsigned local `.tbp` packages in addition
    /// to verified signed packages. Failed signed packages still fail closed.
    pub fn with_allow_unsigned(mut self, allow: bool) -> Self {
        self.allow_unsigned = allow;
        self
    }

    pub fn with_now_epoch_seconds(mut self, now: Option<i64>) -> Self {
        self.now_epoch_seconds = now;
        self
    }

    pub fn with_enforce_expiry(mut self, enforce: bool) -> Self {
        self.enforce_expiry = enforce;
        self
    }

    pub fn with_max_admission_tier(mut self, tier: PackageAdmissionTier) -> Self {
        self.max_admission_tier = tier;
        self
    }
}

pub(crate) fn decode_hex_32(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let mut out = [0u8; 32];
    let bytes = hex.as_bytes();
    for i in 0..32 {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        _ => None,
    }
}
