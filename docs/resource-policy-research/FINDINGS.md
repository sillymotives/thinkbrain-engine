# Resource-policy research: measurements toward weighted admission (no Core change)

Status: research notes. Nothing here changes `Limits`, a default, or a format. Cloud-sandbox desktop numbers on the pinned toolchain; not Pixel, not browser WASM, not the 3 GB Android target. Not qualification of any Reader profile.

## Terminology (used consistently below)
- **peak additional heap**: exact counting allocator, high-water mark above the pre-operation baseline (ADR-003 `probe.rs`).
- **retained compiled-world heap**: counting-allocator live bytes while the `CompiledWorld` exists and the parse tree is dropped.
- **process RSS / VmHWM**: OS figures for the whole process, including allocator slack and the input buffer.
An earlier ad-hoc `/proc` run in this thread called an RSS delta "retained"; that label was wrong. Use the allocator columns.

## Reproduce
`python3 docs/adr-003-evidence/gen_worlds.py fixtures/scenarios/locked_door.json <dir>` (62 worlds, hashes checked), `python3 docs/resource-policy-research/gen_shaped_worlds.py <valid exp-1 world> <dir>`, then `sh docs/adr-003-evidence/run_all.sh <probe> <dir> 1 workshop-experimental|conservative` with `docs/adr-003-evidence/probe.rs` copied to `crates/thinkbrain-core/examples/` (do not commit the copy). TSVs here are those outputs (1 rep; heap figures are deterministic, time and RSS are not).

## Results
Shaped worlds (response-corpus base, workshop admission):
| size | prose peak / retained | predicate peak / retained |
|---|---|---|
| 0.5 MiB | 8.0 / 1.7 MiB | 12.3 / 2.2 MiB |
| 1 MiB | 13.7 / 3.0 | 26.5 / 4.3 |
| 2 MiB | 24.9 / 5.5 | 54.8 / 8.6 |
| 4 MiB | 47.6 / 10.4 | 111.3 / 17.1 |
| 8 MiB | 91.7 / 20.0 | rejected at the node cap (157 MiB peak spent before rejection) |
Last Orders response world: v3 lean 251,591 B peak 5.0 MiB retained 1.0 MiB; flat ladder 283 KB peak 5.6 MiB; room tree 336 KB peak 7.3 MiB.
Conservative control over the 62 ADR-003 worlds: 4 admitted, 58 refused, worst peak 6.6 MiB. Workshop: 34 worlds refused, worst rejection peak 228.9 MiB (hostile document parsed before refusal).

## Observations
1. Peak is mostly the transient parse tree, not the compiled world: retained is about 1/5 (prose) to 1/6.5 (predicates) of peak. A capacity policy that only looks at the compiled world misses the dominant cost.
2. Kai's correction holds: extrapolating, 5 MiB of prose is about 60 MiB peak against about 27 MiB for 1 MiB of dense predicates, a 2x gap, not 5x.
3. A two-term model fits the 40 admitted worlds: peak ≈ 3.0 B per source byte + 401 B per JSON node (median error 8%, p90 38%, max 45%). Retained ≈ 1.5 B/byte + 61 B/node (median 19%, max 66%). Small n, stress-shaped worlds from one base: indicative, not predictive. A string-bytes term and a predicate-node term were not separable with these fixtures.
4. Rejection is the expensive path: the 228.9 MiB hostile-document peak occurs before the refusal. Weighted accounting must run during parsing (the strict parser already counts nodes while building), so a running cost (bytes plus nodes times a measured constant) can abort before the tree is large. This is a design hypothesis; it needs a parser-level prototype to confirm the abort really precedes allocation.
5. Dropping a pure byte ceiling is compatible with this data only if a node/cost ceiling remains: prose scales at roughly 11 MiB peak per MiB of source, predicates about 27 MiB per MiB.

## Not done
Pixel, browser WASM and a representative 3 GB Android device (no device access from this session); tiny-text-variant and other ADR-003 shapes are covered only through the 62-world suite, not re-fitted separately; the standalone core of Second Pint was rejected by the schema in my extraction (not a measurement of it); no weighted-admission implementation.
