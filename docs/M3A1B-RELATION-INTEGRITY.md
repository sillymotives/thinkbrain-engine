# M3a.1b — Relation Integrity

**Status:** Draft corrective slice based on merged M3a.0 `b952b02d9978f569844fdc0945a1b9ec4c1f445e226a5c34c8567f570afa157c`. Independent of spatial authoring PR #14; no changes to its branch. Review and exact-head CI required before merge.

## Defect

`clear_rel` parsed both endpoint references but did not check their possible kinds against the relation declaration. Its runtime implementation also called `clear_edge` without validating the actual resolved kinds. One-hop relation targets may legitimately have a union of possible target kinds. As with `set_rel`, the compiler rejects disjoint possibilities; overlapping possibilities require a runtime check of the actual endpoint kinds.

## Acceptance checklist

- Compiler reports `TypeMismatch` at the relevant `.from` or `.to` path for disjoint possible kinds, including literals, typed parameters, and disjoint relation targets.
- Runtime resolves references against provisional state, checks `from` and optional `to` before clearing or marking the effect tainted, and uses the existing `relation_kind_mismatch` engine refusal. Player output remains scrubbed; the diagnostic is author-only.
- Both the one-endpoint (all outgoing edges) and two-endpoint (single edge) forms must reject wrong actual kinds even when no edge exists. Valid absent edges remain idempotent successful effects; the action can still commit and advance the step.
- Dynamic resolution following an earlier mutation uses the current provisional state, not stale committed state. A mismatch rolls back step, RNG, property changes, edge changes, narrative and media cues. Missing relation targets and immutable relation errors retain their original behaviour.
- Positive dynamic and typed-parameter clearing, repeated clearing, and snapshot equality on refusal are explicitly exercised. No change to symmetric relation storage or cardinality rules.
- Pinned formatter, Clippy, complete workspace tests, six CLI scenario replays and existing platform qualifications must pass. No new runtime dependency, format, or ABI. No optimisation in this corrective slice.

## Deferred scalability evidence

Current `RelStore` uses deterministic ordered sets, with linear scans for single-target and occupancy queries. `Session::step_with_diagnostics` clones mutable state only after initial eligibility validation. Keep this rollback-friendly architecture until real measurements justify changes.

At full Errata qualification, record representative and stress-case entity/edge counts, transaction latency (including clone cost), observation latency (including relationship lookup cost), peak memory and snapshot size. Record the tested device/build and limits; compare scaling rather than assume microsecond performance. Before TBP format freeze, the proposed non-game knowledge exploration fixture should additionally exercise graph-heavy retrieval under bounded observation costs. If justified, evaluate deterministic indexes or other generic optimisations with replay, rollback and snapshot equivalence. No new knowledge subsystem, indexing implementation, expanded limits or KDD-07 approval implied by this note.
