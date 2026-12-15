# Experimental spatial authoring (M3a.1)

This is the first creator-only lowering slice, not a stable public format. The `thinkbrain-core` crate, platform probe and runtime schemas are unchanged.

Run from the repository root:

```sh
cargo run --locked -p thinkbrain-cli -- compile fixtures/authoring/spatial_workshop.json --emit-core > /tmp/spatial-core.json
cargo run --locked -p thinkbrain-cli -- validate /tmp/spatial-core.json --json
cargo run --locked -p thinkbrain-cli -- play /tmp/spatial-core.json
```

The compile command accepts a raw core world too, validates it, and returns its original bytes unchanged. An authoring document emits compact deterministic Core JSON on stdout only after successful lowering and core validation. Use a fresh temporary output file and rename it after success; shell redirection can truncate a pre-existing file even if a command fails. Existing validate/observe/run/play accept ordinary Core JSON as before.

## Experimental author document

- `schema_version: "thinkbrain-author-exp-1"` and `world_id` are required. (The earlier `"thinkbrain-author-exp-0"` schema is historical and retired; the compiler refuses it.)
- Optional `core` object contains ordinary core fragment sections: `kinds`, `relations`, `predicates`, `blocks`, `entities`, `initial_relations`, `actions`, `triggers`, `views`, `endings`. It has no `schema_version`/`world_id` of its own. Raw fragments can refer to predictable generated IDs (inspect them anytime with `thinkbrain compile <author.json> --list-actions` and check lowered sizes with `--report`). The normal core compiler validates all declarations after composition.
- Optional ordered `presets` array accepts `spatial`, `discoveries`, `record`, `deductions`, `journal`, and `record_desk` instances (see [WORKSHOP-AUTHORING-GUIDE.md](WORKSHOP-AUTHORING-GUIDE.md), [M3A2-RECORDS-DEDUCTIONS.md](M3A2-RECORDS-DEDUCTIONS.md), and [M3A2B-JOURNAL-PRESET.md](M3A2B-JOURNAL-PRESET.md)). For a `spatial` instance, each entry has a unique lower-case `id`, `kind: "spatial"`, `player: {name, start}`, `rooms`, and optional directed `exits`. Every room has a local lower-case ID, name, and description; optional variants have a Core predicate `when` and authored template `text`. Variants are tested in room/variant order only in that room. Plain descriptions are stored as literal text properties.
- Every exit has local ID, name, from/to local room IDs, optional Core predicates `discover_when` and `allow_when` (default true), and `blocked_text` (default "That way is blocked."). Names are 1–64 UTF-8 bytes; descriptions, variant and blocked text 1–1024 bytes. All generated IDs must fit the ordinary 64-character core identifier rule. Explicit reverse exits are separate declarations.
- With instance ID `map`, generated declarations are `map_actor_kind`, `map_room_kind`, `map_exit_kind`, `map_player`, `map_room_<local>`, `map_exit_<local>`, `map_location` (mutable authoritative location), `map_from` and `map_to` (immutable), `map_visible` (predicate), `map_move` (parameter `exit`), and `map_scene` (view). Multiple spatial instances are independent; no automatic bridging or global player singleton.
- A visible blocked exit is advertised and can refuse diegetically without committing. Discovery is not eligibility: an explicitly submitted typed event may attempt an unadvertised exit, but only from its actual source and subject to its authored guard. This matches the existing core contract; hidden IDs are not advertised by either the generated view or action. A future text adapter must use visibility-safe resolution.
- Optional `replacements` entries are `{owner, section, id, declaration}`. They replace exactly one generated declaration with the same ID and expected preset owner. Map section replacements preserve the key; array declarations must preserve their ID and position. Missing, raw-owned, duplicate and wrong-owner replacements fail. Initial relation tuples have no declaration IDs and are not replaceable through this mechanism; supply raw Core JSON instead if needing structural control. No silent merging, executable macros, includes or recursive presets.

Input is strictly parsed before typed deserialization. Generation checks entity counts and incremental byte/node budgets before appending declarations and nested lists. Counts include conservative separator allowance. The final core compiler independently verifies types, references, complete output limits, snapshot closure and deterministic digest. Validation errors are creator diagnostics, not player output.

## Qualification and limits

The fixture has a raw gate-switch action, conditional description, guarded exit, reverse exit and hidden exit. `spatial_workshop_core.json` is the explicit equivalent Core JSON. Tests compare compiled digest, deterministic bytes, observations, refusal rollback, committed replay, snapshot/restore, raw bypass, two composed instances, owner-checked replacements and malformed/over-budget input. No records, dialogue, free-text adapter or full Errata yet. Keep the M2 probe corpus unchanged.

Pending separate reviewed changes: CI prose-only classification, bounded history prototype, visibility-safe text adapter, and full-world measured capacity. A user-requested non-game knowledge exploration objective (candidate KDD-07) is reserved for separate design review before the TBP format freeze; no query subsystem or knowledge schema is introduced here.

## Admission profile (experimental)

Every command reads, expands and validates under one explicit admission profile, selected with `--admission` (default `conservative`: 256 KiB, 20,000 JSON nodes). `--admission workshop-experimental` admits up to 10 MiB / 700,000 JSON nodes for creator experiments only; it is not a qualified Reader profile, and execution budgets are identical under both. An unknown profile name is refused, never substituted. Note that the raw-core bypass returns bytes unchanged, so a document admitted only under `workshop-experimental` must be loaded with the same flag.

### Adding authored time costs to generated movement

Spatial movement has no implicit clock cost. To count every successful action in a timed world, declare a shared `core.blocks` tick block, call it from every successful raw action rule and explicitly replace each relevant generated action. Run `compile --emit-core` and `compile --list-actions --json` to obtain the original declaration and owner. Use an owner-checked replacement `{"owner":"<spatial instance id>","section":"actions","id":"<generated move id>","declaration":<complete edited declaration>}`. Keep all original eligibility, discovery, parameter scopes and refusal rules, appending `{"op":"call","block":"tick"}` to the successful movement rule (and supply `args` if the block is parameterized). Test blocked movement, successful movement, and rollback. Replacements are explicit full declarations; recheck them when changing a preset or engine revision. This is not an automatic per-step hook.
