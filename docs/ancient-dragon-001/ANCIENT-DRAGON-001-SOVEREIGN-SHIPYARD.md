# ANCIENT-DRAGON-001: The Sovereign Shipyard — Review Bundle

**Mission Lead:** Anti  
**Coordination:** Umbral and Kai  
**Independent Review:** Gem  
**Branch:** `feat/ancient-dragon-001-sovereign-shipyard`  
**Base Candidate (preserved untouched):** PR #87 (`homecoming/006-trial-freeze`), exact HEAD `84fc3b44f9d15b8563273e531a937a65957e044b3be8bb3b548abd9c413f981e`  
**Hosted Compute Guardrail:** Zero hosted workflows manually triggered or re-run; `.github/workflows/*.yml` untouched; zero packages installed; zero Core/admission/budget changes.

---

## 1. Executive Verdict

- **Sovereign Local Qualification Tooling & Documentation (`tools/shipyard/*`, `docs/shipyard/*`):** **GO** (ready for Gem review and owner adoption).
- **Hosted Workflow Policy Changes (`.github/workflows/*.yml`):** **HOLD** pending explicit owner approval of `docs/shipyard/HOSTED-CI-POLICY.md`.
- **PR #87 (`84fc3b44`) `android-emulator` Gate:** **UNEXECUTED (NOT A REGRESSION)** — proven hosted compute/spending-limit exhaustion (both attempts failed in 2s with `runner_id: 0`, `steps: []`, and GitHub's billing-cap annotation; zero Core/probe/M2a/M2b diff from 6/6 green `ea5be677`). Remains unexecuted until run locally on Sanctuary or at a future hosted gate.

---

## 2. Agent-by-Agent Report

### Agent I — The Quartermaster (Workflow Audit & PR #87 Investigation)

- Audited `.github/workflows/ci.yml`, `.github/workflows/platform-qualification.yml`, and `.github/workflows/landfall-qualification.yml` alongside M3 `errata`, `memory`, and `wasi` suites.
- **Finding 1 (Zero hosted-only dependencies):** Every single check across Rust CI, M2a, M2b, WASI, Errata, and M-11 memory executes locally on Debian with pinned toolchains/SDKs. Hosted infrastructure adds only ephemeral VM isolation and GitHub PR badges. Full matrix published in `docs/shipyard/SOVEREIGN-SHIPYARD-GUIDE.md` §1.
- **Finding 2 (PR #87 `84fc3b44` `android-emulator` forensic proof):**
  - `ThinkBrain Rust CI` (`runs/48611106240`): **SUCCESS**.
  - `M2a Platform Qualification` (`runs/48611106060`): `browser-wasm` & `android-native` **SUCCESS**.
  - `M2b Landfall Qualification` (`runs/48611106142`): `browser-persistent` (`149387187760`) **SUCCESS**, `android-apk` (`149387245170`) **SUCCESS**.
  - `android-emulator` attempt 1 (`149386824013`, `18:05:42Z`–`18:05:44Z`, 2s) and attempt 2 (`149387185289`, `18:06:12Z`–`18:06:14Z`, 2s): both `runner_id: 0`, `steps: []`, exact check-run annotation: *"The job was not started because recent account payments have failed or your spending limit needs to be increased. Please check the 'Billing & plans' section in your settings"*.
  - `git diff ea5be677..84fc3b44 --stat` confirms zero modifications to `crates/thinkbrain-core/`, `crates/thinkbrain-platform-probe/`, `tools/m2a/`, or `tools/m2b/`.

### Agent II — The Mechanic (Unified Local Runner & Browser Probes)

- Added `tools/shipyard/qualify.py` (pure Python 3 stdlib, single documented entrypoint):
  - Selectable profiles (`m3-local`, `darkstar`, `sanctuary`, `pixel10pro`, `all`) and individual suites (`native`, `errata`, `memory`, `wasi`, `browser-m2a`, `browser-m2b`, `android-m2a`, `android-apk`, `android-emulator`, `android-physical`).
  - Reuses existing scripts verbatim (`tools/wasi/verify-wasi.sh`, `tools/errata/test_residuals.py`, `tools/errata/verify_author_example.sh`, `tools/errata/wasi_parity.py`, `tools/m2a/*`, `tools/m2b/*`) with zero relaxed assertions.
  - Records exact 40-char `git_head`, `branch`, `dirty` status, machine specs (OS, kernel, CPU, RAM, `/dev/kvm`), pinned toolchain versions, exit codes, timings, per-suite logs, and SHA-256 artifact hashes into `<out>/manifest.json` (`thinkbrain-shipyard-evidence-1`) and `<out>/SUMMARY.txt`.
  - Fail-closed guarantees: exit `2` on missing pinned dependency or unknown suite; exit `1` on suite failure or dirty working tree under `--require-clean`; `--resume` skips a prior pass **only** when `git_head`, `git_dirty`, `suite_options`, log file, and every recorded artifact SHA-256 match identically.
- Updated `tools/m2a/browser-probe.cjs` and `tools/m2b/browser-persistent.cjs`:
  - Preserves `chromium` as the default engine (auto-detecting `/usr/bin/google-chrome`, `/usr/bin/chromium`, `/usr/bin/chromium-browser` when `CHROME_BIN` is unset) and keeps every Chromium assertion unchanged.
  - Adds `BROWSER_ENGINE=firefox` support (default for `--profile darkstar`) preserving loopback gzip fetch, offline replay, browser restart, server shutdown (`requests === requestsAtShutdown`), `navigator.serviceWorker.controller`, and 503 missing-asset rejection.
- Added `tools/shipyard/test_qualify.py`: 13 unit & mutation tests covering profile defaults, pinned toolchain rejection, `--require-clean`, fail-closed missing deps, and 6 distinct `--resume` tamper/mismatch mutations (`13 passed, 0 failed`).

### Agent III — The Ancient Dragon (Hardware Profiles & M3/M4 Separation)

- Published hardware-specific commands, prerequisites, and output locations in `docs/shipyard/SOVEREIGN-SHIPYARD-GUIDE.md` §4 for:
  - **Darkstar** (legacy Lenovo IdeaCentre A720, Debian 13, i7-3630QM 8 CPUs, 15 GiB RAM, `/dev/kvm` rw): native, Errata, M-11 memory retention, WASI, Firefox/WASM.
  - **Sanctuary** (owner build host): full automated qualification including Chromium M2a/M2b, Android NDK r28c 3-ABI JNI + release APKs (`SHA256SUMS`), and 16 KiB Android 36 KVM emulator.
  - **Pixel 10 Pro** (physical `arm64-v8a`): offline `physical-arm64` qualification reusing Sanctuary's `SHA256SUMS` APK bundle without altering device radios.
- Enforced strict separation between **M3 development qualification** (Core/Workshop/Errata/WASI/M2a+M2b probe) and **M4 Reader qualification** (future Reader shell, UI soak, constrained Android & Pixel 10 Pro Reader gates).

### Agent IV — The Accountant (Sustainable Hosted CI Policy)

- Published `docs/shipyard/HOSTED-CI-POLICY.md` (proposal only — `.github/workflows/*.yml` untouched):
  - Quantified per-push duplication: bare `pull_request:` fires 6 jobs on every draft/stacked/docs push, downloading NDK r28c (722 MB) twice, compiling `thinkbrain-platform-probe` four times, and booting the 16 KiB Android emulator even when Core/probe are untouched.
  - Proposed 5 policy rules preserving 100% of assertions: (1) local-first `qualify.py` during dev, (2) `concurrency:` cancellation, (3) draft/stacked-PR quiet mode + deliberate integration gates, (4) path-scoped PR platform triggers (keeping `main` & `workflow_dispatch` unfiltered), and (5) single-build `SHA256SUMS`-verified artifact reuse.
  - Standing zero-spend and governance guardrails: `$0` spending cap without owner approval, no unilateral workflow edits, no unauthorized self-hosted runners, no waived gates.

---

## 3. Live Clean-Tree Verification Evidence on Darkstar

Executed on clean working tree at commit `b4a11cba4f2b41a99675201204e3d1068567b285a9a06d0f199df9a31ecf5b59` (`dirty=False`):

- **Host:** Debian GNU/Linux 13 (trixie), kernel `6.12.113+deb13-amd64`, `x86_64`, Intel Core i7-3630QM (8 CPUs), `16335636 KiB` RAM, `/dev/kvm=rw`.
- **Toolchains:** `rustc 1.100.1 (20ddd0171 2026-11-25)` (`x86_64-unknown-linux-gnu`, `wasm32-wasip1`), `python3 3.13`, `Mozilla Firefox 153.7.0esr`, `adb 1.0.41`.

### A. Unit & Mutation Suite (`tools/shipyard/test_qualify.py`)

- `python3 -I tools/shipyard/test_qualify.py -v`: **13 passed, 0 failed** (`0.340s`).

### B. Fail-Closed Preflight (`--profile darkstar --check-only`)

- Exit code: **`2`** (`Overall Verdict: INCOMPLETE_MISSING_DEPENDENCY`)
- `native`: `ready` (`rc=0`)
- `memory`: `ready` (`rc=0`)
- `wasi`: `blocked_missing_dependency` (`rc=2`) — missing `wasmtime`
- `browser-m2a` / `browser-m2b` (`selected=firefox`): `blocked_missing_dependency` (`rc=2`) — missing `rustup target wasm32-unknown-unknown`, `node`

### C. Clean-Tree Local Qualification (`--suites native,memory,errata --oracle .../think-brain-engine-ref-2a358130 --require-clean`)

- Exit code: **`0`** (`Overall Verdict: PASS`)
- **`native`** (`209.10s`, `rc=0`):
  - `cargo fmt --all -- --check`: PASS
  - `cargo clippy --workspace --all-targets --locked -- -D warnings`: PASS
  - `cargo test --workspace --locked`: **305 passed, 0 failed, 2 ignored**
  - 6 micro-worlds `validate --json` & `run --seed 42 --json`: PASS
  - Release CLI (`target/release/thinkbrain`): `1,533,440 B` raw (`676,097 B` gzip -9), `sha256=8fba5b252a9f757b45fa890e4f9d6356bdb13c1c959dc557dd89af99040d44e1`
- **`memory`** (`11.25s`, `rc=0`):
  - `m11_native.tsv` (`sha256=8cfcc365011206d1b4bb2bb8020dea93437f176dc31c62fc705bf8ce56d58678`):
    - `errata/conservative compile`: `peak_heap_B = 1,658,155`, `retained_B = 802,816`, `16.69 ms`
    - `errata/conservative sustained_200_steps`: `peak_heap_B = 22,133`, `retained_B = 1,114`, `56.88 ms`
    - `errata/conservative repeated_10_sessions`: `peak_heap_B = 1,658,155`, **`retained_B = 0`** (verified zero heap leak across 10 sessions), `290.48 ms`
- **`errata`** (`52.53s`, `rc=0`):
  - `tools/errata/test_residuals.py`: **6 passed, 0 failed**
  - `tools/errata/verify_author_example.sh` (with frozen Python oracle `2a358130`): **7/7 shell blocks PASS**
  - Creator discovery artifacts generated and hashed: `errata_list_actions.json`, `errata_compile_report.json`, `errata_check_text.json`.
- **Live `--resume` verification:** Re-running the exact command with `--resume --require-clean` verified all 3 suites and all 5 artifact SHA-256 hashes immediately (`skipped_resumed`, exit code `0`, `Overall Verdict: PASS`).

---

## 4. Commit & Scope Verification

`git diff 84fc3b44 --stat` confirms **zero edits** to `crates/`, `fixtures/`, or `.github/workflows/`:

- `tools/shipyard/qualify.py` (new)
- `tools/shipyard/test_qualify.py` (new)
- `tools/m2a/browser-probe.cjs` (engine-aware Chromium/Firefox support; Chromium default unchanged)
- `tools/m2b/browser-persistent.cjs` (engine-aware Chromium/Firefox support; Chromium default unchanged)
- `docs/shipyard/SOVEREIGN-SHIPYARD-GUIDE.md` (new)
- `docs/shipyard/HOSTED-CI-POLICY.md` (new)
- `docs/ancient-dragon-001/ANCIENT-DRAGON-001-SOVEREIGN-SHIPYARD.md` (this review bundle)

---

## 5. Unresolved Limitations (Explicit & Honest)

1. **Darkstar optional toolchains not installed:** Respecting the standing no-install guardrail, `wasmtime`, `node`/`npm`/`playwright@1.51.1`, and `wasm32-unknown-unknown` were not installed on Darkstar. Consequently, `wasi`, `browser-m2a`, and `browser-m2b` on Firefox were verified only through fail-closed preflight (`exit=2`) and line-by-line probe review; live execution awaits owner-approved setup on Darkstar or Sanctuary.
2. **Sanctuary & Pixel 10 Pro execution pending:** `android-m2a`, `android-apk`, `android-emulator` (including closing PR #87's unexecuted `android-emulator` gate), and `android-physical` await execution by Duncan on Sanctuary and Pixel 10 Pro using the commands in `docs/shipyard/SOVEREIGN-SHIPYARD-GUIDE.md`.
3. **Hosted workflow files unchanged:** `.github/workflows/*.yml` still carry bare `pull_request:` triggers until Duncan approves applying `docs/shipyard/HOSTED-CI-POLICY.md`. Opening this Draft PR will evaluate GitHub's existing triggers (at `$0` cost while the spending cap is exhausted), and no manual workflow dispatches or reruns have been or will be issued.
4. **M4 Reader qualification remains a separate future gate:** M3 development qualification does not certify the M4 Reader UI or constrained-device Reader soak.
