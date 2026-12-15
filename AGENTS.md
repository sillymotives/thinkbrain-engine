# AGENTS.md — ThinkBrain Rust

This file is the short continuation contract for human contributors and AI agents. Read [`README.md`](README.md) for the repository overview, [`docs/ADR-001-FOUNDING-DECISIONS.md`](docs/ADR-001-FOUNDING-DECISIONS.md) for product boundaries, [`docs/ADR-002-WORLD-CORE-ARCHITECTURE.md`](docs/ADR-002-WORLD-CORE-ARCHITECTURE.md) for the core runtime architecture, and [`docs/ROADMAP.md`](docs/ROADMAP.md) for the three-phase roadmap and active gates before making changes.

## Current Baseline (Post-Grand Consolidation / M3 Creator Integration)

- **Current merged baseline on `main`:** CLEAN-CARGO-001 (#92), `b568500d5f6d1f50ead344732c655d3c440628b38746eeae65fcd21ce5418251`. Older baselines below are historical. Open candidates: #93 and #105. See STATUS.md.
- **Implemented crates (`#![forbid(unsafe_code)]`, Rust `1.100.1`):** `thinkbrain-core` and `thinkbrain-cli`; `thinkbrain-text` arrives with #93. Report actual exact-head test counts rather than historical counts as current totals.
- **Experimental status:** this draft admits Core and author exp-1 only, with `thinkbrain-snapshot-exp-2` as its sole canonical sparse save format. Text sidecars retain independent exp-0/exp-1 versions. Retired Core/author exp-0 and snapshot exp-1 are historical evidence, not supported inputs. Conservative admission remains default; expanded admission is a separate opt-in experiment. None is frozen; no compatibility promise, migration or new Reader profile.
- **Preserved historical baselines (do not delete or rewrite):**
  - Frozen Python reference oracle: `sillymotives/think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233` (post-merge CI [#46963065645](https://github.com/sillymotives/think-brain-engine/actions/runs/46963065645)).
  - Superseded R1a prototype branch: `feat/rust-002-first-nail` (PR #3, `8f89539e1543b456c75623f8af6321ae58c32b598e03df1b80ceddf7ed6d2e74`, green CI [#46981583071](https://github.com/sillymotives/thinkbrain-rust/actions/runs/46981583071)).
  - Superseded ADR-002 draft branch: `docs/adr-002-world-core` (PR #4, `048bc2a676eadc85c2a56c06feeaf2e1b0a17b348174bcdd7c71ccae07e7e8e2`, included in PR #5).
- **Merged M1c baseline:** PR #9 at `e5edde3b5533b582ae82f4ee91c22e9ab13b6d22916c3366b07e135d6b47d67a` (post-merge CI [#47154359063](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47154359063)), 42 passing tests and six worlds.
- **Merged M2a baseline:** PR #10 at `c23416f4a2e439355a8ad505d753df18ba8d5047945e7d80b152979b8e2ab845` (post-merge CI [#47156368111](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47156368111) and [#47156368325](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47156368325)).
- **Merged M2b baseline:** PR #11 at `242b1ebb8a43b468b249ac526d06db1b8c61ab7edbddf6d00e4c8a248eb5bcc0` (post-merge CI [#47182242547](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47182242547), [#47182242456](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47182242456), [#47182242651](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47182242651)). [M2b evidence](docs/M2B-QUALIFICATION.md) records exact physical and emulator parity. M2 closed.
- **Merged M3a.0 design:** [PR #13](https://github.com/sillymotives/thinkbrain-rust/pull/13) at `b952b02d9978f569844fdc0945a1b9ec4c1f445e226a5c34c8567f570afa157c`; KDD-01–06 accepted, all six exact-head CI jobs green. See [lowering design and parity contract](docs/M3A-CLERKS-WORKSHOP.md).
- **Merged M3a.1:** [PR #14](https://github.com/sillymotives/thinkbrain-rust/pull/14), merge commit `0c5090334b0e138f534cbaffa71c5d1107ad2ef75c9b54ec0a1be7604afc8fc0` (Spatial foundations): experimental creator-only lowering; [spatial authoring guide](docs/M3A1-SPATIAL-AUTHORING.md). Post-merge CI is not recorded in this file; check the run list before relying on it.
- **Current slice:** owner-authorized Clean Slate development integration, preserving the original Core and creator handoffs. Brings #40 Errata source fixture, #44 observation-only compositional text, #45 creator checkpoints and #43 offline radio settling together. Errata uses the existing Core; no new Core primitives or profile changes. Factored grammar preserves the original flat sidecar as a test oracle. Reusable records/deductions (M3a.2), dialogue (M3a.3), supplemental Errata parity and the independent Quill trial remain outstanding; do not claim M3 closed. The #52/#61 admission experiments remain outside this integration. Close the combined Core/creator development gate with exact-head hosted checks, WASI, outstanding Core memory evidence and crew GO before owner approval; physical Pixel and constrained 3 GB emulator qualification move to the Reader gate. After integration, Core enters maintenance mode. See [integration evidence](docs/M3-CREATOR-INTEGRATION.md).
- **Recorded M2/M3 follow-ups (do not implement speculatively early):**
  - Canonical `DecimalU64` restore symmetry (rejecting leading zeros like `"007"`, matching `DecimalI64`) is implemented in this candidate; retain its regressions.
  - Distinct Rust save storage namespaces on Android/web hosts so pre-release prototype saves remain untouched without migration code.
  - Parameter-independent guard hoisting in `observe()` where justified by measured multi-chapter world sizes.

Do not confuse the historical Python *Author's Workshop* (`ENGINE-005`) with **ThinkBrain Studio** (a future Phase III graphical authoring environment).

**Product direction (ADR-001 addendum):** Engine/free creator tools stay together; separate Reader and Studio repositories when authorized. Bookshop belongs in Reader, not core. Errata is the first conversion/internal qualification title. The paid Reader launch must bundle complete Secret; Errata and Energy are intended separate £1 purchases. Independent imports remain free. M4 qualification does not authorize public launch or format freeze; follow the commercial launch gate in the roadmap.

## Non-Negotiable Invariants

- **Data-only, bounded execution:** `thinkbrain-core` compiles untrusted declarative data into an opaque `CompiledWorld`. No arbitrary scripts, native plugins, filesystem I/O, network calls, wall clocks, or `unsafe` code.
- **Genre-agnostic core:** Do not add hardcoded room, inventory, record, commerce, or dialogue subsystems to `thinkbrain-core`. Domain conveniences belong in compile-time lowering presets above the core.
- **Deterministic atomic transitions:** Preconditions evaluate at committed step `T` (matching `observe()`). Effects, `becomes_true` triggers, and endings run against provisional state under shared budgets (including metered RNG rejection sampling and checked `step` increment). Any refusal or budget error rolls back state, step, RNG, and provisional narrative completely.
- **Confidentiality & refusal separation:** Keep player-facing `StepOutcome` and `Observation` strictly separate from author/debug `StepDiagnostic` and `DebugInspection`. Scrub post-mutation/post-RNG player refusals; render `reject` templates strictly against committed state. Remember `StepOutcome::BudgetExceeded` remains distinguishable from `StepOutcome::Refused`.
- **Snapshot closure & immutability:** Every compiled world must satisfy conservative worst-case snapshot closure (6x JSON escaping for `text`, relation-map metadata, edge overhead, depth coherence). Snapshots serialize mutable state only; restoration rejects immutable-relation tampering and leaves active sessions untouched on any failure.
- **Creator independence:** Basic authoring, documentation, validation, and local playtesting remain free and offline. No mandatory storefront, account, DRM, or AI provider inside the engine or `.tbp` package format.
- **Clean cutover:** Preserve the original Python engines, game editions, provenance and prototype save data as historical evidence. Reuse existing repositories and qualify Rust replacements before deployment cutover. After cutover, maintain only the Rust generation; no ongoing Python support or experimental-save migration commitment. Never silently overwrite old saves. Repository archival, renaming, data deletion and deployment changes require separate authorization.

## Working Practice

1. Check the actual repository, branch/HEAD, open PRs, and active milestone gate before acting. Repository code and docs are authoritative over prior conversation memory.
2. Work in small, independently reviewable slices on isolated branches (`M1a`, `M1b`, `M1c`, etc.). Keep shared contracts owned by one coordinator if parallelizing.
3. Prove every contract change with both positive scenario tests and negative/boundary/budget tests. Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace --locked`.
4. Do not add runtime dependencies, freeze public formats, merge, tag, release, or start the next milestone without explicit owner authorization. Do not claim tests or CI passed unless actually observed.
5. Keep handoffs concise and verifiable: mission, exact HEAD SHA, CI run URLs, tests actually run, measured sizes where relevant, remaining limitations, and next gated step.

MPL-2.0 is the selected intended licence for the open core. Formal licence notices, dependency/SBOM audit, non-core licensing, store listings, and public release remain gated on M4 release readiness.
