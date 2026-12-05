# LO-003 — Operation Questionable Decisions

**Status:** requirements discovery; documentation and source registers only. No Rust world or engine changes, no release, no format freeze. Owner direction KAI-012 / shared-rule discussion KAI-013: the engine must accommodate the adventure, not force a title to work around it.

**Pinned sources:** [production Secret `5c4eec8021ef48ac87d4211b8cc194e8faba820a`](https://github.com/sillymotives/The-Secret-That-Wasn-t/tree/5c4eec8021ef48ac87d4211b8cc194e8faba820a); Last Orders #24 `2e570e64e08f0c9b610a6b0d33f99b171694443a0939a33b610cec3c0008121b`. [Interaction catalogue](interaction-catalogue.json) enumerates every effective key from the 13 static and eight ranked literal dictionaries assembled by [interactions.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/interactions.py), with source blob, table name, key line and insertion ordinal; also the normalizer maps and room target lists. [Global surfaces](global-interaction-surfaces.json) records self tables, companion/bartender signature lists and illegal-state identifiers. These are source registers, not a new authoring format. Prose stays in the pinned source.

## 1. Size and shape

| Surface | Count |
| --- | ---: |
| Static effective responses | 654 |
| Static definitions / overwritten definitions | 654 / 0 |
| Ranked state variants | 149 |
| Ranked signature cells (room-group, verb, item, target) | 44 |
| Multi-condition ranked variants (2+) | 74 |
| Deep composition variants (3+) | 32 |
| Maximum required-set size | 4 |
| Potential equal-specificity tie groups | 35 |
| Self base / cap / context / item rows | 6 / 6 / 24 / 20 |
| Bartender / Kai / Kairos signature-list entries | 36 / 36 / 33 |
| Illegal-state identifiers | 4 |

The 803 static/ranked definitions are payload rows, not 803 distinct Core actions. Companion signature lists overlap other surfaces and are not exhaustive narrative paths. Potential ties are syntactic groups, not proof that every combination of conditions is reachable.

Reconstructed [combo_audit.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/combo_audit.py) room matrix: six standalone verbs, two item verbs, eight portable resources plus tavern-local drink/mug. The audit adds one dynamic bartender-face lick cell, excludes progression-terminal treasure from ordinary item denominators, and does not establish reachability. Other dynamically exposed targets and handlers fall outside this audit.

| Room | Static rows | Standalone authored/possible | Item-world authored/possible | Ranked variants / cells | Off matrix (treasure) |
| --- | ---: | ---: | ---: | ---: | ---: |
| tavern | 175 | 72/72 | 98/240 | 69 / 12 | 6 (4) |
| root_cellar | 125 | 48/48 | 74/128 | 0 / 0 | 3 (1) |
| cave_entrance | 89 | 30/30 | 59/80 | 0 / 0 | 0 (0) |
| cave_chamber | 118 | 48/48 | 68/128 | 58 / 24 | 2 (2) |
| forest_path | 147 | 66/66 | 78/176 | 22 / 8 | 3 (3) |

Totals: 264/264 standalone cells; 377/752 item-on-world cells; 14 static rows outside those matrices, 10 of which involve terminal treasure. The normalizer dictionaries have 45 item spellings to 13 terms, 118 target spellings to 38 terms, 16 verb spellings to eight terms. These are reconstructed source counts, not output of an executed Python audit.

## 2. Required selection semantics

**Do not flatten these layers into a global highest-priority rule.** The production entry points differ:

- `Game.flavour_action` and `use_item_on` normalize verbs/items/targets, resolve canonical entity terms, preserve explicitly unambiguous dragon wording across the facade. `_resolve_semantic_interaction` applies explicit reversed-pair transformation before entity resolution. Missing possession precedes indirect ambiguity, which precedes typo suggestions and dispatch for item-on-target. Source: [game.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/game.py) lines 1476–1795.
- The production `resolved_action` hook order is illegal-state acknowledgement, self, face/abstract item, legacy item, standalone. Character and inventory interaction hooks are separate; room-entry consequences run when a transaction moves rooms. Source: [thinkbrain_runtime.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/thinkbrain_runtime.py). This hook order is not a claim about every internal Python Engine dispatch path.
- **Inventory item-on-target:** `_handle_transactional_interaction_core` checks impossible gift, key/door, cask, beasts, raiders, raider ledger evidence, ledger receipt, boot gift to Kai, Kai, Kairos, boot return, tavern stateful effects, boot ignition, boot wetting. Then tavern ranked response, bartender overlay, boot-hostility fallback, static response, generic fallback. The first matching semantic handler may consume an item, move the player, terminate or award events; later generic prose must not execute in addition. Source: [transactional_interactions.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/transactional_interactions.py) lines 1171–1316.
- **Abstract resources:** coin is an integer resource (positive balance); drink exists for flavour only after a tavern purchase; mug is local to tavern; torch/sword require acquisition or actual inventory as permitted by the route. Abstract item branches differ from real inventory item branches; coin-on-ledger and coin-on-wall have authored outcomes. Sources: [transactional_faces.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/transactional_faces.py), [transactional_self.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/transactional_self.py). Do not invent synthetic inventory objects solely to satisfy parsing.
- **Standalone scenery/item:** environmental inspection echoes, biographies and changing scenery can precede static prose. Unresolved terms can intentionally get room-aware fallback; never reveal hidden entities to manufacture a better reply. Bartender-face lick uses a state-selected rotating pool and first-time milestone. Other face actions use ranked rules before static/fallback. Self selection is cap-active > first applicable context (burning boot, beast friend, ledger held, eight or more distinct optional signatures) > base. Sources: [transactional_standalone.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/transactional_standalone.py), [transactional_self.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/transactional_self.py), [bartender_dialogue.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/bartender_dialogue.py).
- **Ranked dictionary:** match canonical verb/item/target exactly; required flag set must be a subset of actual flags; largest required set wins; stable original insertion order breaks ties (Python stable sort descending length, not alphabetical rule ID). Extra true flags never invalidate a less-specific match. Empty required sets are valid. This ranking is local to a table, after route-specific precedence. A generic engine can express it with explicit ordered/priority rule selection, typed predicate references and compile-time ordering. Source: [interactions.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/interactions.py) lines 280–301.
- **Static dictionary:** exact room key then room-independent key, then contextual fallback if no result. Preserve absent optional item slot separately from empty text. A key and payload are distinct: many rows share one action signature, not separate Core actions. No Cartesian product of all entities and actions is needed.

## 3. State and consequence trace register

State predicates are derived from live flags, inventory, locations and ledger. Bartender history includes current fire, dampness, prior extinguishing, missing boot, defeat/hostility, purchases and progression. Beast base context (sleeping, thirsty, hostile) is mutually exclusive in the selection function; it combines with pet history, boot, cap, map and raider status. Raiders combine active/defeated, weapon, boot, map, cap and present Kai. **These are author-defined predicates, not hardcoded Core states.** Source: `_bartender_flags`, `_beast_flags`, `_raider_flags` in [transactional_interactions.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/transactional_interactions.py).

| Case | Required outcome / non-outcome | Pinned regression or handler |
| --- | --- | --- |
| Generic pet vs bootless+damp bartender | Most-specific state response, no generic pet line | [test_interactions.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/tests/test_interactions.py#L319-L350) |
| Use old key on cellar door | Unlock and move on first use; repeat reports spent purpose; not generic flavour | `_handle_key_door`; [test_interactions.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/tests/test_interactions.py#L492-L531) |
| Torch or burning boot on cask | First scorch warning, next eligible ignition ends run; contextual witness prose | `_handle_cask` |
| Sleeping vs hostile beasts | Sleeping response precedes hazardous item routes; thirsty beast drink consumed once, sleep and sword availability commit together; flaming boot eviction leaves sword in den | `_handle_beasts`, `_grant_sword_after_beasts` |
| Boot on wet surface / torch on boot | Wet and burning conditions exclude each other after mutation; possession and source checks; repeated use contextual | `_handle_boot_wetting`, `_handle_boot_ignition` |
| Impossible Drink gift vs use/rub | Intentional gift consumes and records recipient; ordinary flavour preserves item and winning route | `_handle_impossible_gift`; [test_interactions.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/tests/test_interactions.py#L422-L446) |
| Cosmetic map chewing vs ledger progression | Only awake branch records actual chewing; cosmetic provenance must not grant unrelated unlock | `_handle_beasts` |
| Self aliases and companion presence | Canonical self identity; distinguish explicit Dragon/Gryphon vs ambiguous Kai; face subtargets require presence and appropriate scopes | [test_combo_density_foundation.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/tests/test_combo_density_foundation.py#L12-L47); `transactional_faces` |
| Hidden treasure and impossible-state diagnostics | Source has comic acknowledgements for injected anomalous states; normal progression cannot use treasure as a freely carried item. Separate authored anomalies from actual invalid Core state. Preserve intended comedy through valid gameplay where possible; do not weaken snapshot validation merely to reproduce a deliberately injected invalid state | [test_combo_density_foundation.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/tests/test_combo_density_foundation.py#L48-L110); `illegal_moves` |
| Optional spam and quest safety | Ordinary cosmetic actions preserve quest-critical inventory, movement and endings; specific effects are explicit and transactional | [test_interactions.py](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/tests/test_interactions.py#L185-L224) |

Optional interaction accounting is not a single count. `_record_optional` increments attempts, deduplicates item-target pairs, boot targets, canonical (verb,item,target) signatures and room domains. Five distinct boot targets and 100 optional attempts have separate milestones; four character-petting families have a separate aggregate event. New events can trigger readiness and deferred achievement effects after commit. Signature identity excludes room; domains track room separately. Fallback rotation keys include action, item/target, room and namespace; bartender lick keys include the selected context. This exposes bounded distinct-set membership, aggregation, per-key counters, deterministic rotation and profile-boundary requirements. Do not count aliases as discoveries. The Python fallback can key counters by unknown text; do not silently truncate or equate those strings, nor introduce an unbounded string map. Define a general bounded domain/policy preserving intended behavior and qualify it explicitly.

## 4. General engine requirements (not frozen syntax)

| Requirement | Acceptance condition |
| --- | --- |
| Compact keyed response data and ranked selection | Hundreds of payloads do not require hundreds of actions or duplicate guard ladders. Preserve stable precedence, local/global fallback and contextual choice. Measure compiled bytes, nodes and runtime work. Any indexed lookup charges inspected work and preserves visibility. |
| Composable effects and predicates | Reuse shared behavior with conditions evaluated at the proper provisional stage. Preserve order, atomicity, RNG, refusal and cues/narrative (KAI-013). |
| Derived values / selection | Independent cyclic prose pools, count/threshold reads and deterministic selection without redundant phase state or Cartesian rule expansion. |
| Typed roles and contextual grammar | Canonical terms, articles, multiword names, room scope, possession, abstract resources, directionality, ambiguity; resolve from permitted observations. Parser outside Core. Preserve meanings, not one route per sentence. |
| Bounded sets/history or equivalent general model | Distinct signatures, domains, tags, first/repeat events, per-key counts, one-time awards. Measure realistic workloads before choosing representation. No artificial state fragmentation or unbounded dynamic keys. |
| Transactional consequences/profile boundary | One command can emit, mutate inventory/relations, move, run room-entry consequences and end; external profile effects only after commit. Roll back state, RNG, narrative and deferred effects on rejection/budget failure. |
| Generous aggregate admission | Structural limits are not authoring semantics. Qualify meaningful headroom with measured aggregate memory, execution and snapshot bounds. |

**Design priority for Umbral:** one action family with many indexed payload rows, explicit first-match and ranked selection where authored, shared effects, derived read-only values. The catalogue supplies actual table shape and equal-rank fixtures. It does not prescribe an engine-wide priority policy or a new title-specific Core primitive. Ask whether the shared-rule proposal already handles ranked matching compactly before proposing more machinery. Test a non-Secret world for generality.

**Next independent work:** produce pinned Python command traces and semantic assertions for the representative LO-003/004 cases; extend the trace register to all procedural, dialogue, companion/appraisal and profile paths. Design M3b grammar independently of Core against the normalizer data and actual resolution requirements. Preserve unknown-input behavior, visibility and ambiguous-target rules. Do not port the 803 rows into repeated action ladders.

## 5. Evidence and limitations

The source scan validates literal tuple keys, including empty frozensets; follows the registry assembly order; preserves insertion ordinals and explicit provenance; checks the independently documented 100-row third wave. No duplicate static or ranked keys were detected. The global surface scan validates literal signatures and the six base, six cap, 24 context, 20 self-item rows and four illegal rule identifiers. Table counts are source-derived, not Python execution. Equal-priority groups are potential overlaps, not proven reachable conflicts; the room audit is deliberately limited in scope. Dynamic handlers, dialogue/ask topics, companion/appraisal paths, achievements, parser and profile semantics are only partly traced; full behavioral inventory remains open in LO-004–008. No runtime benchmark, Python/Rust test execution, parity or production qualification claimed. No engine/world changes.
