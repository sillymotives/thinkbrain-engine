# Operation Second Pint: experimental Secret conformance pilot

Owner-approved early exploration, stacked on PR #17 at `f0492a85eed722e9c711c48fd1149c733f0e4ec8a0c1d428f08e6ce3c2287733`. **Not a production conversion, Reader package, release, or replacement for M5a.** No changes to Core, CLI runtime, dependencies, existing Python repositories, CI or public formats. PR #15 remains separately gated; this stack must be reconciled against a qualified main before any merge.

Reference: [Python adventure](https://github.com/sillymotives/think-brain-engine/blob/2a3581306b2c4bad1125395189d96da60248e233/examples/secret_that_wasnt_adventure.py) (blob 9ef36096d39b0e56187753c0d84d03ee0bcb3f85) and [conformance tests](https://github.com/sillymotives/think-brain-engine/blob/2a3581306b2c4bad1125395189d96da60248e233/tests/test_secret_full_conformance.py) (blob 3a3a7e31a660bc5bfc2f2cb8e867bd81a3b11500). Original prose retained for representative paths.

```sh
cargo run --locked -p thinkbrain-cli -- play-text fixtures/second_pint/secret.json --aliases fixtures/second_pint/aliases.json
cargo test --locked -p thinkbrain-cli --test second_pint
```

## Scope and architecture

- Five rooms, eight directed exits, six items, four characters, sixteen distinct scenery entities. One authoritative mutable containment relation for each item (room, player, or absent); mutable actor location, immutable exit endpoints, visited room flags. Currency is bounded and guarded.
- Treasure spine, locked cellar, key teleport, torch/darkness deaths, cave victory, both bartender combat paths, boot theft, arson, raiders encounter/combat/treasure guard, cycling speech, ordinary and Kai endings. Explicit typed event rules, one transaction per attempt.
- Ten authored curiosity acts across four domains use PR #17 discovery lowering (no visible progress/spoilers). Readiness requires eight distinct acts, three domains and a notable event; reveal requires movement back to tavern. Notable-event flags and bounded speech/movement counters are ordinary authored properties. No new core mechanics.
- Wandering: eleven ordered score/validity cases; after introduction only, before arrival-specific raider flag changes. Each has a static weighted distribution equivalent to the Python 80/20 mixture: with n valid rooms and k tied top rooms, winner weight 4n+k, other weight k. First matching score case preserves ties and zero-score uniformity. No new RNG primitive; no promise to match Python's seed-specific random sequences. Authored key/cave/retreat teleports do not run wandering. No movement on blocked exit or terminal darkness attempt. Kai introduction does not consume a wandering draw.
- Exact aliases resolve using current visible exits, scenery, actors and items. Nonadvertised optional actions remain absent from the action list. All actual action targets/tools are explicit typed bindings where applicable; room/presence/possession enforced by Core. Fixed key-on-door and bartender drink visibility dependencies are explicit. The parser is deliberately not a general grammar.

## Qualification limits

The new tests cover winning route and five death branches, locked-door and treasure guard rollback, boot/arson, hidden/unknown equivalence, reveal and both endings, and restore/RNG replay. They are **authored and not yet executed at submission**. Full Python corpus vector-by-vector parity, exhaustive wandering score distributions and cave exclusions, negative notable gate, all alternate aliases and flavor, repeated unlocks, exact independent snapshot-state mapping, and full title remain open. The Python reference's unlimited counters and unconstrained parser are not reproduced; bounded counters, wrapped speech phase, explicit refusals instead of inert Python responses, observation-first look, and exact-phrase resolution are deliberate experimental differences. Treasure victory's final text can differ in Kai choice branch; compare the oracle before declaring parity. No independent test of seeded cross-language RNG equality is claimed. Production cross-run memory, broad interaction catalog, portable saves and Reader remain at their existing roadmap gates.

Source structure before lowering: 100454 ASCII characters/bytes (all source prose here ASCII), 6115 JSON value nodes, 20 actions, 86 exact alias routes. These are author-source counts, not compiled output/runtime measurements; obtain emitted bytes, predicate budgets and qualification evidence before asserting scale.

Keep this draft separate from main, preserve the original games, and seek owner review of this pilot and the outstanding #15/#17 integration before merging.
