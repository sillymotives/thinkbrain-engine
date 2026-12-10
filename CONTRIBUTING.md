# Contributing to ThinkBrain

Welcome to the shipyard. ThinkBrain is an experimental, offline-first interactive world runtime. Human contributors and people working with AI tools are welcome.

## Start with the contract

Read [README.md](README.md), [AGENTS.md](AGENTS.md), [ADR-001](docs/ADR-001-FOUNDING-DECISIONS.md), [ADR-002](docs/ADR-002-WORLD-CORE-ARCHITECTURE.md) and the [roadmap](docs/ROADMAP.md). Check the current main commit, open pull requests and exact-head review evidence before starting work. Historical documents describe their own baselines.

- Discuss substantial architecture, new formats, limits, product boundaries or dependency changes before implementation.
- Keep changes focused and describe the problem, scope, expected behaviour and regressions. Prefer a draft PR for work in progress.
- Preserve bounded, deterministic, transactional execution and the separation of player-visible output from creator diagnostics. Do not put genre-specific conveniences, host I/O, storefronts or arbitrary executable content in Core.
- Use the pinned toolchain and run the checks below. For behavioural changes, add focused regressions and identify any additional platform or oracle qualification required.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
```

## Pull request evidence

State the base and exact tested head, checks actually executed and their results, any unexecuted checks, and relevant compatibility, safety or resource implications. Distinguish local evidence, hosted CI and static review. Never borrow a green result from a different head. Preserve existing golden evidence unless a reviewed change explicitly warrants a new baseline.

An independent review and maintainer approval are required for promotion under the applicable roadmap gate. A green check or completed draft is not a merge, release, deployment, or public compatibility authorization. Maintainers coordinate integration of stacked branches.

## Rights, privacy and security

Only submit material you have the right to contribute under its applicable terms. Contributions to MPL-covered source are expected to be under MPL-2.0; do not submit third-party or adventure content without permission. See [LICENSING.md](LICENSING.md).

Disclose material AI assistance and verify generated changes, tests, dependencies and rights yourself. Do not publish private conversation links, tokens, credentials, personal identifiers, unredacted machine logs or private playtest material. Never run unreviewed external pull-request code on a trusted personal machine or self-hosted runner containing secrets. Report suspected security vulnerabilities privately using [SECURITY.md](SECURITY.md).

Thank you for helping make worlds that other people can build.
