# KDD-12: The Linguist

**Date:** 14 December 2026  
**Status:** Owner-endorsed design direction; detailed acceptance contract proposed for independent review.  
**Depends on:** KDD-08 through KDD-11 (drafts #94–#97).  
**Scope:** ThinkBrain Studio's vocabulary, visual grammar, input routing, observation commands and phrase-testing surfaces.  
**Decision owner:** Duncan.

## Context

A creator should teach a world how to understand an authored family of requests, rather than enumerate every possible sentence. ThinkBrain already provides a bounded, deterministic compositional text adapter outside Core. It maps authored phrases to typed events or observation-based output, resolves visible entities, and reports ambiguity rather than silently choosing an interpretation. The optional adapter is not a general natural-language model.

The existing text sidecar supports literal routes, reusable phrase groups, lexicon entries, compositional patterns, explicit optional tokens, bound and match-only slots, visibility constraints, pair restrictions, reads, contextual selectors, diagnostics and presentation settings. These are the basis of the visual grammar workbench. The reusable interpreter extraction in Reader PR #93 is a separate, unmerged integration proposal at the time of this decision; do not assume its interfaces are already qualified or available on main.

References: [Text adapter exp-1](TEXT-ADAPTER-EXP1.md), [Workshop authoring guide](WORKSHOP-AUTHORING-GUIDE.md), [Core architecture](ADR-002-WORLD-CORE-ARCHITECTURE.md), [KDD-10](KDD-010-ARCHITECT.md), [KDD-11](KDD-011-STORYTELLER.md).

## Decision

**Teach the world how to understand, not how to guess.**

Studio shall expose the existing deterministic text authoring model through an approachable, compositional visual language. The creator defines the words and patterns the world understands, the scope in which they apply, and what an understood request means. Recognition, execution and consequences remain separate.

### 1. A vocabulary workbench, not a phrase catalogue alone

Provide accessible editing and search for:

- Entity lexicon entries and alternative spellings, tied to stable entity IDs rather than unique display labels. A spelling may deliberately refer to more than one entity.
- Reusable literal phrase groups, such as a collection of authored verbs or prepositions.
- Compositional patterns containing literal tokens, supported phrase-group references, explicit optional tokens and typed slots.
- Exact routes, which remain first-class for special phrases, shortcuts and regression cases.
- Supported read-only routes, context selectors, fallback diagnostics and presentation messages.

Use a readable sentence-building surface with visible placeholders, typed bindings and a structured textual alternative. Authors may begin with an exact phrase, extract repeated vocabulary or compose a pattern when useful. Keep the actual source inspectable. Editing a phrase group should show its dependent patterns, reads or diagnostics before an author accepts the change.

A pattern such as “give Item to Character” illustrates binding two typed parameters; the verb group might contain “give”, “offer” and “hand”. With three authored nouns and three recipient names, a simplified example admits 27 candidate spellings. Actual compilation, current visibility, pair restrictions and resolution determine which candidates are valid; this is not a claim of 27 successful actions. Giving is not automatically buying, requesting, showing or transferring ownership. The typed action and Core rules define meaning.

Do not auto-generate an unbounded Cartesian expansion of the lexicon into stored routes. Use the supported factored grammar and display actual compiler budget reports. Any convenience that changes lowering must be explicitly reviewed and equivalent to the documented semantics.

### 2. Contextual and typed resolution

Expose slot kind, action parameter or match-only role, fixed bindings, allowed/excluded entities, ordered pair constraints, visibility requirements and observation-section scopes as supported by the selected schema. A slot's label is not an entity identity. Check that all required action parameters are bound exactly once and to compatible kinds.

Preserve binding order: “compare A with B” and “compare B with A” need not mean the same thing. An author's explicit pair restrictions are not automatically symmetric. Do not introduce additional slot types, unrestricted captures or syntax beyond the current shared interpreter.

The resolver sees only the current player-facing Observation, not hidden Core state or author-side graphs. In the current adapter, EntityList items and advertised affordance bindings establish entity visibility; displaying a property in a PropertyList alone does not establish noun-target visibility. A scoped slot is constrained by the applicable observed section, not an assumed room, location or inventory model.

Distinguish and explain:

- A recognized phrase or matched visible candidate.
- A visible, correctly bound typed event.
- Core eligibility and transactional outcome.
- Advertisement of an affordance; a pattern can optionally require advertisement when supported.

An unadvertised action is not necessarily ineligible. A visible target is not necessarily owned or reachable for a particular effect. Core remains the authority on eligibility, refusal and execution; never copy its predicates into a second resolver. Respect KDD-09's separation of author and player perspectives.

### 3. Deterministic precedence and ambiguity

Studio must faithfully represent the shared interpreter's resolution phases, not imply that graphical order is arbitrary command priority.

For the current documented grammar, primary exact routes, patterns, reads and selectors participate in the applicable primary candidate phase; identical typed events can be deduplicated but distinct interpretations remain ambiguous. Explicit fallback candidates are considered only when the primary phase has no visible match. Diagnostics are evaluated only after the appropriate ordinary and fallback candidates fail; literal-first and capture-first diagnostics remain distinct. Retain the actual selected interpreter contract, including reserved host controls and terminal-state handling.

Show authors where collisions can occur and how to write a more specific phrase, scope or explicit fallback. Do not silently select a candidate based on likelihood, route order, longest spelling, an AI model or an invisible entity. An ambiguous primary result must not silently choose a fallback. Hidden candidates must not shadow a visible fallback or change player-visible ambiguity. The existence of a hidden lexicon entry cannot be revealed through prompts, completion, errors, counts or suggested clarifications.

Distinguish static potential overlap, tested ambiguity in a particular Observation and proven equivalence. Static overlap is not necessarily an error. The editor may propose a change for review but must not remove aliases, reorder semantics or auto-rename entities to achieve a green diagnostic status.

### 4. Reads, questions and bounded clarification

Expose read-only routes for supported player-visible view sections, alongside state-changing actions. Help, observation, inventory, accessible record queries and other read surfaces can be authored without a gameplay event when the shared contract supports them.

Contextual selectors may resolve an authored bare command using observed values, with explicit no-case and multiple-case handling. Do not infer a new context using private world state or an external service.

Allow authored unknown/ambiguous messages and existing bounded fallback diagnostic patterns. Explain the distinction between a free-text capture in a read-only diagnostic and a typed action parameter. Existing diagnostic captures echo only the player's own normalized words through bounded, single-pass substitution; they do not provide arbitrary text arguments to Core or permit unconstrained natural-language execution. No new raw dialogue input semantics are assumed. A genuine need for more expressive bounded typed input is a separate shared authoring design question.

Unknown, ambiguous, diagnostic-only and read-only inputs must not mutate world state, advance committed steps, consume RNG or fabricate history. Budget exhaustion must fail safely, not choose a partial match. Show an appropriate player-safe clarification or refusal according to the existing interpreter, not internal candidate details.

### 5. Phrase testing: from writing to actual execution

Provide three explicitly distinguished surfaces:

- **Grammar construction preview:** examples of possible phrases, slot shapes and authored restrictions, with bounded sampling rather than exhaustive combination generation. This is not proof of visibility, runtime resolution or eligibility.
- **Resolve-only test:** run the shared interpreter against a selected actual Observation from a pinned playtest or a clearly labelled valid synthetic fixture. Show the author what the documented resolution returned: typed event, read/diagnostic output, ambiguity, unknown or other supported outcome. Resolving alone does not call Session::step. Author-only route provenance and work measurements may be shown when a reviewed diagnostic interface can supply them; do not assume such an interface already exists.
- **Execute test:** explicitly submit the resolved typed event through the shared engine when the creator chooses to execute. Show committed or refused results, relevant player output and separate permitted author diagnostics. No hidden direct mutation, fabricated observation or automatic execution just because a phrase was recognized.

An actual player preview uses only the shared player-facing resolver and outcome. Never fill missing visibility data from the author's graph. For a hypothetical state, use labelled, valid setup fixtures or a reachable event sequence; do not claim an arbitrary hypothetical situation is reachable gameplay.

Support a repeatable command corpus with a seed, starting revision or valid checkpoint, expected resolution/outcome and optional expected player text or state assertions. Test accepted, refused, read-only, unknown, ambiguous, hidden, repeated, reversed and terminal commands. Exact reproducibility and trace management belong to KDD-13.

### 6. Languages, source fidelity and bounds

The vocabulary belongs to the author. Permit authored Unicode text and explicitly supported normalization; do not treat English articles, verb forms, punctuation or word order as universal. The current adapter documents lowercase/whitespace normalization, not automatic spelling correction, full case folding, Unicode canonical normalization, punctuation removal or translation. Preserve actual normalization, input limits, reserved commands and control-character sanitization. Show the normalized input when useful to an author.

Localization and language-specific grammar conveniences require separate evidence and design; no promise of automatic translation, morphology or universal multilingual recognition. Creators may author different supported vocabularies in the same documented grammar where possible.

Use the current schema and selected admission profile. Display compile-time resource usage separately from runtime per-command work; use the exact shared validation/reporting results, not static UI estimates advertised as authoritative. Pattern slot counts, groups, optionals, effective expansion, diagnostic fan-out, bytes, nodes and match work remain bounded by the shared implementation. No new budget or default admission change.

Preserve valid exact and factored grammar, explicit restrictions and unsupported advanced constructs during open/save under KDD-08. Visual grammar metadata must not affect compiled world or text behaviour. Direct authoring remains available; no silent conversion of exact routes to patterns, removal of uncommon wording or parser-specific mutation of the world source.

### 7. Shared interpreter, accessible creation and independence

Studio, CLI, Reader where applicable and optional MCP use the same documented text semantics and appropriate reviewed shared toolchain. Studio does not maintain its own natural-language runtime. An optional assistant may suggest vocabulary or grammar edits outside runtime, with creator review, but the world resolves commands deterministically without a model, network, account or cloud service.

Provide equivalent structured, keyboard-accessible workflows for adding vocabulary, binding slots, changing constraints, examining precedence, navigating errors and testing phrases. No mandatory drag-and-drop or colour-only distinction. Keep ordinary authoring free and offline. A world need not use natural-language-shaped commands at all; supported typed affordances remain a legitimate interface.

## Proposed acceptance contract

Use original, licence-compatible synthetic fixtures; keep private adventure grammar, transcripts and player data in their proper repositories.

1. **Independent author trial:** create a small original world and author a reusable verb group, entity aliases, an optional token, two typed slots, an exact route, a read-only command and authored clarification without writing JSON or using AI. Validate and playtest locally. Record time, completion and diagnostic recovery; no universal learning-time claim.
2. **Factorization and fidelity:** compare a finite exact-route corpus with an equivalent factored grammar across relevant Observations. Compare actual typed events, ordered bindings, read outputs, ambiguity, unknown and fallback behavior, and demonstrate measured route/byte/budget effects. Preserve non-equivalent exact routes; factoring is not automatically correct.
3. **Binding and locality:** test same spelling for different entities, fixed bindings, match-only slots, scoped EntityList resolution, PropertyList-only data, allowed/excluded entities and ordered pairs. Reject missing or incompatible bindings. Verify that visible but ineligible and unadvertised but eligible actions retain their distinct meanings.
4. **Precedence:** exercise primary exact/pattern/read/selector collisions, identical event deduplication, distinct ambiguity, visible fallback, hidden primary targets, literal-first and capture-first diagnostics. Verify exact shared semantics, including no fallback or partial execution after ambiguous or budget-exhausted resolution.
5. **Observation boundary:** compare player-visible outcomes in worlds differing only in hidden entities or hidden lexicon entries. Ensure no unauthorized IDs, hints, counts, labels, suggestions or changed ambiguity are exposed. Author-only diagnostics remain separate; text echoes reflect only the supported normalized input without recursive interpolation.
6. **Read-only and execution:** capture exact state, committed step and RNG before and after read-only, diagnostic, unknown, ambiguous and resolve-only tests; assert no mutation. Execute accepted typed events separately and test guard refusal, rollback, success and post-ending behaviour using the real engine/interpreter.
7. **Bounds and language:** test Unicode and documented normalization, explicit optional tokens, reserved inputs, control characters, byte limits, expansion/work exhaustion and strict schema errors. Display correct validation diagnostics and actual reports. No hidden cap increase, silent guessed interpretation or precision loss.
8. **Source round-trip:** open externally authored grammar with unsupported valid constructs, make one supported edit, and preserve other semantics, bindings and source ownership. No-op editing leaves source bytes unchanged; visual metadata does not affect resolution. Validate/replay through CLI at the same pinned toolchain/profile.
9. **Accessible and scalable authoring:** complete vocabulary, grammar, diagnostic and phrase-testing workflows without a graphical canvas or dragging. Measure representative dense original grammar editing, search, validation and bounded preview on declared hosts. Report actual work and memory; set concrete UI targets only after evidence.
10. **Shared offline execution:** compare Studio resolve/playtest outcomes with CLI and, once qualified, the shared interpreter used by Reader and optional MCP. No second parser, model requirement or network dependency. Record exact revisions, profile, seed and corpus.

## Rejected alternatives

- Flat enumeration as the only authoring model: expensive and fragile; retain exact routes alongside composition.
- Automatic fuzzy, probabilistic or LLM-based action execution: unpredictable and incompatible with authored deterministic resolution; optional external suggestions are not runtime.
- Silent priority or hidden-target completion: obscures ambiguity and risks information leaks.
- Treating grammar scope as Core eligibility, diagnostics as arbitrary action arguments, or read-only commands as committed gameplay: changes existing semantics.
- Exhaustive combinatorial preview or unreviewed grammar rewriting: risks resource growth and fidelity loss.
- Separate Studio-only parser or format: violates the shared Workshop and source-sovereignty decisions.

## Open decisions

- Exact visual notation, workflow, diagnostic provenance and safe resolve-only API shape; validate against shared interpreter capabilities.
- Reusable vocabulary distribution and versioning (KDD-14), deterministic regression workflow (KDD-13), accessible interaction (KDD-16), optional assisted editing (KDD-17), and platform/framework (KDD-18).
- Any additional bounded input semantics, localization support or generic grammar conveniences require distinct requirements, evidence and review.

**Non-authorisation:** KDD-12 records the agreed direction, not implementation approval, a new interpreter, new Core features, arbitrary free-text action arguments, budget changes, framework choice, schema/format freeze, Reader promotion or a release milestone change.
