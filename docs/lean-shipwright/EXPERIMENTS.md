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
