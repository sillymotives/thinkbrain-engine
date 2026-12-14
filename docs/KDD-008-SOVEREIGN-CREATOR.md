# KDD-08: The Sovereign Creator

**Date:** 14 December 2026  
**Status:** Owner-endorsed direction; detailed technical acceptance criteria proposed for crew review.  
**Scope:** ThinkBrain Studio, free Creator Workshop, CLI and optional MCP authoring interface.  
**Decision owner:** Duncan.  
**Review:** Gem (creator experience and fidelity), Umbral (integrity and boundaries), Kai (authoring/toolchain integration), Anti (implementation feasibility when available).

## Context

ThinkBrain is a declarative world-building system, not merely a branching-story editor. Its shared compiler and deterministic Core are capable of modelling entities, typed properties, relations, actions, predicates, effects, triggers, observations and endings. Optional authoring presets and the external text adapter provide conveniences above the Core. The existing Workshop authoring guide already describes offline compilation, diagnostics, text checking, interactive play and deterministic replay.

Studio must make this power usable by people who do not program, without constraining more ambitious creators to a narrower model. The same project must remain usable through the GUI, CLI and optional external AI-assisted authoring. The roadmap currently treats Studio as a later independent growth objective; adopting this design direction does not bring forward its implementation gate.

Related: [ADR-001](ADR-001-FOUNDING-DECISIONS.md), [ADR-002](ADR-002-WORLD-CORE-ARCHITECTURE.md), [ADR-003](ADR-003-RESOURCE-POLICY.md), [Workshop authoring guide](WORKSHOP-AUTHORING-GUIDE.md), [Creator checkpoints](CREATOR-CHECKPOINTS.md), [Roadmap](ROADMAP.md). Earlier KDDs established composable presets, explicit replacements, source fidelity, bounded history, deterministic parsing, measured resource changes and authored knowledge. This KDD extends those principles to creation interfaces; it does not revise them.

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

These are observable requirements for a later prototype and independent author trial, not a commitment to a framework, data model, API or exact project format.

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

## Deferred decisions / next discussions

KDD numbers below are proposed sequence, not pre-approved implementation requirements:
- KDD-09 The Cartographer: spatial, relational and non-spatial visualisation.
- KDD-10 The Architect: visual conditions, rules, effects, reusable logic and ordering.
- KDD-11 The Storyteller: narrative, dialogue, characters, media and presentation.
- KDD-12 The Linguist: visual command/grammar authoring.
- KDD-13 The Pathfinder: playtesting, diagnostics, debugging and reachability.
- KDD-14 The Scribe: reusable components, templates and presets.
- KDD-15 The Lifeboat: source project persistence, undo, recovery, revisions and conflicts.
- KDD-16 The Open Workshop: accessibility, novice workflow and progressive disclosure.
- KDD-17 The Open Door: shared authoring operations and optional AI/MCP collaboration.
- KDD-18 The Vessel: GUI technology, supported platforms, packaging/distribution.

Reviewers should identify any incompatibility with the current Workshop and distinguish a demonstrable shared authoring gap from a proposed Studio feature. In particular, investigate source-preserving edits across strict schemas and explicit replacement lowering, revision identity and atomic/recoverable persistence, and the boundary between source projects and play packages.

**Non-authorisation:** This KDD does not start Studio implementation, create a product repository, select a GUI stack, freeze an authoring/project/package format, promise a launch date, change engine budgets or authorise changes to Core, Reader, live adventures, or releases. The detailed technical acceptance contract remains open to independent review before ratification as an implementation specification. The owner-endorsed direction is the decision: creator freedom, offline sovereignty, and one shared Workshop.

