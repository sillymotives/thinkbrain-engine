# Mission TBP-001 — The Binding: Universal `.tbp` v2 Adventure Package Architecture

**Status:** Draft proposal & implementation for crew review (stacked on PR #110 `feat/text-admission-limits-and-norm`)
**Crate:** `crates/thinkbrain-package` (`#![forbid(unsafe_code)]`, zero filesystem / zero clock dependency)
**CLI surface:** `thinkbrain check`, `thinkbrain inspect`, `thinkbrain play <adventure.tbp>`
**Simulation Core changes:** None (`thinkbrain-core` untouched)

---

## 1. Objective

Establish `.tbp` v2 as the single-file, portable, declarative adventure container across the ThinkBrain ecosystem (native CLI, `wasm32-wasip1`, browser WASM, and Android Reader JNI) so a player only ever needs to open one file to play an adventure, while preserving:

- 100% of existing raw JSON creator workflows (`compile`, `validate`, `check-text`, `observe`, `run`, `play <world.json>`, `play-text`, `checkpoint`).
- Conservative default admission limits and deterministic execution budgets across all hosts.
- Strict cryptographic trust separation between publisher-signed packages and explicitly unsigned local creator builds.
- Zero executable code inside any `.tbp` package.

---

## 2. Crate Architecture & Dependency Audit

`crates/thinkbrain-package` sits cleanly above `thinkbrain-core` and `thinkbrain-text`:

```
thinkbrain-cli / Android reader-ffi / WASM host
        │
        ▼
thinkbrain-package   (strict &[u8] loader, Ed25519 verifier, bounded ZIP, manifest/catalog validation)
   ├── thinkbrain-core   (unchanged deterministic world compilation & simulation)
   └── thinkbrain-text   (optional compositional grammar adapter)
```

### Design invariants

1. **Zero filesystem access:** Every entry point (`load_package`, `verify_catalog`, `pack_signed`, `pack_unsigned`, `TrustedKeyRegistry::from_json_bytes`) accepts and returns strictly in-memory byte slices (`&[u8]` / `Vec<u8>`). Hosts remain responsible for bounded disk/network I/O.
2. **Zero wall-clock dependency:** Timestamp validation (`issued_at` / `expires_at`) takes an explicit `Option<i64>` (`now_epoch_seconds`) from the host via `LoadPolicy`. This keeps `thinkbrain-package` deterministic across native, `wasm32-wasip1`, and `wasm32-unknown-unknown`.
3. **Zero `unsafe` code:** `#![forbid(unsafe_code)]` crate-wide.
4. **Established, minimal pure-Rust dependencies:**
   - `ed25519-dalek` (`2.2`, `VerifyingKey::verify_strict` — prevents malleable/small-order signatures)
   - `sha2` (`0.10`, already in workspace)
   - `miniz_oxide` (`0.8`, `decompress_to_vec_with_limit` — hard byte cap during inflation)
   - `crc32fast` (`1.5`, per-entry ZIP CRC-32 verification)
   - `serde` / `serde_json` (already in workspace; strict duplicate-key & node-budget parsing reuses `thinkbrain_core::parse_strict_json`)

---

## 3. `.tbp` v2 Wire Format & Trust Separation

### 3.1 Signed Publisher Package (`PackageTrust::SignedPublisher`)

Byte-compatible with Android PR #27 (`tbp-v2`, `schema_version = 2`), preserving PKG-001's non-self-referential outer envelope:

```
<adventure>-<version>.tbp          (outer ZIP, ZIP_STORED, <= 4 MiB, no trailing bytes/comments)
├── manifest.json                  (canonical UTF-8 JSON, <= 64 KiB, <= 4,096 nodes)
├── manifest.json.sig              (exact 64-byte raw Ed25519 signature over raw manifest.json bytes)
└── payload.zip                    (inner ZIP, ZIP_DEFLATED, exact size & SHA-256 pinned in manifest)
    ├── grammar.json               (optional text-adapter JSON, role="grammar")
    ├── presentation.json          (optional cosmetic presentation v1 JSON, role="presentation", <= 64 KiB)
    └── world.json                 (compiled Core world JSON, role="world")
```

**Verification order (fail-closed):**
1. Enforce outer envelope byte limit (`<= 4 MiB`), strict ZIP structure (zero trailing bytes, no ZIP comments, no ZIP64, no duplicates, no directories, no encryption, no special Unix file modes, no path traversal).
2. Read raw `manifest.json` (`<= 64 KiB`) and `manifest.json.sig` (exact `64` bytes).
3. Verify the raw Ed25519 signature (`verify_strict`) against the pinned `TrustedKeyRegistry` **before** parsing `manifest.json` JSON or touching `payload.zip`. Revoked keys fail closed with `KeyRevoked`.
4. Parse `manifest.json` via `thinkbrain_core::parse_strict_json` (rejecting duplicate keys, excessive depth, and excessive nodes). Verify exact 12 top-level keys (`schema_version`, `package_format`, `adventure_id`, `release_version`, `release_sequence`, `key_id`, `issued_at`, `expires_at`, `admission_tier`, `display`, `payload`, `inventory`), `key_id` binding, ISO-8601 UTC validity window (`±300 s` skew when enforced), safe display strings (no control chars or URL schemes), and admission-tier ceiling (`LoadPolicy::max_admission_tier`).
5. Verify `payload.zip` byte length and SHA-256 against `manifest.payload`, parse inner ZIP strictly, enforce `<= 50x` compression-ratio bomb check (for entries `>= 4,096 B`) **before** inflating with `decompress_to_vec_with_limit`, verify CRC-32, verify 1-to-1 inventory match, per-file size/SHA-256, and text safety (no NUL bytes, no ELF/PE/DEX/WASM/ZIP/image magic prefixes).

### 3.2 Explicitly Unsigned Local Package (`PackageTrust::UnsignedLocal`)

Designed strictly for local creator iteration and offline workshop testing:

```
<local-draft>.tbp                  (outer ZIP, ZIP_STORED, <= 4 MiB)
├── manifest.json                  (exact 10 keys, MUST include "unsigned_local": true)
└── payload.zip                    (same inner ZIP integrity & safety checks)
```

- Admitted **only** when `LoadPolicy::allow_unsigned == true` (CLI: `--allow-unsigned`; default is `false`).
- `manifest.json` **must** explicitly declare `"unsigned_local": true` and **must omit** `key_id`, `issued_at`, and `expires_at`.
- **Anti-downgrade invariant:**
  - If `manifest.json.sig` is present and fails verification (wrong key, revoked key, corrupted signature, tampered manifest), loading fails closed (`SignatureInvalid` / `KeyRevoked` / `UnknownKey`) **even when `allow_unsigned == true`**.
  - If an attacker strips `manifest.json.sig` from a signed package, the manifest still carries `key_id`/`issued_at`/`expires_at` and lacks `"unsigned_local": true`, so loading fails closed with `CannotDowngradeSignedPackage` **even when `allow_unsigned == true`**.

### 3.3 Optional Domain-Independent Presentation (`presentation.json`, `schema_version = 1`)

`.tbp` v2 admits an optional `presentation.json` inside `payload.zip` (`role: "presentation"`, `media_type: "application/vnd.thinkbrain.presentation+json"`, `<= 64 KiB`, `<= 4,096` scenes, strict JSON with no duplicate keys or unknown fields):

```json
{
  "schema_version": 1,
  "scenes": {
    "vault_hall": {
      "art": "preset:tavern",
      "alt_text": "Warm oak beams and brass taps."
    }
  }
}
```

- **Save-compatibility invariant:** Cosmetic presentation lives strictly outside `world.json`, so artwork or scene-binding updates never alter Core's compiled world digest and never invalidate player snapshots.
- **Domain-independent identifiers:** `art` uses prefix-typed references (`preset:<id>`, matching `^[a-z0-9][a-z0-9_-]{0,63}$`) with **zero hardcoded sprite enums** in `thinkbrain-package`. Absence of a scene key means default/unassigned (no `"auto"` sentinel).
- **Graceful host fallback:** Hosts that do not ship a referenced preset (e.g., CLI or text-only Reader configurations) ignore unavailable presets and render pure accessible text without failing.
- **Deferred binary assets:** `asset:*` references and the reserved inventory roles (`artwork`, `audio`, `localisation`) remain rejected fail-closed with `PackageErrorCode::UnsupportedMediaType` until lazy per-entry extraction, decoded-pixel/audio memory caps, and safe format decoders are specified. No image/audio/font binaries or external URLs are admitted yet.

---

## 4. Compatibility Matrix & Flagged Differences vs Android PR #27

| Surface | Android PR #27 (`tbp_v2_tool.py` / `TbpPackageVerifier.kt`) | Engine TBP-001 (`thinkbrain-package`) | Status |
| :--- | :--- | :--- | :--- |
| Signed `.tbp` v2 outer ZIP (`3` entries, `ZIP_STORED`) | `manifest.json`, `manifest.json.sig`, `payload.zip` | Identical | **100% byte-compatible (verified bidirectionally)** |
| Signed `manifest.json` 12 keys & Ed25519 raw signature | Exact 12 keys, 64-byte raw Ed25519 over raw bytes | Identical (`ed25519-dalek` `verify_strict`) | **100% compatible** |
| Inner `payload.zip` (`world.json` + optional `grammar.json`) | Lexicographically sorted inventory, SHA-256 + CRC-32 + 50x bomb guard | Identical | **100% compatible** |
| Signed Bookshop catalog (`thinkbrain-catalog-v1`) | `catalog.json` + 64-byte `catalog.json.sig` | Identical (`verify_catalog`) | **100% compatible** |
| Unsigned local `.tbp` v2 (`"unsigned_local": true`, `2` outer entries) | Not present in PR #27 | Additive opt-in (`allow_unsigned: false` by default) | **Flagged additive extension** |
| `grammar.json` size ceiling | `512 KiB` (`524,288 B`) in PR #27 | `1 MiB` (`1,048,576 B`, aligned with `thinkbrain-text::MAX_ALIAS_BYTES`) | **Flagged alignment (strict superset of PR #27)** |
| Reserved future roles (`artwork`, `audio`, `localisation`) | Generic `FORBIDDEN_FILE_TYPE` | Distinct `UNSUPPORTED_MEDIA_TYPE` fail-closed code | **Flagged additive refinement** |

> **Review note for Kai / Umbral / Gem:** Signed packages produced by PR #27's `scripts/tbp_v2_tool.py` verify cleanly in `thinkbrain-package` and `thinkbrain` CLI without modification, and signed packages produced by `thinkbrain-package::pack_signed` verify cleanly in `scripts/tbp_v2_tool.py verify`. Before Android migrates onto `thinkbrain-package`, crew should confirm whether `MAX_GRAMMAR_BYTES` should remain aligned at `1 MiB` (matching `thinkbrain-text::MAX_ALIAS_BYTES`, recommended) or be tightened back to `512 KiB`.

---

## 5. CLI Experience

```bash
# Verify envelope, signature/trust, inventory hashes, world compilation, and grammar budgets
thinkbrain check adventure.tbp --trusted-keys trusted_keys.json
thinkbrain check local-draft.tbp --allow-unsigned --json

# Verify envelope & inspect trust state, display metadata, and inventory hashes
thinkbrain inspect adventure.tbp --trusted-keys trusted_keys.json
thinkbrain inspect local-draft.tbp --allow-unsigned --json

# Play a single-file .tbp adventure (auto-selects free-text when grammar.json is present,
# or numbered choice mode when world.json only)
thinkbrain play adventure.tbp --trusted-keys trusted_keys.json
thinkbrain play local-draft.tbp --allow-unsigned --admission workshop-large

# Existing loose-file JSON workflows remain unchanged
thinkbrain play world.json --seed 42
thinkbrain play-text world.json --aliases grammar.json --seed 42
thinkbrain check-text world.json --aliases grammar.json
```

- `thinkbrain play <file>` automatically engages the package loader when `<file>` ends in `.tbp` (case-insensitive) or starts with ZIP magic `PK\x03\x04`.
- Player-mode `thinkbrain play` keeps world/grammar compiler diagnostics hidden behind a safe summary directing authors to `thinkbrain check`, preserving player-safety boundaries.
- Admission tiers remain opt-in (`--admission conservative` by default; `--admission workshop-large` explicitly required for `workshop-large` packages).

---

## 6. Android Migration Requirements & Binary Footprint Implications

*(Android migration is intentionally deferred pending crew review of this PR.)*

### 6.1 Migration Plan for `sillymotives/thinkbrain-android`

1. **Advance `thinkbrain-engine` pin** in `thinkbrain-android` once TBP-001 (and stacked PR #110) are merged, adding `thinkbrain-package` to `reader-ffi/Cargo.toml`.
2. **Expose thin JNI entry points in `reader-ffi`:**
   - `verifyAndExtractPackage(tbpBytes, trustedKeysJson, nowEpochSeconds, maxAdmissionTier, allowUnsigned)` -> structured JSON result (`trust`, `manifest`, `worldBytes`, optional `grammarBytes`, or structured `PackageErrorCode`).
   - `verifyCatalog(catalogBytes, sigBytes, trustedKeysJson, nowEpochSeconds)` -> structured `VerifiedCatalog` JSON.
   - Or directly `openPackageSession(tbpBytes, trustedKeysJson, ...)` so verified `world.json` and `grammar.json` never even need to bounce back across JNI!
3. **Retire duplicated Kotlin crypto/ZIP verification:**
   - Remove pure-Kotlin `Ed25519Verifier.kt` and ZIP/manifest parsing in `TbpPackageVerifier.kt` once JNI verification is wired and device-tested, eliminating cross-language parser drift.
   - Keep Kotlin solely responsible for Android filesystem storage (`FileLocalWorldStore`), anti-rollback sequence persistence, UI trust badges (`SignedPublisher` vs `UnsignedLocal`), and opt-in Bookshop HTTP transport (`-PbookshopNetwork=true`).
4. **Invariants preserved:** Default offline Reader APK retains zero `INTERNET` permission and 16 KiB ELF page alignment (`-Wl,-z,max-page-size=16384`).

### 6.2 Measured Binary Footprint (Release Profile)

Measured on `x86_64-unknown-linux-gnu` and `wasm32-wasip1` (`rustc 1.100.1`, workspace `--release` profile):

| Artifact | Baseline (PR #110 `f99fd1df`) | With TBP-001 (`thinkbrain-package`) | Measured Delta |
| :--- | ---: | ---: | ---: |
| `thinkbrain` CLI (`x86_64-unknown-linux-gnu`, `--release`, stripped) | `1,542,152 B` (`1.47 MiB`) | `1,725,568 B` (`1.65 MiB`) | **`+183,416 B` (`+179.1 KiB`)** |
| `tbp_wasi_probe.wasm` (`wasm32-wasip1`, `--release`, Core + Text + Package) | — | `959,719 B` (`937.2 KiB`) | Self-contained full stack |
| `tbp_wasi_probe` (`x86_64-unknown-linux-gnu`, `--release`) | — | `1,332,688 B` (`1.27 MiB`) | Self-contained full stack |

**Projected Android `arm64-v8a` `libthinkbrain_reader_ffi.so` impact:** ~`160–220 KiB` added native `.so` footprint (from `ed25519-dalek`, `miniz_oxide`, `crc32fast`, and strict ZIP/manifest verification), partially offset by removing pure-Kotlin `Ed25519Verifier.kt` and `TbpPackageVerifier.kt` DEX code.

---

## 7. Qualification Evidence

All checks below were actually executed on this branch (`rustc 1.100.1 (20ddd0171 2026-11-25)`, `wasmtime 48.0.11 (4a166e807 2026-12-04)`):

1. **Unit & adversarial suite (`thinkbrain-package`):**
   - Signed & unsigned trust separation, anti-downgrade refusal on stripped `manifest.json.sig`, revoked key rejection before JSON parse, admission-tier ceiling enforcement, expiry & not-yet-valid checks, extra outer entry rejection, tampered `payload.zip` hash refusal, `>50x` compression-bomb rejection, `../` path-traversal rejection, reserved future asset role (`artwork`) -> `UnsupportedMediaType`, `verify_catalog` round-trip, and identical packaged vs loose gameplay & snapshots.
2. **Committed public fixtures & PR #27 cross-implementation tests (`fixtures_interop`):**
   - `crates/thinkbrain-package/tests/fixtures/locked_door_signed.tbp` (`3,205 B`, built by Android PR #27's `scripts/tbp_v2_tool.py` from public MPL-2.0 `fixtures/scenarios/locked_door.json`) verified cleanly by `thinkbrain-package` and `thinkbrain check/inspect/play`, matching loose gameplay byte-for-byte.
   - `crates/thinkbrain-package/tests/fixtures/locked_door_unsigned.tbp` (`2,936 B`) refused under default signed-only policy and admitted under explicit `allow_unsigned`.
   - Reverse direction verified: Rust `thinkbrain-package::pack_signed` output (`3,190 B`) verified cleanly by Android PR #27's `scripts/tbp_v2_tool.py verify`.
3. **CLI end-to-end tests (`thinkbrain-cli` `package_cli`):**
   - `thinkbrain check`, `thinkbrain inspect`, and `thinkbrain play` verified across signed, unsigned, revoked-key, `workshop-large`, choice-only, free-text, and ZIP-magic-renamed `.tbp` files, with byte-identical transcripts against `thinkbrain play` / `thinkbrain play-text`.
4. **WASM & WASI functional qualification:**
   - `cargo check -p thinkbrain-package --target wasm32-unknown-unknown`: **PASS**.
   - `wasmtime target/wasm32-wasip1/release/examples/tbp_wasi_probe.wasm` (executed with **zero** `--dir` filesystem preopens) produced **byte-identical** output and SHA-256 digests against native `target/release/examples/tbp_wasi_probe`:
     - `signed_bytes=3179`, `signed_sha256=91c7f8c59029a45ea29c8702b91cfc1cb6f9de8af8a549404ae40cf43d890f00`
     - `unsigned_bytes=2925`, `unsigned_sha256=85fd109ed6899e8ef14607f30152b5538d29af22145966ace0f93c385a19eb34`
     - `transcript_sha256=1b5de61978b10833c2631a2a0db79b6c174339e4261c7f68b825a311cc0174f1`
     - `snapshot_sha256=87b1ea3b16ea16e8e5dfc006705a2554cd0a29ef5f28e309de153ecf29925583`
