# Stage 2 Measurements, Scenario Traces, Confidentiality Boundary & Limitations (`Mission: The First World's Qualification`)

> **Caveat:** All binary sizes and timings below are preliminary desktop Linux (`x86_64`) measurements for the Stage 2 experimental core. They are **not** Android APK or browser WASM measurements (R1b remains paused).

## 1. Environment, Baseline & Toolchain

- **ADR-002 Baseline Commit:** `048bc2a676eadc85c2a56c06feeaf2e1b0a17b348174bcdd7c71ccae07e7e8e2` (Draft PR #4, untouched)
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
| Optimized CLI ELF (`target/release/thinkbrain`) | **614,408 bytes (600.0 KiB)** | Includes `validate`, `observe`, `run`, `sha2` digest, strict nested validation, full ADR-002 core |
| Optimized CLI ELF (`gzip -9`) | **290,839 bytes (284.0 KiB)** | Compressed single-binary transfer size |
| Unlinked core library (`libthinkbrain_core.rlib`) | **3,974,618 bytes (3.79 MiB)** | Includes LLVM LTO bitcode prior to linking |
| CLI cold `run` — `locked_door.json` (4 events, n=25 median) | **1.66 ms** | Process spawn + strict JSON + compile + digest + 4 steps + 5 `observe()` + JSON |
| CLI cold `run` — `errant_record.json` (5 events, n=25 median) | **1.53 ms** | Includes RNG rollback, deterministic RNG draw, `becomes_true` trigger, ending |
| CLI cold `run` — `the_witness.json` (4 events, n=25 median) | **1.61 ms** | Room-less world, 3 claims, symmetric `contradicts`, non-spoiler deduction |
| CLI cold `run` — `old_mill_lock` / `trial_world.json` (10 events, n=25 median) | **2.33 ms** | Canal lock keeper regression scenario (3 refusals + 7 committed steps + ending) |

## 4. Verified Regression Scenario Traces (`--seed 42`)

### A. *The Locked Door* (`fixtures/scenarios/locked_door.json`)
- **Canonical `world_digest`:** `6f4d0ab0a3931810343293061e685be4487570c34bb140376c9e69fa4f68c291`
- **Trace:** `pass_door(iron_door)` -> `refused (door_locked)` (step 0) -> `take_item(brass_key)` (step 1, atomic `many_to_one` move) -> `unlock_door(iron_door, brass_key)` (step 2) -> `pass_door(iron_door)` (step 3, `ended = entered_vault`). Alternate branch proves hidden `secret_hatch` is omitted from `observe()` yet executable via experimentation.

### B. *The Errant Record* (`fixtures/scenarios/errant_record.json`)
- **Canonical `world_digest`:** `d47c97b460de7f901c28a3b3a98f6579fe12e2775533f791ffc59a4a12ba0270`
- **Trace (`seed = 42`):** `reckless_probe()` -> player-facing `refused (action_refused)` / debug diagnostic `int_overflow` (full state + RNG + narrative rollback) -> `quiet_audit_check()` (step 1, deterministic RNG index `2`, snapshot export/restore continuation verified) -> `stage_crown_transfer` (step 2) -> `commit_record` (step 3, fires `vane_notices_dispute` `becomes_true` trigger once) -> `seal_ledger` (step 4, `ended = disputed_seal`, trigger does not re-fire).

### C. *The Witness* (`fixtures/scenarios/the_witness.json`)
- **Canonical `world_digest`:** `78af8529adc4c684a123e6b62d4aa4fd852409a17ff467fc940d0e33cf6381bd`
- **Trace:** `confront(elena, claim_coat, claim_curfew)` -> `refused (no_contradiction)` (step 0) -> `confront(elena, claim_curfew, claim_ferry)` -> player-facing `refused (action_unavailable)` / debug `not_eligible` (step 0) -> `press_alibi(elena)` (step 1; `observe()` advertises all 3 unordered known pairs without solving the mystery) -> reversed-order `confront(elena, claim_ferry, claim_curfew)` (step 2, `ended = truth_established`, proving `symmetric: true`).

### D. *Old Mill Lock* (`fixtures/authoring_trial/trial_world.json` — Automated Regression Qualification)
- **Canonical `world_digest`:** `4d5ae8ede38da157a9f97933a05e1ee408f250467b12b7e0dc44c98aac8991e7`
- **Trace (`seed = 42`, 10 events -> 7 committed steps):**
  1. `open_sluice` while lower gate open -> `refused (lower_gate_open)` (step 0)
  2. `board_lock(barge_kestrel)` -> committed (step 1, `moored_at -> lock_basin`)
  3. `close_lower_gate` -> committed (step 2)
  4. `drain_sluice` at mark 0 -> player `refused (action_refused)` / debug `int_underflow` (step 2)
  5. `open_sluice` x3 (marks 0 -> 1 -> 2 -> 3) -> committed (steps 3, 4, 5); step 5 fires `chamber_equalized` (`becomes_true`) and updates `lockhouse_board` View
  6. `open_sluice` at mark 3 -> player `refused (action_refused)` / debug `int_overflow` (step 5)
  7. `open_upper_gate` -> committed (step 6)
  8. `release_to_upper(barge_kestrel)` -> committed (step 7, `ended = kestrel_cleared`, `affordances = []`)

## 5. Automated Test Coverage (`cargo test --workspace --locked`: 23 passed, 0 failed)

- **Unit tests (6):** SplitMix64 reference corpus bit-exactness, `randbelow` $2^{64}$ boundary, `DecimalU64` round-trip above $2^{53}-1$, strict JSON duplicate-key/byte/depth/node enforcement.
- **Scenario qualification tests (4):** Full regression walkthroughs for *The Locked Door*, *The Errant Record*, *The Witness*, and *Old Mill Lock*.
- **Negative, security & invariant suites (13):**
  1. Strict nested-schema validation (misspelled rule guard `"whne"`, misspelled bound policy key `"overflw_policy"`, malformed optional `category`/`title`, conflicting `"text"` + `"fallback"`, unknown keys in predicates/effects).
  2. Fully bounded observation (empty-kind short-circuit, intermediate candidate recursion step charging, `max_predicate_depth` on `CallPred` chains in both `step` and `observe`, metadata/output byte accounting).
  3. Snapshot closure (repeated large 1 KiB defaults expanding beyond `max_source_bytes` round-tripping cleanly under `max_snapshot_bytes`, compile-time rejection of expansion bombs, growing `many_to_many` mutable relations round-tripping & failing closed at `max_mutable_edges` on both `step` and `restore_snapshot_bytes`).
  4. Escaped-text 6x snapshot closure, relation-map metadata accounting & depth coherence (repeated control characters `\u0000`/`\u0001`/`\u001f`, quotes, and backslashes expanding up to 6x in JSON; relation-map metadata charged even at `max_mutable_edges = 0`; `max_json_depth < 4` rejected at compile time while `max_json_depth = 4` round-trips mutable edges cleanly).
  4. Discovery & refusal safety (uniform player-facing refusal across nonexistent, wrong-kind, and hidden/ineligible bindings; separate author/debug `StepDiagnostic`; scrubbed player-facing refusal across RNG `choose_weighted` and provisional-mutation refusal branches).
  5. Transactional boundaries (checked `step` overflow at `u64::MAX` failing closed with `step_counter_overflow` instead of saturating; metered SplitMix64 `randbelow_metered` charging every rejection-sampling retry to `StepBudget` with full rollback).
  6. Absent relation targets across predicates, effects, and Views.
  7. Compile-time & runtime incompatible property references.
  8. `i64::MAX` / `i64::MIN` arithmetic overflow/underflow under both `clamp` and `reject`, plus typo bound policy rejection.
  9. Execution budgets across eligibility, effect execution, View projection, and candidate enumeration.
  10. Refusal non-disclosure (provisional `emit` discarded and `reject` templates rendered strictly against committed state).
  11. 17-case snapshot validation negative matrix (including `RestoreError::ImmutableRelationModified`), leaving active sessions bit-for-bit untouched.
  12. Circular predicate rejection, `while_true` rejection, and canonical `world_digest` whitespace invariance vs. semantic sensitivity.

## 6. Confidentiality Boundary (Explicit Specification)

ThinkBrain Core enforces a strict separation between **player-facing output** (`Session::step` -> `StepOutcome`, `Session::observe` -> `Observation`) and **author/debug output** (`Session::step_with_diagnostics` -> `StepReport.diagnostic`, `Session::inspect_debug` -> `DebugInspection`):

- **Guaranteed by the core:**
  1. Player `Observation` never includes hidden entities filtered out by Views, raw property/relation maps, or RNG state.
  2. Unknown actions, nonexistent entity bindings, wrong-kind bindings, and failed `allow_when` checks all return the **identical** player-facing refusal (`action_unavailable`), preventing error-message existence oracles.
  3. All provisional `emit` text is discarded on rollback, and authored `reject` templates render strictly against **committed** state.
  4. Any refusal occurring **after** a provisional state mutation or RNG sample inside a transaction (including `choose_weighted` branches or `int_overflow`/`int_underflow`) is scrubbed to a uniform player-facing refusal (`action_refused`), preventing branch-specific refusal messages from leaking rolled-back RNG or provisional outcomes.
- **Inherent author-level and resource-limit boundary (cannot be eliminated by the runtime alone):**
  1. **`StepOutcome::BudgetExceeded` remains distinguishable from ordinary `StepOutcome::Refused`**, including when budget exhaustion occurs after provisional state mutations or RNG draws (e.g., an RNG rejection-sampling retry or post-mutation effect exhausting `StepBudget`). Player-facing `BudgetExceeded` carries only a generic message while detailed budget diagnostics remain in `StepReport.diagnostic`, but the outcome variant itself intentionally signals resource-limit exhaustion rather than gameplay refusal.
  2. Because ADR-002 deliberately permits **experimentation** with undiscovered-but-eligible actions (e.g., submitting `pass_door(secret_hatch)`), an external caller that guesses an executable hidden ID directly can still observe commit vs. refusal.
  3. If an author designs a transaction where an RNG draw conditionally commits on some outcomes and triggers a bound `reject` on others, *whether* the transaction commits vs. refuses necessarily reflects that outcome. Authors should model adverse random outcomes as committed transitions rather than rolled-back `reject`s.

## 7. Required R2 Follow-Ups & Remaining Limitations

1. **Candidate-scope requirements for R2 (do not solve scalability by raising limits):** Stage 2 enumerates candidate parameter bindings by entity `kind`, charging every intermediate recursion step to `max_candidates_per_action` and short-circuiting empty kinds. For multi-parameter actions in larger worlds (e.g., 30+ items or claims), R2 must introduce declarative **parameter candidate scopes** (e.g., restricting `$item` candidates to entities sharing a relation target or matching a cheap unary filter before Cartesian combination) rather than simply inflating `max_candidates_per_action`.
2. **Lossless signed `i64` handling required before WASM/JavaScript integration:** Stage 2 already encodes unsigned `u64` fields (`step`, `rng_seed`, `rng_state`) as lossless decimal strings (`DecimalU64`), while signed `i64` property values (`Value::Int`) still serialize as raw JSON numbers. JavaScript `Number` loses integer precision outside $[-(2^{53}-1), +(2^{53}-1)]$. Before any WASM/JavaScript host integration (R1b/R4), signed `i64` values across external JSON/WASM boundaries (including snapshots and debug DTOs) must adopt a lossless encoding (such as signed decimal strings or BigInt bindings) or a normative safe-integer range contract enforced at compilation.
3. **Intentionally deferred out of Stage 2:** No text-command parser adapter, no authoring presets/DSL above the core, no R1b Android/WASM builds, no persistence crypto or `.tbp` package verifier, and no Errata conversion yet.
