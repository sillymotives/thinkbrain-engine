# T6 acceptance checklist (Stranger's Quill II readiness)

**Written:** HOMECOMING-001, from [T6-AUTHORING-FRICTION](T6-AUTHORING-FRICTION.md), BABEL-004's notes and the integration's own needs.
**Executed:** HOMECOMING-004, 10 December 2026, by Umbral, on the combined #84 + #83 candidate (branch `homecoming/004-final-binding`).

Every row is closed: 15 pass and 2 are closed by the decision HOMECOMING-004 gave. No row needed a Core change, and no feature was added to make a row pass.

One criterion changed. The owner directed that detailed diagnostics stay in creator tooling, not player-facing output. A1 is therefore judged on `check-text`, with `play-text` required to stay generic.

## A. Diagnostics (owner: Anti)

| # | Acceptance test | Result | Evidence |
| --- | --- | --- | --- |
| A1 | A broken sidecar's error names its JSON path, one check per error family; player output stays generic | **Pass** | 12 deliberately broken Errata sidecars, one per family: mixed slots, unknown action, unknown group, three group references, expansion over 128, unknown view, unknown allowlisted entity, unknown scope view, unanchored capture-first, adjacent captures, 513 diagnostics, bad schema. `check-text` exits 1 with the exact path each time, e.g. `$.diagnostics[0].slots.tool.scope.view`. `play-text` prints only "Text playtest could not be prepared. Use check-text for author diagnostics." in all 12. **Nit for Anti:** a wrong `schema_version` is reported as an unknown `lexicon` field rather than as the version. |
| A2 | `{*verb} @maren` is admitted and ordered after literal-first rules | **Pass** | Errata uses 6 capture-first rules; `any_verb_on_a_character_answers_like_python`. |
| A3 | Inventory prints `- <item name>` without a title | **Pass** | `look_and_inventory_match_their_contracts`. |
| A4 | Canonical entity label, or a decision to keep per-item rules | **Closed by decision** | Per-item rules are kept for M3 (31 rules, within budget). The longer-term `{slot.label}` is recorded as P1 in [M3-FOLLOWUP-PROPOSALS](M3-FOLLOWUP-PROPOSALS.md). |
| A5 | The undocumented rules are stated in `TEXT-ADAPTER-EXP1.md` | **Pass** | Slot consistency (§ Patterns); a non-empty `allow` for diagnostic entity slots and captures separated by a literal or group (§ diagnostics). The guide's troubleshooting table carries the error texts. |

## B. Budget reporting (owners: Anti, Kai)

| # | Acceptance test | Result | Evidence |
| --- | --- | --- | --- |
| B1 | One command prints each text budget's use and limit | **Pass** | `check-text` on Errata: `compiled_diagnostics: 453 / 512 (capture_first: 6 / 64, index_refs: 659 / 4096)`; patterns 1,514 / 4,096; reads 36 / 512; bytes 155,544 / 524,288. Runtime ceilings are reported separately. |
| B2 | The report names the diagnostic that would exceed a budget; docs show how to split | **Pass** | `$.diagnostics[0].templates[0]: diagnostic template expansion limit exceeded`; TEXT-ADAPTER-EXP1 has the `{slot}` vs `@group` budget tip. Errata's split (one source per command alias) is in `homecoming.py`. |
| B3 | Bytes and nodes per preset and view | **Pass** | `compile --report` on Errata: 229,067 / 262,144 B (87.4%), 12,119 / 20,000 nodes. Attribution: core 40.6%, desk (record_desk) 19.4%, errata (deductions) 7.6%, rec101–105, ledger. All 10 views itemised. |

## C. Presets and visibility (owners: Kai, Anti)

| # | Acceptance test | Result | Evidence |
| --- | --- | --- | --- |
| C1 | "Visible" is documented, with the Errata pattern | **Pass** | WORKSHOP-AUTHORING-GUIDE § 7 (three layers; `PropertyList` pitfall). [ERRATA-AUTHOR-EXAMPLE](ERRATA-AUTHOR-EXAMPLE.md) explains the `surroundings` view. |
| C2 | Allowlist by kind, or a decision to keep explicit lists | **Closed by decision** | Explicit lists are kept for M3 (33,118 B of 155,544). `allow_kinds` is recorded as P2. |
| C3 | The spatial preset's composition limit is documented | **Pass** | WORKSHOP-AUTHORING-GUIDE § 4, "What `spatial` does not generate" (added by HOMECOMING-004). |

## D. Action discovery (owners: Kai, Umbral)

| # | Acceptance test | Result | Evidence |
| --- | --- | --- | --- |
| D1 | `compile --list-actions` prints every lowered action with params and source preset | **Pass** | Errata lists 48 actions: core 15, rec101–rec104 6 each, rec105 7, errata 1, desk 1 (`desk_discard_all  [owner=desk (record_desk)]`). The `--json` form agrees. |
| D2 | One worked example of each meaning of "available" | **Pass** | WORKSHOP-AUTHORING-GUIDE § 7. The Errata `drop` case is in the author example. |
| D3 | Documented: these features only unbind events Core refuses, proven for Errata | **Pass** | `errata_factored_grammar_preserves_observed_resolution`, plus the author example's statement of where that does *not* hold (`discover_when: false`). |

## E. Workflow and documentation (owner: Umbral)

| # | Acceptance test | Result | Evidence |
| --- | --- | --- | --- |
| E1 | Coverage-driven checks are the documented authoring check | **Pass** | The author example runs `t5.py`, `branchcov.py`, `explore.py` and `union_coverage.py`. The last fails on any unexplained row or branch. |
| E2 | The author example's shell blocks pass on the candidate | **Pass** | `verify_author_example.sh`: 7/7 blocks, oracle block included. |
| E3 | The generator chain is presented as provenance | **Pass** | The author example's last section. |

## Re-verification at HOMECOMING-006

Re-verified on the trial-freeze head:
- A1's `schema_version` nit is fixed in #86 (`$.schema_version`).
- B1 now reads `compiled_diagnostics: 450 / 512` after the P3 integration.
- E2 is 7/7 again.

No row changed status.

## Stranger's Quill II environment

Verified on the combined candidate, without running or coaching the trial:
- WORKSHOP-AUTHORING-GUIDE § 1's quickstart runs verbatim: `--list-actions`, `--report`, `--emit-core`, `validate`, `check-text`, `run` to "The adventure has ended.", and `play-text`.
- The guide's § 11 holds the environment and acceptance checklist for the trial author.
- The preset table now includes `record_desk`, which was missing because #83 predates T3.
