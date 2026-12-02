# ThinkBrain

**A tiny player containing enormous worlds.**

*Operation Rusty Nails · The next generation of ThinkBrain*

ThinkBrain is being built around a simple idea: making an interactive world should be within reach of anyone with a story to tell.

A world need not be photorealistic to feel alive. It needs rules that make sense, characters and places worth discovering, consequences that mean something, and room for the player to act. The machinery beneath that world should be dependable enough to disappear into the experience.

This repository is the construction yard for a proposed Rust implementation of ThinkBrain's portable, declarative storytelling runtime. It inherits the lessons of the original Python engine, not an obligation to reproduce every implementation decision.

## What we believe

### Creation belongs to the creator

An author should be able to build an adventure by hand, through an accessible editor, or with an AI of their own choosing. The format, validation rules and authoring workflow should be documented sufficiently for an unfamiliar human or agent to create, test and package a complete world without privileged knowledge of our codebase.

AI may help build the world. It must not be a prerequisite for experiencing it. Playing an authored adventure should not require an AI account, a model subscription, a remote inference service or a permanent connection to our servers.

The ambition is an ecosystem in which independent creators can share their work. Local authoring and playtesting should not require permission from a central catalogue.

### A world should remember its rules

An adventure is more than a collection of responses. It is a coherent stateful system.

Given equivalent validated content, an initial state, a specified random seed and the same commands, the runtime should produce equivalent results wherever it runs. Commands, consequences and failures must have well-defined semantics. Observation must not secretly advance the world. A rejected transaction must not leave half a consequence behind.

Expressive mechanics belong in reusable engine capabilities, not in exceptions made for a favoured story. Data-only content must never become a disguised executable plugin.

### Respect the player and the device

A player should not have to surrender unnecessary storage, battery life, privacy or control to read an interactive story.

We want an offline-first, responsive player that works on modest hardware. For the mobile player's initial device-specific download, the proposed target is below 50 MB, with a release ceiling strictly below 100 MB. Installed size, memory use, startup time and individually installed adventure sizes must also be measured; the download budget alone is not sufficient.

Keep the runtime small, the interface accessible, and adventures independently manageable. Saved progress should be protected, exportable and separable from installed content. Network features, where justified, should be explicit rather than an invisible condition of play.

### Trust must be earned, not assumed

Content validation is a security boundary. Treat imported packages as untrusted data. Reject unsupported features, malformed inputs and excessive resource demands. Package authenticity, permission to install and safe execution are separate questions.

Security must be designed, tested and maintained. A signature is not proof that content is safe, and Rust is not a substitute for careful design. Use reviewed cryptographic implementations rather than inventing our own.

### Build for the long voyage

A good engine should be understandable after its original authors have moved on.

Prefer documented contracts, small interfaces, repeatable builds, bounded capabilities and executable specifications over cleverness. Let automated tests and compilers carry routine verification. Record the reasons for important decisions so the next contributor, human or AI, can continue the work without rediscovering its history.

Measure benefits before claiming them. Add capabilities because authors need them. Repair what is sound; replace what no longer serves the purpose.

The goal is not the largest engine, the cleverest architecture or the greatest number of features. It is to give other people the joy of building worlds.

## Intended product boundary

- **Runtime:** deterministic Rust core for validated declarative adventures, observation, state transitions and persistence.
- **Creator tools:** documented adventure schemas, machine-readable diagnostics, validation, headless playtesting and packaging.
- **Players:** native or accessible web interfaces on desktop, Android, iOS and the browser, sharing the same core where practical.
- **Distribution:** independently distributable data-only `.tbp` adventures, with explicitly defined versions, integrity checks and trust policy.
- **Studio:** a future accessible authoring environment, not part of this first runtime mission.

These are design intentions, not implemented features. The GUI technology, precise crate boundaries, package format revisions, platform bindings and dependencies remain subject to review. The intended licence for the new core is MPL-2.0.

## Inheritance, not erasure

The original [ThinkBrain Python engine](https://github.com/sillymotives/think-brain-engine) made this project possible. Its tests, games and architectural experiments are our reference.

[The Errata Clerk](https://github.com/sillymotives/The-Errata-Clerk) is the first full declarative acceptance adventure. [The Secret That Wasn't](https://github.com/sillymotives/The-Secret-That-Wasn-t) and [Energy Never Dies… But You Can](https://github.com/sillymotives/Energy-never-dies-but-you-can) remain valuable authored works and future portability challenges. Their original editions are to be preserved.

The new runtime need not execute legacy Python hooks or read historical prototype saves. The owner has accepted a clean pre-release compatibility boundary. This is not permission to delete existing saves or replace working deployments. New identities and storage namespaces must make that distinction safe and explicit.

Preserve intentional gameplay, not accidental implementation details. Record and review deliberate changes rather than silently weakening behaviour to fit the new engine.

## Status and next steps

**R1a prototype authorized. No Rust runtime is implemented yet.** This private repository is an experimental construction space, not a released SDK or player.

The Python [Author's Workshop (ENGINE-005)](https://github.com/sillymotives/think-brain-engine/issues/41) is integrated on main, including data-only Errata and the portable corpus. The owner has authorized the bounded [First Nail prototype](https://github.com/sillymotives/thinkbrain-rust/issues/2) against integrated reference `2a3581306b2c4bad1125395189d96da60248e233`, whose complete tree is identical to CI-green candidate `3e60ec31d340836195137a22f31b0a10ab59e741`. Confirm [post-merge CI](https://github.com/sillymotives/think-brain-engine/actions/runs/46963065645) before coding; archive remaining reference evidence and disposition downstream qualification separately. Adoption is a later gate.

- [Accepted founding decisions](docs/ADR-001-FOUNDING-DECISIONS.md)
- [Roadmap and qualification gates](docs/ROADMAP.md)
- [Contributor and agent handoff](AGENTS.md)

The new core is intended for release under MPL-2.0 after rights and dependency review. Authoring and validation tools will be free; the official store player is intended to start at a nominal £1 (or one local currency unit where permitted). Independent creators and alternative players are welcome. This private planning repository has not yet applied a software licence or authorized public distribution.

> Build something that gives other people the joy of building.
