# Response-table lowering: measured on Secret's bartender

**Status:** measurement only. No preset, no public authoring shape, and no Core change.

**Inputs:**
- Secret at `sillymotives/The-Secret-That-Wasn-t@5c4eec8021ef48ac87d4211b8cc194e8faba820a`, the commit Kai's Last Orders notes pin;
- `game/bartender_dialogue.py` and its call sites in `transactional_characters.py` and `transactional_interactions.py`;
- the ThinkBrain CLI built from `main` at `d2845bd`.

**Tool:** `tools/response_table/bartender_measure.py`. It lowers the bartender's two dialogue surfaces into raw Core in four candidate shapes and compiles each with the real Core. It then replays random flag states with repeated commands through `thinkbrain run`, checking every response against Python's own functions.

## The surfaces

| Surface | Python mechanism | Evaluation mode |
| --- | --- | --- |
| **Talk**, 50 rules × 2 lines | The largest `required` flag set wins (2 or 3 flags); the first declared wins ties | **Ranked** |
| Talk modifier, 15 states × 2 lines | The first state in `MODIFIER_ORDER` that is set and *not consumed by the selected rule* | **Ordered**, dependent on the rule's selection |
| **Lick**, 30 pools × 2 entries | 10 ordered combinations, then a 19-flag priority list, then `normal` | **Ordered** (two tables) |
| Rotation | `bartender_talk_counts[rule.key]` and `flavour_counts["bartender_lick|key"]`, read only as `index % len(pool)` | Per-key counter |

## Results

**Ranked is ordered after a stable sort.** Sorting the 50 rules by descending required-set size, keeping declaration order on ties, and taking the first match equals `match_dialogue_rule` on **all 32,768 subsets** of the 15 talk flags. The two modes keep distinct authoring meanings but can share one lowered representation, with the sort done at build time. This rests on Python's tie rule (strict `>`, so the earliest wins), which the check confirms.

**Unbounded counters need only bounded phase state here.** The counters are read only modulo the pool length, and every bartender pool has two entries, so one phase bit per key reproduces the output exactly. The talk counter has one reader, at `transactional_characters.py:219`. That is 50 talk keys plus 30 lick keys, 80 bits in all. Two practical limits apply:
- Core caps a kind at 32 properties, so the bits must spread across three counter entities;
- Core has no wrapping integers, so longer pools need one arm per phase.

**Lowering shape dominates cost.** All four shapes match Python on **720 of 720** commands, over 120 random flag states × 6 talk or lick commands each.

| Shape | Talk action | Lick action | World* | Nodes | Conservative S |
| --- | --- | --- | --- | --- | --- |
| inline: modifier chain repeated per rule (what hand-authoring yields) | 313,397 B | 22,879 B | 346,348 B | 21,696 | **refused** (over 262,144 B) |
| shared: one block per distinct consumed set | 69,003 B + 263,396 B of blocks | 22,879 B | 365,405 B | 23,600 | **refused**: all 50 rules have distinct sets, so nothing is shared |
| scratch: the rule marks consumed flags; one shared chain follows | 95,633 B | 22,879 B | 129,368 B | 8,902 | valid |
| **tight**: scratch, plus one phase branch per rule and a `matched` bit | **68,696 B** | 22,879 B | **102,543 B** | 6,533 | valid |

\* The world column includes the measurement harness: 19 hidden flag toggles and 97 phase or scratch bits.

For scale, the prose is about 18 KB: talk lines 7,951 B, modifiers 1,960 B, lick 8,220 B. Even the tight shape spends roughly 4–5 bytes of Core structure per byte of prose. **One character's two dialogue surfaces cost about 35% of S** (91.6 KB of actions).

## What this means for a shared lowering

1. **A response-table helper is worth having for its lowering, not its syntax.** Authored by hand, the modifier interaction produces the 313 KB shape. A helper can always emit the tight shape: the dependent-modifier pattern compiled to "mark consumed, one shared chain, clear". That is a 4.5× difference on the same behaviour.
2. **Ordered and ranked: one representation, two declared modes.** Ranked is sorted at build time and verified equivalent. The modes should stay distinct in the authoring shape, as Duncan asked, because their meanings differ when authors reorder rules.
3. **Rotating pools belong in a separate helper.** Phase state is per key, independent of selection, and bounded by pool length. It needs placement across entities because of the 32-property cap. Errata needs none of it.
4. **Per-key counters, beyond rotation, are a state-representation question.** They are needed for milestones such as "first time" or "100 attempts". For first-time use a bit is enough; for thresholds a saturating integer per key is enough. Neither needs Core changes for the bartender.
5. **Distinct-signature accounting is not on this surface, and is only estimated here.** Python adds `(verb, item, target)` tuples and room domains to unbounded sets and fires thresholds: 8 or more signatures, 5 boot targets, 4 pet families, 100 attempts. Over a closed catalogue it lowers to one "seen" bit per signature that matters, plus saturating counters.
   - **Estimate, not measured:** about 250 B per counted row. Counting all of Kai's 803 catalogue rows would need roughly 200 KB, beyond S, and about 25 counter entities under the 32-property cap.
   - Only the signatures feeding a threshold need bits, so the real cost depends on which thresholds Secret keeps.
   - This is the one place where a bounded-set representation might later be argued for Core. **Nothing here justifies it yet.** The next step is to measure Secret's actual threshold surfaces.

## Proposed next steps (for Kai)

- Agree the two declared modes and the tight lowering as the helper's contract. It would be a Workshop lowering used by presets, not a Core subsystem.
- Measure one more Secret surface that uses signature accounting (the boot-target "applied science" milestone) before shaping anything for counters.
- Keep Errata's raw `speak`.
