# HOMECOMING-006: the trial-freeze candidate

**Lead:** Umbral. **Date:** 10 December 2026. **Branch:** `homecoming/006-trial-freeze`, on #86 (`ea5be67799a95d1a042ec1229c82b3c2fb4d2825ff6b7378ce8856f39901d8dd`), which is preserved.
**Purpose:** close GEM-035 condition 1, so that one exact head can be offered to the owner for the Stranger's Quill II freeze.

## 1. What changed

- **P3 in Errata.** #86 added the one-word capture `{*name:word}`. Errata now uses it for the two rules Anti verified in scratch, unchanged:
  - `@xrefverb {*only:word}` gives a one-word body the usage line. It replaces six per-alias rules and the `xrefsingle` group.
  - `@xrefverb {*lhs:word} {*rest}` names the first word of an unrecognised left operand when there is no connector.

  Diagnostics fall from 453 to **450 of 512**, and phrase groups from 34 to 33 of 256. The world is unchanged; the drift check passes.
- **Durable probes.**
  - `tools/errata/probes/xref_precedence.txt` is a T5 suite against the oracle. It runs 27 cross-reference forms with the folio uncarried, then `take folio`, then the same 27 carried: 55 commands. They include `xref zzz` and `xref zzz folio`.
  - `cross_reference_one_word_forms_match_python` pins the one-word forms in process, before and after taking the folio.
- **GEM-035 doc nits.**
  - `WORLD-CORE-AUTHORING-GUIDE.md` lists `record_desk`.
  - `WORKSHOP-AUTHORING-GUIDE.md` § 9 shows `--admission` after the subcommand. It was checked on the binary: placed before the subcommand, the CLI prints usage and fails.
  - `HOMECOMING-005-LAST-INSPECTION.md` counts each M-11 TSV as 66 data rows: a startup baseline plus 65 workload rows.

No Core, admission, budget or P1/P2 change.

## 2. Requalification

Hosted CI on the exact head is recorded on the PR; it was not yet available when this was written.

| Check | Result |
| --- | --- |
| Workspace | fmt and clippy `-D warnings` clean; `cargo test --workspace --locked` (count recorded on the PR) |
| Core, default / instrumented | recorded on the PR |
| T5 differential, including corpus 124/124 and probes 17/17 | **689/689** (634 + 55 cross-reference) |
| Branch coverage | 27,381 of 27,475; 162/162 exercised branches exact; 94 rows, all inventory-order |
| Exploration, 400 × 200 | 78,884 of 80,043; 0 unexplained (540 you-see-order, 199 list-order, 173 inventory-order, 154 help-exit-suffix + list-order, 63 help-exit-suffix, 30 notebook-order) |
| Story branches | **192/196 exact**; 4 proven dead in Python |
| Classifier regressions | `test_residuals.py` OK |
| Author example | `verify_author_example.sh` 7/7 |
| CLI heap (x86-64, `LD_PRELOAD`) | `play-text` 4.57 MB; `check-text` 6.11 MB (unchanged by the sidecar edit) |
| WASI and native/WASI parity | recorded on the PR |

## 3. Remaining discrepancies

The cross-reference forms reported in HOMECOMING-004 are now exact; the 55-command grid matches 55/55. What remains is the accepted T3 residuals only:
- object, inventory, notebook and list order (942 explore rows, 94 branchcov rows);
- help exit suffixes (217 explore rows).

## 4. Recommendation

**GO for the owner's trial-freeze decision on this head.**

M3 exit still needs:
- Stranger's Quill II, run by an independent author with the frozen packet (WORKSHOP-AUTHORING-GUIDE § 11 and the GEM-016 rubric), and its audit;
- the owner's decisions on promotion sequencing, #63 reconciliation, trial launch and M3 closure.

No merge, tag, release or format freeze has been made.
