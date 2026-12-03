# ThinkBrain World Core — Experimental Authoring Guide (`thinkbrain-core-exp-0`)

> **Experimental status:** `thinkbrain-core-exp-0` is an experimental authoring and interchange schema. It is **not yet frozen** and will evolve through M1–M3 before v1.0.

This standalone guide documents everything needed to author, validate, observe, and playtest a world without reading engine source code.

---

## 1. CLI Commands & JSON Conventions

```bash
thinkbrain validate <world.json> [--json]
thinkbrain observe  <world.json> [--seed <u64>] [--json]
thinkbrain run      <world.json> --events <events.json> [--seed <u64>] [--json]
```

- **Strict world/snapshot JSON:** Duplicate object keys, unsupported world-schema keys, and excessive depth/node/byte counts fail closed under their respective limits. The current experimental CLI event-file runner uses ordinary Serde deserialization; it is a local creator tool, not a bounded untrusted-event-file ingress. Its event-file parsing does not provide the same strictness or limits.
- **Lossless `u64` JSON fields:** CLI JSON output encodes unsigned 64-bit counters and seeds (`step`, `seed`, `rng_seed`, `rng_state`) as decimal strings (e.g., `"step": "0"`, `"seed": "42"`) so JavaScript/WASM hosts never lose precision above $2^{53}-1$. *(Note: signed `i64` property values currently serialize as JSON numbers; a lossless signed `i64` external representation will be finalized in M1a before WASM/JS integration.)*
- **`events.json` format:** A JSON array of typed `player_action` objects. For 0-parameter actions, `"bindings"` may be omitted or `{}`:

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
  "schema_version": "thinkbrain-core-exp-0",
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
| `schema_version` | **Required** | Must be `"thinkbrain-core-exp-0"` |
| `world_id` | **Required** | Lowercase identifier `[a-z][a-z0-9_]{0,63}` |
| `kinds` | **Required** | Non-empty object: `KindName` (`[A-Za-z][A-Za-z0-9_]{0,63}`) -> `{ "properties"?: { ... } }` |
| `entities` | **Required** | Array of `{ "id": "<lower_id>", "kind": "<KindName>", "props"?: { ... } }` (omitted `props` inherit declared defaults) |
| `actions` | **Required** | Array of action objects (may be `[]` for empty test worlds) |
| `relations` | Optional | Object mapping `rel_name` (`[a-z][a-z0-9_]{0,63}`) -> relation definition |
| `initial_relations` | Optional | Array of `{ "rel": "<rel_name>", "from": "<entity_id>", "to": "<entity_id>" }` |
| `predicates` | Optional | Object of reusable pure named predicates |
| `triggers` | Optional | Array of `becomes_true` post-action triggers (evaluated in declaration order, at most once per transition) |
| `views` | Optional | Array of pure read-only player Views |
| `endings` | Optional | Array of endings evaluated in **array declaration order** (first matching ending wins) |

---

## 4. Property Types

Inside `kinds.<Kind>.properties.<prop_name>` (`[a-z][a-z0-9_]{0,63}`):
- **`bool`:** `{ "type": "bool", "default": false }`
- **`int`:** `{ "type": "int", "default": 0, "min"?: -100, "max"?: 100, "overflow_policy"?: "clamp" | "reject", "underflow_policy"?: "clamp" | "reject" }`
  - `min`, `max`, `overflow_policy`, and `underflow_policy` are optional. Omitted policies default to `"clamp"`; unrecognized policy strings fail compilation.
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
| View `entity_list.label` | Yes (`$self`) | No (string only) |
| `view.title`, section `title`, `property_list` entry `label` | No (plain static strings) | No |

**Render timing:** `emit` renders immediately against live **provisional** state (so it reflects preceding effects in the same rule) and is discarded on rollback. `reject` renders against **committed** state; post-mutation/RNG refusals are scrubbed as described below. Resource exhaustion remains distinguishable from ordinary refusal, and deliberately authored committed-state revelations or commit/refuse outcomes may convey information.

---

## 7. Predicates (`op`)

- `{ "op": "true" }` / `{ "op": "false" }`
- `{ "op": "and", "items": [<pred>, ...] }` / `{ "op": "or", "items": [<pred>, ...] }` / `{ "op": "not", "item": <pred> }`
- `{ "op": "entity_neq", "a": <ref>, "b": <ref> }` / `{ "op": "entity_lt", "a": <ref>, "b": <ref> }`
- `{ "op": "prop_eq", "entity": <ref>, "prop": "<p>", "value": <literal> }`
- `{ "op": "prop_cmp", "entity": <ref>, "prop": "<p>", "cmp": "lt"|"lte"|"gt"|"gte", "value": <int> }`
- `{ "op": "prop_eq_prop", "a_entity": <ref>, "a_prop": "<p>", "b_entity": <ref>, "b_prop": "<p>" }`
- `{ "op": "rel_has", "rel": "<r>", "from": <ref>, "to": <ref> }`
- `{ "op": "same_rel_target", "rel_a": "<r1>", "a": <ref>, "rel_b": "<r2>", "b": <ref> }`
- `{ "op": "call_pred", "name": "<pred_name>", "args"?: { "<p>": <ref> } }` (`args` optional for 0-param predicates; circular dependencies fail compilation)

Named predicates live under `"predicates": { "<name>": { "params"?: { "<p>": "<Kind>" }, "expr": <pred> } }`.

---

## 8. Actions, Rules, Effects, Triggers, Views & Endings

- **Action:**
  - **Required keys:** `id`, `label`, `allow_when`, `discover_when`, `rules` (non-empty array).
  - **Optional keys:** `category` (non-empty string <= 64 bytes, defaults to `"action"`), `params` (object mapping param name -> `{ "kind": "<Kind>" }` **or** `"<Kind>"` string; defaults to `{}`). *(Note: `predicates` always uses the string `"<Kind>"` form, while `actions` accepts both.)*
  - `allow_when` defines attempt eligibility; `discover_when` controls UI advertisement (both must hold to advertise; an advertised affordance is an **invitation to attempt**, not a guarantee of success).
  - Each rule has `{ "when"?: <pred>, "effects": [<effect>, ...] }`. First matching rule executes. Any `reject`, `int` bound `reject`, or budget exhaustion rolls back state, step counter, RNG, and provisional narrative completely.
  - **Refusal scrubbing:** Upfront authored `reject` effects (before any provisional mutation or RNG draw) deliver their diegetic `code` and `message` to the player. Any refusal occurring *after* a provisional mutation or RNG draw is scrubbed to a uniform player refusal (`action_refused`) while preserving the exact cause in the author/debug diagnostic channel (`step_with_diagnostics`).
- **Effects (`op`):**
  - `set_prop`: `{ "op": "set_prop", "entity": <ref>, "prop": "<p>", "value": <literal> }`
  - `copy_prop`: `{ "op": "copy_prop", "from_entity": <ref>, "from_prop": "<p>", "to_entity": <ref>, "to_prop": "<p>" }`
  - `adjust_int`: `{ "op": "adjust_int", "entity": <ref>, "prop": "<p>", "delta": <int> }`
  - `set_rel`: `{ "op": "set_rel", "rel": "<r>", "from": <ref>, "to": <ref> }`
  - `clear_rel`: `{ "op": "clear_rel", "rel": "<r>", "from": <ref>, "to"?: <ref> }`
  - `roll_int`: `{ "op": "roll_int", "entity": <ref>, "prop": "<p>", "min": <int>, "max": <int> }`
  - `choose_weighted`: `{ "op": "choose_weighted", "options": [ { "weight": <pos_u32>, "effects": [...] } ] }`
  - `emit`: `{ "op": "emit", "text": "..." }` (or `"variants"` + `"fallback"`)
  - `reject`: `{ "op": "reject", "code": "<non_empty_str>", "text": "..." }` (or `"variants"` + `"fallback"`)
- **Trigger:** `{ "id", "activation": "becomes_true", "when": <pred>, "effects": [...] }` (only `"becomes_true"` is supported; runs at most once per transition in array order when `when` flips `false -> true`).
- **View:** `{ "id", "title", "sections": [ ... ] }` with section `"kind"`:
  - `"text"`: `{ "kind": "text", "title"?: "...", "text": "..." | ("variants" + "fallback") }`
  - `"entity_list"`: `{ "kind": "entity_list", "title": "...", "entity_kind": "<Kind>", "filter": <pred using $self>, "label": "<template using $self>" }`
  - `"property_list"`: `{ "kind": "property_list", "title": "...", "entries": [ { "entity": <ref>, "prop": "<p>", "label": "...", "visible_when"?: <pred> } ] }`
- **Ending:** `{ "id", "when": <pred>, "text": "..." | ("variants" + "fallback") }` (evaluated in **array declaration order** after triggers settle; first match ends the session).
