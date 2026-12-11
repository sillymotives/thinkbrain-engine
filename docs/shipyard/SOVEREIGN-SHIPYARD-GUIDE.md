# Sovereign Shipyard: Local Qualification Guide & Matrix

**Mission:** ANCIENT-DRAGON-001 — The Sovereign Shipyard  
**Baseline:** PR #87 (`homecoming/006-trial-freeze`), exact HEAD `84fc3b44f9d15b8563273e531a937a65957e044b3be8bb3b548abd9c413f981e`  
**Entrypoint:** `tools/shipyard/qualify.py`

This guide makes ThinkBrain's full qualification process reproducible on owner-controlled Debian hardware and physical Android devices without requiring paid hosted compute. All existing assertions, checksums, and acceptance criteria are preserved unchanged.

---

## 1. Qualification Matrix (Agent I — The Quartermaster)

An audit of all three GitHub Actions workflows (`.github/workflows/ci.yml`, `.github/workflows/platform-qualification.yml`, `.github/workflows/landfall-qualification.yml`) plus the M3 Errata, M-11 memory, and WASI qualification suites establishes that **zero checks genuinely depend on GitHub hosted infrastructure**. Hosted runners add only ephemeral VM isolation and GitHub PR status badges.

| Workflow / Gate | Job / Check | Local Suite (`qualify.py`) | Debian Executable? | Pinned Toolchain & Dependencies | Browser / Android Requirements | Hosted-Only Dependency? |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `ci.yml` | Format, Clippy (`-D warnings`), workspace tests, 6 micro-worlds validate & replay (seed 42), release CLI size | `native` | Yes | `rustc 1.100.1`, `cargo`, `rustfmt`, `clippy`, `python3` | None | None |
| M3 Errata Gate | `test_residuals.py`, `verify_author_example.sh`, `compile --list-actions/--report`, `check-text` | `errata` | Yes | `rustc 1.100.1`, `python3`, frozen oracle `think-brain-engine@2a358130` (`ORACLE`) | None | None |
| M3 Memory Gate | M-11 counting-allocator heap (`m11_heap`), repeated 10-session zero-retained check; optional WASI linear memory | `memory` | Yes | `rustc 1.100.1`; optional `wasm32-wasip1` + `wasmtime` for WASI linear memory | None | None |
| M3 WASI Gate | `tools/wasi/verify-wasi.sh` (Core + CLI unit tests, 6 micro-worlds, lowering, `play-text`, cross-target checkpoints) + optional `wasi_parity.py` (40 Errata sessions) | `wasi` | Yes | `rustc 1.100.1`, target `wasm32-wasip1`, `wasmtime` (`WASMTIME`), optional `ORACLE` | None | None |
| `platform-qualification.yml` (`M2a`) | `browser-wasm`: native probe ref, `wasm32-unknown-unknown` build, loopback gzip fetch + offline WASM replay (`tools/m2a/browser-probe.cjs`) | `browser-m2a` | Yes | `rustc 1.100.1`, target `wasm32-unknown-unknown`, `node`, `playwright@1.51.1` (`NODE_PATH`) | Chromium (`CHROME_BIN`) or Firefox (`FIREFOX_BIN` / Playwright bundled Firefox) | None |
| `landfall-qualification.yml` (`M2b`) | `browser-persistent`: persistent Service Worker cache, browser restart, server shutdown, cold offline reload & 503 negative asset check (`tools/m2b/browser-persistent.cjs`) | `browser-m2b` | Yes | `rustc 1.100.1`, target `wasm32-unknown-unknown`, `node`, `playwright@1.51.1` (`NODE_PATH`) | Chromium (`CHROME_BIN`) or Firefox (`FIREFOX_BIN` / Playwright bundled Firefox) | None |
| `platform-qualification.yml` (`M2a`) | `android-native`: 3-ABI JNI `cdylib` (`arm64-v8a`, `armeabi-v7a`, `x86_64`), ELF + 16 KiB `PT_LOAD` alignment (`tools/m2a/android-build.sh`) | `android-m2a` | Yes | `rustc 1.100.1`, targets `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`, Android NDK r28c (`Pkg.Revision = 28.2.13676358`) | NDK r28c only (no emulator or JDK required) | None |
| `landfall-qualification.yml` (`M2b`) | `android-apk`: 3-ABI JNI + signed release APKs + `check-apks.py` + `SHA256SUMS` (`tools/m2b/android-build.sh`) | `android-apk` | Yes | Same as `android-m2a` + Temurin/OpenJDK 21, Gradle 8.13, Android SDK `platforms;android-36`, `build-tools;36.0.0`, `python3`, `zip`/`unzip` | Android SDK + Gradle + NDK r28c (no emulator required) | None |
| `landfall-qualification.yml` (`M2b`) | `android-emulator`: verifies `SHA256SUMS`, boots/uses 16 KiB x86_64 Android 35 emulator, toggles airplane/radio off, cold offline replay (`tools/m2b/android-emulator.sh`) | `android-emulator` | Yes (with KVM) | `adb`, verified `android-apk` artifacts (`SHA256SUMS`), Android SDK `emulator` + `platforms;android-35` + `system-images;android-35;google_apis_ps16k;x86_64` | `/dev/kvm` R/W + running 16 KiB AVD visible to `adb devices` | None |
| M2b Physical Gate | Physical `arm64-v8a` APK verification & offline replay without altering device radios (`tools/m2b/android-device.sh ... physical-arm64`) | `android-physical` | Yes (host + USB) | `adb`, `sha256sum`, verified `android-apk` artifacts (`SHA256SUMS`) | Physical `arm64-v8a` Android device connected via USB (`adb devices`) with Airplane Mode set by operator | None |

---

## 2. Investigation of PR #87 (`84fc3b44`) `android-emulator` Failure

**Subject:** PR #87 (`homecoming/006-trial-freeze`), exact commit `84fc3b44f9d15b8563273e531a937a65957e044b3be8bb3b548abd9c413f981e`.

### Observed Hosted Evidence (GitHub Actions API, read-only inspection)

| Workflow | Run ID | Job | Job ID | Result | Duration | `runner_id` | Steps Executed |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `ThinkBrain Rust CI` | `48611106240` | `rust-ci` | — | **SUCCESS** | Full run | Assigned | All steps green |
| `M2a Platform Qualification` | `48611106060` | `browser-wasm` | — | **SUCCESS** | Full run | Assigned | All steps green |
| `M2a Platform Qualification` | `48611106060` | `android-native` | — | **SUCCESS** | Full run | Assigned | All steps green |
| `M2b Landfall Qualification` | `48611106142` | `browser-persistent` | `149387187760` | **SUCCESS** | Full run | Assigned | All steps green |
| `M2b Landfall Qualification` | `48611106142` | `android-apk` | `149387245170` | **SUCCESS** | Full run | Assigned | All steps green |
| `M2b Landfall Qualification` | `48611106142` | `android-emulator` (attempt 1) | `149386824013` | **FAILURE** (pre-dispatch) | 2s (`18:05:42Z`–`18:05:44Z`) | `0` | `[]` (none) |
| `M2b Landfall Qualification` | `48611106142` | `android-emulator` (attempt 2) | `149387185289` | **FAILURE** (pre-dispatch) | 2s (`18:06:12Z`–`18:06:14Z`) | `0` | `[]` (none) |

Exact check-run annotation recorded by GitHub on job `149387185289`:

> `"The job was not started because recent account payments have failed or your spending limit needs to be increased. Please check the 'Billing & plans' section in your settings"`

### Regression Risk vs. Exact-Head Status

- `git diff ea5be677..84fc3b44 --stat` confirms **zero files changed** in `crates/thinkbrain-core/`, `crates/thinkbrain-platform-probe/`, `tools/m2a/`, or `tools/m2b/`.
- The immediately preceding reviewed head `ea5be677` passed `android-emulator` cleanly (`runs/48523382832`).
- **Root-cause classification:** **Hosted compute exhaustion** (neither an infrastructure flake nor a code regression).
- **Exact-head verdict for `84fc3b44` `android-emulator`:** **UNEXECUTED** (do not classify as passed until executed locally on Sanctuary via `tools/shipyard/qualify.py --suites android-apk,android-emulator` or at a future hosted gate).

---

## 3. Single Local Entrypoint & Fail-Closed Evidence Contract (Agent II — The Mechanic)

`tools/shipyard/qualify.py` uses Python 3 standard library only (zero pip dependencies) and wraps existing repository scripts (`tools/wasi/verify-wasi.sh`, `tools/errata/*`, `tools/m2a/*`, `tools/m2b/*`) without weakening any assertion.

### Key Capabilities

- **Selectable profiles and suites:** `--profile <m3-local|darkstar|sanctuary|pixel10pro|all>` or `--suites <comma-list>` from `native,errata,memory,wasi,browser-m2a,browser-m2b,android-m2a,android-apk,android-emulator,android-physical`.
- **Fail-closed preflight (`--check-only`):** Inspects machine specifications, exact commit, dirty working-tree status, and pinned toolchain versions (`rustc 1.100.1`, NDK `28.2.13676358`, SDK `android-36`, `build-tools;36.0.0`, `wasmtime`, `node` + `playwright`, browser binary, `adb`). Missing dependencies produce exit code `2` and `overall_verdict: "INCOMPLETE_MISSING_DEPENDENCY"`.
- **Clean-tree enforcement (`--require-clean`):** Exits `1` immediately if `git status --porcelain` is non-empty.
- **Verified resumability (`--resume`):** Skips an already-passed suite **only if** `suites/<suite>.json` shows `status == "pass"`, matches the exact current `git_head`, `git_dirty`, and `suite_options`, retains its log file, and every recorded artifact matches its SHA-256 hash on disk. Any commit change, flag change, missing log, or 1-byte artifact modification forces re-execution.
- **Public-safe host labeling (`--host-label`):** Defaults to `"local-host"` so public qualification manifests never inadvertently leak a personal OS hostname; pass `--host-label darkstar` or `--host-label sanctuary` when recording named hardware profiles.
- **Engine-aware browser probes:** `tools/m2a/browser-probe.cjs` and `tools/m2b/browser-persistent.cjs` preserve Chromium as the default (`BROWSER_ENGINE=chromium`, auto-detecting `/usr/bin/google-chrome`, `/usr/bin/chromium`, `/usr/bin/chromium-browser` when `CHROME_BIN` is unset) while supporting `BROWSER_ENGINE=firefox` (default for `--profile darkstar`) without relaxing offline replay, server shutdown, `navigator.serviceWorker.controller`, or 503 missing-asset assertions.

### Exit Codes

| Exit Code | Meaning | `overall_verdict` |
| :---: | :--- | :--- |
| `0` | All selected suites passed (or ready in `--check-only` mode) | `PASS` / `READY` |
| `1` | One or more suites failed, or `--require-clean` rejected a dirty working tree | `FAIL` |
| `2` | Unknown suite or one or more required dependencies missing (fail-closed) | `INCOMPLETE_MISSING_DEPENDENCY` |

### Output Directory Layout (`--out <dir>`)

```text
<out>/
  manifest.json            # Machine-readable schema thinkbrain-shipyard-evidence-1
  SUMMARY.txt              # Plain-text human/reviewer summary (Gem-ready)
  suites/<suite>.json      # Per-suite status, exit code, timing, options, artifact hashes
  logs/<suite>.log         # Complete verbatim stdout+stderr for each executed command
  artifacts/<suite>/...    # Suite outputs (m11 TSVs, evidence.json, APKs, SHA256SUMS, etc.)
```

---

## 4. Hardware-Specific Execution Profiles (Agent III — The Ancient Dragon)

### M3 Development Qualification vs. M4 Reader Qualification (Strict Separation)

| Dimension | M3 Development Qualification (This Guide) | M4 Reader Qualification (Future Gate — Separate) |
| :--- | :--- | :--- |
| **Artifact under test** | `thinkbrain-core`, `thinkbrain-cli`, Workshop lowering/grammar/Errata, `thinkbrain-platform-probe` (M2a/M2b WASM & Android JNI/APK) | Reader application shell (browser PWA Reader & Android Reader app), story-pack bundle install/verification, interactive UI |
| **Memory & performance** | `m11_heap` counting-allocator heap (`peak_heap_B`, `retained_B`, `wasm_linear_B`), 10-session zero-retention check, M2a/M2b probe timings | Sustained UI session memory (RSS/PSS/browser heap), thermal/battery soak, constrained low-RAM Android devices |
| **Offline proof** | M2a/M2b probe cold offline replay & negative missing-asset rejection | Full Reader offline launch, save/resume across app restarts, multi-pack offline library integrity |
| **Claim boundary** | Passing M3 suites proves Core/Workshop/probe determinism and offline readiness; it **does not** certify M4 Reader readiness. | Requires its own M4 qualification suite and physical-device sign-off. |

---

### Profile A — Darkstar (Legacy Lenovo IdeaCentre A720, Debian 13)

- **Observed baseline specs:** Debian GNU/Linux 13 (trixie), Intel Core i7-3630QM (8 CPUs), ~15 GiB RAM, `/dev/kvm` present (`rw`), `rustc 1.100.1` (`x86_64-unknown-linux-gnu`, `wasm32-wasip1`), `python3 3.13`, `firefox`, `adb`, `java`.
- **Role:** Fast local native CI, Errata differential verification, M-11 startup/sustained-play/repeated-session memory retention, WASI parity, and Firefox/WASM browser qualification.
- **Output location:** `evidence/shipyard/darkstar-<YYYYMMDD>/` (untracked — keep outside commits, or archive to Drive/backup).

#### 1. Preflight audit (zero installs, safe anytime)

```bash
python3 -I tools/shipyard/qualify.py \
  --profile darkstar \
  --out evidence/shipyard/darkstar-$(date -u +%Y%m%d) \
  --check-only
```

#### 2. Run suites ready out-of-the-box on Darkstar (native + memory + Errata)

```bash
python3 -I tools/shipyard/qualify.py \
  --suites native,memory,errata \
  --host-label darkstar \
  --oracle "$ORACLE" \
  --out evidence/shipyard/darkstar-$(date -u +%Y%m%d) \
  --require-clean
```

Add `--memory-all` when measuring the extended `workshop_experimental` synthetic families alongside Errata's startup, sustained-play, snapshot, and 10-session repeated-play retention rows.

#### 3. Optional owner-approved installs to unlock WASI and Firefox/WASM on Darkstar

*Do not run automatically; execute only with owner approval:*

- **Unlock `wasi` + WASI linear memory in `memory`:** install pinned `wasmtime` (e.g. from official GitHub release tarball into `~/.local/bin/wasmtime`) and pass `--wasmtime ~/.local/bin/wasmtime`.
- **Unlock `browser-m2a` and `browser-m2b` (Firefox/WASM):**
  1. `rustup target add wasm32-unknown-unknown`
  2. Install Debian `nodejs` + `npm` (`sudo apt install nodejs npm`), then in an isolated directory (outside the git repo):
     ```bash
     mkdir -p ~/.local/share/thinkbrain-pw && cd ~/.local/share/thinkbrain-pw
     npm init -y && npm install --save-exact playwright@1.51.1
     npx playwright install firefox
     ```
  3. Resume Darkstar's remaining suites without repeating `native`/`memory`:
     ```bash
     python3 -I tools/shipyard/qualify.py \
       --profile darkstar \
       --wasmtime ~/.local/bin/wasmtime \
       --playwright-node-path ~/.local/share/thinkbrain-pw/node_modules \
       --playwright-bundled-firefox \
       --out evidence/shipyard/darkstar-$(date -u +%Y%m%d) \
       --resume --require-clean
     ```
  *(Note: Playwright's bundled Firefox is recommended over Debian ESR because Playwright patches Firefox for Juggler automation; `--firefox-bin /usr/bin/firefox` is supported when using a Playwright-compatible build.)*

---

### Profile B — Sanctuary (Owner Build Host & Full Automated + Emulator Qualification)

- **Role:** Complete M3 automated qualification: `native`, `memory`, `wasi`, Chromium `browser-m2a` & `browser-m2b`, `android-m2a` (3-ABI JNI + 16 KiB ELF check), `android-apk` (signed release APKs + `SHA256SUMS`), and `android-emulator` (16 KiB Android 35 KVM emulator).
- **Output location:** `evidence/shipyard/sanctuary-<YYYYMMDD>/`

#### Prerequisites (pinned to match hosted CI verbatim)

- `rustc 1.100.1` with targets: `wasm32-wasip1`, `wasm32-unknown-unknown`, `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`
- `wasmtime` (recorded in manifest)
- `node` + `playwright@1.51.1` (`NODE_PATH`) + Chromium/Chrome (`CHROME_BIN`)
- Android NDK r28c (`Pkg.Revision = 28.2.13676358`) at `ANDROID_NDK_HOME`
- Temurin/OpenJDK 21 (`java`), Gradle 8.13 (`gradle`)
- Android SDK (`ANDROID_HOME`) containing: `platform-tools`, `platforms;android-36`, `build-tools;36.0.0`, `platforms;android-35`, `emulator`, `system-images;android-35;google_apis_ps16k;x86_64`
- `/dev/kvm` readable & writable (`usermod -aG kvm $USER`)

#### Execution commands on Sanctuary

```bash
# 1. Preflight check
python3 -I tools/shipyard/qualify.py \
  --profile sanctuary \
  --ndk "$ANDROID_NDK_HOME" \
  --android-home "$ANDROID_HOME" \
  --playwright-node-path "$PW_NODE_PATH" \
  --out evidence/shipyard/sanctuary-$(date -u +%Y%m%d) \
  --check-only

# 2. Run all non-emulator suites first (builds verified SHA256SUMS APK bundle)
python3 -I tools/shipyard/qualify.py \
  --suites native,errata,memory,wasi,browser-m2a,browser-m2b,android-m2a,android-apk \
  --oracle "$ORACLE" \
  --ndk "$ANDROID_NDK_HOME" \
  --android-home "$ANDROID_HOME" \
  --playwright-node-path "$PW_NODE_PATH" \
  --out evidence/shipyard/sanctuary-$(date -u +%Y%m%d) \
  --require-clean

# 3. Boot a 16 KiB x86_64 Android 35 AVD locally (once created with avdmanager)
#    avdmanager create avd -n tb_api35_16k -k "system-images;android-35;google_apis_ps16k;x86_64" -d pixel_6
"$ANDROID_HOME/emulator/emulator" -avd tb_api35_16k \
  -no-window -no-audio -no-boot-anim -no-snapshot -no-metrics -gpu swiftshader_indirect -memory 2048 -cores 4 &
adb wait-for-device

# 4. Resume to execute ONLY android-emulator (reuses verified android-apk SHA256SUMS)
python3 -I tools/shipyard/qualify.py \
  --profile sanctuary \
  --ndk "$ANDROID_NDK_HOME" \
  --android-home "$ANDROID_HOME" \
  --playwright-node-path "$PW_NODE_PATH" \
  --out evidence/shipyard/sanctuary-$(date -u +%Y%m%d) \
  --resume --require-clean
```

Sanctuary's `evidence/shipyard/sanctuary-<YYYYMMDD>/artifacts/android-apk/` directory contains the signed APKs, `native.json`, and `SHA256SUMS` required for Pixel 10 Pro qualification.

---

### Profile C — Pixel 10 Pro (Physical `arm64-v8a` Android Device)

- **Role:** Physical `arm64-v8a` offline M2b qualification (`android-physical`), verifying deterministic replay and cold offline persistence on real silicon. Later hosts M4 Reader device qualification (separate gate).
- **Safety guarantee:** `android-physical` invokes `tools/m2b/android-device.sh ... physical-arm64`, which **never runs `android-radio-setup.sh`** and never alters your personal phone's radios or network settings.
- **Output location:** `evidence/shipyard/pixel10pro-<YYYYMMDD>/`

#### Execution steps (on Sanctuary or Darkstar with Pixel 10 Pro attached via USB)

1. Transfer Sanctuary's verified `artifacts/android-apk/` directory (containing `*arm64-v8a*.apk`, `native.json`, and `SHA256SUMS`) to the host connected to the Pixel 10 Pro.
2. On the Pixel 10 Pro: enable USB Debugging, authorize the host (`adb devices` shows `device`), and manually enable **Airplane Mode** (Wi-Fi, cellular, and Bluetooth off).
3. Run the physical qualification suite:

```bash
python3 -I tools/shipyard/qualify.py \
  --profile pixel10pro \
  --android-artifacts /path/to/sanctuary-artifacts/android-apk \
  --out evidence/shipyard/pixel10pro-$(date -u +%Y%m%d) \
  --require-clean
```

`qualify.py` verifies `sha256sum -c SHA256SUMS` first (failing closed on any corruption), installs and runs the `arm64-v8a` APK in `physical-arm64` mode, captures `artifacts/android-physical/evidence.json` + SHA-256, and writes `SUMMARY.txt` and `manifest.json`.

---

## 5. Evidence Acceptance Matrix

A local qualification run is valid as **release-gate evidence** only when **all** of the following hold in `<out>/manifest.json`:

| Criterion | Required Value | Failure Mode |
| :--- | :--- | :--- |
| `schema_version` | `"thinkbrain-shipyard-evidence-1"` | Reject unknown schema |
| `mode` | `"execute"` (`"check_only"` is preflight only, never pass evidence) | Reject preflight as pass |
| `git.head` | Exact 40-char commit hash of the candidate under review | Reject mismatched commit |
| `git.dirty` | `false` (`--require-clean`) | Dirty runs are development diagnostics only |
| `overall_verdict` | `"PASS"` (exit code `0`) | Any `FAIL` (`1`) or `INCOMPLETE_MISSING_DEPENDENCY` (`2`) blocks gate |
| `toolchains.rustc` | Contains pinned `1.100.1` | Reject unpinned compiler |
| `toolchains.android_ndk_revision` | `"28.2.13676358"` (for Android suites) | Reject unpinned NDK |
| Suite `artifacts[*].sha256` | Re-verified on disk when archiving or resuming | Reject tampered or missing artifact |
| Unexecuted suites | Explicitly marked `UNEXECUTED` / `blocked_missing_dependency` — never silently omitted | Fail closed |
