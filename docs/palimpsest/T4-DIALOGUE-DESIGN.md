# PALIMPSEST-002 T4: dialogue authoring, a proposal for coordination with Kai

**Status:** a proposal. Nothing is implemented, no preset is added, and Core is unchanged.

## What Errata needs (measured)

Python's three Errata dialogues share one shape: a single node of **ordered blocks**. Each block has an optional `group`, an optional `when`, `lines` and `effects`. Within a group the first matching block runs; an ungrouped block runs whenever its condition holds.

The shape covers:
- first and repeat greetings, through a `met_*` flag in the first group;
- state-dependent variants on records and items;
- item gifts, such as Maren's loupe;
- story flags, such as `tamsin_saved`.

Errata expresses this today as one raw Core action, `speak(person)`:
- one rule per character;
- one `first_match` per group;
- emits and effects as authored.

T4 qualifies it exactly. Every dialogue block was exercised against Python with an exact match, at every corpus checkpoint and in 400 guided exploration sessions; none is uncovered.

| | Compact bytes |
| --- | --- |
| Python `dialogues` | 8,226 |
| Rust raw `speak` action | 11,412 |

A preset could save about 3 KB (1.1% of S) for Errata. On its own that is not enough to justify a preset, so Errata keeps raw Core.

## The same shape elsewhere

The grouped first-match table recurs across the Workshop:
- the record preset's `commit_rules` already lowers `group/when/lines/effects` with contiguity checks;
- Python's verb `rules`;
- `non_record_draft_rules`;
- room `description_blocks` and `target_blocks`.

A **shared response-table lowering** would serve all of them. It would be a Workshop helper used by several presets, not a Core subsystem. Its specification:
- ordered blocks;
- optional contiguous groups;
- `when`, `lines` and `effects`;
- lowered to `first_match` arms;
- a build error, as `commit_rules` gives now, when a group's lines might all be skipped and print nothing.

## What Secret adds (from Kai's LO notes)

`docs/last-orders/QUESTIONABLE-DECISIONS.md` on #67 records four needs Errata lacks:
- **ranked specificity:** the largest required flag set wins, and stable insertion order breaks ties;
- **rotating prose pools** keyed by context;
- **per-key counters**, with first and repeat milestones;
- **distinct-signature accounting.**

The response table would cover none of these as it stands. Ranked specificity can be lowered to ordered `first_match` arms at compile time: sort by required-set size, then by insertion order. Pools and counters need bounded state, which is a Core-side representation question that should be measured on Secret's workload first.

## Proposed next step

Kai and Umbral agree whether one table format should carry both an ordered mode (Errata) and a ranked mode (Secret's ranked dictionary), sorted at lowering time. Then measure it on one Secret surface before anything is built.

Until then:
- Errata stays raw;
- no `dialogue` preset is added;
- no Core change is proposed.
