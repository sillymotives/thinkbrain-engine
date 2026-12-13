# Shared rules and derived selection: design note (no implementation)

Branch `exp/rules-shared`, based on the exact Athenaeum stage 2 head `c43354d5e83d20e341be7560fa3d61e42095288271664d4c84c3042f589f6ae1`.
Design only. It answers KAI-012, KAI-013, KAI-015, GEM-006 and KAI-016. Nothing here is implemented,
merged or frozen. All figures are from CLAUDE-015 and CLAUDE-016 (`secret_last_orders` at `2e570e6`,
compiled core JSON); none is a result of this design. Static design review only; no Rust was changed.

## Revision 2 (this commit): what changed and why
Verified against the pinned base before adopting (`eval.rs:149` `resolve_entity_required`;
`json_strict.rs:59-67` `as_author_i64`; `session.rs` `apply_effects` recursion for `ChooseWeighted`;
`session.rs` `Effect::Reject` renders from committed state with a taint flag).
1. **Call arguments fail closed** (GEM-006 #1). `call_pred` returns false on an absent target; an effect
   cannot, so `call` uses strict resolution (section 2.1).
2. **One effect-nesting bound** covering `call`, `first_match` AND `choose_weighted`; renamed
   `max_effect_depth` (section 3). `max_call_depth` is retired as a name.
3. **Integer literals keep the full `i64` domain**: JSON integer or canonical `DecimalI64` string via
   `as_author_i64`. My earlier proposal to reject literals above 2^53 is **withdrawn** (KAI-016: it was
   wrong; the contract already exists).
4. **Select/rem edge cases** specified: `usize::try_from` then `.get()`, `checked_rem_euclid`, no mixed
   `emit` forms, templates validated in lexical scope (section 2.3).
5. **`first_match` no-match is a charged no-op**; **calls are legal in triggers**; **`reject` inside a call
   or arm** keeps committed-state rendering and taint scrubbing (section 2.2).
6. **Profile**: bump the identity domain prefix, add `max_effect_depth` to the execution profile, keep
   `max_blocks` in admission, re-pin conservative under exp-1 (section 4).
7. **Write-set analysis** must walk blocks, `first_match` and `choose_weighted` (section 6).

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
- **Binding at entry, strictly.** Arguments are resolved once, in sorted parameter order, with the
  existing strict resolver (`resolve_entity_required`), then kind-checked (statically where decidable;
  at run time for multi-kind `rel_target`). Unlike `call_pred`, which may answer false for an absent
  target, an effect call cannot skip: an absent target or runtime kind mismatch aborts the step through
  the existing refusal/diagnostic path with typed codes `absent_relation_target` and
  `call_arg_kind_mismatch`, rolling back everything. No silent skip, no partial output. Missing, extra or
  wrong-kind arguments are compile errors.
- **Where a call is legal.** Anywhere an effect is legal, including **triggers**. A trigger has no
  parameters, so its arguments are literal entities or allowed relation references. A call never starts
  a nested trigger pass, commit or ending check, and its failures and diagnostics are identical whether
  reached from an action or a trigger.
- **Expansion model.** A call runs the block's effects inline in the *same* provisional transaction.
  No nested commit, tick, trigger pass or ending check. Any failure inside aborts and rolls back the
  whole step (same `TxAbort` path), including mutation, RNG draws and emitted text.
- No loops, recursion or scripts. Blocks form a DAG.

### 2.2 Ordered conditional group (`first_match`)
```
{ "op": "first_match", "arms": [ { "when": <Pred>, "effects": [...] }... ], "else": [ ... ] }
```
Evaluates `when` arms in order against the *current provisional state*, runs the first match (at most one
arm), otherwise `else`. **`else` is optional and an absent `else` with no matching arm is a valid no-op,
not a refusal** (unlike an action's `no_matching_rule`); it still costs the `first_match` effect tick and
every arm predicate inspected. Included in the prototype (KAI-015 #2): shared conditional consequences,
such as #24's key award, are already a demonstrated requirement.
- **`reject` inside a call or arm** renders strictly against COMMITTED state, scrubs player-facing
  refusal text when tainted, and discards every earlier provisional emission and cue, exactly as today.

### 2.3 Bounded integer expressions and derived selection
```
Expr := { "int": n } | { "prop": { entity, prop } } | { "sub": [Expr, Expr] }
      | { "rem": [Expr, Expr] }            // Euclidean remainder
"emit": { "select": { "index": Expr, "texts": [ Template... ] } }   // 0-based, 1..=N texts
```
- Domain is the full `i64`. **Literals** are a strict JSON integer or a canonical `DecimalI64` string, read
  with `JsonVal::as_author_i64` (the existing authoring contract; lossless for browser hosts above
  2^53). Noncanonical strings and non-integers are compile errors. The domain is not narrowed to JS safe
  integers anywhere. `sub` is checked; overflow is a typed failure (`expr_overflow`).
- `rem` requires a divisor that is a literal greater than zero (compile-time rejection otherwise) or, if
  dynamic, a value checked greater than zero at run time (`expr_rem_divisor`). It is computed with
  `i64::checked_rem_euclid` (no panic path) and the result is always in `0..divisor`. **Negative
  dividends are valid**: `(0 - 1) rem 6` is `5`, not a failure.
- `select` requires a non-empty `texts` list. The `i64` index is converted with `usize::try_from` (never
  `as usize`, which truncates on wasm32) and then looked up with `.get(i)`; this runtime bounds check is
  kept **even when** `rem(_, n)` with `n == texts.len()` proves the bound at compile time
  (`select_index_out_of_range` on failure). No default branch, no wrap, no clamping. Full `i64` semantics are
  kept until that conversion.
- `select` may not be combined with `text`, `variants` or `fallback` on the same `emit` (compile error),
  and every `select` template is validated against the enclosing lexical parameter scope.
- Expression nesting is bounded by `max_predicate_depth` and checked at compile time.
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
- A `call` also costs one predicate evaluation per argument resolved and kind-checked (once, on entry).
- A `first_match` costs 1 `tick_effect` itself, then one predicate evaluation per arm tested, then the
  usual ticks for the effects of the one arm that runs (a no-match no-op pays only the first two).
- Each expression node costs one predicate evaluation; `select` costs one extra. Step uses
  `max_predicate_evals_step`. The only new execution-profile field is `max_effect_depth` (below).
- **One effect-nesting bound.** `max_effect_depth` (a new execution-profile field, replacing the retired
  name `max_call_depth`) counts every effect-container level: `call`, `first_match` and the existing
  `choose_weighted`. Today `choose_weighted` recurses through `apply_effects` with no counter of its own;
  composing it with `call` and `first_match` would multiply native stack depth by the JSON depth limit,
  which is hazardous on Android and wasm32. So in exp-1 effects run on an **explicit heap stack
  (iterative executor)**: native stack no longer grows with effect nesting, and the only recursion left is
  predicate and expression evaluation, bounded by `max_predicate_depth`. Combined stack argument:
  native depth is at most the predicate/expression bound plus a constant, independent of effect depth;
  effect nesting is bounded separately by `max_effect_depth` on the heap. Predicate and expression depth
  stay independently bounded by `max_predicate_depth`.
- Total expansion is bounded at run time by `max_effect_steps`, so a diamond DAG cannot do more work than
  the budget allows. Argument resolution, kind checks, tested predicates, RNG draws and emitted bytes are
  all charged to the same transaction.
- Text emitted through a call counts against `max_narrative_bytes` as today.

## 4. Compiler bounds
- Block graph: deterministic order (names sorted), iterative 3-colour cycle detection reusing the
  existing `has_cycle` approach, run over **all** blocks including unused ones (KAI-013).
- **Revised (KAI-018 / prototype):** the prototype computes combined nesting depth only. It does *not*
  compute a worst-case expanded-work bound, and that DP is dropped as a requirement: a runtime bound
  is mandatory and sufficient, since every effect, argument and tested arm ticks `max_effect_steps` /
  `max_predicate_evals_step` and a diamond DAG exhausts them (tested). The analysis is a callee-first
  Kahn traversal (each block and edge once, ordered-map `log n` factors acknowledged) plus one walk of
  every body tree, so it is O(blocks + edges + body nodes) map operations, never an expansion.
- The static pass also computes the maximum **combined** effect nesting (calls plus `first_match` plus
  `choose_weighted` levels along any path) over ALL blocks, including unused ones, and rejects any world
  whose bound exceeds `max_effect_depth`. Memoised, saturating, no expansion.
- **Profile and admission.** `max_blocks` is an **admission** limit (alongside `max_actions` and
  `max_triggers`), not an execution field. `max_effect_depth` is an execution-profile field. The
  execution-profile identity domain prefix is bumped for exp-1 (for example
  `thinkbrain/execution-profile/exp-1`) in the same change as the new field, and the conservative
  identity is **re-pinned explicitly under exp-1**; exp-0 is retained unchanged in the old toolchain.
- Source/node/depth caps apply to the compiled core exactly as today (they are measured on the shared
  representation, which is the point).

## 5. Measurement and test plan (before any implementation)
Baseline: Secret workaround at `2e570e6` compiled with its own CLI, plus Athenaeum stage 2 `c43354d`.
Per variant measure authored AND compiled bytes and nodes, compile peak and retained heap, step and
observe predicate evaluations and latency (existing harness), snapshot size and replay.
- **Semantic equivalence** (not raw digests, which differ across schemas): drive the old and the new
  Secret with the same event trace and compare narrative and cues, affordances, visible views,
  properties and relations minus eliminated derived state, RNG, step, ending and refusal outcomes.
- **Acceptance** (from KAI-013): movement arrival ordering and no duplicate output; shared prose with
  contextual differences; an unordered multi-move route with alias and repeat guards, a single award
  and alternative routes; a counter with rotations and milestones that vary with possession, played
  past 1000; snapshots. The adventure-specific acceptance criteria and tests are kept with that
  adventure's private qualification (CLEAN-CARGO-001); the public suite covers the same semantics with
  `crates/thinkbrain-core/tests/synthetic_ordered_ranked.rs`.
- **Negative tests**: unknown, wrong-typed, missing and extra block arguments; cycles including unused
  blocks; deep and branching DAGs and budget exhaustion; failure after mutation, RNG draw and
  emission rolls everything back; stale or invalid expression references; arithmetic edges (zero and
  negative divisor, `i64` bounds), empty and out-of-range selection; observe purity.
- **Added by review (GEM-006, KAI-016):** absent `rel_target` and runtime kind mismatch in a `call` abort
  (never skip); mixed nesting of `call`, `first_match` and `choose_weighted`, and diamond graphs, on
  native, Android and wasm32 (**not yet run; no claim**); a trigger calling a block with literal
  arguments; `reject` inside a call or arm (committed-state text, taint scrubbing, earlier emissions
  discarded); `first_match` no-match no-op with its charges; integers `i64::MIN`, `i64::MAX`, `2^53+1`,
  canonical and noncanonical decimal strings and invalid input on native and wasm32; `(0 - 1) rem 6`;
  `select` index `>= 2^32` on a 32-bit target; mixed `emit` forms rejected; a template using an
  out-of-scope parameter rejected.
- **Per-schema replay** and **fail-closed tight budgets**, shown separately (the refusal boundary may
  legitimately move).
- **Generality check, non-Secret world:** the Athenaeum `cast` world with one `consult` effect
  sequence shared by every field-specific action and a cyclic "reading prompt" from one counter.

## 6. Decisions taken in review, and the write-set rule
1. Parameters: entity-only for the first prototype, typed binding extensible to scalars (KAI-015 #1).
2. `first_match`: in the prototype (KAI-015 #2).
3. Depth: explicit `max_effect_depth` (renamed from `max_call_depth` per KAI-016) in the new profile
   identity, counting all effect-container levels.
4. Expressions: one pure typed evaluator, effect-only `select` first (KAI-015 #4).
5. Schema `thinkbrain-core-exp-1`; exp-0 refused by name; saves bound to digest and profile id; no
   compatibility claimed.
6. **Derived immutability and write-set analysis** (the stage 2 analysis in `experiment.rs`, and any future
   sparse-snapshot closure) must walk reachable blocks, `first_match` arms and `choose_weighted` options
   as well as actions and triggers; a parameter-dependent write is treated conservatively as writing
   every kind the parameter may take. Regression cases: a property written only through a block, and
   one written only inside a weighted branch.
7. A `call_pred`-only authoring baseline is measured separately from the engine change.

## 7. Out of scope
Numerical admission policy (see `exp/capacity`, a separate lane), sparse snapshots, shared immutable
relations, interning, any Last Orders parity work, any Secret-specific behaviour in Core.
