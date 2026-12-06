# Operation Open Horizon: Clean Slate development admission candidate

6 December 2026. Owner authorized a larger development envelope after the Secret port reached 32/32 Player properties, 218602/262144 source bytes, 41/64 actions and 13628/20000 author JSON value nodes in draft #60. These are source measurements, not a passing integrated world or a claim about compiled bytes. Base #58 exact `6429be9021533d53d126c80f6138dc727eab5252fedeba20e72d5cb361222a55` (combined sparse-only development candidate). Original #52 `6acb81e5f080e9974755b8b73f50fefdfcfd9af25df47ef99aa7b7cf6c163708` preserved; this carries its admission envelope forward, not its retired dense-format implementation. Isolated draft; no merge, release, public format freeze or minimum-device claim. GEM-022 remains HOLD until its outstanding findings and qualification are addressed on the final combined head.

## Fixed ceilings

| Admission | Original conservative | Proposed development default (expanded) | Explicit workshop-open-horizon |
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
| Exact text routes | 1,024 | 2,048 | 8,192 |
| Text source bytes | 512 KiB | 1 MiB | 4 MiB |
| Text JSON nodes | 65,536 | 131,072 | 524,288 |

The intermediate choice is a proposed development default, not the final measured Reader limit. Historical ADR-003 allocator measurements at 700k nodes exceeded 256 MiB on valid stress families; Lean Shipwright and sparse overrides alter costs but do not establish device safety. Do not make all 700k nodes the default without fresh evidence. All counts are independently enforced; no Cartesian product promise. The old conservative preset remains explicitly selectable. Workshop-experimental retains its old 10 MiB / 700k bytes/nodes and narrow structural counts. CLI names are strict; unrecognized names refuse. Both the CLI and ordinary Core entrypoint select expanded by default on this draft. Explicit exact text route admission follows the selected preset, uses indexed ID validation, preserves 1024 routes per normalized phrase and existing grammar schema, token, reference and work bounds. Arbitrary custom admission does not implicitly select wider text admission. No grammar expansion.

ExecutionBudgets, PersistenceParameters, snapshot nesting/closure/write-set rules and canonical encoding are unchanged. Existing 2 MiB/131072-node sparse save limits and 2000 predicates/256 effects per step, 4000 observation predicates, 256 candidates/action, 64 affordances, 32 KiB observation and 2048 mutable edges remain. Admission changes do not alter profile identity, world digest, deterministic replay or cross-preset restoration of the same admitted world. A large admitted world can still hit runtime budgets; refuse atomically, never silently expand them. No historic goldens or measurement records re-pinned.

## Qualification

Retain original conservative boundaries as explicit tests. Pin expanded defaults; exercise exact source bytes/one-over, CLI selection, two combined cheap declaration shapes, 15000 concepts with only two writable slots, identity/replay/restore, sparse writable-history closure refusal, over-cap entity refusal, large inactive-trigger rollback and large-view observation refusal. Reuse #52 tests adapted only to sole sparse persistence and new default. Test explicit alias route ceilings, last route and flood/byte bounds; existing grammar parity tests retained. Real #58 Errata and existing Secret fixture run in workspace CI. #60 remains on its original stack; separately integrate the latest qualified Last Orders source and compare its full oracle on final sparse Core before claiming the new default solves product parity. No local Rust execution claimed.

Before promoting: incorporate reviewed GEM-022 fixes and measure exact candidate hostile valid/refused parse/compile, retained/session, worst-case restore, combined text sidecar, repeated load/unload and representative native, browser, WASI, Pixel and constrained 3 GB emulator workloads. Report absolute peak and baseline-relative heap/PSS separately, compare old/expanded/horizon same workload, report actual resource consumption and headroom. Full Horizon not a minimum-device promise. Gem independently audits source and results. No test or CI gates waived; all additional failures classified. Owner retains final promotion authority.
