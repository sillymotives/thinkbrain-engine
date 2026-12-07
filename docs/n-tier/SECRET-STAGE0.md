# Stage 0 for the N tier: partial Secret measured on sparse-only Core

Umbral, 2026-12-07. Core `main` @ `06e76e5` (Clean Slate merged). World: PR #60 head `ed8171c3` (`fixtures/second_pint/secret.json`, `aliases.json`), lowered with `thinkbrain compile --emit-core`. Desktop x86-64 Linux, heap measured with a counting allocator (heap only: not RSS, PSS, wasm32, browser or device). Nothing here is a device number, a qualified tier or a default change.

## What was measured, and what it is not

The port is **partial Secret**. The pinned production catalogue has 803 interaction rows (654 static, 149 ranked) plus dialogue, Kai/Kairos, endings and cross-run memory; the port holds a fraction of that that I have not counted (41 actions, 48 entities, 374 alias routes). So this is the cost of the part that exists and a basis for extrapolation, not a complete-game result.

Inputs (sha256): `secret.json` 092b04f2…a23773, `aliases.json` b5e277bf…822032, lowered core world `/tmp/secret.core.json` 156f2919…e11d73 (242,439 bytes).

Harnesses (scratch, examples only, in this branch): `n_util.rs` finds, per cap, the smallest value at which the lowered world still compiles. `secret_n.rs` measures heap per phase and finds, per play-time budget, the smallest value that leaves a seeded set of playthroughs byte-identical. Both take the lowered world as an argument.

## 1. Static utilisation against the conservative limits (`n_util.tsv`)

| Cap | Limit | Secret needs | Used |
| --- | ---: | ---: | ---: |
| `max_source_bytes` (lowered core) | 262,144 | 242,439 | **92.5%** |
| `max_props_per_kind` (Player) | 32 | 32 | **100%** |
| `max_json_nodes` | 20,000 | 15,559 | 77.8% |
| `max_actions` | 64 | 41 | 64.1% |
| `max_effect_depth` (profile) | 8 | 5 | 62.5% |
| `max_json_depth` | 32 | 15 | 46.9% |
| `max_endings` | 32 | 9 | 28.1% |
| `max_kinds` | 32 | 8 | 25.0% |
| `max_entities` | 256 | 48 | 18.8% |
| `max_blocks` | 64 | 10 | 15.6% |
| `max_predicate_depth` (profile) | 32 | 3 | 9.4% |
| `max_relations` | 64 | 5 | 7.8% |
| `max_triggers` | 64 | 4 | 6.2% |
| `max_snapshot_nodes` (worst case) | 131,072 | 6,367 | 4.9% |
| `max_snapshot_bytes` (worst case) | 2 MiB | 87,330 | 4.2% |
| `max_views` | 32 | 1 | 3.1% |
| `max_mutable_edges` | 2,048 | 7 | 0.3% |

The author file is 218,602 bytes; lowering adds about 24 KB (the `curiosity` preset expands), so the lowered core is the artifact that binds first. Text sidecar: 374 routes against the 1,024 cap.

## 2. Heap, one desktop run (`secret_n.txt`)

| Phase | Peak | Retained |
| --- | ---: | ---: |
| Compile (242,439 B in) | 1.90 MB (7.8×) | 0.86 MB (3.5×) |
| `Session::new` (clones world, builds index) | 0.71 MB | 0.71 MB |
| Restore of the largest walk snapshot (614 B) | 5.5 KB | 1.1 KB |

Compile takes about 7–24 ms on this machine (timings indicative only). Saves from play are tiny (largest seen 1,272 bytes) because the sparse format stores only deviations.

## 3. Play-time budgets (`secret_n.txt`, `attribution.txt`)

1,000 seeded playthroughs, 17,811 steps (10,390 committed, 7,421 refused), all 41 actions exercised, six endings reached, no budget exceeded. Half of each walk's moves are drawn from the alias-route command universe (133 distinct action/binding pairs, including hidden actions), half from the observed affordances. Smallest budget that leaves every transcript unchanged:

| Budget | Limit | Needed | Used |
| --- | ---: | ---: | ---: |
| `max_affordances_total` | 64 | 8 | 12.5% |
| `max_predicate_evals_step` | 2,000 | 184 | 9.2% |
| `max_effect_steps` | 256 | 19 | 7.4% |
| `max_predicate_evals_observe` | 4,000 | 291 | 7.3% |
| `max_narrative_bytes` | 16,384 | 720 | 4.4% |
| `max_candidates_per_action` | 256 | 10 | 3.9% |
| `max_observe_bytes` | 32,768 | 852 | 2.6% |
| `max_rng_samples_step`, `max_media_cues_step` | 64, 16 | 0 | never used |

Attribution: lowering `max_predicate_evals_step` to 183 makes only `move` fail (2 times); at 120 it is mostly `move` (626 of 687). `move` is also 31,774 bytes, 15% of the core world.

## 4. What this supports, and what it does not

- Memory is not the N problem. Heap is roughly proportional to world size here (about 8× source at peak, about 6.5× retained including the session). Linear scaling to 0.5–1 MiB of source gives about 4–8 MB peak. That is an extrapolation from one world shape, not a measurement.
- The binding limits for Secret are admission: lowered source bytes (92.5%), Player properties (100%) and nodes (77.8%). The sparse save format and every play-time budget have more than 8× headroom on what has been played.
- Complete Secret cannot fit the conservative admission, whatever else is true. Rough extrapolation, not measured: the remaining rows cost about 300–600 bytes each in the current encoding, so a complete core is probably 0.45–0.8 MB and 30,000–50,000 nodes. The Open Horizon middle envelope (1 MiB, 100,000 nodes, 128 properties, 256 actions, 2,048 routes) covers that with margin; the conservative one does not. Whether the real number lands there depends on how the remaining 700 rows are represented.
- Items to watch, not yet problems: `max_effect_depth` is 5 of 8 and is an execution-profile field, so raising it would be a profile change; `move` carries most per-step predicate cost and will grow with room-entry consequences; the text sidecar is 374 of 1,024 routes and an exact-route design may need the larger cap.
- Not covered: wasm32, browser retention, Pixel, the 3 GB emulator, the CLI text-adapter heap, `rel_has_any(to)` on a large relation (Secret's relations are small), long-session repeated play, and any complete-game playthrough. Random and route-driven walks reach 41/41 actions and six endings but are not a proof that every state is within budget.
