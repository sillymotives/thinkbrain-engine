# M-11 heap measurement, combined candidate (evidence, not a qualification)

Candidate: PR #61 head `dc6f8b0eb69fef1b7e9d80a45dab208ce085cfbcbd5dedbd0a0856fa94fc4be3` plus the two GEM-022 commits (`4b95be7`, `036afbc`, cherry-picks of `c206b74` and `23b242b`). Harness: `crates/thinkbrain-core/examples/m11_heap.rs` (exact counting allocator, release build). Raw rows: `m11_heap_run1.tsv` (original, kept unedited) and `m11_heap_run2.tsv` (same harness plus family E; byte counts agree with run 1 on every shared row, timings differ).

**Correction (GEM-023, Gem):** run 1's write-up called family D the worst restore. It is the worst *by snapshot size*, not by cost. The worst restore by heap is `open_horizon/A`, below.

**What this is:** heap bytes only (allocator high-water mark and bytes still held), above a baseline taken just before each phase, on Anthropic's cloud Linux x86-64 sandbox, one run each. **What it is not:** not RSS or PSS, not stack or code, not Duncan's desktop, not wasm32-wasip1, not browser WASM, not a Pixel, not the 3 GB emulator. 64-bit pointers inflate these numbers relative to wasm32. Timings in the TSV are indicative only. Nothing here is a device claim or a readiness verdict.

Families (one per ceiling pressed): **A** many entities, 6 overrides each (hits the entity cap); **B** entities overriding every property slot the kind allows (hits the source-byte / node caps); **C** writable text slots; **D** writable large-integer slots (closure bound is tight, snapshot reaches 2.02 MB); **E** dense predicates, one flat `and` of identical `prop_eq` terms per action, all actions (hits the byte and node caps with expression trees). Each preset is measured at the largest world of that family it admits.

## Compile (parse + compile + canonical digest), valid world at the preset's largest size

| Preset / family | Entities | Source | Peak heap | Retained | Peak / source |
| --- | ---: | ---: | ---: | ---: | ---: |
| conservative / A | 256 | 27.6 KB | 0.35 MB | 0.20 MB | 12.8x |
| conservative / B | 256 | 117.8 KB | 1.40 MB | 0.84 MB | 11.9x |
| expanded / A | 2,048 | 226.7 KB | 2.78 MB | 1.56 MB | 12.3x |
| expanded / B | 539 | 1.048 MB (cap) | 11.65 MB | 7.06 MB | 11.1x |
| open horizon / A | 31,935 | 3.79 MB | 43.8 MB | 24.6 MB | 11.6x |
| open horizon / B | 5,095 | 10.48 MB (cap) | 110.7 MB | 67.1 MB | 10.6x |

Peak is roughly 11-13x the source text and the compiled world retains roughly 6-7x, across presets. Sessions add little (0.01-1 MB).

## Restore (sparse snapshot) and refusal costs

Restore cost scales with the **number of deviating entities**, not with snapshot bytes: every deviating entity gets its own small per-entity map in `WorldState.props` (about 645 B retained each: 20,585,138 B / 31,935 entities in the row below).

| Preset / family | Deviating entities | Snapshot | Peak heap | Retained | Peak / snapshot |
| --- | ---: | ---: | ---: | ---: | ---: |
| expanded / A | 2,048 | 56.6 KB | 2.06 MB | 1.32 MB | 36.4x |
| expanded / D | 599 | 2.02 MB | 12.6 MB | 7.0 MB | 6.2x |
| open horizon / A | 31,935 | 0.915 MB | **32.2 MB** | 20.6 MB | **35.2x** |
| open horizon / D | 599 | 2.02 MB | 12.6 MB | 7.0 MB | 6.2x |

- **The worst restore measured is `open_horizon/A`: 32.2 MB peak** (not family D). Restoring over a session that already holds a populated state has the old state live while the candidate is built, so the simultaneous heap is about 52.8 MB there (20.6 MB retained plus the 32.2 MB transient peak). The `restore_rejected_trailing` rows are exactly this case. At `expanded` the same shape is about 3.4 MB.
- A restore rejected at the last byte peaks identically to a successful one and keeps nothing new.
- Family C (text slots) fills only ~0.5 MB of the 2 MiB cap because the closure bound is deliberately pessimistic for text.
- Refusing a source one byte over the cap costs 129 bytes (refused before parsing). Refusing one entity over the cap costs 1.28 MB at `expanded` (A) against 2.78 MB to accept.
- A closure-refused world (tiny save cap) has the **same compile peak as accepting it**: the parse tree dominates the peak, so the GEM-022 M-03 reorder saves the canonical serialisation and hash (time and cumulative allocation, pinned by `tests/rejection_cost.rs`), not the peak.

## Dense predicates (family E), compile

| Preset | Predicate terms | Source | Peak heap | Retained | Ceiling that refused one more |
| --- | ---: | ---: | ---: | ---: | --- |
| conservative | 3,776 | 231 KB | 1.71 MB | 0.54 MB | JSON nodes (20,000) |
| expanded | 17,152 | 1.04 MB | **8.12 MB** | 2.40 MB | source bytes (1 MiB); roughly 5 nodes per term, so on the order of 86k of the 100k nodes (not counted exactly) |
| open horizon | 131,072 | 7.99 MB | 58.4 MB | 18.4 MB | JSON nodes (700,000) |

At `expanded` the peak is 7.8x the source, below the ~17-20 MiB Gem projected from the older Lean Shipwright figure. Note that the 1 MiB source cap, not the 100k-node cap, is what binds for this shape.

## wasm32-wasip1 (functional, not memory)

All `thinkbrain-core` test binaries pass on `wasm32-wasip1` (debug build, run under Node 22's built-in WASI, not wasmtime and not a browser). This is a functional pass only: no heap was measured on wasm32.

## Not measured

heap on wasm32-wasip1 (functional tests pass; see above); browser WASM; Pixel; 3 GB emulator; PSS or RSS; repeated load/unload; the combined text sidecar and CLI `play-text` path (raw + core + CompiledWorld + re-parsed core + 1/4 MiB aliases); fixture worlds other than these synthetic families (the Secret port and Errata have not been run through this harness); hostile-valid shapes other than A-D (deep nesting is separately bounded by the constant depth limit).
