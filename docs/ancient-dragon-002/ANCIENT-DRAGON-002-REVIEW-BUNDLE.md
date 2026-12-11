# ANCIENT-DRAGON-002: The Sovereign Shipyard — Review Bundle

**Mission Lead:** Anti  
**Coordinator:** Kai | **Integration Lead:** Umbral | **Independent Reviewer:** Gem | **Authority:** Duncan  
**Public Repository:** `https://github.com/sillymotives/thinkbrain-engine` (MPL-2.0)  
**PR #87 Exact Candidate (preserved untouched):** `84fc3b44f9d15b8563273e531a937a65957e044b3be8bb3b548abd9c413f981e`  
**PR #88 Branch:** `feat/ancient-dragon-001-sovereign-shipyard` (`homecoming/006-trial-freeze` base)  
**Constraints Upheld:** Zero Core/admission/budget/persistence changes; zero `.github/workflows/*.yml` edits; zero `sudo`/system package changes; zero paid hosted compute retries; zero secret/sensitive findings published publicly.

---

## 1. Explicit GO / HOLD Verdicts

| Mission | Scope | Verdict | Basis & Next Gate |
| :--- | :--- | :--- | :--- |
| **Mission A1: The Missing Lantern** | PR #87 (`84fc3b44`) 16 KiB Android 35 emulator qualification | **GO** | Executed unchanged PR #87 `tools/m2b/android-emulator.sh` locally on Darkstar under KVM (`16384` B pages, API 35) against verified `m2b-android-apks` (`16434189809`) + locally cross-verified byte-identical `native.json`. **`LANDFALL_PASS`**, `identical_native_report: true`, `231.67 ms`. Ready for Gem review and owner acceptance to complete PR #87's 6/6 M2b evidence. |
| **Mission A2: The Sovereign Shipyard** | PR #88 local qualification runner (`tools/shipyard/qualify.py`), browser probes, hardware guide, and hosted CI policy proposal | **GO (Darkstar complete)** / **HOLD on Sanctuary/Pixel hardware suites** | **GO** for PR #88: every Darkstar-scoped suite executed cleanly on Darkstar (`test_qualify.py` 14/14, `native`, `errata`, `memory` native+WASI, `wasi` `52/52` parity, **Chromium 134 M2a+M2b**, **Firefox 135 M2a+M2b**, `android-emulator`, `--resume`, `--check-only`, `--require-clean`, `--host-label` privacy redaction). Hosted CI workflow changes are delivered separately in a dedicated draft PR for owner review (`.github/workflows/*.yml` untouched on PR #88). Remaining hardware-specific suites (`android-m2a`/`android-apk` on Sanctuary NDK r28c+Gradle; `android-physical` on Pixel 10 Pro) remain cleanly separated and honestly marked unexecuted on Darkstar. |
| **Mission A3: The Open Harbour** | Public-repo security & exposure audit | **AUDIT COMPLETE — HOLD on external PR intake / settings changes until owner remediation** | Isolated bare mirror (`526` commits, `1,270` unique blobs, `54.73 MB`, `101` branches, `84` PR heads, `40` PR merges) scanned with official **Gitleaks v8.30.1** + exhaustive blob/entropy/metadata/workflow/API audit. **Zero active credentials/secrets/signing keys found.** Full private audit and prioritized P0/P1/P2 remediation register delivered privately to Duncan outside the public repository. No history rewritten, no branches/artifacts deleted, no repo security settings modified without approval. |

---

## 2. Mission A1 Summary (The Missing Lantern)

Full exact-head report: `docs/ancient-dragon-002/MISSION-A1-PR87-EMULATOR-QUALIFICATION.md`.

- **Candidate:** Detached isolated worktree at `84fc3b44f9d15b8563273e531a937a65957e044b3be8bb3b548abd9c413f981e` (`dirty=0`), running PR #87's **unchanged** `tools/m2b/android-emulator.sh`.
- **Verified Inputs:**
  - PR #87 `m2b-android-apks` (`16434189809`, `sha256:526e6694...`): `sha256sum -c SHA256SUMS` 5/5 OK.
  - `native.json` (`190,621 B`, `sha256=be64db3deb76298e853d7ddb95a0adfb21ef12f82e09a46b24b5604d9f96937c`): independently cross-verified byte-identical against local release build of `thinkbrain-platform-probe`.
  - `app-x86_64-debug.apk` (`2,007,227 B`, `sha256=4ec413d6f188f118e2b5faaf927e1267a09aedde308ce4cb68330e4ba3b077ec`): `CN=Android Debug`, `zipalign_16k: true`, `internet_permission: false`.
- **Emulator Execution (Darkstar KVM):** `Android Emulator 37.1.11.0`, `system-images;android-35;google_apis_ps16k;x86_64` (`Pkg.Revision=5`), `page_size=16384`, boot `105s`, RAM `5.0–6.7 GiB` available throughout.
- **Result:** `LANDFALL_PASS`, `INSTRUMENTATION_CODE: -1`, `identical_native_report: true`, `native_load_and_replay_ms: 231.67`, `report_sha256=a96b6c640a1c59aec490d4f7fd602e20b82c41e8ea0fecf987a0bd857a8a3a09`, `device/evidence.json` `sha256=9528c291c373524be4ead555ae3874494ef15f6fb4eabd2ff4b5d72751a85743`.

---

## 3. Mission A2 Summary (The Sovereign Shipyard — PR #88 Qualification Manifest)

### A. Live Clean-Tree Verification Matrix on Darkstar

| Suite / Check | Commit Tested | Clean Tree? | Result | Key Verified Metrics & Evidence Hashes |
| :--- | :--- | :---: | :---: | :--- |
| `tools/shipyard/test_qualify.py` | Final PR #88 head | Yes | **PASS (14/14)** | Arg/profile defaults, pinned rustc/NDK/wasmtime/oracle rejection, `--require-clean`, `--host-label` redaction, 6 `--resume` tamper/mismatch mutations |
| `qualify.py --suites native` | `b4a11cb` (`crates/` unchanged from `84fc3b44`) | Yes | **PASS (209.10s)** | `fmt` + `clippy -D warnings` clean; `cargo test --workspace --locked` **305 passed, 0 failed, 2 ignored**; 6 micro-worlds validate & replay; release CLI `1,533,440 B` (`676,097 B` gzip -9, `sha256=8fba5b25...`) |
| `qualify.py --suites errata` | `b4a11cb` | Yes | **PASS (52.53s)** | `test_residuals.py` **6/6 PASS**; `verify_author_example.sh` **7/7 shell blocks PASS** (with frozen oracle `2a358130`); hashed creator discovery JSONs |
| `qualify.py --suites memory` (native + WASI) | `a1725dd` (`wasmtime 48.0.11`, SHA-256 `662d7571...`) | Yes | **PASS (44.54s)** | `m11_native.tsv` (`sha256=64cec9c0...`) & `m11_wasi.tsv` (`sha256=6fbd4c96...`): Errata `repeated_10_sessions` **`retained_B = 0`** (native & WASI), flat **`4,128,768 B`** (63 WASM pages, 0 pages grown across 10 sessions) |
| `qualify.py --suites wasi` | `a1725dd` (`wasmtime 48.0.11`) | Yes | **PASS (422.93s)** | `tools/wasi/verify-wasi.sh` ALL checks PASS (Core + CLI WASI unit tests + 20/20 byte-identical native/WASI checks); `tools/errata/wasi_parity.py` **`52/52` runs, `8,692` commands, `36,291,296 B` stdout 100% byte-identical** |
| `qualify.py --suites android-emulator` (separate from A1) | `a1725dd` (reusing verified PR #87 `SHA256SUMS` bundle) | Yes | **PASS (14.78s)** | Separate PR #88 runner execution: `SHA256SUMS` check OK, `LANDFALL_PASS`, `artifacts/android-emulator/evidence.json` (`572 B`, `sha256=4b163e39408ca57f86a6d2ad3818053e47f631967f07893ceaba71dacdd82193`) |
| `qualify.py --suites browser-m2a,browser-m2b --browser-engine chromium` | `cf2afe6` (`node v22.24.0` SHA-256 `d97f6cf3...`, `playwright@1.51.1`, `Chromium 134.0.6998.35`) | Yes | **PASS (33.23s + 1.93s)** | `probe.wasm` `682,567 B` (`186,065 B` gzip -9, `sha256=6174b818...`), `native.json` `sha256=be64db3d...`; M2a `startup=3ms`, `replay=132.1ms`, `offline=true`, `identical_native_report=true` (`evidence.json` `sha256=72a98b23...`); M2b `cache_install=28.2ms`, `cold_offline=208ms`, `reload_replay=104.7ms`, `missing_cached_asset_rejected=true`, `identical_native_report=true` (`evidence.json` `sha256=3c2432a4...`) |
| `qualify.py --suites browser-m2a,browser-m2b --browser-engine firefox` | `cf2afe6` (`node v22.24.0`, `playwright@1.51.1`, `Firefox 135.0` build v1475) | Yes | **PASS (3.38s + 7.03s)** | Same `probe.wasm` & `native.json` SHA-256s; M2a `startup=21ms`, `replay=279ms`, `offline=true`, `identical_native_report=true` (`evidence.json` `sha256=44e00322...`); M2b `cache_install=40ms`, `cold_offline=463ms`, `reload_replay=290ms`, `missing_cached_asset_rejected=true`, `identical_native_report=true` (`evidence.json` `sha256=be2fd572...`); `--resume` verified all 6 cached artifacts (`skipped_resumed`, `PASS`) |
| `qualify.py --resume --require-clean` | `b4a11cb` & `cf2afe6` | Yes | **PASS (<1s)** | Verified cached passes + artifact SHA-256 hashes on both `native`/`memory`/`errata` and Firefox `browser-m2a`/`browser-m2b`; tamper rejection proven via 6 mutation tests |
| `qualify.py --profile darkstar --check-only` | `b4a11cb` & `cf2afe6` | Yes | **FAIL-CLOSED (`rc=2`)** | Verified fail-closed `INCOMPLETE_MISSING_DEPENDENCY` whenever a required target (`wasm32-unknown-unknown`) or runtime (`wasmtime`, `node`) is missing |
| `android-m2a`, `android-apk`, `android-physical` | PR #88 | — | **UNEXECUTED ON DARKSTAR** | Awaits Sanctuary (NDK r28c + Gradle 8.13) and Pixel 10 Pro (`physical-arm64`) |

### B. Hardening & Accuracy Refinements Added in ANCIENT-DRAGON-002

- **`tools/shipyard/qualify.py`:** Added `--host-label` (default `"local-host"`) so public qualification manifests never leak personal OS hostnames; added unit test coverage in `tools/shipyard/test_qualify.py` (now 14/14).
- **`docs/shipyard/SOVEREIGN-SHIPYARD-GUIDE.md`:** Corrected emulator system image string to exact CI-pinned `system-images;android-35;google_apis_ps16k;x86_64` + `platforms;android-35`; replaced local `/home/...` oracle example path with `$ORACLE`.
- **`docs/shipyard/HOSTED-CI-POLICY.md`:** Corrected emulator target reference to exact Android 35 (`platforms;android-35` + `system-images;android-35;google_apis_ps16k;x86_64`), documented `ready_for_review` transitions and non-stalling terminal gate jobs, and incorporated public-repo workflow hardening recommendations (SHA-pinned third-party actions, explicit `permissions: contents: read`, `persist-credentials: false`, `timeout-minutes`, bounded artifact `retention-days`, and explicit self-hosted runner security boundary). `.github/workflows/*.yml` remains untouched on PR #88; the concrete workflow implementation is delivered in a separate draft PR for owner review.

---

## 4. Mission A3 Summary (The Open Harbour — Public-Safe Coverage Statement)

Per Mission A3's strict non-disclosure rule (*"Never publish discovered secret values, private session links or sensitive findings in public issues"*), only non-sensitive scan coverage and high-level posture are summarized here. The complete **Private Security Audit & Prioritized Remediation Register** has been delivered privately to Duncan outside the public Git repository.

- **Scan Scope & Tooling:**
  - Isolated bare mirror of `https://github.com/sillymotives/thinkbrain-engine.git`: **526 reachable commits**, **1,270 unique blobs** (**54,731,763 bytes**), **101 branches**, **0 tags**, **84 `refs/pull/*/head`**, **40 `refs/pull/*/merge`**.
  - **Official `gitleaks v8.30.1`** (`gitleaks_8.30.1_linux_x64.tar.gz`, official SHA-256 verified) with `--log-opts="--all"`: `463` non-merge commits / `13.85 MB` scanned in `1.37s` — **0 true-positive secrets** (1 confirmed false positive: a fixture SHA-256 hash keyed as `"secret.json"` in `fixtures/last_orders/fidelity_register.json`).
  - **Exhaustive custom mirror scanner (`python3 3.13`):** Scanned all `526` commits, all `1,270` blobs, commit metadata, signing status, filenames, Shannon entropy (`>=4.70` mixed-class non-URL tokens), APK signing certificates (`apksigner`), workflow YAML permissions/pinning, and read-only GitHub API repository/Actions posture.
- **Non-Sensitive Verification Highlights:**
  - **Active credentials / API keys / release signing keys in Git history:** **0 found** (no emergency key rotation required).
  - **GitHub Actions secrets & variables:** `0` secrets, `0` variables.
  - **Self-hosted runners:** `0` registered (preserves the critical boundary against executing untrusted public PRs on owner workstations).
  - **APK signing certificate in Actions artifacts:** Verified ephemeral `CN=Android Debug` (zero owner release keystore exposure).
  - **Private qualification oracle (`think-brain-engine@2a358130`):** Verified isolated (zero Python oracle source committed into the public repo).
- **Private Remediation Register:** Delivered directly to Duncan with prioritized P0/P1/P2 items (covering commercial fixture exposure, branch protection/rulesets, GitHub security features & private vulnerability reporting, workflow action SHA-pinning/permissions, and historical metadata/session-reference hygiene). Zero destructive actions, history rewrites, branch/artifact deletions, or security-setting mutations were performed without owner approval.

---

## 5. Coordination Notes for Umbral & Gem

- **For Umbral:** PR #87 (`84fc3b44`) now has complete 6/6 qualification evidence (5/6 hosted green + 1/6 local Darkstar 16 KiB KVM emulator `LANDFALL_PASS` in `docs/ancient-dragon-002/MISSION-A1-PR87-EMULATOR-QUALIFICATION.md`), plus verified WASI `52/52` Errata parity (`8,692` commands, `36.29 MB` stdout) and M-11 zero-leak repeated-session memory on both native and WASI. No Errata authoring work was duplicated or altered.
- **For Gem:** All plain-text evidence, hashes, diffs, and runner tests are self-contained on PR #88 (`docs/ancient-dragon-002/*`, `docs/shipyard/*`, `tools/shipyard/*`). The private Mission A3 security audit is held privately with Duncan for owner-controlled review and remediation.
