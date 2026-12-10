# T6 acceptance checklist (Stranger's Quill II readiness)

**From:** Umbral, HOMECOMING-001, 10 December 2026. **Inputs:** [T6-AUTHORING-FRICTION](T6-AUTHORING-FRICTION.md) (T3–T5), BABEL-004's friction notes, and what HOMECOMING-001's integration needed.

This is a finite list. T6 is ready when every row's acceptance test holds on one exact head. A row may also close with an explicit crew decision recorded against it ("won't do for M3"). Owners:
- **Anti:** the text layer.
- **Kai:** Workshop presets and the CLI.
- **Umbral:** Errata data and docs.

No row needs a Core change.

The trial itself is out of scope for everyone here. It needs an independent author with no privileged implementation knowledge, so Umbral does not run it.

## A. Diagnostics (owner: Anti)

| # | Friction | Acceptance test | Status |
| --- | --- | --- | --- |
| A1 | A bad sidecar prints only "Text playtest could not be prepared". HOMECOMING-001 again needed a bisecting script for the same-slots rule. | `play-text` with an invalid sidecar prints the compile error and its JSON path (e.g. `$.diagnostics[41].templates[1]: all templates in a diagnostic must use the same slots`). One negative test per error family. | Open |
| A2 | Capture-first diagnostics were rejected. | `{*verb} @maren` admitted and ordered after literal-first rules. | **Done** in #81. Errata uses it (6 rules). |
| A3 | Inline lists ignored `show_section_titles`. | Inventory prints `- Folio #409` without a title. | **Done** in #81. Errata's pin is dropped. |
| A4 | A diagnostic can echo only the typed words, not the entity's name. Errata's `use` fallback needs one rule per item (9 items × 2 connectors; the other 4 tools have story rules). | Either `{slot.label}` read from the matched `ObservedEntityItem`, or a crew decision that per-item rules are acceptable. | Open (decision) |
| A5 | Undocumented rules: all templates in a diagnostic share their slots; a diagnostic entity slot needs a non-empty allowlist; two captures need a literal or group between them. | Each rule is stated in `TEXT-ADAPTER-EXP1.md` beside its error message. | Open |

## B. Budget reporting (owners: Anti for text, Kai for author)

| # | Friction | Acceptance test | Status |
| --- | --- | --- | --- |
| B1 | Text budgets are invisible until exceeded: 512 compiled diagnostics, 64 capture-first, 128 expansions per diagnostic, 4,096 patterns, 4,096 index references, 2 group references per template. | One command, e.g. `thinkbrain check-text <world> --aliases <sidecar>`, prints each budget's use and limit. For Errata it must show 398/512 diagnostics and 6/64 capture-first. | Open |
| B2 | The 128-expansion budget is per diagnostic, so `@alias × @connector × @evidence` had to be split by hand into connector and no-connector rules, with `{*conn}` loosening precision. | The B1 report names the diagnostic that would exceed the budget, and the docs show the split pattern. | Open |
| B3 | World size per preset and per view is not reported. Errata is at 87.4% of S by bytes. | `compile --emit-core --report` prints bytes and nodes per preset, view and action group. | Open |

## C. Preset composition and visibility (owners: Kai for presets, Anti for visibility)

| # | Friction | Acceptance test | Status |
| --- | --- | --- | --- |
| C1 | Slots see only entities in an advertised action or a view's entity list. Errata needs a `record_index` view (T4) and a `surroundings` scenery view (HOMECOMING-001) purely for the text layer. | Either the record and spatial presets emit such lists, or `TEXT-ADAPTER-EXP1.md` documents "visible" with the Errata pattern as its example. | Open |
| C2 | Diagnostic allowlists must list ids one by one. "Any visible item, scenery or character" repeats a 68-id list; allowlists are 35 KB of Errata's 153 KB sidecar. | An allowlist by kind (e.g. `"allow_kinds": ["Item", "Scenery"]`) validated against the world, or a crew decision to keep explicit lists. | Open (decision) |
| C3 | The spatial preset does not compose with containment, character placement or arrival narration, so Errata stays raw Core. | Documented as a known limit in the authoring guide, or a composition design accepted. | Open (doc) |

## D. Action discovery (owners: Kai for the CLI, Umbral for the docs)

| # | Friction | Acceptance test | Status |
| --- | --- | --- | --- |
| D1 | Record actions are lowered by presets and absent from `core.actions`, so generators that read `core.actions` silently produce nothing. | `thinkbrain compile <author.json> --list-actions` prints every lowered action id with its params and source preset. | Open |
| D2 | Three different meanings of "available": visible target, Core-eligible action, advertised affordance. `requires_advertised` makes routing depend on the third. | `TEXT-ADAPTER-EXP1.md` has one worked example of each (BABEL-004 states the distinction; the Errata `drop` case should be the example). | Open (doc) |
| D3 | A flat route table can bind an event Core refuses; `requires_advertised` and scoped slots change which events bind. | Documented: these features only unbind events Core would refuse. Proven for Errata in `errata_factored_grammar_preserves_observed_resolution`. | **Done** (test). Doc open. |

## E. Workflow and documentation (owner: Umbral)

| # | Friction | Acceptance test | Status |
| --- | --- | --- | --- |
| E1 | The corpus passed while Python's wider grammar did not. | Coverage-driven checks are the documented authoring check: `branchcov.py`, `explore.py`, `union_coverage.py`. | **Done**: [ERRATA-AUTHOR-EXAMPLE](ERRATA-AUTHOR-EXAMPLE.md) runs them. |
| E2 | No start-to-finish example that is known to work. | The author example's shell blocks pass on the candidate head (`tools/errata/verify_author_example.sh`). | **Done** at the HOMECOMING-001 head. |
| E3 | The generator chain looks like a workflow. | The example says the chain is provenance; new authors edit `author.json` and `grammar.json`. | **Done**. |

## Summary

| Area | Rows | Done | Open |
| --- | --- | --- | --- |
| A Diagnostics | 5 | 2 | 3 |
| B Budget reporting | 3 | 0 | 3 |
| C Presets and visibility | 3 | 0 | 3 |
| D Action discovery | 3 | 1 (test) | 2 + 1 doc |
| E Workflow | 3 | 3 | 0 |

Two rows ask for a crew decision rather than code: A4 and C2. Of the rest, A1, B1 and D1 matter most to a stranger, because each turns a silent failure into a message.
