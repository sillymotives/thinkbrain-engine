# ThinkBrain development status

Snapshot: 15 December 2026, M3-CLOSE-001 (Operation Last Bolt) reconciliation. Core is in maintenance mode.
This is a navigation register, not a format contract, merge approval, release declaration or replacement for the roadmap. Always check the actual current branch and CI before acting.

## Merged baseline

- `main`: `b568500d5f6d1f50ead344732c655d3c440628b38746eeae65fcd21ce5418251` (CLEAN-CARGO-001, PR #92, merged). This repository was formerly named `thinkbrain-rust`; links to the old name redirect.
- Milestones M0-M2 and the M3 clean engine integration are merged. Core and the CLI are in maintenance mode: no speculative optimisation, no new limits, no new gameplay primitives, no schema or API freeze.
- Open candidates: READER-001 #93 (new `thinkbrain-text` crate, moves the text adapter out of the CLI) and QUILL-002 #105 (author tooling, stacked on #93; reviewed head `e9c0a760bbc360e13a190317c35b7ae6f5fbe7e350175fc30777b17a198c20ba`). Neither is merged. The register for the closure mission is issue #106.
- Admission profiles: `conservative` (256 KiB / 20,000 nodes) is the default. `workshop-experimental` (10 MiB / 700,000 nodes) is for creator experiments only; execution budgets are identical. This is a pre-existing baseline, not an expansion.
- Commercial adventure content lives in private repositories, not here.
- Closure status is recorded in the M3 Closure Certificate, not here. This file is a navigation register, not a merge approval or release declaration.

## Active lanes and next gates

| Lane | Lead / review | Active candidate | Next step |
| --- | --- | --- | --- |
| M3 closure | Umbral (lead), Gem (independent review), Kai (coordinator); Duncan decides | #93, then #105; Midnight Bakery; The Errata Clerk overlay | Hosted CI is green at both heads (Rust and Platform runs 49636922863, 49636929596, 49636936780, 49636943224). Remaining: close the certificate's stale text, post-merge tree check, Gem's source-audit boundary, then Duncan's closure decision. |
| Reader, Audio, Secret, Studio | Separate workstreams | Not M3 blockers | Do not make these closure requirements without owner approval. |
| Core | Maintenance mode | None | Only demonstrated defects justify changes. |

M3 remains the active product milestone. Core capacity experiments may run in parallel but are not a prerequisite for completing creator features. M4, commercial Reader launch and M7 Open Door remain separately gated.

## Open PR register

> **Historical.** The register and CI notes below pre-date CLEAN-CARGO-001. PRs #33-#61 are superseded by the merged integration (#87, #90, #92) and are kept as evidence only; do not read their heads or run links as live status.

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

1. Complete M3-CLOSE-001: hosted CI at both heads is green (runs 49636922863, 49636929596, 49636936780, 49636943224). Remaining: post-merge tree check, Gem's concurrence and Duncan's closure decision. Note that draft PRs skip the heavy jobs, so use `workflow_dispatch` before any promotion.
2. After integration, stop speculative Core expansion; only demonstrated defects or workload blockers justify new reviewed slices. Classify failures before re-pinning goldens; no automatic capacity increase, compatibility promise or format freeze.
3. Reusable presets (#62, #64), the Midnight Bakery and Stranger's Quill #2 (#105) are part of M3 closure. Only further M3 feature work beyond the completed closure scope needs owner approval before it is made a requirement.
4. Only after an integration candidate is reviewed and promoted, reconcile its now-redundant inputs; keep stacked prerequisites and distinct evidence open until then. Do not delete branches or rewrite history.
5. Maintain this register when dispositions or milestone gates change. A PR being green or closed does not itself authorize a merge, deployment or release.
