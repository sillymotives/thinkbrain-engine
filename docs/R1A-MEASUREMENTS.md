# R1a Measurements, Conformance Results & Toolchain Record (`RUST-002 / The First Nail`)

> **Important caveat:** All binary sizes and timings below are **preliminary local desktop Linux measurements** for the R1a narrow prototype. They are **not** Android APK download estimates or browser WASM measurements (those belong to R1b after review).

## 1. Environment & Toolchain

- **Host OS / Arch:** `Linux 6.12.113+deb13-amd64 #1 SMP PREEMPT_DYNAMIC Debian 6.12.113-1 (2026-10-15) x86_64`
- **Pinned Rust Toolchain (`rust-toolchain.toml`):** `rustc 1.100.1 (20ddd0171 2026-11-25)` / `cargo 1.100.1 (3acc79c0c 2026-11-05)`
- **Python Reference Oracle:** `sillymotives/think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233` (post-merge CI run `46963065645` green on Python 3.11 & 3.13; local differential check on Python 3.13.5)
- **Safety Policy:** `#![forbid(unsafe_code)]` enforced in both `thinkbrain-core` and `thinkbrain-cli`
- **Release Profile (`Cargo.toml`):** `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`

## 2. Dependency & Licence Record (`Cargo.lock`, 11 total crates)

Direct dependencies only:
- `serde 1.0.229` (`derive`) — `MIT OR Apache-2.0`
- `serde_json 1.0.154` — `MIT OR Apache-2.0`

Transitive crates (9): `itoa 1.0.19`, `memchr 2.8.3`, `proc-macro2 1.0.107`, `quote 1.0.47`, `serde_core 1.0.229`, `serde_derive 1.0.229`, `syn 3.0.10`, `unicode-ident 1.0.27`, `zmij 1.0.23` (all `MIT OR Apache-2.0` / `Unlicense OR MIT`). Zero crypto, ZIP, async, regex, or GUI dependencies in R1a.

## 3. Measured Binary Sizes & Local Timing

| Measurement | Raw Value | Notes |
|---|---:|---|
| Optimized CLI ELF (`target/release/thinkbrain`) | **558,432 bytes (545.3 KiB)** | Single self-contained native executable (`validate`, `play`, `replay`, `conformance`) |
| Optimized CLI ELF (`gzip -9`) | **269,425 bytes (263.1 KiB)** | Compressed single-binary transfer size |
| Unlinked core library (`libthinkbrain_core.rlib`) | **2,858,328 bytes (2.73 MiB)** | Includes LLVM LTO bitcode metadata prior to final linking |
| Rust CLI cold replay (20 cmds, `beacon_tower.json`, n=25) | **1.50 ms** | Full process spawn + strict JSON parse + compile + 20 turns + `observe()` + JSON output |
| Python reference in-process replay (20 cmds, n=25) | **7.46 ms** | Excluding Python interpreter startup |
| Python reference cold process replay (20 cmds, n=10) | **181.72 ms** | Process spawn + Python import + compile + 20 turns |

## 4. Conformance & Differential Results

### A. Frozen Reference Corpus v1 (`thinkbrain conformance fixtures/reference_corpus_v1`)

| Suite | Status | Pass | Fail | Unsupported | Notes |
|---|---|---:|---:|---:|---|
| `rng_vectors.json` | **PASS** | 6 | 0 | 0 | All 6 seeds (`0`, `1`, `42`, `101`, `2026`, `2^64-1`), `next_u64`, and `randbelow` bit-exact |
| `validation_cases.json` | **PARTIAL_PASS** | 2 | 0 | 9 | `unsupported_schema_version` & `missing_records_capability` exact code match; remaining 9 cases use full ENGINE-005 capabilities and fail closed cleanly as `UNSUPPORTED_IN_R1A` |
| `observation_cases.json` | **UNSUPPORTED_IN_R1A** | 0 | 0 | 1 | Requires `living_records`, `deductionist`, `living_prose` |
| `rollback_cases.json` | **UNSUPPORTED_IN_R1A** | 0 | 0 | 1 | Requires `living_records`, `deductionist`, `living_prose` |
| `parser_unicode_cases.json` | **UNSUPPORTED_IN_R1A** | 0 | 0 | 1 | Requires `living_records`, `deductionist`, `living_prose` |
| `persistence_cases.json` | **UNSUPPORTED_IN_R1A** | 0 | 0 | 1 | Persistence crypto deferred out of R1a |
| `errata_walkthroughs.json` | **UNSUPPORTED_IN_R1A** | 0 | 0 | 1 | Full Errata Clerk is R2 scope |

### B. Portable Narrow R1a Differential Qualification (`fixtures/narrow_r1a/beacon_tower.json`)
- **Python (`2a358130`) vs. Rust (`thinkbrain` CLI):** **20/20 steps matched 100%** at `seed = 18446744073709551615` (`u64::MAX`) across `current_room`, `inventory`, `turn`, `ended`, `ending_id`, `resources`, author `flags`, `rng_seed`, `rng_state`, and final discovery-filtered `observe()`.
- **Workspace test suite (`cargo test --workspace --locked`):** **9 passed, 0 failed** (6 unit tests + 3 end-to-end qualification tests covering winning route, atomic transaction rollback, typed `Action` vs text convergence, non-takeable/blocked/repeat/post-ending behavior, observation purity, duplicate JSON keys, unsupported schema/capability fail-closed rejection, and `MAX_COMMAND_LENGTH`).

## 5. Known Limitations & Deliberate Differences Documented for R2 Review

1. **Narrow capability slice:** Only `declarative_story_json` + narrow `lexicon`, `living_world`, `quartermaster`, and `looking_glass` are implemented in R1a; all unsupported capabilities fail closed explicitly.
2. **External JSON `u64` encoding (deliberate improvement):** New Rust CLI/DTO JSON encodes `rng_seed` and `rng_state` as decimal strings (`DecimalU64`) to stay lossless in JavaScript/WASM, while still parsing raw JSON `u64` values from the frozen Python corpus.
3. **Unicode case normalization:** R1a uses Rust `str::to_lowercase()` rather than full Unicode `casefold()`; R2 should evaluate `icu_casemap` or explicit spec normalization rules for non-ASCII casefold edge cases (e.g., German `ß`/`ss`).
4. **R1a is disposable prototype evidence:** Per `ROADMAP.md`, R1a establishes toolchain, strict parsing, SplitMix64 parity, and preliminary desktop footprint. Do not assume R1a's internal `StoryV2` struct layout must be retained in R2 without completing the architectural design review first.

## 6. Reproducible Commands

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo build --release --locked -p thinkbrain-cli
./target/release/thinkbrain validate fixtures/narrow_r1a/beacon_tower.json --json
./target/release/thinkbrain conformance fixtures/reference_corpus_v1
python3 tools/verify_narrow_r1a_differential.py \
  --python-engine-repo /path/to/think-brain-engine-at-2a358130 \
  --rust-bin target/release/thinkbrain
```
