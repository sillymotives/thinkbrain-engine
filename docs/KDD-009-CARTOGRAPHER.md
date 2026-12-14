# KDD-09: The Cartographer

**Date:** 14 December 2026  
**Status:** Owner-endorsed design direction; technical acceptance contract proposed for independent review.  
**Depends on:** [KDD-08: The Sovereign Creator](KDD-008-SOVEREIGN-CREATOR.md) (draft PR #94).  
**Scope:** ThinkBrain Studio's structural visualisation, navigation and world editing.  
**Decision owner:** Duncan.

## Context

ThinkBrain Core has no built-in geography or genre. Entity kinds, typed properties and relations give a world its structure. Spatial authoring is an optional lowering preset: rooms and directed exits produce ordinary Core declarations, with explicit reverse exits and separate discovery and eligibility predicates. Multiple spatial instances need not share one player or location system. Raw Core and other presets can coexist.

An editor that assumes every world consists of rooms or a branching story would artificially narrow the authoring model. Equally, one universal graph showing every entity, edge, predicate and rule would overwhelm creators, particularly in large knowledge worlds.

References: [ADR-002](ADR-002-WORLD-CORE-ARCHITECTURE.md), [Spatial authoring](M3A1-SPATIAL-AUTHORING.md), [Relation integrity](M3A1B-RELATION-INTEGRITY.md), [Workshop authoring guide](WORKSHOP-AUTHORING-GUIDE.md), [Roadmap](ROADMAP.md).

## Decision

**The map is a view of the world, not the world itself.**

### 1. One world, multiple perspectives

Provide composable author-facing projections over the same authoritative source, not separate world formats or rules engines. A spatial map, social network, ownership graph, knowledge graph and list/table view are examples, not hard-coded genres or a mandatory set of views for every project.

A perspective can select kinds, relation types, relevant properties and filters. Creators can save several perspectives and switch or compare them while retaining stable source identity. A view may collapse a multi-entity structure into a labelled visual shorthand (for example, a spatial exit entity represented by an arrow between rooms) if it can resolve back to the actual declarations and does not conceal the meaning of a semantic edit.

A world without spatial entities, a player singleton or even a story is a valid world. No mandatory coordinates, implicit containment, mandatory map, universal room model or new Core graph subsystem.

### 2. Layout is not semantics

Canvas coordinates, zoom, grouping, expanded/collapsed nodes, colours, annotations and visual filters are editor metadata by default. They must not change world behaviour, source identity, compiled world digest, grammar or deterministic replay. Merely moving a room must never move a character or create a new exit.

An explicit semantic operation may edit authoritative source: create an entity, add or remove a typed relation, edit an initial property or initial relation, or change a spatial preset's exit. Show the intended operation, affected source declarations and meaningful consequences; preserve unrelated data. Distinguish source authoring from editing a visual arrangement. A connection gesture must not silently establish a reverse edge, invent a relation type or replace an existing edge without appropriate explicit confirmation.

Do not assume containment follows the visual nesting of a node. Where a world defines a containment relation, moving an item between containers is a specific source edit respecting endpoint kinds, cardinality and initial-state invariants. A declared mutable relation can change at runtime through ordinary Core rules; editing the initial source is not the same operation as executing such a rule.

### 3. Typed, source-aware editing

Display direction, relation type, endpoint constraints, cardinality, symmetry and runtime mutability when relevant. These are declared semantics, not conventions inferred from kind names or arrow styles. For symmetric relations, a single visual connection represents one semantic edge, not two independently authored edges. For one-to-one and many-to-one relations, indicate conflicts or replacement consequences rather than hiding them.

Use stable authored IDs for selection, reference resolution and navigation; labels need not be unique. Rename/display-name changes, stable-ID changes, deletion and reference repair are different operations. Preview or refuse unsafe destructive edits, including broken references, and do not silently remap IDs.

Distinguish directly authored declarations, preset-derived declarations and explicit replacements. Navigate from a visual projection to its authoritative source owner. Prefer editing the applicable preset field when supported. Explicit replacement must follow the compiler's existing owner/section/ID rules, including ordering constraints. Do not flatten a preset, write to lowered Core as though it were authoritative source, or invent a replacement mechanism for initial relation tuples. Unsupported edits should be read-only or use the direct authoring path under KDD-08.

The compiler and shared authoring tools remain the authority on validation. The editor may warn or reject an invalid edit locally, and may allow clearly marked invalid drafts for repair, but cannot certify an invalid world or override engine constraints. Partial views must not imply a hidden or filtered reference is absent.

### 4. Separate authoring, simulation and player perspectives

- **Authoring:** the authored initial state, structural declarations, conditions, hidden entities and source provenance. This is the creator's model, not a running session.
- **Live simulation (author/debug):** a separately identified, pinned playtest session's committed state and relevant changes after actions. Inspection is read-only, does not advance turns or RNG, and does not edit the source. Pending/refused effects must not appear as committed changes. Debug data is privileged author information, clearly marked and kept outside player observation and distributable runtime data. Implement only through an appropriate bounded, reviewed diagnostic interface; no assumptions that the current public API exposes all desired internal state.
- **Player preview:** render only information actually exposed by the selected session's player-facing Observation and supported host presentation contract. The existence of author/debug data, hidden IDs, hidden relation counts, unadvertised exits or failed/filtered graph queries must not leak via nodes, edges, labels, autocomplete, layout or placeholders. If the observation does not supply enough information for a player-facing graph, use a limited observation-backed view or omit the graph; never query private state to fill it in.

These perspectives must be visibly distinct. Changes to authored source require an explicit rebuild and selection of the new revision; do not silently hot-patch an existing session or migrate its snapshots. Live debugging tools, replay and detailed diagnostics belong to KDD-13. A debug graph is not a new player-facing knowledge-query feature or an approval of KDD-07.

### 5. Scale through focus rather than infinite canvases

Use searchable entity/relation lists, filters, bounded neighbourhood expansion, collapsible visual collections, progressive rendering and selection-focused inspectors. Do not require rendering every node/edge or eagerly materialising every possible relation or action binding to edit a large world. Distinguish hidden-by-filter, not-yet-loaded and absent data.

Provide a meaningful non-graph path for every essential authoring operation: structured lists/tables, searchable references, keyboard navigation and labelled controls that do not depend on colour or spatial arrangement. A graph is an aid to reasoning, not a prerequisite for creation. Detailed accessibility and interaction requirements belong to KDD-16.

Maintain view-local layout against stable IDs where possible across external changes and reloads. Removed entities and conflicting revisions are reconciled explicitly; editor metadata never restores deleted gameplay data. Apply KDD-08's preservation and conflict rules, and defer the exact metadata file layout and recovery strategy to KDD-15.

## Proposed acceptance contract

These are observable design/prototype tests, not a framework choice or implementation commitment. Use original synthetic fixtures; keep proprietary adventures and player records private.

1. **Spatial projection:** create a small original world with a one-way passage, separately authored reverse exit, hidden route, visible-but-blocked route, independent spatial instance, item custody and a preset replacement. Inspect source ownership, correct directionality and guard/discovery distinction; edit only the intended declaration. Check the compiled output, replay, refusal rollback and observations using the shared engine.
2. **Non-spatial projection:** create a world of concepts, claims or affiliations with no room/player assumption. Use directed and symmetric relations, typed endpoints and distinct kinds; show the same entities through different saved perspectives and through the structured editor. No Core or genre-specific schema changes.
3. **Layout invariance:** rearrange nodes, collapse groups, change a perspective's filters and reopen the project. Source bytes remain unchanged for layout-only operations; compiled digest, grammar, replay and package gameplay content remain equivalent at the same pinned toolchain/profile. Layout changes do not become runtime data. A deliberate semantic edit has an expected, reviewable delta and does not discard unrelated authored structures.
4. **Relation integrity:** attempt mismatched kinds, one-to-one occupancy conflicts, many-to-one replacement, symmetric duplication, immutable/mutable confusion, duplicate names, stable-ID changes, deletion with references and unsupported preset-derived edits. Confirm appropriate preview, validation/refusal or explicit repair; no silent edits or unintended reverse links.
5. **External changes:** change, add, rename or remove an entity externally while perspectives and unsaved edits are open. Detect stale revisions, preserve recoverable work and unaffected layouts, and present conflicts without resurrecting deleted source. Test generated declarations that change after preset edits.
6. **Committed live state:** run a pinned deterministic playtest; show a committed custody/location change, an ordinary refusal and a failed transaction. Read-only repeated inspection leaves step, RNG and state unchanged. No provisional state is labelled committed. Authoring source remains unchanged and a source revision cannot silently replace the active session.
7. **Player boundary:** use hidden entities, unadvertised routes, visibility conditions, ambiguous labels and refusal paths. Test that player preview contains only observation-authorised information, including indirect exposure through filters, counts, graph layout and accessibility output. If no safe graph projection can be formed, degrade explicitly to ordinary observation.
8. **Large worlds:** use a generated original sparse graph and a denser graph representative of the existing knowledge-workload objective. Record actual node/edge counts, visible subset, open/search/expand/edit latency, peak and retained memory, and repeated perspective-switch behaviour on a declared host. Demonstrate bounded focused exploration and no uncontrolled growth. Select practical performance targets after measuring; no new world-size promise, engine budget or admission change.
9. **Equivalent accessibility:** complete representative graph creation, relationship editing, filtering, source navigation, conflict repair and inspection with keyboard and a non-canvas interface. Do not require dragging, colour recognition or visual graph interpretation to author the world.

## Trade-offs and rejected alternatives

- **Universal room map:** easy to understand for a particular adventure genre, but inappropriate as the authoritative model.
- **One global node canvas:** attractive in small demos; unmanageable in dense or large projects. Prefer focused projections and structural inspection.
- **Auto-inferred semantics from layout:** convenient but changes the world unpredictably. Require explicit source operations.
- **Two independent graph and source models:** creates round-trip loss and behavioural drift. A projection is derived, even where visual shorthand is useful.
- **Live mutable debugger or omniscient player map:** breaks the observation and transaction boundaries. Keep debug inspection privileged and read-only; use player observations for player preview.
- **Graph-only editing:** excludes creators who cannot or do not want to use a canvas. Preserve equivalent structured editing.

## Open decisions

- The exact representation of perspectives, project metadata, visual groupings and persisted layout.
- Which initial visual editor surfaces provide the highest value and how to handle source-location mapping for generated declarations.
- A bounded author-only committed-state inspection interface, if needed; evaluate against actual playtest and security requirements.
- Concrete performance targets, host support and GUI framework.
- Later KDDs: KDD-10 The Architect (visual logic and behaviour), KDD-13 The Pathfinder (playtest/debug), KDD-15 The Lifeboat (persistence/conflicts), KDD-16 The Open Workshop (accessibility), KDD-18 The Vessel (technology).

**Non-authorisation:** KDD-09 records the agreed direction, with proposed acceptance requirements for crew review. It does not authorise Studio implementation, a new runtime or schema, Core changes, graph-query capabilities, budget increases, public format freeze, a product repository, or a change to Reader/launch milestones.
