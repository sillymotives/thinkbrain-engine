# MISSION HOMECOMING-002: The Open Workshop — Review Bundle

- **Lead:** Anti
- **Coordination:** Umbral and Kai
- **Independent reviewer:** Gem
- **Branch:** `feat/homecoming-002-open-workshop` (stacked cleanly on BABEL-004 `#81` @ `8570418d4aac1e5dc0a5bbdb81b81e7cbb08a4bc83a860102565d16da25d56f7`)
- **Scope:** Creator-side Workshop usability (`crates/thinkbrain-cli`, `docs/`, `fixtures/examples/lantern_watch/`). Zero changes to `crates/thinkbrain-core`, `crates/thinkbrain-platform-probe`, `ExecutionBudgets`, `PersistenceParameters`, conservative S defaults, or any existing budgets.

---

## 1. Verified Baselines (All Preserved Untouched)

| PR / Branch | Head | Status |
| --- | --- | --- |
| `#81` (`feat/babel-004-common-tongue`) | `8570418d4aac1e5dc0a5bbdb81b81e7cbb08a4bc83a860102565d16da25d56f7` | Preserved untouched (parent base) |
| `#79` (`errata/palimpsest-002-t5`) | `37a2786e` | Verified via scratch test-merge |
| `#78` (`errata/palimpsest-002-t4`) | `b321202b` | Preserved untouched |
| `#77` (`feat/babel-003-tempered-tongue`) | `443d2805` | Preserved untouched |
| `#76` (`errata/palimpsest-002-t3-followups`) | `547c71a5` | Preserved untouched |

---

## 2. Commit Stack (Independently Reviewable per Agent)

1. **`700fb2b826e27c3fe55c58b960d5fc08e5e797b52259d5abf49887d7c75e7e4f`** — **Agent I (The Lantern):**
   - Added `TextCompileError { path, message }` with `format_plain()` (`presentation::plain` ANSI/control-sequence sanitization) across `text.rs`, `text/grammar.rs`, `text/scribe.rs`, and `text/interpreter.rs`.
   - Every sidecar validation and budget-rejection error now reports its exact JSON path and field context (`$.schema_version`, `$.world_id`, `$.routes[i].*`, `$.phrases.<name>[j]`, `$.lexicon[i].*`, `$.patterns[i].*`, `$.reads[i].*`, `$.selectors[i].*`, `$.diagnostics[i].*`, `$.presentation.*`), and unknown-action errors direct authors to `thinkbrain compile <world> --list-actions`.
   - Added `Adapter::compile_with_report(core, aliases, admission_tier)` returning `TextBudgetReport` while keeping `Adapter::compile` backwards-compatible.
   - Added 3 unit tests (`lantern_tests`) covering every sidecar section, ANSI sanitization, and compile/runtime budget accounting.

2. **`17228a6291bb6969a5ac7007f2f60c1c04679aa28e1750b65b3c99def36311e0`** — **Agent II (The Surveyor):**
   - Added `thinkbrain check-text <author.json|world.json> --aliases <aliases.json> [--json]` (honoring `--admission <conservative|workshop-experimental>`).
   - Separately reports **compile-time utilisation (`used / limit`)** (source bytes, source nodes, exact routes, max routes per phrase, phrase groups, max variants per group, lexicon entries, compiled patterns zero-slot/slotted/max expansion, compiled reads, compiled selectors, compiled diagnostics, capture-first diagnostics, diagnostic index refs, effective phrase-group diagnostic expansions) from **runtime per-command ceilings** (`MAX_INPUT_BYTES`, `MAX_REFERENCES`, `MAX_MATCH_WORK`, `MAX_SECTION_FILTERS`, `MAX_AUTHORED_LINES`, `MAX_AUTHORED_LINE_BYTES`, `MAX_GROUP_REFS_PER_TEMPLATE`, `MAX_OPTIONALS_PER_TEMPLATE`).
   - Structured `--json` error reporting distinguishes `world_read`, `world_compile` (with Core `CompileDiagnostic`s), `sidecar_read`, and `sidecar_compile` (with exact JSON path).
   - Updated player-facing `play-text` failure hint to `"Text playtest could not be prepared. Use check-text for author diagnostics."` without leaking author paths, action IDs, or hidden declarations.
   - Added 4 CLI integration tests in `crates/thinkbrain-cli/tests/workshop_tools.rs`.

3. **`4f03e9104b4a26425ce7105b269dc80e1e8f371e19a39ea21039ecb502182714`** — **Agent III (The Cartographer):**
   - Added `thinkbrain compile <author.json|world.json> --list-actions [--json]` exposing every action ID, category, label, parameter list (`name`, `kind`, `scoped`), owner (`core` or preset ID), `preset_kind`, and `replaced` flag — supporting both `thinkbrain-author-exp-1` and raw `thinkbrain-core-exp-1`.
   - Added `thinkbrain compile <author.json|world.json> --report [--json]` reporting authored vs. lowered bytes/nodes against the selected admission tier, section counts/limits/sizes, declaration attribution by owner/preset/replacements (including `initial_relations` edge ownership), and per-view byte/node/section breakdowns.
   - Preserved `compile --emit-core` byte-for-byte; strictly creator-side CLI tooling (not exposed in Reader or player-facing modes).
   - Added 2 CLI integration tests in `crates/thinkbrain-cli/tests/workshop_tools.rs`.

4. **`d62e0b1ca406e56e75f45b0830e4d1785578ee278df479eb079e2a58003aae53`** — **Agent IV (The Librarian):**
   - Audited and updated active authoring guides:
     - `docs/WORLD-CORE-AUTHORING-GUIDE.md`: updated from retired `thinkbrain-core-exp-0` / `thinkbrain-snapshot-exp-1` to `thinkbrain-core-exp-1` / sparse `thinkbrain-snapshot-exp-2`, documented `blocks` / `call_block`, updated CLI commands, marked `exp-0` historical/retired.
     - `docs/M3A1-SPATIAL-AUTHORING.md`: updated from retired `thinkbrain-author-exp-0` to `thinkbrain-author-exp-1`, linked new presets and discovery tools.
     - `docs/M3A2-RECORDS-DEDUCTIONS.md`: documented `compile --list-actions` / `--report` for discovering generated record and deduction action IDs.
     - `docs/TEXT-ADAPTER-EXP1.md`: documented `check-text`, `EntityList`+`affordances` vs `PropertyList` visibility semantics, `{slot}` vs `@group` budget guidance, and slot consistency.
   - Authored unified stranger-ready guide `docs/WORKSHOP-AUTHORING-GUIDE.md` covering all required authoring topics plus the objective **Stranger's Quill II Environment & Acceptance Checklist** (no adventure content or coaching).
   - Added verified runnable starter example `fixtures/examples/lantern_watch/{author.json,grammar.json,events.json}` and automated end-to-end tests in `workshop_tools.rs` covering every CLI command (`compile --emit-core`, `--list-actions`, `--report`, `validate`, `check-text`, `run`, `play-text`, split `checkpoint`) plus live verification of the `lamp.json` example extracted directly from `docs/WORLD-CORE-AUTHORING-GUIDE.md`.

5. **`0df7e9a5e097e19263196e41f89c0f70b0bb6e6a4f30092ad494e1fbed8cf0a6`** — `rustfmt` cleanup.

---

## 3. Verification & Qualification Evidence

### Formatting, Clippy, and Workspace Tests (Local)
- `cargo fmt --all -- --check`: PASS (0 diffs).
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: PASS (0 warnings).
- `cargo test --workspace --locked`: PASS (100% green across `thinkbrain-core`, `thinkbrain-platform-probe`, and `thinkbrain-cli`, including 51 CLI unit tests, 8 `workshop_tools` integration tests, 4 `babel_sentinel` security tests, 8 `checkpoint` tests, 14 `second_pint` tests, 7 `spatial_authoring` tests, 5 `curiosity_text` tests, 4 `errata` tests, and 4 `cli_smoke` tests).
- `git diff 8570418d --stat`: 0 files touched in `crates/thinkbrain-core/` or `crates/thinkbrain-platform-probe/`.

### Combined Errata T5 Compatibility Check (`origin/errata/palimpsest-002-t5` @ `37a2786e`)
Verified in a clean detached scratch worktree (removed after verification):
- Two minor mechanical merge points when reconciling `#75`/`#76`/`#79` with `#81` + HOMECOMING-002:
  1. `Preset::RecordDesk(_) => "record_desk"` in `author.rs`'s `Preset::kind_name` match.
  2. `section_separators` limit check in `text/scribe.rs` returning `TextCompileError::at(format!("{base}.section_separators"), ...)`, while preserving both `separator` (`section_separators`) and `self.show_section_titles.unwrap_or(true)` (Typesetter).
- **Errata T5 real-world tool measurements:**
  - `compile fixtures/errata/author.json --list-actions`: 48 actions discovered cleanly under default `--admission conservative`.
  - `compile fixtures/errata/author.json --report`: authored `188,918 B / 5,679 nodes` → lowered `228,814 B / 12,103 nodes` (`87.3%` of conservative `262,144 B`), attributed across `core` (40.5%), `desk (record_desk)` (19.4%), `errata (deductions)` (7.6%), `rec105` (6.9%), `rec102` (5.8%), `rec104` (4.9%), `rec103` (4.9%), `ledger (journal)` (4.9%), `rec101` (4.7%); 9 views itemized (`ledger` 16,819 B and `diff` 16,729 B largest).
  - `check-text fixtures/errata/author.json --aliases fixtures/errata/grammar.json`: `VALID TEXT SIDECAR errata_clerk` (`97,436 / 524,288 B`, `4,036 / 65,536 nodes`, `90 / 1,024` exact routes, `29 / 256` phrase groups, `429 / 8,192` lexicon entries, `1,512 / 4,096` compiled patterns, `36 / 512` reads, `7 / 256` selectors, `368 / 512` compiled compact diagnostics with `485` total effective variants and max `54 / 128` per diagnostic).
- **Errata T5 test suite in merged tree:**
  - `tests/errata.rs`: **5/5 PASS**.
  - `tests/workshop_tools.rs`: **8/8 PASS**.
  - `thinkbrain-cli` unit tests: **72/73 PASS** (including `random_sessions_preserve_record_journal_and_rollback_invariants`, `restore_at_every_step_then_replay_is_identical`, `observations_never_disclose_hidden_state`, `gem_033_interleavings_through_play_change_nothing`, and `errata_history_matches_the_oracle_after_every_command`). The sole failure (`text::errata_t4_tests::look_and_inventory_match_their_contracts`) is the expected pinned BABEL-004 Request 6 Typesetter inventory prefix assertion (`"Carrying: - Folio #409..."` → `"- Folio #409..."` once Umbral updates the pinned assertion after `#81` merges).

### Functional WASI Qualification (`wasm32-wasip1`, `wasmtime 48.0.11`)
- Toolchain: `rustc 1.100.1 (20ddd0171 2026-11-25)`, `wasmtime 48.0.11 (4a166e807 2026-12-04)` (tarball SHA256 `662d75719d9619feb70f4b365592c195dc9f62adf9707d4c7f10b0feac938192`).
- `tools/wasi/verify-wasi.sh` at `0df7e9a`: **ALL checks passed** (all Core WASI tests, 51/51 CLI WASI unit tests, and 20/20 byte-identical native vs WASI differential checks across validate, deterministic replay, authoring lowering, grammar/read-only `play-text`, and cross-target checkpoint save/restore).
  - Release sizes: native `1,442,376 B` (`638,726 B` gzip -9), WASI `1,117,415 B` (`369,499 B` gzip -9).
- Additional native vs WASI byte-identical verification on new HOMECOMING-002 CLI commands (`lantern_watch`):
  - `compile --list-actions --json`: PASS (`sha256=1ba349a8d3a66ce4e3b69e25e4a0daa2f370151d69fd810a467e95bd0add563e`)
  - `compile --report --json`: PASS (`sha256=3357064e52053d90dfa9bb6f00afb58debd71c6475ea5bafd1a557dfdb217d65`)
  - `check-text --json`: PASS (`sha256=cb178e0ed52d9a7c8ba094f16942da1bab884d02f4745656f47e389b2838b3b6`)

---

## 4. Recommendation

**GO** (pending exact-head hosted CI green and Gem's independent review). All T6 usability gaps (`Lantern`, `Surveyor`, `Cartographer`, `Librarian`) are resolved cleanly on top of `#81` without touching Core, widening any budget, or leaking creator internals into player surfaces. The Workshop environment and objective acceptance checklist are ready for Stranger's Quill II.
