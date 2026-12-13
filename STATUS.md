# ThinkBrain development status

Snapshot: 7 December 2026, after Clean Slate (#58) and the M3a.2 records/journal, JSON maintenance and Sounding Line brackets (#62, #64, #65, #66) merged. Core is in maintenance mode; the active milestone is M3, the Creator Workshop.
This is a navigation register, not a format contract, merge approval, release declaration or replacement for the roadmap. Always check the actual current branch and CI before acting.

## Merged baseline

- `main`: [06e76e508dc4](https://github.com/sillymotives/thinkbrain-rust/commit/06e76e508dc4f9f658767fce8aca18c2d7d0ed409b62cbbea0dbb398131e6aa2), Clean Slate [#58](https://github.com/sillymotives/thinkbrain-rust/pull/58), merged 7 December 2026. Hosted checks on that commit: [Rust](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47811533304), [M2a](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47811533188), [M2b](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47811533180) green.
- `main`: [d2845bd7ad2e](https://github.com/sillymotives/thinkbrain-rust/commit/d2845bd7ad2e5cb3ccc5100bae2e55e9f934673008ab7edb45c622c4c6fa8180) after owner-approved merges of #62, #64, #65 and #66 (Gem GO, GEM-030), 7 December 2026. Post-merge hosted checks on that commit: [Rust](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47878109172), [M2a](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47878109397), [M2b](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47878109402) green (all six jobs).
- M0, M1 and M2 are complete. In M3: M3a.0 design, M3a.1 spatial authoring, the compositional text adapter (#44), creator checkpoints (#45) and the source-derived Errata fixture (#40) are merged (the last three via #58), as are reusable records/deductions (#62) and the history journal preset with host-side Python turn mapping (#64).
- Core and author exp-1 are the only admitted development formats; `thinkbrain-snapshot-exp-2` (sparse) is the sole save format. Exp-0 and snapshot exp-1 are retired. No public format freeze, Reader release or production-game replacement.
- **Core maintenance mode.** Only demonstrated correctness/security defects or genuinely blocked representative workloads justify new Core slices. Creator and game work use existing engine capabilities. #65 is the one owner-approved maintenance exception so far (a performance tidy, not a behaviour change).

## World tiers

Admission tiers describe how large a world the engine will accept. They are admission-only: every tier uses the same execution budgets, persistence parameters and execution profile id (`4d27100c1973…`). See [ROADMAP](docs/ROADMAP.md#world-tiers-s-n-l-xl-xxl).

| Tier | Meaning | Status |
| --- | --- | --- |
| S | Conservative admission, `Limits::default()` | Default and regression reference. Not yet a qualified public device tier. |
| N | Provisional expanded development envelope (owner decision, 7 Dec) | Opt-in via #61 (not yet merged); used to finish Secret. Not a qualified public device tier. |
| L, XL, XXL | Larger envelopes | Deferred until real workloads justify them. Not defined. |

## Active lanes and next gates

| Lane | Lead / review | Active candidate | Next step |
| --- | --- | --- | --- |
| Records, history, complete Errata (M3a.2) | Umbral; Gem review | Errata re-authoring (next) | #62 and #64 merged. Next: Errata re-authoring onto records + journal with Errata's own Python history trace (folding in GEM-030's #64 follow-ups), then supplemental Errata parity. |
| Dialogue (M3a.3) and Secret (M5a, parallel) | Kai; Gem review | #59–#61 stack | Finish Secret's interaction catalogue and dialogue under tier N (opt-in). |
| Independent verification and authoring qualification | Gem | #63 re-check, Secret drafts | Re-check #63's fixes; review the Secret stack; prepare authoring qualification for Stranger's Quill II. |
| Core | Umbral (maintenance) | none | Review #61's Core-side limits only; rerun Stage 0 harnesses on request. No speculative Core work. |
| Platform | Kai; Gem review | none active | M2a/M2b are regression gates. Pixel, constrained 3 GB emulator and browser memory are Reader (M4) gates. |

## What remains in M3

| Component | Status |
| --- | --- |
| Spatial authoring | Merged |
| Compositional text adapter | Merged |
| Creator checkpoints | Merged |
| Records and deductions | Merged (#62) |
| History journal | Preset with Python turn mapping merged (#64); Errata's own history trace outstanding |
| Dialogue presets | Outstanding |
| Complete Errata parity | Partial |
| Stranger's Quill II | Outstanding |

## Open PR register

Draft register; historical heads are retained for evidence. Short SHAs identify observed heads; the PR links are the live record. Superseded PRs are **not** closed by this register: disposition is coordinated with Kai.

| PR | Head | Role / disposition |
| --- | --- | --- |
| [#34](https://github.com/sillymotives/thinkbrain-rust/pull/34) | `fc245ebbd746` | Exp-1 platform-proof overlay on the historical consolidation base. Exp-1 is retired on `main`; disposition with Kai. |
| [#35](https://github.com/sillymotives/thinkbrain-rust/pull/35) | `f1209f179b9e` | Impossible Drink route; incorporated in #48 stack, retain until successor disposition. |
| [#36](https://github.com/sillymotives/thinkbrain-rust/pull/36) | `18297b443b31` | Last Orders catalogue / stack base. |
| [#37](https://github.com/sillymotives/thinkbrain-rust/pull/37) | `3264d7acb6d8` | Roadmap gates; content carried by #53 and #58 onto `main`. Disposition with Kai. |
| [#38](https://github.com/sillymotives/thinkbrain-rust/pull/38) | `31f03c7705c7` | Last Orders scenery cohort, stack dependency. |
| [#39](https://github.com/sillymotives/thinkbrain-rust/pull/39) | `915983034000` | Structural admission experiment; boundary evidence, superseded in direction by #61. |
| [#40](https://github.com/sillymotives/thinkbrain-rust/pull/40) | `8f54f1e7354d` | Source-derived Errata, carried by #53 and merged via #58. Disposition with Kai. |
| [#41](https://github.com/sillymotives/thinkbrain-rust/pull/41) | `267c33f75eff` | Open Horizon admission experiment, input to #52/#61. |
| [#43](https://github.com/sillymotives/thinkbrain-rust/pull/43) | `fef4de7e89f3` | Emulator radio-settle qualification, merged via #58. Disposition with Kai. |
| [#44](https://github.com/sillymotives/thinkbrain-rust/pull/44) | `17b633af49b3` | Compositional text sidecar, merged via #58. Disposition with Kai. |
| [#45](https://github.com/sillymotives/thinkbrain-rust/pull/45) | `d8ce1a0e9b77` | Creator checkpoints, merged via #58 (adapted to sparse format). Disposition with Kai. |
| [#48](https://github.com/sillymotives/thinkbrain-rust/pull/48) | `053b8a72dadc` | Integrates scenery and thirst routes; Last Orders stack dependency. |
| [#49](https://github.com/sillymotives/thinkbrain-rust/pull/49) | `f6d695c41430` | Strict JSON cleanup, also in #52. |
| [#50](https://github.com/sillymotives/thinkbrain-rust/pull/50) | `fa79d150571b` | Permanent beast defeat and sword acquisition, stack dependency. |
| [#51](https://github.com/sillymotives/thinkbrain-rust/pull/51) | `50b0887a420a` | Peaceful beast resolution; Last Orders stack dependency. |
| [#52](https://github.com/sillymotives/thinkbrain-rust/pull/52) | `6acb81e5f080` | Integrated large-world experiment, not a qualified Reader tier. |
| [#53](https://github.com/sillymotives/thinkbrain-rust/pull/53) | `027b30d814b0` | Integration candidate; its creator content reached `main` via #58. Appears superseded; disposition with Kai. |
| [#54](https://github.com/sillymotives/thinkbrain-rust/pull/54) | `aecb4be38724` | Records/deductions, stacked on #53. Preserved; reconciled onto `main` in #62. |
| [#55](https://github.com/sillymotives/thinkbrain-rust/pull/55) | `fae39913d0b6` | Dry Dock docs; its STATUS/ROADMAP content reached `main` via #58 (only an older AGENTS.md diff remains). Disposition with Kai; this refresh supersedes it in content. |
| [#56](https://github.com/sillymotives/thinkbrain-rust/pull/56) | `d154bf7ad4b1` | Journal feasibility probe, stacked on #54. Preserved; reconciled onto `main` in #62. |
| [#59](https://github.com/sillymotives/thinkbrain-rust/pull/59) | `0f0aecb97011` | Earned beast names; Last Orders draft. |
| [#60](https://github.com/sillymotives/thinkbrain-rust/pull/60) | `b14df05d236e` | Boot tenancy dispute; Last Orders draft on the #61 branch (tier N). |
| [#61](https://github.com/sillymotives/thinkbrain-rust/pull/61) | `648de320aff8` | Opt-in expanded admission (tier N) reconciled onto `main` @ `06e76e5`; default stays conservative. Not yet merged. |
| [#62](https://github.com/sillymotives/thinkbrain-rust/pull/62) | merged `0e8d7b3643c9` | M3a.2 records/deductions + journal probe reconciled onto `main`. Merged 7 Dec (owner-approved, Gem GO). |
| [#63](https://github.com/sillymotives/thinkbrain-rust/pull/63) | this documentation draft | Post-Clean Slate status refresh and S/N/L/XL/XXL tiers; docs only. |
| [#64](https://github.com/sillymotives/thinkbrain-rust/pull/64) | merged `83845eee732d` | M3a.2b history journal preset with Python turn-mapping parity. Merged 7 Dec (owner-approved, Gem GO); GEM-030 follow-ups go in the Errata PR. |
| [#65](https://github.com/sillymotives/thinkbrain-rust/pull/65) | merged `d3de2cc45925` | Core maintenance exception (owner-approved): strict JSON skips the redundant duplicate sort for objects of ≤16 keys. Recovers #49 (preserved). Merged 7 Dec. |
| [#66](https://github.com/sillymotives/thinkbrain-rust/pull/66) | merged `d2845bd7ad2e` | Sounding Line: #39's nine structural-cap brackets; dense 549/550 test dropped. Recovers #39 (preserved). Merged 7 Dec. |

Closed since the previous snapshot: #46 and #57, which GitHub marked merged when #58 landed because their commits are contained in it. Observed exact-head CI for earlier drafts is in their PR pages; a green earlier head does not carry over to a rebase.

## Historical disposition (Dry Dock)

Sixteen PRs closed as incorporated or superseded, not independently merged: #15, #17, #18, #19, #20, #21, #22, #23, #24, #25, #26, #27, #28, #29, #30, #31. The original branches, commits and review discussions remain preserved. Every closure has an exact-head disposition comment. Four heads (#19/#20/#25/#29) are ancestors of main; #31's 20 changed paths and #28's three changed paths match main by blob and mode. Other inputs were reconciled or superseded as documented in the closure comments and [Grand Consolidation register](docs/GRAND-CONSOLIDATION.md). #15's separate diagnostic script and #27's obsolete phase-counter experiment remain historical evidence, not incorporated features. Related issue #16 remains separate.

## Next owner decisions and working practice

1. Gem re-checks #63; agree with Kai the disposition of #39, #49, #53, #54, #55, #56 and the #58 inputs (their content is now on `main`). Preserve branches and history.
2. Review and decide #61 (tier N, opt-in). The default stays S.
3. Finish M3: records and history (Umbral), dialogue (Kai), complete Errata parity, audited author docs/help, then Stranger's Quill II.
4. Keep Core in maintenance mode; capacity or profile changes need a measured bottleneck, a workload and an owner decision.
5. Maintain this register when dispositions or milestone gates change. A PR being green or closed does not itself authorize a merge, deployment or release.
