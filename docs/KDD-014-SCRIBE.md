# KDD-14: The Scribe

**Date:** 14 December 2026  
**Status:** Owner-endorsed design direction; technical acceptance contract proposed for independent review.  
**Depends on:** KDD-08 through KDD-13 (drafts #94–#99).  
**Scope:** Studio and the shared Creator Workshop's reusable authoring components, libraries, import/export, composition and qualification.  
**Delivery phase:** Deferred beyond Studio V1. In V1, reuse is copying starter templates and using existing named predicates, effect blocks and documented presets; see [KDD-08 delivery phasing](KDD-008-SOVEREIGN-CREATOR.md#delivery-phasing-and-v1-cutline).  
**Decision owner:** Duncan.

## Context

Creators should be able to share tools for making worlds, not just finished worlds. A useful component could be one predicate, a narrative collection, a vocabulary, an entity template, an economic system or an entire starting world. Reuse should lower the barrier to creation without restricting the creator to someone else's design.

The Workshop already supports named typed predicates, parameterised effect blocks, optional compile-time presets, explicit owner-checked replacements, and direct Core authoring. These are existing building blocks. A general-purpose user component format, import planner, version resolver and library are new design work, not capabilities already supplied by these presets. The current authoring schema does not admit arbitrary includes, executable macros or recursive presets.

References: [Workshop guide](WORKSHOP-AUTHORING-GUIDE.md), [Core authoring guide](WORLD-CORE-AUTHORING-GUIDE.md), [Spatial authoring](M3A1-SPATIAL-AUTHORING.md), [KDD-08](KDD-008-SOVEREIGN-CREATOR.md), [KDD-10](KDD-010-ARCHITECT.md), [KDD-13](KDD-013-PATHFINDER.md).

## Decision

**Create once. Reuse freely. Understand everything you inherit.**

Reusable components are creator-owned, inspectable, declarative authoring material with explicit composition, provenance and compatibility requirements. They can be shared independently of ThinkBrain infrastructure. Imported worlds remain locally editable and playable without contacting a remote service. No component-specific runtime plugin system, mandatory marketplace, executable installation scripts or automatic dependency updates.

### 1. Reuse at the appropriate scale

A component may contain a supported predicate, parameterised behaviour, related entity declarations, preset configuration, grammar or narrative, a coherent collection of mechanics, a starting-world template or a regression suite. A bundle may contain several of these, with supported assets and documentation.

Expose a simple local library: search, inspect, configure, import, duplicate, export and review an update. Beginners can use typed configuration controls and examples. Experienced authors can inspect and edit the full underlying source. A component may provide sensible defaults but cannot take away the ability to use the ordinary declarative authoring tools.

Distinguish:
- Invoking a reusable predicate/effect block within one world.
- Instantiating a reusable authoring component into a destination project.
- Copying a template as independent source.
- Packaging a compiled world for play.

Do not conflate these operations or introduce inheritance, runtime object creation, hot-loaded plugins or a new runtime component type. The library composes supported source constructs; the shared compiler and Core retain authority.

### 2. A transparent authoring contract

A shareable component should describe its identity and version, exact content identity, human-readable purpose, authorship and attribution, applicable licences, supported authoring/grammar and toolchain compatibility, required dependencies, supported configuration inputs and the source structures it contributes or expects to bind.

Include editable declarative source, optional supported assets, example usage, regression tests and meaningful resource reports. Distinguish measured example results from guarantees about another world. An untested component can be shared if clearly labelled; absence of evidence must not be displayed as qualification.

Configuration is typed and validated. A component must declare which existing kinds, properties, relations, entity IDs, actions, views or other supported structures it requires. A parameter may select or bind a compatible existing declaration only through an explicit supported source operation. Display meaningful assumptions and semantic constraints that structural typing alone cannot establish. For example, compatible integer balances do not prove compatible currency policies.

The exact interchange format, manifest, identity encoding and test representation remain open. Do not treat the experimental Core/author/grammar formats as frozen or introduce a component manifest as an accepted Core schema field.

### 3. Explicit, reviewable composition

Plan an import against the destination's exact source revision. Show what will be added, reused, bound, replaced or left unresolved, the relevant compatibility checks, and the expected source changes before writing.

Component-local declaration identities, destination identities, labels, component instances and external references must be distinguished. Mapping and any generated names must be stable, deterministic, inspectable and compatible with the selected schema's identifier constraints. Never overwrite an unrelated declaration because a name happens to match. Two imports of the same component must not accidentally share mutable state; intentionally shared kinds, state or services need explicit author agreement.

Resolve references structurally across all affected source surfaces, including predicates, blocks, actions, relations, views, templates, grammar bindings, tests, asset references, and generated declarations where supported. Never perform blind textual substitution that changes literal prose or player input. Unsupported or opaque constructs that cannot be mapped safely must block the affected import or use a clearly described manual workflow; preserve original bytes.

Preserve meaningful order, preset ownership, explicit replacements, typed bindings, relation constraints, eligibility/discovery boundaries, and transactional semantics. Insertion of a trigger, ending, ordered rule or grammar route may change other behaviour. Show such interactions and require explicit choices. Respect the current replacement contract; initial relation tuples are not preset-owned replaceable declarations merely because an editor can display them.

Use a staged, bounded candidate project for validation and integration tests. On conflict, invalid input, failed write or cancelled import, preserve the original source and recoverable work. Recheck the source revision before applying the reviewed plan. Use the project transaction and recovery contract from KDD-15 when available; do not promise multi-file atomicity before qualification. Do not silently flatten presets, repair logic, change limits or resolve conflicts by discarding source.

### 4. Locality, versioning and independence

**No dependency hell.** Resolve imports to exact, locally available component content, not a floating version range or remote URL at runtime. Human-readable versions are useful for discovery but are not sufficient proof of identical content. Record the exact selected revisions, integrity identities, dependency closure, instance mappings and local modifications as appropriate to the eventual source format.

A complete editable project must retain all material necessary to build and test the selected revision offline. Missing dependencies must be explicit; never silently fetch them or choose a different revision. No dynamic network resolution during compilation, validation, playtest or Reader execution. No implicit latest-version selection.

Keep dependency semantics simple and bounded. Prefer self-contained bundles and explicit shared dependencies. Detect cycles, missing or incompatible requirements, identity collisions and excessive dependency/expansion size. Do not silently collapse different revisions into one merely because their display names match. Where isolation or multiple versions cannot be represented safely in the existing model, report a conflict rather than invent an automatic solution.

An update is an intentional authoring change, not a background operation. Compare the installed base, incoming revision and local edits; show the proposed source and semantic delta, affected bindings, tests, licences and compatibility. Revalidate and run applicable tests before acceptance. Retain the prior usable revision and recoverable work. Allow creators to decline an update indefinitely or explicitly fork and maintain their own copy, subject to applicable rights. Unpublishing a remote source must not break a locally complete, lawfully held project.

Changing a component may change compiled world identity. Do not imply compatibility with existing snapshots or automatically migrate player saves. Already distributed worlds must not acquire new behaviour because a library author publishes an update.

### 5. Components carry evidence, not promises

Connect reuse to the Pathfinder. A component may include portable, editable test scenarios, invariants, fixtures, expected results and exact reproduction instructions. Shared tests should bind to the intended instance without silently changing their assertions. Record component author evidence separately from results obtained in the destination project.

Run applicable component tests in the composed candidate and the destination's own regression suite. Test interaction with other components, not just isolated correctness. A standalone passing test does not prove that a currency system is compatible with another inventory, reward or narrative system. Shared state, observation and grammar interactions require explicit checks.

Report passed, failed, not run, unsupported and inconclusive tests separately. Do not auto-approve expected results or claim complete gameplay coverage from inherited tests. Distinguish structural compatibility, resource fit, isolated qualification and integration qualification.

Expose actual compiler/grammar admission and execution reports. Attribute source/lowered growth, where practical, to the imported component and its instances. Keep engine and interpreter budgets authoritative; imports do not grant exemptions. Aggregate resource use may be greater than the sum of isolated estimates.

### 6. Trust, rights and safe sharing

Components are untrusted data at the import boundary. Validate format, identity, size, depth, reference counts, expansion work, dependency closure and supported assets before use. For an eventual archive format, qualify extraction against path traversal, unsafe links, decompression amplification, duplicate entries, malformed metadata and resource exhaustion. Do not invoke downloaded code, macros, host commands, external URLs or installation hooks. Content hashes detect changes; they do not establish authorship, safety or licensing rights. Any optional signature/trust mechanism requires its own qualified contract.

A component can carry authored hidden information or tests that reveal solutions. Separate this from player-visible observations and distributable play content. Export only deliberately selected material; do not accidentally include credentials, personal paths, private notes, hidden project content, unrelated dependencies or real player records. Preserve provenance and attribution requirements when modifying or sharing. Local editability does not grant permission to redistribute someone else's copyrighted assets.

The library is local-first. Direct exchange of files and independently hosted distribution are legitimate. A future optional discovery service or marketplace must not become necessary to import, build, playtest or export components. No commitment to a storefront, hosting service, pricing model or centralized approval process follows from this KDD. Optional external retrieval or assistant interaction requires explicit creator consent.

### 7. Shared tools and accessible workflow

Studio, CLI and future optional MCP use the same documented component import/export and validation operations once qualified. The project must not depend on the GUI's private layout state to compile. Core and the Reader consume their existing qualified world representation, not the component library or its dependency manager.

Provide keyboard-accessible structured alternatives for browsing, configuring, mapping references, reviewing conflicts, inspecting tests and exporting. Give plain-language reasons for blocked imports and retain exact diagnostics. Basic creation, reuse, validation and offline tests remain free and independent of AI, accounts and the official paid Reader.

## Illustrative workflow

A creator builds a trading system in an original world, using declared balances, typed custody relations, explicit purchase rules, bounded arithmetic and transactional effects. They extract the reusable source, document the required kinds and relations, expose configuration inputs, and include tests for insufficient funds, overflow, duplicate transfer and successful conservation.

A second creator imports a pinned copy into another original world. They map its item and actor roles to compatible declarations, review affected grammar and ordering, and run the component and destination tests. An incompatible balance policy is reported rather than silently changed. They adapt the narrative and keep their local changes.

Later an update is available. The second creator reviews the changes and may accept, decline or fork them. The old world remains usable offline regardless of the library author's availability.

This is a proposed authoring workflow, not a claim that a general component importer or reusable commerce package already exists.

## Proposed acceptance contract

Use original, licence-compatible synthetic fixtures. Keep commercial adventures, private player data and proprietary source outside public examples.

1. **Independent creator:** build and export a reusable small mechanic with documentation, typed configuration and at least one positive and negative test without conventional code. A second author imports and customizes it without relying on its creator, the network or AI. Record friction and recovery.
2. **Source transparency:** inspect the resulting authoritative declarations, configuration and provenance; edit one supported behaviour directly or visually, reopen and verify source preservation and deterministic replay. Test raw and preset-based source paths and unsupported valid constructs.
3. **Instance and reference integrity:** import two separate instances plus an intentionally shared definition. Verify deterministic, collision-safe identities and complete structured reference mapping, including applicable grammar, templates, tests and assets. Preserve literal text and explicit rule order. Reject unsafe mappings without changing the original.
4. **Compatibility and conflicts:** exercise incompatible kinds, missing references, wrong preset ownership, order-sensitive triggers/endings, grammar ambiguity, incompatible property policy and stale destination revisions. Show a reviewable plan; refuse unresolved conflicts. Verify recoverable source on failure.
5. **Local closure:** acquire an original bundle and its required material, disconnect the network and build, validate, playtest and export from the complete local project. Missing, cyclic, incompatible or oversized dependencies fail explicitly without fetching, selecting a new revision or running executable hooks.
6. **Updates and forks:** compare a pinned base, new revision and local modifications. Test accepted update, declined update, conflict, rollback and independent fork. Old source and its qualified compiled output remain usable; incompatible player snapshots remain rejected under existing rules.
7. **Inherited tests:** rebind component tests explicitly to the destination instance; demonstrate a passing isolated mechanic and a failing composed integration caused by another authored mechanic. Retain a reproducible witness, fix the integration with author approval and rerun tests. Report absent and unsupported tests honestly.
8. **Resources and adversarial imports:** exercise malformed inputs, identity mismatch, excessive dependencies/expansion, invalid asset references and selected archive hazards when an archive format exists. Measure aggregate source, lowered data, validation time and memory for representative composed worlds. No new engine limits.
9. **Rights and disclosure:** retain declared attribution and licence metadata, show unknown or conflicting rights as unresolved, and verify deliberate export contents. Private notes, unrelated files and privileged test data do not accidentally enter player output or play packages.
10. **Shared offline workflow:** use equivalent documented Studio and headless operations to import the same pinned component into the same source revision and compare the intended result and deterministic test evidence. Complete essential workflows without dragging, paid services or AI. Qualify exact interfaces and source/project formats separately.

## Rejected alternatives

- A remote runtime plugin or floating dependency model: threatens portability and deterministic behaviour.
- A centralized marketplace as the sole library: conflicts with independent creation and distribution.
- Copy-and-paste without reference or provenance checks: creates silent identity, ownership and maintenance defects.
- Opaque packaged mechanics or executable install scripts: undermines inspectability and the data-only runtime boundary.
- Automatic update, merge or conflict resolution: can destroy local edits or change existing gameplay without consent.
- Treating inherited tests as a guarantee of integration: ignores interactions and destination-specific assumptions.

## Open decisions

- Exact component source/manifest and local identity/provenance representation, deterministic reference mapping, import planning and bounded dependency model.
- The smallest useful reusable-component workflow for a first Studio release, validated with independent authors.
- Shared tooling interfaces, test binding and export mechanics; investigate actual gaps rather than assume APIs exist.
- Project transactions and recovery (KDD-15), accessible library UX (KDD-16), optional external collaboration (KDD-17) and platform/framework (KDD-18).
- Asset rights workflows, package/archive design, optional distribution and future commerce are independently gated.

**Non-authorisation:** KDD-14 records the agreed direction and proposed acceptance contract. It does not authorize implementation, general package-manager infrastructure, new schemas or Core features, arbitrary runtime extensions, remote services, marketplace development, engine budget increases, format freeze, framework selection or changes to Reader/launch milestones.
