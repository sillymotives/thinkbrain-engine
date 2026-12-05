# Shared-rules prototype: results (exp-1, isolated experiment)

Branch `exp/rules-shared-proto`, based on `exp/rules-shared` `cf8b4032` (Revision 2 design).
Authorised by KAI-017 as an isolated experiment. **No production port, merge, release or format
freeze.** Evidence harness only; nothing here is a qualified limit.

## What is built
* Named effect blocks with entity-typed parameters; `call`, `first_match`, bounded integer `Expr`
  (`int`, `prop`, `sub`, `rem`) and `emit.select`.
* Iterative effect executor on an explicit heap stack (`call` / `first_match` / `choose_weighted`
  are frames; `call` owns a fresh lexical scope, the others inherit). Replaces the recursion.
* Schema `thinkbrain-core-exp-1`; `max_effect_depth` (execution-profile field, exp-1 identity
  prefix `thinkbrain/execution-profile/exp-1`); `max_blocks` (admission only, no identity effect).
* Static analysis: cycle detection over **all** blocks incl. unused; combined nesting depth for every
  block body and every action-rule and trigger root, computed once per block (DAG not expanded;
  each body tree is still walked). Runtime frame depth is also checked.
* Write-set analysis (`experimental_writable_slots`) walks blocks, `first_match` arms and
  weighted options (the regression Kai named).

## Deviation to decide (flagged)
The prototype compiler accepts **both** exp-0 and exp-1 (exp-1-only constructs are refused in an
exp-0 world), so the pinned exp-0 equivalence evidence stays runnable. KAI-017 / Revision 2 say
exp-0 is refused by name on the new compiler. That is a one-line change at the schema check, left
open for Kai. exp-0 worlds keep the exp-0 identity and byte-identical digests.

## KAI-017 acceptance conditions -> tests (`tests/shared_rules.rs`, 18 tests)
1. Depth: `depth_bound_is_static_and_covers_roots_and_unused_blocks`,
   `nested_first_match_and_weighted_count_toward_depth`, `max_blocks_is_an_admission_limit`.
2. Lexical isolation: `shadowing_callee_param_does_not_leak_to_caller` (caller still sees E1),
   `first_match_and_choose_weighted_inherit_the_lexical_frame`,
   `reject_in_call_uses_callee_bindings_against_committed_state_and_unwinds` (frame entry does not
   taint; a prior mutation does, scrubbing the player text; snapshot byte-identical after).
3. Costs/errors: `select_arithmetic_edges` (negative rem, `MIN rem 1`, `MIN - 1`, index -1, 2^32,
   2^53+1 canonical string), `literal_and_shape_rejections`,
   `tight_budget_never_reports_a_later_error_before_an_earlier_charge`,
   `effect_step_budget_counts_call_and_first_match_as_one_each`.
4. `first_match_rules`, `first_match_tests_arms_against_provisional_state`.
5. `trigger_called_block_failing_after_mutations_rolls_everything_back` (mutation, RNG draw and
   emission all rolled back; snapshot byte-identical). No claim that firing alone sets taint.
Also: `exp0_worlds_reject_exp1_constructs`, `exp1_identity_differs_from_exp0`, cycles and diamond.

**Not run:** native-vs-wasm32 agreement. All arithmetic is checked `i64` with `usize::try_from`
for indexing, so the 2^32 case is tested natively, but wasm32/Android execution did not happen.

## Secret measurement (same capacity-class limits for both; Linux x86-64, single machine)
Transformer: `docs/rules-shared/proto/dedupe.py` (evidence only). It replaces every
parameter-free effect element that is >= 200 B and repeated >= 2 times by a `call` to a
zero-parameter block: 14 blocks.

| | exp-0 original | exp-1 shared | change |
|---|---|---|---|
| author bytes (compact) | 183,582 | 151,856 | -17.3% |
| JSON values | 20,592 | 17,980 | -12.7% |
| compile time | ~5.2 ms | ~4.5 ms | within noise of load |
| mean step | 38.5 us | 24.9 us | not claimed as a speedup |
| mean observe | 27.4 us | 27.0 us | same |
| max snapshot | 8,151 B | 8,151 B | identical |
| peak RSS (bench process) | 13.5 MB | 13.5 MB | same |

The earlier ~39% estimate does not hold for this first, element-level transformer: **17.3%**.
The remaining duplication is mostly guard rules (`when` predicates) and per-room variants, which
need either `call_pred` sharing (the separate baseline) or parameterised blocks; that baseline is
**not measured here**.

**Differential equivalence (semantic projection = observations, events, step outcomes with
diagnostics, props/rels debug dump, snapshots and restore round-trips; world digest and
execution-profile id excluded):**
* Secret: 400 seeds x 60 steps = 2,967 committed steps over every action and exit: 400/400 identical.
  Plus 40 seeds x 300 steps: 40/40 identical.
* `errant_record` and `the_relay_tape` (non-Secret, 1 block each): 60/60 identical each. On these
  small worlds sharing made the author file **larger** (+1.3%, +0.6%): a single block costs more
  than it saves. Sharing is a large-world tool.

## Gates
fmt clean; clippy `-D warnings` clean (default and `athenaeum-instrument`); 99 tests pass in the
workspace (18 new), 82 with `athenaeum-instrument`; the 28 pinned exp-0 trace hashes unchanged.
Not done: capacity profile is not on this branch (it lives on `exp/capacity`); the harness sets
the same limits explicitly in `examples/rules_trace.rs` / `rules_bench.rs`.

## KAI-018 / GEM-009 follow-ups (second commit)
Done:
* **Compiler graph scaling:** the repeated `retain` pass is replaced by a callee-first Kahn
  traversal with an explicit incomplete-traversal error. Tests: a 3,000-block caller-first chain
  (rejected fast at the default bound; compiles and runs 3,000 frames deep on the heap stack when
  the bound is raised) and a 20-layer dense diamond (2^20 leaf visits: compiles without expansion,
  then exhausts the effect budget with a byte-identical rollback). The worst-case expanded-work DP is
  **dropped as a requirement** (DESIGN section 4): runtime ticks are mandatory and sufficient.
* **Schema/profile gate:** an exp-0 world with explicit `max_effect_depth` is refused
  (`UnsupportedSchemaVersion`); exp-0 keeps the exp-0 identity. The exp-1 conservative identity is
  pinned (`afef11d8...6c36`), computed independently with Python `hashlib`. Dual acceptance stays
  a prototype-only oracle convenience, not a compatibility commitment.
* **Tests:** exact mixed nesting (first_match + choose_weighted + call, rule and trigger roots, at
  the limit and limit+1, JSON-depth headroom so the effect diagnostic is what fires, exact
  `LimitExceeded@path`); exact charge accounting (select + each expression node, per call argument,
  per tested arm) via minimum-budget search; runtime kind mismatch with sorted multi-argument
  order; two-operand failure order; `MIN rem 6`, exact `2^53+1` remainder; unselected select
  templates neither charged nor evaluated; no-match `first_match` then an untainted reject; trigger
  argument resolving the post-action relation; scrubbed trigger failure asserting the diagnostic;
  feature-gated write-set regressions (block only, first_match arm/else only, weighted only, block
  nested in a branch).
* **Codes:** runtime effect-depth guard is now `BudgetExceeded`; expression depth at compile time is
  `LimitExceeded`; DESIGN diagnostic names synced to the code.
* **wasm32:** `thinkbrain-core` tests built for `wasm32-wasip1` and run under Node 22's WASI
  (32-bit `usize`; not a browser, not Android). shared_rules 28/28, baseline_equivalence (28 pinned
  hashes), execution_profile, m1a, m1b, negative_and_invariants, scenarios_qualification and lib all
  pass. **`predicate_dependencies` aborts (`unreachable`) on wasm32 and does so identically at the
  pre-prototype base `cf8b4032`**, so it is a pre-existing wasm32 issue, not caused by this PR, and
  is not investigated here.

Not done (said plainly):
* Authored exp-1 fixtures for #24 and #27 against the production oracle: that oracle is not
  available in this workspace. dedupe.py remains the only evidence, and is scoped as such.
* The call_pred-only baseline and consistent authored-vs-lowered size/node/memory comparison.
* Android execution; browser (JS) execution.
* GEM-008 baseline findings (ActionDef clone per step, hub-node billing, multi-kind bound
  ordering, PR #15 integration): separate from this PR and untouched.
Gates: fmt, clippy -D warnings (default and instrument features), 109 workspace tests / 96 with
`athenaeum-instrument` pass natively.

## KAI-019 acceptance fixtures (exp-1)

Two narrowly scoped fixtures built from the pinned production reference bundles (production repo
`sillymotives/The-Secret-That-Wasn-t` @ `5c4eec80`). Core was not widened: both use only the existing
exp-1 surface (`call`, `first_match`, `emit.select`, `Expr`).

| Fixture | Source | Authored bytes | Nodes | Tests |
|---|---|---|---|---|
| `fixtures/rules_shared/dance.json` (LO #24, keyless dance-duel route) | `gen_dance.py` | 15,640 | 1,779 | 13 |
| `fixtures/rules_shared/thirst.json` (LO #27, wrong-place drink obsession) | `gen_thirst.py` | 7,979 | 823 | 4 |

Tests: `crates/thinkbrain-core/tests/oracle_fixtures.rs` (17). Generators and outputs are both committed.

- **LO #24**: one shared block `dance_victory` (call from the all-three-seen path) awards the key via
  `first_match` on `or(has_key, key_given)`; the sword route closes the duel. All six dance orders, exact
  victory and partial-score prose, repeats and rematch, challenge away from the tavern, completed duel not
  repeatable, key already owned, and a stale-open-duel guard (snapshot edit) are checked against expected text and state.
- **LO #27**: a single `attempts` counter (int 0..100000). `emit.select` index `rem[sub[attempts,1], 6]` picks the
  opening and `rem 7` the thought; milestones are `prop_eq` arms in one `first_match`. Every attempt 1..1002 in
  four non-tavern rooms is checked against the production strings, with 42 phase combinations; milestones
  50/100 are checked with and without the drink (possession dropped by snapshot edit).

### Not representable / not mirrored (reported, not worked around)
- Parser aliases and `dance with bartender` (host/parser concern, not world data).
- The door/key-use route, notable-event ledger and readiness side effects, tags, and profile/ledger integration.
- Commerce, sword and fight prose is marked NON-ORACLE: it exists so the routes close correctly, not as production text.
- Art-line whitespace is taken from the doc copy of the bundle.
- No required production helper data was found missing for these two routes.
- The bundles are static, source-derived expectations, not executed traces. This is **not** a claim of complete
  Python parity.

### `call_pred`-only baseline (Secret, `fixtures/rules_shared/callpred_baseline.py`)
Authoring-only transform: identical parameter-free subtrees of at least 60 bytes occurring at least twice become zero-parameter
predicates plus `call_pred`. Same byte (compact JSON) and node (every JSON value) definitions throughout. 120 seeds x 60 steps, projection identical to the original for both rewritten variants.

| Variant | Bytes | vs original | JSON nodes | mean step us | compile us |
|---|---|---|---|---|---|
| original | 183,582 | - | 20,592 | 39.3 | 6,920 |
| call_pred only | 179,169 | -2.4% | 19,945 | 36.7 | 5,011 |
| blocks only (exp-1) | 151,856 | -17.3% | 17,980 | 24.6 | 4,434 |
| call_pred + blocks | 147,443 | -19.7% | 17,333 | 20.3 | 4,213 |

Snapshot size is the same in every variant (max 8,151 bytes). Timings are single-run native release numbers on
one machine, indicative only. Matched-profile memory was not measured here.

### Platforms
Native and wasm32-wasip1 (Node 22 WASI runner, one test thread) both pass `oracle_fixtures`. Android and browser were not run
and are not claimed. The WASI `predicate_dependencies` failure, also present at base `cf8b4032`, is not an engine abort: the test
spawns a 256 KiB-stack thread, and wasip1 has no thread support (`Os 58 Unsupported`). It needs a `cfg` gate or a
non-thread variant; this was not changed in PR #29.
