# KAI-027: response-table representation, design and measurement

Status: measurement only. No Core change, no new primitive, no format freeze. Branch `measure/response-tables` (off #36 head `18297b44`). #35 and #36 are untouched.

## 1. Independent verification
`tools/last-orders/verify_effective_tables.py` imports production `game.interactions` at `5c4eec80` read-only (it executes production code), takes the effective merged `STATIC_INTERACTIONS` and the three `*_STATE_INTERACTIONS` dicts, and checks the payload against them.
Result: 654 static + 149 ranked rows match in key, insertion order and prose. Kai's `verify_interaction_payload.py` also passes.
Corpus: 803 rows, 46 (room,target) pairs, 11 items, 18 flags, 680 cells, 1,657 lines (1,644 unique). Prose is 88,411 of 118,686 bytes (74%). No overrides and no room-None (global) static keys exist in the effective tables.

## 2. Method
`gen_variants.py` expresses the corpus as `thinkbrain-core-exp-1` worlds using only existing primitives (`first_match`, `emit`, `not`+`entity_neq`, `prop_eq`, `rel_has`). `gen_queries.py` builds 1,287 queries whose expected output comes from calling the pinned production lookup functions: all 803 keys, plus per ranked cell the empty, union, minus-one and pairwise flag sets, plus 127 fallback sweeps. `response_probe` (example, not Core) compiles each world, restores a snapshot with the player in the right room and flags set, steps, and compares narrative to the oracle. It also asserts props, rels and RNG are unchanged after each step. Budgets are found by bisection on `max_predicate_evals_step` and `max_effect_steps`.
Ranked rows are ordered by required-set size descending with source order as the tie-break, placed before static rows. Response actions are `discover_when: false` (see 5).

## 3. Results
| variant | bytes | JSON nodes | admits conservative? | min evals/step | min effect steps | oracle match |
|---|---|---|---|---|---|---|
| v1 flat ladder per verb | 283,061 | 17,739 | no, bytes (cap 262,144) | 806 | 6 | 1287/1287 (workshop admission) |
| v2 verb > room > target > item > leaf | 335,899 | 22,683 | no, bytes and nodes (cap 20,000) | 51 | 9 | 1287/1287 (workshop admission) |
| v3 lean tree (room level dropped, single-row cells collapsed) | 251,591 | 14,987 | yes (10.5 KB headroom) | 109 | 7 | 1287/1287 (conservative) |
| table lower bound, flat rows (hypothetical) | 134,402 | 7,533 | would | n/a | n/a | not built |
| table lower bound, cells grouped (hypothetical) | 114,378 | 5,411 | would | n/a | n/a | not built |

Conservative execution limits are 2,000 evals and 256 effect steps. All three variants fit them. Flat evals grow linearly with rows per verb (806 now); trees are bounded by structure. Compile time 8-11 ms, step p50 7-8 us, p95 about 12 us, compile RSS about 5.5 MB.
The room level in v2 is redundant: `allow_when` already restricts the target to the player's room.

## 4. The binding constraint is admission size, not execution
The responses are only part of the world. `fixtures/second_pint/secret.json` core is already 134,235 bytes / 8,930 nodes.
- v3 lean + existing core: about 385,800 bytes, 23,900 nodes (upper bound, ignores shared kinds). Over both conservative caps.
- Grouped-table lower bound + existing core: about 248,600 bytes, 14,300 nodes. Fits, with about 13.5 KB (5%) headroom, before any table-lookup machinery and before further content.
- Prose alone is about 92 KB escaped; no representation goes below that. A table can remove at most the non-prose 26%.

## 5. Semantics checks
- Precedence: ranked specificity then source ordinal, ranked before static, fallback last: 1,287/1,287 against production lookup functions, including 28 cell-union, 119 minus-one and 186 pair queries.
- Visibility: all 803 keys queried from the wrong room are refused (`action_unavailable`) with state unchanged. The response layer reuses `allow_when`; nothing bypasses it.
- Transaction: responses are read-only. Props, rels and RNG are unchanged after every committed step. A taint scrub path is not exercised, because no response mutates.
- Observation: with `discover_when: false`, `observe()` lists 0 affordances for the response actions. Without that, 8 verbs times the targets exceed `max_affordances_total` (64) and observe fails with BudgetExceeded for all three variants.
- Local before global: the corpus has zero global rows, so this is synthetic (`gen_global_test.py`: a per-verb `g_<verb>` block called from each cell's else). 2 queries pass (one shadowed by a local row, one pure fallback). Coverage is thin because the corpus is dense by target name.
- Not tested: parser/alias resolution to hidden actions (observation-only resolution is the adventure lane), browser and Android behaviour, tie groups beyond what the oracle sweep hits.

## 6. Recommendation
1. Do not add a Core primitive from this evidence. Existing primitives express the full corpus with exact precedence, within conservative execution budgets and with full transaction/visibility safety.
2. The real decision is admission policy. Either Last Orders ships under the workshop admission tier (v3 lean as the representation, zero Core work), or the conservative cap must hold, in which case v3 cannot fit and a table lowering is the only candidate.
3. If a table primitive is later pursued, it needs its own design. Constraints from this data: key = (verb, item, target) with exact required-set flags, ordered rows with the same stable specificity sort, single read-only emit, bounded by a metered row-scan count, and the same allow_when gate. Even then the gain is about 137 KB on the lean tree and leaves only about 5% headroom; it should not be built without a decision on whether the 256 KiB cap is intended to hold for shipped titles.
4. Decision requested: which admission tier Last Orders targets.

Reproduce: `python3 tools/last-orders/response_tables/gen_variants.py <repo> <out>`, `gen_queries.py <production-checkout> <out>/rows.json <out>/queries.json`, `cargo run --release -p thinkbrain-core --example response_probe <world> <queries> conservative|workshop`, `bisect_budget.sh`.
