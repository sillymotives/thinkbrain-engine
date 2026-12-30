# SAVE-001 — Portable Persistence Architecture (`thinkbrain-persistence`)

**Status:** Architectural Amendment 01 (`SAVE-001G`–`SAVE-001P`)
**Crate:** `crates/thinkbrain-persistence/` (`#![forbid(unsafe_code)]`, Rust `1.100.1`, Edition `2024`)
**Applies to:** `sillymotives/thinkbrain-engine` and all ThinkBrain hosts (Android `:reader`, desktop, CLI, browser/WASM, Studio, and future independent readers).

---

## 1. Architectural Decision

Persistence semantics belong in the portable Rust engine ecosystem (`thinkbrain-persistence`), while physical storage, encryption/authentication at rest, key management, lifecycle hooks, and user interface remain host responsibilities.

- `thinkbrain-core` remains strictly isolated, deterministic, and independent of persistence and platform storage.
- `thinkbrain-persistence` depends on `thinkbrain-core` (plus existing workspace dependencies `serde`, `serde_json`, `sha2`) with zero OS/filesystem/async-runtime/WASM-JS dependencies.
- Every host implements a tiny storage adapter (synchronously via `SaveStore` or asynchronously via the pure Rust operation planner `PersistenceEngine`) and inherits identical save namespaces, canonical portable envelopes, crash-consistent autosave rotation, manual slot rules, corruption detection, compatibility checks, and recovery decisions.

---

## 2. Responsibility Matrix

| Responsibility | Rust (`thinkbrain-persistence` / `thinkbrain-core`) | Host (Android / Desktop / Web) |
| --- | :---: | :---: |
| Gameplay snapshot generation & restoration | ✓ | |
| Canonical portable save format & schema versioning | ✓ | |
| Save identity, namespace hashing & compatibility rules | ✓ | |
| Save metadata extraction & validation | ✓ | |
| Autosave generation rotation & crash-consistency protocol | ✓ | |
| Manual slot eligibility, overwrite & deletion rules | ✓ | |
| Authoritative recovery selection (`RecoveryPlan`) | ✓ | |
| Logical corruption & unknown-version detection | ✓ | |
| Bounded transcript & extension validation | ✓ | |
| Save migration rules | ✓ | |
| Physical storage (files, IndexedDB, OPFS, SQLite) | | ✓ |
| Atomic single-key replacement (`fd.sync()` + `ATOMIC_MOVE` / DB txn) | | ✓ |
| Encryption & HMAC/AEAD authentication at rest | | ✓ |
| Device-specific key management (e.g. Android Keystore) | | ✓ |
| App lifecycle boundaries (`onStop`, backgrounding) & coroutine/async scheduling | | ✓ |
| User confirmation dialogs, Save Manager UI, accessibility & localisation | | ✓ |

The host must **never** independently reinterpret Rust save compatibility or recovery rules.

---

## 3. SAVE-001G Audit & Migration Matrix (Preserved Android Baseline)

Before refactoring Android to delegate persistence semantics to Rust, the prior Kotlin-first `SAVE-001A–F` implementation on `sillymotives/thinkbrain-android` (branched from `origin/main` `e09bbf62a32ddddc53ae2e1fef2a5d125c7e0b5c`) was preserved intact on isolated branches for direct comparison:

| Preserved Android Branch | Commit | Scope | Observed Test Results |
| --- | --- | --- | --- |
| `feat/save-001a-storage-auth` | `e936418` | Keystore key manager, save envelope, atomic file store, backup exclusions | `SaveStorageAndAuthTest` passed (`playDebug`) |
| `feat/save-001b-autosave-lifecycle` | `c33a190` | Post-commit autosave, stale-write protection, `onStop()` flush | Full `playDebug` JVM suite passed |
| `feat/save-001cd-continuation-and-slots-ui` | `23460ec` | 6 Archive continuation states, 3-slot Save Manager UI, restart/overwrite/delete dialogs | `offlineDebug` & `playDebug` JVM suites passed; `SaveManagerUiTest` compiled |
| `feat/save-001ef-compatibility-and-recovery` | `c22951e` | Retain/delete choice on adventure removal, update compatibility, adversarial recovery, on-device benchmark test | All 4 JVM suites (`offlineDebug`, `playDebug`, `offlineRelease`, `playRelease`) passed; both `androidTest` suites compiled |

### Migration Matrix

| Component from Android `SAVE-001A–F` | Destination | Rationale |
| --- | --- | --- |
| `SaveNamespace` scope hashing, identity rules, cosmetic-update invariance | **Migrate to Rust** (`identity.rs`) | Identical namespace derivation across Android, desktop, and web |
| `SaveEnvelopeCodec` (format, schema v1, canonical JSON, transcript bounds, compatibility checks) | **Migrate to Rust** (`envelope.rs`, `extensions.rs`) | Single canonical portable save format (`thinkbrain-save` v1) |
| `SaveSlotKind`, `SaveSlotStatus`, overwrite/delete eligibility, stale-write sequence checks | **Migrate to Rust** (`types.rs`, `policy.rs`, `protocol.rs`) | Eliminates duplicated business logic in Kotlin |
| Autosave rotation & previous-autosave recovery selection | **Migrate to Rust** (`protocol.rs`, `recovery.rs`) | Upgraded to crash-consistent alternating generations (`autosave_a` / `autosave_b`) |
| `SaveStorageAndAuthTest` envelope/namespace/compatibility/recovery cases | **Port to Rust contract tests** (`golden_vectors.rs`, `failure_injection.rs`) | Shared golden vectors & boundary fault tests across all platforms |
| `AndroidSaveKeyManager` (`SaveKeyManager.kt`), Keystore AES-256-GCM wrapping, fail-closed `RecoveryRequired`, archived reset | **Keep in Kotlin** | Android Keystore is platform-specific |
| Host authentication-at-rest wrapper (HMAC-SHA256 bound to opaque `SaveKey`), atomic temp + `fd.sync()` + `ATOMIC_MOVE`, stale `.tmp` cleanup | **Keep in Kotlin** (`AndroidHostSaveStorage.kt`) | Physical storage & at-rest protection belong to host |
| `backup_rules.xml` & `data_extraction_rules.xml` exclusions | **Keep unchanged in Android** | Android Auto Backup / D2D transfer exclusion |
| `ReaderViewModel` coroutine dispatching (`saveDispatcher`), `sessionBoundaryCounter`, `onHostStop()` flush, `ArchiveSaveState` UI mapping | **Keep in Kotlin (thin adapter)** | Lifecycle & UI state coordination; delegates all decisions to Rust |
| `SaveManagerScreen.kt`, `ArchiveBookshopScreens.kt` continuation cards & removal retain/delete dialog, `ReaderActivity.kt` Saves chip & restart dialog | **Keep unchanged in Kotlin** | Folio Press UI, confirmations, TalkBack & compact/large-font accessibility |
| `SaveManagerUiTest.kt` & `SavePersistenceDeviceTest.kt` | **Keep & adapt in Android `androidTest`** | Physical Moto G05 UI, Keystore, eMMC latency & 100-cycle verification |

---

## 4. Crash-Consistency Protocol (Alternating Generations)

Individual atomic file replacements do not make a two-file copy-then-replace rotation atomic: crashing after copying `autosave` to `autosave_prev` or mid-replacement can leave inconsistent state or lose the previous generation.

`thinkbrain-persistence` eliminates multi-file rotation hazards by using **two alternating physical autosave keys (`autosave_a` and `autosave_b`)**, each storing a self-describing canonical envelope with a strictly monotonic `generation: u64` and `write_seq: u64`:

1. **Inspection (side-effect free):** Rust inspects both `autosave_a` and `autosave_b` from the host's read results:
   - Both `Empty` → `RecoveryPlan::StartFresh`.
   - One `Valid`, one `Empty` → `RecoveryPlan::ResumeCurrent` (current = valid slot, previous = none).
   - Both `Valid` → higher `generation` is current (`RecoveryPlan::ResumeCurrent`), lower `generation` is previous known-good.
   - One `Valid`, one `Damaged` or `AuthenticationFailure` → `RecoveryPlan::OfferPreviousAutosaveRecovery` (preserves damaged bytes untouched, offers recovery from the valid generation).
   - Both `Damaged` / `AuthenticationFailure` → `RecoveryPlan::BothAutosavesDamaged` (preserves all evidence, offers explicit recovery choices).
   - Highest valid is `Incompatible` or `UnsupportedFormat` → preserves save untouched (`PreserveIncompatible` / `PreserveUnsupportedFormat`).
   - Any key reports `KeyUnavailable` → `RecoveryPlan::HostKeyUnavailable`.
   - Any key reports `TemporarilyUnavailable` → `RecoveryPlan::StorageUnavailable` (never treated as `Empty`).
2. **Autosave Commit (single atomic write):**
   - Rejects stale writes (`write_seq <= highest_committed_write_seq`).
   - Refuses to silently overwrite an `Incompatible` or `UnsupportedFormat` autosave unless explicitly confirmed.
   - Writes `generation = highest_valid_generation + 1` to the **inactive** slot (`autosave_b` if `autosave_a` holds the current generation, and vice versa) via a single `SaveOperation::WriteAtomic`.
   - The previous known-good generation is **never modified** during the write. Crashing before staging, during staging, during commit, or after physical commit before host acknowledgement always recovers either the newly committed generation or the intact prior generation—zero lost acknowledged saves and half the eMMC `fsync` cost on budget hardware.

---

## 5. Portable Save Content vs. Host-Protected Storage

- **Portable save content:** The canonical UTF-8 JSON bytes emitted by `SaveEnvelope::to_canonical_bytes()`. Contains zero device-specific keys, zero filesystem paths, and zero diagnostic credentials. Identical inputs produce bit-for-bit identical bytes on Linux, Android, WASM, and WASI.
- **Host-protected storage:** Each host wraps those portable bytes using its platform-appropriate storage security (e.g., on Android, an authenticated outer envelope keyed by an Android Keystore–wrapped 32-byte HMAC key stored in app-private `filesDir`, excluded from cloud backup). Stripping the host wrapper yields the exact portable bytes interpretable by any other compatible host, enabling future explicit export/import without sharing device keys.

---

## 6. Compatibility Lineages, Stale-Plan Guards & Host Durability Contract (`SAVE-R01` / `SAVE-R05`)

### 6.1 Authoritative Gameplay Compatibility Lineages
- `CompatibilityExpectation::validate_strict()` requires non-empty, validated `expected_world_id`, `expected_world_digest`, and `expected_execution_profile_id` from Core's verified `CompiledWorld` on every inspection, decode, autosave plan, manual-save plan, and slot-deletion plan. Missing or malformed expectations are rejected explicitly (`PersistenceError::InvalidCompatibility`) rather than defaulted.
- `SaveIdentity::gameplay_compatibility_id(world_digest, execution_profile_id)` derives a deterministic compatibility lineage (`g1-<24-hex>`) solely from Core gameplay compatibility—never from package byte hashes, release sequence numbers, installation paths, or presentation assets.
  - **Cosmetic-only updates** retain identical `world_digest` and `execution_profile_id`, resolving to the exact same compatibility namespace for seamless continuation and manual-slot reuse.
  - **Incompatible gameplay updates** resolve to a distinct compatibility namespace while sharing the same `adventure_family_hash()`. When the new lineage is empty, `PersistenceEngine::plan_recovery_with_historical_lineages()` inspects sibling historical lineages read-only and returns `RecoveryPlan::PreserveIncompatible`. Starting fresh on the new version writes exclusively to the new lineage, leaving every historical autosave and manual slot untouched and recoverable if the earlier compatible edition is reintroduced.

### 6.2 Single-Writer Assumption & Full Planning-to-Commit Stale-Operation Rejection
- Hosts must serialize mutations to any given save namespace through a single writer queue/lock (e.g., Android's single-threaded `saveDispatcher` plus per-key `ReentrantLock`).
- To protect against dual-adapter races, stale overwrite confirmations, or delayed plans that predate a newer committed generation, every `SaveOperation::WriteAtomic` carries an explicit `WritePrecondition` (`MustBeAbsent`, `MustMatchSha256(digest)`, or `ReplaceUnreadable`) verified atomically against current storage immediately before writing. Any mismatch fails closed with `StoreError::PreconditionFailed` / `PersistenceError::PreconditionFailed` without overwriting newer data.
- Monotonic `generation` and `write_seq` counters use checked arithmetic (`checked_add(1)`) and fail closed with `PersistenceError::SequenceOverflow` at `u64::MAX`.
- Multi-key destructive transactions (`plan_delete_namespace`) report `CommitOutcome::PartialFailure` whenever at least one operation succeeded before a subsequent failure, enabling accurate retry without misreporting success.

### 6.3 Verified Durability Boundaries (No Overclaimed Guarantees)
- **Process death / force-stop (verified):** Once the host writes a temporary file, flushes file data via `FileDescriptor.sync()`, atomically renames (`ATOMIC_MOVE` + `REPLACE_EXISTING`), and performs a best-effort parent-directory `fsync` (`FileChannel.force(true)`), surviving OS page-cache/filesystem state guarantees acknowledged saves and acknowledged deletions survive application process kill and `am force-stop`.
- **Orderly device reboot (verified):** Verified on physical Android 15 hardware (Moto G05) that committed alternating-generation autosaves and manual slots survive full OS shutdown and cold boot.
- **Sudden power loss / battery pull (hardware/OS dependent):** `fsync` on both file data and parent directory entry follows POSIX durability best practices, but true power-cut atomicity ultimately depends on device eMMC/UFS write-cache flushes, filesystem mount options, and vendor kernel behavior. ThinkBrain does not claim hardware power-loss guarantees beyond what the host OS and storage controller honour; if a power cut corrupts the newly targeted bank, the alternating untouched autosave bank still enables explicit recovery.
