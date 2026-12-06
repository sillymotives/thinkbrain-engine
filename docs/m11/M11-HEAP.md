# M-11 heap measurement, combined candidate (evidence, not a qualification)

Candidate: PR #61 head `dc6f8b0eb69fef1b7e9d80a45dab208ce085cfbcbd5dedbd0a0856fa94fc4be3` plus the two GEM-022 commits (`4b95be7`, `036afbc`, cherry-picks of `c206b74` and `23b242b`). Harness: `crates/thinkbrain-core/examples/m11_heap.rs` (exact counting allocator, release build). Raw rows: `m11_heap_run1.tsv`.

**What this is:** heap bytes only (allocator high-water mark and bytes still held), above a baseline taken just before each phase, on Anthropic's cloud Linux x86-64 sandbox, one run each. **What it is not:** not RSS or PSS, not stack or code, not Duncan's desktop, not wasm32-wasip1, not browser WASM, not a Pixel, not the 3 GB emulator. 64-bit pointers inflate these numbers relative to wasm32. Timings in the TSV are indicative only. Nothing here is a device claim or a readiness verdict.

Families (one per ceiling pressed): **A** many entities, 6 overrides each (hits the entity cap); **B** entities overriding every property slot the kind allows (hits the source-byte / node caps); **C** writable text slots; **D** writable large-integer slots (closure bound is tight, snapshot reaches 2.02 MB). Each preset is measured at the largest world of that family it admits.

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

- Worst restore measured: family D, 2.02 MB snapshot (the 2 MiB cap is 2.10 MB), `expanded` and `open_horizon` identical: **peak 12.6 MB (6.2x), retained 7.0 MB**; export of the same state peaks at 4.4 MB. A restore rejected at the last byte (trailing space) peaks identically and retains 0. Family C (text slots) fills only ~0.5 MB because the closure bound is deliberately pessimistic for text.
- Refusing a source one byte over the cap costs 129 bytes (refused before parsing). Refusing one entity over the cap costs 1.28 MB at `expanded` (A) against 2.78 MB to accept.
- A closure-refused world (tiny save cap) has the **same compile peak as accepting it**: the parse tree dominates the peak, so the GEM-022 M-03 reorder saves the canonical serialisation and hash (time and cumulative allocation, pinned by `tests/rejection_cost.rs`), not the peak.

## Not measured

wasm32-wasip1; browser WASM; Pixel; 3 GB emulator; PSS or RSS; repeated load/unload; the combined text sidecar and CLI path; fixture worlds other than these synthetic families (the Secret port and Errata have not been run through this harness); hostile-valid shapes other than A-D (deep nesting is separately bounded by the constant depth limit).
