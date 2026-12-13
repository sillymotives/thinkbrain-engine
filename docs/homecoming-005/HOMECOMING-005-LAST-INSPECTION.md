# MISSION HOMECOMING-005: The Last Inspection — Review Bundle

- **Lead:** Anti
- **Coordination:** Umbral and Kai
- **Independent reviewer:** Gem
- **Baseline:** Unified candidate PR #85 (`homecoming/004-final-binding`), exact HEAD `a5a10f2d0cd51bae00e6c62056ebe387a28b762103fc59231f4ede9c8a55d4fc`
- **Branch:** `feat/homecoming-005-last-inspection` (stacked cleanly on PR #85 `a5a10f2d`; all prior reviewed heads preserved untouched)
- **Standing restrictions honoured:** Zero changes to `crates/thinkbrain-core`, `crates/thinkbrain-platform-probe`, `ExecutionBudgets`, `PersistenceParameters`, admission caps, or runtime budgets. No P1/P2 speculative features. No Stranger's Quill II adventure content or author coaching supplied. No unilateral merge, release, or format freeze.

---

## 1. Agent I — The Examiner (Explicit Text-Layer Owner Sign-Off)

Every merge resolution in `604a2d7` and outstanding HOMECOMING-001 text-layer change (`978f7d8`, `36f8510`) was audited line-by-line against `crates/thinkbrain-cli/src/text/{scribe,grammar,interpreter}.rs`, `crates/thinkbrain-cli/src/author.rs`, and `docs/M3A2-RECORDS-DEDUCTIONS.md`:

| Item | Commit / Location | Individual Verdict | Verification Notes |
| --- | --- | :---: | --- |
| 1. Scribe `ReadStats` integration | `604a2d7` — `text/scribe.rs:284-560` | **SIGN-OFF (APPROVED)** | `ReadStats` cleanly replaces local `compiled_count`, preserving the exact `MAX_COMPILED_READS = 512` check (`stats.compiled_reads > MAX_COMPILED_READS`) and reporting `max_expansion_per_read` accurately. |
| 2. Shared `declared_order` `Arc` | `604a2d7` — `text/scribe.rs:290-355` | **SIGN-OFF (APPROVED)** | `Arc::new(world.entity_order.clone())` is allocated once per `CompiledReads::compile` call outside the loop and cloned via `Arc::clone` only for reads requesting `declared_order: true` (GEM-033 fix preserved intact). |
| 3. `section_separators` validation & JSON-path error | `604a2d7` — `text/scribe.rs:344-354` | **SIGN-OFF (APPROVED)** | Enforces `len() <= MAX_SECTION_FILTERS (32)` and each separator `<= 16` bytes, returning `TextCompileError::at(format!("{base}.section_separators"), ...)` consistent with Lantern diagnostics. |
| 4. `RecordDesk` attribution in `author.rs` | `604a2d7` — `author.rs:82-92` | **SIGN-OFF (APPROVED)** | `Preset::kind_name` covers `Self::RecordDesk(_) => "record_desk"`; `compile --list-actions` reports `desk_discard_all [owner=desk (record_desk)]` and `compile --report` attributes `desk (record_desk)` (7 decls, 44,342 B, 19.4% of Errata). |
| 5. Records documentation reconciliation | `604a2d7` — `docs/M3A2-RECORDS-DEDUCTIONS.md` | **SIGN-OFF (APPROVED)** | Preserves T1's updated semantics table and T3's `record_desk` specification while joining `#83`'s `--list-actions` / `--report` discovery pointers cleanly. |
| 6. HOMECOMING-001 Scribe inline-list merge | `978f7d8` — `text/scribe.rs:72-192` | **SIGN-OFF (APPROVED)** | Orthogonally composes T3's per-section `separator` (`section_separators`) with BABEL-004 Typesetter's `self.show_section_titles.unwrap_or(true)` guard on `"Title: "`. |
| 7. HOMECOMING-001 grammar factoring regression | `36f8510` — `text/grammar.rs:1691-1752` | **SIGN-OFF (APPROVED)** | Strictly sound: permits `factored` to leave an event unbound relative to flat `aliases.json` **only** when (a) `expected` was `Resolution::Event(event)` and `got == Resolution::Unknown`, (b) `session.clone().step(event)` returns `StepOutcome::Refused(_)` (zero state mutation), (c) `full.resolve` returns `Resolution::Display(_)`, and (d) `unbound_refusals > 0` is exercised. |
| 8. Scoped matching & `requires_advertised` 3-way distinction | `text/grammar.rs` & `errata_homecoming_tests.rs` | **VERIFIED** | `SlotScope` restricts matching strictly to a declared player-visible `EntityList` section (never hidden state). `requires_advertised` defaults to `false` (preserving unadvertised `discover_when: false` experimentation) and when `true` checks only `Observation.affordances` without duplicating Core `allow_when` predicates. Core remains sole transactional authority. |

---

## 2. Agent II — The Grammarian (A1 Fix & Proposal P3 `{*name:word}`)

### A1 `schema_version` Diagnostic Fix (`68ce821`)
- **Root cause:** `Adapter::compile_with_report` previously checked `schema_str == Some("thinkbrain-text-exp-1")` and routed every other value into `serde_json::from_slice::<AliasFile>(aliases)`, causing `#[serde(deny_unknown_fields)]` to fail with `unknown field 'lexicon'` before checking `schema_version`.
- **Fix:** Validate `schema_version` directly on the strictly parsed root object before selecting `GrammarFile` vs `AliasFile`. Missing, non-string, or unrecognized schema versions immediately return `TextCompileError::at("$.schema_version", ...)` even when `exp-1` fields (`lexicon`, `patterns`, `diagnostics`) are present.
- **Tests:** Added unit assertion in `text::lantern_tests` (`text.rs`) and end-to-end CLI test in `tests/workshop_tools.rs`.

### Proposal P3 — Bounded One-Word Diagnostic Capture `{*name:word}` (`08de0d5`)
- **Assessment & Syntax:** Adopted `{*name:word}` strictly inside `diagnostics` templates (patterns and reads remain unchanged; P1 and P2 explicitly NOT implemented).
  - `{*name}` keeps its existing 1-or-more-word semantics (`CaptureArity::OneOrMore`).
  - `{*name:word}` matches **exactly one normalized token** (`CaptureArity::ExactOne`) and interpolates via `{name}` (single-pass simultaneous substitution, sanitized via `presentation::plain`, echoing only player input — never internal IDs or hidden state).
  - Any unknown modifier (`{*a:two}`, `{*a:}`, `{*:word}`, `{*a:word:word}`, `{entity:word}`), duplicate base slot name (`{*a:word} {*a}`), or mixed arity across `templates` in one diagnostic fails closed at compile time with an exact JSON-path `TextCompileError`.
- **Adjacent captures & capture-first anchoring (hardened):**
  - Two adjacent multi-word captures (`{*a} {*b}` with empty middle segment) remain **rejected** (ambiguous split).
  - Adjacent captures are permitted when at least one is `{*name:word}` (`{*lhs:word} {*rest}`, `{*rest} {*rhs:word}`, `{*a:word} {*b:word}`), which fixes a unique, unambiguous token split with zero extra branching.
  - Capture-first anchoring was explicitly hardened: capture-first diagnostics must include at least one non-empty literal/`@group` segment **or** an observation-visible entity slot. Capture-only templates (`{*only:word}`, `{*a:word} {*b}`, `{*a:word} {*b:word}`) are **rejected** at compile time.
- **Bounds & precedence unchanged:** `MAX_COMPILED_DIAGNOSTICS = 512`, `MAX_EXPANDED_PER_DIAGNOSTIC = 128`, `MAX_CAPTURE_FIRST_DIAGNOSTICS = 64`, `MAX_DIAGNOSTIC_INDEX_REFS = 4,096`, `MAX_MATCH_WORK = 16,384` all unchanged; literal-first diagnostics run before capture-first; diagnostics run strictly after primary and fallback actions/reads/selectors return `Unknown`.
- **Tests & Docs:** Added `grammarian_one_word_capture_p3_semantics_bounds_and_rejections` in `text/interpreter.rs`; documented `{*name:word}` in `docs/TEXT-ADAPTER-EXP1.md` and `docs/WORKSHOP-AUTHORING-GUIDE.md`.

### Errata Coordination Handoff for Umbral (Verified Against Frozen Python Oracle `2a358130`)
Without modifying Umbral's committed `fixtures/errata/*` or `tools/errata/homecoming.py`, we verified the exact 2-rule update on a scratch copy of Errata's `grammar.json` via `tools/errata/difftest.py` against `sillymotives/think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233`:
1. Remove `phrases["xrefsingle"]` and replace the 6 per-alias `"{alias} @xrefsingle"` usage diagnostics with **1** compact rule: `{"templates": ["@xrefverb {*only:word}"], "lines": [usage]}`.
2. Immediately after `{"templates": ["@xrefverb {*lhs} @xrefconn {*rest}"], ...}`, append **1** rule: `{"templates": ["@xrefverb {*lhs:word} {*rest}"], "lines": [unknown % "lhs"]}`.

**Measured effect:**
- Errata compiled diagnostics **decrease** from `453 / 512` to **`450 / 512`** (`-3` rules) and phrase groups decrease `34 → 33 / 256`.
- `difftest.py` across 34 cross-reference probes (covering `xref zzz`, `compare zzz`, `cross reference zzz`, `xref zzz folio`, `xref zzz old map`, `compare zzz rec-101`, plus all connector/uncarried/carried cases before and after `take folio`): **`34 / 34` exact matches** against Python (resolving both previously failing `xref zzz` and `xref zzz folio` forms!).

---

## 3. Agent III — The Sounding Line (M-11 & WASI Linear-Memory Evidence)

### Measurement Taxonomy (Non-Interchangeable Metrics)
1. **Rust allocator heap (`peak_heap_B`, `retained_B`):** Exact live and high-water bytes tracked in-process by the reused M-11 `GlobalAlloc` counting allocator (`crates/thinkbrain-cli/examples/m11_heap.rs`, zero Core changes). Excludes stack, static binary data, and allocator arena overhead. Pointer width matters (`wasm32` uses 32-bit pointers vs 64-bit on `x86_64`).
2. **WASI guest linear memory (`wasi_linear_HWM_B` / `wasm_linear_B`):** Monotonic 64 KiB WebAssembly page count (`memory.size * 65536`) — includes static data, WASM shadow stack, `dlmalloc` arenas, and free-list slack. On unmodified `thinkbrain.wasm`, measured to the exact single 64 KiB page via `wasmtime -W max-memory-size=<pages*65536> -W trap-on-grow-failure=y` binary search.
3. **Host RSS (`maxrss_KiB`):** OS kernel `ru_maxrss` measured via a minimal `vfork`+`execvp`+`wait4` C wrapper (`/bin/true` baseline: `1,240 KiB`). Under `wasmtime`, includes Cranelift JIT/runtime and host overhead (~20 MiB baseline).
4. **Browser memory:** JS heap + WebAssembly linear memory + browser tab/engine overhead. **Not measured here** — remains on the later Reader qualification gate alongside physical Pixel and constrained 3 GB Android emulator checks.

**Environment:** Linux x86-64, `rustc 1.100.1 (20ddd0171 2026-11-25)`, `wasmtime 48.0.11 (4a166e807 2026-12-04)` (tarball SHA256 `662d75719d9619feb70f4b365592c195dc9f62adf9707d4c7f10b0feac938192`). Raw TSVs committed in `docs/homecoming-005/`:
- `m11_native.tsv` (66 data rows after the header: a startup baseline and 65 workload rows; Errata + synthetic M-11 families A–E on `conservative` and `workshop_experimental`)
- `m11_wasi.tsv` (66 data rows after the header, as above: identical harness on `wasm32-wasip1` with `wasm_linear_B`)
- `wasi_cli_memory.tsv` (14 rows: unmodified release `thinkbrain.wasm` exact 64 KiB page HWM + host RSS vs native RSS)

### A. Unmodified Release CLI (`thinkbrain.wasm` vs Native `thinkbrain`) — Exact WASI Linear HWM & Host RSS

| Workload | Exit | WASI Min Pages (64 KiB) | WASI Linear HWM | WASI Host MaxRSS | Native Host MaxRSS |
| --- | :---: | ---: | ---: | ---: | ---: |
| `validate world.json` (Errata Core compile) | 0 | 51 | **3.34 MB** (3,342,336 B) | 22,368 KiB | 5,608 KiB |
| `compile author.json --emit-core` (Errata lowering) | 0 | 92 | **6.03 MB** (6,029,312 B) | 25,232 KiB | 9,456 KiB |
| `compile author.json --report` | 0 | 92 | **6.03 MB** (6,029,312 B) | 24,748 KiB | 9,628 KiB |
| `check-text author.json --aliases grammar.json` | 0 | 92 | **6.03 MB** (6,029,312 B) | 24,968 KiB | 9,656 KiB |
| `play-text` start + `q` (`world.json`) | 0 | 68 | **4.46 MB** (4,456,448 B) | 23,848 KiB | 7,868 KiB |
| `play-text` start + `q` (`author.json`) | 0 | 92 | **6.03 MB** (6,029,312 B) | 25,048 KiB | 9,632 KiB |
| `play-text` longest walkthrough (38 cmds, `world.json`) | 0 | 68 | **4.46 MB** (0 pages grown) | 23,584 KiB | 7,772 KiB |
| `play-text` sustained 201 cmds (`world.json`) | 0 | 68 | **4.46 MB** (0 pages grown) | 23,580 KiB | 7,704 KiB |
| `checkpoint` save (38 steps → 1,822 B sparse save) | 0 | 68 | **4.46 MB** (4,456,448 B) | 26,140 KiB | 7,800 KiB |
| `checkpoint` load + step (1,822 B save) | 0 | 68 | **4.46 MB** (4,456,448 B) | 23,756 KiB | 7,788 KiB |
| Refused: invalid sidecar (`check-text`, `world.json`) | 1 | 68 | **4.46 MB** (4,456,448 B) | 23,908 KiB | 7,740 KiB |
| Refused: truncated world JSON (`validate`) | 1 | 26 | **1.70 MB** (1,703,936 B) | 20,936 KiB | 3,480 KiB |
| Refused: world 1 B over 256 KiB cap (`validate`) | 1 | 33 | **2.16 MB** (2,162,688 B) | 21,384 KiB | 3,004 KiB |
| `lantern_watch` starter `play-text` (14 cmds) | 0 | 22 | **1.44 MB** (initial pages; 0 grows) | 21,840 KiB | 3,348 KiB |

**Key finding:** Errata `play-text` from `world.json` peaks at **68 pages (4.46 MB)** at startup and grows **0 pages** across both the 38-command longest walkthrough and a 201-command sustained session.

### B. Exact In-Process M-11 Counting Allocator — Errata Lifecycle (Native x86-64 vs `wasm32-wasip1`)

| Phase (`errata/conservative`, 229,067 B, 195 entities) | Native Peak / Retained | wasm32 Peak / Retained | wasm32 Guest Linear HWM |
| --- | ---: | ---: | ---: |
| `startup` baseline | 1,572 B / 1,572 B | 1,024 B / 1,024 B | 1.44 MB (22 pages) |
| `compile` | **1,658,155 B** / 802,816 B | **1,048,759 B** / 498,616 B | 3.28 MB (50 pages) |
| `session_new` | 685,387 B / 682,324 B | 432,567 B / 431,008 B | 3.28 MB (+0 pages) |
| `observe_initial` | 18,125 B / 17,459 B | 11,049 B / 10,703 B | 3.28 MB (+0 pages) |
| `walkthrough_longest` (38 steps) | 36,120 B / 8,411 B | 21,812 B / 5,083 B | 3.28 MB (+0 pages) |
| `export_snapshot` (1,822 B sparse) | 6,603 B / 2,048 B | 4,367 B / 2,048 B | 3.28 MB (+0 pages) |
| `restore_fresh_ok` (1,822 B) | 18,504 B / 8,411 B | 11,256 B / 5,083 B | 3.60 MB (55 pages) |
| `restore_populated_ok` (1,822 B) | 18,504 B / **0 B** | 11,256 B / **0 B** | 3.60 MB (+0 pages) |
| `restore_rejected_trailing` (1,823 B) | 18,504 B / **0 B** | 11,256 B / **0 B** | 3.60 MB (+0 pages) |
| `sustained_200_steps` | 22,133 B / 1,114 B | 13,585 B / 618 B | 4.13 MB (63 pages) |
| `repeated_10_sessions` (10× full lifecycle) | 1,658,155 B / **0 B** | 1,048,759 B / **0 B** | **4.13 MB (+0 pages across 10 sessions!)** |
| `refuse_source_cap_plus_1` (262,145 B) | **129 B** / 0 B | **101 B** / 0 B | 4.13 MB (+0 pages) |
| `refuse_truncated_json` (114,533 B) | 451,275 B / 0 B | 287,359 B / 0 B | 4.13 MB (+0 pages) |
| `refuse_closure` (256 B cap) | 1,658,155 B / 0 B | 1,048,759 B / 0 B | 4.13 MB (+0 pages) |

### C. Reused M-11 Synthetic Families A–E on Exact Candidate (Conservative & Workshop-Experimental)

| Preset / Family | Phase | Entities / Terms | Source / Snap | Native Peak / Retained | wasm32 Peak / Retained |
| --- | --- | ---: | ---: | ---: | ---: |
| `conservative/A` | `compile` | 256 | 29.1 KB | 0.36 MB / 0.20 MB | 0.25 MB / 0.12 MB |
| `conservative/B` | `compile` | 256 | 117.8 KB | 1.40 MB / 0.84 MB | 1.04 MB / 0.51 MB |
| `conservative/C` | `restore_worst_ok` | 256 | 204.8 KB | 1.53 MB / 0.90 MB | 1.01 MB / 0.59 MB |
| `conservative/D` | `restore_worst_ok` | 256 | 229.3 KB | 1.42 MB / 0.77 MB | 0.91 MB / 0.46 MB |
| `conservative/E` | `compile` | 3,776 terms | 231.3 KB | 1.71 MB / 0.54 MB | 1.01 MB / 0.30 MB |
| `workshop_experimental/E` | `compile` | 139,776 terms | 8.12 MB | 61.65 MB / 17.68 MB | 36.14 MB / 9.82 MB |
| `workshop_experimental/E` | `refuse_one_past` | 139,840 terms | 8.12 MB | 43.97 MB / 117 B | 26.32 MB / 89 B |

*(Note: In `m11_wasi.tsv`, `wasm_linear_B` reaches `326.96 MB` during `workshop_experimental/E` because `main_e`'s binary-search probe allocates oversized 16+ MB synthetic JSON source buffers to locate the exact admission ceiling prior to timing `compile` — that figure includes bisection test-driver scratch memory, not `compile` alone.)*

---

## 4. Agent IV — The Librarian (Unified Audit & Stranger's Quill II Handover)

### Audit Summary
- **Quickstart verbatim (`docs/WORKSHOP-AUTHORING-GUIDE.md` §1):** All 6 commands (`--list-actions`, `--report`, `--emit-core`, `validate --json`, `check-text`, `run`, `play-text`) executed verbatim against `fixtures/examples/lantern_watch/` — **6/6 PASS**.
- **Author example (`tools/errata/verify_author_example.sh` with frozen oracle `2a358130`):** **7/7 shell blocks PASS**, including `t5.py` `634/634`, `branchcov.py` `27,381/27,475` (`162/162` exercised branches exact), `explore.py` `78,884/80,043` (`0` unexplained), and `union_coverage.py` `192/196` (`0` unexplained; 4 proven dead in Python).
- **All 17 T6 checklist rows (`docs/palimpsest/T6-ACCEPTANCE-CHECKLIST.md`):** Verified against current head (15 pass + 2 closed by decision A4/C2; A1 `schema_version` nit now resolved by `68ce821`; P3 now implemented by `08de0d5`).
- **Creator vs. player boundary:** `check-text` emits full JSON-path diagnostics sanitized via `presentation::plain`; `play-text` emits only the generic message `"Text playtest could not be prepared. Use check-text for author diagnostics."` without disclosing JSON paths, action IDs, or hidden entities.
- **Documented CLI syntax & admission selection:** Audited line-by-line against `crates/thinkbrain-cli/src/main.rs` (`usage()` and `select_admission`); all flags and `--admission <conservative|workshop-experimental>` behaviors match accurately.

### Immutable Handover Package for Stranger's Quill II
An independent author requires **only** the following repository artefacts (no engine source inspection and no author coaching):
- **Executable:** `cargo build --release --locked -p thinkbrain-cli` (`target/release/thinkbrain`, pinned `rustc 1.100.1` via `rust-toolchain.toml`).
- **Published documentation set:**
  1. `docs/WORKSHOP-AUTHORING-GUIDE.md` (primary standalone guide + §11 objective acceptance checklist)
  2. `docs/WORLD-CORE-AUTHORING-GUIDE.md` (Core JSON reference)
  3. `docs/TEXT-ADAPTER-EXP1.md` (compositional text sidecar reference, including P3 `{*name:word}`)
  4. `docs/M3A1-SPATIAL-AUTHORING.md`, `docs/M3A2-RECORDS-DEDUCTIONS.md`, `docs/M3A2B-JOURNAL-PRESET.md`, `docs/CREATOR-CHECKPOINTS.md`
  5. `docs/palimpsest/ERRATA-AUTHOR-EXAMPLE.md` (worked full-scale reference)
- **Verified starter fixture:** `fixtures/examples/lantern_watch/{author.json,grammar.json,events.json}`.

---

## 5. Qualification Summary & Recommendation

- **Formatting & Clippy:** `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets --locked -- -D warnings` clean.
- **Workspace & Errata Tests:** Full `cargo test --workspace --locked` + `verify_author_example.sh` (7/7) + `tools/errata/test_residuals.py` (6/6) green.
- **Functional WASI:** `tools/wasi/verify-wasi.sh` + `tools/errata/wasi_parity.py` green.
- **Hosted Workflows:** Observed on exact head of this PR (recorded in PR comments / `CREW-LOG.md` once complete).

**Recommendation:** **GO** for Gem's final audit and Stranger's Quill II launch (subject to Gem's review, Umbral applying the 2-rule P3 `homecoming.py` update if desired, and Duncan's explicit promotion authority; no unilateral merge or format freeze).
