# Shared rules and derived selection: design note (no implementation)

Branch `exp/rules-shared`, based on the exact Athenaeum stage 2 head `c43354d`. Design only. It answers
KAI-012 and KAI-013. Nothing here is implemented, merged or frozen. All figures are from CLAUDE-015 and
CLAUDE-016 (`secret_last_orders` at `2e570e6`, compiled core JSON); none is a result of this design.

## 1. Evidence this design rests on

- Secret's compiled core is 183,582 bytes; `actions` is 131,924 (72%). The `move` action alone is
  51,670 bytes and holds the same arrival-description `emit` (882 B) 24 times, plus 24 copies each of
  the cave and forest location guards and the raider block. The 24 copies are byte-identical, so
  **sharing them needs no parameters**; parameters are for generality, not for this case.
- An estimate, not a result: sharing identical subtrees of 120 B or more would remove about 50.8 KB
  (39% of `actions`). A call is about 50 B, so the net is smaller. It must be measured.
- Both artefacts are capped (KAI-013), so authoring-side expansion cannot fix this. Reuse must exist in
  the compiled core.
- Some repeated *guards* may already be expressible with the existing named `call_pred`
  (`PredExpr::CallPred`, `predicates`, 3-colour cycle check). That is an authoring change, not engine
  work, and must be separated from the engine gain when measuring.
- Today `Effect` has no conditional effect, `ActionRule { when, effects }` is the only branching, and
  every effect costs one `tick_effect` against `max_effect_steps`.

## 2. Proposed core additions (schema `thinkbrain-core-exp-1`)

### 2.1 Named effect blocks
```
"blocks": { "<id>": { "params": { "<name>": "<Kind>" }, "effects": [ <Effect>... ] } }
{ "op": "call", "block": "<id>", "args": { "<name>": <EntityRefExpr> } }
```
- Parameters are typed entity parameters, exactly like `predicates`. Scalar parameters are deferred
  (section 6, question 1); the measured duplicates do not need them.
- **Lexical scope.** A block body sees only its own parameters and literal entities. It cannot read
  the caller's bindings.
- **Binding at entry.** Each argument is resolved once against the caller's bindings, kind-checked
  (statically where decidable; at run time for multi-kind `rel_target`, as `call_pred` does), then the
  callee runs with only those bindings. Missing, extra or wrong-kind arguments are compile errors.
- **Expansion model.** A call runs the block's effects inline in the *same* provisional transaction.
  No nested commit, tick, trigger pass or ending check. Any failure inside aborts and rolls back the
  whole step (same `TxAbort` path), including mutation, RNG draws and emitted text.
- No loops, recursion or scripts. Blocks form a DAG.

### 2.2 Ordered conditional group (only if sharing plain lists proves insufficient)
```
{ "op": "first_match", "arms": [ { "when": <Pred>, "effects": [...] }... ], "else": [ ... ] }
```
Evaluates `when` arms in order against the *current provisional state*, runs the first match, otherwise
`else` (optional). Needed for #24's conditional key award shared across victory paths. Included in the
design, to be prototyped only if the baseline measurement shows a plain list cannot express #24.

### 2.3 Bounded integer expressions and derived selection
```
Expr := { "int": n } | { "prop": { entity, prop } } | { "sub": [Expr, Expr] }
      | { "rem": [Expr, Expr] }            // Euclidean remainder
"emit": { "select": { "index": Expr, "texts": [ Template... ] } }   // 0-based, 1..=N texts
```
- Domain is the existing `i64`. `sub` is checked; overflow is a typed failure (`expr_overflow`).
- `rem` requires a divisor that is a literal greater than zero (compile-time rejection otherwise) or,
  if dynamic, a value checked greater than zero at run time (typed failure `expr_divisor`). Result is
  always in `0..divisor`.
- `select` requires a non-empty `texts` list. If `index` is `rem(_, n)` with `n == texts.len()` the
  bound is proved at compile time; otherwise the index is range-checked at run time
  (`select_out_of_range`). No default branch, no wrap, no clamping.
- Missing or non-integer property reads are compile errors when the property is statically known and a
  typed run-time failure otherwise. Failures abort and roll back the step; nothing is observed
  partially.
- Evaluated against the provisional state at the moment of the effect, so after
  `adjust attempt_count +1`, the first opening is `(attempt_count - 1) rem 6`, the thought is
  `(attempt_count - 1) rem 7`: one authoritative counter, no phase fields, no sentinels, no save
  congruence hazard (the rotation is a pure function of the counter).
- `div`, `mul`, `min`, `max` are deliberately **not** proposed (KAI-013).
- v1 expressions appear only inside effects (`emit.select`), so observation purity is unchanged.

## 3. Metering (no free work through indirection)
- A `call` costs 1 `tick_effect`, then every expanded leaf effect costs its usual tick.
- Each `first_match` arm tested costs one predicate evaluation (same counter as other conditions).
- Each expression node costs one predicate evaluation; `select` costs one extra. Step uses
  `max_predicate_evals_step`; there is no new budget field, so profile identities need no new field
  beyond the schema bump (section 6, question 3).
- Call depth is bounded by reusing `max_predicate_depth`. Total expansion is bounded at run time by
  `max_effect_steps`, so a diamond DAG cannot do more work than the budget allows.
- Text emitted through a call counts against `max_narrative_bytes` as today.

## 4. Compiler bounds
- Block graph: deterministic order (names sorted), iterative 3-colour cycle detection reusing the
  existing `has_cycle` approach, run over **all** blocks including unused ones (KAI-013).
- Worst-case expansion per block is computed by dynamic programming over the DAG with saturating
  arithmetic (sum along a sequence, max across `first_match` arms), O(blocks + calls), never by
  materialising copies. It is used to reject excessive depth and to keep the compiler linear; it is
  not a new admission cap on rule size (run-time ticks still enforce `max_effect_steps`).
- New admission count: `max_blocks` (suggested equal to `max_actions`) so a hostile world cannot
  hide a huge graph.
- Source/node/depth caps apply to the compiled core exactly as today (they are measured on the shared
  representation, which is the point).

## 5. Measurement and test plan (before any implementation)
Baseline: Secret workaround at `2e570e6` compiled with its own CLI, plus Athenaeum stage 2 `c43354d`.
Per variant measure authored AND compiled bytes and nodes, compile peak and retained heap, step and
observe predicate evaluations and latency (existing harness), snapshot size and replay.
- **Semantic equivalence** (not raw digests, which differ across schemas): drive the old and the new
  Secret with the same event trace and compare narrative and cues, affordances, visible views,
  properties and relations minus eliminated derived state, RNG, step, ending and refusal outcomes.
- **Acceptance** (from KAI-013): movement arrival ordering and no duplicate output; shared bartender
  prose with contextual differences for drink and chai; #24 six dance orders, alias and repeat guards,
  one key, no coin/drink/sword cost, surrender and later replies, snapshots; #27 both rotations,
  attempt numbers and milestones 5/10/20/50/100/250/500/1000, item once at 20, play past 1000, no
  saved phase. Tested against the real production source, not only the workaround.
- **Negative tests**: unknown, wrong-typed, missing and extra block arguments; cycles including unused
  blocks; deep and branching DAGs and budget exhaustion; failure after mutation, RNG draw and
  emission rolls everything back; stale or invalid expression references; arithmetic edges (zero and
  negative divisor, `i64` bounds), empty and out-of-range selection; observe purity.
- **Per-schema replay** and **fail-closed tight budgets**, shown separately (the refusal boundary may
  legitimately move).
- **Generality check, non-Secret world:** the Athenaeum `cast` world with one `consult` effect
  sequence shared by every field-specific action and a cyclic "reading prompt" from one counter.

## 6. Open questions for review
1. Scalar (int/enum/text) block parameters in v1, or entity-only until evidence demands them?
2. `first_match` in v1, or only after #24 is shown to need it?
3. Reuse `max_predicate_depth` for call depth (no profile field), or add `max_call_depth` (changes the
   identity of every profile in the new schema)?
4. Should integer expressions also be legal in predicates (comparisons), or stay effect-only?
5. Schema name `thinkbrain-core-exp-1` and whether old `exp-0` worlds are simply refused.

## 7. Out of scope
Numerical admission policy (see `exp/capacity`, a separate lane), sparse snapshots, shared immutable
relations, interning, any Last Orders parity work, any Secret-specific behaviour in Core.
