# Authoring friction log (T4 and T5, input to Stranger's Quill II)

This log records difficulties Umbral met while authoring Errata T3 and T4. It is written so that T6 can turn it into documentation, diagnostics and workflow without relying on privileged implementation knowledge. Each entry gives the symptom, the cause, and what would have helped.

1. **A sidecar fails with no reason.** `play-text` prints only "Text playtest could not be prepared". Finding a bad diagnostic took a script that bisected the sidecar.
   - *Cause:* the error string exists but is not shown.
   - *Helps:* print the sidecar compile error with its JSON path, the way author compile errors are shown (for example `$.views[3].sections[1].title: entity_list requires title`).
2. **Budgets are invisible until exceeded.** These caps exist but are not reported:
   - 512 compiled diagnostics;
   - 4,096 compiled patterns;
   - 128 expansions per pattern;
   - 2 group references per template.

   Phrase-group expansion multiplies quickly: 5 verbs × 8 aliases × 2 forms × 5 records used 400 entries.
   - *Helps:* a `thinkbrain check-text` (or `--report`) that prints each budget's use, and docs explaining that an entity slot costs 1 entry where `@group` costs its variant count.
3. **Diagnostic templates must start with a literal.** A capture-first template is rejected, and so is a template group that mixes slot-free and capture templates. The documentation doesn't say either.
   - *Helps:* state both rules in `docs/TEXT-ADAPTER-EXP1.md`.
4. **Record actions are not in `core.actions`.** They are lowered later by presets, so a generator that checked `core.actions` silently produced no patterns.
   - *Helps:* document the action IDs each preset lowers to (the records guide does for the desk; do it for `record` too), and add `thinkbrain compile --list-actions`.
5. **Slots need visible entities.** Records and characters only become slot-matchable once some view lists them in an entity list (property lists don't count). Errata needed a small `record_index` view.
   - *Helps:* document what "visible" means for the text layer, or let the record preset emit such an index.
6. **Inline list titles ignore `show_section_titles`.** This is surprising (request item 6).
7. **Python's grammar is wider than any corpus.** The corpus passed 124/124 while `rec101` and `amend weather` routed nowhere.
   - *Helps:* derive grammar from the source of truth (as T4 now does from `record_actions`, `deductions` and the characters) rather than from observed phrases, and use coverage-driven differential runs (`branchcov.py`, `explore.py`) as the authoring check.
8. **The world-size budget is shared across everything.** At 87% of S, each convenience view must be weighed: `look` as a Core action calling the arrival block costs about 200 bytes, against about 10 KB for a mirrored view.
   - *Helps:* a size report per preset and per view after `compile --emit-core`.
