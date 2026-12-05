# The Athenaeum — Stage 2 findings (isolated experiment; no production change)

**Guiding question (Kai):** can a world become substantially richer without making an ordinary interaction substantially more expensive?

**Short answer, on this evidence:** yes for the two costs examined. A step now costs about 3 µs whether the world holds 255 or 16,000 characters, where it cost 62 µs to 2.2 ms before. An observation that follows a relation costs about 3 µs where it cost 64 µs to 1 ms. Memory per session fell 41% to 76%, depending on whether an index is needed. The wall that remains is no longer interaction cost: it is how the budgets and the snapshot closure are *accounted* (section 5).

Constraints kept: branch `exp/athenaeum-stage2`, based on the stage 1 branch (which is based on Ballast). Nothing is merged, released, frozen or proposed as a format. No budget, limit default or profile was changed. The snapshot format and the world schema are unchanged. Every line of Core behaviour change is in this branch only.

## 1. Instrumentation first
A feature-gated timer (`athenaeum-instrument`, off by default) split each step. Baseline, steady state over 3,000 steps:

| concepts | step | whole-state clone | drop of replaced state | share |
|---:|---:|---:|---:|---:|
| 255 | 34 µs | 20 µs | 12 µs | 95% |
| 1,000 | 134 µs | 80 µs | 50 µs | 98% |
| 4,000 | 1,317 µs | 856 µs | 449 µs | 99% |

So stage 1's hypothesis held: the transaction copy and the release of the old state were 90–99% of a step, and no budget could see them.

## 2. Immutable world data versus mutable session state
**Design.** Committed state keeps only the properties that differ from the world's initial values (a sparse map); effective value is that map, else the immutable value in `CompiledWorld`. A step writes into a `Tx` layer (property writes, the relations it touched, rng state, ended, step). Reads check the `Tx`, then committed state, then the world. Commit applies the layer and keeps the sparse form canonical (a write equal to the initial value removes the deviation). A refused or failed step drops the layer and leaves committed state untouched. Snapshots and `inspect_debug` still present the dense form, byte-identical to before.

**Why this and not the alternatives.** An undo log fails because triggers read the *committed* state mid-transaction. Persistent or shared maps still copy the outer map on the first write. Relations are copied per relation touched, which is bounded by `max_mutable_edges`.

**Property-level immutability needs no declaration to be free.** The sparse map is per (entity, property). A character's `name` and `history` are never written, so they cost nothing per step, while `location` and `mood` live in the overlay. Nothing in the schema had to change.

**Results** (steady state; cast variant = a ~400-byte immutable `history` plus mutable `location` and `mood`, written by every step):

| concepts | step before | step after | | session heap before | after |
|---:|---:|---:|---|---:|---:|
| 255 | 62 µs | 2.9 µs | | 349 KiB | 85 KiB |
| 1,000 | 391 µs | 3.0 µs | | 1.34 MiB | 0.32 MiB |
| 4,000 | 2,206 µs | 3.0 µs | | 5.35 MiB | 1.29 MiB |
| 16,000 | — | 3.0 µs | | — | 5.2 MiB |

Plain read-only worlds: step 1.3 ms → 1.6 µs at 4,000 concepts.

## 3. Bounded, indexed relation retrieval
`observe()` found scoped candidates by visiting every entity of the parameter's kind, and rebuilt that list on every call. Now a per-session index (built once, only for immutable relations an observation can anchor on) gives the neighbours of the anchor in ascending id order, and per-kind id lists replace the per-call scan. It covers a single `rel_to` / `rel_from` scope and `entity_list` filters of the form `rel_has($self, X)` / `rel_has(X, $self)`. Everything else falls back to the scan. `rel_target` resolution and non-symmetric `rel_has_any` use ordered range lookups instead of scans.

**Budget behaviour is preserved exactly, by default.** Skipped candidates are charged where the scan would have charged them, in one step (`tick_pred_n`, which fails with the same message at the same point). The result is that observation outputs, order, visibility, *and the exact failures* are identical.

| concepts | observe before (scan) | after |
|---:|---:|---:|
| 255 | 58 µs | 2.4 µs |
| 1,000 | 226 µs | 2.6 µs |
| 4,000 | 1,001 µs | 2.6 µs |

**Experimental work-based charge** (feature-gated, off by default, outcome-affecting): charging for work done instead of candidates skipped makes the predicate cost of the same observation 14 (scoped) or 5 (scan) at every size, instead of 2N+8 or N. At the default observe budget of 4,000, scoped observation then works at 4,000 concepts instead of failing near 2,000. This changes which observations succeed, so it would need a deliberate profile decision. I have not proposed it.

## 4. Equivalence evidence (the part that must be right)
- **Pinned in the repo:** `tests/baseline_equivalence.rs` replays 22 seeded traces and compares sha256 to hashes produced by the *pre-overlay* build. A trace records every observation, every player outcome and author diagnostic, a snapshot every five steps with a restore round trip and restored-observation check, and the final debug inspection. This pins provisional reads, rollback, RNG, trigger order, endings, snapshot integrity and budget behaviour.
- **Broader comparison, baseline binary against new binary:** 78 fixture and generated traces at the end, and earlier 88 fixture/Athenaeum traces, 60 transaction-semantics traces (committed 6,495, refused 5,317, budget-exceeded 188, scrubbed rollbacks 840, trigger firings 64) and 174 traces of an earlier version of the index world (before its mixed-kind relation was added) including 7,560 observation failures and 2,880 successes across budget, affordance, candidate, byte and depth limits. All identical. The final index world is covered by the in-repo pins, the 78-trace final comparison and the eight-way mutation check.
- **The harness can fail:** I broke the build eight ways and each was caught: rng not committed, trigger "was true" read from provisional state, relation copy-on-write losing its base, rollback leaking writes, skipped candidates not charged, survivors reversed, symmetric index one-directional, kind filter dropped. Four of these also fail the in-repo test.
- **A mistake I made and fixed:** my first budget sweep (506 comparisons) never applied its overrides, so it proved nothing. I found it because no observation errors appeared, fixed the harness, and reran. The index world also initially exceeded the affordance budget at default limits, so its success path was untested until I fixed that.
- fmt, clippy `-D warnings` (with and without the feature) and `cargo test --workspace --locked` pass on 1.100.1. 81 tests, one more than the stage 1 branch.

## 5. What is still a wall, in the order met
1. `max_entities = 256` (admission). Raised in the harness only.
2. **Observe budget accounting.** Unchanged by design. Scoped discovery still fails near 2,000 concepts at the default budget although it now does constant work.
3. **Snapshot closure.** Worst-case dense snapshot size is checked at compile time against `max_snapshot_bytes` (2 MiB). With a 400-byte immutable history per character it rejects the world at **about 560 characters** (3.7 MB needed at 1,000), far earlier than the ~4,900 of stage 1's tiny payloads. This is the strongest finding of the stage: almost nothing in those worlds can change.
4. `max_source_bytes` (10 MiB workshop): the 16,000-character cast world is 10.2 MB; 24,000 is refused.

Snapshot findings (analysis only; no sparse restore path was built): derived from the actions, the writable property names in the cast world are `location` and `mood`, so 60% of the slots can never deviate. After 20 consults a sparse snapshot would be about 1.4 KB against 2.2 MB dense at 4,000 characters.

## 6. Costs I introduced or found
- The index adds about 240 bytes per concept (per-kind id lists and, for symmetric relations, both directions). Session heap is 338 B/concept for a plain world (was 978), 579 B/concept with a symmetric indexed relation. Interning ids would reduce this.
- Each session still copies the world's immutable relations (about 300 B/concept here). That is another instance of "immutable data duplicated per session" and could move into the compiled world.
- The relation overlay copies a whole relation on first touch. That is bounded by `max_mutable_edges`, not by world size, but it is not proportional to the edges touched.
- Arbitrary `entity_list` filters, `rel_has_any_to` and symmetric `has_any` still scan.
- In the stage 1 per-session harness, the *first* step on a fresh session still rises from 6 µs to 27 µs between 255 and 4,000 concepts, while steady state is flat (3.0 µs). I did not investigate; cold caches are my guess, not a finding.
- Everything was measured on one cloud machine; timings are indicative, counts and heap are exact.

## 7. Decisions for Kai and Duncan (none taken)
1. **Overlay and sparse state** change no format and no budget. They are the candidate for a proper, reviewed change. It would need your decision and a PR into the qualification line.
2. **Sparse snapshots** are a new snapshot version (profile and format decision). The measurement says it is worth deciding.
3. **Deriving immutability for the snapshot closure** changes what `max_snapshot_bytes` means and therefore the profile identity. The cast world says this matters more than anything else here.
4. **Work-based observe accounting** changes which observations succeed. Same class of decision.
5. Whether to share immutable relations in the compiled world, and to intern ids, as pure memory work.

## Files
`ATHENAEUM-STAGE2.md` (this), `stage2/` (generators, tables, golden hashes), `crates/thinkbrain-core/{src/index.rs, src/experiment.rs, examples/*, tests/baseline_equivalence.rs}`, `fixtures/athenaeum/`.
