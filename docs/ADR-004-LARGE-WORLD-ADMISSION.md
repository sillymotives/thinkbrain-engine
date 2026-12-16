# ADR-004: `workshop-large` admission tier (PROPOSED)

Status: proposed, for Gem's review and the owner's approval. Not a qualified Reader profile.

## Context
ADR-003 D2 separates execution budgets (pinned, hashed into the profile id) from admission limits (host-chosen).
No admission profile on `main` allows more than 64 actions or 64 blocks, or more than 32 properties per kind.
A large authored adventure world (the first measured: 220 actions, 64 blocks, 157 entities, Player kind 38 properties,
899,300 authored bytes) cannot be admitted by any existing profile. Restructuring it under 64 actions was rejected by the owner (option A chosen).

## Decision
Add `AdmissionLimits::workshop_large()` / `Limits::workshop_large()` and CLI `--admission workshop-large`.
Only admission fields change; the execution profile and its id are identical to `conservative`.

| Cap | conservative | workshop-large |
|---|---|---|
| source bytes | 256 KiB | 2 MiB |
| JSON nodes | 20,000 | 150,000 |
| actions | 64 | 512 |
| blocks | 64 | 128 |
| entities | 256 | 512 |
| props per kind | 32 | 64 |
| depth, kinds, relations, triggers, views, endings | unchanged | unchanged |

Defaults are unchanged (ADR-003 D3). `workshop-experimental` is unchanged.

## Evidence
- **[read]** ADR-003 §4.3: valid worlds peak at about 470-744 B/node. 150,000 x 744 B is about 106 MiB, under the 128 MiB target. Hostile post-parse rejection costs about 330-345 B/node (about 50 MiB at 150k).
- **[run by the owner on a Debian desktop, release build, `compile --report`]** the measured world is admitted: lowered 929,455 B (44.3% of 2 MiB), 56,874 nodes (37.9% of 150,000), actions 220/512, blocks 64/128, entities 157/512. Peak process RSS 35.8 MB.
- **[run by the owner]** `cargo test -p thinkbrain-core --test execution_profile`: 19 passed, including `workshop_large_admission_changes_only_admission`.
- Headroom is about 2x on actions, blocks, bytes and nodes; 1.7x on props per kind.

## Not established
- No qualification on the 3 GB Android reference device (desktop RSS only).
- Only one world measured. Hostile-input memory at the new caps is derived from ADR-003, not re-measured.
- No gameplay-parity claim.

## Consequences
Hosts opt in explicitly. A later qualified Reader profile may supersede this tier.
