# Lean Shipwright promotion candidate: qualification

Branch `promo/lean-shipwright` off merged baseline `166fc20e`. Two commits: (1) release the parsed JSON tree before canonical serialization; (2) compact JSON objects (`JsonObj`, a key-sorted `Vec`) with deterministic duplicate detection. **Experiment 2 (streaming SHA-256) is not included**: it gained at most 1.1% once (1) and (2) were in, so it is dropped (all three reviewers agreed). The earlier experiment branches `exp/lean-shipwright` and `exp/lean-compact-objects` are preserved unchanged as evidence.
No `Limits`, default, execution-profile identity, schema or snapshot change. Public API note for review: `thinkbrain_core::JsonVal::Obj` now holds `JsonObj` and `JsonVal::as_obj()` returns `&JsonObj` instead of `&BTreeMap<String, JsonVal>` (pre-freeze API; `JsonObj` offers `get`, `contains_key`, `keys`, `values`, `iter`, `len`, `is_empty`, `Index<&str>`, `IntoIterator for &JsonObj`).

## GEM-015 findings and disposition
| Finding | Disposition |
|---|---|
| wasm32-unknown-unknown predictable `RandomState` allowed crafted collisions, quadratic parse | **Fixed by removing hashing entirely.** Duplicate detection uses a linear scan for the first 16 keys and one position-index sort beyond (no hash, no seed, no entropy; identical on every target). |
| `seen` not dropped before `shrink_to_fit` | Moot: there is no transient set; only a 4-byte-per-key position index, freed before the shrink. |
| `RandomState::new()` per object, triple hashing | Moot (no hashing). |
| Unused `pub fn insert_new_sorted` with a contradicting doc comment | Removed. |
| `parse_strict_json` rustdoc deleted | Restored. |
| Public API change should be acknowledged | Noted above and in the PR text. |
| Missing >16-key boundary tests | Added: duplicate on the 17th/18th/41st key; duplicate beats a later depth error above 16 keys; node limit on the 17th key's value; adversarial insertion orders; and a differential test against the original algorithm (below). |
| Pre-allocation parse-byte accounting (pair or follow) | **Not done; deliberately deferred.** It adds a new Core resource limit, which is a consequential decision for discussion, not an optimization. |

An intermediate design (sorted runs, "Bentley-Saxe", Gem's Option A) was built and **rejected on measurement**: it removed the hash defect but took 5.6 s on a 650,000-key object in random order against 1.0 s for baseline. The shipped design takes 0.66 s.

## Behaviour preservation
- **Differential test** (`json_strict.rs`): a reference parser reproducing the original at-read `BTreeMap` algorithm is compared with `parse_strict_json` on random nested documents (objects of 0 to 55 keys, repeats, arrays, truncation and stray-byte corruption, random depth and node limits), requiring identical `Ok` trees and identical errors. 3,000 documents run in the default test suite; 40,000 run in `matches_original_algorithm_extended_qualification_run` (`--ignored`), all identical, with coverage assertions that every outcome class (ok, duplicate, budget, syntax) is exercised. It found no behavioural difference between the shipped parser and the original. (Its first run failed on one generated 1.17 MB document, a test-harness artifact because the reference parser has no size cap; generated documents are now capped at 64 KiB.)
- **Digest and result parity**, baseline vs candidate: 101 files (every `fixtures/**/*.json` plus the 73 ADR-003/padded/response worlds, both parse and compile): 53 compile, 53 digests identical; the 48 refusals have identical codes and messages. Conservative-admission control: 146 of 146 run results identical. 3-repetition workshop run over the 73 worlds: 0 mismatches; peak heap identical across repetitions (deterministic).
- **CLI**: `validate --json`, `observe --json` and `compile --emit-core` over the scenario fixtures, Second Pint and the response world under both admission modes: 42 invocations, output byte-identical; `run` with events and seed over five scenarios identical.

## CI-equivalent gates (this head)
`cargo fmt --all -- --check` exit 0 (re-run after the `u32` guard: 165 tests; wasm32-wasip1 18 tests; clippy `-D warnings` also clean on wasm32-wasip1 and wasm32-unknown-unknown); `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `cargo test --workspace --locked`: 164 passed, 0 failed, 1 ignored (the 40,000-document run, executed separately in release: passed); CLI validate of the three scenarios exit 0. `wasm32-wasip1` (Node runner): 17 library tests pass including the differential test. `wasm32-unknown-unknown`: `thinkbrain-core` builds; not executed there or in a browser. Hosted CI for this branch is reported by the PR, not claimed here.

## Memory and time (exact counting allocator, cloud-sandbox desktop, 3 repetitions)
Compile peak additional heap, 38 admitted worlds: **median -62.0%, range -72.3% to -36.2%**. Retained compiled-world heap unchanged.
| world | baseline | candidate | time (median of 3) |
|---|---|---|---|
| 698k text variants | 318.9 MiB | 120.6 MiB (-62.2%) | 453 to 415 ms |
| 698k named predicates | 309.4 | 118.8 (-61.6%) | 665 to 670 ms |
| 400k text variants | 178.4 | 65.9 (-63.1%) | 393 to 230 ms |
| at-cap nodes | 272.4 | 76.6 (-71.9%) | 282 to 181 ms |
| 8 MiB padded prose | 91.7 | 39.9 (-56.4%) | 248 to 214 ms |
| 10 MiB prose | 43.4 | 27.7 (-36.2%) | 94 to 105 ms |
Time is noisy and was not claimed as an improvement: on the 21 worlds of at least 50 ms the median change was -20% and the worst +21% (the same-shaped 10 MiB prose twins moved +12% and -24%).

### Hostile shapes (`parse`, workshop admission, median of 3; baseline / candidate)
| shape | peak MiB | time ms |
|---|---|---|
| one object, 650,000 keys, random order | 57.4 / 62.7 (+9%) | 987 / 662 |
| 650,000 keys, descending | 71.7 / 63.4 | 145 / 104 |
| 650,000 keys, ascending | 71.7 / 63.4 | 338 / 93 |
| 650,000 keys, duplicate as the last key | 66.1 / 62.7 | 339 / 191 (identical rejection) |
| 9,000 keys with a 1 KB shared prefix | 9.6 / 9.5 | 19 / 10 |
| 2,400 keys with a 4 KB shared prefix | 9.4 / 9.4 | 20 / 9 |
| 28,000 objects of 17 keys | 55.3 / 27.5 | 107 / 90 |
The only regression found is peak heap on a single 650,000-key object in random order (+9%, vector doubling slack versus B-tree packing). All other shapes are lower in memory and time.

## Not established
Android, a browser, a 3 GB device, or any Reader qualification; hosted CI on this branch; any speed claim.
Objects too large for the `u32` key-position index: an object that would reach 2^32-1 keys is refused as `NodesExceeded` rather than truncated (`object_key_count_unindexable`; the boundary is unit-tested, the 4-billion-key path itself cannot be exercised). Unreachable under every defined profile; this guards unusually large custom library limits.
Reproduce: see `docs/adr-003-evidence/ballast/README.md` (copy `docs/adr-003-evidence/probe.rs` to `crates/thinkbrain-core/examples/`, do not commit) and `evidence/compare.py`; TSVs in `evidence/`.
