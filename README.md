# ThinkBrain

**A tiny player containing enormous worlds.**

*Operation Rusty Nails · The next generation of ThinkBrain*

ThinkBrain is an offline-first, deterministic interactive world runtime written in Rust. Its goal is to make building, sharing, and experiencing rich interactive fiction approachable for independent authors, players, and people creating with their own AI tools—without locking anyone to proprietary servers, mandatory subscriptions, or fragile bespoke scripts.

> **Current status (M3, The Clerk's Workshop):** M2 and M3a.0/1 are merged; [Grand Consolidation #33](https://github.com/sillymotives/thinkbrain-rust/pull/33) and [Lean Shipwright #42](https://github.com/sillymotives/thinkbrain-rust/pull/42) are now on main (`0cb4ad73f68e`). This Clean Slate integration candidate brings together the [Errata world](docs/M3-ERRATA-CONVERSION.md), [compositional text](docs/TEXT-ADAPTER-EXP1.md) and [creator checkpoints](docs/CREATOR-CHECKPOINTS.md). Generic record/deduction and dialogue presets, supplemental parity and Stranger's Quill II remain open. [Deep Horizon #52](https://github.com/sillymotives/thinkbrain-rust/pull/52) is independent experimental capacity work. See [integration evidence](docs/M3-CREATOR-INTEGRATION.md) and the [roadmap](docs/ROADMAP.md). The Android/WASM probes are not the Reader or public ABI.
> **Experimental notice:** The engine and creator formats are still development formats, not public commitments. The merged baseline supports Core exp-0/exp-1 and dense snapshot exp-1; this candidate admits Core/author exp-1 only and uses sparse, canonical-or-reject snapshot exp-2 as its sole persistence format. Text sidecars retain independent exp-0/exp-1 versions. Conservative admission remains the default; wider creator envelopes are explicit experiments, not qualified Reader tiers. Development integration requires exact combined-head CI, WASI, Core memory evidence and independent review. Physical Pixel and constrained 3 GB emulator qualification belong to the Reader gate. No release, app-store distribution, or public contract freeze authorized.

---

## Quick Start (Contributor & Author Workflow)

Requires Rust `1.100.1` (pinned in [`rust-toolchain.toml`](rust-toolchain.toml)):

```bash
# Run formatting, lint, and full test suite
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked

# Validate, inspect, and run a world with the CLI
cargo run --locked -p thinkbrain-cli -- validate fixtures/scenarios/locked_door.json --json
cargo run --locked -p thinkbrain-cli -- observe  fixtures/scenarios/locked_door.json --seed 42 --json
cargo run --locked -p thinkbrain-cli -- run      fixtures/scenarios/locked_door.json \
  --events fixtures/scenarios/locked_door_events.json --seed 42 --json

# Read a complete observation and transcript, or play interactively
cargo run --locked -p thinkbrain-cli -- observe fixtures/scenarios/locked_door.json
cargo run --locked -p thinkbrain-cli -- run fixtures/scenarios/the_relay_tape.json \
  --events fixtures/scenarios/the_relay_tape_events.json --seed 42
cargo run --locked -p thinkbrain-cli -- play fixtures/scenarios/locked_door.json --seed 42
```

In `play`, enter a displayed action number or `q` / `quit`. EOF exits cleanly; invalid input does not advance the world. Numbered choices are refreshed after each attempt. Text-only transcripts present committed media alternatives in their original order. Hidden actions can still be tested through `run --events`, which accepts explicit typed events. The `--json` workflow remains a creator interface and may include author diagnostics; do not present it directly to players.

---

## Creator integration preview

The draft creator tools can play the synthetic seed-vault regression world (records, deductions, journal, record desk, dialogue and an exp-1 compositional sidecar):

```sh
cargo run --locked -p thinkbrain-cli -- play-text fixtures/synthetic/seed_vault/world.json --aliases fixtures/synthetic/seed_vault/grammar.json --seed 7
cargo run --locked -p thinkbrain-cli -- checkpoint fixtures/synthetic/seed_vault/world.json --seed 7 --out /tmp/seed-vault-new-save.json
```

Commercial adventures and their qualification live in their own private repositories; the public suite needs none of them (see [fixtures/PROVENANCE.md](fixtures/PROVENANCE.md)).

Use a new output path for every checkpoint. See [text adapter](docs/TEXT-ADAPTER-EXP1.md), [checkpoint guide](docs/CREATOR-CHECKPOINTS.md) and [qualification plan](docs/M3-CREATOR-INTEGRATION.md). These are draft creator capabilities, not a frozen package or Reader contract.

---

## Architecture & Ecosystem Boundaries

ThinkBrain separates **what a world's rules mean** from **how authors write worlds** and **how players experience or obtain them**:

| Layer | Responsibility | Hard Boundary |
| --- | --- | --- |
| **Open Engine Core (`thinkbrain-core`, MPL-2.0; see [scope](LICENSING.md))** | Strict bounded compiler (`CompiledWorld`), deterministic transactional `Session::step`, pure read-only `Session::observe`, SplitMix64 RNG, lossless snapshot export/restore, execution & observation budgets | Zero filesystem, network, clocks, GUI, audio hardware, DRM, or store hooks |
| **Free Creator Toolchain (`thinkbrain-cli`, public schemas, experimental lowering presets & text adapter)** | Offline validation, observation, playtesting, regression replay, and open `.tbp` package creation/verification | Always free and offline; no mandatory account, store approval, or AI service |
| **Official Reader (nominal £1 / "One Pound Feesh" store app)** | Accessible offline mobile/web UI, media playback, local library, embedded Bookshop, free independent `.tbp` imports, portable save export/import | Must dogfood the exact public core ABI—no private backdoors |
| **Downloadable Catalogue & Optional Storefront (future)** | Minimal signed static free catalogue first; first-party purchases at Reader launch; later optional third-party commerce & payouts | Never coupled into the core or `.tbp` format; creators retain ownership and external distribution rights |

---

**Product direction:** Engine and free creator tools remain in this workspace; Reader and future Studio have separate product repositories when authorized. Bookshop is embedded in Reader. Errata is the first conversion/internal qualification title. The commercial £1 Reader includes complete *The Secret That Wasn't*, with *The Errata Clerk* and *Energy Never Dies… But You Can* intended as separate £1 purchases. Independent imports and basic creator tools remain free. See the [3 December product addendum](docs/ADR-001-FOUNDING-DECISIONS.md#3-december-2026--reader-bookshop-and-product-boundaries).

---

## Core Design Principles

- **Understand rules, do not prescribe genres:** `thinkbrain-core` has no hardcoded room, inventory, record, or dialogue subsystems. Spatial adventures, civic ledgers, room-less hearings, and canal lock simulations all execute on the same small primitives (`Kinds`, typed `Properties`, typed `Relations`, pure `Predicates`, `Actions`, `becomes_true` `Triggers`, read-only `Views`, and `Endings`).
- **One validated execution path:** Typed UI actions and future natural-language text adapters converge on typed, ID-bearing `Event::PlayerAction` transitions. An advertised affordance is an **invitation to attempt**, never a guarantee of success.
- **Fail-closed security & confidentiality:** Untrusted JSON inputs and snapshots are strictly bounded (duplicate-key rejection, depth/node/byte caps, 6x JSON-escape snapshot closure, immutable-relation protection). Player-facing refusals are separated from author/debug diagnostics (`Session::step_with_diagnostics`) and scrubbed after provisional or RNG mutations.
- **Inheritance, not erasure:** The original Python engine (`sillymotives/think-brain-engine@2a358130`) and original editions of *The Errata Clerk*, *The Secret That Wasn't*, and *Energy Never Dies… But You Can* remain preserved. ThinkBrain Rust makes a clean pre-release compatibility break rather than reproducing historical Python internals.

---

## Repository Map & Documentation Index

| Document / Path | Purpose |
| --- | --- |
| [`docs/ADR-001-FOUNDING-DECISIONS.md`](docs/ADR-001-FOUNDING-DECISIONS.md) | Accepted product direction, intended MPL-2.0 licence, creator independence, and nominal paid official player |
| [`docs/ADR-002-WORLD-CORE-ARCHITECTURE.md`](docs/ADR-002-WORLD-CORE-ARCHITECTURE.md) | Accepted core runtime primitives, transactional semantics, observation safety, and 3 micro-scenario specifications |
| [`docs/ROADMAP.md`](docs/ROADMAP.md) | Accepted three-phase roadmap (Phase I First Product, Phase II Full Stack Recovery, Phase III Storefront & Ecosystem), gates, and preserved R0/R1a history |
| [`docs/WORLD-CORE-AUTHORING-GUIDE.md`](docs/WORLD-CORE-AUTHORING-GUIDE.md) | Historical exp-0 authoring reference; not the current candidate's runnable schema |
| [`docs/STAGE2-MEASUREMENTS-AND-TRACES.md`](docs/STAGE2-MEASUREMENTS-AND-TRACES.md) | Historical Stage 2 desktop binary sizes (`600.0 KiB` raw / `284.0 KiB` gzip-9), scenario traces, and confidentiality boundary |
| [`docs/M1A-MEASUREMENTS.md`](docs/M1A-MEASUREMENTS.md) | Mission M1a desktop binary sizes, commerce proof, `DecimalI64` contract, and limitations |
| [`docs/M1B-MEASUREMENTS.md`](docs/M1B-MEASUREMENTS.md) | Mission M1b desktop binary sizes, transactional `MediaCue` proof, 6-world qualification, and M2/M3 follow-ups |
| [`docs/M1C-QUALIFICATION.md`](docs/M1C-QUALIFICATION.md) | Creator CLI contracts, smoke-test coverage and review gate |
| [`docs/STAGE2-AUTHORING-TRIAL.md`](docs/STAGE2-AUTHORING-TRIAL.md) | Unfiltered findings from the independent *Mini Stranger's Quill* blind authoring trial (*Old Mill Lock*) |
| [`AGENTS.md`](AGENTS.md) | Short continuation contract and engineering invariants for human contributors and AI agents |
| [`crates/thinkbrain-core`](crates/thinkbrain-core) | Opaque compiler, evaluator, transactional session, SplitMix64 RNG, strict JSON parser, and snapshot engine (`#![forbid(unsafe_code)]`) |
| [`crates/thinkbrain-cli`](crates/thinkbrain-cli) | Minimal `thinkbrain` CLI (`validate`, `observe`, `run`) |
| [`fixtures/scenarios`](fixtures/scenarios) & [`fixtures/authoring_trial`](fixtures/authoring_trial) | Six qualified micro-worlds (*The Locked Door*, *The Errant Record*, *The Witness*, *Old Mill Lock*, *Merchant's Stall*, *The Relay Tape*) and event traces |
| [`fixtures/reference_corpus_v1/rng_vectors.json`](fixtures/reference_corpus_v1/rng_vectors.json) | Frozen bit-exact SplitMix64 reference vectors from Python `2a358130` |

## Licence

The original software in the three Rust workspace crates is licensed under the [Mozilla Public License 2.0](LICENSE). See [LICENSING.md](LICENSING.md) for the precise scope, including separate adventure content, assets, branding and product rights. Publication of the engine source is not a Reader release or a compatibility freeze.

> Build something that gives other people the joy of building.
