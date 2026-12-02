# AGENTS.md — ThinkBrain Rust

This file is the short continuation contract for human contributors and AI agents. Read [README](README.md) for the purpose and [roadmap](docs/ROADMAP.md) for the engineering gates, and [accepted founding decisions](docs/ADR-001-FOUNDING-DECISIONS.md) for the product and architecture boundaries before making changes.

## Current mission

The owner authorized the bounded [RUST-002 / R1a: The First Nail](https://github.com/sillymotives/thinkbrain-rust/issues/2) on 2 December 2026. Read the exact scope and acceptance criteria before coding. Use integrated Python reference `2a3581306b2c4bad1125395189d96da60248e233` for this isolated experiment. All five [ENGINE-005](https://github.com/sillymotives/think-brain-engine/issues/41) PRs were merged before starting Rust; the reference tree exactly matches CI-green candidate `3e60ec31d340836195137a22f31b0a10ab59e741`. Confirm [post-merge CI](https://github.com/sillymotives/think-brain-engine/actions/runs/46963065645) before coding. Preserve the original parity report and disposition remaining downstream evidence. Do not claim full release qualification, advance to R1b/R2 or change production hosts on the basis of this authorization.

Do not confuse the Author's Workshop (Python engine capability mission) with Studio (a future graphical authoring environment).

## Invariants

- The portable runtime executes validated declarative data, not arbitrary adventure scripts, native plugins or network calls.
- Deterministic, bounded, transactional commands; read-only, discovery-filtered observation; no hidden state changes from presentation.
- Treat malformed content, imports and saves as untrusted. Fail closed. Separate package authenticity from content safety and installation permission.
- Keep authors independent of our own AI accounts, servers and private source knowledge. No mandatory model or online service for play. Creator tools and validation must be freely available; independent package distribution is a design requirement. The official store player's nominal paid price must not become a barrier to authoring.
- Preserve portability of new progress exports. Typed commands and discoverable structured actions share one validated execution path; optional media and future realtime events do not justify uncontrolled execution.
- Preserve the original Python engine and adventures; do not modify their deployments or destroy prototype saves. Clean future compatibility boundaries require explicit namespaces and documented changes.
- Use reviewed dependencies and cryptography. Avoid needless layers, duplicated policy, unchecked coercion, unbounded collections and platform leakage into the core.
- Maintain an accessible, offline-first player and measure resource budgets rather than guessing.

## Working practice

1. Check the actual repository, current branch/head, outstanding PRs and gate before acting. The issue/roadmap and current source are authoritative; do not assume a prior agent's memory is current.
2. Protect uncommitted work and use isolated branches/worktrees. If swarming, appoint one coordinator for shared schema, state and interfaces. Keep specialist tasks independent, narrow and recoverable.
3. Propose tests and acceptance evidence before implementation. Use versioned portable fixtures with synthetic data. Record deliberate deviations from the Python reference instead of translating bugs.
4. No speculative feature work, broad refactors, runtime dependency additions, production pin changes, releases, merges or deployments without relevant owner authorization. Do not claim commands passed unless actually run. Raise conflicts or blockers instead of bypassing checks.
5. Keep the handoff small: issue, exact head, completed work, remaining work, commands/results, risks and next step. Commit reviewable checkpoints where authorized so a lost model session does not lose engineering knowledge.

For R1a, establish the minimal Rust workspace/toolchain, formatting, lint and CI in the isolated prototype, with reproducible commands and reviewed dependency policy. Start with actual reference RNG vectors and a deliberately small semantic slice. Do not claim coverage of unsupported corpus cases. No Cargo workspace or build workflow has been created on main. Bring the R1a draft and evidence back for review before extending scope.

MPL-2.0 is the selected intended core licence. Actual licensing and publication remain gated on rights, notices and dependency review; do not retroactively license other projects. Crate layout, GUI technology, signing, specific content protection, non-core licence scope, distribution timing and retirement of legacy hosts remain decisions, not implicit permissions.
