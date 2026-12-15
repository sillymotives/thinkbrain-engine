# ThinkBrain Creator Workshop — Authoring Guide

> **Experimental status:** The ThinkBrain Creator Workshop (`thinkbrain-author-exp-1`, `thinkbrain-core-exp-1`, `thinkbrain-text-exp-1`, `thinkbrain-snapshot-exp-2`) is an active M3 authoring environment, not a frozen v1.0 public contract. Earlier `thinkbrain-core-exp-0`, `thinkbrain-author-exp-0`, `thinkbrain-snapshot-exp-0`, and `thinkbrain-snapshot-exp-1` formats are **historical and retired** — the CLI refuses them rather than silently migrating.

This guide is a standalone reference for authoring, validating, diagnosing, checkpointing, and playtesting a ThinkBrain world using only the published Workshop tools and documentation.

**Related detailed references:**
- Direct World Core schema reference: [WORLD-CORE-AUTHORING-GUIDE.md](WORLD-CORE-AUTHORING-GUIDE.md)
- Compositional text adapter reference: [TEXT-ADAPTER-EXP1.md](TEXT-ADAPTER-EXP1.md)
- Preset specifications: [M3A1-SPATIAL-AUTHORING.md](M3A1-SPATIAL-AUTHORING.md), [M3A2-RECORDS-DEDUCTIONS.md](M3A2-RECORDS-DEDUCTIONS.md), [M3A2B-JOURNAL-PRESET.md](M3A2B-JOURNAL-PRESET.md)
- Checkpointing details: [CREATOR-CHECKPOINTS.md](CREATOR-CHECKPOINTS.md)

---

## 1. Quickstart: Creating & Running a World from Scratch

A complete, verified starter world lives in `fixtures/examples/lantern_watch/`:
- `fixtures/examples/lantern_watch/author.json` — a 2-room authoring world (`thinkbrain-author-exp-1`) using `spatial` and `record` presets plus hand-written items, actions, a view, and an ending.
- `fixtures/examples/lantern_watch/grammar.json` — a compositional text sidecar (`thinkbrain-text-exp-1`) with phrase groups, lexicon, scoped slots, read-only commands, a bare-command selector, diagnostics, and presentation config.
- `fixtures/examples/lantern_watch/events.json` — a deterministic typed-event transcript reaching the ending.

Build the CLI once from the repository root:

```sh
cargo build --locked -p thinkbrain-cli
```

Then run the full Workshop workflow against the starter world:

```sh
# 1. Discover every action ID (hand-written and preset-generated) and its required parameters
cargo run --locked -p thinkbrain-cli -- compile fixtures/examples/lantern_watch/author.json --list-actions

# 2. Inspect authored vs. lowered sizes and per-preset / per-view budget usage
cargo run --locked -p thinkbrain-cli -- compile fixtures/examples/lantern_watch/author.json --report

# 3. Emit deterministic Core JSON to a fresh path and validate it
cargo run --locked -p thinkbrain-cli -- compile fixtures/examples/lantern_watch/author.json --emit-core > /tmp/lantern_watch.core.json
cargo run --locked -p thinkbrain-cli -- validate /tmp/lantern_watch.core.json --json

# 4. Validate the text grammar sidecar and inspect text budgets & runtime ceilings
cargo run --locked -p thinkbrain-cli -- check-text fixtures/examples/lantern_watch/author.json --aliases fixtures/examples/lantern_watch/grammar.json

# 5. Replay the typed-event transcript deterministically
cargo run --locked -p thinkbrain-cli -- run /tmp/lantern_watch.core.json --events fixtures/examples/lantern_watch/events.json --seed 42

# 6. Play interactively with text commands (type `help` or `q`)
cargo run --locked -p thinkbrain-cli -- play-text fixtures/examples/lantern_watch/author.json --aliases fixtures/examples/lantern_watch/grammar.json --seed 42
```

> **Tip:** Always emit `--emit-core` to a fresh temporary file and rename on success; shell redirection (`>`) truncates an existing target file even when compilation fails.

### How the two file layers fit together

1. **World file (`thinkbrain-author-exp-1` or raw `thinkbrain-core-exp-1`)** — owns authoritative state, deterministic rules, predicates, effects, views, and endings. Author documents lower offline into pure Core JSON; Core never sees presets.
2. **Text sidecar (`thinkbrain-text-exp-1`, optional)** — translates bounded player-typed commands into typed Core events or read-only observation renderings. It reads **only** the player-facing `Observation` and never inspects hidden world state or mutates state outside Core.

---

## 2. Kinds, Entities, Properties, and Relations

Every world declares typed state upfront. Unknown JSON keys and duplicate keys fail closed everywhere.

### Identifiers
- `world_id`, entity IDs, property names, relation names, action/trigger/view/ending/block/preset IDs, enum values: lowercase `[a-z][a-z0-9_]{0,63}`.
- Kind names: `[A-Za-z][A-Za-z0-9_]{0,63}` (by convention PascalCase, e.g. `Item`, `Room`).

### Kinds & Properties
```json
"kinds": {
  "Item": {
    "properties": {
      "name": { "type": "text", "max_bytes": 64, "default": "" },
      "charges": {
        "type": "int",
        "default": 2,
        "min": 0,
        "max": 5,
        "overflow_policy": "reject",
        "underflow_policy": "reject",
        "underflow_text": "No charges remain."
      },
      "state": { "type": "enum", "values": ["cold", "warm", "lit"], "default": "cold" },
      "carried": { "type": "bool", "default": false }
    }
  }
}
```

- **`bool`:** `{ "type": "bool", "default": false }`
- **`int`:** 64-bit signed integer with optional `min`, `max`, `overflow_policy`/`underflow_policy` (`"clamp"` default, or `"reject"`), and optional `overflow_text`/`underflow_text` (permitted only with `"reject"`, `<= 256` bytes). For conserved resources like currency, always use `"min": 0` and `"reject"` policies.
- **`enum`:** `{ "type": "enum", "values": [...], "default": "..." }`
- **`text`:** `{ "type": "text", "max_bytes": 1..=4096, "default": "..." }`

### Entities
```json
"entities": [
  { "id": "brass_lantern", "kind": "Item", "props": { "name": "Brass Lantern" } }
]
```
Omitted properties inherit their Kind's declared defaults.

### Relations
Entity-to-entity links are declared as typed relations (there is no `entity_ref` property type):

```json
"relations": {
  "item_in": {
    "from_kinds": ["Item"],
    "to_kinds": ["watch_room_kind"],
    "cardinality": "many_to_one",
    "mutable": true
  }
},
"initial_relations": [
  { "rel": "item_in", "from": "brass_lantern", "to": "watch_room_guardroom" }
]
```

- `cardinality`: `"one_to_one"`, `"many_to_one"` (at most one outgoing target; `set_rel` atomically replaces the old target), or `"many_to_many"` (optional `"symmetric": true` when `from_kinds == to_kinds`).
- `mutable`: `false` makes structural edges immutable at runtime and excludes them from snapshots.

---

## 3. Actions, Predicates, Effects, Triggers, Views, and Endings

### Entity references (`<ref>`)
- Static entity ID: `"brass_lantern"`
- Bound parameter: `"$item"` (or `"$self"` inside a View `entity_list`)
- Single-hop relation target (never chained; `one_to_one` or `many_to_one` only): `{ "rel_target": "watch_location", "of": "watch_player" }`

### Predicates (`op`)
- Boolean logic: `true`, `false`, `and` (`items`), `or` (`items`), `not` (`item`)
- Identity/order: `entity_neq` (`a`, `b`), `entity_lt` (`a`, `b`)
- Properties: `prop_eq` (`entity`, `prop`, `value`), `prop_cmp` (`entity`, `prop`, `cmp`: `lt|lte|gt|gte`, `value`), `prop_eq_prop`, `prop_cmp_prop`
- Relations: `rel_has` (`rel`, `from`, `to`), `rel_has_any` (`rel`, strictly one of `from` or `to`), `same_rel_target` (`rel_a`, `a`, `rel_b`, `b`)
- Named predicates: `call_pred` (`name`, optional `args`) referencing top-level `"predicates": { "<name>": { "params"?: { "<p>": "<Kind>" }, "expr": <pred> } }` (acyclic).

### Actions, parameter scopes, and rules
```json
{
  "id": "take_item",
  "category": "inventory",
  "label": "Take {$item.name}",
  "params": {
    "item": {
      "kind": "Item",
      "scope": { "op": "prop_eq", "prop": "carried", "value": false }
    }
  },
  "allow_when": { "op": "prop_eq", "entity": "$item", "prop": "carried", "value": false },
  "discover_when": { "op": "true" },
  "rules": [
    {
      "when": { "op": "prop_eq", "entity": "$item", "prop": "lit", "value": true },
      "effects": [{ "op": "reject", "code": "too_hot", "text": "The {$item.name} is too hot." }]
    },
    {
      "effects": [
        { "op": "set_prop", "entity": "$item", "prop": "carried", "value": true },
        { "op": "emit", "text": "You pick up the {$item.name}." }
      ]
    }
  ]
}
```

- **`params`:** Either `"<Kind>"` or `{ "kind": "<Kind>", "scope"?: <scope> }`. `scope` (`rel_to`, `rel_from`, `prop_eq`, `and`) bounds candidate enumeration during `observe()` **only**; it never restricts explicit `Session::step()` calls.
- **`rules`:** Evaluated in order; the **first** rule whose `when` holds (or omits `when`) executes.
- **Atomicity & refusal scrubbing:** Any `reject` effect, `int` bound `reject`, absent relation target in an effect, or budget exhaustion rolls back every state change, step increment, RNG draw, and provisional narrative. Upfront `reject` effects (before any provisional mutation or RNG draw) deliver their authored refusal text to the player; post-mutation or RNG-tainted refusals are scrubbed to uniform `action_refused` so hidden state cannot leak.

### Effects (`op`)
- `set_prop`, `copy_prop`, `adjust_int`, `adjust_int_by_prop`
- `set_rel`, `clear_rel`
- `roll_int`, `choose_weighted` (deterministic seeded RNG)
- `call` (`block`, optional `args`) invoking reusable effect sequences in top-level `"blocks": { "<name>": { "params"?: {...}, "effects": [...] } }` (acyclic)
- `first_match` (`arms`: ordered `{ "when": <pred>, "effects": [...] }` entries; optional `else` effect array): choose the first matching arm against the current provisional state, then continue the surrounding effect sequence. No matching arm and no `else` is a no-op.
- `emit` (`text` or `variants` + `fallback`), `emit_cue` (`asset_id`, `channel`: `sfx|ambience|music|voice|image`, `alt_text`)
- `reject` (`code`, `text` or `variants` + `fallback`)

### Reusing effects and counting committed actions

A reusable block is declared in `core.blocks` (raw Core: top-level `blocks`). For example, the complete, original [Signal Chime example](../fixtures/examples/signal_chime/author.json) calls a parameterized block using `{"op":"call","block":"tick","args":{"target":"chime"}}`, and uses `first_match` to choose a cue and narrative from the updated count. It also demonstrates rollback of both the counter and an emitted cue when a later effect rejects the action.

`call_block` and `name` are **not** the effect syntax. The block declaration's parameter names map to Kind strings; calls supply entity references for every parameter. For enum inequality, use `{"op":"not","item":{"op":"prop_eq","entity":"chime","prop":"state","value":"ready"}}` (substitute a real entity/property/value); no separate `prop_neq` operator is required.

Run the example from the repository root:

```sh
thinkbrain compile fixtures/examples/signal_chime/author.json --emit-core > /tmp/signal_chime.core.json
thinkbrain validate /tmp/signal_chime.core.json --json
thinkbrain run /tmp/signal_chime.core.json --events fixtures/examples/signal_chime/events.json --seed 42 --json
```

Use a new output path. The example's first action is deliberately refused, leaving the observation unchanged and emitting no committed cue; the next two actions decrement the count, with the final one emitting the chime and reaching the ending.

There is no automatic per-step hook or wall-clock tick. If every committed action must advance an authored clock, call a shared block in every successful rule, **including generated actions**. Use `compile --emit-core` and `compile --list-actions` to inspect generated declarations and their owners. For a spatial preset's move action, copy its full generated declaration into an owner-checked `replacements` entry and append the tick call to the successful movement rule (not refusal rules). Preserve existing guards, IDs, position, and parameters. Recompile and test both blocked and successful movement. See [spatial authoring](M3A1-SPATIAL-AUTHORING.md). Do not emulate a per-step hook with `becomes_true`: it fires on a false-to-true transition, not on every commit. Use explicit time-advance actions for simulated time.

Audio is declarative: `emit_cue` requests presentation of a locally resolved asset with an accessible text alternative. CLI playtests show the text; actual audio decoding/playback belongs to the Reader host, not Core. See [media cue semantics](WORLD-CORE-AUTHORING-GUIDE.md#8-actions-rules-effects-triggers-views--endings).

### Triggers, Views, and Endings
- **`triggers`:** `{ "id", "activation": "becomes_true", "when": <pred>, "effects": [...] }`. Fires at most once per step in declaration order when `when` transitions `false -> true`.
- **`views`:** Read-only player projections with `"text"`, `"entity_list"` (uses `$self`), and `"property_list"` (optional `visible_when`) sections.
- **`endings`:** `{ "id", "when": <pred>, "text": "..." | ("variants" + "fallback") }`. Evaluated in array order after triggers settle; the first matching ending closes the session.

---

## 4. Workshop Presets & Discovering Generated Action IDs

An authoring document (`"schema_version": "thinkbrain-author-exp-1"`) has four sections:
- `world_id` (required)
- `core` (optional raw Core fragment sections: `kinds`, `relations`, `predicates`, `blocks`, `entities`, `initial_relations`, `actions`, `triggers`, `views`, `endings`)
- `presets` (optional ordered array of presets)
- `replacements` (optional array of `{ "owner", "section", "id", "declaration" }` replacing one preset-owned declaration while preserving ID and position)

### Available presets and their generated IDs

| Preset `kind` | Instance `id` example | Generated actions | Key generated entities / relations / views |
| --- | --- | --- | --- |
| `spatial` | `watch` | `watch_move` (`params: { exit: watch_exit_kind }` scoped) | `watch_player`, `watch_room_<local>`, `watch_exit_<local>`, `watch_location`, `watch_from`, `watch_to`, `watch_visible`, view `watch_scene` |
| `discoveries` | `curiosity` | *(none — attaches to listed actions)* | `curiosity_state` flags, prefix/threshold predicates, optional progress view |
| `record` | `signal_log` | `signal_log_draft_<value>`, `signal_log_restore`, `signal_log_discard`, `signal_log_commit` (all 0-param) | `signal_log_record` (`official`, `pending`, `revisions`) |
| `deductions` | `analysis` | `analysis_compare` (`params: { a: <EvidenceKind>, b: <EvidenceKind> }`) | `analysis_insight_<pair>` (`seen` bool) |
| `journal` | `registry` | *(none — attaches to `record` presets via `"journal": "registry"`)* | `registry_journal`, `registry_journal_slot_000..`, `registry_journal_cursor`, `registry_journal_next`, per-record `<rec>_journal_append` block |
| `record_desk` | `desk` | `desk_discard_all` (0-param, hidden; omitted with `"discard_all": false`) | views named by the author for the ledger, record inspection, the archival diff and pending drafts, over records declared by earlier `record` presets (see [M3A2-RECORDS-DEDUCTIONS.md](M3A2-RECORDS-DEDUCTIONS.md)) |

**What `spatial` does not generate.** A `spatial` instance generates its own actor, room and exit kinds, the player, rooms, exits, the player's location, one move action and one scene view. It places no items or characters and has no containment or arrival narration. A world that needs those writes its rooms, exits and placement in raw Core instead, as the synthetic seed vault does (`fixtures/synthetic/seed_vault/author.json`). Raw Core and presets can be mixed in one author document.

### Never guess generated IDs or sizes — use Cartographer tools

```sh
# List every action ID, category, label, parameter kind/scope, and preset owner
thinkbrain compile author.json --list-actions
thinkbrain compile author.json --list-actions --json

# Inspect authored vs. lowered bytes/nodes, section caps, per-preset attribution, and view sizes
thinkbrain compile author.json --report
thinkbrain compile author.json --report --json
```

Both commands work on `thinkbrain-author-exp-1` documents **and** raw `thinkbrain-core-exp-1` worlds. They are creator-side inspection tools and are never exposed to players or Reader runtimes.

---

## 5. Text Grammar, Phrase Groups, and Scoped Slots (`thinkbrain-text-exp-1`)

A text sidecar maps normalized player input (lowercase, collapsed whitespace, `<= 256` bytes, no control chars except tab) into typed Core events or read-only text output.

### Building blocks
- **`phrases`:** Reusable literal phrase groups (no nested `@`, `{`, `}`, `[`, `]`), e.g. `"take": ["take", "pick up", "grab"]`. Up to 256 groups, 64 variants each.
- **`lexicon`:** Maps noun spellings to validated entity IDs (`"phrase"` or non-empty `"phrases"`). One entity can have many spellings; one spelling can map to multiple entities (disambiguated by observation visibility and slot constraints).
- **`routes`:** Optional exact-phrase routes (`phrase`, `action_id`, optional `bindings`, optional `requires_visible`). Exact routes remain first-class whenever a one-off phrase is clearest.
- **`patterns`:** Compositional templates using:
  - `@group` (up to 2 per template),
  - `[word]` explicit optional **single literal token** (up to 2 per template); `[to the]` is invalid. `[to] [the]` permits either word independently; use separate templates or a phrase group if the two-word phrase must be optional as a unit,
  - `0`, `1`, or `2` whole-token `{slot}` placeholders (every template in a pattern's `templates` array must declare the exact same slots in the exact same order, and every pattern must start with a literal token other than `q`, `quit`, or digits).
  - **Typed slots** match an action parameter name and bind that parameter.
  - **Fixed `bindings`** supply constant parameter values (automatically required to be visible).
  - **Match-only slots** (not an action parameter) require a non-empty `"slots": { "<name>": { "allow": [...] } }` list. For a zero-parameter action, a pattern such as `ring {object}` with `"slots":{"object":{"allow":["chime"]}}` matches the visible noun without passing a parameter. Do not add a fixed binding to a zero-parameter action.
  - **Slot restrictions:** `"allow"` or `"exclude"` (mutually exclusive) and optional `"scope": { "view": "<view_id>", "section": "<section_title>" }` restricting matching strictly to entities currently listed in that player-visible `EntityList` section (for example `"Items here"` vs `"Carried"`).
  - **Pair restrictions:** `"allow_pairs"` or `"exclude_pairs"` (2-slot patterns only).
  - **Affordance gate:** `"requires_advertised": true` (default `false`) requires the resolved `(action_id, bindings)` to be currently present in `Observation.affordances`. Leave `false` on unadvertised experimentation actions (`discover_when: false`).

---

## 6. Read-Only Commands (`reads`), Bare Selectors (`selectors`), and `presentation`

### Read-only commands (`reads`)
Commands like `look`, `inventory`, `log`, `help`, or `inspect <item>` never mutate world state, advance `step`, or consume RNG:
- Render static `"lines"` and/or a validated `"view"` from the current `Observation`.
- Customize layout with `section_titles` (filter + order), `section_labels` (rename headers), `entry_prefix` (filter `PropertyList` labels), `inline_lists: true` (`list_separator`, default `", "`), `show_view_title`, `show_section_titles` (`false` omits the `"Title: "` prefix on inline lists too), `header`, `empty`, and `footer`.

### Context-sensitive bare commands (`selectors`)
Dispatch a single bare command (such as `stamp` or `discard`) purely from `PropertyList` entries in a validated `view`:
- `0` active cases → renders `none_lines` (read-only).
- `1` active case → dispatches that case's typed `Event::PlayerAction`.
- `2+` active cases → renders `many_lines` with `{matches}` replaced by the active cases' `display` labels (read-only clarification).

### Fallback diagnostics (`diagnostics`)
Evaluated **only** when all routes, patterns, reads, and selectors yield `Unknown`:
- Support 0–2 slots: visible entity `{slot}` (requires non-empty `allow` list and optional `scope`), multi-word free-text `{*capture}` wildcards, and exact single-word `{*capture:word}` wildcards. Two multi-word captures require a non-empty literal or `@group` separator between them; adjacent captures are allowed when at least one is `{*name:word}` (fixing an unambiguous split boundary).
- Placeholders (`{slot}` or `{capture}`, without `:word`) interpolate **only** the player's own normalized typed spelling — never internal entity IDs or hidden state.
- Capture-first templates (starting with `{*capture}` or `{*capture:word}` and anchored by at least one literal, `@group`, or visible entity slot) are evaluated strictly after literal-first diagnostics. Capture-only templates with no anchor are rejected.
- Phrase groups in diagnostics are matched compactly without expanding into separate compiled entries, while still enforcing effective expansion (`128`), `capture-first` (`64`), and index fan-out (`4,096`) limits.

### Presentation (`presentation`)
- `opening_lines`: printed once at step 0 before the first prompt.
- `ended_lines` / `ended_by_id`: post-ending reminders supporting `{ending_id}` and `{ending_text}`. If an ending is reached with no configured response, `play-text` exits cleanly without looping.
- `refusal_prefix`: defaults to `"Not completed: "`; set `""` to print authored Core refusal prose bare.
- `unknown_message` / `ambiguous_message`: customize fallback prompts.

---

## 7. Visibility Semantics

Keep three distinct layers clear when designing a world:

1. **Core eligibility (`allow_when`):** Whether `Session::step()` permits attempting an action. Core is always the final authority.
2. **Core advertisement (`discover_when` + `allow_when` + param `scope`):** Whether an action appears in `Observation.affordances` (and therefore in numbered menus or `requires_advertised: true` patterns). Setting `discover_when: { "op": "false" }` allows unadvertised experimentation without paying observation enumeration cost.
3. **Text-layer observation visibility:** The set of entities visible to `lexicon`, `{slot}`, `bindings`, `requires_visible`, and `requires_any_visible` consists **strictly** of:
   - entities listed in any `EntityList` section of the current `Observation`, plus
   - entities bound in currently advertised `Observation.affordances`.

Each `EntityList` has one `entity_kind`. For several Kinds, supply separate filtered lists in the same view (or separate views); all their listed entities contribute to the same observation visibility set. Do not collapse distinct Kinds just to make their nouns addressable. A scoped slot only matches its explicitly named section.

> **Common pitfall:** A `PropertyList` section displays property values (for `reads` and `selectors`), but it does **not** add entities to the text-layer visibility set. If players must refer to an entity by noun (or if a rule lists it in `requires_visible`), include it in an `EntityList` view section or an advertised affordance. Hidden entities never match, never cause ambiguity, and never leak existence.

---

## 8. Primary, Fallback, and Diagnostic Precedence

When a player enters text in `play-text`, resolution runs in strict deterministic phases:

1. **Host exit / numbered menu:** `q` / `quit` exits; a pure decimal number selects the corresponding currently advertised affordance.
2. **Phase 1 — Primary candidates (`fallback: false`):** Exact `routes`, zero-slot `patterns`, `reads`, `selectors`, slotted `patterns`, and slotted `reads` all compete **equally** without silent priority:
   - Identical resolved targets deduplicate to one match.
   - Two distinct visible primary targets yield explicit ambiguity (`ambiguous_message`, default `"Be more specific."`) without mutating state.
3. **Phase 2 — Fallback candidates (`fallback: true`):** Evaluated **only** if Phase 1 found zero visible matches. Distinct visible fallbacks still yield explicit ambiguity.
4. **Phase 3 — Literal-first `diagnostics`:** Evaluated **only** if Phases 1 and 2 returned `Unknown`.
5. **Phase 4 — Capture-first `diagnostics`:** Evaluated **only** if Phase 3 found no match.
6. **Fallback message:** If nothing matched (or if `MAX_MATCH_WORK = 16,384` was exhausted), print `unknown_message` without calling `Session::step()`.

Diagnostics can **never** shadow a valid action, read, or selector.

---

## 9. Validation, Budget Reporting, and Troubleshooting

### Admission profiles
Every CLI command defaults to `--admission conservative` (tier **S**: `256 KiB` source, `20,000` JSON nodes, `32` kinds, `64` relations, `256` entities, `64` actions, `64` triggers, `32` views, `32` endings, `64` blocks). Pass `--admission workshop-experimental` (`10 MiB`, `700,000` JSON nodes) for large creator experiments. Execution and persistence budgets are identical under both profiles; unknown profile names are refused.

The flag goes after the subcommand, anywhere among its arguments:

```sh
thinkbrain validate world.json --admission workshop-experimental
thinkbrain compile author.json --admission workshop-experimental --report
```

Placed before the subcommand (`thinkbrain --admission workshop-experimental validate …`), it is not recognised, and the CLI prints its usage and fails.

### Inspecting budgets before hitting walls
- **World budgets:** `thinkbrain compile author.json --report [--json]` shows authored vs. lowered bytes/nodes, every section count vs. cap, per-preset payload attribution, and per-view byte/node cost.
- **Text budgets:** `thinkbrain check-text author.json --aliases grammar.json [--json]` reports **compile-time utilisation** (`used / limit`) separately from **runtime per-command ceilings** (`MAX_MATCH_WORK = 16,384`, `MAX_INPUT_BYTES = 256`, `MAX_REFERENCES = 16`, etc.).
- **Budget design tip:** A `{slot}` rule compiles to **1** pattern/diagnostic regardless of how many nouns are in `lexicon`. Prefer scoped `{slot}` templates over enumerating one rule per entity.

### Troubleshooting common failures

| Symptom | Cause | Fix |
| --- | --- | --- |
| `unsupported schema_version "thinkbrain-core-exp-0"` or `"thinkbrain-author-exp-0"` | Retired schema version | Use `"thinkbrain-core-exp-1"` (Core) or `"thinkbrain-author-exp-1"` (authoring). |
| `play-text` prints `"Text playtest could not be prepared. Use check-text for author diagnostics."` | Player mode intentionally hides author internals | Run `thinkbrain check-text <world> --aliases <grammar>` to see the exact JSON path and field name. |
| `$.patterns[i].action_id: pattern references unknown action` | Typo or unverified preset action ID | Run `thinkbrain compile <world> --list-actions` to list every valid action ID and its parameter names. |
| `all templates in a pattern must use the same slots` | One `templates` array mixes different slot sets or orders | Split templates with different slot shapes into separate `patterns` (or `diagnostics`) entries. |
| Player command prints `Command not understood.` even though the noun is in `lexicon` | Target entity is not in any `EntityList` view section or advertised affordance (or is outside the slot's `scope` section) | Check `observe` output; add the entity to an `EntityList` section (not just `PropertyList`) or adjust `scope`. |
| Lowered world nears `256 KiB` / `20,000` nodes | Large views, duplicated rules, or many preset variants | Run `thinkbrain compile <world> --report` to see which preset or view dominates size; factor shared effects into `core.blocks` or opt into `--admission workshop-experimental` during development. |

---

### Repeatable text playtest transcripts

Append `--echo-input` to `play-text` to include each valid UTF-8 input line in the output, with terminal controls neutralized. Append `--compact` to avoid redisplaying the unchanged observation after a refused action; committed actions still display the new observation. Both options are opt-in. Place these flags after the optional `--seed <u64>` pair. For example:

```sh
thinkbrain play-text author.json --aliases grammar.json --seed 42 --echo-input --compact < commands.txt > transcript.txt
```

Keep the command file and transcript together. Read-only commands and unknown input do not advance gameplay. Text-only transcripts display committed media alternatives, not sound playback.

## 10. Checkpointing and Deterministic Replay

Use `run` for end-to-end event transcripts and `checkpoint` for split save/restore verification (`thinkbrain-snapshot-exp-2`):

```sh
# Save after the first part of a playthrough
thinkbrain checkpoint fixtures/examples/lantern_watch/author.json \
  --seed 42 --events part1.json --out /tmp/save1.json

# Resume from the save and continue (must use the same world and admission profile)
thinkbrain checkpoint fixtures/examples/lantern_watch/author.json \
  --load /tmp/save1.json --events part2.json --out /tmp/save2.json
```

- `--out` refuses to overwrite any existing path (atomic no-clobber publish).
- `--load` and `--seed` cannot be combined; the loaded snapshot's RNG state is authoritative.
- Successful checkpoint stdout is one JSON object with `committed`, `refused`, `budget_exceeded` and `observation` (not `final_observation`); see [Creator checkpoints](CREATOR-CHECKPOINTS.md). The counts refer to the supplied event batch.
- Snapshots carry `world_id`, `world_digest`, and `execution_profile_id`; any mismatch fails closed without modifying state.

---

## 11. Stranger's Quill II — Environment & Acceptance Checklist

This checklist defines the objective environment and qualification gates for an independent author creating a new world using only the published Workshop documentation and CLI tools.

### Environment setup
- [ ] Clean checkout of `thinkbrain-rust` on the qualified Workshop candidate commit.
- [ ] Pinned Rust toolchain (`1.100.1`, per `rust-toolchain.toml`) installed and `cargo build --locked -p thinkbrain-cli` succeeds cleanly.
- [ ] Optional WASI parity environment: `wasm32-wasip1` target + pinned `wasmtime` (`tools/wasi/verify-wasi.sh`).
- [ ] Author has access to `docs/WORKSHOP-AUTHORING-GUIDE.md`, `docs/WORLD-CORE-AUTHORING-GUIDE.md`, `docs/TEXT-ADAPTER-EXP1.md`, preset docs, and `fixtures/examples/lantern_watch/` — with **no** engine-author coaching or source-code inspection required.

### Independent world acceptance checklist
- [ ] **World compilation & validation:**
  - `thinkbrain compile <author.json> --emit-core > <core.json>` succeeds under the declared admission profile (`conservative` preferred; if `workshop-experimental`, justified by `--report`).
  - `thinkbrain validate <core.json> --json` reports `"valid": true` with zero diagnostics.
  - `thinkbrain compile <author.json> --list-actions --json` and `--report --json` succeed cleanly.
- [ ] **Text sidecar validation & budgets:**
  - `thinkbrain check-text <author.json> --aliases <grammar.json> --json` reports `"valid": true` within all compile-time limits.
- [ ] **Deterministic replay & checkpoint parity:**
  - `thinkbrain run <core.json> --events <walkthrough.json> --seed <S> --json` reaches the intended ending(s) deterministically across repeated runs.
  - Split `thinkbrain checkpoint` save/restore replay produces byte-identical final observations and step outcomes compared to uninterrupted replay.
- [ ] **Interactive playtest & visibility safety:**
  - `thinkbrain play-text <author.json> --aliases <grammar.json> --seed <S>` plays cleanly to ending(s) with readable opening/narrative/refusal/ending output.
  - Hidden entities cannot be probed, triggered, or leaked through actions, reads, selectors, or diagnostics.
  - Read-only commands never advance `step` or mutate state.
- [ ] **Friction log:**
  - Any confusing error message, missing doc detail, or authoring workaround encountered during creation is recorded verbatim with reproduction steps for post-trial review.
