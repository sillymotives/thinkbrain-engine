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
  "lexicon": [
    {"phrase": "old map", "entity": "map"},
    {"phrase": "captain log", "entity": "log"},
    {"phrase": "map", "entity": "map"}
  ],
  "patterns": [
    {"template": "compare {a} with {b}", "action_id": "compare"},
    {"template": "xref {a} {b}", "action_id": "compare"}
  ],
  "routes": []
}
```

The same pattern binds either order, for example `compare old map with captain log` and `xref captain log map`. The Core action determines whether order matters, whether a pair is eligible and what the consequences are. The adapter never sorts or changes parameter bindings.

- Each pattern starts with a literal token and has one or two distinct whole-token slots, named after the action's parameters. All parameters must be bound; a pattern with missing, repeated or extra slots is rejected. Zero-parameter commands use exact routes.
- Literal tokens may appear before, between or after slots. A noun can contain several words. Adjacent slots try every possible nonempty split. Slots match declared noun phrases of the action parameter's kind.
- Case and runs of whitespace are normalized. Literal braces inside nouns, malformed slots, and reserved command prefixes are rejected.
- Multiple noun spellings may name the same entity; a spelling can also refer to multiple entities. A pattern may optionally list `requires_visible` entity IDs, as an exact route can. Every bound entity and every required entity must be visible in the current observation's entity lists or advertised action bindings. The lexicon is not presented as an inventory of known entities.
- The optional `routes` array has the existing exact route format: `phrase`, `action_id`, optional `bindings` and optional `requires_visible`. Exact and compositional matches compete; neither silently takes priority. Identical typed events count once. Two distinct visible events yield "Be more specific." No event is executed when the command is unknown, ambiguous or search exceeds its bound. The resolver does not evaluate Core eligibility or inspect debug state; Core still performs its own transactional validation.
- The original `thinkbrain-text-exp-0` exact-only format remains accepted unchanged.

## Current bounds and verification

The prototype inherits the 512 KiB sidecar, 65,536 parsed JSON nodes, depth 12, 1,024 exact routes, 256-byte command and 16-reference bounds. The lexicon and patterns are bounded by the strict JSON envelope, not by their Cartesian product. The resolver indexes patterns by initial literal token and looks up normalized noun phrases only against observation-visible IDs of the appropriate kind. It has a provisional 16,384-unit match-work budget covering pattern attempts, token boundaries, visible candidate checks and constructed events; it refuses rather than selects a partial result when exhausted. This is not a measured Reader profile. B-tree comparisons, observation construction and pre-existing exact-route resolution have their existing independent bounds; the work counter is not a wall-clock or allocation guarantee. No new Core limits or snapshot/profile changes.

The tests generate 40 visible documents and two patterns representing 3,200 ordered command phrases (plus aliases), compare every result to a typed event, execute a sample in Core, and cover visibility, exact-route overlap, ambiguity, adjacent multiword splits, malformed patterns and budget exhaustion. Tests require actual CI execution before any qualification claim.

## Not yet provided

This is a first reusable two-slot creator adapter, currently a CLI module, not the final shared host crate. Fixed bindings inside patterns, richer grammar, explicit scoped noun domains beyond observation visibility, author-friendly diagnostics, independent Errata conversion and full reference text parity, browser/Android integration, and the final resource profile are follow-up work. Do not give this candidate document to the blind author as a frozen packet until the M3 gate and help-output audit have passed.
