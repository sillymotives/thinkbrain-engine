# Creator checkpoints (experimental)

Use the same world or author source and selected admission profile when resuming a save. Select `--admission conservative` (the default) or `--admission workshop-experimental` explicitly when needed. The experimental Workshop setting increases source admission, not the execution or persistence budget. The Core validates world identity, digest, execution profile, snapshot version, types, and relation invariants. This command does not change the save format.

```sh
thinkbrain checkpoint world.json --seed 42 --events first.json --out first-save.json
thinkbrain checkpoint world.json --load first-save.json --events next.json --out second-save.json
thinkbrain checkpoint world.json --load second-save.json --out copy.json
thinkbrain checkpoint --help
```

Events are an optional JSON array of typed player actions, e.g. `[{"kind":"player_action","action_id":"inspect","bindings":{"target":"map"}}]`. Use action and parameter names defined in your world. When no load or seed is supplied the seed is zero. A load and seed cannot be combined. The loaded RNG state is authoritative. Events run in order, including intentional refusals, and successful stdout is a single JSON object with keys `committed`, `refused`, `budget_exceeded` and `observation` (the final player observation, not `final_observation`). The three counts refer to this invocation’s supplied event batch. Diagnostics go to stderr; no text preamble is part of the successful stdout contract. Inspect transcripts separately with `run` or `play-text`; this command is not an interactive save menu.

The output path must not exist (including the load path). The CLI uses a same-directory temporary file, syncs it and publishes through an atomic no-clobber hard link; unsupported filesystems fail closed. It does not promise crash/power-loss durability, encryption or profile migration. A crash or unsuccessful cleanup can leave a temporary file; creator checkpoints contain author state and should not be given to a player as an observation. World, events and snapshot input reads are bounded by selected existing source and snapshot budgets; event JSON additionally uses strict depth/node/duplicate checks. A failed compile, restore, input validation or final observation publishes no save. Once published, a stdout failure does not undo the save.

The command is intended for offline creator testing with typed event arrays, not an interactive Reader save menu.
