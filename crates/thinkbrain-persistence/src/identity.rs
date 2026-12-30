//! Portable save namespace identity and canonical SHA-256 scope derivation.

use crate::error::PersistenceError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Default local player profile identifier when a host does not manage multiple profiles.
pub const DEFAULT_PROFILE_ID: &str = "default";

/// Default gameplay save compatibility identifier.
pub const DEFAULT_COMPATIBILITY_ID: &str = "1";

/// Maximum UTF-8 byte length for any individual identity component.
pub const MAX_IDENTITY_FIELD_BYTES: usize = 128;

const NAMESPACE_DOMAIN_TAG: &str = "thinkbrain-save-namespace-v1";
const FAMILY_DOMAIN_TAG: &str = "thinkbrain-save-family-v1";
const COMPATIBILITY_DOMAIN_TAG: &str = "thinkbrain-save-compat-v1";

/// Stable, platform-independent save namespace identity.
///
/// Deliberately separates:
/// - `profile_id`: local player profile (defaults to `"default"`).
/// - `publisher`: publisher or provenance discriminator (e.g. `"bundled"`, `"signed:<key_id>"`,
///   or `"local"`), preventing unrelated adventures with colliding titles or local IDs from
///   accessing one another's saves.
/// - `adventure_id`: stable logical adventure identifier (e.g. `"lantern_watch"`,
///   `"secret-that-wasnt"`).
/// - `compatibility_id`: explicit gameplay compatibility lineage (independent of package byte
///   hashes, release sequence numbers, installation paths, or presentation assets).
///
/// Fields are ordered lexicographically so canonical JSON serialization is deterministic.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SaveIdentity {
    pub adventure_id: String,
    pub compatibility_id: String,
    pub profile_id: String,
    pub publisher: String,
}

impl SaveIdentity {
    /// Construct and strictly validate a `SaveIdentity`.
    pub fn new(
        profile_id: impl Into<String>,
        publisher: impl Into<String>,
        adventure_id: impl Into<String>,
        compatibility_id: impl Into<String>,
    ) -> Result<Self, PersistenceError> {
        let id = Self {
            adventure_id: adventure_id.into(),
            compatibility_id: compatibility_id.into(),
            profile_id: profile_id.into(),
            publisher: publisher.into(),
        };
        id.validate()?;
        Ok(id)
    }

    /// Validate all identity fields against strict portability and path-safety bounds.
    pub fn validate(&self) -> Result<(), PersistenceError> {
        validate_field("profile_id", &self.profile_id)?;
        validate_field("publisher", &self.publisher)?;
        validate_field("adventure_id", &self.adventure_id)?;
        validate_field("compatibility_id", &self.compatibility_id)?;
        Ok(())
    }

    /// Derive a deterministic gameplay compatibility lineage identifier strictly from
    /// Core's authoritative `world_digest` and `execution_profile_id`.
    ///
    /// Cosmetic-only updates (artwork, cover, manifest metadata, release sequence) preserve
    /// the exact same `world_digest` and `execution_profile_id`, so they resolve to the same
    /// compatibility lineage and seamlessly continue existing saves. Incompatible gameplay
    /// updates produce a distinct lineage ID, keeping historical saves completely untouched
    /// in their own namespace even after the player explicitly starts a fresh playthrough.
    pub fn gameplay_compatibility_id(
        world_digest: &str,
        execution_profile_id: &str,
    ) -> Result<String, PersistenceError> {
        validate_compat_component("expected_world_digest", world_digest)?;
        validate_compat_component("expected_execution_profile_id", execution_profile_id)?;
        let mut hasher = Sha256::new();
        hash_part(&mut hasher, COMPATIBILITY_DOMAIN_TAG);
        hash_part(&mut hasher, world_digest);
        hash_part(&mut hasher, execution_profile_id);
        let full_hex = hex_lower(&hasher.finalize());
        Ok(format!("g1-{}", &full_hex[..24]))
    }

    /// Return a copy of this identity targeting a different compatibility lineage.
    pub fn with_compatibility_id(
        &self,
        compatibility_id: impl Into<String>,
    ) -> Result<Self, PersistenceError> {
        Self::new(
            self.profile_id.clone(),
            self.publisher.clone(),
            self.adventure_id.clone(),
            compatibility_id,
        )
    }

    /// Deterministic lowercase hex SHA-256 hash identifying the adventure family
    /// `(profile_id, publisher, adventure_id)` independently of `compatibility_id`.
    ///
    /// Hosts use this hash to index historical compatibility lineages belonging to the
    /// same adventure so incompatible updates can detect and preserve prior-lineage saves
    /// without mixing namespaces across publishers or profiles.
    pub fn adventure_family_hash(&self) -> String {
        let mut hasher = Sha256::new();
        hash_part(&mut hasher, FAMILY_DOMAIN_TAG);
        hash_part(&mut hasher, &self.profile_id);
        hash_part(&mut hasher, &self.publisher);
        hash_part(&mut hasher, &self.adventure_id);
        hex_lower(&hasher.finalize())
    }

    /// Deterministic lowercase hex SHA-256 hash uniquely identifying this save namespace.
    ///
    /// Length-prefixed domain-separated encoding guarantees zero ambiguity across field
    /// boundaries and identical output on every CPU architecture and platform.
    pub fn namespace_hash(&self) -> String {
        let mut hasher = Sha256::new();
        hash_part(&mut hasher, NAMESPACE_DOMAIN_TAG);
        hash_part(&mut hasher, &self.profile_id);
        hash_part(&mut hasher, &self.publisher);
        hash_part(&mut hasher, &self.adventure_id);
        hash_part(&mut hasher, &self.compatibility_id);
        hex_lower(&hasher.finalize())
    }
}

fn hash_part(hasher: &mut Sha256, value: &str) {
    let len = value.len() as u64;
    hasher.update(len.to_be_bytes());
    hasher.update(value.as_bytes());
}

fn validate_field(field: &str, value: &str) -> Result<(), PersistenceError> {
    if value.is_empty() {
        return Err(PersistenceError::InvalidIdentity {
            field: field.to_owned(),
            reason: "must not be empty".to_owned(),
        });
    }
    if value.len() > MAX_IDENTITY_FIELD_BYTES {
        return Err(PersistenceError::InvalidIdentity {
            field: field.to_owned(),
            reason: format!("exceeds {MAX_IDENTITY_FIELD_BYTES} bytes"),
        });
    }
    if value.trim() != value {
        return Err(PersistenceError::InvalidIdentity {
            field: field.to_owned(),
            reason: "must not contain leading or trailing whitespace".to_owned(),
        });
    }
    if value.contains("..")
        || value
            .chars()
            .any(|c| c.is_control() || c == '/' || c == '\\' || c == '\0')
    {
        return Err(PersistenceError::InvalidIdentity {
            field: field.to_owned(),
            reason: "contains forbidden control or path-traversal characters".to_owned(),
        });
    }
    Ok(())
}

fn validate_compat_component(field: &str, value: &str) -> Result<(), PersistenceError> {
    if value.is_empty() {
        return Err(PersistenceError::InvalidCompatibility {
            field: field.to_owned(),
            reason: "must not be empty".to_owned(),
        });
    }
    if value.len() > MAX_IDENTITY_FIELD_BYTES {
        return Err(PersistenceError::InvalidCompatibility {
            field: field.to_owned(),
            reason: format!("exceeds {MAX_IDENTITY_FIELD_BYTES} bytes"),
        });
    }
    if value.trim() != value || value.chars().any(|c| c.is_control() || c == '\0') {
        return Err(PersistenceError::InvalidCompatibility {
            field: field.to_owned(),
            reason: "must not contain leading/trailing whitespace or control characters".to_owned(),
        });
    }
    Ok(())
}

/// Lowercase hexadecimal SHA-256 helper shared across persistence modules.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex_lower(&digest)
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}
