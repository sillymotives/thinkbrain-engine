# Compositional text adapter (experimental exp-1)

The creator CLI's text adapter translates bounded natural-language-shaped commands into existing typed Core events. It is outside Core and uses only the player-visible observation at resolution time. This is an opt-in experimental sidecar format, not a general natural-language parser or a frozen product contract.

## Validate, inspect budgets, and run a text playtest

Always validate your sidecar before playtesting:

```sh
thinkbrain check-text world.json --aliases grammar.json
thinkbrain check-text world.json --aliases grammar.json --json
thinkbrain play-text world.json --aliases grammar.json
thinkbrain play-text world.json --aliases grammar.json --seed 42
```

- **`check-text`** is the creator-side validator and budget surveyor. On failure it pinpoints the exact JSON path and field name (for example `$.patterns[3].action_id` or `$.reads[1].view`) and distinguishes world-compilation errors from sidecar errors. On success it reports **compile-time utilisation** (`used / limit` for bytes, nodes, exact routes, phrase groups, lexicon entries, compiled patterns, reads, selectors, diagnostics, capture-first diagnostics, diagnostic index refs, and effective phrase-group expansions) separately from **runtime per-command ceilings** (`MAX_MATCH_WORK`, `MAX_INPUT_BYTES`, `MAX_REFERENCES`, etc.).
- **`play-text`** is a player-facing playtest surface. On preparation failure it prints a generic message pointing creators to `check-text` without leaking internal JSON paths, hidden entities, or author declarations.
- Both commands accept either a raw Core world (`thinkbrain-core-exp-1`) or an authoring document (`thinkbrain-author-exp-1`), and honor `--admission <conservative|workshop-experimental>`. At a `play-text` prompt, enter a command, an advertised action number, or `q` to leave. There is no automatic abbreviation, spell correction, stemming, or arbitrary sentence interpretation.

## The sidecar

A minimal example, assuming your world has ID `archive`, a two-parameter action `compare` with parameters `a` and `b`, and entities `map` and `log` of compatible kinds:

```json
{
  "schema_version": "thinkbrain-text-exp-1",
  "world_id": "archive",
  "phrases": {
    "compare": ["compare", "cross-reference"]
  },
  "lexicon": [
    {"entity": "map", "phrases": ["old map", "map"]},
    {"entity": "log", "phrases": ["captain log", "log"]}
  ],
  "patterns": [
    {"template": "@compare [the] {a} with [the] {b}", "action_id": "compare"},
    {"template": "xref {a} {b}", "action_id": "compare"}
  ],
  "routes": []
}
```

The same pattern binds either order, for example `compare old map with captain log` and `xref captain log map`. The Core action determines whether order matters, whether a pair is eligible and what the consequences are. The adapter never sorts or changes parameter bindings.

### Lexicon & reusable phrase groups

- **`lexicon`:** Each entry names an `entity` ID and either a single `"phrase": "..."` or a non-empty `"phrases": ["...", ...]` list (mutually exclusive). Multiple noun spellings may name the same entity; a spelling can also refer to multiple entities. Every entity ID is validated against the compiled world at preparation time.
- **`phrases` (optional):** A map of named reusable literal phrase groups (for example verb synonym sets such as `"pet": ["pet", "pat", "stroke"]` or `"sit": ["sit", "sit on"]`). Phrase group variants cannot contain template syntax (`@`, `{`, `}`, `[`, `]`), preventing recursion.

### Patterns, slots, restrictions & explicit precedence

- **Templates:** Each pattern provides either `"template": "..."` or a non-empty `"templates": [...]` list. Every expanded template must begin with a literal token (never `q`, `quit`, or digits) and use `0`, `1`, or `2` distinct whole-token `{slot}` placeholders, in the same slot order across all templates of that pattern.
  - `@group_name` expands to every variant in `phrases["group_name"]` (up to 2 `@` references per template).
  - `[word]` expands to optional presence/absence of that single literal token (up to 2 `[...]` optionals per template). A bracketed multi-word phrase such as `[to the]` is invalid. `[to] [the]` makes two independent choices; use separate templates or an explicit phrase group for whole-phrase alternatives. There is no automatic language-specific article stripping; optional tokens are always explicit and author-declared.
  - Zero-slot expanded templates compile into an exact-phrase lookup table (`O(log N)` resolution) rather than scanning prefix buckets.
- **Typed bindings & match-only slots:**
  - Any `{slot}` matching an action parameter binds that parameter to the resolved visible entity of the parameter's declared kind.
  - Optional `"bindings": { ... }` supply fixed parameter bindings (validated against the action's parameter kinds and automatically required to be visible at runtime). Together, bound slots and fixed `bindings` must cover every parameter of `action_id` without overlap.
  - A `{slot}` that is **not** an action parameter is a **match-only slot**: it must be declared in `"slots"` with a non-empty `"allow"` list of valid entity IDs. At runtime it matches visible lexicon spellings for those entities (enforcing observation visibility without creating a hidden-entity oracle) without adding a Core parameter binding.
- **Authored combination restrictions:**
  - Per-slot `"slots": { "<name>": { "allow": [...] } }` or `{ "exclude": [...] }` (mutually exclusive) restrict which entity IDs may fill a slot, validated at compile time against world entities and parameter kinds.
  - Pair-level `"allow_pairs": [[a, b], ...]` or `"exclude_pairs": [[a, b], ...]` (mutually exclusive, 2-slot patterns only) restrict allowed or forbidden `(slot0, slot1)` entity pairs, checked in `O(log K)` at runtime against validated entities.
- **Visibility & room-scoped resolution:**
  - `"requires_visible": [...]` requires every listed entity ID to appear in the current observation.
  - `"requires_any_visible": [...]` (optional) requires at least one listed entity ID to appear in the current observation, supporting multi-room or contextual scoping without inspecting hidden world state.
  - Every bound entity, fixed binding, match-only slot candidate, and visibility reference must appear in the current observation's `EntityList` sections or advertised `affordances` bindings. **Important:** `PropertyList` sections display property values (and are read by `selectors` and `reads`), but they do **not** add entities to the observation-visibility set used by `lexicon` / `{slot}` / `requires_visible`. If a player needs to target an entity by noun in a pattern or `requires_visible`, make sure that entity is listed in an `EntityList` section (or bound in an advertised affordance). The lexicon is never exposed as an inventory of hidden entities.
  - **Budget tip:** An entity `{slot}` counts as **one** compiled pattern or diagnostic entry regardless of how many nouns exist in `lexicon` — preferring a typed or scoped `{slot}` over enumerating per-entity templates keeps `compiled_patterns` and `compiled_diagnostics` compact. By contrast, `@group` variants in `patterns`/`reads` expand at compile time, while `@group` variants in `diagnostics` are matched compactly against the effective-expansion cap (`128` per diagnostic).
  - **Slot consistency:** Every template in a single `patterns[i]` or `diagnostics[i]` entry's `templates` array must declare the exact same slots in the exact same order. Split templates with different slot shapes into separate entries.
  - Any slot in `patterns`, `reads`, or `diagnostics` may optionally declare `"scope": {"view": "<view_id>", "section": "<section_title>"}` to restrict matching strictly to entities currently listed in that player-visible `EntityList` section (for example distinguishing items carried in an inventory section from items merely visible in the room). `view` is validated against Core `views` at compile time.
  - A pattern may optionally set `"requires_advertised": true` (default `false`) to require that the resolved `(action_id, bindings)` is currently present in `Observation.affordances`. This distinguishes three distinct states: a **visible target**, a **Core-eligible action** (`allow_when`), and an **advertised affordance** (`discover_when` + `allow_when`). Authors must keep `"requires_advertised": false` on unadvertised experimentation actions (`discover_when: false`); Core always remains the final transactional authority.
- **Exact routes & explicit precedence (`fallback`):**
  - The optional `routes` array keeps the existing exact route format (`phrase`, `action_id`, optional `bindings`, optional `requires_visible`). Exact routes remain a first-class authoring option.
  - By default (`"fallback": false`), exact routes and primary patterns compete without silent priority: identical typed events count once; two distinct visible events yield `"Be more specific."`
  - A pattern explicitly marked `"fallback": true` resolves **only** when no visible primary exact route or primary pattern matched. Two distinct visible fallback events still yield `"Be more specific."` Hidden primary targets never match, never shadow a visible fallback, and never leak hidden-entity existence.
  - Unknown, ambiguous, or budget-exhausted resolution never calls `Session::step` and never mutates session state. Core always performs its own transactional validation.
- **Normalization & compatibility:**
  - Unicode lowercase conversion, whitespace collapse, and bounded trailing ASCII `?`/`!` stripping (together with any space immediately preceding those trailing marks) are applied within `MAX_INPUT_BYTES` (checked before stripping). Interior punctuation (such as apostrophes and hyphens) is preserved. A single `?` after whitespace collapse remains available for an authored binding such as Help. Other inputs consisting solely of whitespace and `?`/`!` normalise to empty (`Unknown`). There is no NFC/NFD normalization, full Unicode case folding, general punctuation stripping, or automatic removal of zero-width characters. Control characters except tab are refused.
  - The original `thinkbrain-text-exp-0` exact-only format remains accepted unchanged with strict unknown-field rejection.

### Read-only observation routes (`reads`)

Authors can expose read-only commands (`look`, `inventory`, `ledger`, `diff`, `notebook`, `history`, `inspect <item>`, `help`, etc.) without mutating world state, advancing step counters, consuming RNG, or touching Core:

```json
"reads": [
  {
    "template": "ledger",
    "view": "ledger",
    "section_titles": ["Official and pending values"],
    "header": ["=== CIVIC LEDGER ==="],
    "empty": ["No records logged yet."],
    "footer": ["Tip: amend <record> to <value>."]
  },
  {
    "template": "help",
    "view": "scene",
    "section_titles": ["Exits", "Objects", "Nearby"],
    "section_labels": {"Objects": "Visible here", "Nearby": "Present"},
    "inline_lists": true,
    "header": ["Help"],
    "footer": ["Commands: look | help"]
  }
]
```

- `view` (optional) is validated at compile time against the compiled world's `views` and rendered strictly from the player-facing `Observation` (never `DebugInspection`, never printing raw entity/view IDs).
- `section_titles` filters and orders rendered sections; `section_labels` renames displayed section headers; `entry_prefix` filters `PropertyList` entries by label prefix; `inline_lists: true` renders non-empty `EntityList` sections on one line joined by `list_separator` (default `", "`). Inline lists default to prefixing `"Title: "` when `show_section_titles` is omitted or `true`, and omit the title prefix when `show_section_titles: false`.
- Two presentation-only list options (PALIMPSEST-002 T3):
  - `section_separators` maps a section title to its own separator, overriding `list_separator` for that section (at most 32 entries, each separator at most 16 bytes).
  - `declared_order: true` lists `EntityList` items in the order the world declares the entities, rather than Core's entity-ID order.

  Neither changes the `Observation`.
- Read routes support `template`/`templates`, `@group` phrase expansion, `[optional]` tokens, match-only `slots`, `requires_visible`, `requires_any_visible`, and explicit `fallback` precedence. Primary read routes compete with primary action routes (colliding primary routes yield explicit ambiguity).

### Context-sensitive bare commands (`selectors`), diagnostics (`diagnostics`), and presentation (`presentation`)

- **`selectors` (optional):** Dispatches a bare command (for example `stamp` or `discard`) purely from observed `PropertyList` entries in a validated `view`:
  - `0` active cases → renders `none_lines` (read-only).
  - `1` active case → dispatches that single case's validated typed `Event::PlayerAction`.
  - `2+` active cases → renders `many_lines` with `{matches}` replaced by the active cases' `display` labels (read-only clarification).
- **`diagnostics` (optional):** Evaluated **only** when all exact routes, action patterns, read routes, and selectors returned `Unknown`. Supports 0–2 slots: free-text multi-word `{*capture}` wildcards, exact one-word `{*capture:word}` wildcards, and observation-visible entity `{slot}` slots (each requiring a non-empty `allow` list and optional `scope`). Two multi-word `{*capture}` slots require a non-empty literal or `@group` separator between them; adjacent captures are permitted when at least one is `{*name:word}` (which fixes a unique, unambiguous token split). Placeholders (`{slot}` or `{capture}` without `:word`) interpolate via single-pass substitution echoing **only** the player's own normalized typed words (never internal IDs, never hidden state). Diagnostics may begin with `{*capture}` or `{*capture:word}` only when accompanied by a real trailing anchor (a literal, `@group`, or visible entity slot; capture-only templates such as `{*a:word}` or `{*a:word} {*b}` are rejected). Capture-first diagnostics are evaluated strictly after literal-first diagnostics. Phrase groups in diagnostic templates are matched compactly without Cartesian expansion into separate compiled entries, while still enforcing effective expansion (`128` per diagnostic), `capture-first` (`64`), index fan-out (`4,096`), and runtime `MAX_MATCH_WORK` (`16,384`) bounds.
- **`presentation` (optional):** Configures `opening_lines` (printed once at step 0), `ended_lines` / `ended_by_id` (post-ending reminders with `{ending_id}` and `{ending_text}`; every key in `ended_by_id` is validated against Core endings; when omitted, `play-text` exits immediately on ending), `refusal_prefix` (defaults to `"Not completed: "`; set `""` to print authored Core refusals bare), `unknown_message`, and `ambiguous_message`. All rendered strings are sanitized to neutralize terminal control sequences.

## Current bounds

- Sidecar admission on `main` uses the conservative S envelope (`512 KiB`, `65,536` JSON nodes, `1,024` exact routes); wider opt-in envelopes (provisional N `4,096` routes / `1 MiB` and `workshop-open-horizon`) live on separate Open Horizon admission branches (#61/#69).
- Fixed grammar compile-time bounds (independent of admission tier):
  - strict JSON depth `12`, `256`-byte command/phrase cap, `16` visibility references per route/pattern, `1,024` routes per normalized phrase (`MAX_ROUTES_PER_PHRASE`),
  - `256` phrase groups, `64` variants per phrase group, `2` `@group` references and `2` `[optional]` tokens per template, `128` expanded templates per pattern source, `4,096` total compiled patterns, `8,192` total lexicon entries, `1,024` pair rules per pattern,
  - `512` compiled read routes, `256` compiled selectors (`32` cases per selector, `32` `section_titles`, unique case labels), `512` compiled compact diagnostics (`64` capture-first, `4,096` first-word index refs, `128` effective expansion per diagnostic), `64` lines per authored block, `512` bytes per authored line.
- Runtime resolution work budget: `16,384` units (`MAX_MATCH_WORK`) covering exact-pattern checks, pattern trials, token boundaries, visible candidate lookups, pair checks, and event construction. Exhaustion refuses atomically (`Command not understood.`) rather than selecting a partial result.
- No new Core limits, primitives, or snapshot/profile changes.
