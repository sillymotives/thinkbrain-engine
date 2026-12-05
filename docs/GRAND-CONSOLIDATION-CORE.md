# Grand Consolidation: Core candidate

**Status: draft candidate, 5 December 2026.** Branch `integration/grand-consolidation-core`, started from
PR #29 `e301bb5c79068934903100277123f1b44b8a12c476b267da3875d6eb480e5b38` (which already carries Ballast #19,
Athenaeum #20/#25 and the shared-rules prototype). No main merge, release, schema or format freeze. Experiments
stay experiments; `exp-1` is not a public format.

## What changed relative to #29 (8 files)

| Commit | Change | Source |
|---|---|---|
| `e224917`, `557e709` | `clear_rel` endpoint kinds checked at compile time (`TypeMismatch` at `.from`/`.to`) and at runtime (`relation_kind_mismatch`, scrubbed for players). Cherry-picked from #15's original code-only head `90d0825`; the only conflict (session.rs) was resolved onto the sparse-state `provisional.clear_edge(&state.mutable_rels, ..)` call. The 5-test regression suite and the design note are carried over unchanged. Diagnostic-only #15 work is not imported. | #15 |
| `212bd4f` | GEM-010: the trigger-called failing block now asserts `Refused`, `action_refused`, the generic player text and the `absent_relation_target` author diagnostic; a two-operand tight-budget precedence sweep is added; a dead placeholder is removed. | GEM-010 |
| `e0b1acc`, `1b6679c` | GEM-008 #1: the per-step deep clone of the action definition is a borrow. No behaviour change. | GEM-008 |
| `ccb43e9` | GEM-008 #3: a literal written to a `rel_target` that may resolve to several kinds is validated against the intersection of their bounds (tightest int `min`/`max`, smallest text `max_bytes`), not the first kind in sorted-name order. | GEM-008 |
| `7f2b09a` | GEM-008 #2: indexed observation falls back to the scan when the anchor's degree exceeds the number of candidates (probe bounded to \|kind\|+1), so default mode no longer does unmetered hub walks; in the experimental work-based mode a hit is billed once, not twice. | GEM-008 |
| `f770304` | The small-stack predicate-chain helper runs the closure directly on `wasm32-wasip1` (no threads). Harness portability, not an engine change. | KAI-019 |

New tests: `tests/core_consolidation.rs` (3: order-independent mixed bounds in both name orders for int and text;
hub-degree-independent default observation cost; work-based hub bound, `athenaeum-instrument` only) and
`tests/relation_integrity.rs` (5).

## Semantics and profile decisions

- **Profile identities unchanged.** exp-0 conservative `43a380b8df062bf1d0c0e5b64279e64dcc2734bd70f35e785aa346583744e273`;
  exp-1 conservative `afef11d8c902fd8b8d4e458d5b71bca6f136b99471284ad1a7711d4ed9df6c36` (pinned in tests). Admission limits
  (`max_blocks`, entity/JSON caps) do not enter identity. Capacity profiles live on `exp/capacity` and are not imported; no
  limit was increased. Snapshots keep carrying `execution_profile_id`.
- **One deliberate compile-time tightening (decision for review).** A literal valid only for the wider of several possible
  target kinds is now rejected, whatever the kind names. Before, acceptance depended on alphabetical kind order and could admit
  a value out of bounds for the narrower kind. All existing fixtures, scenarios and Secret still compile and replay identically.
  This is the only change that can reject a previously accepted world, and only where bounds differ across a multi-kind relation.
- **Hub fallback changes cost only in experiments.** In default mode candidates, order and charges are exactly the scan's,
  as before. Only the experimental work-based charge (feature `athenaeum-instrument`) changes (hit billed once).
- **Dual-schema oracle boundary.** exp-0 stays accepted so the 28 pinned equivalence hashes and the scenario replays keep
  guarding Core; exp-0 with an explicit `max_effect_depth` is refused. exp-1 is prototype-only. No claim of public
  compatibility, and a later exp-1-only cutover still needs fixture and authoring migration.

## Evidence at this head

Measured locally on the candidate head (single machine; no CI observed yet, see below).

- Gates: `cargo fmt --check` clean; `clippy --workspace --all-targets -D warnings` clean with default features and with
  `athenaeum-instrument`; workspace tests 134 passed / 0 failed (default) and 139 / 0 (`athenaeum-instrument`).
- wasm32-wasip1 (Node 22 WASI runner, one thread): every `thinkbrain-core` suite passes, including `predicate_dependencies`
  and the 17 dance/thirst oracle fixture tests.
- Replay: CLI `run` output is byte-identical to main `0c50903` for the five scenario worlds (`errant_record`, `locked_door`,
  `merchants_stall`, `the_relay_tape`, `the_witness`) at seeds 1, 7 and 99, and `observe` is byte-identical for
  `spatial_workshop_core` and `trial_world`. `baseline_equivalence` (28 pinned traces covering restore round trips and rollback) passes.
- exp-1: dance (#24) and thirst (#27) fixtures pass their exact-text and state tests; Secret with shared blocks matches the
  original over 120 seeds x 60 steps.
- Cost: on Secret, mean native step time fell from 39.3 us to 8.0 us (original world) once the per-step clone was removed.
  Indicative single release run, not a qualified figure.

## Not done / still open

- Exact-head CI for this branch has not been observed. Local gates only.
- Android and browser runs not performed; platform qualification remains a promotion gate. No emulator work attempted.
- Matched-profile memory was not measured. Optional optimisation beyond the three GEM-008 fixes is deferred.
- #15's diagnostic script is parked; no causal claim about the Wi-Fi failures.
- Not imported: #26 text files, #28 inventory files (Kai's #30), capacity profiles, any LO-004+ content.
- The hub fallback is a conservative bound (degree above candidate count), not a tuned threshold.
- Kai's adventure/creator layer still has to be rebased onto this Core and checked against the creator CLI.
