# Operation Grand Consolidation

**Status: historical integration register, updated 6 December 2026.** Grand Consolidation #33 is merged at `166fc20e63e7571c2882d251fff2330cc72337afacc604778d721b57ddbdfd2a`; Lean Shipwright #42 followed at `0cb4ad73f68ec48f772fdef6b2f460b922e601599eeace8bb02278660723a8ac`. The mission, input statuses and gates below are retained as historical evidence from 5 December, not active instructions to reapply those inputs. Continue from the actual main in the separate [M3 creator integration](M3-CREATOR-INTEGRATION.md); capacity and Clean Slate review remain separate. No branch closure, promotion, public freeze or release authorized by this reconciliation.

## Parallel work, one integration boundary

| Owner | Work | Handoff |
|---|---|---|
| Umbral | Core consolidation candidate, isolated branch from PR #29 | Exact commit, changed files, semantics/profile decisions, local gates and remaining blockers |
| Kai | Adventure/text staging, qualification register, roadmap and cross-branch review | PR #30 content baseline, reviewed source mapping and integration acceptance |
| Gem (optional independent reviewer) | Focused review of changed contracts and tests | Concrete defects and source references; no duplicate implementation |
| Owner | Integration/merge and release decisions | Approve only a named exact candidate after evidence |

### Umbral: immediate mission

1. Start an isolated `integration/grand-consolidation-core` branch from PR #29 `e301bb5c79068934903100277123f1b44b8a12c476b267da3875d6eb480e5b38`. It already descends from Ballast #19, Athenaeum #20/#25 and shared-rule design. Do not independently reapply those commits.
2. Reconcile the **relation-integrity implementation** from #15's original code-only head `90d0825f28d622a9c0687306ba10b8d7e02ce8bcf581c8554987c81a2839b669`, adapting compiler/session edits to sparse state and iterative effects. Preserve the regression suite. Do not bring in unrelated diagnostic changes. Address GEM-010's missed trigger-refusal assertion and operand-budget coverage. Record WASI thread-test portability, not an engine failure.
3. Review GEM-008 findings: mutable action definition cloning, mixed-kind property bounds and indexed-neighbour work accounting. Fix genuine correctness or unmetered-work issues in separately reviewable commits; defer optional optimization unless measured. Establish conservative default admission/execution/persistence identities; keep experimental capacity profiles distinct. No title-specific logic, artificial partitions, new dependencies or speculative subsystems.
4. Demonstrate the resulting Core against existing six worlds and new exp-1 dance/thirst fixtures, exact regressions, replay/restore/rollback and matched limits. Document dual-schema oracle boundary; no claim of public compatibility. Run fmt, clippy and workspace tests in both applicable feature sets. Return a draft and exact HEAD evidence. Do not stall on emulator infrastructure; record platform evidence and outstanding checks honestly. Full platform qualification is still a promotion gate, not a prerequisite to continuing isolated implementation.

### Kai: immediate mission

PR #30 (`integration/grand-consolidation-content`, `dbd6ad1bfd7f7607f1e7afa186c1f603a84bc096e591b9692b12cc151f65a88c`) stages #26's exact two text-capacity files and #28's exact three interaction inventory files on corrected #24. All five blobs verified; no Core edits. Next compare the Core candidate against creator CLI and authoring contracts, then bring the staged adventure/adapter changes onto that candidate. Preserve #17 discovery tests, #18–24 pilot progression, #28 inventory ordering; resolve resource-profile and schema assumptions explicitly. Do not import obsolete redundant phase state from #27; #29's single-counter fixture is candidate evidence, not complete production parity. Full Secret LO-004 onward, response tables/grammar, ledger/profile, Errata records/deductions and dialogue remain separate work. Only bring over what is justified by source and tests.

## Source and disposition register

| PR | Input/status | Disposition |
|---|---|---|
| #15 | original relation fix 90d0825 | Required correctness reconciliation; diagnostics parked |
| #17 | f0492a8 | Preserve discovery and external text tests |
| #18 | 56e2a82 | Preserve five-room pilot ancestor |
| #19 | faf29fe | Candidate resource/snapshot policy via #29 ancestry |
| #20 | f2a34f7 | Historical measurement evidence via ancestry |
| #21 | Open Door docs | Preserve gated MCP and untrusted-world isolation objective |
| #22 | c0837c8 | Metadata/presentation ancestor |
| #23 | aec377b | Commerce/map/chai ancestor |
| #24 | 2e570e6 | Corrected dance pilot, parent of #30 |
| #25 | c43354d | Sparse-state/index candidate via #29 ancestry |
| #26 | 0411b2d | Exact text files staged in #30; not qualified default limits |
| #27 | ae99a91 | Retain experiment; candidate replacement in #29, no premature closure |
| #28 | a5911bd | Exact inventory files staged in #30 |
| #29 | e301bb5 | Core candidate starting point; Rust and M2a green at checked head, M2b pending at review |
| #30 | dbd6ad1 | Content staging; CI pending at creation |

Full input hashes are in PRs, crew log and source documents. Keep original branches/PRs as evidence; only close or supersede after the unified candidate has been reviewed and approved. No rewriting history. No commitment to previous experimental schemas if they obstruct a clean solution; preserve actual safety, intent and source behavior. No arbitrary increases to limits.

## Exit

One reproducible integration candidate with no unresolved correctness regression, coherent profiles and authoring boundaries, exact-head CI and honest device qualification status, and a clear record of what remains experimental. Review before main promotion. Resume separately gated M3a.2 after consolidation approval. Existing Python deployments and saves untouched; M4, M5 and commercial launch gates unchanged. The crew may progress on independent work while infrastructure qualification remains open.

## Combined candidate handover (5 December 2026)

Both lanes delivered. Core source is [PR #32 at exact head](https://github.com/sillymotives/thinkbrain-rust/tree/9ae6a84fbb3b453c76b55617d0ed90c0ee8060abd6a431cdbabc3666c064a66f); creator source is [PR #31 at exact head](https://github.com/sillymotives/thinkbrain-rust/tree/51e3f15e9104d1ffaaa81c85e13927f512380d4b4048ddb14e900f7e89989cd8). Their common parent is `e301bb5c79068934903100277123f1b44b8a12c476b267da3875d6eb480e5b38`. The 20 creator changed paths are disjoint from the nine Core changed paths. Transferred creator files verbatim by Git blob and mode onto #32's tree; no changes to Core code, execution profiles or limits. The roadmap/README/AGENTS and this register derive from [PR #21 at exact head](https://github.com/sillymotives/thinkbrain-rust/tree/589939f6ba64246bf9a924d4ed49a14ffa6e0843499cbbced3409b0612d197c2) with candidate schema/status wording reconciled to Ballast and shared rules. These are integrated draft documentation, not changes to main.

| Input | Exact-head observed CI before combination |
|---|---|
| Core #32 | [Rust pass](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47545119589), [M2a pass](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47545119553), [M2b failed emulator step](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47545119558); browser-persistent and android-apk jobs passed |
| Creator #31 | [Rust pass](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47544923725), [M2a pass](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47544923781), [M2b failed emulator step](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47544923742); browser-persistent and android-apk jobs passed |

These successes belong to the input commits, not the combined head. Umbral reports 134 default / 139 instrumented workspace tests, Core WASI success and byte-identical baseline CLI replays. Kai's preview preserves all existing adventure tests and uses explicit author exp-1 for Last Orders, reducing authored bytes 158636 to 136635 through three shared blocks; structural reverse expansion matches the original. No claim of full Python parity, measured integrated memory, or browser/Android exp-1 coverage. The core literal-bound intersection is an intentional conservative validation tightening; relation endpoint validation also deliberately refuses previously invalid clears. Both remain subject to independent review. No new runtime dependency, arbitrary capacity increase, speculative response-table subsystem, or redundant thirst phases.

The next gate is the combined branch's exact-head Rust CI and targeted review. Keep the offline platform gate and report actual results, but do not spend the next development cycle chasing emulator infrastructure. Final physical/browser qualification of new exp-1 capabilities is still outstanding. If an isolated source change is needed, preserve original input history. #15, #17–26, #28–32 and the superseded #27 experiment remain open/preserved until the owner approves a disposition. No premature merge, branch closure, format freeze, release or production change. After candidate review, ask the owner to approve promotion and return to M3a.2.
