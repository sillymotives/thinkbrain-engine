# ADR-003 evidence harness (experimental; not part of Core)

Reproduces every [measured] number in `docs/ADR-003-RESOURCE-POLICY.md` (revision 2).
**Preliminary evidence only**: the first recorded run used rustc 1.97.0 on an x86_64 cloud sandbox; it was reproduced exactly (memory, digests) on the owner's desktop with the pinned rustc 1.100.1 (`local-run/`). Neither is a reference device. See `ENVIRONMENT.md` (generated) for the exact environment, hashes, deviations from the pinned build and commands.

## Re-run on the pinned toolchain (recommended: owner's desktop, then the reference device)

```sh
# from the repository root, on docs/adr-003-resource-policy (or any commit you want to measure)
python3 docs/adr-003-evidence/gen_worlds.py fixtures/scenarios/locked_door.json /tmp/adr003/worlds > /tmp/adr003/worlds.manifest.tsv
mkdir -p crates/thinkbrain-core/examples && cp docs/adr-003-evidence/probe.rs crates/thinkbrain-core/examples/probe.rs   # do not commit the example
cargo build --release --locked -p thinkbrain-core --example probe
sh docs/adr-003-evidence/run_all.sh target/release/examples/probe /tmp/adr003/worlds 3 workshop-experimental > /tmp/adr003/results.tsv
python3 docs/adr-003-evidence/summarize.py /tmp/adr003/results.tsv /tmp/adr003/worlds.manifest.tsv > /tmp/adr003/RESULTS.md
sh docs/adr-003-evidence/capture_env.sh . /tmp/adr003/worlds > /tmp/adr003/ENVIRONMENT.md
(cd /tmp/adr003/worlds && sha256sum *.json) | diff - docs/adr-003-evidence/worlds.sha256 && echo "generated worlds identical"
```

**Profile selection (since the Ballast mission).** `probe` and `run_all.sh` require the profile as an explicit last argument (`conservative` or `workshop-experimental`) and never rely on `Limits::default()`, which is now the conservative 256 KiB / 20,000-node profile. The recorded runs above predate this: they ran on a branch whose default *was* the workshop value, so they correspond to `workshop-experimental`, and their `results.tsv` has 13 columns (the new script adds a 14th, `profile`). `summarize.py` reads both. The before/after measurement for the borrowing change is in `ballast/`.

Compare `peak_heap_delta_B` (exact, deterministic) and the `world_digest` column with `results.tsv`; digests must match across toolchains if the compiler is unchanged. Timings will differ.

## Files

| File | Purpose |
| --- | --- |
| `gen_worlds.py` | deterministic stress-world generator: 7 structure families × 7 node counts, named cases, rejected/hostile documents |
| `probe.rs` | `parse`/`compile`/`observe` probe with an exact counting allocator (needs `unsafe` in the *example only*; the core keeps `forbid(unsafe_code)`) |
| `run_all.sh`, `summarize.py`, `capture_env.sh` | runner, table generator, environment capture |
| `local-run/` | the owner-desktop run on the pinned toolchain, with its own README (caveats and header correction) |
| `results.tsv`, `RESULTS.md`, `worlds.manifest.tsv`, `worlds.sha256`, `ENVIRONMENT.md` | the cloud run (372 runs; fixture hashes; compiled world digests) |
| `PRIVATE-EXPERIMENT-borrow-predicate-bodies.diff` | **experiment, not a proposed patch, not applied.** Borrows predicate bodies instead of cloning them (`compiler.rs:1345`). Compiled digests were identical; peak fell 495→272 MiB (flat list) and 478→309 MiB (many small predicates). Any change to Core needs owner approval. |

## Limits of this harness

* Linux/Android only for memory (counting allocator is portable; RSS reads `/proc`). Browser WASM needs a different probe.
* Measures compile/parse of one document. It does **not** measure authoring/lowering, the whole Reader process, gameplay step/observe cost, or any device.
* Worlds are synthetic stress cases. Realistic authored worlds (Second Pint compiled; a preset-heavy world) are still to be added.
