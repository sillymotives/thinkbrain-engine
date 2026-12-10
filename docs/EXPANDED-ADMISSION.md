# Operation Open Horizon: provisional N development admission

7 December 2026. Duncan authorizes the middle envelope as a provisional N development target, explicitly selected, to finish Secret. This is not a public compatibility promise, a Reader release, or a change to conservative defaults. Reconciled against Clean Slate main `06e76e508dc4f9f658767fce8aca18c2d7d0ed409b62cbbea0dbb398131e6aa2`; original #61 head `dc6f8b0eb69fef1b7e9d80a45dab208ce085cfbcbd5dedbd0a0856fa94fc4be3` preserved in history. GEM-026 closed Clean Slate and all three exact-main workflows passed (47811533304, 47811533188, 47811533180). New candidate requires separate verification.

## Working ceilings

| Admission | Original conservative | Explicit expanded (provisional N) | Explicit workshop-open-horizon |
| --- | ---: | ---: | ---: |
| Source bytes | 256 KiB | 1 MiB | 10 MiB |
| JSON nodes | 20,000 | 100,000 | 700,000 |
| Kinds | 32 | 64 | 256 |
| Properties/kind | 32 | 128 | 128 |
| Entities | 256 | 2,048 | 32,768 |
| Relation types | 64 | 128 | 512 |
| Actions | 64 | 256 | 2,048 |
| Triggers | 64 | 256 | 2,048 |
| Views | 32 | 64 | 256 |
| Endings | 32 | 64 | 128 |
| Blocks | 64 | 512 | 4,096 |
| Exact text routes | 1,024 | 4,096 | 8,192 |
| Text source bytes | 512 KiB | 1 MiB | 4 MiB |
| Text JSON nodes | 65,536 | 131,072 | 524,288 |


Both ordinary Core and CLI default to conservative. Use `--admission expanded` for Secret development, `--admission workshop-open-horizon` for the larger experiment, or the existing narrow-structure `workshop-experimental` for its original purpose. Explicit exact text admission follows the selected preset, with unchanged 1,024 routes per normalized phrase and grammar/token/reference/work bounds. Unknown names refuse. No arbitrary custom policy implicitly selects wider alias admission. These are independently enforced ceilings, not simultaneous Cartesian-product guarantees. No L/XL/XXL values selected.

## Evidence and rationale

Umbral's Stage 0 report (https://drive.google.com/file/d/1qxeyVdyJVKD3sAX1tudjYpsYBzdA09WA/view) measured partial #60 Secret on sparse-only main: 218,602 author bytes, 242,439 lowered bytes (92.5% of old cap), 15,559 lowered nodes, 32/32 Player properties, 41 actions, 374 routes. 1,000 seeded walks / 17,811 steps / all 41 actions / six of nine endings / zero budget failures; observed maximum required affordances 8/64, predicates per step 184/2,000, effects 19/256, observation predicates 291/4,000. Core compile heap 1.90 MB peak and 0.86 MB retained; worst-case sparse closure 87,330 bytes / 6,367 nodes. Earlier reported text preparation 6.5 MB peak, 1.27 MB retained. These are desktop heap and partial-workload data, not whole-process or device proof. Complete Secret projected 0.45–0.8 MB / 30–50k nodes, provisional. Owner reports original Python Secret ran on Pixel; confidence, not qualification of this version. Gem and Umbral agree opt-in. See crew log GEM-028 and Sounding Line.

ExecutionBudgets, PersistenceParameters, snapshot closure, canonical encoding and identity are unchanged. Admission changes do not alter profile identity or replay/restore for the same mutually admitted world. A larger admitted world can still exhaust runtime budgets; refuse atomically. No historic goldens re-pinned. Full Horizon is experimental and not Reader-qualified.

## Qualification

Keep original conservative defaults and exact boundary checks; exercise explicit expanded and full Horizon declaration shapes, 15k concepts with sparse writable slots, cross-preset identity/replay/restore, closure refusal, runtime budget refusal, and bounded text route/byte/fanout checks. Reconcile latest Secret onto the combined branch separately and obtain exact-head CI. Do not require theoretical L/XL/XXL qualification to finish Secret. Before any Reader/default promotion, measure complete Secret and Errata, worst accepted and refused N shapes, combined host memory, saves, repeated switching, native Pixel offline, constrained 3 GB emulator (provisional, not physical low-end proof), and real browser WASM retention. Gem independently reviews changes and evidence; Duncan decides promotion. No new product packaging decision implied.
