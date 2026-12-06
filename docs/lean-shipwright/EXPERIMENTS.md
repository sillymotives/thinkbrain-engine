# Lean Shipwright: compiler memory amplification experiments

Branch `exp/lean-shipwright`, off merged baseline `166fc20e`. Experiments only: no default or `Limits` change, no profile-identity change, no merge. Cloud-sandbox desktop numbers (exact counting allocator, ADR-003 probe); not device numbers.
Fixtures: the 62 ADR-003 worlds (regenerated, hashes checked) plus 10 padded prose/predicate worlds and the Last Orders lean world: 73 worlds, parse and compile, workshop-experimental admission.
Reproduce: copy `docs/adr-003-evidence/probe.rs` to `crates/thinkbrain-core/examples/` (do not commit), build `--example probe`, run `docs/adr-003-evidence/run_all.sh <probe> <dir> 1 workshop-experimental`, compare with `compare.py base.tsv exp.tsv`. TSVs are included.

## Experiment 1: release the parsed tree before canonical serialization (commit 1)
`compile_world_bytes_with_limits` now calls `compile_world_data`, which owns the parse tree and drops it on return.
- Digest and result parity: 0 mismatches over 146 world-and-mode runs. Rejection-path peaks identical on all 35.
- Compile peak: 10 MiB prose world -36.2% (45.5 to 29.0 MiB); 8 MiB padded prose -16.9%; node-heavy worlds 0 to -5% (698k text variants -5.0%, 698k named predicates 0.0%). Median over the 38 admitted worlds -4.5%.
- Retained compiled-world heap unchanged everywhere.
- Core tests: 117 passed, 0 failed.

## Experiment 2: stream canonical bytes into SHA-256 (commit 2)
`serde_json::to_writer` into a `HashWriter` that feeds the hasher; byte stream identical to `to_vec`.
- Digest parity: 0 mismatches over the same 146 runs. Core tests: 117 passed.
- Additional peak change on top of experiment 1: at most -1.1% (the 10 MiB prose world); 0.0% on everything else. Once the tree is released early, the canonical buffer is no longer on the peak path.
- It is correct and removes a full second copy of the world from the compile tail, but on this evidence it does not justify itself alone.

## Where the peak actually is
After both experiments, the parse tree alone is 74 to 85% of compile peak on node-heavy worlds (parse-only peak vs compile peak: 698k named predicates 231.9 / 309.4 MiB; at-cap 228.4 / 268.4; padded predicates 4 MiB 86.3 / 103.5). That is about 330 bytes per JSON node. The rest is the compiled data being built while the tree is still alive.
So the two authorised experiments are cheap and safe but cap out at about -5% on node-heavy worlds. The substantive lever is the tree representation and allocation accounting:
- compact object storage (small objects as vectors instead of BTreeMaps; needs a duplicate-key check that is not quadratic and unchanged iteration order),
- metering keys and strings during parsing,
- compiling from the tree incrementally so more of it can be freed before the data is complete.
These were not authorised in this round and are not started.

## Experiment 3: compact JSON objects (branch `exp/lean-compact-objects`, stacked on 1 and 2)
Motivation (Gem GEM-012, confirmed by measurement): `docs/lean-shipwright/objcost.rs.txt` shows a `BTreeMap` leaf costs about 635 B per object whatever its entry count (1 entry 635 B; 11 entries 665 B; 12 entries 2,028 B), against 59 B per entry for a vector of `(String, JsonVal)`. `JsonVal` is 32 B.
Change: `JsonVal::Obj` holds `JsonObj`, a key-sorted `Vec` with the lookup API the compiler used (`get`, `contains_key`, `keys`, `values`, `iter`, `len`, `Index<&str>`). Duplicate keys are detected when each key is read, before its value, as before: linear scan while an object has at most 16 keys, a transient hash set of key hashes beyond (membership only, then verified by comparing keys), so a huge object is never quadratic.
Evidence (73 worlds, workshop admission, compared with experiment 2; parity checked against baseline too):
- Digest and result parity: 0 mismatches over 146 world-and-mode runs. 157 workspace tests pass, including a differential test of first-duplicate-in-document-order and sorted iteration across the 16-key switchover, and a test that a duplicate is reported before a later depth error.
- Compile peak: median -61.3%, range -15.9% to -72.0% over the 38 admitted worlds. Against the original baseline: median -62.0%, range -40.4% to -72.3%. 698k named predicates 324.5 to 124.6 MiB; at-cap world 281.4 to 80.3 MiB; 10 MiB prose 45.5 (baseline) to 24.1 MiB.
- Parse tree alone for 698k nodes: 231.9 to 44.7 MiB (about 330 B/node to about 64 B/node).
- Retained compiled-world heap unchanged (the compiled form never used these maps). Compile time did not regress (e.g. 698k predicates 519 to 440 ms, single runs, noisy).
- Hostile shapes (`parse` mode, workshop): one object with 650,000 keys: peak 69.3 to 72.6 MiB (+4.8%, the transient hash set plus sort), time 290 to 264 ms, retained 69.3 to 40.8 MiB. Same object with a late duplicate: identical `duplicate JSON object key "k17"` rejection, 279 to 194 ms. 30,000 objects of 16 keys: 61.9 to 29.1 MiB; 28,000 objects of 17 keys (just over the scan threshold): 58.0 to 28.9 MiB.
- Rejection-path peaks changed (smaller trees) but every rejection code and message is identical.
Known cost: a single very large object pays about 5% more peak than before. Not found: any behavioural difference. Not tested: Android/WASM, and `snapshot.rs`/CLI paths beyond the existing tests.
Decision for discussion: this is the first change in the series that moves capacity meaningfully; it alters a Core type used across the compiler, so it should be reviewed as its own PR before anything is built on it. Next measured lever: the remaining parse-time costs (string allocation per key and value, interning repeated keys) and compiling incrementally; neither started.
