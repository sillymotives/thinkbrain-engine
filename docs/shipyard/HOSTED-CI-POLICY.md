# Proposed Sustainable Hosted CI Policy (Agent IV — The Accountant)

**Mission:** ANCIENT-DRAGON-001 — The Sovereign Shipyard  
**Status:** **PROPOSAL ONLY — awaiting explicit owner approval.** No `.github/workflows/*.yml` files have been modified in this PR.

---

## 1. Current Workflow Audit & Compute Waste Analysis

All three workflows currently checked into `.github/workflows/` were inspected verbatim at commit `84fc3b44`:

| Workflow File | Current Triggers | Jobs | Primary Cost & Waste Drivers |
| :--- | :--- | :--- | :--- |
| `.github/workflows/ci.yml` | `push: [main]`, bare `pull_request:` (all PRs incl. drafts), `workflow_dispatch:` | `rust-ci` | Fires on every push to every draft/stacked PR, even docs-only changes; no `concurrency:` cancellation. |
| `.github/workflows/platform-qualification.yml` (`M2a`) | `push: [main]`, bare `pull_request:`, `workflow_dispatch:` | `browser-wasm`, `android-native` | Fires on every draft/stacked PR push regardless of changed paths; compiles `thinkbrain-platform-probe` twice (WASM + 3-ABI JNI); downloads & extracts 722 MB NDK r28c zip every run; no `concurrency:` cancellation. |
| `.github/workflows/landfall-qualification.yml` (`M2b`) | `push: [main]`, bare `pull_request:`, `workflow_dispatch:` | `browser-persistent`, `android-apk`, `android-emulator` | Fires on every draft/stacked PR push regardless of changed paths; **re-downloads 722 MB NDK r28c a second time**; **re-compiles `thinkbrain-platform-probe` WASM and 3-ABI JNI a second time**; installs Gradle + SDK + 16 KiB x86_64 Android 35 system image + boots emulator on every push; no `concurrency:` cancellation. |

### Quantified Duplication Per Push (Current Configuration)

Every single push to any PR — including docs-only or Errata-only stacked draft PRs — currently triggers:

1. **6 hosted Linux jobs** across 3 workflows simultaneously.
2. **2× full downloads & extractions of Android NDK r28c (~1.44 GB total)** (`M2a android-native` + `M2b android-apk`).
3. **4× compilations of `thinkbrain-platform-probe`** (`M2a browser-wasm`, `M2a android-native`, `M2b browser-persistent`, `M2b android-apk`).
4. **1× full KVM Android 35 (16 KiB) emulator boot & SDK image pull** (`platforms;android-35` + `system-images;android-35;google_apis_ps16k;x86_64`, while `android-apk` compiles against `platforms;android-36` + `build-tools;36.0.0`), even when `crates/thinkbrain-core/`, `crates/thinkbrain-platform-probe/`, `tools/m2a/`, and `tools/m2b/` were completely untouched (as seen on PR #87 `84fc3b44`, which changed only Errata fixtures/tests and docs yet attempted to run all 6 jobs and exhausted the account's hosted allowance on `android-emulator`).
5. **Stacked-PR amplification:** When 3–4 stacked draft PRs are updated in a single mission cycle, each intermediate commit fires all 6 jobs even though only the combined integration head is evaluated for promotion.

---

## 2. Proposed Sustainable CI Policy

**Core Principle:** Never weaken a single qualification assertion to save minutes. Eliminate duplicate and premature hosted executions by running sovereign local qualification during development and reserving hosted compute for deliberate integration gates.

### Policy Rule 1 — Local-First Development Qualification (Zero Hosted Spend)

- During feature development, stacked PR iteration, and review-fix cycles, contributors run `tools/shipyard/qualify.py` locally on Darkstar / Sanctuary (`--require-clean`) and attach `SUMMARY.txt` plus commit/artifact SHA-256 provenance to the PR description or review bundle.
- Draft PRs carry local qualification evidence and **do not** trigger hosted M2a/M2b workflows automatically.

### Policy Rule 2 — Concurrency Cancellation on All Workflows

Add a `concurrency` group to every workflow so rapid follow-up pushes cancel superseded in-flight runs immediately:

```yaml
concurrency:
  group: ${{ github.workflow }}-${{ github.event.pull_request.number || github.ref }}
  cancel-in-progress: ${{ github.ref != 'refs/heads/main' }}
```

### Policy Rule 3 — Gate Heavy Hosted Workflows to Ready-for-Review / Integration Gates (Never Stalling Required Checks)

- **Ready-for-review transitions:** Declare `pull_request: types: [opened, synchronize, reopened, ready_for_review]` so transitioning a draft PR to ready-for-review immediately triggers the intended hosted checks.
- **No permanently pending required checks:** Never use workflow-level `on: pull_request: paths:` for required status checks (GitHub leaves skipped workflows stuck in *"Expected — Waiting for status to be reported"* indefinitely). Instead, run a lightweight in-workflow path/draft classifier job (`plan`) plus a fast always-executed terminal gate job (`ci-gate` / `qualification-gate`) that passes when heavy jobs are intentionally skipped on draft or non-platform PRs, and fails closed if any executed job fails or is cancelled.
- **Draft PRs:** Skip heavy Rust/platform/emulator jobs automatically while reporting an explicit `skipped (draft PR)` status on the terminal gate.
- **Stacked PRs:** Qualify only the tip/integration candidate on hosted CI, not every intermediate base branch in the stack.
- **`main` & Release Tags:** Always run full exact-head qualification (hosted gate or verified clean local bundle signed off by reviewer) before any merge to `main` or milestone freeze.

### Policy Rule 4 — In-Workflow Path Classification for Platform Qualification (Never Weakening `main`)

On ready-for-review PR events, run heavy M2a/M2b platform jobs only when platform-affecting paths change:

- `crates/thinkbrain-core/**`
- `crates/thinkbrain-platform-probe/**`
- `tools/m2a/**`
- `tools/m2b/**`
- `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`
- `.github/workflows/**`

*Invariant:* `push: branches: [main]` and `workflow_dispatch:` always force `run_platform=true`, so deliberate integration gates and `main` merges always execute the complete platform suite regardless of changed paths.

### Policy Rule 5 — Single-Build Artifact Reuse with Cryptographic Provenance

Consolidate duplicated build work within a unified platform workflow (or reusable build job) when hosted qualification runs:

1. **Browser WASM:** Build `thinkbrain_platform_probe.wasm` and `native.json` **once**, emit `SHA256SUMS`, and verify + reuse that exact artifact in both `browser-probe.cjs` (M2a) and `browser-persistent.cjs` (M2b).
2. **Android NDK + JNI + APKs:** Download NDK r28c **once** (cached by exact checksum/revision `28.2.13676358`), build the 3-ABI JNI `.so` libraries **once**, run the M2a ELF/16 KiB `PT_LOAD` checks directly on those libraries, package & verify the M2b release APKs + `SHA256SUMS` from those same libraries, and pass the verified `SHA256SUMS` artifact bundle to `android-emulator`.
3. **Cache discipline:** Cache `cargo` registry/build artifacts and pinned Android SDK/NDK archives keyed by exact `Cargo.lock`, `rust-toolchain.toml`, and pinned SDK/NDK versions — never reuse unverified or cross-commit qualification results.

---

## 3. Expected Impact & Zero-Spend Guardrails

| Scenario | Current Hosted Jobs | Proposed Hosted Jobs | Assertions Weakened |
| :--- | :---: | :---: | :---: |
| Docs-only / Errata-only draft PR push | 6 jobs (incl. 2× NDK, 4× probe, 1× emulator) | **0 hosted jobs** (local `qualify.py` only) | **0** |
| Ready-for-review CLI/Errata PR (Core/probe untouched) | 6 jobs | **1 job (`ci.yml`)**; M2a/M2b deferred to integration gate | **0** |
| Integration gate / Core or probe PR (ready for review) | 6 jobs (2× NDK, 4× probe, 1× emulator) | **Consolidated pipeline**: 1× `ci`, 1× WASM build -> M2a+M2b browser, 1× NDK/APK build -> M2a ELF + M2b APK + emulator | **0** |
| Sovereign local-only mode ($0 hosted cap) | Blocked on billing cap | **Full M3 + M2a + M2b executable on Darkstar + Sanctuary + Pixel 10 Pro** | **0** |

### Standing Financial & Governance Controls

1. **Zero expenditure without explicit owner approval:** Keep GitHub Actions spending limit at `$0` unless Duncan explicitly authorizes paid minutes for a specific release gate.
2. **No unilateral workflow edits:** Applying Rules 2–5 to `.github/workflows/*.yml` requires explicit owner sign-off in a dedicated follow-up PR.
3. **No unauthorized persistent self-hosted runners (critical public-repo security boundary):** Never execute unreviewed public contributions on Darkstar, Sanctuary, or any privileged persistent runner. Do not register owner workstations as GitHub Actions self-hosted runners; execute local qualification explicitly via `tools/shipyard/qualify.py` only on reviewed, trusted commits.
4. **Public-repository workflow hardening (for the owner-approved workflow update PR):** Pin all third-party GitHub Actions (`uses:`) to immutable 40-character commit SHAs (especially replacing mutable `@master` / `@v*` tags), declare explicit `permissions: contents: read`, set `persist-credentials: false` on `actions/checkout`, add explicit `timeout-minutes` on every job, and configure bounded `retention-days` on uploaded qualification artifacts.
5. **No waived gates:** If a hosted job is skipped by path filter or blocked by billing cap, its exact-head status must be recorded honestly as `UNEXECUTED` until covered by either a verified clean local run or a hosted integration-gate run.
