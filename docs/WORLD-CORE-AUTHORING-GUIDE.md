# ThinkBrain World Core — Experimental Authoring Guide (`thinkbrain-core-exp-1`)

> **Experimental status:** `thinkbrain-core-exp-1` is the current experimental World Core authoring and interchange schema (with sparse snapshot schema `thinkbrain-snapshot-exp-2`). Earlier `thinkbrain-core-exp-0`, `thinkbrain-snapshot-exp-0`, and `thinkbrain-snapshot-exp-1` schemas are **historical and retired** — the compiler refuses them rather than silently migrating. This format is **not yet frozen** before v1.0.
>
> **Looking for the full Creator Workshop guide (presets, text grammar, budget reporting, troubleshooting, and starter example)?** Start with [WORKSHOP-AUTHORING-GUIDE.md](WORKSHOP-AUTHORING-GUIDE.md).

This reference documents the direct World Core JSON contract needed to author, validate, observe, and playtest a world without reading engine source code.

---

## 1. CLI Commands & JSON Conventions

For optional creator-side presets (`spatial`, `discoveries`, `record`, `deductions`, `journal`, `record_desk`), discovery tools, and compositional text playtesting, see [WORKSHOP-AUTHORING-GUIDE.md](WORKSHOP-AUTHORING-GUIDE.md). Core JSON remains the direct authoring and runtime interchange form; no preset is required.

```bash
thinkbrain compile    <author.json|world.json> --emit-core
thinkbrain compile    <author.json|world.json> --list-actions [--json]
thinkbrain compile    <author.json|world.json> --report [--json]
thinkbrain validate   <world.json> [--json]
thinkbrain check-text <author.json|world.json> --aliases <aliases.json> [--json]
thinkbrain observe    <world.json> [--seed <u64>] [--json]
thinkbrain run        <world.json> --events <events.json> [--seed <u64>] [--json]
thinkbrain play       <world.json> [--seed <u64>]
thinkbrain play-text  <author.json|world.json> --aliases <aliases.json> [--seed <u64>]
thinkbrain checkpoint <world.json|author.json> --out <new-save.json> [--seed <u64> | --load <save.json>] [--events <events.json>]
```

- **Human-readable creator tools:** `observe` prints all view sections and numbered advertised affordances. `run` prints the initial observation, each attempted event, player-facing result and refreshed observation; committed cues appear as `[channel] alt_text` in exact narrative order. `play` accepts a current affordance number, `q` / `quit`, or EOF. Invalid input does not submit an event; the menu is refreshed after each attempt, and an ending or an empty affordance list stops play. Explicit unadvertised attempts remain available through `run --events` and the typed core API. No actual media playback or natural-language parser is provided. Authored terminal text neutralizes control characters other than tabs and line breaks.
- **Creator versus player surfaces:** `validate` reports author diagnostics; `run --json` intentionally includes creator diagnostics when present. Human `run` and `play` use only the player-facing outcome, without debug details or media asset IDs. A failed observation stops the human session with a generic error. Quit/EOF are host exits, not world events. JSON output formats for existing commands are unchanged.

- **Strict world/snapshot JSON:** Duplicate object keys, unsupported world-schema keys, and excessive depth/node/byte counts fail closed under their respective limits. The current experimental CLI event-file runner uses ordinary Serde deserialization; it is a local creator tool, not a bounded untrusted-event-file ingress. Its event-file parsing does not provide the same strictness or limits.
- **Lossless 64-bit integer JSON contract (`DecimalU64` & `DecimalI64`):**
  - Unsigned 64-bit counters and seeds (`step`, `seed`, `rng_seed`, `rng_state`) serialize as canonical decimal strings (`DecimalU64`, e.g., `"step": "0"`, `"seed": "42"`).
  - Signed 64-bit integers (`DecimalI64`) follow an unambiguous, JS/WASM-lossless encoding across all three surfaces:
    1. **Authoring inputs** (`default`, `min`, `max`, entity `props`, `prop_eq`, `prop_cmp`, `set_prop`, `adjust_int`, `roll_int`, `scope.prop_eq`): accept either a strict JSON `i64` or a canonical signed decimal string (`"0"`, `"-9223372036854775808"`, `"9223372036854775807"`). Non-canonical forms (`"+1"`, `"01"`, `"-0"`, whitespace, floats, overflow) are rejected. **JS/WASM host requirement:** JavaScript/WASM hosts **must** serialize integers outside JavaScript's safe integer range ($\pm(2^{53}-1)$) as canonical decimal strings (`DecimalI64` / `DecimalU64`); Rust accepting raw JSON integers for ergonomic native authoring cannot recover precision already lost in a JavaScript `Number`.
    2. **Snapshots (`thinkbrain-snapshot-exp-2`):** Snapshots use sparse delta encoding against compiled initial state (omitting unchanged properties and relations while preserving exact full-state restore). `int` properties always export as canonical `DecimalI64` JSON strings; snapshot restore strictly requires canonical `DecimalI64` strings for `int` properties and rejects raw JSON numbers. Snapshots carry a required `execution_profile_id` (lowercase hex SHA-256 over the outcome-affecting execution budgets and snapshot-parse parameters, excluding admission-only limits). Restore refuses a missing, malformed, or mismatched id and leaves the session untouched. Retired `exp-0` and `exp-1` snapshots are refused as unsupported versions; there is no legacy snapshot migration.
    3. **External DTOs (`DebugInspection`, `Value`, future WASM/JS boundaries):** tagged wire representation `{"type":"bool","value":true}`, `{"type":"int","value":"-9007199254740993"}`, `{"type":"text","value":"42"}` — eliminating `Int` vs `Text` ambiguity and preserving full `i64` precision beyond $\pm(2^{53}-1)$.
- **`events.json` format:** A JSON array of typed `player_action` objects. For 0-parameter actions, `"bindings"` may be omitted or `{}`. JSON replay normalizes omitted bindings to an empty object in its echoed typed event; compare parsed semantic events rather than original input bytes:

```json
[
  { "kind": "player_action", "action_id": "ring_bell" },
  { "kind": "player_action", "action_id": "open_gate", "bindings": { "gate": "south_gate" } }
]
```

---

## 2. Minimal Complete Runnable Example

Save as `lamp.json` and run `thinkbrain validate lamp.json --json`:

```json
{
  "schema_version": "thinkbrain-core-exp-1",
  "world_id": "signal_lamp",
  "kinds": {
    "Lamp": {
      "properties": {
        "name": { "type": "text", "max_bytes": 32, "default": "Brass Lamp" },
        "oil":  { "type": "int", "default": 1, "min": 0, "max": 2, "overflow_policy": "reject", "underflow_policy": "reject" },
        "lit":  { "type": "bool", "default": false }
      }
    }
  },
  "entities": [
    { "id": "beacon", "kind": "Lamp", "props": { "name": "Harbour Lamp" } }
  ],
  "actions": [
    {
      "id": "ignite",
      "category": "interact",
      "label": "Light {$lamp.name}",
      "params": { "lamp": { "kind": "Lamp" } },
      "allow_when": { "op": "prop_eq", "entity": "$lamp", "prop": "lit", "value": false },
      "discover_when": { "op": "true" },
      "rules": [
        {
          "effects": [
            { "op": "adjust_int", "entity": "$lamp", "prop": "oil", "delta": -1 },
            { "op": "set_prop", "entity": "$lamp", "prop": "lit", "value": true },
            { "op": "emit", "text": "The {$lamp.name} catches with a steady flame ({$lamp.oil} oil left)." }
          ]
        }
      ]
    }
  ],
  "views": [
    {
      "id": "status",
      "title": "Watchtower",
      "sections": [
        {
          "kind": "text",
          "variants": [{ "when": { "op": "prop_eq", "entity": "beacon", "prop": "lit", "value": true }, "text": "{beacon.name} burns brightly." }],
          "fallback": "{beacon.name} stands dark."
        }
      ]
    }
  ],
  "endings": [
    { "id": "beacon_lit", "when": { "op": "prop_eq", "entity": "beacon", "prop": "lit", "value": true }, "text": "The harbour sees your signal." }
  ]
}
```

Pair with `lamp_events.json` (`thinkbrain run lamp.json --events lamp_events.json --seed 42 --json`):

```json
[
  { "kind": "player_action", "action_id": "ignite", "bindings": { "lamp": "beacon" } },
  { "kind": "player_action", "action_id": "ignite", "bindings": { "lamp": "beacon" } }
]
```

Step 1 commits (`oil` drops `1 -> 0`, `lit` becomes `true`, ending `beacon_lit` fires). Step 2 is cleanly refused (`already_ended`).

---

## 3. Top-Level World Schema (Required vs. Optional Keys)

Unknown keys are rejected at the root and in **every** nested object.

| Root Key | Required? | Type & Notes |
| --- | :---: | --- |
| `schema_version` | **Required** | Must be `"thinkbrain-core-exp-1"` (`"thinkbrain-core-exp-0"` is retired and refused) |
| `world_id` | **Required** | Lowercase identifier `[a-z][a-z0-9_]{0,63}` |
| `kinds` | **Required** | Non-empty object: `KindName` (`[A-Za-z][A-Za-z0-9_]{0,63}`) -> `{ "properties"?: { ... } }` |
| `entities` | **Required** | Array of `{ "id": "<lower_id>", "kind": "<KindName>", "props"?: { ... } }` (omitted `props` inherit declared defaults) |
| `actions` | **Required** | Array of action objects (may be `[]` for empty test worlds) |
| `relations` | Optional | Object mapping `rel_name` (`[a-z][a-z0-9_]{0,63}`) -> relation definition |
| `initial_relations` | Optional | Array of `{ "rel": "<rel_name>", "from": "<entity_id>", "to": "<entity_id>" }` |
| `predicates` | Optional | Object of reusable pure named predicates |
| `blocks` | Optional | Object of reusable named effect blocks (`{ "params"?: { "<p>": "<Kind>" }, "effects": [...] }`), invoked via `call` (acyclic, bounded depth) |
| `triggers` | Optional | Array of `becomes_true` post-action triggers (evaluated in declaration order, at most once per transition) |
| `views` | Optional | Array of pure read-only player Views |
| `endings` | Optional | Array of endings evaluated in **array declaration order** (first matching ending wins) |

---

## 4. Property Types

Inside `kinds.<Kind>.properties.<prop_name>` (`[a-z][a-z0-9_]{0,63}`):
- **`bool`:** `{ "type": "bool", "default": false }`
- **`int`:** `{ "type": "int", "default": 0, "min"?: -100, "max"?: 100, "overflow_policy"?: "clamp" | "reject", "underflow_policy"?: "clamp" | "reject", "overflow_text"?: "...", "underflow_text"?: "..." }`
  - `min`, `max`, `overflow_policy`, `underflow_policy`, `overflow_text`, and `underflow_text` are optional. Omitted policies default to `"clamp"`; unrecognized policy strings fail compilation.
  - `overflow_text` / `underflow_text` are optional non-empty plain strings (`<= 256` bytes) permitted **only** when the matching policy is `"reject"`. They surface to the player **only** when the refusal occurs before any provisional mutation or RNG draw (`!tainted`); post-mutation or RNG-tainted bound refusals are always scrubbed to uniform `action_refused`.
  - **Commerce invariant guidance:** For conserved quantities such as currency balances (`coins`), always declare `min: 0` and `"reject"` for both `underflow_policy` and `overflow_policy` (never `"clamp"`), so insufficient funds or recipient overflow roll back atomically instead of silently creating or destroying value.
- **`enum`:** `{ "type": "enum", "values": ["calm", "alarmed"], "default": "calm" }` (variants must match `[a-z][a-z0-9_]{0,63}`)
- **`text`:** `{ "type": "text", "max_bytes": 128, "default": "" }` (`max_bytes` in `1..=4096`)

Entity-to-entity links use `relations`—there is no `entity_ref` property type.

---

## 5. Relations

```json
"rel_name": {
  "from_kinds": ["KindA"],
  "to_kinds": ["KindB"],
  "cardinality": "one_to_one" | "many_to_one" | "many_to_many",
  "symmetric": false,
  "mutable": true
}
```

- `from_kinds`, `to_kinds`, `cardinality`, and `mutable` are **required**; `symmetric` is **optional** (defaults to `false`).
- `many_to_one`: at most one outgoing target per `from`; `set_rel` atomically replaces the old target (authoritative containment).
- `symmetric: true`: allowed only when `cardinality == "many_to_many"` and `from_kinds == to_kinds`.
- `mutable: false`: immutable structural relation; cannot be changed by effects or snapshots.

---

## 6. Entity References, Templates & Text Specifications

### Entity References (`<ref>`)
- Static entity ID: `"entity_id"`
- Bound parameter: `"$param"` (inside actions, named predicates, or View `entity_list` using `"$self"`)
- **Single-hop** relation target (never chained): `{ "rel_target": "rel_name", "of": "entity_id_or_$param" }` (requires `one_to_one` or `many_to_one` relation).
- **Absent target behavior at runtime:**
  - In **predicate leaves:** an absent target makes the relevant comparison or relation test `false`; surrounding boolean operators still apply (for example `not` negates that result).
  - In **effects or `emit` templates:** aborts the transaction cleanly (full atomic rollback).
  - In **Views:** returns `ObserveError::AbsentRelationTarget` (fail closed).

### Templates & Where They Apply
Templates support compile-time validated plain-text slots:
- `{entity_id.prop}`, `{$param.prop}`, `{rel_target(rel_name, entity_or_$param).prop}` (escape literal braces as `{{` / `}}`).

| Field | Supports Template Slots? | Supports `variants` + `fallback`? |
| --- | :---: | :---: |
| `action.label` | Yes | No (string only) |
| `effect.emit`, `effect.reject`, `ending`, View `"text"` section | Yes | Yes (`"text"` **or** `"variants"` + `"fallback"`; combining `"text"` with `"variants"`/`"fallback"` is rejected) |
| `effect.emit_cue.alt_text` | Yes (non-empty plain text `<= 512` bytes, no ASCII control chars) | No (string only) |
| View `entity_list.label` | Yes (`$self`) | No (string only) |
| `view.title`, section `title`, `property_list` entry `label` | No (plain static strings) | No |

**Render timing:** `emit` and `emit_cue` render immediately against live **provisional** state (so they reflect preceding effects in the same rule) and are discarded completely on rollback, refusal, or budget exhaustion. `reject` renders against **committed** state; post-mutation/RNG refusals are scrubbed as described below. Resource exhaustion remains distinguishable from ordinary refusal, and deliberately authored committed-state revelations or commit/refuse outcomes may convey information.

---

## 7. Predicates (`op`)

- `{ "op": "true" }` / `{ "op": "false" }`
- `{ "op": "and", "items": [<pred>, ...] }` / `{ "op": "or", "items": [<pred>, ...] }` / `{ "op": "not", "item": <pred> }`
- `{ "op": "entity_neq", "a": <ref>, "b": <ref> }` / `{ "op": "entity_lt", "a": <ref>, "b": <ref> }`
- `{ "op": "prop_eq", "entity": <ref>, "prop": "<p>", "value": <literal> }`
- `{ "op": "prop_cmp", "entity": <ref>, "prop": "<p>", "cmp": "lt"|"lte"|"gt"|"gte", "value": <int> }`
- `{ "op": "prop_eq_prop", "a_entity": <ref>, "a_prop": "<p>", "b_entity": <ref>, "b_prop": "<p>" }`
- `{ "op": "prop_cmp_prop", "a_entity": <ref>, "a_prop": "<p>", "cmp": "lt"|"lte"|"gt"|"gte", "b_entity": <ref>, "b_prop": "<p>" }` (both properties must be `int`; absent 1-hop targets evaluate to `false`)
- `{ "op": "rel_has", "rel": "<r>", "from": <ref>, "to": <ref> }`
- `{ "op": "rel_has_any", "rel": "<r>", "from": <ref> }` **or** `{ "op": "rel_has_any", "rel": "<r>", "to": <ref> }` (bounded occupancy check; supply strictly one of `"from"` or `"to"`; symmetric-aware; performs a bounded linear scan over that relation's edge set—capped by `max_mutable_edges` for mutable relations and `max_source_bytes` for immutable relations—and charges the shared predicate evaluation budget)
- `{ "op": "same_rel_target", "rel_a": "<r1>", "a": <ref>, "rel_b": "<r2>", "b": <ref> }`
- `{ "op": "call_pred", "name": "<pred_name>", "args"?: { "<p>": <ref> } }` (`args` optional for 0-param predicates; circular dependencies fail compilation)

Named predicates live under `"predicates": { "<name>": { "params"?: { "<p>": "<Kind>" }, "expr": <pred> } }`.

---

## 8. Actions, Rules, Effects, Triggers, Views & Endings

- **Action:**
  - **Required keys:** `id`, `label`, `allow_when`, `discover_when`, `rules` (non-empty array).
  - **Optional keys:** `category` (non-empty string <= 64 bytes, defaults to `"action"`), `params` (object mapping param name -> `{ "kind": "<Kind>", "scope"?: <param_scope> }` **or** `"<Kind>"` string; defaults to `{}`). *(Note: `predicates` always uses the string `"<Kind>"` form, while `actions` accepts both.)*
  - **Declarative parameter scopes (`scope`):** Optional per-parameter filter used **only during `observe()`** to bound candidate enumeration without restricting `Session::step()` (preserving unadvertised experimentation). Supported `scope` ops:
    - `{ "op": "rel_to", "rel": "<r>", "target": <ref> }` (candidate has relation `r` to `target`)
    - `{ "op": "rel_from", "rel": "<r>", "source": <ref> }` (`source` has relation `r` to candidate)
    - `{ "op": "prop_eq", "prop": "<p>", "value": <literal> }` (candidate property equals literal)
    - `{ "op": "and", "items": [<param_scope>, ...] }`
    - Scopes may reference other parameters (e.g. `$seller`) and are evaluated in deterministic topological dependency order; cyclic or self-referential scopes fail compilation (`CircularScope`). Every candidate check is metered against `max_predicate_evals_observe`.
  - `allow_when` defines attempt eligibility; `discover_when` controls UI advertisement (both must hold to advertise; an advertised affordance is an **invitation to attempt**, not a guarantee of success). Actions explicitly declaring `"discover_when": { "op": "false" }` bypass observation candidate enumeration completely (zero candidate steps or scope scans charged) while remaining fully executable via `Session::step()`.
  - Each rule has `{ "when"?: <pred>, "effects": [<effect>, ...] }`. First matching rule executes. Any `reject`, `int` bound `reject`, or budget exhaustion rolls back state, step counter, RNG, and provisional narrative completely.
  - **Refusal scrubbing:** Upfront authored `reject` effects and upfront `int` bound rejections with declared `overflow_text`/`underflow_text` (before any provisional mutation or RNG draw) deliver their diegetic `code` and `message` to the player. Any refusal occurring *after* a provisional mutation or RNG draw (including `roll_int` bound violations) is scrubbed to a uniform player refusal (`action_refused`) while preserving the exact cause in the author/debug diagnostic channel (`step_with_diagnostics`).
- **Effects (`op`):**
  - `set_prop`: `{ "op": "set_prop", "entity": <ref>, "prop": "<p>", "value": <literal> }`
  - `copy_prop`: `{ "op": "copy_prop", "from_entity": <ref>, "from_prop": "<p>", "to_entity": <ref>, "to_prop": "<p>" }`
  - `adjust_int`: `{ "op": "adjust_int", "entity": <ref>, "prop": "<p>", "delta": <int> }`
  - `adjust_int_by_prop`: `{ "op": "adjust_int_by_prop", "entity": <ref>, "prop": "<p>", "mode": "add"|"sub", "by_entity": <ref>, "by_prop": "<p>" }` (checked `i128` arithmetic enforcing destination `[min, max]` and `clamp`/`reject` policies)
  - `set_rel`: `{ "op": "set_rel", "rel": "<r>", "from": <ref>, "to": <ref> }`
  - `clear_rel`: `{ "op": "clear_rel", "rel": "<r>", "from": <ref>, "to"?: <ref> }`
  - `roll_int`: `{ "op": "roll_int", "entity": <ref>, "prop": "<p>", "min": <int>, "max": <int> }`
  - `choose_weighted`: `{ "op": "choose_weighted", "options": [ { "weight": <pos_u32>, "effects": [...] } ] }`
  - `call`: `{ "op": "call", "block": "<block_name>", "args"?: { "<p>": <ref> } }` (invokes a declared entry in top-level `blocks`; acyclic and bounded by execution budgets)
  - `first_match`: `{ "op": "first_match", "arms": [ { "when": <pred>, "effects": [...] } ], "else"?: [...] }`. Non-empty ordered arms; first matching arm runs against current provisional state. If no arm matches, run `else` if present; otherwise continue without effect. Both branch effects and the surrounding sequence are in the same transaction. See the [runnable Signal Chime example](../fixtures/examples/signal_chime/author.json).
  - `emit`: `{ "op": "emit", "text": "..." }` (or `"variants"` + `"fallback"`)
  - `emit_cue`: `{ "op": "emit_cue", "asset_id": "<lower_id>", "channel": "sfx"|"ambience"|"music"|"voice"|"image", "alt_text": "<non_empty_accessible_template>" }`
    - `asset_id` must match `[a-z][a-z0-9_]{0,63}` (arbitrary URLs, filesystem paths, and host commands are strictly rejected).
    - `channel` is restricted to the 5 declarative presentation channels (`sfx`, `ambience`, `music`, `voice`, `image`).
    - `alt_text` is mandatory, non-empty after trimming, at most 512 UTF-8 bytes (both raw and rendered), and may not contain ASCII control characters.
    - Cues are transactional: released only on `StepOutcome::Committed` (each carrying its 0-based `order` relative to all committed `narrative` lines and `media_cues`, reconstructable via `StepOutcome::ordered_outputs()`), and discarded completely on refusal, rollback, or budget exhaustion. Both cue count (`max_media_cues_step`, default `16`) and byte size (`asset_id` + `channel` + rendered `alt_text` under `max_narrative_bytes`) are strictly metered.
  - `reject`: `{ "op": "reject", "code": "<non_empty_str>", "text": "..." }` (or `"variants"` + `"fallback"`)
- **Trigger:** `{ "id", "activation": "becomes_true", "when": <pred>, "effects": [...] }` (only `"becomes_true"` is supported; runs at most once per transition in array order when `when` flips `false -> true`).
- **View:** `{ "id", "title", "sections": [ ... ] }` with section `"kind"`:
  - `"text"`: `{ "kind": "text", "title"?: "...", "text": "..." | ("variants" + "fallback") }`
  - `"entity_list"`: `{ "kind": "entity_list", "title": "...", "entity_kind": "<Kind>", "filter": <pred using $self>, "label": "<template using $self>" }`
  - `"property_list"`: `{ "kind": "property_list", "title": "...", "entries": [ { "entity": <ref>, "prop": "<p>", "label": "...", "visible_when"?: <pred> } ] }`
- **Ending:** `{ "id", "when": <pred>, "text": "..." | ("variants" + "fallback") }` (evaluated in **array declaration order** after triggers settle; first match ends the session).
