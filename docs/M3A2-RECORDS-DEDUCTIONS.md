# Experimental record and deduction lowering (M3a.2a)

This creator-only slice introduces two optional presets through the existing author document envelope. It does not introduce a record subsystem, a deduction runtime, a new Core schema, or new limits. The independent Relay Registry fixture is a small engineering registry with typed settings, interlocks and evidence. It is not the Errata game.

```sh
cargo run --locked -p thinkbrain-cli -- compile fixtures/authoring/relay_registry.json --list-actions
cargo run --locked -p thinkbrain-cli -- compile fixtures/authoring/relay_registry.json --report
cargo run --locked -p thinkbrain-cli -- compile fixtures/authoring/relay_registry.json --emit-core > /tmp/relay-registry-new.json
cargo run --locked -p thinkbrain-cli -- play /tmp/relay-registry-new.json
cargo test --locked -p thinkbrain-cli records_tests
```

Use `compile --list-actions [--json]` anytime to discover every generated action ID, parameter kind, and preset owner without guessing naming conventions, and `compile --report [--json]` to inspect per-preset lowered byte/node sizes. Use a fresh output path for `--emit-core`. The compiler emits nothing on failure; shell redirection itself can truncate an existing file. Raw Core, explicit whole-declaration replacements and existing presets remain available.

## One record instance

```json
{
  "kind": "record",
  "id": "relay",
  "initial": "isolated",
  "max_revisions": 100,
  "values": [
    {"id": "isolated"},
    {"id": "online", "commit_lines": ["Relay energised."]}
  ],
  "discover_when": {"op": "true"}
}
```

The author chooses the positive bounded revision maximum. Value IDs must be distinct lower-case identifiers; `none` is reserved as the pending sentinel. The initial value must be declared. Each value may specify `draftable` (default true), `draft_lines`, `commit_lines` (optional arrays of authored Core narrative templates; an explicitly empty array suppresses the default), and `on_commit` (ordered Core effects). Optional `journal` names an earlier [journal preset](M3A2B-JOURNAL-PRESET.md) that receives one entry per successful commit. At instance level optional `allow_when` (default true) applies to all generated actions; optional `discover_when` (default false) controls advertising, not permission. Set an appropriate guard when record access is restricted. No automatic record view is generated; the author controls visibility using ordinary views.

Generated IDs (inspectable directly via `thinkbrain compile <author.json> --list-actions`): `relay_record_kind`, `relay_record` with typed `official`, `pending`, `revisions`; `relay_draft_<value>` for each declared value, `relay_restore`, `relay_discard`, `relay_commit`. All actions are zero-parameter typed events. The original value is a compile-time constant rather than duplicated mutable state.

### Living Records semantics and messages (PALIMPSEST-002 T1)

Branches and default wording follow the frozen Python Living Records engine (`living_records.py` at `2a358130`), so a converted game needs no hand-wired messages. Optional `name` (record and value) sets the display form in player text, such as `"REC-101"` or `"SOUND"`; it defaults to the ID. Optional record `title` makes messages read `NAME (title)`; below, *R* stands for that form.

| Action | Situation | Result |
| --- | --- | --- |
| draft *v* | *v* not draftable | refuses: "Cannot draft NAME to V." |
| draft *v* | *v* is already official | commits; clears any pending draft: "*R* is already officially V." |
| draft *v* | otherwise | commits; `draft_lines`, or "Drafted *R*: OLD -> V." + "Commit 'NAME' to make this amendment official." |
| restore | official is the initial value, draft pending | commits; clears it: "Cleared pending draft for *R*; it already matches its original value (INITIAL)." |
| restore | official is the initial value, nothing pending | refuses: "*R* already matches its original value (INITIAL)." |
| restore | otherwise | commits; drafts the initial value: "Drafted restoration for *R*: -> INITIAL." + "Commit 'NAME' to enact the restoration." |
| discard | nothing pending | refuses: "There is no pending draft for *R*." |
| discard | draft pending | commits: "Discarded pending draft for *R*." |
| commit | nothing pending | refuses: "There is no pending draft for *R*." |

No-ops refuse (no state change, so no step); anything that changes state commits. The one deliberate exception, matching Python, is drafting a record to its current official value: it commits and prints "*R* is already officially V." even when no draft is pending.

Record names, titles and value names are literal text: braces in them are escaped before they reach a Core template. Author-written `lines` remain Core templates.

Commit evaluates ordered `commit_guards` (each `{deny_when: <Core predicate>, text: <refusal template>}`) against committed state, after checking that a draft exists. First matching refusal wins. A successful commit then, in order: appends to the journal if one is named; writes official, clears pending and increments the revision counter; emits the value's `commit_lines`; applies record `on_commit`, then value `on_commit` effects; then applies `commit_rules`.

`commit_rules` mirror Python's commit rules. Each is `{value?, when?, group?, lines?, effects?}`:
- `value` limits the rule to commits of that value.
- `when` is a Core predicate evaluated against the commit's provisional state, so it sees the new official value and the effects of earlier rules.
- Within a `group`, only the first matching rule runs. A group's rules must be contiguous in the list, and lowering refuses one that is split.
- `lines` are emitted before the rule's `effects`.

If a value has no `commit_lines` and no rule with `lines`, a default line "Committed *R*: OLD -> NEW." is emitted. If a value has line-bearing rules that might all be skipped, lowering refuses and asks for an unconditional fallback, so output never silently disappears.

Every branch and every rule lowers to ordinary Core rules and `first_match` effects; nothing runs outside the Core transaction. Any failure, including overflow or a rejecting causal ripple, rolls back all state and provisional output. Author-supplied effects must respect the preset-owned state; raw Core and replacement escape hatches are intentional and do not sandbox authors from their own game rules.

### The record desk (`record_desk`, PALIMPSEST-002 T3)

A `record_desk` preset presents records that earlier `record` presets declared, without repeating their names, labels or guards. It must come after those records; lowering refuses a desk that names an unknown record or lists one twice.

Three optional record fields feed it: record `description`, and value `label` and `summary`. `label` defaults to the value's `name`.

```json
{"kind": "record_desk", "id": "desk", "records": ["rec101", "rec102"],
 "ledger": {"id": "ledger", "title": "Civic Ledger"},
 "inspect": {"id": "records", "title": "Civic Records"},
 "diff": {"id": "diff", "title": "Archival Diff", "sections": []},
 "pending": {"id": "pending", "title": "Pending Drafts"}}
```

Each view is optional, and the desk generates only the views it is given:

| View | Contents |
| --- | --- |
| `ledger` | One untitled text section per record: "NAME — title: LABEL". "[DRAFT -> PENDING]" is appended while a different value is pending. |
| `inspect` | Four sections per record, all titled with the record's name: the heading and description, "Official status: LABEL", "Pending draft: LABEL" (only while a draft is pending) and "Allowed values: …". A text adapter selects them by title. |
| `diff` | For each record with a pending draft: "R: OLD -> NEW (summary)", followed by the first commit guard that would currently refuse, as "  Commit requirement: …". The author's raw Core `sections` follow. |
| `pending` | One property list titled "Pending drafts", one entry per record labelled with its name. Text-layer selectors such as a bare `stamp` read this list. |

`discard_all` (default `true`) adds a hidden action `<id>_discard_all`. In one Core transaction it clears every pending draft and emits `discard_done_text`, default "Discarded {count} pending draft(s).", where `{count}` is the number cleared. With nothing pending it refuses with `discard_none_text`, default "There are no pending drafts to discard." That refusal changes no state, step or RNG. Both texts are literal apart from `{count}`. The action adds one entity, `<id>_desk`, whose counter is bounded by the number of records. Official values, revision counters and journals are untouched.

**Size.** Some views grow with the square of a record's value count *V*, because Core variants enumerate (official, pending) pairs:
- the `ledger` has *V*² variants per record;
- the `diff` summary has *V*(*V* − 1) variants per record.

The inspection view grows linearly. Errata's five records, with three to five values each, give a 16,819-byte ledger and a 16,729-byte diff, the latter including the authored ripples. Watch records with many values against the S byte cap.

## Unordered deductions

```json
{
  "kind": "deductions",
  "id": "analysis",
  "evidence_kind": "Evidence",
  "allow_when": {"op": "and", "items": [
    {"op": "prop_eq", "entity": "$a", "prop": "visible", "value": true},
    {"op": "prop_eq", "entity": "$b", "prop": "visible", "value": true}
  ]},
  "self_lines": ["Comparing a document with itself proves nothing."],
  "no_match_lines": ["No match."],
  "pairs": [{
    "id": "alignment",
    "evidence": ["log", "map"],
    "first_lines": ["The sequence matches."],
    "repeat_lines": ["Already established."]
  }]
}
```

Declare the evidence kind and entities in raw Core or an earlier preset. Both IDs must be members of that kind. Each pair has an author-selected ID and two distinct evidence IDs; reverse duplicates are rejected, not silently overwritten. `allow_when` is required and must express the author's evidence-access rule for both bound entities. `discover_when` defaults false to avoid an ambient Cartesian affordance list; it can be explicitly authored if bounded. The generated `analysis_compare` action has typed parameters `a` and `b`; it preserves binding order while recognizing either order of the pair. A self comparison uses self_lines, an unmatched comparison uses no_match_lines. The first successful match sets `analysis_insight_<pair>`'s `seen` boolean, emits first_lines and applies optional ordered `on_discover` Core effects. A repeated pair emits repeat_lines only. One shared `analysis_insight_kind`, one state entity per pair; no global flag slab, no duplicated counter, no automatic view exposing hidden evidence. Authors can display discovered summaries using conditional text and reference the flag in predicates. Visibility of text nouns is independently enforced by the external adapter; typed event access is enforced by the authored Core guard.

## Bounds, parity and remaining work

Structural counts are preflighted, all generated declarations go through Composer ownership/collision and incremental byte/node accounting, generated rule/effect lists use BoundedList, and emitted bytes must pass the existing Core compiler and snapshot closure. Replacements and raw fragments retain their existing behavior. No new runtime dependency.

The frozen Python reference `sillymotives/think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233`, `src/thinkbrain/declarative_v2/schema.py` and `living_records.py::commit_record_state`, specifies a **global** latest-64 history, with turn, record, from, to and revision, evicting oldest entries; `tests/test_engine_005b_living_records.py::test_living_records_bounded_history_and_save_restore` tests a cap of two. This slice deliberately implements bounded revision counters, not that history, and does not silently substitute per-record or shorter history. A future bounded history representation must preserve ordered eviction and rollback, and address the Python-turn versus Core-step distinction. Shared total/redaction counters can be ordinary authored commit effects; no implicit global counter is introduced. The generic record's default narrative is intentionally different from Errata, and per-action replacements or authored lines can customize it. Full source-derived Errata re-authoring, cross-record histories, complete supplemental conformance, and generic dialogue remain open. Do not declare M3a.2 or M3 complete.

New regression tests exercise a non-Errata fixture: staged/cleared draft, forbidden and absent drafts, ordered guard refusal, post-mutation ripple rollback, explicit restore, revision ceiling, independent record domains, self/no-match and reverse/repeat deductions, hidden/wrong-kind evidence, failed first-discovery rollback, save/restore, deterministic lowering, ID ownership/collision and exact structural boundaries. Hosted tests and independent review still required at the new exact head.
