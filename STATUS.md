# ThinkBrain development status

Snapshot: 7 December 2026, Clean Slate combined candidate and split-gate update. Operation Dry Dock.
This is a navigation register, not a format contract, merge approval, release declaration or replacement for the roadmap. Always check the actual current branch and CI before acting.

## Merged baseline

- `main`: [0cb4ad73f68e](https://github.com/sillymotives/thinkbrain-rust/commit/0cb4ad73f68ec48f772fdef6b2f460b922e601599eeace8bb02278660723a8ac).
- M0, M1, M2, M3a.0 and M3a.1 are merged. M2 qualification applies to the originally qualified baseline, not every subsequent experimental profile.
- [Grand Consolidation #33](https://github.com/sillymotives/thinkbrain-rust/pull/33) merged at `166fc20e63e7`; [Lean Shipwright #42](https://github.com/sillymotives/thinkbrain-rust/pull/42) followed at the baseline above.
- Core/author exp-0/exp-1 and snapshot exp-1 remain development formats. The proposed sole sparse exp-2 cutover is not yet merged. No public format freeze, Reader release or production-game replacement.
- [Roadmap](docs/ROADMAP.md) defines milestone gates and the proposed finite Clean Slate exit and first-release workload envelope. README/AGENTS and checkpoint correction are authored at `3594deb`; #58's final head adds this roadmap/status reconciliation. No final-head qualification is implied. Do not treat historical candidate statements as live branch status.

## Active lanes and next gates

| Lane | Lead / review | Active candidate | Next step |
| --- | --- | --- | --- |
| Platform qualification | Kai; Gem review | #58 includes #43; #34 distinct earlier probe | Earlier #58 head green; exact final-head hosted Rust/M2a/M2b and WASI required. Physical Pixel, constrained 3 GB emulator and browser memory retention are Reader gates. |
| Core / Clean Slate | Umbral; Gem review | #57 preserved; Core delta `897342d`; combined code/test commit `3594deb` plus final docs | GEM-024: zero Core objections; corrected M-11 heap evidence PASS (static). Final exact-head checks and CLI `play-text` peak remain. Conservative default unchanged; #61 excluded. Maintenance mode after approved integration. |
| Creator Workshop (M3) | Kai; Gem review | #58 integrated Errata/text/checkpoints; #54 records/deductions; #56 journal probe | All three observed heads green independently; reconcile onto qualified Core, address GEM-022 journal findings, complete dialogue, full Errata parity and audited docs/help before Quill #2. |
| Secret / Last Orders | Adventure contributors; independent source review | #60 and prerequisite stack | Continue isolated source-grounded port; preserve remaining parity register and reconcile against qualified Core separately. |
| Independent verification | Gem | Drive Crew Review, GEM-024 | Process HOLD: final exact combined-head CI/WASI, CLI peak and independent GO. Kai and Umbral each state GO; Duncan retains promotion/release authority. |

M3 remains the active product milestone. Core capacity experiments may run in parallel but are not a prerequisite for completing creator features. M4, commercial Reader launch and M7 Open Door remain separately gated.

## Open PR register

Draft register; historical heads are retained for evidence. Short SHAs identify observed heads; the PR links are the live record.

| PR | Head | Role / disposition |
| --- | --- | --- |
| [#34](https://github.com/sillymotives/thinkbrain-rust/pull/34) | `fc245ebbd746` | Exp-1 platform-proof overlay; physical-device evidence outstanding at documented baseline. |
| [#35](https://github.com/sillymotives/thinkbrain-rust/pull/35) | `f1209f179b9e` | Impossible Drink route; incorporated in #48 candidate, retain until successor disposition. |
| [#36](https://github.com/sillymotives/thinkbrain-rust/pull/36) | `18297b443b31` | Last Orders catalogue / stack base. |
| [#37](https://github.com/sillymotives/thinkbrain-rust/pull/37) | `3264d7acb6d8` | Roadmap gates, carried in #53; not yet merged. |
| [#38](https://github.com/sillymotives/thinkbrain-rust/pull/38) | `31f03c7705c7` | Last Orders scenery cohort, stack dependency. |
| [#39](https://github.com/sillymotives/thinkbrain-rust/pull/39) | `915983034000` | Structural admission experiment; retain boundary evidence until reconciled. |
| [#40](https://github.com/sillymotives/thinkbrain-rust/pull/40) | `8f54f1e7354d` | Source-derived Errata, input to #53. |
| [#41](https://github.com/sillymotives/thinkbrain-rust/pull/41) | `267c33f75eff` | Open Horizon admission experiment, input to #52. |
| [#43](https://github.com/sillymotives/thinkbrain-rust/pull/43) | `fef4de7e89f3` | Emulator radio-settle qualification, also in #52/#53. |
| [#44](https://github.com/sillymotives/thinkbrain-rust/pull/44) | `17b633af49b3` | Compositional text sidecar, input to #53. |
| [#45](https://github.com/sillymotives/thinkbrain-rust/pull/45) | `d8ce1a0e9b77` | Creator checkpoints, input to #53; adapt to sole sparse format. |
| [#46](https://github.com/sillymotives/thinkbrain-rust/pull/46) | `225a356ceb69` | Palimpsest v2 prototype; v3 evaluation and sole-format implementation remain distinct. |
| [#48](https://github.com/sillymotives/thinkbrain-rust/pull/48) | `053b8a72dadc` | Integrates scenery and thirst routes; stack dependency. |
| [#49](https://github.com/sillymotives/thinkbrain-rust/pull/49) | `f6d695c41430` | Strict JSON cleanup, also in #52. |
| [#50](https://github.com/sillymotives/thinkbrain-rust/pull/50) | `fa79d150571b` | Permanent beast defeat and sword acquisition, stack dependency. |
| [#51](https://github.com/sillymotives/thinkbrain-rust/pull/51) | `50b0887a420a` | Peaceful beast resolution; Last Orders stack dependency. |
| [#52](https://github.com/sillymotives/thinkbrain-rust/pull/52) | `6acb81e5f080` | Integrated large-world experiment, not a qualified Reader tier. |
| [#53](https://github.com/sillymotives/thinkbrain-rust/pull/53) | `027b30d814b0` | Active integrated creator candidate. |
| [#54](https://github.com/sillymotives/thinkbrain-rust/pull/54) | `aecb4be38724` | Records/deductions candidate, stacked on #53; all three workflows green. |
| [#55](https://github.com/sillymotives/thinkbrain-rust/pull/55) | This documentation draft | Dry Dock status and roadmap proposal, no runtime changes. |
| [#56](https://github.com/sillymotives/thinkbrain-rust/pull/56) | `d154bf7ad4b1` | Journal feasibility probe, stacked on #54; all three workflows green, not a public preset. |
| [#57](https://github.com/sillymotives/thinkbrain-rust/pull/57) | `53ab5e99874c` | Preserved Core-only handoff; author failures resolved in #58. Not for independent merge. |
| [#58](https://github.com/sillymotives/thinkbrain-rust/pull/58) | `3594deb` plus this docs sync; see live head | Combined Core/creator/checkpoint candidate; final qualification pending. |
| [#59](https://github.com/sillymotives/thinkbrain-rust/pull/59) | `0f0aecb97011` | Earned beast names; separate Last Orders draft. |
| [#60](https://github.com/sillymotives/thinkbrain-rust/pull/60) | `ed8171c3ba64` | Boot tenancy dispute; separate Last Orders draft. |
| [#61](https://github.com/sillymotives/thinkbrain-rust/pull/61) | `dc6f8b0eb69f` | Separate expanded admission experiment; proposed default conflicts with owner decision and must not be integrated as drafted. New profiles are absent from #58. |

Observed exact-head CI evidence, not a guarantee about future heads or rebases:

- #43: Rust, M2a and M2b green ([Landfall](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47670291886)).
- #52: [Rust](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47697887112), [M2a](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47697887000), [M2b](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47697887050) green; no large-world device qualification claim.
- #53: [Rust](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47699860548), [M2a](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47699860560), [M2b](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47699860686) green.
- #54: [Rust](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47705538925), [M2a](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47705539010) and [M2b](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47705538942) green after corrections.
- #56: [Rust](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47705987956), [M2a](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47705988045) and [M2b](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47705987957) green.
- #58: [Rust](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47706694341), [M2a](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47706694402) and [M2b](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47706694343) green. Historical `6429be902153` results only. GEM-024 independently closes M-03/M-08 and accepts corrected Core heap evidence; do not borrow these runs for the final combined head.
- #51: [Rust](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47699682544), [M2a](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47699682525), [M2b](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47699682750) green, on its own stack.
- #45 and #46 earlier Landfall runs failed the emulator Wi-Fi assertion. Their original green Rust/M2a/browser/APK results are not substitutes for a new combined exact-head gate.

## Historical disposition (Dry Dock)

Sixteen PRs closed as incorporated or superseded, not independently merged: #15, #17, #18, #19, #20, #21, #22, #23, #24, #25, #26, #27, #28, #29, #30, #31. The original branches, commits and review discussions remain preserved. Every closure has an exact-head disposition comment. Four heads (#19/#20/#25/#29) are ancestors of main; #31's 20 changed paths and #28's three changed paths match main by blob and mode. Other inputs were reconciled or superseded as documented in the closure comments and [Grand Consolidation register](docs/GRAND-CONSOLIDATION.md). #15's separate diagnostic script and #27's obsolete phase-counter experiment remain historical evidence, not incorporated features. Related issue #16 remains separate.

## Next owner decisions and working practice

1. Finish the finite GEM-024 process gate on #58: exact combined-head hosted CI (including instrumented Core), WASI, release guard and CLI `play-text` peak; mirror exact evidence and obtain Gem, Umbral and Kai GO before Duncan's approval. #58 already carries #53 including #43/#45/#40/#44 and #37; avoid double-applying. Physical Pixel and constrained 3 GB emulator, actual browser memory and default-limit qualification move to the Reader gate. No expanded default or public format freeze.
2. After integration, stop speculative Core expansion; only demonstrated defects or workload blockers justify new reviewed slices. Classify failures before re-pinning goldens; no automatic capacity increase, compatibility promise or format freeze.
3. Finish M3 reusable presets, bounded history, full Errata parity and independent Stranger's Quill #2. Author-facing docs/help must be reviewed before Quill.
4. Only after an integration candidate is reviewed and promoted, reconcile its now-redundant inputs; keep stacked prerequisites and distinct evidence open until then. Do not delete branches or rewrite history.
5. Maintain this register when dispositions or milestone gates change. A PR being green or closed does not itself authorize a merge, deployment or release.
