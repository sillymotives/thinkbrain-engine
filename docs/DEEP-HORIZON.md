# Operation Deep Horizon: combined opt-in capacity qualification

Exploratory integration only. Parent Palimpsest v2 #46 `225a356ceb6972a12b506c9927673d693cdbce426e47cdac3c8e193d91e4fb61`, descending from Lean Shipwright main `0cb4ad73f68ec48f772fdef6b2f460b922e601599eeace8bb02278660723a8ac`. Transfer Open Horizon #41 `267c33f75eff7695916f581201cb96907af0d858cb045955464587e858f6c8dc`, radio-settle harness #43 `fef4de7e89f3140cd0ca0c28f97c6d4b5683e84451845b650bf58ddd2d7d01f7`, and Lean Shipwright follow-up #49 `f6d695c41430bec2f0e2fef03cc0432b36de7facf4c09a889fb970c4502ddb3f`. Source branches remain intact. No default, budget, public format, milestone or production changes.

Ten paths transferred by exact Git blob and mode after checking each parent path against the relevant input base. The only overlap, profile.rs, adds #41's two admission constructors verbatim to #46; removing them reconstructs #46 byte for byte. Two new files provide combined tests and this qualification plan. The radio-settle harness is not an offline waiver.

## Combined qualification

Explicit library composition: `Limits::workshop_open_horizon().with_sparse_snapshots()`. CLI admission remains separate; no sparse CLI switch or public Reader tier. Existing source tests retained. New tests compare narrow/wide sparse profile identities, world digests and replay; then attempt a 15,000-concept generated world with 12 bounded immutable text slots, two writable ints, a hidden typed action and no views. Narrow sparse admission must refuse; wide dense snapshot closure must refuse; wide sparse must compile, commit at both ends of the population, export deviations only, restore and replay byte-identically within the unchanged 2 MiB/131,072-node limits.

Run fmt, clippy, workspace tests, `cargo test -p thinkbrain-core --locked --test deep_horizon` and existing platform workflows. No local Rust execution, combined performance or device results at authoring time. Existing platform probes do not establish this workload's native/WASM/Android capacity. Measure explicit combined opt-ins, including 3 GB Android peak memory, compilation/rejection, retained heap, session cost, observations, save/restore and hostile shapes. This fixture is not a complete knowledge-world workload.

## Remaining decisions

- Preserve dense restore compatibility. Carry sparse relation canonicality unchanged. Leading-zero DecimalU64 remains open: evaluate strict exp-2-only validation with negative atomic restore tests before freeze; review legacy dense duplicate/unsorted relation handling separately.
- Separate work-based observation charging, indexed trigger/ending dispatch and on-demand views into reviewed changes with explicit profiles and deterministic ordering.
- M3 stays independent: generic records/deductions, dialogue, grammar, Errata parity, checkpoints and gated Quill trial.
- Gem: review profile composition, exact transfers, cross-profile/large-world tests and Palimpsest v2 contract conformance. Owner retains promotion authority.
