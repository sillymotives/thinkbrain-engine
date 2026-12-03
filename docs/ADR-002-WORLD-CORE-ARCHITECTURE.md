# ADR-002: Next-Generation ThinkBrain World Core Architecture

**Status:** Accepted — Implemented and qualified in Stage 2 (merged via [PR #5](https://github.com/sillymotives/thinkbrain-rust/pull/5) at `c4403ce` / `main` `e59c42a`, 3 December 2026). The experimental JSON schemas (`thinkbrain-core-exp-0`, `thinkbrain-snapshot-exp-0`) remain unfrozen pending M1–M3 validation.  
**Scope:** Core runtime primitives, transactional semantics, observation contract, snapshot invariants, and three micro-scenario specifications.  
**Historical note:** Original Stage 1 draft branch `docs/adr-002-world-core` (`048bc2a`, PR #4) and frozen R1a prototype branch `feat/rust-002-first-nail` (`8f89539`, PR #3) are preserved in git history as superseded design and experimental evidence.

---

## 1. Context and Architectural Goal

R1a (`RUST-002 / The First Nail`) successfully validated the Rust toolchain (`1.100.1`), SHA-256 Git CI, SplitMix64 reference parity, strict bounded JSON parsing, and a compact desktop CLI footprint (`545 KiB` raw / `263 KiB` gzip).

Review of R1a also exposed structural inheritance from Python's `declarative-story-v2`:
- `GameState` hardcoded spatial concepts (`current_room`, `inventory`, `room_items`, `visited_rooms`).
- Flags, resources, and exit states lived in separate specialized buckets.
- `StoryV2` exposed public fields, allowing callers to bypass compiler validation.
- Natural-language parsing leaked into runtime execution (`CustomVerb` re-parsed raw strings; `Take` affordances carried item names rather than stable IDs).
- `observe()` evaluated rules at turn $T$ while `execute()` incremented to $T+1$ first, allowing observation and execution to disagree.

**Guiding principle:** *ThinkBrain should understand the rules of a world, not prescribe what kind of world an author must create.*

We make a **clean break** from `declarative-story-v2` (preserving Errata's intentional gameplay, writing, and endings later through clean conversion rather than permanent v2 runtime compatibility). Our objective is the **smallest expressive, dependable core**—neither a reconstruction of Python's specialist subsystems nor an unrestricted simulation framework.

### What Survives R1a vs. What Is Redesigned

| Component | Disposition |
| --- | --- |
| Pinned Rust toolchain, `#![forbid(unsafe_code)]`, CI (`actions/checkout@v7`) | **Retain** |
| Bit-exact SplitMix64 RNG + lossless `DecimalU64` JSON boundary | **Retain** |
| Strict bounded JSON parser (duplicate-key, depth/node/byte limits) | **Retain, review further** |
| R0 provenance & frozen `corpus_v1` reference vectors | **Retain** |
| Atomic transactional execution guarantees & CLI workflow concept | **Retain** |
| `StoryV2` runtime model, `GameState`, parser/action boundary, v2 schema | **Redesign from scratch** |

---

## 2. Core World Model Primitives

The compiler separates untrusted authoring source (initially an experimental strict JSON schema, **not yet frozen**) from an **opaque `CompiledWorld`**. `CompiledWorld` has no unchecked public constructors or mutable fields; the runtime never knows or cares whether a world came from JSON, TOML, a future Studio, or a compiler lowering preset.

### 2.1 World Identity
Every `CompiledWorld` carries:
- `schema_version`: experimental identifier (`"thinkbrain-core-exp-0"`).
- `world_id`: validated ASCII identifier (`[a-z0-9_]+`).
- `world_digest`: SHA-256 hash over the **canonical compiled representation** (entity schemas, initial state, relations, predicates, actions, triggers, views, endings). Whitespace-only edits in source JSON preserve the digest; any semantic change produces a new digest and causes stale snapshots to fail closed.

### 2.2 Entity Kinds and Typed Properties
Entity kinds (`Location`, `Item`, `Door`, `Actor`, `CivicRecord`, `Witness`, `Claim`, etc.) are **purely structural schemas** declared by the world. The runtime attaches zero built-in spatial or genre behavior to any kind name.

Each kind declares zero or more **typed properties**, all validated at compile time and enforced at runtime (including restoration):

| Property Type | Definition & Invariants |
| --- | --- |
| `bool` | Default `bool`. |
| `int` | Default `i64`, optional `min`/`max` (`min <= default <= max`), explicit `overflow_policy` and `underflow_policy` (`"clamp"` or `"reject"`). Unrecognized policy strings **must fail compilation** (fixing the R1a defect). |
| `enum` | Closed non-empty list of allowed variant identifiers + declared default variant. |
| `text` | Bounded UTF-8 string with declared `max_bytes` limit + default value. |

> **Deliberate simplification (see §7):** We omit a separate `entity_ref` property type. Every link between entities is represented uniformly as a typed **Relation**, preventing dual representations and enabling bidirectional, cardinality-checked lookups.

### 2.3 Typed Relations and Authoritative Containment
A relation schema declares:
- `from_kinds`: non-empty set of declared entity kinds (no inheritance hierarchies).
- `to_kinds`: non-empty set of declared entity kinds.
- `cardinality`:
  - `one_to_one`: at most one outgoing edge per `from` and at most one incoming edge per `to`.
  - `many_to_one`: at most one outgoing edge per `from` (authoritative parent/containment).
  - `many_to_many`: deterministic set of `(from, to)` pairs (no duplicates).
- `symmetric`: optional `bool` (default `false`; permitted **only** on `many_to_many` relations where `from_kinds == to_kinds`). Symmetric relations store and query canonical ordered pairs `(min(a, b), max(a, b))`, so `rel_has(r, a, b) == rel_has(r, b, a)` with zero author duplication.
- `mutable`: `bool` (allows static structural relations such as `door_from`, `door_to`, `made_by`, and `contradicts` to live immutably in `CompiledWorld`, protected against both runtime mutation and snapshot tampering).

**Authoritative containment rule:** Setting a `many_to_one` relation (`set_rel(rel, from, to)`) **atomically replaces** any existing outgoing target for `from`. Moving `brass_key` from `anteroom` to `player` in a single `contained_in` relation makes it structurally impossible for an entity to exist in two containers at once. Not every entity—or every world—needs a containment relation.

### 2.4 Committed World State (`WorldState`)
All mutable session state lives in one deterministic, cloneable structure:
- `step: u64` — committed transition count (starts at `0`; distinct from any authored in-world clock property).
- `rng_seed: u64` and `rng_state: u64` — SplitMix64 state.
- `ended: Option<EndingId>` — set once an ending triggers.
- `props`: deterministic map `(EntityId, PropId) -> Value`.
- `rels`: deterministic store of **mutable relations only**, enforcing declared cardinalities and endpoint kinds. Immutable relations reside solely in `CompiledWorld`.

No hidden caches, trigger latches, or presentation state exist in `WorldState`.

---

## 3. Execution, Events, and Atomic Transactions

### 3.1 Typed Event Boundary (Parser Outside Core)
ThinkBrain Core accepts **only typed, ID-bearing `Event` values**:

```text
Event::PlayerAction {
    action_id: ActionId,
    bindings: BTreeMap<ParamName, EntityId>,
}
```

- Room is reserved in the `Event` enum for future explicit host-supplied events (e.g., `HostTick`), but **only `PlayerAction`** is implemented in Stage 2.
- **No raw command strings or noun resolution exist inside core execution.**
- An optional text-input adapter lives *outside* the core, translating natural language into `Event::PlayerAction` using compiled aliases and discovery-filtered observations, and surfacing ambiguity for player clarification rather than guessing. (Implemented only after the three micro-scenarios prove the core via typed events.)

### 3.2 Pure Named Predicates and Single-Hop Entity References
Where predicates, effects, or templates reference an entity, they accept a bounded `EntityRefExpr`:
- **Literal entity ID** (e.g., `"player"`),
- **Bound parameter** (e.g., `"$door"`), or
- **Single-hop relation target** (`{ "rel_target": "<many_to_one_or_one_to_one_rel>", "of": "<literal_or_param>" }`) — strictly depth 1 (never chained), validated at compile time against the relation's declared `cardinality` and `to_kinds`.

Worlds may declare reusable, parameterized **named predicates** (`predicates`) composed of bounded boolean combinators (`and`, `or`, `not`), entity identity checks (`entity_neq`, `entity_lt` for canonical unordered pair deduplication), property comparisons (`prop_eq`, `prop_cmp`, `prop_eq_prop`), and relation queries (`rel_has`, `same_rel_target`).
- Predicates are strictly pure (no mutations, no RNG, no step changes).
- The compiler constructs a predicate dependency graph and **rejects cycles** at compile time.
- The **exact same predicate evaluator** powers `observe()`, `allow_when`, rule `when`, `triggers`, `endings`, and narrative conditional variants.

### 3.3 Single-Transaction Step Pipeline (`Session::step`)
Given `committed` state at step $T$ and an incoming `Event::PlayerAction`:

1. **Ended check:** If `committed.ended.is_some()`, return `StepOutcome::Refused { code: AlreadyEnded, .. }` without mutating state.
2. **Action & binding validation:** Verify `action_id` exists, all declared parameters are present with no extras, and every bound `EntityId` exists and matches the parameter's declared kind. Failure returns `StepOutcome::InvalidEvent` (no state change).
3. **Attempt eligibility (`allow_when`):** Evaluate `action.allow_when` against `committed` at step $T$ (identical to `observe()`). Previously observed affordances are never treated as authorization, and passing `allow_when` means the action may be **attempted**, not that its rules are guaranteed to commit. If false, return `StepOutcome::Refused { code: NotEligible, .. }` (no state change).
4. **Provisional transaction:** Clone `provisional = committed.clone()`, initialize a shared `ExecutionBudget` (max effect steps, max predicate evaluations, max narrative bytes, max RNG draws), and create an empty `provisional_narrative: Vec<NarrativeBlock>`.
5. **Action rule evaluation:** Evaluate `action.rules` in declared order against `provisional`. The first matching rule executes its bounded effect list:
   - `set_prop(entity_ref, prop, value)` / `copy_prop(from_ref, from_prop, to_ref, to_prop)` — enforces type, bounds, and `max_bytes`.
   - `adjust_int(entity_ref, prop, delta)` — enforces `min`/`max`; `clamp` clamps cleanly, `reject` aborts transaction with `Refusal`.
   - `set_rel(rel, from_ref, to_ref)` / `clear_rel(rel, from_ref, to_ref_opt)` — enforces `mutable == true`, endpoint kinds, and cardinality (single-hop `rel_target` works uniformly here; no special-case move op is needed).
   - `roll_int(entity_ref, prop, min, max)` / `choose_weighted(options)` — explicit, bounded SplitMix64 operations (only place RNG advances).
   - `emit(narrative_template)` — renders text immediately against current `provisional` state and appends to `provisional_narrative`.
   - `reject(code, narrative_template)` — aborts the transaction with a structured semantic refusal (e.g., locked door or non-contradictory claims).
   - *(Note: An intentional adverse gameplay consequence—such as alerting a guard or losing a resource—is an ordinary committed effect, not a `reject`.)*
6. **Post-action triggers (`becomes_true` only):** Evaluate `world.triggers` in **explicit declared order**, **at most once each per transition**, under the same shared budget:
   - Every trigger uses edge-triggered `becomes_true` semantics: it fires iff `eval(trigger.when, committed) == false && eval(trigger.when, provisional) == true`.
   - Later triggers observe earlier provisional changes. No `while_true` triggers, recursive event dispatch, or fixpoint looping exist in Stage 2.
7. **Ending evaluation:** Evaluate `world.endings` in explicit priority order against `provisional`; first matching ending sets `provisional.ended = Some(ending_id)` and emits its ending narrative.
8. **Atomic commit or full rollback:**
   - **Commit:** Set `provisional.step = committed.step + 1`, replace `self.state = provisional`, return `StepOutcome::Committed { step, ended, narrative }`.
   - **Rollback** (any `reject`, bound `reject`, invariant error, or budget exhaustion): discard `provisional` and all `provisional_narrative`; `committed` state, `step`, and `rng_state` remain **bit-for-bit unchanged**; return only `StepOutcome::Refused { code, message }` or `StepOutcome::BudgetExceeded`.

---

## 4. Observation, Views, and Discovery Safety (`observe()`)

`Session::observe(&self) -> Observation` is compile-time read-only (`&self`), evaluated strictly against `committed` state at step $T$. It cannot mutate state, advance `step`, or consume RNG.

### 4.1 Explicit Three-Way Separation
1. **Visibility** — what entities, properties, and text Views are allowed to project to the player. Never leaks raw internal state, hidden entities, secret properties, or RNG state.
2. **Discoverability (`discover_when`)** — which concrete `(action_id, bindings)` affordances the engine advertises to the UI.
3. **Attempt Eligibility (`allow_when`)** — which typed actions are structurally legal to attempt at step $T$.

**Two core observation guarantees:**
- **Invitation to attempt, not guarantee of success:** An advertised affordance means the player is invited to *try* that action against the current world state; its rules may still refuse cleanly (for example, trying a locked door, or confronting a witness with two non-contradictory claims). This ensures observation never spoils mysteries or solves deductions automatically.
- **Discovery safety without blocking experimentation:** Advertised affordances require **both** `allow_when` and `discover_when` at step $T$. An action whose `allow_when` is true and `discover_when` is false is **hidden from the UI** yet **still attemptable** if the player submits it through legitimate experimentation.

### 4.2 Bounded Declarative Views
Views describe structured information, not screen layouts. Each View contains an ordered list of bounded sections using a deliberately minimal projection set (no general query language):
- `text`: conditional narrative block rendered with the shared predicate + slot renderer (supports 1-hop `{rel_target(rel, entity).prop}` slots, e.g., rendering the player's current location description).
- `entity_list`: deterministic sorted list of entities matching a declared `kind` + optional relation filter (e.g., `contained_in == target_of(contained_in, player)`) + visibility predicate, projecting a label template and optional status badge.
- `property_list`: declared `(entity, prop, label)` entries gated by visibility predicates.

### 4.3 Bounded Affordance Enumeration & Narrative Rendering
- Each action parameter narrows candidates by its declared `kind` plus an optional relation/predicate candidate scope; enumeration is capped by `max_candidates_per_action` and `max_affordances_total`, sorted deterministically by `(action_order, binding_entity_ids)`.
- Each affordance emits `{ action_id, bindings, category, label }` where `bindings` carry stable `EntityId`s—never display names.
- **Shared plain-text renderer & strict slot syntax:** Both narrative events and Views use compile-time validated plain-text slots with one unambiguous syntax:
  - `{entity_id.prop}` for static entity properties,
  - `{$param.prop}` for bound action/view parameters,
  - `{rel_target(rel, entity_or_param).prop}` for 1-hop relation target properties (strictly depth 1).
  - Ambiguous references, unknown entities/properties, and multi-hop chains fail compilation. Zero loops, zero recursion, zero executable markup, bounded output bytes.
- **Author/debug inspection** (inspecting raw properties, relations, hidden entities, or RNG state) is a separate explicit API (`Session::inspect_debug`), never mixed into player `observe()`.

---

## 5. Experimental Snapshot Export and Restoration

Snapshots support deterministic cross-platform reproducibility without yet introducing filesystem I/O, encryption, signing, save-slot management, or package contracts.

- **Format:** Experimental strict JSON containing `snapshot_schema_version`, `world_id`, `world_digest`, `step` (`DecimalU64`), `rng_seed` (`DecimalU64`), `rng_state` (`DecimalU64`), `ended`, `props`, and `rels` (**mutable relations only**—immutable relations live solely in `CompiledWorld` and are omitted from exported snapshots).
- **Restore contract (`Session::restore_snapshot(&mut self, bytes)`):**
  1. Parse through the strict bounded JSON parser (duplicate-key rejection, depth/node/byte caps, lossless `DecimalU64`).
  2. Verify `world_id` and `world_digest` match the active `CompiledWorld`.
  3. **Respect immutable relations:** Reject any snapshot that contains or attempts to alter an immutable relation (`RestoreError::ImmutableRelationModified`). Immutable relations always come strictly from `CompiledWorld`.
  4. Reconstruct a candidate `WorldState` and validate **every invariant**: every entity/property exists with matching type, `int` bounds, `enum` variant, and `text` byte length; every mutable relation edge respects declared `from_kinds`/`to_kinds`, `symmetric` canonicalization, and `cardinality` (including `many_to_one` uniqueness); `ended` matches a declared ending ID.
  5. Only if all checks pass, swap the candidate state into the session. Any failure returns a structured `RestoreError` and **leaves the existing session untouched**.
- **Required Stage 2 proof properties:**
  1. `export -> restore` reproduces identical committed state.
  2. Restored sessions produce identical subsequent outcomes (including RNG draws and transitions).
  3. Malformed snapshots, digest mismatches, immutable-relation tampering, invariant violations, and rejected transactions cannot corrupt an active session.

---

## 6. Illustrative Micro-Scenarios and Expected Transitions

All three scenarios compile onto the **exact same core primitives**—no spatial, record, or dialogue subsystems exist in the runtime. JSON snippets below are abbreviated only where obvious; every primitive referenced is part of §§2–5.

### 6.1 Scenario A: *The Locked Door* (Movement, Containment, Discovery vs. Experimentation)

```json
{
  "schema_version": "thinkbrain-core-exp-0",
  "world_id": "locked_door",
  "kinds": {
    "Actor": { "properties": { "name": { "type": "text", "max_bytes": 64, "default": "" } } },
    "Location": {
      "properties": {
        "name": { "type": "text", "max_bytes": 64, "default": "" },
        "summary": { "type": "text", "max_bytes": 256, "default": "" }
      }
    },
    "Item": { "properties": { "name": { "type": "text", "max_bytes": 64, "default": "" } } },
    "Door": {
      "properties": {
        "name": { "type": "text", "max_bytes": 64, "default": "" },
        "locked": { "type": "bool", "default": true },
        "hidden": { "type": "bool", "default": false }
      }
    }
  },
  "relations": {
    "contained_in": { "from_kinds": ["Actor", "Item"], "to_kinds": ["Location", "Actor"], "cardinality": "many_to_one", "mutable": true },
    "door_from":    { "from_kinds": ["Door"], "to_kinds": ["Location"], "cardinality": "many_to_one", "mutable": false },
    "door_to":      { "from_kinds": ["Door"], "to_kinds": ["Location"], "cardinality": "many_to_one", "mutable": false },
    "unlocks":      { "from_kinds": ["Item"], "to_kinds": ["Door"], "cardinality": "one_to_one", "mutable": false }
  },
  "entities": [
    { "id": "player",       "kind": "Actor",    "props": { "name": "Clerk" } },
    { "id": "anteroom",     "kind": "Location", "props": { "name": "Anteroom", "summary": "Cold stone floor and a bolted iron door." } },
    { "id": "vault",        "kind": "Location", "props": { "name": "Vault", "summary": "Lantern-lit shelves of sealed ledgers." } },
    { "id": "brass_key",    "kind": "Item",     "props": { "name": "brass key" } },
    { "id": "iron_door",    "kind": "Door",     "props": { "name": "iron door", "locked": true, "hidden": false } },
    { "id": "secret_hatch", "kind": "Door",     "props": { "name": "service hatch", "locked": false, "hidden": true } }
  ],
  "initial_relations": [
    { "rel": "contained_in", "from": "player",       "to": "anteroom" },
    { "rel": "contained_in", "from": "brass_key",    "to": "anteroom" },
    { "rel": "door_from",    "from": "iron_door",    "to": "anteroom" },
    { "rel": "door_to",      "from": "iron_door",    "to": "vault" },
    { "rel": "door_from",    "from": "secret_hatch", "to": "anteroom" },
    { "rel": "door_to",      "from": "secret_hatch", "to": "vault" },
    { "rel": "unlocks",      "from": "brass_key",    "to": "iron_door" }
  ],
  "actions": [
    {
      "id": "take_item",
      "category": "item",
      "label": "Take {$item.name}",
      "params": { "item": { "kind": "Item" } },
      "allow_when": { "op": "same_rel_target", "rel_a": "contained_in", "a": "$item", "rel_b": "contained_in", "b": "player" },
      "discover_when": { "op": "true" },
      "rules": [
        {
          "effects": [
            { "op": "set_rel", "rel": "contained_in", "from": "$item", "to": "player" },
            { "op": "emit", "text": "You pick up the {$item.name}." }
          ]
        }
      ]
    },
    {
      "id": "unlock_door",
      "category": "interact",
      "label": "Unlock {$door.name} with {$key.name}",
      "params": { "door": { "kind": "Door" }, "key": { "kind": "Item" } },
      "allow_when": {
        "op": "and",
        "items": [
          { "op": "same_rel_target", "rel_a": "door_from", "a": "$door", "rel_b": "contained_in", "b": "player" },
          { "op": "rel_has", "rel": "contained_in", "from": "$key", "to": "player" },
          { "op": "rel_has", "rel": "unlocks", "from": "$key", "to": "$door" },
          { "op": "prop_eq", "entity": "$door", "prop": "locked", "value": true }
        ]
      },
      "discover_when": { "op": "prop_eq", "entity": "$door", "prop": "hidden", "value": false },
      "rules": [
        {
          "effects": [
            { "op": "set_prop", "entity": "$door", "prop": "locked", "value": false },
            { "op": "emit", "text": "The {$key.name} turns cleanly in the {$door.name}." }
          ]
        }
      ]
    },
    {
      "id": "pass_door",
      "category": "move",
      "label": "Go through {$door.name}",
      "params": { "door": { "kind": "Door" } },
      "allow_when": { "op": "same_rel_target", "rel_a": "door_from", "a": "$door", "rel_b": "contained_in", "b": "player" },
      "discover_when": { "op": "prop_eq", "entity": "$door", "prop": "hidden", "value": false },
      "rules": [
        {
          "when": { "op": "prop_eq", "entity": "$door", "prop": "locked", "value": true },
          "effects": [{ "op": "reject", "code": "door_locked", "text": "The {$door.name} is bolted shut." }]
        },
        {
          "effects": [
            { "op": "set_rel", "rel": "contained_in", "from": "player", "to": { "rel_target": "door_to", "of": "$door" } },
            { "op": "emit", "text": "You step through the {$door.name}." }
          ]
        }
      ]
    }
  ],
  "views": [
    {
      "id": "scene",
      "title": "Current Area",
      "sections": [
        { "kind": "text", "fallback": "{rel_target(contained_in, player).name}: {rel_target(contained_in, player).summary}" },
        { "kind": "entity_list", "title": "Items Here", "entity_kind": "Item", "filter": { "op": "same_rel_target", "rel_a": "contained_in", "a": "$self", "rel_b": "contained_in", "b": "player" }, "label": "{$self.name}" },
        { "kind": "entity_list", "title": "Passages", "entity_kind": "Door", "filter": { "op": "and", "items": [{ "op": "same_rel_target", "rel_a": "door_from", "a": "$self", "rel_b": "contained_in", "b": "player" }, { "op": "prop_eq", "entity": "$self", "prop": "hidden", "value": false }] }, "label": "{$self.name}" }
      ]
    },
    {
      "id": "carried",
      "title": "Carried",
      "sections": [
        { "kind": "entity_list", "title": "Holding", "entity_kind": "Item", "filter": { "op": "rel_has", "rel": "contained_in", "from": "$self", "to": "player" }, "label": "{$self.name}" }
      ]
    }
  ],
  "endings": [
    { "id": "entered_vault", "when": { "op": "rel_has", "rel": "contained_in", "from": "player", "to": "vault" }, "text": "You reach the vault." }
  ]
}
```

#### Expected Transitions (*The Locked Door*)

| # | Event Submitted | Outcome | `step` | Key Committed State Changes | `observe()` Advertised Affordances (After) |
| --- | --- | --- | ---: | --- | --- |
| 0 | *(initial)* | — | 0 | `player -> anteroom`, `brass_key -> anteroom`, `iron_door.locked = true` | `take_item(brass_key)`, `pass_door(iron_door)` *(note: `secret_hatch` is hidden)* |
| 1 | `pass_door(door=iron_door)` | `Refused(door_locked)` | 0 | **None** (full rollback; step unchanged) | Unchanged |
| 2 | `take_item(item=brass_key)` | `Committed` | 1 | `contained_in(brass_key)` atomically replaced `anteroom -> player` | `unlock_door(iron_door, brass_key)`, `pass_door(iron_door)` |
| 3 | `unlock_door(door=iron_door, key=brass_key)` | `Committed` | 2 | `iron_door.locked = false` | `pass_door(iron_door)` |
| 4 | `pass_door(door=iron_door)` | `Committed` (`ended=entered_vault`) | 3 | `contained_in(player)` replaced `anteroom -> vault`; ending set | `[]` (session ended) |
| Alt | From step 0: `pass_door(door=secret_hatch)` | `Committed` (`ended=entered_vault`) | 1 | Undiscovered action still succeeds via experimentation because `allow_when` holds | `[]` (session ended) |

---

### 6.2 Scenario B: *The Errant Record* (Causal Propagation, Edge Triggers, Bounds & RNG Rollback)

```json
{
  "schema_version": "thinkbrain-core-exp-0",
  "world_id": "errant_record",
  "kinds": {
    "Bureau": {
      "properties": {
        "audit_heat": { "type": "int", "default": 1, "min": 0, "max": 3, "overflow_policy": "reject", "underflow_policy": "clamp" },
        "last_probe": { "type": "int", "default": 0, "min": 0, "max": 6, "overflow_policy": "clamp", "underflow_policy": "clamp" },
        "sealed": { "type": "bool", "default": false }
      }
    },
    "CivicRecord": {
      "properties": {
        "title":          { "type": "text", "max_bytes": 64, "default": "" },
        "official_owner": { "type": "text", "max_bytes": 64, "default": "" },
        "pending_owner":  { "type": "text", "max_bytes": 64, "default": "" },
        "recorded_heir":  { "type": "text", "max_bytes": 64, "default": "" }
      }
    },
    "Official": {
      "properties": {
        "name":        { "type": "text", "max_bytes": 64, "default": "" },
        "disposition": { "type": "enum", "values": ["calm", "suspicious", "alarmed"], "default": "calm" },
        "notices":     { "type": "int", "default": 0, "min": 0, "max": 10, "overflow_policy": "clamp", "underflow_policy": "clamp" }
      }
    }
  },
  "relations": {
    "oversees": { "from_kinds": ["Official"], "to_kinds": ["CivicRecord"], "cardinality": "many_to_many", "mutable": false }
  },
  "entities": [
    { "id": "registry",     "kind": "Bureau",      "props": { "audit_heat": 1, "last_probe": 0, "sealed": false } },
    { "id": "harbour_deed", "kind": "CivicRecord", "props": { "title": "Harbour Deed", "official_owner": "House Mercer", "pending_owner": "House Mercer", "recorded_heir": "House Mercer" } },
    { "id": "vane",         "kind": "Official",    "props": { "name": "Magistrate Vane", "disposition": "calm", "notices": 0 } }
  ],
  "initial_relations": [
    { "rel": "oversees", "from": "vane", "to": "harbour_deed" }
  ],
  "predicates": {
    "deed_disputed": {
      "params": {},
      "expr": { "op": "not", "item": { "op": "prop_eq_prop", "a_entity": "harbour_deed", "a_prop": "official_owner", "b_entity": "harbour_deed", "b_prop": "recorded_heir" } }
    }
  },
  "actions": [
    {
      "id": "stage_crown_transfer",
      "category": "record",
      "label": "Draft transfer on {$record.title}",
      "params": { "record": { "kind": "CivicRecord" } },
      "allow_when": { "op": "prop_eq", "entity": "registry", "prop": "sealed", "value": false },
      "discover_when": { "op": "true" },
      "rules": [
        {
          "effects": [
            { "op": "set_prop", "entity": "$record", "prop": "pending_owner", "value": "Crown Trust" },
            { "op": "emit", "text": "Drafted pending owner: {$record.pending_owner}." }
          ]
        }
      ]
    },
    {
      "id": "commit_record",
      "category": "record",
      "label": "Commit pending entry on {$record.title}",
      "params": { "record": { "kind": "CivicRecord" } },
      "allow_when": { "op": "not", "item": { "op": "prop_eq_prop", "a_entity": "$record", "a_prop": "official_owner", "b_entity": "$record", "b_prop": "pending_owner" } },
      "discover_when": { "op": "true" },
      "rules": [
        {
          "effects": [
            { "op": "adjust_int", "entity": "registry", "prop": "audit_heat", "delta": 1 },
            { "op": "copy_prop", "from_entity": "$record", "from_prop": "pending_owner", "to_entity": "$record", "to_prop": "official_owner" },
            { "op": "emit", "text": "{$record.title} now officially lists {$record.official_owner}." }
          ]
        }
      ]
    },
    {
      "id": "reckless_probe",
      "category": "record",
      "label": "Force unlogged audit probe",
      "params": {},
      "allow_when": { "op": "prop_eq", "entity": "registry", "prop": "sealed", "value": false },
      "discover_when": { "op": "true" },
      "rules": [
        {
          "effects": [
            { "op": "roll_int", "entity": "registry", "prop": "last_probe", "min": 1, "max": 6 },
            { "op": "emit", "text": "Provisional roll: {registry.last_probe}." },
            { "op": "adjust_int", "entity": "registry", "prop": "audit_heat", "delta": 3 }
          ]
        }
      ]
    },
    {
      "id": "seal_ledger",
      "category": "record",
      "label": "Seal the day's ledger",
      "params": {},
      "allow_when": { "op": "prop_eq", "entity": "registry", "prop": "sealed", "value": false },
      "discover_when": { "op": "true" },
      "rules": [
        {
          "effects": [
            { "op": "set_prop", "entity": "registry", "prop": "sealed", "value": true },
            { "op": "emit", "text": "You stamp the ledger closed." }
          ]
        }
      ]
    }
  ],
  "triggers": [
    {
      "id": "vane_notices_dispute",
      "activation": "becomes_true",
      "when": { "op": "call_pred", "name": "deed_disputed" },
      "effects": [
        { "op": "set_prop", "entity": "vane", "prop": "disposition", "value": "suspicious" },
        { "op": "adjust_int", "entity": "vane", "prop": "notices", "delta": 1 },
        { "op": "emit", "text": "Across the courtyard, {vane.name} notices the altered deed and grows {vane.disposition}." }
      ]
    }
  ],
  "views": [
    {
      "id": "ledger",
      "title": "Registry Ledger",
      "sections": [
        {
          "kind": "property_list",
          "title": "Harbour Deed",
          "entries": [
            { "entity": "harbour_deed", "prop": "official_owner", "label": "Official Owner" },
            { "entity": "harbour_deed", "prop": "pending_owner",  "label": "Pending Draft" },
            { "entity": "registry",     "prop": "audit_heat",     "label": "Audit Heat" },
            { "entity": "vane",         "prop": "disposition",    "label": "Magistrate Vane" }
          ]
        }
      ]
    }
  ],
  "endings": [
    { "id": "disputed_seal", "when": { "op": "and", "items": [{ "op": "prop_eq", "entity": "registry", "prop": "sealed", "value": true }, { "op": "call_pred", "name": "deed_disputed" }] }, "text": "The ledger closes under Magistrate Vane's scrutiny." }
  ]
}
```

#### Expected Transitions (*The Errant Record*)

| # | Event Submitted | Outcome | `step` | `rng_state` | Key Committed State & Narrative Notes |
| --- | --- | --- | ---: | --- | --- |
| 0 | *(initial)* | — | 0 | `S0` | `audit_heat = 1`, `last_probe = 0`, `vane.disposition = calm`, `vane.notices = 0` |
| 1 | `reckless_probe()` | `Refused(int_overflow)` | 0 | `S0` (**unchanged!**) | `roll_int` drew from provisional RNG & wrote `last_probe`, then `audit_heat + 3 > 3` (`overflow_policy = reject`) rolled back `last_probe`, `audit_heat`, `rng_state`, `step`, and discarded `"Provisional roll: ..."` |
| 2 | `stage_crown_transfer(record=harbour_deed)` | `Committed` | 1 | `S0` | `pending_owner = "Crown Trust"`; `deed_disputed` still `false`; trigger does not fire |
| 3 | `commit_record(record=harbour_deed)` | `Committed` | 2 | `S0` | `audit_heat = 2`, `official_owner = "Crown Trust"`. `deed_disputed` flips `false -> true` -> `vane_notices_dispute` (`becomes_true`) fires **once**: `vane.disposition = suspicious`, `vane.notices = 1`, emits both commit + consequence lines |
| 4 | `seal_ledger()` | `Committed` (`ended=disputed_seal`) | 3 | `S0` | `registry.sealed = true`. `deed_disputed` was already `true` at step 2 -> `vane_notices_dispute` does **not** re-fire (`vane.notices` stays `1`). Ending `disputed_seal` fires |

---

### 6.3 Scenario C: *The Witness* (Dialogue & Deduction Without Physical Movement)

Notice that **no `Location`, `Item`, `Door`, or containment relation exists anywhere in this world.**

```json
{
  "schema_version": "thinkbrain-core-exp-0",
  "world_id": "the_witness",
  "kinds": {
    "Witness": {
      "properties": {
        "name":   { "type": "text", "max_bytes": 64, "default": "" },
        "stance": { "type": "enum", "values": ["composed", "pressed", "confessed"], "default": "composed" }
      }
    },
    "Claim": {
      "properties": {
        "label":   { "type": "text", "max_bytes": 48, "default": "" },
        "summary": { "type": "text", "max_bytes": 160, "default": "" },
        "known":   { "type": "bool", "default": false }
      }
    }
  },
  "relations": {
    "made_by":     { "from_kinds": ["Claim"], "to_kinds": ["Witness"], "cardinality": "many_to_one", "mutable": false },
    "contradicts": { "from_kinds": ["Claim"], "to_kinds": ["Claim"],   "cardinality": "many_to_many", "symmetric": true, "mutable": false }
  },
  "entities": [
    { "id": "elena",        "kind": "Witness", "props": { "name": "Elena", "stance": "composed" } },
    { "id": "claim_coat",   "kind": "Claim",   "props": { "label": "Woollen Coat",   "summary": "I wore my woollen coat against the rain.", "known": true } },
    { "id": "claim_curfew", "kind": "Claim",   "props": { "label": "Curfew Alibi",   "summary": "I stayed indoors after ten.", "known": true } },
    { "id": "claim_ferry",  "kind": "Claim",   "props": { "label": "Midnight Ferry", "summary": "I boarded the midnight ferry.", "known": false } }
  ],
  "initial_relations": [
    { "rel": "made_by",     "from": "claim_coat",   "to": "elena" },
    { "rel": "made_by",     "from": "claim_curfew", "to": "elena" },
    { "rel": "made_by",     "from": "claim_ferry",  "to": "elena" },
    { "rel": "contradicts", "from": "claim_curfew", "to": "claim_ferry" }
  ],
  "predicates": {
    "known_contradiction": {
      "params": { "a": "Claim", "b": "Claim" },
      "expr": {
        "op": "and",
        "items": [
          { "op": "prop_eq", "entity": "$a", "prop": "known", "value": true },
          { "op": "prop_eq", "entity": "$b", "prop": "known", "value": true },
          { "op": "rel_has", "rel": "contradicts", "from": "$a", "to": "$b" }
        ]
      }
    }
  },
  "actions": [
    {
      "id": "press_alibi",
      "category": "dialogue",
      "label": "Press {$witness.name} on the curfew",
      "params": { "witness": { "kind": "Witness" } },
      "allow_when": { "op": "prop_eq", "entity": "$witness", "prop": "stance", "value": "composed" },
      "discover_when": { "op": "true" },
      "rules": [
        {
          "effects": [
            { "op": "set_prop", "entity": "$witness", "prop": "stance", "value": "pressed" },
            { "op": "set_prop", "entity": "claim_ferry", "prop": "known", "value": true },
            { "op": "emit", "text": "{$witness.name} hesitates and lets slip: \"{claim_ferry.summary}\"" }
          ]
        }
      ]
    },
    {
      "id": "confront",
      "category": "deduction",
      "label": "Confront {$witness.name}: {$a.label} vs {$b.label}",
      "params": {
        "witness": { "kind": "Witness" },
        "a": { "kind": "Claim" },
        "b": { "kind": "Claim" }
      },
      "allow_when": {
        "op": "and",
        "items": [
          { "op": "not", "item": { "op": "prop_eq", "entity": "$witness", "prop": "stance", "value": "confessed" } },
          { "op": "entity_neq", "a": "$a", "b": "$b" },
          { "op": "rel_has", "rel": "made_by", "from": "$a", "to": "$witness" },
          { "op": "rel_has", "rel": "made_by", "from": "$b", "to": "$witness" },
          { "op": "prop_eq", "entity": "$a", "prop": "known", "value": true },
          { "op": "prop_eq", "entity": "$b", "prop": "known", "value": true }
        ]
      },
      "discover_when": { "op": "entity_lt", "a": "$a", "b": "$b" },
      "rules": [
        {
          "when": { "op": "call_pred", "name": "known_contradiction", "args": { "a": "$a", "b": "$b" } },
          "effects": [
            { "op": "set_prop", "entity": "$witness", "prop": "stance", "value": "confessed" },
            {
              "op": "emit",
              "variants": [
                { "when": { "op": "prop_eq", "entity": "$witness", "prop": "stance", "value": "confessed" }, "text": "{$witness.name} falls silent. \"{$a.summary}\" cannot stand beside \"{$b.summary}\"" }
              ],
              "fallback": "{$witness.name} has no answer."
            }
          ]
        },
        {
          "effects": [
            { "op": "reject", "code": "no_contradiction", "text": "\"{$a.label}\" and \"{$b.label}\" do not contradict each other." }
          ]
        }
      ]
    }
  ],
  "views": [
    {
      "id": "hearing",
      "title": "Testimony",
      "sections": [
        {
          "kind": "text",
          "variants": [
            { "when": { "op": "prop_eq", "entity": "elena", "prop": "stance", "value": "composed" },  "text": "{elena.name} sits composed across the table." },
            { "when": { "op": "prop_eq", "entity": "elena", "prop": "stance", "value": "pressed" },   "text": "{elena.name} avoids your gaze, rattled." }
          ],
          "fallback": "{elena.name} has confessed."
        },
        {
          "kind": "entity_list",
          "title": "Recorded Statements",
          "entity_kind": "Claim",
          "filter": { "op": "prop_eq", "entity": "$self", "prop": "known", "value": true },
          "label": "{$self.label}: {$self.summary}"
        }
      ]
    }
  ],
  "endings": [
    { "id": "truth_established", "when": { "op": "prop_eq", "entity": "elena", "prop": "stance", "value": "confessed" }, "text": "The contradiction breaks the alibi." }
  ]
}
```

#### Expected Transitions (*The Witness*)

| # | Event Submitted | Outcome | `step` | Key State & Observation Notes |
| --- | --- | --- | ---: | --- |
| 0 | *(initial)* | — | 0 | `claim_coat` & `claim_curfew` are `known = true`; `claim_ferry.known = false`. `hearing` View shows **only** `Woollen Coat` and `Curfew Alibi` (zero leakage of `Midnight Ferry`). Advertised affordances: `press_alibi(elena)` and `confront(elena, claim_coat, claim_curfew)`. |
| 1 | `confront(elena, claim_coat, claim_curfew)` | `Refused(no_contradiction)` | 0 | Proves an advertised action is an **invitation to attempt**, not a guarantee of success; full rollback (`step` stays `0`). |
| 2 | `confront(elena, claim_curfew, claim_ferry)` | `Refused(NotEligible)` | 0 | Unknown claim fails `allow_when` cleanly; `step` stays `0`. |
| 3 | `press_alibi(witness=elena)` | `Committed` | 1 | `elena.stance = pressed`, `claim_ferry.known = true`. `hearing` View lists all 3 known claims. `observe()` advertises **all three** unordered known pairs (`coat vs curfew`, `coat vs ferry`, `curfew vs ferry`)—observation does **not** single out or solve the contradiction. |
| 4 | `confront(elena, claim_ferry, claim_curfew)` | `Committed` (`ended=truth_established`) | 2 | Submitted in reversed argument order, proving `symmetric: true` on `contradicts` (and that `entity_lt` in `discover_when` only deduplicates UI buttons, without blocking reversed-order execution). Elena confesses and ending fires. |

---

## 7. Design Review Decisions and Remaining Trade-Offs

Drafting and reviewing the three micro-scenarios resolved nine concrete architectural refinements before writing a single line of Stage 2 code:

| Area | Resolution Adopted in This Revision |
| --- | --- |
| **No `entity_ref` properties** | Eliminated. Typed Relations serve all entity-to-entity links uniformly with bidirectional & cardinality validation (§2.3). |
| **Single-hop relation references** | Accepted (`{ "rel_target": rel, "of": entity_or_param }`, strictly depth 1). Eliminates ad-hoc move ops and lets Views render current location prose cleanly (§3.2, §6.1). |
| **Non-spoiler deductions** | Accepted. `confront` allows any two distinct known claims of a witness and rejects non-contradictions in rules; *The Witness* includes an innocent third claim (`claim_coat`) to prove observation does not solve the mystery (§4.1, §6.3). |
| **Invitation vs. guarantee** | Made explicit throughout §§3–4: an advertised affordance is an invitation to attempt an action, never a guarantee that its rules will commit. |
| **Symmetric relations** | Accepted (`symmetric: true` on `many_to_many` relations with `from_kinds == to_kinds`, canonical sorted pair storage; proven by reversed-order `confront` in §6.3). |
| **Immutable relations on snapshot restore** | Clarified in §5: snapshots serialize mutable state only; immutable relations live exclusively in `CompiledWorld`, and any snapshot attempting to include/modify an immutable relation fails closed (`RestoreError::ImmutableRelationModified`). |
| **Uniform interpolation syntax** | Accepted: `{entity_id.prop}`, `{$param.prop}`, and 1-hop `{rel_target(rel, of).prop}` validated strictly at compile time (§4.3). |
| **Remove `while_true` triggers** | Accepted. Stage 2 implements `becomes_true` triggers only (§3.3). |
| **Authoring ergonomics above core** | Raw core JSON for spatial worlds (~95 lines for *The Locked Door*) is deliberately verbose so the runtime remains genre-agnostic. Ergonomic authoring presets/lowering belong in a compiler layer *above* the core after Stage 2 proves the primitives. |

---

## 8. Stage 2 Exit Gate and Explicit Non-Goals

Stage 2 implementation requires explicit owner approval after reviewing ADR-002. When authorized, Stage 2 will prove this architecture via:
1. Clean Rust core crate (`#![forbid(unsafe_code)]`, opaque `CompiledWorld`, pinned toolchain `1.100.1`, minimal deps) reusing R1a's SplitMix64 and strict bounded JSON parser.
2. All three micro-scenarios (*The Locked Door*, *The Errant Record*, *The Witness*) compiled from experimental JSON and executed through **typed `Event::PlayerAction`** with full automated tests for:
   - Authoritative containment replacement & discovery vs. experimentation (`secret_hatch`).
   - Bounded `int` `reject` overflow + explicit SplitMix64 `roll_int` full atomic rollback (state, `step`, `rng_state`, provisional narrative discarded).
   - Edge-triggered `becomes_true` consequence firing once and not re-firing.
   - Room-less dialogue/deduction world with zero visibility leaks, symmetric `contradicts` lookup, and non-spoiler `confront` validation across three claims (`claim_coat`, `claim_curfew`, `claim_ferry`).
   - Snapshot `export -> restore` equivalence, deterministic continuation, and fail-closed rejection on tampered digest, immutable-relation modification, or schema/invariant violations leaving active session untouched.
3. Optional early **Mini Stranger's Quill** check (only after the three scenarios pass): an isolated author/agent given only the experimental schema doc + validator writes a tiny 4th scenario to measure authoring friction before freezing any public format.

### Explicit Non-Goals for Stage 2
- No R1b (Android/WASM builds), GUI, or mobile player integration.
- No `declarative-story-v2` compatibility or Errata migration yet.
- No custom authoring DSL or extra parser crates (TOML/YAML).
- No text-command parser adapter until the typed-event core contract is verified.
- No filesystem I/O, encryption, signing, save slots, or `.tbp` package verification.
- No modification to R1a Draft PR #3 (`feat/rust-002-first-nail`) or downstream repositories.
