# Stage 2 Measurements, Scenario Traces & Limitations (`Mission: The First World`)

> **Caveat:** All binary sizes and timings below are preliminary desktop Linux (`x86_64`) measurements for the Stage 2 experimental core. They are **not** Android APK or browser WASM measurements (R1b remains paused).

## 1. Environment, Baseline & Toolchain

- **ADR-002 Baseline Commit:** `048bc2a676eadc85c2a56c06feeaf2e1b0a17b348174bcdd7c71ccae07e7e8e2` (Draft PR #4)
- **Frozen R1a Reference Branch:** `feat/rust-002-first-nail` (Draft PR #3, untouched)
- **Pinned Rust Toolchain (`rust-toolchain.toml`):** `rustc 1.100.1` (`rustfmt`, `clippy`)
- **Safety Policy:** `#![forbid(unsafe_code)]` in both `thinkbrain-core` and `thinkbrain-cli`
- **Release Profile:** `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`

## 2. Dependency & Licence Record (`Cargo.lock`, 20 external crates + 2 workspace crates)

Direct dependencies:
- `serde 1.0` (`derive`) — `MIT OR Apache-2.0`
- `serde_json 1.0` — `MIT OR Apache-2.0`
- `sha2 0.10.9` (`default-features = false`, reviewed RustCrypto FIPS 180-4 SHA-256 for canonical `world_digest`) — `MIT OR Apache-2.0`

Transitive external crates (17): `block-buffer`, `cfg-if`, `cpufeatures`, `crypto-common`, `digest`, `generic-array`, `itoa`, `libc`, `memchr`, `proc-macro2`, `quote`, `serde_core`, `serde_derive`, `syn`, `typenum`, `unicode-ident`, `version_check`, `zmij` (all permissive `MIT OR Apache-2.0` / `Unlicense OR MIT`).

## 3. Measured Binary Sizes & Local CLI Timings

| Measurement | Raw Value | Notes |
| --- | ---: | --- |
| Optimized CLI ELF (`target/release/thinkbrain`) | **596,752 bytes (582.8 KiB)** | Includes `validate`, `observe`, `run`, `sha2` canonical digest, full ADR-002 core |
| Optimized CLI ELF (`gzip -9`) | **284,287 bytes (277.6 KiB)** | Compressed single-binary transfer size |
| Unlinked core library (`libthinkbrain_core.rlib`) | **3,833,322 bytes (3.66 MiB)** | Includes LLVM LTO bitcode prior to linking |
| CLI cold `run` — `locked_door.json` (4 events, n=25 median) | **1.60 ms** | Process spawn + strict JSON + compile + digest + 4 steps + 5 `observe()` + JSON output |
| CLI cold `run` — `errant_record.json` (5 events, n=25 median) | **1.40 ms** | Includes RNG rollback, deterministic RNG draw, `becomes_true` trigger, ending |
| CLI cold `run` — `the_witness.json` (4 events, n=25 median) | **1.45 ms** | Room-less world, 3 claims, symmetric `contradicts`, non-spoiler deduction |

## 4. Verified Scenario Transition Traces (`--seed 42`)

### A. *The Locked Door* (`fixtures/scenarios/locked_door.json`)
- **Canonical `world_digest`:** `6f4d0ab0a3931810343293061e685be4487570c34bb140376c9e69fa4f68c291`
- **Initial `observe()`:** Area text `"Anteroom: Cold stone floor and a bolted iron door."`; affordances: `take_item(brass_key)`, `pass_door(iron_door)` (`secret_hatch` omitted).
- **Trace:**
  1. `pass_door(door=iron_door)` -> `refused (door_locked)`: `"The iron door is bolted shut."` (`step = 0`)
  2. `take_item(item=brass_key)` -> `committed (step = 1)`: `"You pick up the brass key."` (`contained_in(brass_key)` atomically moved `anteroom -> player`)
  3. `unlock_door(door=iron_door, key=brass_key)` -> `committed (step = 2)`: `"The brass key turns cleanly in the iron door."`
  4. `pass_door(door=iron_door)` -> `committed (step = 3, ended = entered_vault)`: `"You step through the iron door."`, `"You reach the vault."` (`affordances = []`)
- **Alternate branch (integration test):** From step `0`, submitting undiscovered `pass_door(door=secret_hatch)` commits cleanly (`step = 1, ended = entered_vault`).

### B. *The Errant Record* (`fixtures/scenarios/errant_record.json`)
- **Canonical `world_digest`:** `d47c97b460de7f901c28a3b3a98f6579fe12e2775533f791ffc59a4a12ba0270`
- **Trace (`seed = 42`):**
  1. `reckless_probe()` -> `refused (int_overflow)`: `"Action refused: integer upper bound exceeded."` (provisional `roll_int`, `last_probe`, `rng_state`, `step`, and `"Provisional roll: ..."` all rolled back bit-for-bit)
  2. `quiet_audit_check()` -> `committed (step = 1)`: `"Quiet audit index reads 2."` (deterministic SplitMix64 advancement; snapshot export -> restore produces identical subsequent RNG draws)
  3. `stage_crown_transfer(record=harbour_deed)` -> `committed (step = 2)`: `"Drafted pending owner: Crown Trust."`
  4. `commit_record(record=harbour_deed)` -> `committed (step = 3)`: `"Harbour Deed now officially lists Crown Trust."` + trigger `vane_notices_dispute` (`becomes_true`): `"Across the courtyard, Magistrate Vane notices the altered deed and grows suspicious."`
  5. `seal_ledger()` -> `committed (step = 4, ended = disputed_seal)`: `"You stamp the ledger closed."`, `"The ledger closes under Magistrate Vane's scrutiny."` (`vane.notices` remains `1`; trigger does not re-fire)

### C. *The Witness* (`fixtures/scenarios/the_witness.json`)
- **Canonical `world_digest`:** `78af8529adc4c684a123e6b62d4aa4fd852409a17ff467fc940d0e33cf6381bd`
- **Initial `observe()`:** Shows only `Woollen Coat` and `Curfew Alibi` (zero leakage of `Midnight Ferry`); affordances: `press_alibi(elena)`, `confront(elena, claim_coat, claim_curfew)`.
- **Trace:**
  1. `confront(elena, claim_coat, claim_curfew)` -> `refused (no_contradiction)`: `"\"Woollen Coat\" and \"Curfew Alibi\" do not contradict each other."` (`step = 0`)
  2. `confront(elena, claim_curfew, claim_ferry)` -> `refused (not_eligible)` (`step = 0`)
  3. `press_alibi(witness=elena)` -> `committed (step = 1)`: `"Elena hesitates and lets slip: \"I boarded the midnight ferry.\""`; `observe()` now advertises all three unordered pairs (`coat vs curfew`, `coat vs ferry`, `curfew vs ferry`) without solving the deduction.
  4. `confront(elena, claim_ferry, claim_curfew)` (reversed order) -> `committed (step = 2, ended = truth_established)`: proves `symmetric: true` on `contradicts` and ends cleanly.

## 5. Automated Test Coverage (`cargo test --workspace --locked`, 16 passed / 0 failed)

- **Unit tests (6):** SplitMix64 reference corpus bit-exactness (`fixtures/reference_corpus_v1/rng_vectors.json`), `randbelow` $2^{64}$ boundary, `DecimalU64` round-trip above $2^{53}-1$, strict JSON duplicate keys & byte/depth/node caps.
- **Scenario qualification tests (3):** Full walkthroughs, discovery vs. experimentation, atomic containment, deterministic RNG advancement & rollback, snapshot export/restore continuation, non-spoiler deduction, reversed symmetric confrontation.
- **Negative & invariant tests (7):**
  - Absent relation targets across predicates (`false`), effects (`absent_relation_target` rollback), and Views (`ObserveError::AbsentRelationTarget`).
  - Incompatible property references at compile time (unknown property, mismatched copy types, rejected `entity_ref` property type) and runtime (multi-kind 1-hop `rel_target` lacking property).
  - Arithmetic overflow/underflow at `i64::MAX`/`i64::MIN` under both `clamp` and `reject`, plus compile-time rejection of unknown bound policies.
  - Execution budgets across eligibility (`allow_when`), effect execution (proving RNG/state rollback), View projection, and candidate enumeration.
  - Refusal non-disclosure: `reject` renders strictly against committed state and never exposes provisional mutations or provisional `emit`s.
  - Complete 17-case snapshot validation negative matrix (malformed JSON, duplicate keys, schema version, `world_id`, `world_digest`, `ImmutableRelationModified`, missing/unknown entities & properties, invalid types/bounds, unknown relation, kind mismatch, cardinality violation, invalid ending, overflowing `u64`), verifying active session stays bit-for-bit untouched after every failure.
  - Compiler rejection of circular predicates, `while_true` triggers, and canonical `world_digest` whitespace invariance vs. semantic sensitivity.

## 6. Honest Limitations (Intentionally Deferred Out of Stage 2)

1. **No text-command parser adapter yet:** Stage 2 executes strictly typed `Event::PlayerAction` inputs per ADR-002; natural-language input resolution lives outside the core and comes only after this contract is accepted.
2. **Experimental authoring JSON verbosity:** Raw core JSON is clean for the runtime and intentionally verbose for human authors (see `docs/STAGE2-AUTHORING-TRIAL.md`); authoring presets/lowering belong above the core, not inside it.
3. **No mobile/WASM platform proof, persistence crypto, or `.tbp` package verifier:** R1b, packaging, and Errata conversion remain explicitly gated.
4. **No runtime relation-filtered parameter scopes yet:** Affordance enumeration currently scans entities by declared parameter `kind` (bounded by `max_candidates_per_action`); for larger multi-parameter worlds in R2, optional parameter candidate filters will prevent unnecessary Cartesian checks.
