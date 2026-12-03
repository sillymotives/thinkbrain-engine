# M1c — The Reading Room: qualification contract

## Baseline and scope

M1b merged main: `9746bf9317504393264b0f3e906917c2d60474072cb62c63b342dc2f08595470`, verified [post-merge CI #47150978874](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47150978874).

M1c changes only the creator CLI, its tests, fixture walkthrough and qualification workflow/docs. It introduces no core API changes, dependencies, runtime parser, media playback or public format commitments.

## Behaviour

- `observe` renders text (with optional titles), entity-list labels and property-list labels/values, including explicit empty lists. It numbers current advertised actions without printing their binding tables.
- Human `run` shows the initial observation, each attempt, committed ordered narrative/cue alternatives or player refusal, and the resulting observation. It uses the public player-facing step API; the existing `--json` creator path retains diagnostics and the original structured envelope.
- `play` uses only current typed affordances, rejects invalid menu choices without stepping, refreshes the menu after each attempt, exits on ending/no advertised actions, accepts quit and EOF, and does not invent world events for host exits. Explicit hidden attempts remain possible through `run --events`.
- Player-visible authored strings have terminal control characters neutralized except tab and newline. Human observation errors are generic; `validate` and creator JSON remain diagnostic workflows.
- Terminal play is ephemeral; save UI, text parser, graphical/mobile/web hosts, actual media and packaging remain deferred. Event files are still trusted local creator inputs with the previous Serde parsing behaviour.

## Qualification

Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`. The integration suite exercises the actual executable against all six fixtures for validate/observe/run, compares structured output to the core, checks accessible cue order and refusal scrubbing, and drives numbered play through ending, invalid choices, quit and EOF. The unit test covers all view section types and neutralization of terminal controls. The CI workflow also runs all six JSON walkthroughs.

Exact-head CI must pass before acceptance; measurements are not claimed until the optimized build step completes. Record the Linux release CLI raw bytes and gzip-9 bytes from that run against the M1b baseline of 672,248 B raw / 314,297 B gzip-9. These are desktop executable measurements, not APK or WASM sizes.

Hold at draft review gate; no merge or M2 implementation without owner approval.
