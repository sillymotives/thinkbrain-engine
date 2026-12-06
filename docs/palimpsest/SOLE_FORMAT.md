# Sparse as the sole development format: evaluation

Status: evaluation only. Nothing here is merged or frozen. Dev has no compatibility contracts (Duncan).

## Recommendation
Make sparse exp-2 the only snapshot format, and retire dense exp-1 and the exp-0 schema path, in one
dedicated PR after #46 is reviewed. The semantics are equal (differential test), capacity rises
2-45x, compile cost is unchanged. What remains is mechanical re-pinning, not redesign.

## Canonical serialization (done on exp/palimpsest-sole)
Restore re-renders the validated state with the exporter and requires byte equality
(`RestoreError::NonCanonicalEncoding`). One state, one byte string. Eight re-spellings are refused
atomically (compact, re-keyed pretty, trailing newline, leading space, `"04"` DecimalU64, escaped
text, escaped key, tab indent). Restore cost is within noise (2.6-4.1 ms at the measured ceilings).
Compact rendering is ~50% smaller (light 75,254 -> 37,210 B; heavy 109,254 -> 55,210 B). Not adopted:
it is a decision for Duncan, since it changes every pinned snapshot byte.

## Dry-run: sparse default + exp-0 fixtures sed-migrated to exp-1 (thrown away; patch kept off-repo)
`cargo test --workspace`: 55 failures in 11 targets, none a semantic regression found so far.
- Author/CLI lowering still emits exp-0, which sparse refuses (CLI + text: ~22). Fix: author emits exp-1.
- Pinned identities and digests need re-pinning: execution_profile 8, shared_rules 4,
  oracle_fixtures 3, baseline_equivalence 2.
- Dense-assuming tests: palimpsest 7 (dense-vs-sparse comparisons collapse to sparse-only),
  negative_and_invariants 5 (hand-edited snapshots now hit NonCanonicalEncoding; closure tests sized
  for dense), m1a_workshop 2, lib 2.
Unverified: whether every failure is one of these three causes; I sampled, not read all 55.

## Retirement scope
Remove: dense export/restore, `SnapshotFormat::DenseExp1`, exp-0 prefix and ids, the unguarded
`write_prop` dense branch, dense closure. Also #45 checkpoints and Python generators.

## Open decisions for Duncan
1. Compact canonical rendering (halves saves; re-pins everything once).
2. Dense restore duplicate/unsorted-edge gap disappears with retirement (no separate fix needed).
3. Do the author/text layers keep their own schema strings? Not investigated.

## Not established
Hosted CI for the sole-format change; device numbers (Pixel, browser WASM, 3 GB Android); heap peak
of the sparse path; exp-0 authoring layers beyond the failures above.
