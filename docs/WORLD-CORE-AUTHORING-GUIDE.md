# ThinkBrain World Core — Experimental Authoring Guide (`thinkbrain-core-exp-0`)

This standalone guide documents the experimental ADR-002 JSON schema and CLI workflow. It is intended to be sufficient for an independent creator to author, validate, observe, and playtest a small world without reading engine internals.

## 1. CLI Commands

```bash
thinkbrain validate <world.json> [--json]
thinkbrain observe  <world.json> [--seed <u64>] [--json]
thinkbrain run      <world.json> --events <events.json> [--seed <u64>] [--json]
```

An `events.json` file is a JSON array of typed player actions:

```json
[
  { "kind": "player_action", "action_id": "my_action", "bindings": { "param_name": "entity_id" } }
]
```

## 2. Top-Level World Schema

Allowed root keys (strict JSON — no duplicate keys, no unknown root keys):
- `schema_version`: must be `"thinkbrain-core-exp-0"`
- `world_id`: lowercase identifier `[a-z][a-z0-9_]{0,63}`
- `kinds`: non-empty object mapping `KindName` (`[A-Za-z][A-Za-z0-9_]{0,63}`) -> `{ "properties": { ... } }`
- `relations`: optional object mapping `rel_name` -> relation definition
- `entities`: array of `{ "id": "<lower_id>", "kind": "<KindName>", "props": { ... } }`
- `initial_relations`: optional array of `{ "rel": "<rel_name>", "from": "<entity_id>", "to": "<entity_id>" }`
- `predicates`: optional object of reusable pure named predicates
- `actions`: array of action definitions
- `triggers`: optional array of edge-triggered (`becomes_true`) post-action consequences
- `views`: optional array of pure read-only player Views
- `endings`: optional array of prioritized ending checks

## 3. Property Types

Each property inside `kinds.<Kind>.properties.<prop_name>` has `"type"`:
- `"bool"`: `{ "type": "bool", "default": false }`
- `"int"`: `{ "type": "int", "default": 0, "min": 0, "max": 10, "overflow_policy": "clamp" | "reject", "underflow_policy": "clamp" | "reject" }` (`min`, `max`, and policies are optional; policies default to `"clamp"`, unknown policies fail compilation)
- `"enum"`: `{ "type": "enum", "values": ["a", "b"], "default": "a" }`
- `"text"`: `{ "type": "text", "max_bytes": 128, "default": "" }` (`1..=4096`)

Entity-to-entity links are modeled with `relations`, not property types.

## 4. Relations

```json
"rel_name": {
  "from_kinds": ["KindA"],
  "to_kinds": ["KindB"],
  "cardinality": "one_to_one" | "many_to_one" | "many_to_many",
  "symmetric": false,
  "mutable": true
}
```
- `many_to_one`: at most one target per `from`; `set_rel` atomically replaces the old target (authoritative containment).
- `symmetric: true`: allowed only when `cardinality == "many_to_many"` and `from_kinds == to_kinds`.
- `mutable: false`: immutable structural relation; cannot be changed by effects or snapshots.

## 5. Entity References & Templates

Anywhere an entity reference is accepted:
- Literal entity ID: `"entity_id"`
- Bound parameter: `"$param"` (inside actions, predicates, or View `entity_list` using `"$self"`)
- 1-hop relation target (never chained): `{ "rel_target": "rel_name", "of": "entity_id_or_$param" }` (requires `one_to_one` or `many_to_one` relation)

Plain-text templates support compile-time validated slots:
- `{entity_id.prop}`, `{$param.prop}`, `{rel_target(rel_name, entity_or_$param).prop}`
- Escape literal braces as `{{` and `}}`.

Text specifications accept either `"text": "..."` OR `"variants": [ { "when": <pred>, "text": "..." } ], "fallback": "..."`.

## 6. Predicates (`op`)

- `{ "op": "true" }` / `{ "op": "false" }`
- `{ "op": "and", "items": [<pred>, ...] }` / `{ "op": "or", "items": [<pred>, ...] }` / `{ "op": "not", "item": <pred> }`
- `{ "op": "entity_neq", "a": <ref>, "b": <ref> }` / `{ "op": "entity_lt", "a": <ref>, "b": <ref> }`
- `{ "op": "prop_eq", "entity": <ref>, "prop": "<p>", "value": <literal> }`
- `{ "op": "prop_cmp", "entity": <ref>, "prop": "<p>", "cmp": "lt"|"lte"|"gt"|"gte", "value": <int> }`
- `{ "op": "prop_eq_prop", "a_entity": <ref>, "a_prop": "<p>", "b_entity": <ref>, "b_prop": "<p>" }`
- `{ "op": "rel_has", "rel": "<r>", "from": <ref>, "to": <ref> }`
- `{ "op": "same_rel_target", "rel_a": "<r1>", "a": <ref>, "rel_b": "<r2>", "b": <ref> }`
- `{ "op": "call_pred", "name": "<pred_name>", "args": { "<p>": <ref> } }` (no cyclic calls)

Named predicates live under `"predicates": { "<name>": { "params": { "<p>": "<Kind>" }, "expr": <pred> } }`.

## 7. Actions, Rules, Effects, Triggers, Views, and Endings

- **Action:** `{ "id", "category", "label": "<template>", "params": { "<p>": { "kind": "<Kind>" } }, "allow_when": <pred>, "discover_when": <pred>, "rules": [ { "when"?: <pred>, "effects": [<effect>, ...] } ] }`
  - `allow_when` defines attempt eligibility; `discover_when` controls UI advertisement (both must hold to advertise; an action is an invitation to attempt, not a guarantee of success).
  - First matching rule runs. Any `reject`, `int` bound `reject`, or budget error rolls back state, step counter, RNG, and provisional narrative completely.
- **Effects (`op`):**
  - `set_prop`: `{ "op": "set_prop", "entity": <ref>, "prop": "<p>", "value": <literal> }`
  - `copy_prop`: `{ "op": "copy_prop", "from_entity": <ref>, "from_prop": "<p>", "to_entity": <ref>, "to_prop": "<p>" }`
  - `adjust_int`: `{ "op": "adjust_int", "entity": <ref>, "prop": "<p>", "delta": <int> }`
  - `set_rel`: `{ "op": "set_rel", "rel": "<r>", "from": <ref>, "to": <ref> }`
  - `clear_rel`: `{ "op": "clear_rel", "rel": "<r>", "from": <ref>, "to"?: <ref> }`
  - `roll_int`: `{ "op": "roll_int", "entity": <ref>, "prop": "<p>", "min": <int>, "max": <int> }`
  - `choose_weighted`: `{ "op": "choose_weighted", "options": [ { "weight": <pos_int>, "effects": [...] } ] }`
  - `emit`: `{ "op": "emit", "text": "..." }` (or `"variants"` + `"fallback"`)
  - `reject`: `{ "op": "reject", "code": "<code_id>", "text": "..." }` (rendered against committed state; rolls back transaction)
- **Trigger:** `{ "id", "activation": "becomes_true", "when": <pred>, "effects": [...] }` (runs at most once per transition in declared order when `when` flips `false -> true`).
- **View:** `{ "id", "title", "sections": [ ... ] }` where each section has `"kind"`:
  - `"text"`: `{ "kind": "text", "title"?: "...", "text": "..." | ("variants" + "fallback") }`
  - `"entity_list"`: `{ "kind": "entity_list", "title": "...", "entity_kind": "<Kind>", "filter": <pred using $self>, "label": "<template using $self>" }`
  - `"property_list"`: `{ "kind": "property_list", "title": "...", "entries": [ { "entity": <ref>, "prop": "<p>", "label": "...", "visible_when"?: <pred> } ] }`
- **Ending:** `{ "id", "when": <pred>, "text": "..." }` (evaluated in priority order after triggers settle).
