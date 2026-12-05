# AGENTS.md — ThinkBrain Rust

This file is the short continuation contract for human contributors and AI agents. Read [`README.md`](README.md) for the repository overview, [`docs/ADR-001-FOUNDING-DECISIONS.md`](docs/ADR-001-FOUNDING-DECISIONS.md) for product boundaries, [`docs/ADR-002-WORLD-CORE-ARCHITECTURE.md`](docs/ADR-002-WORLD-CORE-ARCHITECTURE.md) for the core runtime architecture, and [`docs/ROADMAP.md`](docs/ROADMAP.md) for the three-phase roadmap and active gates before making changes.

## Current Baseline (Post-M2 / M3a Design)

- **Merged core baseline on `main`:** M1b PR #8 merged at `9746bf9317504393264b0f3e906917c2d60474072cb62c63b342dc2f08595470` (post-merge CI [#47150978874](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47150978874)). M1c is a CLI-only qualification slice; the core and its 37 baseline tests are unchanged.
- **Implemented crates (`#![forbid(unsafe_code)]`, Rust `1.100.1`):** `thinkbrain-core` and `thinkbrain-cli` with M1a primitives (`prop_cmp_prop`, `adjust_int_by_prop`, `rel_has_any`, declarative `ParamScope` + `discover_when: false` bypass, diegetic bound-refusal text, lossless `DecimalI64`) and M1b transactional `MediaCue` outputs, passing **37 automated unit, scenario, negative, security, and snapshot-closure tests** across **six qualified micro-worlds** (*The Locked Door*, *The Errant Record*, *The Witness*, *Old Mill Lock*, *Merchant's Stall*, and *The Relay Tape*).
- **Experimental status:** this draft candidate uses `thinkbrain-core-exp-0` for oracle evidence, `thinkbrain-core-exp-1` for shared rules, and `thinkbrain-snapshot-exp-1`. Creator schemas exp-0/exp-1 explicitly select Core schema. None is frozen; no compatibility promise, migration or new Reader profile.
- **Preserved historical baselines (do not delete or rewrite):**
  - Frozen Python reference oracle: `sillymotives/think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233` (post-merge CI [#46963065645](https://github.com/sillymotives/think-brain-engine/actions/runs/46963065645)).
  - Superseded R1a prototype branch: `feat/rust-002-first-nail` (PR #3, `8f89539e1543b456c75623f8af6321ae58c32b598e03df1b80ceddf7ed6d2e74`, green CI [#46981583071](https://github.com/sillymotives/thinkbrain-rust/actions/runs/46981583071)).
  - Superseded ADR-002 draft branch: `docs/adr-002-world-core` (PR #4, `048bc2a676eadc85c2a56c06feeaf2e1b0a17b348174bcdd7c71ccae07e7e8e2`, included in PR #5).
- **Merged M1c baseline:** PR #9 at `e5edde3b5533b582ae82f4ee91c22e9ab13b6d22916c3366b07e135d6b47d67a` (post-merge CI [#47154359063](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47154359063)), 42 passing tests and six worlds.
- **Merged M2a baseline:** PR #10 at `c23416f4a2e439355a8ad505d753df18ba8d5047945e7d80b152979b8e2ab845` (post-merge CI [#47156368111](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47156368111) and [#47156368325](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47156368325)).
- **Merged M2b baseline:** PR #11 at `242b1ebb8a43b468b249ac526d06db1b8c61ab7edbddf6d00e4c8a248eb5bcc0` (post-merge CI [#47182242547](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47182242547), [#47182242456](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47182242456), [#47182242651](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47182242651)). [M2b evidence](docs/M2B-QUALIFICATION.md) records exact physical and emulator parity. M2 closed.
- **Merged M3a.0 design:** [PR #13](https://github.com/sillymotives/thinkbrain-rust/pull/13) at `b952b02d9978f569844fdc0945a1b9ec4c1f445e226a5c34c8567f570afa157c`; KDD-01–06 accepted, all six exact-head CI jobs green. See [lowering design and parity contract](docs/M3A-CLERKS-WORKSHOP.md).
- **Merged M3a.1:** [PR #14](https://github.com/sillymotives/thinkbrain-rust/pull/14), merge commit `0c5090334b0e138f534cbaffa71c5d1107ad2ef75c9b54ec0a1be7604afc8fc0` (Spatial foundations): experimental creator-only lowering; [spatial authoring guide](docs/M3A1-SPATIAL-AUTHORING.md). Post-merge CI is not recorded in this file; check the run list before relying on it.
- **Current slice:** owner-authorized Grand Consolidation combined candidate review; see [the consolidation register](docs/GRAND-CONSOLIDATION.md) for ownership, exact inputs and gates. Core/creator/adventure experiments are not merged. Records/deductions (M3a.2), dialogue (M3a.3), M3b-d, Reader, public ABI and release remain separately gated.
- **Recorded M2/M3 follow-ups (do not implement speculatively early):**
  - Canonical `DecimalU64` restore symmetry (rejecting leading zeros like `"007"`, matching `DecimalI64`) before v1.0 format freeze.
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
