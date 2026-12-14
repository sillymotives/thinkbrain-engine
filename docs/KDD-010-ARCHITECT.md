# KDD-10: The Architect

**Date:** 14 December 2026  
**Status:** Owner-endorsed design direction; technical acceptance contract proposed for independent review.  
**Depends on:** [KDD-08: The Sovereign Creator](KDD-008-SOVEREIGN-CREATOR.md) (draft #94) and [KDD-09: The Cartographer](KDD-009-CARTOGRAPHER.md) (draft #95).  
**Scope:** ThinkBrain Studio's visual declarative programming language and behaviour editor.  
**Decision owner:** Duncan.

## Context

The creator should be able to make a useful world without first learning a conventional programming language. They should also be able to acquire increasingly sophisticated skills within the same environment, rather than abandon a beginner format or editor when their ambitions outgrow a template.

ThinkBrain already has the semantic vocabulary: typed entities, properties and relations; bound action parameters; eligibility and discovery predicates; ordered rules; conditions and effects; reusable named predicates and effect blocks; transitions, views and endings; bounded seeded randomness; transactional execution. Studio can expose these as composable visual constructs without becoming a second interpreter or a new gameplay language.

References: [ADR-002](ADR-002-WORLD-CORE-ARCHITECTURE.md), [ADR-003](ADR-003-RESOURCE-POLICY.md), [Core authoring guide](WORLD-CORE-AUTHORING-GUIDE.md), [Workshop authoring guide](WORKSHOP-AUTHORING-GUIDE.md), [Relation integrity](M3A1B-RELATION-INTEGRITY.md), [Spatial authoring](M3A1-SPATIAL-AUTHORING.md).

## Decision

**The creator describes the rules of their universe. The engine enforces them. Studio makes them understandable.**

Studio shall provide a visual declarative programming language: a low threshold for first creation, a high ceiling for advanced composition, and wide creative freedom across spatial and non-spatial worlds.

### 1. A small, compositional vocabulary

Expose supported ThinkBrain primitives as understandable typed blocks, structured forms or nested expressions. The intended vocabulary includes:

| Family | Purpose |
| --- | --- |
| Entities, properties, relations | Define state, data domains and connections. |
| Actions and typed parameters | Define what can be attempted and the entities it refers to. |
| Conditions | Combine boolean logic, comparisons, relationships and reusable predicates. |
| Effects | Change provisional state, transfer containment, emit narrative/media or refuse. |
| Conditional rules | Select behaviour with explicit conditions, evaluation order and fallback. |
| Triggers | React to authored state transitions under existing bounded semantics. |
| Chance | Use existing bounded, deterministic seeded randomness. |
| Views and narrative | Describe player-facing information and authored responses. |
| Endings | Define terminal conditions and output, with explicit precedence. |
| Reusable components | Compose supported predicates, effect blocks, presets and other documented authoring constructs. |

This table is a UX taxonomy, not a new set of engine opcodes. Do not imply that every family can be placed in every context. For example, an author cannot insert a mutation or random draw in a pure predicate or read-only view. Detailed narrative, grammar, component distribution and debugger interactions belong to later KDDs.

A guided editor may offer a meaningful template (unlock a door, transfer an item, record a deduction) that expands into the same inspectable declarations an advanced author can construct. Templates are not privileged runtime mechanisms. No separate beginner language or mandatory genre model.

### 2. Typed composition with progressive disclosure

Use schema-driven sockets and editors for boolean, bounded integer, enum and bounded text properties; typed entity references, relation endpoint kinds and cardinality; parameter binding; supported operations and contexts. Names are for humans, stable identifiers are for references. Display the current type and explain why an incompatible connection is not valid.

Allow the creator to compose nested logical expressions, explicitly group ALL/ANY/NOT, compare compatible values, bind typed parameters and invoke reusable named predicates or blocks. Keep direct authoring available for valid constructs not yet represented visually, with KDD-08 lossless preservation and honest support indicators.

Use ordinary-language labels while keeping technical details inspectable. For example, "Subtract price from buyer balance" should expose the actual integer property, source price, checked arithmetic and bounds policy. UI controls must preserve full signed 64-bit precision across host boundaries; do not silently convert large values through floating-point numbers.

Type-aware suggestions help authoring but do not substitute for the compiler. Invalid drafts can be retained for correction. They are not certified worlds. No arbitrary executable code, unrestricted loops, implicit recursive calls, host/network/filesystem operations or separate scripting runtime is required or introduced by this decision.

### 3. Make execution semantics visible, not implicit

The visual language must distinguish:

- Typed event binding: what action is attempted and with which entities.
- Eligibility (`allow_when`): whether the action can be attempted under Core.
- Discovery (`discover_when`) and candidate scope: what is advertised or enumerated by observation. Parameter candidate scope is not an execution guard. An advertised affordance is an invitation to attempt, not a promise of success.
- Ordered conditional rule selection: first matching action rule executes. Explicitly show rule order and any unconditional fallback; moving or inserting a rule can alter behaviour. An absent matching rule or absent fallback must be represented according to actual compiler/runtime semantics, never silently supplied by the editor.
- Ordered nested conditional groups and existing ranked/threshold authoring patterns, where supported (ranked selection is written today with ordered `first_match` or rule order; it is an authoring pattern, not a Core runtime mode or a dedicated preset): preserve their distinct meanings, selection rules and ordering through the relevant source representation. Do not impose one generic priority or convert ranked evaluation into first-match selection, or introduce a new runtime selection mode.
- Effect order: subsequent effects and output rendering can depend on preceding provisional changes. The list is not a set of independent edits.
- Trigger and ending order: use the existing transition, settling and termination semantics; endings are selected in declared order after trigger processing. Do not imply arbitrary background tasks, wall-clock events or an independent visual event loop.

A convenient WHEN / IF / THEN / OTHERWISE display is permitted as shorthand only where the mapping to actual action parameters, eligibility/discovery, ordered rule arms and effects is unambiguous. The editor must not invent a generic ELSE or guarantee diegetic refusal when the authored action has none. Choosing a guard versus an explicit rejection rule is a meaningful decision.

### 4. The transaction is the unit of gameplay

Display the existing Core transaction boundary around an action and its consequences. Effects execute against provisional state; successful resolution commits state and appropriate outputs, while rejection, bound violations under reject policy, resource exhaustion and other transactional failures discard provisional mutations and outputs under the existing contract.

Never model a state change as successful before Core commits it. Refusal output is subject to the existing scrubbing rules; author-only diagnostics may explain failures that player output must not reveal. Render and media emission order must be preserved. A failed action must not independently award an achievement, play a provisional cue, consume RNG or partially complete a transfer.

For commerce or other conserved quantities, make nonnegative bounds and reject policies visible; do not silently clamp money balances or infer a transaction from two disconnected visual scripts. Other bounds policies remain available when deliberately authored. Core validation and execution budgets remain authoritative.

The visual editor builds declarations. Studio does not directly mutate an active Session to preview a block's effect. Explicit playtesting uses the shared runtime; author/debug state and player observation remain separated under KDD-09.

### 5. Reusable abstraction without hidden semantics

Let creators extract or construct named, typed predicates and effect blocks with explicit parameters, then use them in compatible contexts. A behaviour template may combine these with documented actions and presets through a supported authoring operation.

Display the distinction between defining a reusable component and invoking it; show parameters, required bindings, source ownership, call sites and the effect of editing a shared definition. Do not equate reusing a definition with copying its code, automatically replacing existing call sites or creating new dynamic component/runtime types. Use existing acyclic call and dependency constraints and explicit preset replacement rules.

As a conceptual example, "Unlockable" may expose a lock and a required item as typed parameters, with a reusable condition and effect sequence. It is not a built-in Door kind, inheritance system or runtime component model. Exact component library, export/versioning and import semantics are deferred to KDD-14.

### 6. Diagnostics should teach

Associate shared compiler and lowering diagnostics with the offending declaration, block, socket or source location wherever reliable mapping exists. Explain incompatible types, missing bindings, unresolved references, unsupported expressions, cycle errors, invalid ordering and resource problems in plain language, and expose original diagnostic codes/details for advanced authors.

Distinguish errors from advisory warnings, incomplete drafts and unproven behaviours. A structural validation pass does not prove reachability, intended puzzle solvability or narrative correctness. Do not silently repair logic, reorder rules, remap identifiers, change budgets or substitute defaults to achieve a green status.

Provide navigable textual/structured equivalents for every essential block operation, including nesting, ordering, selection, editing, duplication, moving, parameter binding and error recovery. Drag-and-drop is optional. Do not rely on colour, spatial position or mouse precision alone to convey a type or program structure. Accessibility details are deferred to KDD-16.

### 7. One authoritative source and shared execution

The visual language is a source editing surface over the documented Workshop, with inspectable declarative representation. Layout, block presentation and expansion/collapse state do not affect gameplay. Valid hand-authored and externally authored structures survive open/save and supported visual edits under KDD-08.

No second authoritative graph or opaque generated-only project format. When lowering from presets or explicit replacements, expose provenance and edit the correct source layer; do not treat compiled Core as the editable authority. Raw Core projects remain editable through their own supported source path. Source revision, exact toolchain and profile define validation and playtest results.

## Conceptual first lesson

Create a lock and a key, then define an action with typed bindings. In a simple ordered-rule presentation:

1. Select the lock and key; choose an attempt guard appropriate to the world.
2. First matching rule: if the actor possesses the required key and the lock is locked, set the lock's state to unlocked and emit the confirmation.
3. Explicit fallback rule: refuse with an authored message, subject to Core's refusal semantics.
4. Set advertisement independently and validate/playtest the result with the shared tools.

The actor's possession must be modelled by the author's declared state/relations and validated through the appropriate predicates. The labels above are illustrative, not new engine operations. Turning this lesson into a reusable named predicate and effect block teaches abstraction using the same language.

A second lesson composes an atomic purchase with distinct buyer/seller, correct custody, nonnegative price, reject-on-bound balances, checked debit/credit, transfer and narrative. The same primitives should support an original non-spatial knowledge or assessment mechanic. No special commerce, door or examination runtime is required.

## Proposed acceptance contract

Use original, licence-compatible synthetic fixtures. Commercial worlds and player records stay private. The following are qualification proposals, not implementation authorisation:

1. **Independent novice:** using local Studio and its documentation only, create a small world with typed state, one conditional action, narrative, refusal and ending; validate and playtest it without writing JSON or using AI. Record time, errors, recovery and completion. Do not claim a universal learning-time guarantee.
2. **Composition and precision:** create nested conditions, typed bindings, relation operations and reusable predicates/effect blocks; test mismatched types, missing arguments, invalid relation endpoint/cardinality, cycles, out-of-bounds integers and values beyond JS safe precision. Confirm exact round-trip of supported integer domains. Invalid constructions produce understandable diagnostics or explicit unsupported/raw workflows; compiler remains authoritative.
3. **Order and selection:** visualise and edit a world with overlapping ordered rules, explicit fallback, nested conditional groups, relevant ranked/threshold patterns, triggers and multiple endings. Compare emitted source, compiled output and deterministic traces to independently authored equivalents. An intentional reorder changes only the intended precedence. Unsupported constructs remain preserved; no hidden conversion between distinct selection semantics.
4. **Eligibility versus advertisement:** exercise visible-but-refused and unadvertised-but-eligible actions, scoped candidates, ambiguous bindings and explicit guards. Verify that the editor and player preview do not present candidate scope as an execution restriction or unadvertised actions as impossible.
5. **Atomicity:** independently replay valid and rejected purchases, insufficient balance, seller overflow, invalid custody, post-mutation/RNG refusal and resource failure. Assert exact rollback of state, step, RNG and provisional outputs; confirm correct committed narrative/cue ordering and no debug leaks. Use actual Core and preserve its diagnostic/player distinction.
6. **Reuse:** replace duplicated compatible expressions with an explicitly reviewed shared predicate or effect block using typed parameters. Verify unchanged behaviour where equivalence is intended, show call sites, and test invalid dependency cycles and stale bindings. No silent global refactor.
7. **Round-trip:** open an externally authored project containing advanced constructs not yet visually editable, rearrange presentation, perform one supported semantic edit, save, and compare intended delta, untouched structures, canonical lowering, deterministic replay and source identities with CLI. No-op editing preserves source bytes; layout changes preserve gameplay identity. Use raw/read-only fallback for unsupported schema or operations.
8. **Accessible editing:** complete equivalent representative block creation, nesting, reordering, type selection, parameter binding, diagnostics and repair without dragging or requiring visual graph interpretation. Ensure meaning is available to assistive interfaces and does not rely on colour alone.
9. **Bounded editor behaviour:** measure opening, searching, editing, compiling and diagnostics for representative large original projects without materialising unbounded expansion or evaluating arbitrary runtime paths in the UI. Establish actual host and workloads before proposing thresholds. No engine limit changes.
10. **Parity of doors:** compile and playtest the same exact authored revision/profile via Studio and CLI; when MCP is available, compare its documented operations as well. Confirm identical validation and gameplay semantics and free offline basic workflow; no mandatory account or AI dependency.

## Trade-offs and rejected alternatives

- A rigid template/form-only editor: approachable initially but limits composition and author freedom.
- An unrestricted general-purpose scripting language: expressive but introduces a new runtime, security and portability obligations and a higher learning barrier. Not required for the selected declarative model.
- A visual language that compiles to a different gameplay engine or maintains a second authoritative model: inconsistent with KDD-08.
- Pure freeform diagrams without typed operations or explicit order: attractive but easily ambiguous and unsafe.
- Drag-only blocks, colour-only types or a visual-only representation of logic: excludes creators and frustrates complex work.
- Automatic logic repair or invisible reordering: makes behaviour unpredictable. Explain, propose and allow explicit review.

## Open decisions

- Visual notation, block categories, editor interaction patterns and how much detail guided views reveal at each step.
- Shared creator operation and diagnostic source-mapping interfaces; prototype actual gaps rather than assuming APIs already exist.
- Whether additional authoring conveniences are needed to express supported semantics more naturally; assess any proposed lowering changes independently.
- Component format, libraries and versioning (KDD-14); playtest/debug tooling (KDD-13); project revisions and undo (KDD-15); accessibility/usability (KDD-16); optional AI/MCP operations (KDD-17); framework/platform (KDD-18).

**Non-authorisation:** KDD-10 records the owner-endorsed design direction and proposed review criteria. It does not authorise Studio implementation, arbitrary scripting, Core changes, new language/schema/format freeze, new limits, a framework choice, a product repository, or changes to Reader and launch milestones.
