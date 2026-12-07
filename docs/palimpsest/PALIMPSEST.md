# Operation Palimpsest: sparse persistence prototype (`thinkbrain-snapshot-exp-2`)

Experimental branch `exp/palimpsest`, based on main `0cb4ad73` (Lean Shipwright merged). Not a format freeze,
not a default, not for merge without Gem's review and Duncan's go. Dense exp-1 is unchanged.

**History.** The first commit (`9de1c5c9`) was written from KAI-036 section A alone; I had not read GEM-016's five
contract pins. The second commit applies them and records where the first prototype differed (see "GEM-016 pins" below).

## What this implements (from KAI-036 section A)

| Item | Where | Status |
|---|---|---|
| Compiler-derived conservative write-set `(kind, prop)` | `src/writeset.rs` | Done. `Tx.props` is now private to `state.rs` (read through `written_prop`), so no effect can bypass the guard. Iterative explicit stack, each block once under its formal kinds, all `first_match` arms and `else`, all `choose_weighted` options, exhaustive `match` over `Effect`. `rel_target` widens to every kind on either end of the relation (covers symmetric and direction). An unresolvable target widens to every kind. A kind without the property is not marked. Never serialised, never read from input, not in the world digest. |
| Release-build write guard | `Tx::write_prop` in `src/state.rs`, five call sites in `src/session.rs` | Done. Real check (no `debug_assert!`), returns `TxAbort::EngineRefusal` code `immutable_property_write`, step aborts atomically. Inert for dense sessions. |
| Sparse export | `src/snapshot.rs` | Done. Only deviating writable slots in `props`; every mutable relation present with its full sorted edge list (empty list included). |
| Sparse restore | `src/snapshot.rs` | Done. Pinned per-entry precedence: (1) `UnknownEntity`, (2) `InvalidSchema` (non-object or empty entity map), (3) `UnknownProperty`, (4) `ImmutablePropertyModified` (any non-writable slot, even equal to initial), (5) `InvalidPropertyValue`, (6) `NonCanonicalProperty` (equal to that entity's own initial). Also: `MissingRelation`, `ended` required, `NonCanonicalRelation` (edge not in canonical endpoint order, unsorted or duplicate), immutable relation, kind mismatch, cardinality and edge-limit violations. Restore iterates only the `props` entries it is given; it never walks all entities and never calls `sparse_from_full`. Failed restore leaves the session untouched (tested). |
| Profile identity | `src/profile.rs`: `SnapshotFormat { DenseExp1, SparseExp2 }` on `Limits` and `PersistenceParameters`, `Limits::with_sparse_snapshots()` | Done. New domain prefix `thinkbrain/execution-profile/exp-2-sparse-persistence\n`; canonical bytes add `snapshot_format=2`. exp-0 worlds are refused under sparse (`UnsupportedSchemaVersion`). Golden id computed independently by `tools/palimpsest/golden_identity.py` (which first reproduces the pinned exp-0 and exp-1 ids) and pinned in `tests/palimpsest.rs`. Existing dense identities are byte-identical. |
| Version separation | `EXPERIMENTAL_SPARSE_SNAPSHOT_VERSION` | Done. Dense session refuses exp-2, sparse session refuses exp-1 and exp-0, both as `UnsupportedSnapshotVersion`. No migration. |
| Sparse-aware closure | `check_sparse_snapshot_closure` in `src/compiler.rs` (the dense function is restored byte-for-byte) | Done. Aggregated per kind, O(|K|*|P| + |E|), `checked_*` arithmetic with overflow reported as `LimitExceeded`; charges only writable slots and kinds that have one; still charges mutable relation metadata, worst-case edges, envelope and depth (`has_any_writable_prop`). A differential test shows it charges exactly the dense formula when every slot is writable. |

Selection: `Limits::default().with_sparse_snapshots()`. There is no CLI or Reader switch.

## Evidence (all run in this session on the build host; not device measurements)

Local gates on `exp/palimpsest`: `cargo fmt --check`, `clippy --workspace --all-targets -D warnings`, `cargo test --workspace --locked`
all pass. 12 integration tests in `tests/palimpsest.rs`, 2 guard unit tests in `src/writeset.rs` (also run with `--release`).

Capacity ceiling (`examples/palimpsest_measure.rs`, `measure_ceiling.tsv`), 2 MiB / 131,072-node snapshot cap unchanged, one kind,
N entities, admission raised only so the closure is what refuses:

| Shape (immutable text slots x max bytes, writable ints) | Dense max concepts | Sparse max concepts | Ratio |
|---|---|---|---|
| 4 x 24, 1 | 2,712 | 24,501 | 9.0x |
| 8 x 24, 1 | 1,435 | 24,501 | 17.1x |
| 12 x 48, 2 | 533 | 15,724 | 29.5x |

The sparse ceiling does not depend on how many immutable slots a concept has; it depends on writable slots. The byte cap binds
(about 85 B and 133 B worst case per concept), not the node cap. The heavy row is consistent with Gem's modelled 549 to about
15,400. Actual save size with the first 2,000 concepts' writable slots all touched: 275,878 B dense vs 75,254 B sparse (light shape).

Analysis cost (`measure_compile_cost.tsv`, median of 31, release): compile at 500 entities 1.61 ms dense vs 1.63 ms sparse; at 1,000 entities
3.25 vs 3.34 ms. Sparse compiles worlds dense refuses (10,000 entities: 36 ms; 15,000: 57 ms). Export and restore of the sparse snapshot
were not slower than dense in these runs (see TSV; single runs, not a benchmark).

## Not established

* No device numbers: no Pixel, browser WASM or 3 GB Android measurement. Heap peak of the sparse path is not measured.
* Not run in browser/Android CI yet; no hosted CI has run on this branch.
* The ceiling is a persistence ceiling only. Source size, node count, per-step execution work, observation cost, relations (all mutable
  edges are still charged at `max_mutable_edges`) and device memory are independent limits and are not raised here.
* `DecimalU64` still accepts leading zeros (Gem verified, c43354d); untouched here. exp-2 restore does not tighten it, so two encodings of `step`/`rng_*` remain. Track before any freeze.
* Dense exp-1 restore has the same duplicate/unsorted-edge gap that exp-2 now closes (`rels` duplicates restore silently). Not changed: dense is out of scope. Worth a decision.
* The write-set is conservative by design: it is not a reachability proof. A slot that is written only in dead code is still writable.
* Restore of a dense exp-1 save into a sparse session is refused, so existing saves cannot be loaded by a sparse world (no migration by design).
* Work-based observation charging is a separate track and is not in this branch.

## GEM-016 pins: what changed from the first prototype

| Pin | First prototype | Now |
|---|---|---|
| 1 central guard, props private, code `immutable_property_write` | guard present, `Tx.props` crate-visible, code `write_set_violation` | as pinned |
| 2 write-set soundness | as pinned (both relation ends widened, kinds without the prop filtered) | unchanged |
| 3 per-kind closure, checked math, no `sparse_from_full` in restore | entity x property scan, saturating | per-kind, checked; restore never walks all entities |
| 4 canonical rules and 6-step precedence, `MissingRelation`, `ended` presence | empty entity was `NonCanonicalProperty`; `ended` omittable; unsorted/duplicate edges accepted | pinned precedence; `ended` required; `NonCanonicalRelation` added (found by a test, not by review) |
| 5 `SnapshotFormat`, refuse exp-0, independent golden vector | bool flag; exp-0 accepted; no independent vector | enum; exp-0 refused; Python golden vector |

Measurements were re-run on exp-1 worlds with the new closure; ceilings and costs are unchanged.

## Where Gem should look for counterexamples

1. `derive_write_set`: any write form or call shape that reaches a slot the set misses. The guard backstops it, but a miss would make a legal
   action abort, so completeness matters for behaviour, not just safety.
2. `parse_sparse_props` ordering of checks (unknown, immutable, value, canonical) and whether any input yields two accepted encodings of one state.
3. Closure arithmetic when `sparse` and a kind has writable slots on only some entities (all entities of the kind are charged).
4. Profile identity: whether `snapshot_encoding_sparse` plus a distinct prefix is enough domain separation, or the encoding should also bind the wire version string.
