# M3a.2b: bounded global revision journal feasibility

> **Superseded for authoring by the [journal preset](M3A2B-JOURNAL-PRESET.md).** This probe and its tests are kept as historical evidence.

**Status:** test-only creator-side feasibility candidate, not an author preset, complete Errata history, schema freeze or Core change. Stacked on #54 at aecb4be387247c2a5b0e94f74ebe04c8d5a90accb1ca53dbe73ee09cd751a942. No new limits, dependencies or product milestone.

Frozen Python reference `2a358130`, `src/thinkbrain/declarative_v2/living_records.py::commit_record_state`, appends {turn, record, from, to, revision} and evicts the oldest entries globally (default 64). This test isolates retention, cross-record order, atomic append and replay; it deliberately records a journal **sequence**, not Python's turn.

## Representation

- One ordinary control entity, N slot entities (N=2 or 64).
- One mutable many-to-one cursor relation and N immutable successor edges forming a ring.
- Each slot contains sequence (0 = empty), record ID, from/to values and new revision. Shared sequence increments once per successful record commit; the cursor identifies the next overwrite. Counter bounds are explicit for the test world (200 global, 100 per record).
- The test-only transform calls a typed append block before the existing successful commit effects. The bound slot is stable across the append; old official/pending values are captured before either is overwritten, and the new revision is copied/adjusted. Enum domains differ, so explicit bounded literal-to-text mapping is used, with a rejecting fallback. Existing ordered guard/no-draft refusal branches remain unchanged.
- All writes, including advancing the cursor, are provisional; a later causal rejection discards the append and record mutation. No per-commit shifting or growth of slot count. Reconstruct ordered entries from debug inspection by sequence for the test only. No automatic player-visible history or hidden-value disclosure.

## Acceptance tests

The two tests lower the existing Relay Registry fixture, attach ordinary Core declarations, compile through the normal creator bypass and default limits, alternate different record domains over more than two complete wraps, compare every entry to an independent VecDeque, assert cursor/empty-slot invariants, verify a post-append rejection while overwriting an occupied slot, restore at and after the first wrap, and compare an independent replay. Final player observation must not expose journal entities. Run `cargo test --locked -p thinkbrain-cli revision_journal_tests`.

## Unresolved

This is not a production lowering preset. No actual Python turn mapping, chronological player-visible history, record visibility policy, global overflow policy beyond the test bound, explicit ownership/composition integration or arbitrary-save cross-property invariant proof. In particular, strict Core restore validates typed state, not arbitrary author-defined ring consistency. Do not claim full parity on the basis of these tests. Need observed exact-head CI, measured resource/closure evidence at real Errata scale, and independent review before designing the public creator convenience. No local Rust execution claimed. Retain M3a.2 as open.
