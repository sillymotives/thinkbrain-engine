# LO-002c — The Thirst That Wasn't (standalone experiment)

Status: exploratory only, not integrated Secret, draft, no release or freeze. Base #24 `09bf99ba3c70ac1d24dd5503c1123ccee7fb6785cb0243fe4c711769a66632b9`; production reference `5c4eec8021ef48ac87d4211b8cc194e8faba820a`. Sources: [transactional drink obsession](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/transactional_drink_obsession.py) (blob `1305b77f15911536ec1d4461cbd44e3d77aef242`), [ASCII art](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/game/ascii_art.py) (blob `64f0bbfe497c83708a62e9041348b8835800d811`), [economy tests](https://github.com/sillymotives/The-Secret-That-Wasn-t/blob/5c4eec8021ef48ac87d4211b8cc194e8faba820a/tests/test_economy.py), and pinned production inventory.

## Experiment

Can existing metered declarative primitives express two independent cycles and a milestone ladder without 42 combined narrative branches or an enormous rule table? The probe has six opening and seven thought variants, one actual attempt counter, two bounded phase counters, two wrap triggers, and eight milestone triggers. Advance the count, emit both independent selections and room text, advance phases, reset each on its wrap edge, then evaluate milestone effects. No Core, execution or persistence budget changes. All effects and trigger evaluations occur in the same transaction. The ASCII art is copied from the pinned source. The counter is explicitly bounded at 2,147,483,647 with atomic overflow refusal, not Python's unbounded integer.

The phase counters are redundant persisted state used to express modulo under current Core; generated, noneditable-by-design state is not yet an invariant of the format. Normal transitions and snapshots produced by the probe maintain count modulo 6/7. The current snapshot validator checks types/bounds, not cross-property congruence, so deliberately modified but schema-valid saves need not. Do not claim arbitrary-save semantic closure. A future general authoring lowering or computed expression may be better; no new primitive proposed here.

## Intentional scope differences

- Small separate world starts in the cellar; typed travel is a test facility, not production navigation. Tavern drink refuses because real commerce remains in Last Orders. Missing Impossible Drink emits the production refusal prose as a committed, otherwise inert action; explicit alias deliberately works without possession. Consumption clears inventory and ends atomically. No item duplication through ordinary play. No other item transfer, giving, Kai curiosity, profile history, achievements, or full ledger projection.
- Production milestone prose through attempt 1000 and ordinary progression beyond it are represented. At attempt 50 two prose lines are emitted in a single multiline variant; empty fallback at 100 may add an empty line when not holding the drink. The absent branches at 50/100 cannot be reached in the ordinary standalone route without externally changing state, because transfer mechanics are omitted. No exact full transcript parity claimed.
- Integration into Secret waits for a reviewed larger property admission capacity and alias policy. Do not introduce dummy state entities to avoid Player's current 32-property cap. Text capacity PR #26 is separate, and is not needed by this proof.

## Evidence and reproduction

A JS model evaluated the authored rule/effect/trigger order against independent modulo formulas over 1,002 attempts, every milestone, one award, and consumption. This is structural evidence, not Rust execution. Three Rust tests authored: 1,002-step narrative and snapshot/replay oracle, room boundary/refusal, actual text route. Exact-head Rust and platform CI are still required.

```sh
cargo test --locked -p thinkbrain-cli --test thirst_probe
cargo run --locked -p thinkbrain-cli -- play-text fixtures/thirst_probe/world.json --aliases fixtures/thirst_probe/aliases.json
```

No change to existing Secret fixture or production, no merge or deploy.
