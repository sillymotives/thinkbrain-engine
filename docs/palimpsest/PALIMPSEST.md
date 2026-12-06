# Operation Palimpsest: sparse persistence prototype (`thinkbrain-snapshot-exp-2`)

Experimental branch `exp/palimpsest`, based on main `0cb4ad73` (Lean Shipwright merged). Not a format freeze,
not a default, not for merge without Gem's review and Duncan's go. Dense exp-1 is unchanged.

## What this implements (from KAI-036 section A)

| Item | Where | Status |
|---|---|---|
| Compiler-derived conservative write-set `(kind, prop)` | `src/writeset.rs` | Done. Iterative explicit stack, each block once under its formal kinds, all `first_match` arms and `else`, all `choose_weighted` options, exhaustive `match` over `Effect`. `rel_target` widens to every kind on either end of the relation (covers symmetric and direction). An unresolvable target widens to every kind. A kind without the property is not marked. Never serialised, never read from input, not in the world digest. |
| Release-build write guard | `Tx::write_prop` in `src/state.rs`, five call sites in `src/session.rs` | Done. Real check (no `debug_assert!`), returns `TxAbort::EngineRefusal` code `write_set_violation`, step aborts atomically. Inert for dense sessions. |
| Sparse export | `src/snapshot.rs` | Done. Only deviating writable slots in `props`; every mutable relation present with its full sorted edge list (empty list included). |
| Sparse restore | `src/snapshot.rs` | Done. Rejects unknown entity or property, empty entity object (`NonCanonicalProperty`), writable value equal to the entity's own initial value (`NonCanonicalProperty`), ANY non-writable property even if equal to initial (`ImmutablePropertyModified`), missing mutable relation (`MissingRelation`), immutable relation, bad endpoint kinds, cardinality and edge-limit violations, bad values. Failed restore leaves the session untouched (tested). |
| Profile identity | `src/profile.rs`, `Limits::sparse_snapshots`, `Limits::with_sparse_snapshots()` | Done. New domain prefix `thinkbrain/execution-profile/exp-2-sparse-persistence\n`; canonical bytes add `snapshot_encoding_sparse=1` (and `max_effect_depth` when present). Four distinct identities (exp-0/exp-1 world x dense/sparse), tested pairwise. Existing dense identities are byte-identical (all existing golden tests pass). |
| Version separation | `EXPERIMENTAL_SPARSE_SNAPSHOT_VERSION` | Done. Dense session refuses exp-2, sparse session refuses exp-1 and exp-0, both as `UnsupportedSnapshotVersion`. No migration. |
| Sparse-aware closure | `check_snapshot_closure(.., sparse)` in `src/compiler.rs` | Done. Charges only writable slots and only entities whose kind has one; still charges full mutable relation metadata, worst-case edge count, envelope and depth. Runs after actions, triggers and blocks are compiled. |

Selection: `Limits::default().with_sparse_snapshots()`. There is no CLI or Reader switch.

## Evidence (all run in this session on the build host; not device measurements)

Local gates on `exp/palimpsest`: `cargo fmt --check`, `clippy --workspace --all-targets -D warnings`, `cargo test --workspace --locked`
all pass. 11 integration tests in `tests/palimpsest.rs`, 2 guard unit tests in `src/writeset.rs` (also run with `--release`).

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
* `DecimalU64` symmetry (KAI-036 asks it be settled explicitly before freeze) is untouched: step, seed and state keep their current form.
* The closure is still an entity x property scan. Per-kind aggregation was not needed at these sizes (see analysis cost) and was not built.
* The write-set is conservative by design: it is not a reachability proof. A slot that is written only in dead code is still writable.
* Restore of a dense exp-1 save into a sparse session is refused, so existing saves cannot be loaded by a sparse world (no migration by design).
* Work-based observation charging is a separate track and is not in this branch.

## Where Gem should look for counterexamples

1. `derive_write_set`: any write form or call shape that reaches a slot the set misses. The guard backstops it, but a miss would make a legal
   action abort, so completeness matters for behaviour, not just safety.
2. `parse_sparse_props` ordering of checks (unknown, immutable, value, canonical) and whether any input yields two accepted encodings of one state.
3. Closure arithmetic when `sparse` and a kind has writable slots on only some entities (all entities of the kind are charged).
4. Profile identity: whether `snapshot_encoding_sparse` plus a distinct prefix is enough domain separation, or the encoding should also bind the wire version string.
