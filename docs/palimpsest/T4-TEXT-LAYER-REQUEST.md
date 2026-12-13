# PALIMPSEST-002 T4: text-layer request for Anti

**From:** Umbral, 9 December 2026.
**Status:** a request, not an implementation. Errata's remaining text parity needs six small, generic features in the Babel text layer (`scribe.rs`, `interpreter.rs`, `grammar.rs`).

These files are Anti's, so none of them is changed here. Each item below:
- is observation-only;
- is bounded;
- adds no Errata vocabulary;
- has a Python precedent in the frozen oracle `2a358130`.

All counts are measured on the T4 fixtures (`fixtures/errata/grammar.json`). All mismatch numbers come from `tools/errata/branchcov.py` and `tools/errata/explore.py`.

| # | Request | Why (Python behaviour) | Measured effect today |
| --- | --- | --- | --- |
| 1 | **Echo a slot's matched spelling.** A diagnostic `{slot}` (entity slot) may also appear in `lines`, interpolated as the words the player typed for it, as `{*capture}` is now. | `use folio on desk` prints "Nothing happens when you use the Folio #409 on desk." The target is visible and is echoed exactly as typed. | All `use X on Y` fallbacks: 131 distinct mismatches in the branch battery. |
| 2 | **Scope a slot to an observed section.** For example `"scope": {"view": "inventory", "section": "Carrying"}`: the entity must be listed in that entity list, not merely visible. | Python's verbs declare `direct_scopes: ["inventory_items"]`. "You need to take the Folio #409 first." (visible, not carried) is distinct from the tool's own rule (carried). | `use` tool rules and the uncarried-tool refusal; `drop folio` while not carried. |
| 3 | **Allow a diagnostic to start with a capture.** For example `{*verb} @maren` → "There is no Maren here.". This needs a bucket for capture-first templates, matched after literal-first ones. | Any verb plus an absent character gets "There is no Maren here."; any verb plus a present one gets "Nothing interesting happens when you kick the Bramwell." | Verbs are enumerated today (18 for present characters; talk and inspect verbs for absent ones). Others fall back to "Nothing interesting happens." |
| 4 | **Count compiled diagnostics without expanding phrase groups**, or a reviewed budget change. | Matching a group costs a lookup, not one entry per variant. | Errata uses **485 of 512** compiled diagnostics. Absent-character answers for every verb alias would need about 650. |
| 5 | **Opt-in: a pattern may require its bound action to be currently available**, falling through to reads and diagnostics otherwise. | `drop folio` (in the room, not carried) prints "You are not carrying folio."; Rust binds the visible item and Core refuses generically. | 1 class: drop. Avoids moving text-layer refusals into Core rules. |
| 6 | **Inline lists honour `show_section_titles: false`** and omit "Title: ". Text sections already honour it. | Inventory prints "You are carrying:" then "- Folio #409". | The inventory read prints "Carrying: - Folio #409". This affects every non-empty inventory and is pinned in `errata_t4_tests.rs` until fixed. |

With items 1, 2 and 5, Python's `use` verb maps onto data:
- key on the cabinet: a pattern with a tool slot scoped to Inventory and a target slot, routed to `unlock_cabinet`;
- loupe, seal and ink readings: reads with scoped slots;
- the fallback: a diagnostic `use {tool} on {target}` that echoes the target spelling.

Item 3 and item 4 are independent of each other.

Not requested: acquisition, discovery or draft order, and the visited/blocked exit suffixes. These are world state, and the accepted T3 residual stands.

I can write tests or a draft of any item if Anti prefers, on Anti's branch and with Anti's review.
