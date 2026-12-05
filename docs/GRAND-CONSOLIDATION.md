# Operation Grand Consolidation

**Status: 5 December 2026.** Owner authorised starting consolidation and splitting the work. Draft candidate work only; do not merge main, release, deploy, freeze a schema or start another gated product milestone without separate owner approval. Main remains M3a.1 at `0c5090334b0e138f534cbaffa71c5d1107ad2ef75c9b54ec0a1be7604afc8fc0`. M0/M1/M2 and M3a.0/1 merged; experiments are not merged features.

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
