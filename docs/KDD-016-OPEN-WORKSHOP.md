# KDD-16: The Open Workshop

**Date:** 14 December 2026  
**Status:** Owner-endorsed design direction; detailed acceptance contract proposed for independent review.  
**Depends on:** KDD-08 through KDD-15 (drafts #94–#101).  
**Scope:** Studio's accessibility, usability, progressive complexity, learning environment and independent creator qualification.  
**Delivery phase:** Studio V1. Each capability's accessibility contract applies when that capability is delivered; see [KDD-08 delivery phasing](KDD-008-SOVEREIGN-CREATOR.md#delivery-phasing-and-v1-cutline).  
**Decision owner:** Duncan.

## Context

A powerful authoring language is not sufficient if ordinary creators cannot understand it or if visual editing excludes people who cannot comfortably use a canvas. The preceding KDDs establish a shared source model, visual declarative programming, prose and grammar editing, automated testing, reusable components and project recovery. Those capabilities should be available through an approachable, accessible interface rather than reserved for experts or for people who use a mouse.

The Workshop already has documented CLI authoring, validation and playtesting, and the roadmap calls for independent author trials under Stranger's Quill. Studio should build on those principles. It must not claim that a graphical editor, accessible host implementation or training curriculum has already been qualified.

References: [Roadmap](ROADMAP.md), [Workshop guide](WORKSHOP-AUTHORING-GUIDE.md), [KDD-08](KDD-008-SOVEREIGN-CREATOR.md), [KDD-09](KDD-009-CARTOGRAPHER.md), [KDD-10](KDD-010-ARCHITECT.md), [KDD-13](KDD-013-PATHFINDER.md), [KDD-15](KDD-015-LIFEBOAT.md).

## Decision

**Complexity should be available, not compulsory.**

Design accessibility and independent usability into Studio's initial usable creation workflow, not as post-release remediation. Creators must be able to learn, create, inspect, test, recover and share supported worlds without having to know a conventional programming language, rely on a visual graph, use AI, or obtain a paid service. No artificial reduction of authoring power for people using an accessible interaction mode.

### 1. One workshop, progressive complexity

Offer increasingly detailed presentations of the same authoritative source. A guided view can expose names, descriptions, familiar behaviours and meaningful defaults; detailed views can expose types, bounds, relationships, ordered rules and reusable parameters; direct authoring can expose the actual declarative structures.

These are presentations, not separate world formats, product editions or permanent creator skill levels. Moving between them does not rewrite, simplify, flatten, migrate or deactivate source. An advanced declaration not yet visually editable must remain preserved and accurately identified, with a usable direct or read-only alternative under KDD-08. Do not imply full visual coverage when the current editor cannot provide it.

Defaults and guided operations must have inspectable meanings. Show consequential choices, such as ordered rules, transaction boundaries, rejection versus clamping, source ownership and unsupported behaviours, when they matter. Do not hide information necessary to avoid a destructive or semantically different edit.

### 2. Accessible alternatives are first-class

Every essential supported creator operation must have a structured alternative to a spatial canvas or drag gesture. This includes entity/relationship editing, block construction and nesting, ordered rule editing, grammar, prose, component binding, test assertions, diagnostics, revision comparison, recovery and export.

Provide keyboard-operable navigation and actions, visible focus, sensible focus order and restoration, named controls, meaningful headings and structured relationships. The applicable native accessibility APIs or web accessibility semantics must expose state, labels, errors, changes and interaction roles to assistive technologies. Do not rely on decorative text labels drawn inside an inaccessible canvas.

Colour, icon, position, sound, animation and visual shape must not be the sole carriers of essential information. Use explicit labels and structural descriptions for type, order, selection, errors, graph edges and test outcomes. Support adjustable text sizing and usable reflow or scrolling, adequate contrast, reduced motion and platform accessibility preferences where supported. Avoid compulsory timed interactions, precision pointing, mouse-only hover or undiscoverable gesture requirements.

A graph can enhance understanding but cannot be required to perform an essential action. A structured editor must preserve equivalent source semantics, including direction, typed bindings, nested conditions and meaningful ordering. Screen-reader output must distinguish author-only diagnostics from player-facing material; accessibility metadata must not leak hidden player information.

### 3. Find and understand the work

Provide searchable commands, entities, declarations, behaviours and relevant references. Use stable identifiers internally and show human-readable names, kind and sufficient context to distinguish duplicates. Support structured navigation to source, related declarations, applicable tests and diagnostic locations.

Provide contextual explanations, examples and terminology that progressively reveal technical meaning. Prefer a plain-language explanation with an inspectable exact diagnostic code and source location where reliably available. Do not hide unresolved errors, silently repair source or treat a successful compile as proof of gameplay correctness. The "Why didn't this happen?" path in [KDD-13 §5](KDD-013-PATHFINDER.md#5-diagnostics-coverage-and-navigation) is a novice's first entry point from a player-facing refusal to author diagnostics.

Use consistent vocabulary and interaction patterns across Studio's workbenches. Shared authoring operations, validation and execution remain authoritative. A tooltip or tutorial must not invent behaviour absent from the underlying schema.

Allow creators to arrange, resize, close or restore workspaces within qualified host capabilities. Layout preferences are editor metadata only. Search and navigation should remain usable for large representative worlds without rendering every node, block or reference at once.

### 4. Learn by creating

Provide optional, locally available lessons and runnable examples. Do not make a tutorial, account, questionnaire, model or competency gate a prerequisite for opening an empty project. A creator can skip lessons, revisit them, inspect example source and adapt their own copy.

Proposed first lessons:

| Lesson | Transferable concept |
| --- | --- |
| Create a room or knowledge concept | Entities, kinds and properties |
| Build a locked door or conditional access rule | State, conditions and explicit refusal |
| Give an item to another entity | Typed relationships and effects |
| Write a responsive conversation | Contextual narrative and authored knowledge |
| Teach the world a phrase | Vocabulary, typed slots and ambiguity |
| Build a simple shop or resource exchange | Arithmetic, bounds and atomic transactions |
| Find and repair a defect | Assertions, deterministic replay and automated exploration |
| Reuse a mechanic | Parameters, composition and inherited tests |
| Recover from an experiment | Undo, named revisions and backup |

These are original, licence-compatible examples, not hardcoded genre subsystems. At least one learning path must demonstrate a non-spatial world so the examples do not accidentally imply every creator needs rooms, characters, combat or a victory condition.

Lessons should produce inspectable editable source, use the actual shared tools and demonstrate real validation and playtesting. Avoid mocked success indicators or hidden solution scripts. Explain why a test failed and how to repair a condition, not just how to reproduce a tutorial's clicks. Example projects should be copyable and usable independently of the lesson.

### 5. Usability, confidence and recovery

Keep ordinary creation, saving, testing and recovery actions straightforward. Explain what is selected, which revision is being edited or tested, and whether work is unsaved, persisted, invalid, compiled, qualified or exported. Do not conflate these statuses.

Provide actionable errors, bounded progress reporting and cancellation for supported expensive operations. Do not leave a creator unable to distinguish a blocked operation from an active search or failed save. Preserve work and applicable recovery data under KDD-15. Reviewable warnings and confirmations should accompany consequential changes without making routine safe edits unnecessarily burdensome.

Allow incomplete or invalid drafts to be retained for repair. Do not force creators to pass validation simply to save their work. Safe output and release boundaries still apply.

### 6. Independent creator and accessibility qualification

Evaluate usability with people independent of engine development, including creators who are unfamiliar with programming and people using the supported accessibility workflows. Automated accessibility checks, simulated input and agent author trials provide useful supplemental evidence but do not replace human accessibility and usability evaluation.

Define a Studio-specific Stranger's Quill exercise: an independent creator builds and tests an original world using only the delivered Studio, local documentation and examples, with no engine-author coaching and no mandatory AI. Record task completion, misunderstandings, time and recovery friction; distinguish a confusing design from missing engine capabilities. Do not claim a universal learning time or that a successful trial proves accessibility for every disability.

Qualify actual supported platform/assistive-technology combinations and document gaps honestly. The owner-selected accessibility target is WCAG 2.2 AA, interpreted for a desktop application ([KDD-18](KDD-018-VESSEL.md)). Establish a concrete accessibility target and applicable standards/version during technology selection and qualification; this decision does not claim conformance to any standard. Treat accessibility failures blocking essential creator operations as release blockers for the declared supported workflow, not as cosmetic issues.

### 7. Shared, free and independent authoring

Guided, detailed, source and accessible structured editing must operate over the same documented Workshop, not alternative gameplay semantics. A creator who changes interface, device or assistant should not be required to change world format. CLI and future MCP are complementary doors, not excuses for an inaccessible Studio operation.

Basic creation, validation, automated testing, recovery and supported export remain free and offline. Optional cloud or AI assistance is separately governed by KDD-17. No mandatory telemetry, sign-in, paid Reader, marketplace or external course.

## Proposed acceptance contract

Use original, licence-compatible synthetic projects. Do not include commercial adventure source or private player data in public examples.

1. **Independent novice trial:** a human creator unfamiliar with the engine creates a small world with typed entities, a conditional interaction, narrative and a terminal or other explicit goal; adds a regression assertion and runs local tests without writing JSON or receiving engine-author coaching. Record actual completion, friction and recovery.
2. **Progressive detail:** inspect and edit the same authored entity, condition and action through supported guided/detailed/source presentations. Verify identical source identity on presentation-only changes, correct explicit source deltas, and preservation of unsupported advanced declarations. Never require a format migration to reveal detail.
3. **Keyboard-only workflow:** create and navigate entities and relationships, construct/reorder nested logic, edit prose and grammar, run tests, inspect diagnostics, import a supported component (in V1, copy a starter template), resolve a conflict and restore/export a project without mouse or drag dependence. Verify usable focus and keyboard escape paths.
4. **Assistive-technology workflow:** exercise equivalent structured operations on the declared supported platform with actual assistive technology and independent human evaluation where practical. Verify control names, roles, state, ordering, announcements, error navigation and separation of player/author information. Record failures and untested combinations.
5. **Visual and sensory adaptability:** exercise supported text scaling, window sizes, contrast/theme settings, reduced motion and non-colour status indicators. Essential controls and information remain available without clipping, hidden mandatory controls or sound-only signals. Qualify accessible media alternatives in the appropriate host.
6. **Learning materials:** independently follow optional lessons offline, inspect and copy source, skip/revisit a lesson, and adapt an example beyond its original scenario. Demonstrate a non-spatial world and use actual compiler, interpreter and test results. Documentation and examples match the delivered toolchain.
7. **Diagnostics and recovery:** encounter deliberately invalid input, incompatible component mapping, a failed test, storage failure or external-edit conflict. Observe accurate status and plain-language remediation, navigate to source when supported, preserve recoverable work and distinguish saved invalid drafts from qualified builds.
8. **Scale and search:** navigate and edit a representative larger original world using search and structured views without a global canvas. Measure responsiveness and resource use on declared host hardware; choose practical targets based on evidence. No unbounded UI materialization or new engine limits.
9. **Shared offline equivalence:** validate and replay the same supported authored revision through Studio and the documented headless toolchain. Complete basic authoring and supported export without network, account, AI or paid product. Confirm that workspace preferences and accessibility settings do not alter gameplay identity.
10. **Release evidence:** document the exact version, host/assistive technology, tasks, observed outcomes, remaining blockers, untested combinations and independent reviewer conclusions. Do not substitute automatic audit scores for actual accessible task completion.

## Rejected alternatives

- Separate beginner and expert authoring formats: creates migration barriers and limits progression.
- A graph-only or drag-only editor: excludes creators from essential operations.
- Accessibility as late cosmetic polish: makes fundamental interaction problems expensive to repair.
- Mandatory tutorials, AI or accounts: prevents independent learning and creation.
- Hidden automatic repair or simplification: undermines source sovereignty and teaches incorrect semantics.
- Treating automated checks or one successful author trial as proof of universal accessibility: overstates evidence.

## Open decisions

- Exact interaction design, vocabulary, workspace customization and lesson order, based on independent usability evidence.
- Accessibility standards/targets, supported platform and assistive-technology matrix, localization and practical host requirements, coordinated with KDD-18.
- The smallest useful initial editor coverage consistent with source preservation and accessible alternatives.
- Shared diagnostic mapping and long-operation/cancellation interfaces.
- Optional external assistance and permissions (KDD-17).

**Non-authorisation:** KDD-16 records the agreed direction and proposed acceptance criteria. It does not authorize Studio implementation, select a framework or platform, claim accessibility conformance, freeze formats, change engine limits or modify Reader/launch milestones.
