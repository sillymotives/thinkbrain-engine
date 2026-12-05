# What a general typed response table would need (note for review; not a design, not in exp-1)

Answers KAI-016's request after reading LO-003, PR #28 head `a5911bdb2b5963f98e816e83e2b49c66611d874c8e761722a0107551f94fc6d1`
(production `5c4eec8021ef48ac87d4211b8cc194e8faba820a`). **Static reading only: no Python or Rust was
executed.** The catalogue holds keys, not prose, so I have **not measured payload size**; every size
statement below about prose is therefore open.

## Shape of the data (computed from `interaction-catalogue.json`, 654 static and 149 ranked rows)
- Static rows are `(room, verb, item?, target) -> text`: 8 verbs, 11 items, 35 targets, 5 rooms, 546
  distinct `(verb, item, target)` signatures, 69 of which occur in more than one room (the source falls
  back "exact room key, then room-independent key").
- Ranked rows are 149 across 44 cells (median 3 rows per cell, maximum 14). A row needs a set of at most
  4 named state flags, drawn from only **18 distinct flags** (47 of the rows use `beasts_asleep`). Selection:
  all required flags true, largest required set wins, original declaration order breaks ties; 35 cells
  have potential equal-rank groups (reachability not established).
- Verbs, items and targets are **closed vocabularies**. Spelling normalisation (45 item spellings to 13
  terms, 118 target spellings to 38, 16 verbs to 8) belongs in the grammar layer outside Core (M3b);
  Core sees canonical typed bindings.

## What the table lane needs (and what it does not)
1. **Typed key columns.** Each column is a declared type (a kind or a closed enum), and a key is checked at
   compile time. Duplicate keys are a compile error (the catalogue found none).
2. **An optional wildcard projection list per table**, e.g. `[(room, verb, item, target), (verb, item,
   target)]`: look up each projection in order until a row is found. This reproduces the room-then-global
   fallback without a ladder.
3. **Payload = a template or a block call.** A static row is plain text; a ranked cell is a payload that
   calls a block. No new selection primitive is required for ranked rows if shared blocks exist.
4. **Ranked selection reuses `first_match` plus named predicates.** The authoring compiler sorts each cell's
   arms by descending required-set size, stably by declaration order (a documented, deterministic
   compile-time step), and each arm's guard is an `and` of at most 4 named predicates over the 18 flags.
   Worst case per lookup is the largest cell (14 arms, up to 4 predicates each, about 70 evaluations),
   far below the step budget. So the answer to "does the shared-rule proposal already handle ranked
   matching compactly?" is **yes for the ranking, no for the keyed dispatch**: choosing which of the 44
   cells applies from a 654-row key space is what a `first_match` ladder would repeat.
5. **Immutable, indexable world data.** The table is world data that never changes in a session, so it is
   not per-session state, is not cloned per transaction, and is indexed once in the compiled world (see
   Decision 5 in CLAUDE-013: indexes belong in `CompiledWorld`, not in each session). Lookup cost is
   charged per inspected row under the same transaction accounting; the index must not skip charges that
   the visibility rules require, and the lookup happens only after the target is in scope, so a table can
   never reveal a hidden entity.
6. **Not needed:** a title-specific primitive, a global priority policy, parser changes in Core, or new
   state. Counters, distinct-set membership and per-key rotation (`_record_optional`) are a separate
   requirement (bounded sets/history); I make no claim that this table design covers them.

## Why this is general, and the non-Secret check
A response table keyed by a typed `(entity, entity)` pair with ranked state variants is exactly the
Athenaeum's shape: immutable knowledge rows keyed by stable ids, answered under a bounded and metered
lookup. The Athenaeum `cast`/`scoped` worlds are the generality world: a table of N concept responses
(N up to the 12,000 measured on `exp/capacity`), with a handful of state-ranked variants, measured for
compiled bytes, step and observe work, and snapshot size against the same worlds written as one action per
row. That comparison is the evidence to collect before any syntax is proposed.

## Open (nothing decided)
Whether row payload text lives in the core world or in a sidecar text artefact (the cap applies to the
compiled core, and prose is likely the largest part of 654 rows; unmeasured); how a table interacts with
the 128-route and per-kind caps; whether projection lists need more than a drop-column rule.
