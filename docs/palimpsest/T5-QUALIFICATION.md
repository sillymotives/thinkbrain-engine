# PALIMPSEST-002 T5: Errata's final examination

**Candidate:** the T4 fixtures (#78, `b321202`); T5 adds tests and tools only.
**Oracle:** `sillymotives/think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233`.
**Evidence classes:** everything below is local execution unless marked otherwise. Hosted CI is recorded in the PR. WASI is recorded separately: it was not executed.

## Coverage against the mission list

| Area | Evidence | Result |
| --- | --- | --- |
| All four endings | Corpus walkthroughs, plus 3 targeted variants (`probes/t4_scenarios.json`); explorer reached endings 42 times | Exact |
| Every deduction pair, both orders, repetition | `t5.py deduction_matrix`: all 12 evidence entries (7 items, 5 records) × 12, twice each, cycling Python's aliases and connectors (288 commands) | 319/319 exact. Each of the 9 insights is found once and repeated 3 times; 24 self-pairs and 228 no-match pairs also checked |
| Record guards and transactional rollback | `random_sessions_preserve_record_journal_and_rollback_invariants`: 40 seeded sessions × 250 commands; plus the existing `record_guards_and_hidden_targets_are_atomic` | Every refusal byte-identical to no action; every commit advances exactly one step |
| Draft, discard, commit and restore consistency | Same random test, at every step; explorer (60,043 comparisons) | Pending never equals official; `total_commits` = Σ record revisions = journal sequence |
| Journal wraparound | Existing `errata_history_matches_the_oracle_after_every_command` (exceeds the 64-entry cap against `history_oracle.json`) | Exact |
| Save/restore and deterministic replay | `restore_at_every_step_then_replay_is_identical`: snapshot at **every** corpus step, restored into a session with a different seed, the rest replayed | Identical observation, narrative and final snapshot; equal seeds replay identically |
| Visibility and hidden-state protection | `observations_never_disclose_hidden_state`: every corpus step and 20 random sessions × 200 (over 4,000 observations) | 42 hidden actions never advertised; every listed item, character, scenery entry and exit is in the player's room (items may also be carried) |
| Alternate progression paths | `explore.py`: 400 oracle-guided sessions | 0 unexplained mismatches (classes below) |
| Read-only purity | T3 purity tests (30 commands at every checkpoint, via `play`); T4 reads and diagnostics never dispatch | Unchanged state, step and RNG |
| GEM-033: bare stamp/discard with 0 and several drafts, fallback record inspection, post-ending commands through the CLI | `t5.py bare_record_commands` (43/43 exact against Python through `play-text`); `gem_033_interleavings_through_play_change_nothing` (at least 3 states each with zero and several drafts; post-ending commands after the Quiet Rescue) | Exact; snapshots unchanged |

The `t5.py` total is 634 of 634 commands exact. Its suites are the deduction matrix, the bare record commands, the 3 ending scenarios, the 5 corpus walkthroughs and the feature probe.

The explorer's mismatch classes, all documented residuals or T4 dependencies, are:
- `use-text-layer` and `inventory-text-layer` (Anti);
- `help-residual`;
- `order-only`: acquisition, discovery and draft order, and arrival "You see:" after items move.

## Workload report

**Machine:** 2-core Intel Xeon at 2.30 GHz, Linux, release build, Rust 1.100.1. Timings come from `errata_workload_report`, an ignored test run in release.

**Sizes (S, conservative):**
- **Source:** `author.json` is 188,918 bytes and 5,679 nodes.
- **Lowered world:** 228,814 bytes (87.3% of 262,144) and 12,103 nodes (60.5% of 20,000).
- **Structure:** 195 of 256 entities, 48 of 64 actions, 9 of 32 views, 6 of 64 blocks.
- **Sidecar:** 97,436 bytes and 4,036 nodes.
- **Text-layer budgets:**
  - compiled diagnostics 485 of 512 (now the binding constraint);
  - compiled patterns 1,512 of 4,096;
  - routes 90 of 1,024;
  - lexicon 429 of 8,192.

**Preparation (median of 50):**

| Stage | Time |
| --- | --- |
| Author → Core lowering | 14.0 ms |
| Core compile | 5.7 ms |
| Sidecar compile | 4.2 ms |

**Execution, per command, over 5,119 commands** (5 walkthroughs plus 20 random sessions of 250):

| Operation | Median | p95 | p99 | Max |
| --- | --- | --- | --- | --- |
| observe | 163 µs | 273 µs | 382 µs | 883 µs |
| resolve (text layer) | 11 µs | 35 µs | 54 µs | 1.6 ms |
| step (n = 3,253) | 6.9 µs | 26 µs | 38 µs | 86 µs |

Observation dominates: a whole command costs under 0.5 ms at p99.

**Persistence:**

| | Median | p95 | Max |
| --- | --- | --- | --- |
| Snapshot size | 937 B | 1,400 B | 1,830 B |
| Export | 11 µs | 17 µs | 2.0 ms |
| Restore | 41 µs | 68 µs | 2.8 ms |

Snapshots stay sparse because only mutable state is serialised.

**Memory:** peak RSS of the real CLI, from `getrusage` of the child process.

| Operation | Peak RSS | Wall time |
| --- | --- | --- |
| `compile author.json --emit-core` | 13.0 MiB | 67 ms |
| `validate world.json` | 13.1 MiB | 40 ms |
| `play-text` the longest walkthrough, from the world | 13.0 MiB | 56 ms |
| `play-text` the same, from the author source | 13.0 MiB | 67 ms |

Wall times include process start.

**Not measured here:**
- device-class hardware (Reader gate);
- WASI execution: no runtime here, and no workflow runs it;
- Android and browser timings: the hosted M2a/M2b jobs exercise those platforms, but this report does not time them.

## Remaining dependencies

- **Anti:** text-layer items 1–6 (`T4-TEXT-LAYER-REQUEST.md`), covering `use X on Y`, the inventory prefix, any-verb character answers, uncarried `drop` and the diagnostic budget. When they land, re-run `branchcov.py`, `explore.py` and `t5.py`. The four `use` rules should then join the 188 matched branches, leaving only the four branches that are dead in Python.
- **Kai:** the response-table measurement on a Secret bartender surface, in progress separately.
- **Owner:** promotion sequencing of #68 → #70 → #71 → #73 → #75 → #76 → #78 → T5.
