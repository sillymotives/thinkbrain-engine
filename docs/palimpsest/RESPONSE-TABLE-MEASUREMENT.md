# Response-table lowering: measured on Secret's bartender

**Status:** measurement only. No preset, no public authoring shape, and no Core change.

**Inputs:**
- Secret at `sillymotives/The-Secret-That-Wasn-t@5c4eec8021ef48ac87d4211b8cc194e8faba820a`, the commit Kai's Last Orders notes pin;
- `game/bartender_dialogue.py` and its call sites in `transactional_characters.py` and `transactional_interactions.py`;
- the ThinkBrain CLI built from `main` at `d2845bd` (S and workshop runs);
- a CLI built from #61's head `648de32`, which provides `--admission expanded` (provisional N).

**Secret's development target is provisional N** (`docs/EXPANDED-ADMISSION.md` on #61): 1 MiB of source, 100,000 nodes, 128 properties per kind and 2,048 entities. Figures are judged against N. S appears only as a comparison, not as a constraint on Secret's design.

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

**Against provisional N** (`--admission expanded`, counter bits packed 128 per kind onto one entity), every shape is valid and behaves exactly as Python (720/720 each):

| Shape | World | Share of N's 1 MiB | Nodes | Share of N's 100,000 |
| --- | --- | --- | --- | --- |
| inline | 346,204 B | 33.0% | 21,684 | 21.7% |
| shared | 365,261 B | 34.8% | 23,588 | 23.6% |
| scratch | 129,224 B | 12.3% | 8,890 | 8.9% |
| tight | 102,327 B | 9.8% | 6,515 | 6.5% |

The case for the tight lowering is the same under N. One bartender's two surfaces cost a third of N when authored by hand, and a tenth when lowered tight, which leaves the room for the rest of Secret.

\* The world column includes the measurement harness: 19 hidden flag toggles and 97 phase or scratch bits.

For scale, the prose is about 18 KB: talk lines 7,951 B, modifiers 1,960 B, lick 8,220 B. Even the tight shape spends roughly 4–5 bytes of Core structure per byte of prose. One character's two dialogue surfaces cost 91.6 KB of actions: about 9% of N, or about 35% of S for comparison.

## What this means for a shared lowering

1. **A response-table helper is worth having for its lowering, not its syntax.** Authored by hand, the modifier interaction produces the 313 KB shape. A helper can always emit the tight shape: the dependent-modifier pattern compiled to "mark consumed, one shared chain, clear". That is a 4.5× difference on the same behaviour.
2. **Ordered and ranked: one representation, two declared modes.** Ranked is sorted at build time and verified equivalent. The modes should stay distinct in the authoring shape, as Duncan asked, because their meanings differ when authors reorder rules.
3. **Rotating pools belong in a separate helper.** Phase state is per key, independent of selection, and bounded by pool length. It needs placement across entities because of the 32-property cap. Errata needs none of it.
4. **Per-key counters, beyond rotation, are a state-representation question.** They are needed for milestones such as "first time" or "100 attempts". For first-time use a bit is enough; for thresholds a saturating integer per key is enough. Neither needs Core changes for the bartender.
5. **Distinct-signature accounting** is measured on the Applied Science milestone below. The general estimate that follows is superseded for that milestone. Python adds `(verb, item, target)` tuples and room domains to unbounded sets and fires thresholds: 8 or more signatures, 5 boot targets, 4 pet families, 100 attempts. Over a closed catalogue it lowers to one "seen" bit per signature that matters, plus saturating counters.
   - **Estimate, not measured:** about 250 B per counted row. Counting all of Kai's 803 catalogue rows would need roughly 200 KB, beyond S, and about 25 counter entities under the 32-property cap.
   - Only the signatures feeding a threshold need bits, so the real cost depends on which thresholds Secret keeps.
   - This is the one place where a bounded-set representation might later be argued for Core. **Nothing here justifies it yet.** The next step is to measure Secret's actual threshold surfaces.

## Proposed next steps (for Kai)

- Agree the two declared modes and the tight lowering as the helper's contract. It would be a Workshop lowering used by presets, not a Core subsystem.
- Measure one more Secret surface that uses signature accounting (the boot-target "applied science" milestone) before shaping anything for counters.
- Keep Errata's raw `speak`.

## Distinct-signature accounting: the Applied Science milestone (measured)

**Tool:** `tools/response_table/applied_science_measure.py`.

### Python semantics

These were confirmed by driving the real game, before any optimisation:
- Every recorded optional interaction whose item is the bartender's left boot adds its normalised target string to `boot_targets_seen`. The set is deduplicated and any verb counts.
- At five distinct targets, `applied_science` is noted once: the achievement is awarded and Kairos readiness re-checked.
- The generic fallback records **any typed target**. "use boot on nonsense words" counts as a new distinct target, and so does an absent "cask".
- Unknown verbs ("throw boot at bar") and targets resolved to an absent character ("dragon" is Kai) are not recorded.

### Known-target domain

- 142 catalogue rows use the boot, with 33 distinct targets.
- With every target the normaliser and static tables know, the domain is 47 targets.

### Two Core representations

Each was replayed against 60 Python sequences of 14 boot uses over known targets.

| Representation | Accounting cost | World | Provisional N | S (comparison) | Milestone step vs Python |
| --- | --- | --- | --- | --- | --- |
| bits: one seen-bit per known target (47 + count + flag = 50 properties on one accounting kind) | 16,997 B in the action | 23,079 B | **valid** (50 of 128 properties) | refused (50 > 32 properties) | 60/60 identical |
| entity_prop: a `boot_seen` property on the target kind, plus one parameterised block `account_boot_target(target)` called by every boot interaction | 765 B (657 B block, 108 B call) | 4,546 B | **valid** | valid | 60/60 identical |

Both preserve the known-target semantics exactly. The entity-property form is 22× smaller and scales with the number of target *kinds*, not targets. It is the compact representation worth pursuing, and it suits authors too: one block, called wherever the item is used.

### Free-text targets: the semantics that cannot be preserved today

- With a 25% chance of a free-text target per command, **23 of 60 sequences** reach the milestone at a different step when every free-text target is folded into one `unknown` bucket. That folding is shown only to count the divergence; it is not a proposal.
- Exact preservation needs to remember up to four distinct typed strings until the milestone fires. That state is bounded: at most four strings, each within the 256-byte input limit.
- Core events carry entity bindings, not text, so no world data can express it.
- The options are for the owner and crew to decide:
  - (a) Keep Python's behaviour. This needs a bounded free-text argument on events: an interface change, not justified by this one milestone.
  - (b) Count only targets the world knows. This is a deliberate gameplay change, to be recorded as such.
  - (c) Keep both, and qualify the difference as a documented residual.
- Kai's earlier note applies: unknown text must not be silently truncated or equated.

### Wider signature accounting

The same `(verb, item, target)` structure drives `optional_signatures` and the 8-signature, 4-pet-family and 100-attempt thresholds. Extending the entity-property form to signatures means one property per *(verb, item)* pair on the target kind. Under N's 128 properties per kind that fits each target kind's realistic verb–item pairs. It has not been measured; the next surface to measure is the 8-distinct-signature threshold.
