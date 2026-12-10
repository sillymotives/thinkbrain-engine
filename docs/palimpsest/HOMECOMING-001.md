# HOMECOMING-001: the completed manuscript

**Lead:** Umbral. **Coordination:** Anti, Kai. **Independent reviewer:** Gem. **Date:** 10 December 2026.
**Branch:** `errata/homecoming-001-candidate`, an isolated integration candidate. No reviewed or review-pending branch was changed.
**Oracle:** `sillymotives/think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233`.

## 1. What the candidate is

| Input | Full commit id | Verified |
| --- | --- | --- |
| Errata T5 #79 (`errata/palimpsest-002-t5`) | `37a2786e520fe227778fe900bfd863ca4e6c9322ffe366d78c24ec3b4c32edc0` | `git rev-parse` on the fetched PR head before starting |
| BABEL-004 #81 (`feat/babel-004-common-tongue`) | `8570418d4aac1e5dc0a5bbdb81b81e7cbb08a4bc83a860102565d16da25d56f7` | as above |
| Merge base (#73 head) | `8df1948ccb866c5728f2e1f400703e123874876e5290a9f0c32d76914357fe84` | `git merge-base` |

The candidate therefore holds:
- `main` at `d2845bd`;
- the Errata stack: #68 → #70 → #71 → #75 → #76 → #78 → #79;
- the Babel stack: #73 → #77 → #81.

It does not hold #61, #69, #72 or #74. Three commits are new:

1. **Merge of #81 into #79.** It had two textual conflicts, both resolved by keeping both sides:
   - `text/scribe.rs`, inline entity lists: T3's per-section `separator` is kept with #81's `show_section_titles.unwrap_or(true)` guard;
   - `docs/TEXT-ADAPTER-EXP1.md`: both paragraphs are kept.

   There are no other hand edits. The Scribe resolution needs Anti's sign-off.
2. **The Errata integration** (`tools/errata/homecoming.py` and the regenerated fixtures), plus tests and harness changes (section 2).
3. **Documentation:** this report, the [author example](ERRATA-AUTHOR-EXAMPLE.md) and the [T6 checklist](T6-ACCEPTANCE-CHECKLIST.md).

Core is untouched (`crates/thinkbrain-core` has no diff against either parent). No admission tier, limit or budget changed.

## 2. The six BABEL-004 capabilities in Errata's data

`tools/errata/homecoming.py` is applied to the T4 fixtures. Like `t4.py`, it derives every line from the frozen story or from Python's fixed responses. `fixtures/errata/world.json` is re-lowered from `author.json`, and the drift test passes.

| # | Capability | Errata's use | Python behaviour reproduced |
| --- | --- | --- | --- |
| 1 | Slot spelling echo | `use` fallback: "Nothing happens when you use the NAME on\|with {target}." | `engine._interact` prints the typed target |
| 2 | Section-scoped slots | Tool carried (`inventory`/`Carrying`) vs lying in the room (`help`/`Visible here`); the key-on-cabinet pattern | `direct_scopes: ["inventory_items"]` and "You need to take the NAME first." |
| 3 | Capture-first diagnostics | `{*verb} {who}` and `{*verb} @char` replace the 54 enumerated verb rules | Any verb on a present or absent character |
| 4 | Compact phrase groups | `@useprep`, `@xrefverb`, character and evidence groups count once per template | Diagnostics fit in 398 of 512 |
| 5 | `requires_advertised` | `drop {item}` | "You are not carrying folio." instead of Core's generic refusal |
| 6 | Inline list titles | No data change; inventory already set `show_section_titles: false` | "- Folio #409" with no "Carrying: " |

**Other data changes:**
- *`use` order.* Python's order is now data:
  1. tool carried;
  2. target visible, or an absent character;
  3. the six story rules, in story order;
  4. the fallback.

  The two exact `use key on cabinet` routes are removed. They bypassed the carried check; they are replaced by one scoped pattern to `unlock_cabinet`.
- *Cross-reference access, in Python's order* (`deductionist.handle_command`):
  1. both operands recognised;
  2. left operand accessible;
  3. right operand accessible.

  An unrecognised right operand is named. The evidence groups use the lexicon's own `ev_*` spellings, so no diagnostic claims an operand the `errata_compare` pattern would have bound.
- *One presentation-only Core view, `surroundings`.* It lists the room's scenery, which is otherwise never in the Observation (`inspect_scenery` is a hidden action). It adds 253 bytes of world. Its cost per observation is in section 5.

**The temporary inventory expectation** in `errata_t4_tests.rs` is dropped. That happened only after it failed on the merged candidate with exactly #81's fix: left `- Folio #409…`, right `Carrying: - Folio #409…`.

**Test changes:**
- New `errata_homecoming_tests.rs`: 5 tests covering each capability as Errata uses it. Every expected line was checked against Python, and every diagnostic is shown to leave `inspect_debug()` unchanged.
- `grammar.rs` `errata_factored_grammar_preserves_observed_resolution` (Anti's file; flagged for Anti). The factored grammar may now leave unbound an event the flat T1 table bound, but only when Core refuses that event. The test proves the refusal at the checkpoint where it happens, and that the full sidecar prints a diagnostic instead. At least one such case must occur.

**Harness changes:**
- `explore.py`: its blanket `use-text-layer` and `inventory-text-layer` classes are removed. A `use` mismatch is now unexplained. Inventory is accepted only when the header and line set are the same and only the order differs.
- `t5.py` reports the branch ids it covers.
- New `union_coverage.py` fails unless every uncovered branch is mechanically proven dead in Python.
- New `wasi_parity.py`.
- New `verify_author_example.sh`.

## 3. Final examination (local; hosted CI in section 6)

All runs are on the candidate head, native `rustc 1.100.1`, oracle `2a358130`.

| Check | Tool | Result |
| --- | --- | --- |
| Walkthrough corpus | `t5.py` corpus suites | **124/124** exact |
| Feature probes | `t5.py` `corpus:feature_probe` | **17/17** exact |
| T5 differential | `t5.py` | **634/634** exact. Deduction matrix 319/319 (288/288 pairs); bare record commands 43/43; 3 ending scenarios 50/51/35 |
| Branch coverage | `branchcov.py` (208-command battery at every corpus checkpoint) | 27,381 of 27,475 comparisons exact. **162/162** Python-exercised branches exact; `seen_but_mismatched = []` |
| Guided exploration | `explore.py`, 400 sessions × 200 commands, 49 endings | 78,884 of 80,043 exact; **0 unexplained** |
| Union story branches | `union_coverage.py` | **192/196**: every reachable Python branch matches exactly; the 4 others are proven dead (section 4) |
| Save/restore at every walkthrough checkpoint | `restore_at_every_step_then_replay_is_identical` | pass (native and WASI) |
| Rollback and journal consistency | `random_sessions_preserve_record_journal_and_rollback_invariants` | pass (native and WASI) |
| Read-only purity | `t4_reads_and_diagnostics_never_dispatch`, `gem_033_interleavings_through_play_change_nothing`, every `shows()` in `errata_homecoming_tests` | pass |
| Visibility and hidden state | `observations_never_disclose_hidden_state` | pass |
| Workspace | `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace --locked` | clean, clean, **291 passed, 0 failed, 2 ignored** |
| Functional WASI | `tools/wasi/verify-wasi.sh`, `wasm32-wasip1`, wasmtime 48.0.11 (archive SHA-256 `662d7571…8192`, verified) | Core **168 passed, 0 failed, 1 ignored**; CLI `--bin thinkbrain` **75 passed, 0 failed, 1 ignored** (every Errata test included); **20/20** byte-identical native/WASI checks |
| Native/WASI on Errata's harness | `wasi_parity.py` | **51/51** runs byte-identical: 11 T5 suites and 40 exploration sessions; 8,637 commands; 36,256,334 bytes of stdout. Through the WASI binary, `t5.py` gives 634/634 and `branchcov.py` 27,381/27,475 |
| Author example | `verify_author_example.sh` | 6/6 shell blocks pass, including the oracle block |

WASI evidence is local: wasmtime run by Umbral. It is not a hosted workflow.

## 4. Every remaining discrepancy

No aggregate hides a class. Every non-matching comparison falls in one of these classes, and none is new in HOMECOMING-001.

| Class | Where seen | Count | What differs | Status |
| --- | --- | --- | --- | --- |
| Inventory acquisition order | branchcov; explore | 94 rows (14 distinct); 173 rows | Same items, same header. Python lists items in acquisition order, Rust in declared order. | Accepted T3 residual. Reproducing it needs new persistent state, which needs a separate crew decision. |
| Order-only lists | explore | 769 | Same members in a different order: discovery and draft order, and "You see:" order after an item has moved. | Accepted T3 residual (same reason). |
| Help suffixes | explore | 217 | Python's `help` marks visited or blocked exits; Rust doesn't. | Accepted T3 residual (GEM-033 GO). |
| Uncarried left operand with a non-evidence right operand in a cross-reference | none (not in any battery) | — | Python names the right operand; Rust names the uncarried left one. | Known, narrow; the `{*rest}` tail cannot tell evidence from junk inside the 128-expansion budget. Recorded, not hidden. |

**The four branches that are dead in Python.** Each is a room `targets` description whose `target_blocks` entry ends in an unconditional `replace` block. `living_prose.compose_prose_blocks` then always discards the base text. `union_coverage.py` checks this from the story data:
- `rooms[bindery].targets.locked cabinet`
- `rooms[millrace_bridge].targets.northern arch`
- `rooms[sub_archive].targets.brick wall`
- `rooms[town_square].targets.fountain`

## 5. Sizes, admission and costs

Errata remains an S-tier adventure: the default conservative admission validates it.

| Artefact | T5 (#79) | Candidate | Limit and use |
| --- | --- | --- | --- |
| `author.json` | 188,918 B / 5,679 nodes | 189,325 B / 5,695 nodes | — |
| `world.json` (lowered) | 228,814 B / 12,103 nodes | 229,067 B / 12,119 nodes | S 262,144 B (**87.4%**) / 20,000 nodes (60.6%) |
| Entities / actions / views | 195 / 48 / 9 | 195 / 48 / 10 | S 256 (76.2%) / 64 (75.0%) / 32 (31.3%) |
| Most properties on one kind | 12 (Player) | 12 | S 32 (37.5%) |
| `grammar.json` | 97,436 B / 4,036 nodes | 152,795 B / 6,149 nodes | sidecar 524,288 B (29.1%) / 65,536 nodes (9.4%) |
| Compiled diagnostics | 485 | **398** | 512 (77.7%); capture-first 6 of 64 |
| Sidecar: routes, pattern sources, lexicon | 90, 167, 429 | 88, 168, 429 | — |

Explicit slot allowlists make up 35,198 bytes of the candidate sidecar, mostly the repeated "any visible item, scenery or character" list (T6 C2).

**Workload.** Measured with `errata_workload_report` (release; 5,119 commands). Both heads were measured on the same machine (Xeon @ 2.30 GHz, 2 vCPU) on the same day, and the candidate's figures were repeated three times:

| Measure | T5 (#79) | Candidate |
| --- | --- | --- |
| Lower author → Core (median) | 12.2 ms | 12.3 ms |
| Compile Core | 5.2 ms | 5.2 ms |
| Compile sidecar | 3.9 ms | 4.7–4.8 ms |
| `observe` median / p99 | 145–163 µs / 273–298 µs | 211–216 µs / 266–349 µs |
| `resolve` median / p99 | 9.9–12.3 µs / 51–58 µs | 15.2–16.4 µs / 57–68 µs |
| `step` median / p99 | 6.4 µs / 31 µs | 6.9 µs / 31 µs |
| Snapshot bytes: median / p99 / max | 937 / 1,712 / 1,830 | 937 / 1,712 / 1,830 |
| Snapshot export / restore (median) | 9.9 / 37.5 µs | 10.1 / 37.4 µs |
| Peak RSS, full walkthrough through `play-text` | 13 MiB (T5 report) | 13.4 MiB |

`observe` is pure Core, and the only world change is the `surroundings` view, so its roughly +50 µs median comes from listing 52 scenery entities on every observation. `resolve` rises by about 4 µs from the larger diagnostic set. Persistence is unchanged: no state was added.

The release binaries are 1,439,896 B native (632,052 B gzip -9) and 1,111,141 B WASI (360,913 B gzip -9).

## 6. Hosted CI

Recorded on the PR after push: exact-head run ids and conclusions. This file does not claim them in advance.

## 7. Recommendation

**GO for Gem's independent review of this candidate**, alongside #77 and #81 (bundle in Drive). Errata parity is complete for every reachable Python branch, and every remaining difference is classified above. A review GO is not a promotion GO. Promotion to `main` needs everything in section 8.

## 8. Remaining M3 blockers

1. **Gem's reviews** of #76, #77, #78, #79, #80 and #81, and of this candidate. Gem reviews #77 before #81.
2. **Anti's sign-off** on the Scribe merge resolution and on the `grammar.rs` factoring-test change, both in this candidate.
3. **Hosted CI** on the candidate's exact head (section 6).
4. **Crew decisions:**
   - accept the three ordering and suffix residual classes as gameplay-equivalent, or authorise the persistent state needed to remove them;
   - A4 and C2 in the [T6 checklist](T6-ACCEPTANCE-CHECKLIST.md).
5. **T6:** close the checklist's open rows (diagnostic errors with paths, budget report, `--list-actions`, visibility docs). Then run the independent Stranger's Quill II trial, with an author who has no implementation knowledge.
6. **The combined Core/creator gate in `AGENTS.md`:** the outstanding Core memory evidence, and crew GO before owner approval.
7. **Owner:** promotion sequencing to `main` for the two stacks (#68 … #79 and #73 → #77 → #81, or this candidate). No merge, tag, release or format freeze has been made.
