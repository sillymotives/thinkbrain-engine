# Mission BABEL-003: The Tempered Tongue — Review & WASI Qualification Bundle

**Lead:** Anti  
**Independent reviewer:** Gem (GEM-032 / GEM-033 follow-ups)  
**Coordination:** Kai and Umbral  
**Branch:** `feat/babel-003-tempered-tongue` (stacked on `#73` `8df1948c`; preserves `#73` independence from Open Horizon `#61`/`#69` and Errata `#68`/`#70`/`#71`/`#75`/`#76`)

Core remains in maintenance mode (zero `crates/thinkbrain-core` changes). Conservative S defaults and execution/persistence budgets are unchanged. All reviewed heads (`#69`, `#72`, `#73`, `#74`, `#75`, `#76`) are preserved untouched.

---

## 1. Verified Operational Baselines

| Ref / PR | Exact Full SHA | Status |
| --- | --- | --- |
| `main` | `d2845bd7ad2e5cb3ccc5100bae2e55e9f934673008ab7edb45c622c4c6fa8180` | Verified |
| `#69` (`feat/babel-001-expand-n`) | `a62176767e33ae44c1ec38dbef418d3b0c6ffa2a18a2badabe0ad62657990e4c` | GEM-032 GO |
| `#72` (`feat/babel-001-grammar`) | `a1278f92778eed8af0af58b851f5e8d149db31ed33936417d760f86e083fcd14` | GEM-032 GO |
| `#73` (`feat/babel-002-workshop-text`) | `8df1948ccb866c5728f2e1f400703e123874876e5290a9f0c32d76914357fe84` | GEM-032 GO |
| `#74` (`feat/babel-002-secret-grammar`) | `f660cd6397174150e7be778d3a3fc6be1c778e2bb7e4d8ed501233ca38c74a95` | GEM-032 GO |
| `#75` (`errata/palimpsest-002-t3`) | `e580e59dffe37438f74cdaedec6e28f7dd6e53050f8682f72b4fb4fb5d2d7c94` | GEM-033 GO |
| `#76` (`errata/palimpsest-002-t3-followups`) | `547c71a5a00009acf269b9906de27880c10ec34b7c3580bbdb342c42922acd89` | Umbral GEM-031/033 follow-ups (includes hoisted Scribe `Arc`) |
| Frozen Python oracle | `2a3581306b2c4bad1125395189d96da60248e233` | Verified |

---

## 2. Agent Summaries & Resolution of Review Findings

### Sentinel — The Silent Ending (GEM-032 Finding #1)
- **Defect:** `PresentationConfig::has_ended_response(&self)` checked `!ended_lines.is_empty() || !ended_by_id.is_empty()` globally rather than for the specific ending reached. Reaching an unconfigured ending (or one explicitly mapped to `[]`) kept `text::play` in a silent prompt loop printing zero lines per command, and `Adapter::resolve` returned `Resolution::Display(vec![])`.
- **Fix (`crates/thinkbrain-cli/src/text/interpreter.rs`, `crates/thinkbrain-cli/src/text.rs`):**
  - Replaced global `has_ended_response()` with per-ending `ended_template_for(ending_id)`, `has_ended_response_for(ending_id)`, and `render_ended(ending_id) -> Option<Vec<String>>`.
  - `text::play` exits immediately with `ExitCode::SUCCESS` whenever `obs.ended` has no resolved response for that ending (and defensively returns `ExitCode::SUCCESS` inside the loop if `render_ended` returns `None`).
  - `Adapter::resolve` returns `Resolution::Unknown` when ended without a resolved response for `ending_id`.
- **Verification (`sentinel_silent_ending_loop_and_post_ending_invariants`):** Real two-ending Core world (`ending_a`, `ending_b`) driven through `text::play` and `Adapter::resolve` covering:
  1. Unconfigured ending (`ending_b` when only `ending_a` is in `ended_by_id`) → immediate exit (`ExitCode::SUCCESS`), 1 prompt total, `resolve` returns `Unknown`.
  2. Configured ending (`ending_a`) → repeated commands (valid action phrases, numbered affordance `1`, unknown commands) print the configured reminder and never call `Session::step` (canonical snapshot and `inspect_debug()` match a 1-step control session byte-for-byte), exiting cleanly on `q`.
  3. Configured ending + EOF → prints `End of input.` and exits `ExitCode::SUCCESS` with zero extra steps.
  4. Explicit empty override (`ended_by_id: {"ending_a": []}` alongside non-empty `ended_lines`) → immediate clean exit on `ending_a`, default `ended_lines` preserved on `ending_b`.
  5. Ordinary termination (no `ended_lines` / `ended_by_id`) → unchanged immediate exit.

### Scribe — The Measured Word (GEM-032 Finding #2 & GEM-033 Arc Audit)
- **Defects closed (`crates/thinkbrain-cli/src/text/scribe.rs`, `crates/thinkbrain-cli/src/text/interpreter.rs`):**
  - Metered inline `EntityList` rendering (`charge(work, items.len())?`), `Text` section lines (`charge(work, 1)?` per line), `PropertyList` rendered entries (`charge(work, 1)?` per emitted entry), and authored header/lines/empty/footer lines without increasing `MAX_MATCH_WORK` (`16_384`).
  - Metered `CompiledSelector::evaluate` per section-title filter check (`1 + section_titles.len()`) and per scanned `PropertyList` entry (`charge(work, 1)?` inside `for entry in entries`), plus emitted lines.
  - Rejected duplicate selector case labels at compile time (`"selector contains duplicate case label"`).
  - Bounded selector `section_titles` using `scribe::MAX_SECTION_FILTERS` (`32`, rejecting `33` with `"selector section filter limit exceeded"`).
- **Exact boundary tests:**
  - `scribe_meters_inline_lists_and_text_lines_without_mutating_state`: verifies exact `MAX_MATCH_WORK` boundary (`16_382` inline items succeeds; `16_383` aborts atomically to `Unknown`; `16_385` text lines aborts; snapshot and debug state byte-identical).
  - `scribe_selector_bounds_duplicate_labels_and_entry_metering`: verifies `section_titles` exact boundary (`32` accepted / `33` rejected), duplicate case label rejection, and exact selector entry work boundary (`16_377` entries succeeds; `16_378` aborts; snapshot unchanged).
- **GEM-033 Scribe `Arc` finding:** `declared_order` does not live on `#73` (it was introduced in Umbral's `#75` `e580e59d`). Umbral already resolved the per-read `Arc` allocation in `#76` (`547c71a5`, hoisting one shared `Arc::new(world.entity_order.clone())` outside the loop). Per Section 3 (*"Avoid applying shared grammar changes twice"*), `declared_order` is intentionally not duplicated onto `#73`; our zero-conflict test merge with `#76` (`547c71a5`) verified the single shared `Arc` remains intact with 274/274 workspace tests passing. (Optional micro-optimization for future cleanup: lazy `Option<Arc<...>>` via `get_or_insert_with` avoids even that single compile-time clone when no read sets `declared_order: true`.)

### Interpreter — The First Voice (GEM-032 Finding #3)
- **Defect:** Exact fallback patterns, exact fallback reads, and exact fallback selectors were previously evaluated in the same pass as primary exact candidates — before primary exact reads/selectors and before primary slotted patterns/reads. An exact fallback read or selector ordered ahead of a primary (or overlapping a primary slotted action) rendered/evaluated and burned `work` before primary resolution completed, potentially exhausting `MAX_MATCH_WORK` and killing a valid primary.
- **Fix (`crates/thinkbrain-cli/src/text/grammar.rs`, `scribe.rs`, `interpreter.rs`):**
  - Sorted every primary/fallback bucket (`exact_patterns`, `patterns`, `reads.exact`, `reads.slotted`, `selectors.exact`) by `fallback` (`false` before `true`) at compile time.
  - Split `Grammar::resolve` cleanly into three strict phases:
    1. **Phase 1 (Primary only):** exact primary patterns, exact primary reads, exact primary selectors, slotted primary patterns, slotted primary reads (each using `take_while(|x| !x.fallback)` so zero work is charged for fallback entries). Any collision returns `Ambiguous`; any match returns immediately.
    2. **Phase 2 (Fallback only, reached iff `primary` is `None`):** exact fallback patterns, exact fallback reads, exact fallback selectors, slotted fallback patterns, slotted fallback reads (each using `skip_while(|x| !x.fallback)` and returning `Ambiguous` immediately on collision).
    3. **Phase 3 (Diagnostics only, reached iff both `primary` and `fallback` are `None`):** cannot shadow valid primary or fallback actions/reads/selectors.
- **Verification (`interpreter_primary_precedence_before_fallback_rendering_and_work_accounting`):** Proves budget-exhausting fallback reads (`16_385` inline items) and fallback selectors (`16_385` property entries) declared ahead of exact primary reads, exact primary selectors, and overlapping primary slotted actions never consume work or block primary resolution, while preserving hidden-target non-disclosure, diagnostic non-shadowing, and intentional primary/fallback ambiguity.

---

## 3. Landfall — Functional WASI Qualification (`wasm32-wasip1`)

### Reproducible Runtime Environment
- **Compiler:** `rustc 1.100.1 (20ddd0171 2026-11-25)`
- **Target:** `wasm32-wasip1` (`rustup target add --toolchain 1.100.1 wasm32-wasip1`)
- **Runtime:** `wasmtime 48.0.11 (4a166e807 2026-12-04)`
  - Official archive: `wasmtime-v48.0.11-x86_64-linux.tar.xz`
  - SHA256: `662d75719d9619feb70f4b365592c195dc9f62adf9707d4c7f10b0feac938192`
- **Reproducible runner script:** `tools/wasi/verify-wasi.sh`

### Real WASI Runtime Defect Caught & Resolved
Executing `thinkbrain checkpoint` under real `wasmtime` exposed a runtime panic that compilation alone did not catch:
- `crates/thinkbrain-cli/src/checkpoint.rs:71` called `std::process::id()` to name the temporary checkpoint file, which panics unconditionally on `wasm32-wasip1` (`no pids on this platform`).
- **Fix:** Minimal `temp_scope_id()` helper (`std::process::id()` on non-WASI, `0` on `#[cfg(target_os = "wasi")]`), preserving the exact `create_new(true)` + `0..32` retry + `fs::hard_link` no-clobber publication protocol.

### Executed WASI Test Suites (Zero Failures)
| Suite | Target / Runner | Result |
| --- | --- | --- |
| `thinkbrain-core` (all 16 test binaries, `--test-threads=1`) | `wasm32-wasip1` / `wasmtime 48.0.11` | **168 passed, 0 failed, 1 ignored** |
| `thinkbrain-cli --bin thinkbrain` (Workshop, Babel II/III, Scribe, Interpreter, Sentinel, Errata 124-step observed grammar) | `wasm32-wasip1` / `wasmtime 48.0.11` | **44 passed, 0 failed, 0 ignored** |
| `cargo clippy --target wasm32-wasip1 -p thinkbrain-core --all-targets -- -D warnings` & `-p thinkbrain-cli --bin thinkbrain` | `wasm32-wasip1` | **Clean (0 warnings)** |

### Release Artifact Sizes (`rustc 1.100.1`)
- Native `thinkbrain` (`x86_64-unknown-linux-gnu`): `1,322,944 B` (`583,139 B` gzip -9)
- WASI `thinkbrain.wasm` (`wasm32-wasip1`): `1,006,609 B` (`331,169 B` gzip -9)

### Byte-for-Byte Native vs WASI Differential Results (20 / 20 Identical)
| Check | Bytes | SHA256 (Native == WASI) |
| --- | ---: | --- |
| `validate locked_door --json` | 268 | `2699bcd397521a85d0d1d7ce466d6eb6c42ab660ad233b4ba9d49a1a0bb39534` |
| `run locked_door --seed 42 --json` | 9,405 | `1155e0d33daaad399a486c9f72af55350a2adf2f3510c7a7451482533b59c642` |
| `validate errant_record --json` | 270 | `7c0d2c026745f646ca9b4e72408594bdeb9989e2dafb4bb81c721e2839954725` |
| `run errant_record --seed 42 --json` | 12,618 | `fb4bfca3483e7a75b8fe842359a088509ba1a1307779bcd51dd88783e356b83b` |
| `validate the_witness --json` | 268 | `9254e74a3a68b8113321f9e8b3e7b7866af149144a104e346e191a08308c175f` |
| `run the_witness --seed 42 --json` | 9,653 | `9e780f211ac8c81eb3ec640744dc0519b9a755860a057cdc2d105325fb402d8d` |
| `validate trial_world --json` | 270 | `287f1e2ca907381c554d403c5b5ba54d06ec94f0aad5c121ba73981c40a32dce` |
| `run trial_world --seed 42 --json` | 32,477 | `134907bcc1338524af6c6dd2ab9ad1c9ab757d9c63db56bf3e44e737a598688a` |
| `validate merchants_stall --json` | 273 | `88c8c33416e39c856f630d9630012c25307bcdf6abe842654c8eb89823a4c6e0` |
| `run merchants_stall --seed 42 --json` | 15,836 | `8a12c5aa09610436f9a25d6108d801f97c2c1da3d69f0b95fb4d29d54e6e6757` |
| `validate the_relay_tape --json` | 271 | `6c56f950abe9aca9a6db874656b353ab54647c235a52746b30afa21d24d51424` |
| `run the_relay_tape --seed 42 --json` | 29,341 | `3d8249a135b0e976f694854330b0a26caf2247463f740de8683b20cb790baae6` |
| `compile curiosity_workshop.json --emit-core` | 36,694 | `257a81d367882f6e3e67b03cde32446ebb39e9b2320b0484cd988753885bd3af` |
| `play-text curiosity_workshop` (grammar + reads + diagnostics + presentation) | 1,131 | `7fa8c39c899b8faac8f90c4e1ee42cd836525c2014260dff23e4218b66c6adde` |
| `play-text errata/world.json` (`grammar.json`, seed 101) | 11,666 | `370b8940d30cd2e6c781d0eb7931e7200db7b060b3945b1c0867d66bd64fe160` |
| `checkpoint locked_door` report JSON | 1,035 | `6d71f8948bb215c0f6653c87b89cd1dfb68f4b87cc629fc22dfacd120c0bfa49` |
| `checkpoint locked_door` canonical sparse save | 427 | `87b1ea3b16ea16e8e5dfc006705a2554cd0a29ef5f28e309de153ecf29925583` |
| Cross-target restore report (`native -> WASI` vs `WASI -> native`) | 1,035 | `859b6485898a202117139e4d274d7a9d6cd239860d3ebc0f8de1434f72c372c2` |
| Cross-target restored canonical snapshot (`native <-> WASI`) | 427 | `87b1ea3b16ea16e8e5dfc006705a2554cd0a29ef5f28e309de153ecf29925583` |
| Restored snapshot matches original canonical snapshot | 427 | `87b1ea3b16ea16e8e5dfc006705a2554cd0a29ef5f28e309de153ecf29925583` |

### Explicitly Unsupported WASI Preview 1 Capabilities
1. **OS subprocess spawning (`std::process::Command`):** WASI preview 1 provides no `fork`/`exec`, so `crates/thinkbrain-cli/tests/*.rs` subprocess integration tests (`babel_sentinel.rs`, `checkpoint.rs`, `cli_smoke.rs`, `curiosity_text.rs`, `errata.rs`, `second_pint.rs`, `spatial_authoring.rs`) cannot execute *as WASI guest binaries*. Equivalent end-to-end CLI execution is exercised directly via `wasmtime ... thinkbrain.wasm` in `tools/wasi/verify-wasi.sh`.
2. **OS threads (`std::thread::spawn`):** WASI preview 1 has no thread support; tests run with `--test-threads=1`, and `crates/thinkbrain-core/tests/predicate_dependencies.rs` uses its existing `#[cfg(target_os = "wasi")]` direct-execution path.
3. **Process IDs (`std::process::id()`):** Unsupported in WASI preview 1; resolved in `checkpoint.rs` via `temp_scope_id()`.

### Proposed Reproducible GitHub Actions WASI CI Gate
For Kai / owner authorization (not added unilaterally to `.github/workflows/`):

```yaml
  wasi-qualification:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: dtolnay/rust-toolchain@master
        with:
          toolchain: 1.100.1
          targets: wasm32-wasip1
      - name: Install pinned wasmtime v48.0.11
        run: |
          archive="$RUNNER_TEMP/wasmtime-v48.0.11-x86_64-linux.tar.xz"
          curl --fail --location --retry 3 --output "$archive" \
            https://github.com/bytecodealliance/wasmtime/releases/download/v48.0.11/wasmtime-v48.0.11-x86_64-linux.tar.xz
          echo "662d75719d9619feb70f4b365592c195dc9f62adf9707d4c7f10b0feac938192  $archive" | sha256sum --check
          tar -xJf "$archive" -C "$RUNNER_TEMP"
          echo "$RUNNER_TEMP/wasmtime-v48.0.11-x86_64-linux" >> "$GITHUB_PATH"
      - name: Run WASI Core, Workshop, and byte-exact native parity checks
        run: bash tools/wasi/verify-wasi.sh
```

---

## 4. Workspace & Errata Parity Verification

- **Standalone `feat/babel-003-tempered-tongue` (`rustc 1.100.1`):**
  - `cargo fmt --all -- --check`: clean
  - `cargo clippy --workspace --all-targets -- -D warnings`: clean
  - `cargo test --workspace --locked`: **259 passed, 0 failed, 1 ignored** (all existing Sentinel adversarial & mutation-audited regressions retained)
- **Zero-conflict test merge with `#76` (`547c71a5`, stacked on `#75` `e580e59d`):**
  - Automatic clean merge across `text.rs`, `grammar.rs`, `interpreter.rs`, `scribe.rs` (zero conflicts; single shared `Arc` preserved).
  - `cargo test --workspace --locked`: **274 passed, 0 failed, 1 ignored**.
  - `tools/errata/difftest.py` vs frozen Python oracle `2a358130`:
    - **124 / 124** walkthrough steps exact (`ending_1` 39/39, `ending_2` 22/22, `ending_3` 21/21, `ending_4` 12/12, `ripples` 30/30).
    - **17 / 17** feature probes exact (`tools/errata/probes/feature_probe.txt`).
