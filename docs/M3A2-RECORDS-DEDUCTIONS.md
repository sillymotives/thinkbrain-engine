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

Generated IDs (inspectable directly via `thinkbrain compile <author.json> --list-actions`): `relay_record_kind`, `relay_record` with typed `official`, `pending`, `revisions`; `relay_draft_<value>` for each declared value, `relay_restore`, `relay_discard`, `relay_commit`. All actions are zero-parameter typed events. The original value is a compile-time constant rather than duplicated mutable state. Drafting the official value clears any pending draft; restore stages the initial value (even if normal drafting of that value is forbidden); discard clears pending only. Draft and restore never enact official change. A no-pending discard/commit refuses. A draft of a non-draftable value refuses. A no-op draft of the current official value may commit a narrative-only logical step, as distinguished from a refusal.

Commit evaluates ordered `commit_guards` (each `{deny_when: <Core predicate>, text: <refusal template>}`) against committed state, after checking that a draft exists. First matching refusal wins. Successful commit writes official, clears pending, increments the record's revision counter, emits the selected value's commit lines, applies optional instance `on_commit` effects, then selected value `on_commit` effects. Ordinary triggers/endings follow the existing transaction. Any failure, including overflow or a rejecting causal ripple, rolls back all state and provisional output. Author-supplied effects must respect the preset-owned state; raw Core and replacement escape hatches are intentional and do not sandbox authors from their own game rules.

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
