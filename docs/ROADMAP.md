# Operation Rusty Nails — Three-Phase Roadmap

## Status & Foundation

The **ADR-002 experimental world core** (`thinkbrain-core` + `thinkbrain-cli`) is merged. [Grand Consolidation #33](https://github.com/sillymotives/thinkbrain-rust/pull/33) merged at `166fc20e63e7571c2882d251fff2330cc72337afacc604778d721b57ddbdfd2a`; [Lean Shipwright #42](https://github.com/sillymotives/thinkbrain-rust/pull/42) followed at current main `0cb4ad73f68ec48f772fdef6b2f460b922e601599eeace8bb02278660723a8ac`. This creator integration branch is a draft, not a promotion.

ThinkBrain Rust is a clean, genre-agnostic next-generation interactive world runtime—not a line-by-line port of Python's `declarative-story-v2`. The accepted product and architectural baselines live in:
- [`ADR-001-FOUNDING-DECISIONS.md`](ADR-001-FOUNDING-DECISIONS.md) — product direction, intended MPL-2.0 open core, free creator toolchain, nominal £1 official player ("One Pound Feesh"), and clean compatibility boundary.
- [`ADR-002-WORLD-CORE-ARCHITECTURE.md`](ADR-002-WORLD-CORE-ARCHITECTURE.md) — opaque `CompiledWorld`, schema-declared `Kinds`/`Properties`/`Relations`, single-transaction execution, pure read-only `observe()`, and invariant-validated snapshots.

> **This roadmap is a gated engineering sequence, not a release schedule.** Experimental development formats, APIs and numeric ceilings may change or be retired on evidence; no public compatibility commitment exists. Keep safety and deterministic transactional invariants. M4 establishes candidate contracts; final public v1 freeze follows returning-world and capacity validation with explicit launch approval.

---

## Ecosystem Boundaries (Locked Early)

| Layer | Owns | Must Never Own |
| --- | --- | --- |
| **Open Engine Core (`thinkbrain-core`, intended MPL-2.0)** | Compiler, opaque `CompiledWorld`, `Session::step` / `step_with_diagnostics`, pure `Session::observe`, SplitMix64 RNG, lossless snapshots, declarative `MediaCue` outputs, strict execution/observation/snapshot budgets | Filesystem, network, clocks, GUI, audio playback, key custody, DRM, or storefront hooks |
| **Free Creator Toolchain (`thinkbrain-cli`, public docs/schemas, lowering presets, `thinkbrain-text`, open `.tbp` packer/verifier)** | Offline validation, observation, readable transcripts, interactive `play`, regression replay, and creator-owned `.tbp` packaging | Accounts, store approvals, paid player gates, or mandatory AI providers |
| **Official Reader (nominal £1 store app, complete Secret bundled at launch)** | Accessible offline UI, media rendering, local library, embedded Bookshop, free independent `.tbp` imports, device saves + portable save export/import | Private backdoors bypassing the public core ABI |
| **Downloadable Catalogue & Optional Storefront** | Minimal signed static free catalogue first (M4); first-party purchases at commercial launch; optional third-party commerce & payouts later (M6) | Coupling into `thinkbrain-core` or the `.tbp` format; locking creators out of external distribution |

---

Repository boundaries: keep engine/free tools in `thinkbrain-rust`; establish separate Reader and Studio product repositories when their work is authorized, with suitable reuse of Android prototype work. Bookshop is embedded in Reader; future backend infrastructure remains separate. See the [3 December ADR-001 addendum](ADR-001-FOUNDING-DECISIONS.md#3-december-2026--reader-bookshop-and-product-boundaries). No new repositories in M0.

## Phase I — First Usable Product (Internal Qualification)

### M0 — The Consolidation *(Merged, PR #6)*
- Merge qualified Stage 2 PR #5 (`c4403ce` -> `main` `e59c42a`) and verify post-merge `main` CI green.
- Reconcile `README.md`, `ROADMAP.md`, `AGENTS.md`, `ADR-002`, and `WORLD-CORE-AUTHORING-GUIDE.md` so a competent stranger can understand and maintain the repository without prior conversation logs.
- Resolve all documentation ambiguities surfaced by the *Mini Stranger's Quill* trial and add a minimal runnable example to the authoring guide.
- Close historical PRs #3 and #4 as **superseded** while preserving their branches, exact commits, and qualification evidence intact.
- **Exit gate:** `main` CI green; zero stale v2/R1a contradictions; M0 docs PR reviewed and exact-head CI green.

### M1 — Minimal Core v0.3, Stress Probes & CLI Ergonomics *(Merged, PRs #7–9)*

- **M1a — Core v0.3 Primitives & Lossless Signed `i64`:**
  - Add only proven domain-general primitives: `prop_cmp_prop`, `adjust_int_by_prop` (`add` | `sub`), bounded `rel_has_any` (relation occupancy), parameter **candidate scopes** (structural scalability for `observe()` without inflating `max_candidates_per_action`), optional diegetic bound-refusal text, and lossless signed `i64` external DTO handling (`DecimalI64`) before WASM/JS integration.
  - **Commerce invariants to enforce & prove:** Atomic balance conservation across multi-entity transfers (buyer spend + merchant credit + authoritative `many_to_one` containment move inside one transaction), nonnegative prices, distinct buyer/seller, correct ownership, declared `min`–`max` bounds using checked `i128` arithmetic, full atomic rollback on underflow or overflow, zero hardcoded prices and zero duplicated state. Purchases must reject insufficient funds or recipient overflow rather than clamp balances and grant an item; these are authored invariants, not a specialist subsystem.
  - **Exit gate:** All 4 existing worlds + new negative/budget/closure/`DecimalI64`/commerce-invariant tests pass CI; zero specialist subsystems added.

- **M1b — Transactional `MediaCue` + *Secret* & *Energy* 1-Page Probes:**
  - Add validated, declarative `MediaCue { asset_id, channel, alt_text }` output records emitted alongside narrative (discarded cleanly on transaction rollback, zero host I/O in core, mandatory accessible text alternative).
  - Author and qualify two 1-page stress scenarios:
    1. ***Merchant's Stall*** (*Secret*-style dynamic pricing, atomic balance transfer, and scoped combo fallback without affordance explosion).
    2. ***The Relay Tape*** (*Energy*-style transactional audio cue emission/rollback, occupancy check, and dialogue echo).
  - **Exit gate:** All 6 micro-scenarios pass CI including cue rollback, candidate-scope bounds, and snapshot closure.

- **M1c — Creator CLI Ergonomics:**
  - Render all View sections (`text`, `entity_list`, `property_list`) in human-readable `thinkbrain observe`.
  - Print clean step-by-step transcripts in human-readable `thinkbrain run` (no Rust `Debug` leaks).
  - Add interactive `thinkbrain play <world.json>` selecting numbered affordances.
  - **Exit gate:** Automated CLI smoke tests green; an author can validate, observe, and playtest worlds comfortably from the terminal.

### M2 — Thin Android & Browser WASM Platform Qualification *(Merged, PRs #10–11)*
- **M2a — Sea Trials:** Internal cross-target replay probe, measured browser WASM transfer/startup/offline in-memory execution and Android shared-library builds/ELF alignment. See [M2a qualification](M2A-QUALIFICATION.md). Hold at its own review gate.
- **M2b — Landfall:** Thin Android host binding, real APK measurements, actual host execution and device qualification; browser offline asset lifecycle. See [M2b qualification](M2B-QUALIFICATION.md). M2 closed via [PR #11](https://github.com/sillymotives/thinkbrain-rust/pull/11), with both physical ARM64 evidence and owner approval, and all post-merge workflows green.
- Run immediately after M1—**before** substantial *Errata* conversion—to surface cross-platform ABI, packaging, and size constraints early.
- Compile `thinkbrain-core` for Android (`arm64-v8a`, `armeabi-v7a`, `x86_64`, verifying 16 KiB ELF page alignment and thin UniFFI/JNI bindings) and browser WASM (verifying lossless `DecimalU64` and `DecimalI64` across JavaScript).
- Execute the M1 micro-scenarios offline in both host environments.
- **Exit gate:** Measured real Android native library / compressed APK sizes, 16 KiB alignment check, and real browser WASM transfer/startup/offline measurements recorded (no estimates).
- **Recorded M2/M3 follow-ups (deferred from M1b):** Align `DecimalU64` snapshot restore parsing with `DecimalI64` canonical strictness (rejecting leading zeros) before v1.0 freeze; use separate Rust save storage namespaces on Android/web hosts so prototype saves remain untouched without migration code; evaluate parameter-independent guard hoisting in `observe()` where justified by larger worlds.

### M3 — Authoring Lowering Presets, External Text Adapter & Full *The Errata Clerk*
- **Current milestone:** M3a.0 design (#13), M3a.1 spatial foundations (#14) and the Grand Consolidation (#33) baseline are merged. Relation integrity and discovery/text pilots are included in the consolidated baseline. The [Clerk's Workshop](M3A-CLERKS-WORKSHOP.md) defines the remaining slices.
- **Active creator integration:** #40 source-derived Errata (124 checkpoints), #44 grammar and #45 checkpoints, plus #43 radio settling, are combined in this draft ([evidence](M3-CREATOR-INTEGRATION.md)). The compact Errata sidecar factors 779 routes into nine patterns with 218 noun bindings; 223 exact routes remain. M3a.2 reusable record/deduction and M3a.3 dialogue lowering are not yet implemented; complete supplemental parity and independent Quill trial before M3 closure. #52 Deep Horizon is a separate candidate, not a prerequisite to M3 or a merged Reader tier.
- Build composable, optional **compile-time lowering presets above the core** (`spatial`, `records`, `dialogue`), inspectable via `thinkbrain compile --emit-core` so authors can mix, override, or bypass presets without adding runtime subsystems.
- Build the optional external natural-language text adapter (`thinkbrain-text`, strictly outside `thinkbrain-core`), resolving player text against compiled aliases and visible/scoped entities into typed `Event::PlayerAction` with explicit ambiguity clarification.
- Convert full 12-room / 5-record / 4-ending *The Errata Clerk* (preserving all intentional gameplay, writing, and endings) and verify parity against frozen Python reference `2a358130`.
- Conduct **Stranger's Quill #2**: an independent human/agent author builds and playtests a multi-scene world using only public docs, presets, and CLI tools.
- **Exit gate:** All 4 *Errata* endings, intentional failure/repeat paths, and snapshot round-trips pass CI; Stranger's Quill #2 completes with documented, acceptable friction.

### M4 — Candidate `.tbp` Contract, Reader Qualification, Free Catalogue & Licence Readiness
- Specify the candidate data-only **`.tbp` v1** package format: manifest, canonical compiled **Core IR** (for long-term playability independent of evolving authoring presets), bounded media assets, and creator-owned signing.
- **Enduring publisher identity & key lifecycle invariants (no central registry):**
  - Separate each creator's **enduring Publisher ID** (derived from an offline Root/Recovery Key genesis document) from their rotatable day-to-day **Release Signing Key**.
  - Embed a compact, monotonically versioned, root-signed `publisher-identity.json` inside `.tbp` packages so offline players can verify `Publisher ID -> active Signing Key -> Package Digest`, handle **key rotation and revocation** of compromised signing keys, and support reviewed **recovery or ownership transfer** without requiring central infrastructure. Offline verification authenticates the supplied chain, not the absence of newer revocations; define freshness/rollback limits and a separate recovery strategy for loss of the root key before claiming recovery.
  - Use reviewed cryptography only (`ed25519-dalek`, `sha2`). Unsigned local/workshop packages remain runnable with explicit UI badging; a valid signature **never** bypasses strict bounded parsing or compiler validation.
- Specify portable save export/import (namespaced by `(world_id, edition)`, bound to `world_digest`, strictly separate from device-local key custody).
- Wire the accessible official Reader (Android and/or Web) strictly through the public Core ABI—dogfooding `observe()`, `step()`, portable save export, independent `.tbp` sideloading, and a **minimal signed static catalogue** of free worlds (open format supporting community-hosted feeds).
- Complete MPL-2.0 licence/rights and dependency/SBOM review, reproducible builds and candidate Core IR & `.tbp` contracts. Fulfil licence obligations before any distribution; defer final public format freeze until returning-world and launch qualification.
- **Exit gate:** Adversarial `.tbp` & key-rotation tests green; real-device accessibility & offline QA green; mobile device-specific initial download <50 MB target (strict ceiling <100 MB); internally qualified Reader/package/toolchain with *Errata*. No paid public launch at M4.

---

### Cross-cutting capacity and Reader compatibility gates (owner direction, 6 December 2026)

**Product requirement:** large-world support and device-aware compatibility are prerequisites for final public Core IR / package format freeze and Reader launch, not Phase III enhancements. Exact numeric targets and package fields remain open pending evidence and review. M4 may explore candidate contracts and qualify smaller worlds before these gates close; it must not imply universal device or world compatibility.

- **Lean Shipwright and Deep Horizon:** #42 parser memory improvements are merged; #52 combines Open Horizon admission, sparse persistence, parser cleanup and radio settling in an experimental draft. Exact-head Rust, M2a and Landfall passed at `6acb81e5f080`; its generated 15,000-concept host test passed. These results are not workload-specific browser/Android or 3 GB-device capacity evidence. Clean Slate review may recommend retiring redundant development paths; no default or public schema change authorized here.
- **Capacity qualification:** demonstrate substantial complete narrative and non-game knowledge worlds, not just padded JSON or isolated micro-probes. Exercise prose, entities, relations, rules, views, vocabulary, compile/load, observe, step, save/restore and replay. Document actual sizes, peak/retained memory, latency, storage and rejection behavior. Determine practical structural and admission ceilings from real product requirements and measured devices; consider alternate representation or multi-unit worlds only if evidence warrants.
- **Retiring development ceilings:** treat early structural limits (256 entities, 32 properties per kind, 64 actions/blocks, and other admission counts) as provisional development guards, not format maxima. Start isolated cap-by-cap qualification using explicit `AdmissionLimits` overrides in a harness, not unbounded input or a global default increase. Bracket each limit with real narrative and Athenaeum knowledge workloads, valid-at-limit and hostile over-limit tests, measure parse/compile, retained/session memory, CPU and diagnostics, and prove identical semantics when only admission changes. The current 32 Player-property cap is already reached in Last Orders; Athenaeum Stage 2 recorded a dense-snapshot closure wall near 560 characters with 400-byte immutable history and a 2 MiB snapshot budget, and a separate scoped observation accounting wall near 2,000 concepts. Read [Athenaeum Stage 2](athenaeum/ATHENAEUM-STAGE2.md) and GEM-013 before designing a candidate tier. Co-design structural expansion with sparse snapshot closure and work-based observation accounting as separately reviewed, outcome/profile-sensitive experiments. Do not silently raise persistence or execution limits, conflate sparse in-memory state with a sparse save format, or freeze a new identity before parity and portable restore evidence. Numeric tier limits, snapshot contract and migration/compatibility decisions require owner review.
- **Device tiers:** qualify the Reader and declared minimum-tier worlds on representative 3 GB Android 8+ hardware (or explicitly labeled constrained emulation, not physical proof). Pixel arm64 and real browser WASM provide separate evidence. Larger worlds may target higher-capability hosts; minimum-device support is not a universal world ceiling. Measure additional allocator peak, host memory, WASM page retention and rejection costs; do not infer safety solely from total device RAM. The existing 256 KiB/20k conservative and 10 MiB/700k experimental Workshop profiles are not final Reader capacity decisions.
- **Package preflight and capability negotiation (design, not schema):** validate mandatory execution/profile/format capabilities, declared resources, package integrity and independently enforced host admission before loading. Distinguish hard incompatibility from safe-but-suboptimal performance and unknown/unqualified estimates. Author metadata is untrusted; neither a signature nor user consent overrides hard limits. Enforce archive/expanded-size/entry/path and decoder bounds. No world code, network, store or device probing in Core.
- **Player-facing compatibility (GEM-013 design direction):** separate binary Safety Admission (`Admitted` or hard `Unsupported`, with no override) from Experience Advisory, evaluated only for admitted worlds (`Supported`, `Supported with limitations`, or `Supported; experience unverified`). Unavailable telemetry must not convert performance uncertainty into a safety bypass; absence of evidence needed to enforce a hard gate is a refusal. Accessible reasons and options must distinguish the two axes. Presentation-only accommodations (including required accessible text alternatives for unavailable optional media) are permitted; never silently alter outcome-affecting budgets, narrative/puzzle logic, save identity or hidden-state boundaries. Recheck transient resources; serialize loads and cleanly release old worlds/failed loads. Evaluate WASM instance teardown on unload/switch; no host probing inside Core.
- **Compositional text adapter:** qualify bounded verb/target resolution, aliases and ambiguity against visible entities with typed events and Core eligibility. Measure route counts and actual authoring friction before selecting syntax; no hidden-target existence oracle, implicit actions or mandatory AI. Keep this above Core in a shared, bounded observation-only text adapter; negotiate optional affordance-only fallback versus required adapter support at the package boundary.
- **Parallel tracks:** Umbral and Gem's Clean Slate/Core review, Last Orders creator-side Workshop porting with current primitives (no Reader qualification claim), and independent M3 creator qualification. Errata remains the first complete internal qualification title. Keep each implementation and promotion separately gated; do not make capacity optimization a prerequisite for finishing the creator toolchain.

**Public freeze / launch evidence required:** representative large narrative and knowledge packages successfully load, play, save/restore and replay within their declared supported host tiers; qualified minimum-tier and higher-tier capacity envelopes; deterministic cross-platform results for the same pinned execution profile; adversarial package/compile/refusal tests; accessible preflight warnings and safe refusal/degradation tests; independent author demonstration of compositional interaction. Record explicit owner approval of the measured targets and contract before freezing. These gates supplement, not replace, all existing M3/M4/M5, licensing, offline, accessibility, commercial and release gates.

---

## Phase II — Full Recovery of Previous Stack

Phase I delivers the internally qualified product; Phase II recovers our full pre-Rust catalogue and qualifies the commercial Reader. Preserve historical Python editions as evidence, not as permanently supported parallel products. Reuse existing game repositories and evolve `thinkbrain-android` into Reader where practical. See ADR-001's pre-release cutover policy.

### M5a — Deterministic `ProfileContext` & *The Secret That Wasn't*
- **Exploratory work only:** Second Pint and Last Orders pilots, source interaction inventory, and shared-rule dance/thirst fixtures exist on separate branches. See Grand Consolidation. Full production parity, profile context and host integration remain pending.
- Introduce explicit, deterministic `ProfileContext` passed at session creation (`Session::new(world, seed, profile_context)`), serialized verbatim in snapshots and replay logs, and validated on restore—**zero implicit external host reads** during `step()` or `observe()`.
- **`ProfileEvent` idempotency & replay-safety invariants:** Transactional profile outputs (e.g., achievement unlocks, cross-run memory flags) are applied by the host only on commit and must be **idempotent and replay-safe** across save restores, crash recovery, or repeated portable save imports (preferring set-union / monotonic latches / deterministic `(world_id, event_key)` deduplication over non-idempotent raw counters).
- Convert *The Secret That Wasn't* cleanly (commerce, dense playful interactions, cross-run memory) while preserving its original Python edition.
- **Exit gate:** *Secret* parity walkthroughs, scoped interaction budgets, and deterministic cross-run replay/idempotency tests pass CI.

### M5b — Audio Host Integration & *Energy Never Dies… But You Can*
- Connect host audio playback to validated `MediaCue` outputs (respecting asset budgets, offline storage, and accessible text transcripts).
- Convert *Energy Never Dies… But You Can* cleanly while preserving its original Python edition; retire redundant CPython/Chaquopy dependencies and host code after verified Rust cutover. Retain final Python tags, build instructions, provenance and original save data; do not commit to experimental-save migration. No ongoing Python maintenance after replacement.
- **Exit gate:** *Energy* parity walkthroughs, audio cue & accessibility verification, and real-device offline QA pass.

---

### Commercial Reader launch gate (first-party distribution only)

- Distinct from M4 internal readiness and M6 third-party commerce. Reader costs a nominal GBP 1 and includes complete qualified *Secret*. *Errata* and *Energy* are intended separate GBP 1 one-time purchases. Aim for all three; any staggered release requires owner approval.
- Embed Bookshop in Reader. Retain free compatible imports and optional independent catalogues. Use supported platform billing for first-party purchases where applicable; accept ordinary platform commissions. Qualify purchase restoration, refund/revocation handling, safe downloads/updates, offline play and accessible library/purchase UX. No creator payout or custom payment infrastructure required.
- Finalize public Core IR, package, snapshot and host contracts after representative full-world compatibility validation. Preserve original editions and saves. Complete actual licensing/rights review, store policy and pricing verification, release signing and real-device QA.
- **Exit gate:** M4 and M5a green; M5b green for Energy availability; cross-cutting capacity and Reader compatibility gates above satisfied; first-party purchase/restore and public contract qualification green; explicit owner release approval. A successful internal build is not permission to publish.

---

## Phase III — Integrated Storefront & Ecosystem Growth *(Retained Objectives, Gated on Demand)*

### M6 — Integrated Commercial Storefront & Creator Payouts
- Extend Reader's qualified catalogue and first-party purchase experience into an optional integrated storefront supporting both free and commercial third-party adventures.
- Preserve creator ownership, independent external distribution (e.g., creator websites / itch.io), offline play, and DRM-free save export; keep entitlement verification strictly at the store/installation boundary, never inside the MPL-2.0 core.
- **Gate to start:** Demonstrated demand from active players and independent creators after Phase I/II.

### M7 — Ecosystem Expansion
- Graphical **ThinkBrain Studio** authoring environment.
- **Operation Open Door — optional Model Context Protocol (MCP) connector for world creation, exploration and playtesting.** A free, deterministic tool interface outside Core, usable with a creator's choice of compatible AI assistant. The connector supplies tools, not a model or inference service. See the gated objective below.
- iOS native player (subject to Apple build/signing infrastructure and real-device verification).
- Explicit, host-supplied, replayable real-time events (a future `Event::HostTick`; no such variant implemented yet).
- Reviewed, versioned cross-adventure chapter-context / sequel mechanics.
- **Gate to start:** Concrete author or player requirement per capability.

#### M7 — Operation Open Door (future objective, independently gated)

- **Purpose:** let people create, revise, validate, playtest and export their own complete worlds through a compatible AI assistant, as well as explore existing worlds. World creation is a first-class capability, not merely a gameplay connector.
- **One workshop, several doors:** CLI, Studio and MCP use the same documented authoring operations, schemas, compiler, validation and packaging tools. No AI-specific world format, duplicate rules engine, mandatory account, subscription, storefront or AI provider. Basic creation, validation and local playtesting remain free; creator-owned source and independently distributable `.tbp` exports remain available without AI.
- **Deliberately dumb:** the MCP adapter is an optional, model-agnostic tool provider outside `thinkbrain-core`. External assistants may propose narrative and mechanics; deterministic Core alone resolves typed events and consequences. No model calls, generated code execution, network access or hidden external dependencies inside worlds or Core. A completed world must play offline without MCP or an AI assistant.
- **Candidate tool surface (not a frozen API):** discover/open a creator workspace; inspect schemas and diagnostics; create worlds and edit entities, relationships, actions, conditions, narrative and resources; apply bounded revision-checked edits with review/undo; compile and validate; start isolated test sessions, observe, step, save and replay; export a validated unsigned package for creator-controlled distribution. Prefer structured edits over arbitrary shell or filesystem access.
- **Authority and isolation:** distinguish player-visible tools from author/debug tools. Scope access to authorised workspaces and sessions; enforce least privilege, bounded inputs/outputs and resource budgets, atomic edits, stale-revision rejection, session isolation and visibility rules. Treat world content and assistant proposals as untrusted data. Signing, publishing, purchases and destructive changes require separate explicit creator authorisation; never expose signing keys or bypass package validation. Any network-facing host requires separately reviewed authentication and access controls; Core remains I/O-free.
- **Untrusted-world prompt-injection boundary (GEM-005):** narrative, observations, media `alt_text` and any other content returned by a world are untrusted data, never tool instructions or authority. By default isolate exploration/playtest sessions for untrusted worlds from creator workspace write tools, signing, publishing and other privileged actions. Any deliberate transition into an authorised editing context must be user-directed and scoped; world output cannot grant permissions, select a write target or initiate that transition. Review tool exposure and negative tests with each supported assistant/client, rather than relying on prompt wording alone. Include indirect prompt-injection attempts in the M7 isolation exit gate.
- **Design note:** shared authoring interfaces should remain suitable for future CLI, Studio and MCP clients. This is not permission to implement a connector or redesign current milestones early.
- **Gate to start:** owner approval and a concrete independent-creator need; qualified shared authoring/validation and package export contracts. Review protocol, transport, security and licensing choices at that time. Not a dependency of M3, M4, the commercial Reader launch or M6.
- **Exit gate:** an independent creator using an external compatible assistant builds a new world, revises it after validation feedback, playtests it and exports a playable package without repository access or custom runtime code. The same source and package are usable through the ordinary creator toolchain and offline Reader; deterministic replay agrees with the equivalent CLI workflow. Negative tests demonstrate isolation, permission enforcement, stale edits, bounded rejection, no hidden-state leakage, and no unauthorised signing or publication. Record actual client interoperability and authoring friction before considering wider distribution.

---

## Preserved Historical Record (R0, R1a, Stage 1 & Stage 2)

Superseded experiments and draft branches are preserved intentionally as auditable engineering evidence—**never deleted or rewritten as failures**:

| Milestone | Reference / Branch | Exact Commit | CI / Verification Evidence | Disposition |
| --- | --- | --- | --- | --- |
| **R0 — Python Reference Oracle (`ENGINE-005`)** | `sillymotives/think-brain-engine` (`main`) | `2a3581306b2c4bad1125395189d96da60248e233` | [CI #46963065645](https://github.com/sillymotives/think-brain-engine/actions/runs/46963065645) (Python 3.11 & 3.13 green) | **Frozen reference oracle** (Errata parity & SplitMix64 corpus) |
| **R1a — The First Nail (`RUST-002`)** | `feat/rust-002-first-nail` ([PR #3](https://github.com/sillymotives/thinkbrain-rust/pull/3)) | `8f89539e1543b456c75623f8af6321ae58c32b598e03df1b80ceddf7ed6d2e74` | [PR CI #46981583071](https://github.com/sillymotives/thinkbrain-rust/actions/runs/46981583071), [Push CI #46981568273](https://github.com/sillymotives/thinkbrain-rust/actions/runs/46981568273); 20/20 narrow Python-vs-Rust differential parity; `545.3 KiB` raw / `263.1 KiB` gzip-9 | **Superseded experimental evidence** (branch preserved; proved Rust toolchain, SHA-256 CI, SplitMix64, strict JSON, footprint; revealed v2 architectural limits) |
| **Stage 1 — ADR-002 Architecture** | `docs/adr-002-world-core` ([PR #4](https://github.com/sillymotives/thinkbrain-rust/pull/4)) | `048bc2a676eadc85c2a56c06feeaf2e1b0a17b348174bcdd7c71ccae07e7e8e2` | All 3 illustrative JSON scenarios verified valid | **Superseded — merged via PR #5** (branch preserved) |
| **Stage 2 — The First World & Qualification** | `feat/stage2-first-world` ([PR #5](https://github.com/sillymotives/thinkbrain-rust/pull/5)) -> `main` | PR HEAD `c4403ce7338f7545250ece5398dc0e200e42e938e22ca056723b4e8c8461ab7c`, Merge `e59c42aee0eaace1fca17f323f84ef5ce157f5f6a12e9980c1a123e39ad9e0ca` | [PR CI #47127627431](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47127627431), [Post-merge `main` CI #47131120320](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47131120320); 23/23 tests green across 4 worlds; `600.0 KiB` raw / `284.0 KiB` gzip-9 | **Merged foundation on `main`** |
