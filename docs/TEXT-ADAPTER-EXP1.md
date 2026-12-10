# Compositional text adapter (experimental exp-1)

The creator CLI's text adapter translates bounded natural-language-shaped commands into existing typed Core events. It is outside Core and uses only the player-visible observation at resolution time. This is an opt-in experimental sidecar format, not a general natural-language parser or a frozen product contract.

## Run a text playtest

```sh
thinkbrain play-text world.json --aliases grammar.json
thinkbrain play-text world.json --aliases grammar.json --seed 42
```

The world can also be an authoring document accepted by `thinkbrain compile --emit-core`. At a prompt, enter a command, an advertised action number, or `q` to leave. There is no automatic abbreviation, spell correction, stemming, or arbitrary sentence interpretation.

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
  - `[word]` expands to optional presence/absence of that single literal token (up to 2 `[...]` optionals per template). There is no automatic language-specific article stripping; optional tokens are always explicit and author-declared.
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
  - Every bound entity, fixed binding, match-only slot candidate, and visibility reference must appear in the current observation's entity lists or advertised action bindings. The lexicon is never exposed as an inventory of hidden entities.
- **Exact routes & explicit precedence (`fallback`):**
  - The optional `routes` array keeps the existing exact route format (`phrase`, `action_id`, optional `bindings`, optional `requires_visible`). Exact routes remain a first-class authoring option.
  - By default (`"fallback": false`), exact routes and primary patterns compete without silent priority: identical typed events count once; two distinct visible events yield `"Be more specific."`
  - A pattern explicitly marked `"fallback": true` resolves **only** when no visible primary exact route or primary pattern matched. Two distinct visible fallback events still yield `"Be more specific."` Hidden primary targets never match, never shadow a visible fallback, and never leak hidden-entity existence.
  - Unknown, ambiguous, or budget-exhausted resolution never calls `Session::step` and never mutates session state. Core always performs its own transactional validation.
- **Normalization & compatibility:**
  - Unicode lowercase conversion and whitespace collapse are applied. There is no NFC/NFD normalization, full Unicode case folding, punctuation stripping, or automatic removal of zero-width characters. Control characters except tab are refused.
  - The original `thinkbrain-text-exp-0` exact-only format remains accepted unchanged with strict unknown-field rejection.

## Current bounds

- Sidecar admission inherits the active profile's envelope:
  - Conservative S (default): `512 KiB`, `65,536` JSON nodes, `1,024` exact routes.
  - Provisional N (`--admission expanded`): `1 MiB`, `131,072` JSON nodes, `4,096` exact routes.
  - `workshop-open-horizon`: `4 MiB`, `524,288` JSON nodes, `8,192` exact routes.
- Fixed grammar compile-time bounds (independent of admission tier):
  - strict JSON depth `12`, `256`-byte command/phrase cap, `16` visibility references per route/pattern, `1,024` routes per normalized phrase (`MAX_ROUTES_PER_PHRASE`),
  - `256` phrase groups, `64` variants per phrase group, `2` `@group` references and `2` `[optional]` tokens per template, `128` expanded templates per pattern source, `4,096` total compiled patterns, `8,192` total lexicon entries, `1,024` pair rules per pattern.
- Runtime resolution work budget: `16,384` units (`MAX_MATCH_WORK`) covering exact-pattern checks, pattern trials, token boundaries, visible candidate lookups, pair checks, and event construction. Exhaustion refuses atomically (`Command not understood.`) rather than selecting a partial result.
- No new Core limits, primitives, or snapshot/profile changes.
