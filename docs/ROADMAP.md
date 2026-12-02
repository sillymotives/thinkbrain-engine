# Operation Rusty Nails

## Status

R1a experimental prototype authorized on 2 December 2026: [The First Nail](https://github.com/sillymotives/thinkbrain-rust/issues/2). At the owner's request, all five ENGINE-005 PRs were merged first. Pin integrated Python reference `2a3581306b2c4bad1125395189d96da60248e233` (complete tree verified identical to CI-green candidate `3e60ec31d340836195137a22f31b0a10ab59e741`). Confirm [post-merge CI](https://github.com/sillymotives/think-brain-engine/actions/runs/46963065645) before coding. Record remaining parity and downstream evidence limitations; do not equate source integration with full release qualification. No R1b, R2, full port or production cutover is approved. The roadmap is not a release schedule.

The reason for Rust is portable, resource-frugal, independently distributable interactive storytelling. We have not established a CPU performance problem or measured Rust's eventual advantage. This is a clean next-generation runtime, not a line-by-line Python translation.

The accepted [founding decisions](ADR-001-FOUNDING-DECISIONS.md) define the product direction, including MPL-2.0 for the intended core, free creator tools, the nominal paid official player and the clean compatibility boundary.

## R0 — Finish learning from Python

**Current dependency:** [ENGINE-005 / The Author's Workshop](https://github.com/sillymotives/think-brain-engine/issues/41).

- Complete specialist review of [Looking Glass](https://github.com/sillymotives/think-brain-engine/pull/48), [Living Records](https://github.com/sillymotives/think-brain-engine/pull/49), [Deductionist](https://github.com/sillymotives/think-brain-engine/pull/50) and [Living Prose](https://github.com/sillymotives/think-brain-engine/pull/51).
- Qualify full data-only Errata, including all twelve rooms, five records, four endings and intentional failure/repeat paths. Preserve the original Python edition.
- Produce a portable, versioned corpus of synthetic content, command traces, expected structured outputs, observations, state/RNG transitions, rejections and rollback, parser/Unicode cases, bounded malformed inputs and representative save behaviour.
- Record exact reference commits, fixture provenance, generator commands, execution instructions and intentional semantic changes. Do not use production saves, real signing keys, player logs or personal data as fixtures.
- Establish the controlled Python feature freeze and retained-release policy. Keep maintenance/security work possible. Resolve whether any unresolved behaviour is a requirement, defect or implementation detail.
- Obtain owner review and approve a scoped R1 mission.

**Exit:** reviewed reference commit and Errata edition, independently runnable corpus, documented known limitations, explicit owner approval. A green set of specialist tests alone does not satisfy this gate. The stack is integrated; do not mark full R0 qualification complete until remaining reference evidence and downstream checks have been reviewed or explicitly dispositioned. Preserve the integrated baseline for R1a; do not delay the bounded experiment on unrelated legacy host work.

## R1 — A bounded experimental core

On an isolated branch, implement one small, unrelated declarative adventure using a narrow but representative slice: content validation, typed state, movement, item/flag interaction, one guarded transaction, deterministic randomness, pure observation and a basic command-line adapter.

Design the semantic contract independently of Python classes. Define ordering, numeric bounds, UTF-8/Unicode normalization and case folding, parser ambiguity, time/turn semantics, deterministic RNG and error categories precisely. A host supplies external inputs such as seed and storage; content cannot exercise arbitrary host capabilities.

Run the portable fixture subset against both implementations and record every discrepancy. Exercise malformed inputs, resource bounds, transaction rejection, repeated commands and observations. Avoid a full migration or GUI.

Compare Rust against the reference for:
- CLI distribution and setup requirements.
- Optimized native core size, including required bindings and dependencies.
- Real Android device-specific compressed download size and installed size, using comparable content and builds.
- Browser/WASM transferred bytes, startup and usable offline behaviour.
- Peak memory, command latency and integration/build complexity.

Record hardware, toolchains, versions, build flags, sample sizes and raw results. Do not present estimates as measurements. Do not remove Chaquopy or change existing Android production pins in this experiment.

**Exit:** reproducible prototype, conformance results, measurements and a recommendation. The owner decides go/no-go, or requests a constrained follow-up. A language preference is not sufficient evidence.

## R2 — Portable semantic foundation

Only after R1 approval, settle the first versioned Rust contracts and progressively implement the capabilities needed by Errata.

Proposed logical boundaries (crate names and workspace structure are provisional):
- Core models, validation/compiler, bounded execution and pure observations.
- Serialization and persistence contracts.
- Package verification, trust and activation.
- Command-line creator tools and conformance runner.
- Thin platform adapters/bindings.

Do not introduce one crate per concept without a concrete need. Core should be host-independent. Keep filesystem, network, clocks, device keys, UI and platform lifecycle behind explicit interfaces. Native/mobile/desktop/WASM build strategy must follow demonstrated platform constraints. Keep the interface small, structured and versionable.

Use independent version concepts for engine, adventure schema, capabilities, package format, save format and host API. SemVer is the preferred candidate for the new engine, not an instruction to silently reinterpret historical Python versions. Published schemas and semantic rules must be normative; generated documentation alone is not a complete specification.

The new generation may have a clean save and package compatibility boundary. Define and test it explicitly. Separate storage and installation identities from old prototypes. Never delete or overwrite older protected data. No requirement to reproduce historical HMAC bytes or Python-specific save codecs unless a later reviewed migration requires it. Preserve cross-platform progress portability through a reviewed export/import contract, distinct from device-local authenticated storage.

Implement new persistence guarantees deliberately: bounded parsing, strict type validation, authenticated integrity where appropriate, rollback/recovery, atomic durable writes at the host boundary, explicit incompatibility handling, stable adventure identity, no silent reset. Keys remain under appropriate host custody. Use synthetic test keys and reviewed crypto; no invented cryptography.

**Exit:** core specification, security and dependency review, deterministic conformance passing for the supported capabilities, documented differences and complete declarative Errata parity. Do not claim support for other titles until they qualify.

## R3 — Creator and package qualification

Specify a small, inspectable data-only package contract. Decide the new format version rather than assuming old .tbp archives are compatible. Verify paths, duplicate keys/entries, resource limits, compression/expansion, canonical signed bytes, integrity, signature handling, compatibility and activation against hostile input. Review trust roots, author ownership, local workshop mode, independent creator signing and catalogue policy separately. A valid signature is never a substitute for safe parsing.

Provide a freely available, accessible zero- or low-setup author workflow: document the schema, create examples, validate, run/headless playtest, inspect discovery-safe state, and package. CLI command names and machine-readable protocol are proposals until reviewed. The user should be able to use their own AI without our private knowledge or an AI service in the runtime.

**The Stranger's Quill:** an unfamiliar human/agent, provided only the intended public docs/schema/tools, authors and validates an original small game, plays it to completion, and packages it. Record friction rather than helping with undisclosed internals. Local creation and testing must not depend on catalogue approval.

**Exit:** reproducible authoring workflow, independent creator trial, adversarial package tests, full Errata package qualification.

## R4 — Player integration

Integrate one host at a time using reviewable, message-oriented boundaries. Native Android/Swift and accessible web UI are preferred candidates; no GUI framework decision is final. Keep current Kotlin/Compose player as a useful starting point. Rust libraries must qualify on supported device ABIs and Android native page-alignment requirements. WASM must run in a real browser; iOS requires suitable build/signing infrastructure and real-device verification.

Measure comparable optimized release builds. Mobile initial compressed device-specific download target <50 MB; hard qualification ceiling <100 MB. Include every supported configuration and report installed storage separately. Track startup, memory, responsiveness, battery implications, accessibility, offline play, independent content management and exportable saves. If budget cannot be met, investigate before changing it.

Use a new save namespace and explicit cutover plan; retain old releases. Do not ship a permanent combined CPython/Rust runtime merely to preserve legacy bespoke hooks. Existing Secret/Energy editions are preserved and their eventual declarative conversions need separate parity missions.

**Exit:** exact-head host CI, actual device/browser smoke tests, measured budget compliance, reviewed signing, dependency/security, accessibility and distribution evidence. No app-store release or deployment without explicit owner approval.

## R5 — Release readiness

Confirm ownership and contribution rights, apply the selected MPL-2.0 licence to the covered core with appropriate notices and source availability, settle non-core and content terms, and review dependency licences/SBOM, reproducible build and signing policy, update/rollback process, store requirements and support boundaries. Qualify the initial product (player, Errata, independently installable packages and documented free creator tools), including nominal paid store pricing and proportionate content protection only if justified. Neither publication nor store configuration is authorized by the founding decision. Do not imply that a private repository, working prototype or passing tests establish commercial release readiness.

Freeze the supported external contract at the reviewed release boundary. Maintain a contributor handbook and a concise continuation checkpoint. Keep the creator format and tools independent of any mandatory AI provider.

Studio, a public catalogue, network services, commercial releases and other new engine features have their own future authorizations. They are not part of the initial port.

## Operating model

Work in small, independently reviewable drafts. One coordinator owns shared contracts; specialists may work in isolated worktrees on independent tasks. Prefer executable evidence over repeated agent discussion. Every handoff names the mission, exact head, tests actually run, remaining blockers and next safe step. No merge, tag, deployment, dependency expansion or destructive action beyond explicit authorization.

Stop when a gate is unmet. Preserve the useful result, report what was learned, and let the owner decide whether to continue.
