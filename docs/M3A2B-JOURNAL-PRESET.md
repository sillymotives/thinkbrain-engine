# M3a.2b: bounded revision journal preset

**Status:** owner-authorized creator-side slice (Duncan, 7 December 2026), stacked on #62. It turns the #56 feasibility probe into a reusable preset with Python turn-mapping parity. No Core, limit, profile, default, dependency or format change. Not a format freeze. M3a.2 stays open until Errata uses it and review completes.

## Authoring

Declare the journal before any record that uses it, then name it on each record:

```json
{"kind": "journal", "id": "registry", "capacity": 64, "max_sequence": 1000},
{"kind": "record", "id": "reg01", "initial": "condemned", "max_revisions": 100,
 "journal": "registry", "values": [{"id": "condemned"}, {"id": "sound"}]}
```

- `capacity` (1..=999): entries kept. Python's default is 64. The active tier's entity limit usually binds first: under tier S a 64-slot journal uses 65 of 256 entities.
- `max_sequence` (positive): the most journalled commits the world allows. **Overflow policy: the commit is refused.** Once the sequence reaches its bound, the next journalled commit is a normal scrubbed refusal and changes nothing. Python has no such bound, so choose one far above the world's real commit count. A high value such as 1,000,000 costs nothing extra: sparse snapshot closure budgets every `Int` at the same size whatever its bound (GEM-030).
- A journal is global across every record that names it, like Python's history. Records without `journal` are not recorded.
- An unknown journal, a journal declared after the record, or a record or other preset ID used as a journal is refused at lowering.

## What it generates (direct lowering)

- `<j>_journal_kind` with `sequence`; entity `<j>_journal`.
- `<j>_journal_slot_kind` with `sequence`, `revision` (both bounded by `max_sequence`; a record's revision never exceeds the global sequence), and `record`, `from_value`, `to_value` (text, 64 bytes, the authoring-identifier maximum); entities `<j>_journal_slot_000` onward.
- Relations `<j>_journal_cursor` (mutable, control to next slot to overwrite) and `<j>_journal_next` (immutable ring).
- Per journalled record, a block `<record>_journal_append`. Record lowering calls it first in every successful commit branch, before `official` changes, so it captures the old official and pending values. It then copies the revision + 1, increments the sequence and advances the cursor.

All writes are provisional in the commit's Core transaction. A guard refusal never reaches the append. A rejecting ripple or overflow rolls back the entry, the record change and the cursor together. No view, action or affordance is generated, so the journal is not player-visible unless the author writes a view.

## Python parity and the turn mapping

Frozen oracle `sillymotives/think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233`, `living_records.py::commit_record_state`: each commit appends `{turn, record, from, to, revision}` and evicts the oldest past the cap.

| Python field | Rust journal |
| --- | --- |
| `record`, `from`, `to`, `revision` | Stored per entry, exact. |
| Order and eviction | Ring of `capacity` slots ordered by `sequence`. |
| Position in history | `sequence` = Python `_tb_records_total_commits` after that commit. |
| `turn` | **Host-side.** Mapped by the host, not stored in Core state. |

Why turn is host-side: Python's `Engine._command_turn` increments `turn` for every command with a verb, including refusals, unknown verbs and observation commands, and keeps it when a commit's ripple is rolled back. Core's `step` advances only on committed events, and Core has no expression for it. Storing turn in Core would need a Core change (out of scope in maintenance mode), and even then it would not count refusals. In the oracle, history is never read by a view, condition or output (`get_record_history` has no callers), so the turn affects saved state only, not play. A host that needs Python turn numbers counts commands the same way and records which turn produced each new sequence (`TurnMap` in the tests). That mapping is host state and is not in the save, so turns do not survive a restore on another host. After an in-host restore to an earlier save, `TurnMap` forgets the sequences that no longer exist, so later commits that reuse those numbers get fresh turns (GEM-030). `journal_entries` matches exact slot IDs (`<journal>_journal_slot_` plus three digits), never a bare prefix.

**Evidence.** `tools/journal/oracle_history.py` runs the oracle's own `_hydro_registry_story` (seed 40) for history caps 2 and 64 over 20 commands, including refusals, a guard refusal, `look` and an unknown verb, and writes `fixtures/authoring/journal_parity_oracle.json`. The test `history_matches_frozen_python_oracle_with_host_turns` replays the same commands against an equivalent Rust world. After every command it compares the full retained history (turn, record, from, to, revision) and checks sequence == Python total commits. At the end Core's step is below Python's turn, which is the divergence the host mapping resolves. A deliberately swapped from/to capture fails this test.

Regenerate: `python3 -I tools/journal/oracle_history.py <oracle checkout> > fixtures/authoring/journal_parity_oracle.json` (refuses any other oracle commit).

## Measured (debug CLI, 7 December 2026)

Two-record hydro world, 70 journalled commits through `thinkbrain checkpoint`:

| Journal | Lowered Core | Save after 70 commits |
| --- | --- | --- |
| none | 9,593 bytes | 466 bytes |
| capacity 2 | 15,586 bytes | 822 bytes |
| capacity 64 | 26,188 bytes | 8,389 bytes |

Per journalled commit: one block call, eight effects, and two first-match selections over the record's value count. The lowered world passes the existing Core compiler, including snapshot closure, under the default (S) admission.

## Tests

`cargo test --locked -p thinkbrain-cli journal_tests`: Python parity (caps 2 and 64), ring order against a `VecDeque` model across wraps (capacities 1, 3 and 64), sequence overflow refusal leaving state byte-identical, rejecting ripple discarding the entry, save/restore mid-ring continuing identically, no journal text in player observation, deterministic lowering and validation errors. The #56 probe tests remain as historical evidence.

## Still open

- A commercial adventure uses this preset; its history-parity evidence is kept with that adventure's private qualification. The public suite covers the preset with `journal_tests` and the synthetic seed vault.
- Restore validates typed state, not author-level ring consistency. A tampered save can misplace the cursor or reorder sequences; behaviour stays bounded, but entries may read out of order. Not a safety issue; noted for the Reader's save trust model.
- Python's `record_commit` effect with `explicit_value`/`bypass_guards` has no Rust equivalent yet.
- Dialogue (M3a.3), Stranger's Quill II. Do not claim M3a.2 or M3 complete.
