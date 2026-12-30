//! Reusable in-memory reference [`SaveStore`] backend with deterministic
//! boundary fault injection for cross-platform contract testing (`SAVE-001N/O`).

use crate::store::{SaveStore, StoreError};
use crate::types::SaveKey;
use std::collections::{BTreeMap, VecDeque};

/// Deterministic failure-injection rule targeting specific storage lifecycle boundaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteFault {
    /// Fail before any staging or mutation begins.
    BeforeWrite(StoreError),
    /// Fail while writing temporary staged bytes (committed target remains untouched).
    DuringStaging(StoreError),
    /// Fail after staging finished but before atomic commit swap (committed target untouched).
    AfterStagingBeforeCommit(StoreError),
    /// Fail during final atomic commit swap (committed target untouched).
    DuringFinalCommit(StoreError),
    /// Physically commit the new bytes to storage, THEN return an error simulating a crash
    /// or lost host acknowledgement after durable disk commit.
    AfterCommitBeforeAck(StoreError),
    /// Simulate a hostile/non-atomic medium corrupting the target key's bytes on write,
    /// returning an I/O error. Used to prove alternating-generation recovery survives.
    CorruptTargetOnCommit {
        corrupted_bytes: Vec<u8>,
        error: StoreError,
    },
}

/// Fault-injectable in-memory reference storage backend implementing [`SaveStore`].
#[derive(Debug, Clone, Default)]
pub struct InMemorySaveStore {
    committed: BTreeMap<SaveKey, Vec<u8>>,
    /// Staging log recording every staged write attempt (for assertions in tests).
    pub staged_log: Vec<SaveKey>,
    /// Optional queued one-shot write faults consumed FIFO on `write_atomic`.
    pub write_faults: VecDeque<WriteFault>,
    /// Optional persistent per-key read fault override (e.g. `TemporarilyUnavailable`, `KeyUnavailable`).
    pub read_faults: BTreeMap<SaveKey, StoreError>,
    /// Optional global read fault affecting every key.
    pub global_read_fault: Option<StoreError>,
    /// Optional queued one-shot remove faults consumed FIFO on `remove`.
    pub remove_faults: VecDeque<StoreError>,
}

impl InMemorySaveStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_write_fault(&mut self, fault: WriteFault) {
        self.write_faults.push_back(fault);
    }

    pub fn set_read_fault(&mut self, key: SaveKey, error: StoreError) {
        self.read_faults.insert(key, error);
    }

    pub fn clear_read_fault(&mut self, key: &SaveKey) {
        self.read_faults.remove(key);
    }

    pub fn push_remove_fault(&mut self, error: StoreError) {
        self.remove_faults.push_back(error);
    }

    /// Direct raw-byte write bypassing normal validation, for simulating on-disk corruption.
    pub fn put_raw(&mut self, key: SaveKey, bytes: Vec<u8>) {
        self.committed.insert(key, bytes);
    }

    /// Direct raw-byte inspection of committed storage.
    pub fn get_raw(&self, key: &SaveKey) -> Option<&[u8]> {
        self.committed.get(key).map(Vec::as_slice)
    }

    /// All currently committed keys in deterministic sorted order.
    pub fn keys(&self) -> Vec<SaveKey> {
        self.committed.keys().cloned().collect()
    }
}

impl SaveStore for InMemorySaveStore {
    fn read(&self, key: &SaveKey) -> Result<Option<Vec<u8>>, StoreError> {
        if let Some(err) = &self.global_read_fault {
            return Err(err.clone());
        }
        if let Some(err) = self.read_faults.get(key) {
            return Err(err.clone());
        }
        Ok(self.committed.get(key).cloned())
    }

    fn write_atomic(&mut self, key: &SaveKey, data: &[u8]) -> Result<(), StoreError> {
        if let Some(fault) = self.write_faults.pop_front() {
            return match fault {
                WriteFault::BeforeWrite(err) => Err(err),
                WriteFault::DuringStaging(err) => {
                    self.staged_log.push(key.clone());
                    Err(err)
                }
                WriteFault::AfterStagingBeforeCommit(err) => {
                    self.staged_log.push(key.clone());
                    Err(err)
                }
                WriteFault::DuringFinalCommit(err) => {
                    self.staged_log.push(key.clone());
                    Err(err)
                }
                WriteFault::AfterCommitBeforeAck(err) => {
                    self.staged_log.push(key.clone());
                    self.committed.insert(key.clone(), data.to_vec());
                    Err(err)
                }
                WriteFault::CorruptTargetOnCommit {
                    corrupted_bytes,
                    error,
                } => {
                    self.staged_log.push(key.clone());
                    self.committed.insert(key.clone(), corrupted_bytes);
                    Err(error)
                }
            };
        }
        self.staged_log.push(key.clone());
        self.committed.insert(key.clone(), data.to_vec());
        Ok(())
    }

    fn remove(&mut self, key: &SaveKey) -> Result<(), StoreError> {
        if let Some(err) = self.remove_faults.pop_front() {
            return Err(err);
        }
        self.committed.remove(key);
        Ok(())
    }
}
