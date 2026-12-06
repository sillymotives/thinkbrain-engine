# Operation Open Horizon: explicit large-world admission experiment

Owner direction, 6 December 2026. Baseline `166fc20e63e7571c2882d251fff2330cc72337afacc604778d721b57ddbdfd2a` (Grand Consolidation). This isolated experiment implements a larger **opt-in creator envelope**, not a public Reader tier, format freeze, migration or release. The existing Conservative default and Workshop-experimental profile remain byte-for-byte unchanged in their values and identities. No new execution or persistence budgets. No dependence on a pending Lean Shipwright, Palimpsest or Errata branch.

## Admission envelope

| Resource | Conservative | Workshop-experimental | Workshop-open-horizon |
|---|---:|---:|---:|
| Source bytes | 256 KiB | 10 MiB | 10 MiB |
| JSON value nodes | 20,000 | 700,000 | 700,000 |
| Kinds | 32 | 32 | 256 |
| Properties per kind | 32 | 32 | 128 |
| Entities | 256 | 256 | 32,768 |
| Relation types | 64 | 64 | 512 |
| Actions | 64 | 64 | 2,048 |
| Triggers | 64 | 64 | 2,048 |
| Views | 32 | 32 | 256 |
| Endings | 32 | 32 | 128 |
| Shared blocks | 64 | 64 | 4,096 |
| Text routes | 1,024 | 1,024 | 8,192 |
| Text sidecar bytes | 512 KiB | 512 KiB | 4 MiB |
| Text sidecar value nodes | 65,536 | 65,536 | 524,288 |

These are independent upper bounds, not simultaneous capacity promises, and not measured safe device limits. Existing JSON depth, snapshot closure, predicate, effect, candidate, affordance, output and mutable-edge budgets still apply. Default host behavior does not change; hosts may refuse this envelope. The CLI selects it only with `--admission workshop-open-horizon`. Alias depth (12), input bytes (256), unique required references (16) and per-normalized-phrase fanout (1,024) remain bounded. The fanout bound is the previous total route limit, so no individual command has more candidate routes than before. Validate aliases using indexed action/entity declarations rather than per-reference linear scans. Still strict JSON and a separate validated serde tree; measure the combined peak before promotion. No change to text sidecar schema or visibility/ambiguity semantics. This larger flat sidecar is a temporary creator aid, not a replacement for M3b compositional parsing.

## Reproduction and acceptance

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo test -p thinkbrain-core --locked --test open_horizon
cargo run -p thinkbrain-cli --locked -- validate path/to/world.json --admission workshop-open-horizon
cargo run -p thinkbrain-cli --locked -- play-text path/to/world.json --aliases path/to/aliases.json --admission workshop-open-horizon
```

Authored tests pin all new numeric fields, admission identity, small-world replay, a combined cheap declaration shape at 32,768 entities / 256 kinds / 128 properties on one controller / 512 relation types / 2,048 actions / 4,096 blocks / 256 short views / 128 inactive endings, a final action calling the last block, save/restore, and refusal above the entity ceiling. The combined shape deliberately leaves most data propertyless and triggers separate; it is not an authored novel or proof of a fully populated world. Distinct tests expose unchanged runtime walls: 2,048 always-false triggers require two checks each under the existing 2,000 step-predicate budget and must rollback atomically; 256 long views exceed 32 KiB observation output; 1,024 history-bearing nodes exceed the dense snapshot closure. Text tests cover 8,192 accepted distinct phrases, last-route lookup, one-over count, per-phrase flood, byte/node boundaries and preserved default refusal. Exact-head fmt/clippy/tests and platform workflows required; no local Rust toolchain or measured runtime claimed.

## Architectural review: make local work scale with locality

| Current source evidence | Direction and gate |
|---|---|
| `model.rs::CompiledWorld::action` linearly searches action declarations. | Immutable action-ID index, preserving declaration priority; profile/digest and baseline replay parity. |
| `session.rs::observe` renders every view and visits every action. Hidden actions bypass candidate enumeration but still get visited. | Compile context/scope indices and distinguish on-demand view queries from ambient observation. On-demand output and work charging are explicit observation API/profile decisions. Never expose hidden content; preserve deterministic ordering and availability. |
| `session.rs` post-action processing scans triggers in declared order against committed and provisional state. Endings also scan in priority order. | Conservative dependency index over property/relation reads, including calls, dynamic targets and transitive predicates. Preserve committed-vs-provisional reads and declared-order one-pass semantics, including writes from earlier triggers activating later ones. Unknown dependency uses bounded fallback. New charging requires separately pinned execution profile; do not reorder or skip outcome-affecting work under the old identity. |
| `session.rs::indexed_candidates` makes an unbudgeted degree probe up to kind size + 1; work-based mode exists experimentally. | Bound actual index work, prove Cand::Hit single billing, hostile mixed-kind hubs, fallback and exact budget boundaries before promoting a new profile. |
| `compiler.rs::check_snapshot_closure` budgets every property and mutable edge, and `snapshot.rs` exports dense maps. | Palimpsest: compiler-derived write-set, normative release guard, canonical sparse deviations and hostile restore closure; explicit new wire/profile identity. Do not change exp-1 save rules here. Even Gem's ~15,400-concept estimate is snapshot-only for one shape. |
| `Session::new` reconstructs immutable relation store and observation indices per session; compiled world owns data. | Measure shared immutable stores/indices, interning and mutable-relation overlays. Preserve session isolation, atomicity, deterministic order, digest and save semantics. |
| `text.rs::Adapter::compile` previously searched declarations for every alias; `resolve` still uses flat phrases. | This slice indexes validation and caps fanout. M3b: bounded declarative lexicon plus typed patterns over observation, no exhaustive phrase products; separate reusable host adapter, not Core parser. |
| Strict parser/compiler amplification and admission of expensive hostile structures. | Lean Shipwright separately: compact objects, early release, preallocation/work accounting and target-device evidence. No claim that current 10 MiB/700k admission is safe on minimum Reader devices. |

## Product qualification targets (owner-approved direction, measurements pending)

A complete ~250,000-word branching narrative with hundreds of locations, rich characters, dialogue, consequences and save/restore; a complete ~16,000-entry interconnected knowledge world with traversal, search-like selection and persistent progress. Choose actual workload definitions, scope, authoring patterns and device tiers before numeric release limits. Do not pad a tiny world and call it a novel; the existing Athenaeum shape provides useful technical evidence, not full product proof. Measure compile/rejection peak and time, retained and per-session heap, observations/transactions, snapshots and restoration on representative native/Android/WASM hosts; include cross-axis saturated, active, cyclic, high-fanout, malformed, escaped-key and hostile cases. Re-run exact source and oracle evidence across fixed execution-profile identities. Maintain binary safety admission and separate admitted-world experience advisories. A host that cannot safely load the world refuses it; no warning permits bypassing hard limits.

Keep M3 and internal M4 work proceeding separately. This experiment does not close those milestones or the public format-freeze gates. No production defaults, wire format, runtime semantics, release or deployment changes. Hold for independent review, exact-head CI and measured qualification.
