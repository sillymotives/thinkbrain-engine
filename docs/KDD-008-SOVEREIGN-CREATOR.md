# KDD-08: The Sovereign Creator

**Date:** 14 December 2026  
**Status:** Owner-endorsed direction; detailed technical acceptance criteria proposed for crew review.  
**Scope:** ThinkBrain Studio, free Creator Workshop, CLI and optional MCP authoring interface.  
**Decision owner:** Duncan.  
**Review:** Gem (creator experience and fidelity), Umbral (integrity and boundaries), Kai (authoring/toolchain integration), Anti (implementation feasibility when available).

## Context

ThinkBrain is a declarative world-building system, not merely a branching-story editor. Its shared compiler and deterministic Core are capable of modelling entities, typed properties, relations, actions, predicates, effects, triggers, observations and endings. Optional authoring presets and the external text adapter provide conveniences above the Core. The existing Workshop authoring guide already describes offline compilation, diagnostics, text checking, interactive play and deterministic replay.

Studio must make this power usable by people who do not program, without constraining more ambitious creators to a narrower model. The same project must remain usable through the GUI, CLI and optional external AI-assisted authoring. The roadmap currently treats Studio as a later independent growth objective; adopting this design direction does not bring forward its implementation gate.

Related: [ADR-001](ADR-001-FOUNDING-DECISIONS.md), [ADR-002](ADR-002-WORLD-CORE-ARCHITECTURE.md), [ADR-003](ADR-003-RESOURCE-POLICY.md), [Workshop authoring guide](WORKSHOP-AUTHORING-GUIDE.md), [Creator checkpoints](CREATOR-CHECKPOINTS.md), [Roadmap](ROADMAP.md). Earlier KDDs established composable presets, explicit replacements, source fidelity, bounded history, deterministic parsing, measured resource changes and authored knowledge. This KDD extends those principles to creation interfaces; it does not revise them. KDD-07 (knowledge exploration) remains a candidate, not an accepted decision; see the [KDD index](#kdd-index).

## Decision

**Ease of creation must not come at the expense of freedom of creation.**

1. **Creator sovereignty.** The creator controls their editable source, authored assets and resulting portable worlds. Local creation, validation, playtesting and independently distributable export remain free and usable offline. No account, cloud service, AI provider, storefront approval, paid Reader or subscription is required to create or inspect a local project. Third-party asset rights and engine licence obligations still apply. No proprietary editor-only gameplay representation or forced publication.
2. **One Workshop, several doors.** Studio, CLI and optional MCP are peers over documented authoring operations, schemas, compiler, validation and deterministic playtesting. They may have different presentation layers but may not silently implement different gameplay semantics. Core remains unaware of GUI, files, networks, AI or store concerns. An optional assistant proposes edits; it is not an alternate runtime.
3. **Progressive complexity.** Guided creation, visual composition of arbitrary supported primitives and direct declarative editing are available within the same project. Presets and reusable components are conveniences, not a ceiling. Basic tools need not expose every detail at once. Advanced constructs may have a raw/document view before full visual editing exists. Never misrepresent an unsupported construct as fully visually editable. Navigation and dialogue graphs are optional views, not the authoritative model of every world.
4. **Lossless coexistence.** Studio must open and save supported-version projects authored outside Studio without silently removing, flattening, rewriting or deactivating valid constructs it cannot visually edit. It must preserve stable identifiers, meaningful ordering, authored text, explicit overrides/replacements, references and all unedited semantics. A direct authoring escape hatch remains available. An editor that cannot preserve a construct must refuse the affected write, or provide a clearly indicated read-only/raw workflow. No silently lossy import, opaque generated-only lock-in or automatic schema migration.
5. **Separation of concerns.** Editable declarative source and creator-owned assets are authoritative. Editor-only layout, panel settings, selection and other visual preferences cannot affect world behaviour, compiled gameplay identity or player-visible data. Derived artefacts, lowered Core, diagnostics and playtest state are not competing sources of truth. A portable play package and an editable source project have distinct purposes; packaging must not imply source recovery from compiled IR. Project file layout, package schema and metadata representation remain separate decisions.
6. **Cooperative editing, not silent overwrite.** Treat changes from external tools, humans and agents as first-class local project edits. The editor must distinguish its saved baseline, unsaved local work and external revisions; it must reload safely, preview or reconcile changes explicitly, and preserve recoverable versions where edits conflict. No mandatory Git, cloud collaboration or multi-user editing service. Collaboration is optional and must not undermine independent offline authoring.
7. **Engine authority.** Studio cannot bypass strict validation, resource profiles, reference integrity, rule order, observation boundaries or transactional execution. Visual warnings, preview and debugging may explain author-level state, but player preview must not inadvertently expose hidden author information. Failed compile or export leaves the last good build and source intact. A creator may keep invalid drafts for repair; these are not validated or publishable worlds.

## Proposed technical acceptance contract

These are observable requirements for a later prototype and independent author trial, not a commitment to a framework, data model, API or exact project format. An item that depends on a deferred capability (for example the optional external authoring client) applies when that capability is delivered; see [Delivery phasing](#delivery-phasing-and-v1-cutline).

### Round-trip and preservation

- Begin with a valid supported-version project written outside the GUI, containing raw primitives, composed presets, explicit replacements, scoped grammar, arbitrary valid ordering and at least one construct not yet represented by a visual editor. Include Unicode narrative and multiple files/assets.
- Open, inspect, and close without changes: source bytes and asset hashes remain unchanged. Opening is not an implicit save or formatting pass.
- Perform one supported visual edit: only the intended semantic change and explicitly reviewed dependent edits are permitted. Preserve untouched files byte for byte and all untouched authored substructures semantically; exact whitespace preservation of an intentionally edited file is not mandated. Never discard a valid advanced construct because a visual form lacks a field.
- Save and reopen in Studio, then independently compile, inspect and replay using the shared toolchain. No-op editing produces equivalent canonical Core, grammar, execution identity and deterministic transcripts for the same pinned toolchain/profile/seed. For intentional edits, test the expected delta and unaffected paths rather than assuming unchanged hashes.
- Edit an advanced construct using the direct authoring surface or an external tool, then reopen it in Studio. Validate and preserve it with an accurate visual support indicator.
- For an unknown schema version, malformed document, duplicate keys or unknown fields rejected by the current strict schema: retain the original bytes, clearly explain the problem, offer raw/read-only inspection or explicit repair where safe, and refuse validated build/export. Preservation is not permission to accept invalid or unsupported runtime input.

### Safe local collaboration and recovery

- Starting from one saved revision, have Studio make an unsaved change while an external editor changes the same project. Detect the changed baseline before overwriting it, including changes missed by a file watcher.
- Distinguish disjoint changes from overlapping changes; show a reviewable diff or conflict. Retain both variants if reconciliation is not safe. No last-writer-wins overwrite, silent field-level merge of order-sensitive rules, or unreviewed ID remapping.
- Test file replacement, rename, removal, external changes during save, and failed validation/permission/disk-full writes. Preserve the last known good source and recoverable local work. Use bounded, safe local write/recovery operations; do not claim multi-file atomicity or power-loss durability without evidence. Specific journal and transaction strategy belongs to a later KDD.
- Test explicitly confirmed source migration on a copy when migration becomes available; show incompatibility and affected identities. Never silently migrate existing player saves or overwrite the original source.

### Interface and product independence

- An independent novice creates a small original two-room world with a character, item, conditional interaction and ending, and playtests it without writing JSON or using AI.
- An experienced author extends that same world with an original non-spatial knowledge or rule-based mechanic using supported primitives, not a hardcoded genre template, and uses the CLI to validate and replay it. Require accessible non-graph alternatives to any graph-only operation; detailed accessibility targets belong to a later KDD.
- An optional external authoring client submits a proposed change to the same source project and obtains the same diagnostics and compilation result through the shared tools. Review and acceptance remain explicit. No implicit external disclosure of unpublished text/assets, telemetry, credentials or player data.
- With network access disabled and no account or paid product, demonstrate create, edit, validate, playtest, recover and portable export through the applicable shared toolchain. Packaging-related gates remain conditional on a qualified package contract.
- Public tests and examples must be original, synthetic and licence-compatible; keep commercial adventures and raw player records in their private repositories.

## Trade-offs and rejected alternatives

- **Closed Studio-only project format:** convenient for editor development, unacceptable as sole semantic authority because it locks creators out of direct authoring and independent tools.
- **Visual editor restricted to branching dialogue or room graphs:** useful as particular views, unacceptable as the universal data model; it excludes legitimate non-spatial and systemic worlds.
- **One visual representation for every construct on day one:** unnecessary and expensive. Full semantic preservation and direct/raw access take priority over comprehensive visual coverage.
- **Separate beginner and expert world formats or rules engines:** creates migration traps and divergent semantics. Prefer progressive disclosure in one project.
- **Automatic merge, migration or normalisation on load:** convenient but unsafe without a verified, lossless contract and explicit review.
- **Cloud-first or AI-required creation:** conflicts with offline sovereignty; optional integrations may add convenience, not a dependency.

## Delivery phasing and V1 cutline

This section is the single authoritative Studio cutline; the other Studio KDDs refer to it. KDD-09 to KDD-18 describe the complete design direction. Each detailed acceptance contract gates its capability **when that capability is delivered**, not the whole first Studio release. This is a proposed scope for design ratification, not implementation authorisation or a schedule.

Each phase needs separate owner authorisation. None brings forward the roadmap's M7 start gate ("concrete author or player requirement per capability"; Operation Open Door keeps its own gate), and none displaces M3 Stranger's Quill II or M4 Reader work. **Owner decision (14 December 2026):** S0 begins only after the M3 Stranger's Quill II and M4 Reader gates have closed.

- **S0 — Headless Workshop facade.** A Rust library interface over the existing shared toolchain, usable by the CLI, tests and a future GUI. It covers authoring lowering and validation, text resolution, playtest sessions, checkpoints and reports. It also includes minimal non-semantic project metadata (not frozen), mapping from diagnostics back to authored source, read-only resolve-only and supported author inspection. No GUI. S0 is a prerequisite for S1. Gate: headless no-op byte preservation, baseline-conflict detection and 64-bit precision tests through the facade.
- **S1 — Operation Sea Trials ([KDD-18](KDD-018-VESSEL.md)).** One bounded feasibility slice built on S0. Gate: owner framework ratification.
- **S2 — Studio V1.** The scope below. Gate: a Studio Stranger's Quill with independent novice and assistive-technology testers ([KDD-16](KDD-016-OPEN-WORKSHOP.md)).

**Known S0 interface gaps.** Reviewed against main `b568500`; none is assumed to exist:

- The CLI crate has no library target, and text resolution against an Observation without stepping is crate-internal. Reader #93 proposes extracting the interpreter but is unmerged. Both can be supplied outside Core.
- Core compile diagnostics carry JSON paths into the lowered Core document. Preset lowering records no provenance back to authored source. A source map belongs in the Workshop lowering layer, outside Core.
- Core exposes `step_with_diagnostics` (one code/detail diagnostic), `observe` and `inspect_debug` (full committed state). It does not report which rule matched or which guard failed. That explanation cannot be rebuilt outside Core without duplicating the rules engine, which these KDDs reject. **Owner decision (14 December 2026):** Studio V1 is built without a Core evaluation trace, and Core is not reopened unnecessarily. A narrowly scoped, read-only diagnostic interface may be introduced later, as a separately reviewed Core change, only when a demonstrated need exists. Its output stays in author tooling and out of the ordinary player experience.

**Studio V1 (S2) includes:**

- Accessible structured editing over the shared source, with source fidelity and a raw/read-only fallback ([KDD-16](KDD-016-OPEN-WORKSHOP.md)). Accessibility of essential operations is a V1 release requirement, not later polish.
- Focused relational views with non-graph equivalents ([KDD-09](KDD-009-CARTOGRAPHER.md)).
- Typed rule, condition and effect editing with visible order and transaction semantics ([KDD-10](KDD-010-ARCHITECT.md)).
- Prose, variants and media-cue authoring ([KDD-11](KDD-011-STORYTELLER.md)).
- Core vocabulary and grammar editing, and phrase testing ([KDD-12](KDD-012-LINGUIST.md)).
- Foundational offline automated testing ([KDD-13](KDD-013-PATHFINDER.md)): play, recorded-and-confirmed regression tests and bounded seeded exploration, also runnable headlessly. Not deferrable.
- Author diagnostics from available interfaces: refusal codes and author diagnostics, state changes, visibility and advertisement, resolve-only results, and source navigation where mapped.
- A minimal Lifeboat ([KDD-15](KDD-015-LIFEBOAT.md)): undo/redo, crash recovery, baseline conflict detection with no silent overwrite, named local copies, a complete portable local project, and manual whole-folder backup with verified restore.
- Reuse limited to copying starter templates and using existing named predicates, parameterised effect blocks and documented presets: the first and third operations distinguished in [KDD-14](KDD-014-SCRIBE.md) §1.

**Deferred to V2+ or M7:**

- KDD-14's general component format, importer, updater, dependency closure and library.
- KDD-15's revision branch history, three-way or structural merge, archive backup formats, and automatic, encrypted or synchronised backup.
- KDD-13's formal exhaustive proof, parallel search workers, and coverage instrumentation beyond available evidence.
- [KDD-17](KDD-017-OPEN-DOOR.md) Operation Open Door: MCP and delegation, under its unchanged M7 gate.
- macOS and mobile authoring ([KDD-18](KDD-018-VESSEL.md)).

## KDD index

| KDD | Where recorded | Status |
| --- | --- | --- |
| KDD-01–06 | The M3a.0 lowering design, [M3A-CLERKS-WORKSHOP.md](M3A-CLERKS-WORKSHOP.md), accepted with PR #13 (merge `b952b02`, noted in `AGENTS.md`). The design document does not label the six individually. | Accepted |
| KDD-07 | Knowledge-exploration proposal, recorded in the crew log and named in PR #13's merge message. No repository document. | Candidate, not approved |
| KDD-08 | This document | Proposed (#94) |
| KDD-09 | [The Cartographer](KDD-009-CARTOGRAPHER.md): spatial, relational and non-spatial views | Proposed (#95) |
| KDD-10 | [The Architect](KDD-010-ARCHITECT.md): visual rules, effects, reuse and ordering | Proposed (#96) |
| KDD-11 | [The Storyteller](KDD-011-STORYTELLER.md): narrative, dialogue, media and presentation | Proposed (#97) |
| KDD-12 | [The Linguist](KDD-012-LINGUIST.md): vocabulary and grammar authoring | Proposed (#98) |
| KDD-13 | [The Pathfinder](KDD-013-PATHFINDER.md): playtesting, diagnostics and exploration | Proposed (#99) |
| KDD-14 | [The Scribe](KDD-014-SCRIBE.md): reusable components | Proposed (#100) |
| KDD-15 | [The Lifeboat](KDD-015-LIFEBOAT.md): persistence, recovery and revisions | Proposed (#101) |
| KDD-16 | [The Open Workshop](KDD-016-OPEN-WORKSHOP.md): accessibility and novice workflow | Proposed (#102) |
| KDD-17 | [The Open Door](KDD-017-OPEN-DOOR.md): shared operations and optional MCP | Proposed (#103) |
| KDD-18 | [The Vessel](KDD-018-VESSEL.md): technology selection and Sea Trials | Proposed (#104) |

File names use three digits (`KDD-008`); titles and references use two (`KDD-08`). The files are not renamed.

Reviewers should identify any incompatibility with the current Workshop and distinguish a demonstrable shared authoring gap from a proposed Studio feature. In particular, investigate source-preserving edits across strict schemas and explicit replacement lowering, revision identity and atomic/recoverable persistence, and the boundary between source projects and play packages.

**Non-authorisation:** This KDD does not start Studio implementation, create a product repository, select a GUI stack, freeze an authoring/project/package format, promise a launch date, change engine budgets or authorise changes to Core, Reader, live adventures, or releases. The detailed technical acceptance contract remains open to independent review before ratification as an implementation specification. The owner-endorsed direction is the decision: creator freedom, offline sovereignty, and one shared Workshop.

