# HOMECOMING-004: the final binding

**Lead:** Umbral. **Coordination:** Anti. **Independent reviewer:** Gem. **Date:** 10 December 2026.
**Branch:** `homecoming/004-final-binding`, one unified M3 Workshop candidate. Both input heads are preserved untouched.
**Oracle:** `sillymotives/think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233`.

## 1. Reconciliation

| Input | Full commit id |
| --- | --- |
| #84 HOMECOMING-001, the completed manuscript | `7edced8e94edfa566a9c75994afef4f952c2cb9a61abd90011fcb0c1d8c8362c` |
| #83 HOMECOMING-002, the open workshop | `1bb95d375d6b8b0a19cb67b40ec22844ea51f5fc517a2552fc9969b0f7690a3c` |

#83 is stacked on #81, which #84 already contains, so the merge (`604a2d7`) brings only #83's five commits and its bundle document. It holds `main` at `d2845bd` and the Errata stack (#68 → #70 → #71 → #75 → #76 → #78 → #79). It also holds the Babel stack (#73 → #77 → #81) and #83. Core is unchanged.

**Resolutions.** Anti's sign-off is requested on each:

| Where | Conflict | Resolution |
| --- | --- | --- |
| `text/scribe.rs`, `CompiledReads::compile` | #83's `ReadStats` vs #84's local `compiled_count`; T3's shared `declared_order` Arc | `ReadStats` replaces the local counter (same `MAX_COMPILED_READS` check). T3's single shared Arc is kept. T3's `section_separators` limit now returns #83's `TextCompileError` at `$.reads[i].section_separators`, not a bare string. |
| `author.rs`, `Preset::kind_name` | Not textual: #83's new match did not cover T3's `RecordDesk` and failed to compile | `RecordDesk(_) => "record_desk"`. `compile --report` now attributes `desk (record_desk)`: 7 declarations, 44,342 B, 19.4% of Errata's world. |
| `docs/M3A2-RECORDS-DEDUCTIONS.md` | #83's `--list-actions` pointer vs T1's rewritten records section | Pointer added to T1's generated-IDs sentence. T1's semantics table is kept; it supersedes the older paragraph #83 carried. |
| Grammar factoring regression | None: `errata_factored_grammar_preserves_observed_resolution` passes unchanged after the merge | — |

Two documentation gaps came from the merge itself and are fixed. Both are in Anti's guide, and #83 predates T3:
- the preset table now lists `record_desk`;
- the spatial preset's composition limit is stated (T6 row C3).

## 2. The tightened examination

### Classifier

`tools/errata/residuals.py` now classifies every mismatching row of both `explore.py` and `branchcov.py`. A row is accepted only when every difference is one of these transformations; otherwise it is "unexplained":
- **you-see-order:** a block of `You see: <story item>.` lines in the same positions, with the same lines and multiplicity.
- **inventory-order:** the same, for `- <item>` lines under `You are carrying:`.
- **notebook-order:** the same, for notebook entries (`<title>: <summary>` of story deduction pairs).
- **list-order:** one framed list line (`Carrying:`, `Visible here:`, `Pending drafts:`, `Multiple drafts are pending (…)`) whose members are the same multiset of story names.
- **help-exit-suffix:** in help responses only, `Exits:` entries identical except Python's ` -> <story room>`, ` [blocked]`, or both.

Line counts must be equal, and every other line must be identical in place.

**Removed:** the old classifier accepted any help output. It deleted `You see:` lines before comparing, sorted punctuation-split fragments of any line, and accepted whole-line permutations, any of which could hide missing or added narrative.

`tools/errata/test_residuals.py` (6 tests) shows each class on its real shape. It then requires every alteration to come out unexplained:
- hand-written ones: a missing or extra object, changed multiplicity, a reordered or altered narrative line, a moved header, a non-room or undocumented exit suffix, exit suffixes outside help;
- systematic ones: every single-line deletion, duplication, one-character change and appended text on each accepted shape, over 100 alterations.

`union_coverage.py` now fails on any unexplained row in either harness.

**Result:** the same 1,159 exploration rows and 94 branch-coverage rows as before, all in accepted classes, none unexplained. The stricter rules found no hidden defect.

### Cross-reference precedence

`homecoming.py` now follows `deductionist.handle_command`:
1. usage for an empty or one-word body;
2. the right operand is recognised before the left operand's access is checked;
3. an unrecognised operand is named, left before right, without the connector.

It relies on two Errata facts and refuses to generate if either stops holding: records are always accessible, and each item has one spelling.

Outcome on a 43-command probe grid, with the folio uncarried and then carried: 39 cases match Python. All 4 failures are the two forms below, each probed before and after taking the folio:

| Case | Before | Now |
| --- | --- | --- |
| Uncarried left, invalid right (`xref folio with zzz`) | wrong operand named | exact |
| #84's `{*conn}` swallowing words (`xref folio with junk map`) | wrong | exact (my #84 regression, fixed) |
| Unrecognised left before a connector (`xref zzz with folio`) | "Nothing interesting happens." | exact |
| Bare alias or one recognised word (`xref`, `xref folio`) | "Nothing interesting happens." | exact (usage line) |
| One unknown word (`xref zzz`) | "Nothing interesting happens." | **unchanged**: needs a one-word capture |
| Unknown left without a connector (`xref zzz folio`) | "Nothing interesting happens." | **unchanged**: needs a one-word capture |

The last two need a capability the text layer lacks: a capture of exactly one word. That gap is reported as P3 in [M3-FOLLOWUP-PROPOSALS](M3-FOLLOWUP-PROPOSALS.md), not accepted. No battery or exploration session issues these forms.

The cost is 453 of 512 compiled diagnostics, up from 398.

## 3. T6

All 17 rows are executed and closed: 15 pass, and 2 are closed by decision (A4 and C2, with their longer-term forms recorded for approval). Row-by-row evidence is in [T6-ACCEPTANCE-CHECKLIST](T6-ACCEPTANCE-CHECKLIST.md).

Anti's creator tools work on the final Errata fixtures:

| Tool | Result on Errata |
| --- | --- |
| `--list-actions` | 48 actions, each with its owner |
| `--report` | 87.4% of S, attributed by preset and view |
| `check-text` | 453/512 diagnostics, 6/64 capture-first |

All 12 broken sidecars report exact JSON paths through `check-text`, while `play-text` stays generic. The workshop guide's quickstart runs verbatim to "The adventure has ended." The author example runs 7/7 blocks.

## 4. Final qualification

Section 6 of the PR records the exact head, and every figure here is re-checked on it.

| Check | Result |
| --- | --- |
| Workspace | `cargo fmt --check` clean; `cargo clippy --workspace --all-targets --locked -D warnings` clean; `cargo test --workspace --locked` **303 passed, 0 failed, 2 ignored** |
| Core, default / instrumented (`athenaeum-instrument`, local only: no hosted job runs it) | 168 / 173 passed, 0 failed, 1 ignored each; instrumented examples build |
| Corpus, probes, T5 differential | **124/124, 17/17, 634/634** |
| Branch coverage | 27,381 of 27,475 comparisons; 162/162 exercised branches exact; 94 rows, all inventory-order |
| Exploration, 400 sessions × 200 commands | 78,884 of 80,043 exact; 1,159 rows: 540 you-see-order, 199 list-order, 173 inventory-order, 154 help-exit-suffix + list-order, 63 help-exit-suffix, 30 notebook-order; **0 unexplained** |
| Story branches | **192/196 exact**; the 4 others proven dead in Python (`target_blocks` ending in an unconditional replace) |
| Save/restore at every step, rollback and journal, read-only purity, hidden state | pass (`errata_t5_tests`, `errata_homecoming_tests`) |
| Classifier regressions | `test_residuals.py` 6/6 |
| Functional WASI (local, wasmtime 48.0.11, archive checksum verified) | `verify-wasi.sh` all checks; native/WASI Errata parity via `wasi_parity.py` (section 6) |
| Hosted platform workflows | exact head, section 6 |
| Author example | `verify_author_example.sh` 7/7 |

### Remaining discrepancies

Each class is counted separately; none is new.

| Class | Rows (explore / branchcov) | Status |
| --- | --- | --- |
| Object, inventory, notebook and list order | 942 / 94 | Accepted T3 residual: Rust keeps no acquisition or discovery history |
| Help exit suffixes | 217 / 0 | Accepted T3 residual: Rust keeps no visited-room memory |
| One unknown word, or an unknown left operand without a connector, in a cross-reference | 0 / 0 (outside both batteries) | **Reported, not accepted**: needs a one-word capture (P3) |

The 942 order rows combine 540 you-see-order, 199 list-order, 173 inventory-order and 30 notebook-order. The 217 help rows include 154 that also contain a list-order line.

## 5. Core memory evidence against the development gate

The gate (ROADMAP, Clean Slate) retains two Core-specific items:
- the M-11 counting-allocator record;
- the combined CLI `play-text` peak.

Its moved items (Pixel, constrained 3 GB emulator, browser WASM pages) belong to the Reader gate and are not claimed here.

**M-11.** The record (`docs/m11/M11-HEAP.md`, branch `m11-measure`, last commit `419ab7e`) measures synthetic families on #61's candidate, which differs from this one. Its own "Not measured" list names the combined text sidecar and CLI `play-text` path, and Errata. It is not on this branch and has not been re-run here.

**Measured now** for the outstanding `play-text` item, on the candidate's release CLI with Errata:
- heap only, glibc malloc high-water mark via an `LD_PRELOAD` counting shim (`malloc_usable_size`);
- x86-64 Linux sandbox;
- three runs each, all byte-identical.

| CLI path (Errata) | Peak heap |
| --- | --- |
| `validate world.json` (Core compile) | 2.36 MB |
| `compile author.json --emit-core` (lowering) | 6.11 MB |
| `check-text author.json --aliases grammar.json` | 6.11 MB |
| `play-text` start and quit | **4.57 MB** |
| `play-text`, longest walkthrough (38 commands) or a 201-command exploration session | 4.57 MB |
| `checkpoint` save; restore and step (797-byte save) | 4.57 MB |
| Rejected: invalid sidecar / truncated world JSON / world 1 byte over 256 KiB | 4.57 / 1.47 / 0.53 MB |
| T5 (#79) for comparison: `validate` / `play-text` start or walkthrough | 2.36 / 4.12 MB |

The peak comes from startup and does not grow with play. The +0.45 MB over T5 is the larger sidecar (97 KB → 156 KB).

**Still missing for the gate:**
- a counting-allocator (M-11 harness) run on this exact candidate, with Errata and the session and sparse-restore phases measured in-process (the shim gives whole-process peaks, not per-phase retained heap);
- any WASM memory measurement. wasm32-wasip1 evidence here is functional only.

Neither needs a Core change. Adding the M-11 harness to this branch, or re-running it from `m11-measure` against this head, is a decision for Kai and Umbral.

## 6. Handover

- **Draft PR:** see the PR description for its number, head, hosted run ids and native/WASI parity counts.
- **Gem bundle:** Drive, ThinkBrain-Crew, HOMECOMING folder, subfolder for this PR.
- **Recommendation:** **GO for Gem's review and for Stranger's Quill II preparation.** **HOLD on promotion** until:
  - Anti signs off the section 1 resolutions;
  - Gem reviews;
  - the section 5 memory items are closed or explicitly waived by the owner;
  - the owner decides promotion.

### Remaining M3 blockers

1. Anti's explicit sign-off: the section 1 resolutions; the HOMECOMING-001 Scribe merge and factoring-test change, if not yet given; the `schema_version` message nit (A1).
2. Gem's reviews of #76–#84 and this PR.
3. Core memory: an M-11 counting-allocator run on this candidate, or the owner's waiver for the development gate.
4. Crew decisions: accept the order and suffix residuals as gameplay-equivalent; approve or decline P1–P3.
5. Stranger's Quill II: an independent author, an explicit launch decision, and fixes reviewed before M3 exit.
6. Owner: promotion sequencing to `main`. No merge, tag, release or format freeze has been made.
