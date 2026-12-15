# QUILL-002: The Baker's Dozen

Independent AI-assisted authoring trial follow-up. Trial author reported a build at `a1433713e8011f59a2dc6375c93fee9a791bff35dd0b7ed4a5580f29aa0ddb2f` (READER-001 #93); its original source and output bundle remain outside the public engine tree. This change is stacked on that exact candidate to avoid reintroducing the retired CLI-local interpreter.

## Disposition

| Finding | Action |
| --- | --- |
| A1, B2 | Correct block call syntax; document ordered first_match; original synthetic runnable test. No Core change. |
| A2 | Improve malformed bracket diagnostics in both ordinary and compact diagnostic template expansion; retain bounds and grammar. |
| B1 | Document explicit shared tick plus owner-checked movement replacement; follow-up regression for all committed actions of the private trial. No automatic tick hook. |
| B3 | Document not(prop_eq); shorthand is not a correctness defect. |
| B4, B5 | Document multi-Kind visibility via separate sections, and match-only slots for zero-parameter actions. Investigate concise creator-only lowering if author experience warrants it. |
| B6 | Retain documented admission flag placement; follow-up if reproducible error ergonomics warrant it. |
| C1, C2 | Opt-in --echo-input and --compact in terminal host only. |
| C3, C4 | Opening before observation; suppress redundant post-ending observation in human replay. |
| C5, C6 | Document current pure checkpoint JSON and normalized event bindings. |

Media: Core already emits bounded transactional cues; host playback remains a separate M4 Reader implementation and qualification. No change to Core, profiles, persistence, public contracts, private adventures or product release gates.

## Qualification

This is a candidate, not an independently qualified merge. Run fmt, clippy, workspace tests, functional WASI/CLI checks and native/platform regression checks at the exact final head. Confirm documentation examples verbatim, echo control sanitization, no player/author data leak, no change to default refusal redraw, compact mode behavior, and terminal output ordering. Re-run the independent bakery qualification on a preserved copy with corrected documentation and explicit generated-movement time cost; do not retroactively alter the original submission. Gem and Umbral review before merge. No release or Quill II closure implied.
