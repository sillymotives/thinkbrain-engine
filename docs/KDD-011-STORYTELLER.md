# KDD-11: The Storyteller

**Date:** 14 December 2026  
**Status:** Owner-endorsed design direction; detailed acceptance contract proposed for independent review.  
**Depends on:** [KDD-08: The Sovereign Creator](KDD-008-SOVEREIGN-CREATOR.md), [KDD-09: The Cartographer](KDD-009-CARTOGRAPHER.md), [KDD-10: The Architect](KDD-010-ARCHITECT.md) (drafts #94–#96).  
**Scope:** Studio's prose, character, dialogue, narrative continuity, presentation and media authoring surfaces.  
**Decision owner:** Duncan.

## Context

A ThinkBrain world is a system of authored state and consequences. Its narrative can describe what the world is, what has happened, what a participant knows, and how the world responds. A conventional branching dialogue tree can be useful for a particular conversation, but it is neither a sufficient model of systemic narrative nor a requirement for all worlds.

Core already provides conditional text variants and fallbacks, validated plain-text slots, ordered actions and effects, authored refusal, read-only views, endings, deterministic random choices and transactional media cues. Author-declared properties, relations and bounded records/history can represent changing context. The Workshop and external text adapter provide the associated authoring and input surfaces. These capabilities can support responsive writing without requiring AI inference or a second narrative runtime.

References: [Core authoring guide](WORLD-CORE-AUTHORING-GUIDE.md), [Workshop authoring guide](WORKSHOP-AUTHORING-GUIDE.md), [Core architecture](ADR-002-WORLD-CORE-ARCHITECTURE.md), [Creator checkpoints](CREATOR-CHECKPOINTS.md), [Revision journal](M3A2B-JOURNAL-PRESET.md), [Text adapter](TEXT-ADAPTER-EXP1.md).

## Decision

**Don't merely write what happens next. Write how the world responds to what has happened.**

Studio should allow creators to write naturally, attach explicit conditions and consequences, and understand when and why their prose appears. A writer need not construct a graph or write JSON to create a straightforward conversation, description or scene. Advanced composition uses the same typed declarative language defined by KDD-10.

### 1. Prose first, logic when needed

Provide a comfortable writing surface for authored descriptions, dialogue, observations, responses, refusals and endings, with stable links to their source declarations and relevant entities. An author can write a simple line first and progressively add conditional variants, fallbacks, bounded slot references, or explicitly authored consequences.

Offer a readable prose view alongside the precise rule/variant structure. Editing text must not implicitly alter its conditions, effect sequence, visibility, selection order, or transaction semantics. An ordinary line, a conditional line and a state-changing dialogue action are distinct constructs; show which is being authored.

Preserve intentional line breaks, Unicode, punctuation, repeated lines and meaningful authoring order. Text escaping and template-slot syntax must remain inspectable; do not silently reinterpret literal braces or insert unvalidated placeholders. Distinguish raw author text, template expansion and final player-visible rendering. Formatting and writing preferences must not enter gameplay semantics unless an explicit supported source operation does so.

The editor must respect the actual text representation supported by the selected schema. Do not promise rich markup, arbitrary scripts, interactive HTML, localization overlays or new formatting tokens merely because the writing UI can display them. Unsupported valid structures are preserved and remain directly editable under KDD-08.

### 2. Characters and conversations are authored systems

Let creators organize prose around a character, topic, encounter, scene or other author-chosen grouping, using the underlying entity/relationship model rather than imposing a built-in Character kind or universal player singleton. Offer a dialogue workspace that can connect topics, typed actions, conditions, responses and resulting effects. A conversation tree is an optional projection; contextual response matrices, searchable topic lists and structured rule editors must remain available.

Authors can define alternatives based on explicitly modelled circumstances: presence, relevant relationships, known facts, previously committed events, item custody, prior conversation, current goals or other authored state. Offer typed references to existing predicates and reusable effects; do not invent an omniscient dialogue manager, hidden affection meter, automatic personality simulation, or generic long-term memory.

Provide ways to inspect first/repeat responses and authored consequences, including deliberate non-consequences and refusals. A character who is absent must not be treated as present simply because the dialogue exists. Player knowledge, character knowledge and objective world state are distinct where the author models them; Studio must not infer one from another.

Separate a topic's authored content from its player-input routes, visible targets, eligible actions and advertised affordances. A topic may be deliberately undiscovered or an action deliberately unadvertised. Do not expose hidden topics in player prompts or autocomplete merely because the author can see them. KDD-12 owns the visual text/grammar route editor; KDD-10 owns behaviour composition. No mandatory LLM, implicit fuzzy command execution or automatic conversion of a player utterance into a state-changing action.

### 3. Continuity is explicit, bounded and causal

A callback is a response to something the world actually records, not a narrative claim that an event must have occurred. Provide discoverable ways to reference authored properties, relations, discovery flags, records and other supported bounded state, and to define state changes in the appropriate committed action. The creator chooses what matters, who knows it and what follows.

Distinguish:
- Initial authored facts and context.
- Mutable in-session state and authored bounded history.
- Creator-only playtest traces and transcripts (not gameplay state).
- Cross-run/player-profile continuity, only when a separately qualified shared contract exists.

Do not treat the entire transcript, a host command count, a wall clock, or an assistant's conversation history as implicit world memory. Do not promise cross-run knowledge, global event history or persistent achievements beyond supported reviewed capabilities. Keep one-time awards, callbacks, history writes and state changes inside the appropriate transactional or separately qualified persistence boundary. A refused action must not falsely create a remembered event or release a successful consequence.

Creators should be able to inspect which conditions select a line, what state the response needs, which effects can update that state and which facts a player may see. A coverage view may highlight missing fallbacks, overlapping cases, repeated prose or branches not yet exercised. Label static overlap analysis, observed test coverage and proven reachability differently. Do not silently delete a branch, flatten an ordered response, or change the story because a warning is shown.

### 4. Explicit evaluation and real previews

Reuse KDD-10's rules about typed parameters, eligibility, discovery, first-match selection, ordered effects, triggers, ending precedence and transaction boundaries. Preserve existing distinctions between ordered and ranked authoring patterns where supported; ranked selection is an authoring pattern over ordered `first_match`, not a Core runtime mode. A variant editor must expose actual condition/selection order and the supported fallback contract; random alternatives use explicit authored bounded seeded mechanisms, not uncontrolled UI randomness.

Distinguish three preview surfaces:
- **Writing preview:** inspect a literal or template with explicitly supplied, clearly labelled hypothetical inputs. This demonstrates possible prose, not actual runtime reachability, event success or a committed world state.
- **Author playtest inspection:** use the selected revision/profile/seed and real shared engine to explain which rules, values and outputs were involved, where an appropriate reviewed diagnostic interface exists.
- **Player preview:** use the actual player-facing observations and outcomes, including visibility, refusal scrubbing, sanitization and supported presentation. Do not fill missing information from hidden author/debug state.

A hypothetical state editor is not a license to inject invalid snapshots or directly mutate a running Session. To reproduce an authored situation, use reachable typed event sequences or explicitly labelled valid test fixtures; do not call synthetic setup a normal playthrough. Debugging and trace navigation are deferred to KDD-13.

Narrative produced by an emit or cue can depend on earlier provisional effects, and is released only with successful commit. Upfront authored refusals and post-mutation/RNG-tainted refusals have different player-facing output rules. Preserve the existing scrubbing and ordering contract. A read-only view or text-adapter observation must not update history, advance a turn or consume RNG merely by being previewed. Ending narrative comes from the actual selected ending.

### 5. Presentation and media are authored, host-delivered

Let creators associate appropriate local, creator-controlled assets with authored presentation and supported media cues. Media is optional as a creation surface; a text-only world is fully legitimate. Core emits declarative media cues, not filesystem/network operations or player controls. Preview actual playback only through a supported host; an unsupported or missing asset must not be falsely presented as qualified.

Use the existing cue contract (stable asset ID, supported channel, nonempty accessible alternative and existing output limits). Preserve exact committed cue/narrative order, and never play a rolled-back or provisional cue as successful story output. A separate creator asset-preview function may audition a local asset without pretending it was emitted by gameplay.

Provide accessible written alternatives for relevant audio/visual information, and enable text-first playtesting. Do not require sound, colour, animation or visual recognition to understand essential information without an equivalent accessible path. The author is responsible for meaningful alternatives, with editor prompts and validation assistance. The future Reader/package contract determines supported media, offline assets, compatibility and safe decoding. A missing optional media capability may degrade presentation only where the package/host permits it; never silently change puzzle logic, state or required outcomes. Keep author assets, attribution and licences under creator control; no automatic upload, generation or external asset fetching.

### 6. Freedom of expression without a second narrative engine

Prose, variants, state conditions, author-defined knowledge, media associations and reusable narrative components must lower through the documented shared source and compiler. Use existing reusable effects, predicates and documented presets when applicable. An optional future authoring convenience must be proposed and reviewed as a lowering feature, not a privileged story runtime. Preserve author intent and unsupported advanced constructs.

Storyteller organization, visual layouts, writing notes and private drafts are author-side data. Private editorial notes, hidden paths and debug traces do not become player content simply by appearing in Studio. The creator explicitly selects the source that is part of the world; the compiler and package workflow determine what is exported. Do not promise secrecy from someone who obtains the full source or a package's embedded data; player-observation safety is distinct from distribution of author material.

The editor may assist with navigation, repetition, continuity warnings and reviewable external suggestions. Basic writing, validation and playtesting must remain offline, free and independent of any model, account or cloud service. Optional AI-assisted writing is subject to KDD-17, creator consent and explicit review; never silently disclose unpublished material.

## Conceptual lesson: the returning conservator

An original archive world has a conservator and a visitor. The author defines a greeting with a first-meeting condition, a returning-visitor alternative and a fallback. A separate, successful event records that the visitor previously returned a missing seal. A later greeting may acknowledge the returned seal if the conservator's authored knowledge and current presence permit it. The creator can add a reusable courtesy predicate, a repeat response or a media cue using the same shared rule editor.

The writer sees the actual prose and its conditions together. In author preview they can compare hypothetical cases; in real playtest, the acknowledgement appears only if the qualifying event was committed. Refusing to return the seal does not update memory. An absent conservator cannot greet the player through a route that requires local presence. This example is a design illustration, not a new built-in memory primitive or a claim that a particular dialogue preset exists.

## Proposed acceptance contract

Use original, licence-compatible synthetic fixtures; do not expose commercial adventure content or player records.

1. **Independent writer:** author a description, first/repeat conversation, guarded response, explicit refusal and ending with ordinary writing and typed controls, without JSON or AI. Validate and playtest locally. Record completion, friction, diagnostics and recovery rather than promising an arbitrary learning time.
2. **Context and continuity:** create an original encounter with presence, relationship/knowledge state, first/repeat responses and a callback to a committed event. Test ordinary paths, absence, unknown facts, repeats, alternative event order and refusal. Verify that callbacks do not appear without their prerequisites and no unsupported memory is silently invented.
3. **Variants and templates:** exercise overlapping variants, explicit fallback, rule order, bounded slots, Unicode, literal placeholder syntax, text length limits and invalid bindings. Compare compiled output and deterministic traces against independently authored equivalents. Preserve distinct ordered/ranked source patterns and precise authored text. Show diagnostics without silently repairing or reordering prose.
4. **Output and transaction fidelity:** use real Core events involving preceding state changes, narrative, cues, seeded choices, refusal before mutation, refusal after mutation/RNG, budget failure and an ending. Assert correct committed output sequence and rollback; distinguish scrubbed player refusal from author diagnostics. Repeated read-only preview leaves state, step and RNG unchanged.
5. **Preview isolation:** use hidden entities, unadvertised topics, ambiguous targets and restricted facts. Compare player preview directly to the observation/outcome contract. Hypothetical writer preview and author inspection are labelled and cannot mutate a live session or leak through player preview, selectors, accessibility output or default export. Unknown capability fails safely.
6. **History and restore:** use supported bounded state and history, first-time and repeat behaviours, a refusal and a restored checkpoint. Verify deterministic continuation and no duplicated one-time effect. Test any separately qualified profile continuity only against its explicit contract; no implicit transcript memory or cross-run promise.
7. **Media and accessibility:** author an original local asset with a meaningful alternative, ordered cue, text-only path and missing/unsupported optional asset case. Qualify actual playback on the supported host when available, verify that a refusal releases no cue, and ensure text-only alternatives preserve essential meaning and gameplay. Verify bounded content and safe output; no arbitrary asset URLs or host commands.
8. **Source round-trip:** open externally authored narrative with valid advanced variants or effects not yet visually editable, change one line, and save. Preserve untouched authored structure, references, selection order, source ownership and intended deterministic behaviour. No-op edits preserve bytes; writer/editor metadata does not change the compiled gameplay identity. Direct/raw access and external conflict handling follow KDD-08 and KDD-15.
9. **Accessible workflow and scale:** create, find, edit, compare, bind and diagnose prose and branches using non-graph and keyboard-accessible controls. Do not depend on colour alone. Measure search, editing, validation and preview performance on a representative original dense dialogue corpus without eagerly evaluating all contexts or expanding every possible state combination. Establish target hosts and thresholds from evidence.
10. **Offline independence:** demonstrate writing, local assets, validation, deterministic playtest and supported export with network disabled and no model/account. Compare gameplay and diagnostics with the shared CLI at the same revision/profile. Export gates remain conditional on qualified package/media contracts.

## Trade-offs and rejected alternatives

- **Universal branching dialogue tree:** useful for some conversations, but insufficient for systemic worlds with reusable state and contextual responses.
- **Pure prose editor without visible rule ownership:** comfortable until conditions and effects become untraceable. Prefer progressive disclosure of actual semantics.
- **Automatic character simulation, implicit memory or model-generated runtime dialogue:** incompatible with the selected explicit authored deterministic approach; optional writing assistance remains outside runtime.
- **Omniscient preview or mutable live debugger:** misleading for reachability and unsafe for observation integrity. Keep hypothetical author inputs, committed diagnostics and player output separate.
- **Automatic text correction, flattening or priority normalisation:** can change authored voice or meaning. Propose changes explicitly and preserve fidelity.
- **Media-first or mandatory cloud authoring:** conflicts with creator independence, accessibility and portability.

## Open decisions

- Exact writing workspace, source anchors, narrative organization and preview interactions; prototype with actual writers.
- Whether reusable dialogue conveniences need further documented lowering, established through representative authoring workloads and independent review.
- Detailed grammar/topic editing (KDD-12), playtesting and diagnostics (KDD-13), reusable components (KDD-14), persistence/recovery (KDD-15), accessibility (KDD-16), optional AI/MCP (KDD-17), platform and technology (KDD-18).
- Localization, supported presentation styles, media format/host capabilities, package asset contract and persistent profile continuity remain separate product and technical decisions.

**Non-authorisation:** KDD-11 records the agreed design direction and proposed acceptance criteria. It does not start Studio implementation, establish a universal dialogue or character runtime, add Core operations or schemas, freeze formats, change budgets, enable cross-run persistence, choose a framework, commit to a media host, or modify Reader, adventure or release milestones.
