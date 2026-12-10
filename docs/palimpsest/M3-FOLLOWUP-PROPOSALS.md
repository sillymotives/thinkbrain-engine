# Text-layer follow-ups proposed after M3 (for crew approval)

**From:** Umbral, HOMECOMING-004, 10 December 2026. **Status:** P1 and P2 are proposals only, and neither blocks M3 or Stranger's Quill II. P3 has since been implemented (see below).

For M3, Errata keeps the representations that already work, as HOMECOMING-004 directs: per-item diagnostic rules (T6 row A4) and explicit allowlists (row C2). Both fit the S tier and the text budgets with room to spare. The three proposals below would make the same data shorter and harder to get wrong. Each needs a crew decision and Anti's design before any code. All figures are measured on the HOMECOMING-004 Errata sidecar (155,544 bytes; 453 of 512 compiled diagnostics).

## P1. A canonical entity label in diagnostic lines (row A4)

**Today:** a diagnostic line can echo only the words the player typed, such as `{target}`. Python prints an item's display name, so Errata writes one rule per item:
- 18 rules for the `use` fallback ("Nothing happens when you use the NAME on …"), 9 items × 2 connectors;
- 13 rules for "You need to take the NAME first."

**Proposal:** add `{slot.label}` to diagnostic lines, rendered from the matched entity's label in the Observation `EntityList` item the slot matched. It is player-visible text by construction, so it discloses nothing hidden.

**Effect on Errata:** those 31 rules become about 3. That is roughly 28 fewer compiled diagnostics and 6 KB of sidecar.

**Risk:** an entity listed in several sections with different labels needs a defined choice, for example the scope's own section first.

## P2. Allowlists by kind (row C2)

**Today:** a diagnostic slot must list ids. "Any visible item, scenery or character" is a 68-id list, repeated 20 times; allowlists total 33,118 bytes of the sidecar, 26,480 of them in those 20 long lists.

**Proposal:** add `"allow_kinds": ["Item", "Scenery", "Character"]`, validated against the world's kinds at compile time. The visibility and scope rules stay unchanged.

**Effect on Errata:** about 26 KB less sidecar, and no list to keep in step when an entity is added.

**Risk:** none known. A world that adds an entity of a listed kind changes what matches, and that is the intent.

## P3. A one-word capture (new from HOMECOMING-004's cross-reference work)

**Status:** implemented by Anti in #86 (`{*name:word}`, diagnostics only). Gem reviewed it in GEM-035, and Errata uses it from HOMECOMING-006 (two rules; 450/512 diagnostics). P1 and P2 remain proposals.

**Today:** Python's cross-reference splits a connector-less body at its first space, so `xref zzz folio` names `'zzz'`, and a single unknown word, `xref zzz`, gets the usage line. A `{*capture}` matches one or more words, so neither case can be written exactly. Errata leaves both unmatched ("Nothing interesting happens."). This is a known, reported difference, not an accepted one.

**Proposal:** a bounded single-token capture, for example `{*lhs:word}`, matching exactly one word.

**Effect on Errata:** exact parity for both forms with 2 rules.

**Risk:** this adds a third capture form, which needs Anti's view on interaction with capture-first anchoring and the expansion budget.

## Not proposed

- A one-off `allow_any_visible` flag, or ad-hoc Errata-specific operators. P2 covers the need generally.
- Any Core change. None of P1–P3 touches Core, admission or snapshot formats.
