//! Minimal portable host storage contract and asynchronous read-snapshot types.

use crate::error::PersistenceError;
use crate::identity::SaveIdentity;
use crate::policy::SavePolicy;
use crate::types::SaveKey;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Typed errors returned by a host storage adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "reason", rename_all = "snake_case")]
pub enum StoreError {
    /// Storage backend is temporarily unreachable or locked (must never be treated as empty).
    TemporarilyUnavailable(String),
    /// Host integrity/MAC/AEAD verification failed for existing bytes.
    AuthenticationFailure(String),
    /// Host cryptographic key material is missing, locked, or permanently invalidated.
    KeyUnavailable(String),
    /// Underlying disk or quota is full.
    StorageExhausted(String),
    /// Atomic write precondition (CAS digest/absence guard) failed before committing.
    PreconditionFailed(String),
    /// Other physical I/O failure during read, atomic write, or delete.
    Io(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TemporarilyUnavailable(m) => write!(f, "storage temporarily unavailable: {m}"),
            Self::AuthenticationFailure(m) => write!(f, "storage authentication failure: {m}"),
            Self::KeyUnavailable(m) => write!(f, "storage key unavailable: {m}"),
            Self::StorageExhausted(m) => write!(f, "storage exhausted: {m}"),
            Self::PreconditionFailed(m) => write!(f, "storage precondition failed: {m}"),
            Self::Io(m) => write!(f, "storage I/O error: {m}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<StoreError> for PersistenceError {
    fn from(value: StoreError) -> Self {
        match value {
            StoreError::TemporarilyUnavailable(reason) => Self::TemporarilyUnavailable { reason },
            StoreError::AuthenticationFailure(reason) => Self::AuthenticationFailure { reason },
            StoreError::KeyUnavailable(reason) => Self::HostKeyUnavailable { reason },
            StoreError::StorageExhausted(reason) => Self::StorageExhausted { reason },
            StoreError::PreconditionFailed(reason) => Self::PreconditionFailed { reason },
            StoreError::Io(reason) => Self::StorageFailure { reason },
        }
    }
}

/// Minimal synchronous host storage interface.
///
/// Hosts that perform asynchronous I/O (e.g. Android coroutines over JNI, browser
/// IndexedDB/OPFS) do not need to implement this trait synchronously; they can read
/// keys into a [`StorageSnapshot`], ask [`crate::PersistenceEngine`] for a pure
/// [`crate::SaveTransaction`], execute each [`crate::SaveOperation`] asynchronously,
/// and hand back [`crate::OperationResult`]s.
pub trait SaveStore {
    /// Read opaque portable save bytes for `key`, after removing host-specific
    /// encryption/authentication at rest. Returns `Ok(None)` only when the host
    /// definitively knows no entry exists for `key`.
    fn read(&self, key: &SaveKey) -> Result<Option<Vec<u8>>, StoreError>;

    /// Atomically persist portable save bytes for `key` (wrapping with host
    /// encryption/authentication and syncing before atomic replacement).
    fn write_atomic(&mut self, key: &SaveKey, data: &[u8]) -> Result<(), StoreError>;

    /// Remove `key` if present. Succeeds if `key` is already absent.
    fn remove(&mut self, key: &SaveKey) -> Result<(), StoreError>;
}

/// Host read outcome for a single physical [`SaveKey`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum SlotReadOutcome {
    /// Storage definitively confirmed no save exists for this key.
    Missing,
    /// Host authenticated/unwrapped and returned bounded portable save bytes.
    Bytes(Vec<u8>),
    /// Host detected tampered or unauthentic bytes on disk (original bytes preserved).
    AuthenticationFailure(String),
    /// Host key material is missing or requires explicit user-confirmed recovery.
    KeyUnavailable(String),
    /// Storage backend is temporarily unreachable (never interpreted as `Missing`).
    TemporarilyUnavailable(String),
}

impl From<Result<Option<Vec<u8>>, StoreError>> for SlotReadOutcome {
    fn from(value: Result<Option<Vec<u8>>, StoreError>) -> Self {
        match value {
            Ok(None) => Self::Missing,
            Ok(Some(bytes)) => Self::Bytes(bytes),
            Err(StoreError::AuthenticationFailure(m)) => Self::AuthenticationFailure(m),
            Err(StoreError::KeyUnavailable(m)) => Self::KeyUnavailable(m),
            Err(StoreError::TemporarilyUnavailable(m))
            | Err(StoreError::StorageExhausted(m))
            | Err(StoreError::PreconditionFailed(m))
            | Err(StoreError::Io(m)) => Self::TemporarilyUnavailable(m),
        }
    }
}

/// Point-in-time snapshot of all physical keys belonging to an adventure namespace,
/// supplied by either an asynchronous or synchronous host to pure Rust planning calls.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageSnapshot {
    pub entries: BTreeMap<SaveKey, SlotReadOutcome>,
}

impl StorageSnapshot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: SaveKey, outcome: SlotReadOutcome) {
        self.entries.insert(key, outcome);
    }

    pub fn get(&self, key: &SaveKey) -> SlotReadOutcome {
        self.entries.get(key).cloned().unwrap_or_else(|| {
            SlotReadOutcome::TemporarilyUnavailable(format!(
                "host did not supply read outcome for key {key}"
            ))
        })
    }

    /// Synchronously read every key required for `identity` under `policy` from `store`.
    pub fn collect_from_store<S: SaveStore + ?Sized>(
        store: &S,
        identity: &SaveIdentity,
        policy: &SavePolicy,
    ) -> Result<Self, PersistenceError> {
        let keys = SaveKey::all_for_namespace(identity, policy)?;
        let mut snap = Self::new();
        for key in keys {
            let outcome = SlotReadOutcome::from(store.read(&key));
            snap.insert(key, outcome);
        }
        Ok(snap)
    }
}
