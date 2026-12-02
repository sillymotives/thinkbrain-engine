# R0 Provenance, Reference Corpus Hashes & Errata Parity Record

This document preserves the R0 Python reference provenance and Errata parity evidence inside the private `thinkbrain-rust` repository so remote reviewers can audit exact commits, fixture hashes, and known limitations without relying on local agent directories.

## Frozen Experiment Reference

- **Repository:** `sillymotives/think-brain-engine`
- **Integrated reference commit (`main`):** `2a3581306b2c4bad1125395189d96da60248e233` (PR #52 merge; full 141-entry source tree identical to tested candidate `3e60ec31d340836195137a22f31b0a10ab59e741`)
- **Post-merge CI run:** `46963065645` (`completed` / `success` on Python 3.11 and 3.13)
- **Base RC1 main:** `4d1cb787b15b491a538d6f3ba1741a9b9ba72b90`
- **Merged ENGINE-005 stack heads:**
  - PR #48 (`ENGINE-005a` Looking Glass): `e6df1ef4991cb3c919d45cd9c49d153f43b0c002` (468 tests)
  - PR #49 (`ENGINE-005b` Living Records): `ef7c8b8b64d761f3cef105581ec9b90d3e2dacea` (476 tests)
  - PR #50 (`ENGINE-005c` Deductionist): `a6eb060d5ffe9da5e223719649163ee402b1dd9f` (482 tests)
  - PR #51 (`ENGINE-005d` Living Prose): `5fa7621c5f64a3ae86753e6ffedb0a0f67f9816e` (486 tests)
  - PR #52 (Errata Trial & Conformance Corpus v1): `3e60ec31d340836195137a22f31b0a10ab59e741` (505 tests)

## Frozen Reference Corpus SHA-256 Manifest

Copied byte-for-byte from `think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233` into `fixtures/reference_corpus_v1/`. Expected outputs are never regenerated from Rust.

| File | SHA-256 |
|---|---|
| `fixtures/reference_corpus_v1/README.md` | `bd691983fd16cf74eb12ea1ebd92bce07577c82f910c04ad5c44f201b4ebf0a4` |
| `fixtures/reference_corpus_v1/rng_vectors.json` | `db773f0248e3b1fb200d80d34c6f98a1793cb261e800f292bfae8657f85688e7` |
| `fixtures/reference_corpus_v1/validation_cases.json` | `f418841e9366b57e66564a73c0bf11d0db99ddb98e097750fd8898626a2c22f9` |
| `fixtures/reference_corpus_v1/observation_cases.json` | `8c3674af312415ce33a65cc123ad7ae6bac6d3f9854b777ab82a467740f232ff` |
| `fixtures/reference_corpus_v1/rollback_cases.json` | `c9c08ebc77723d9dbbd6c53b88084ceaa27feda9509a188b28cf8013fdf1ad35` |
| `fixtures/reference_corpus_v1/parser_unicode_cases.json` | `94ea15abcf25a1d0c2b77609d6355c474ad92f1d50ce51adb9526358c215377f` |
| `fixtures/reference_corpus_v1/persistence_cases.json` | `270751fde0e5d9b90d265b38a9794f4cf443139c9bab9d5bf3e779652d95a15e` |
| `fixtures/reference_corpus_v1/errata_walkthroughs.json` | `57abb742539d82e350d530853a7ea4a1a66fdb2467eed0284d6ff544f50a75db` |
| `examples/errata_clerk_v2/story.json` (in reference repo, not copied into R1a) | `b7e0e29b176c752dcc31c13d3bb7ffdc63b41ea0330a01852b559f81f53ea1a5` |

Reference Python corpus runner verification against detached checkout `2a358130`:
- `pytest tests/test_conformance_corpus_v1.py -v`: **11 passed in 0.57s** (Python 3.13.5).

## Errata Clerk Gameplay Parity Summary (Recovered R0 Report)

- **Data-only edition:** `examples/errata_clerk_v2/story.json` (114,368 bytes, 0 errors, 0 warnings) in `think-brain-engine@2a358130`.
- **Parity coverage:** All 12 rooms, 13 items, 3 reactive characters (Bramwell, Maren, Tamsin), 5 civic records (`REC-101`..`REC-105`), 9 cross-reference pairs, causal ripples (flood/drain, bright fountain vs. dark chalk + lantern guard, Unlisted Corridor, Vermilion Charter gate), mischievous parser responses, all 4 endings (*The Open Ledger*, *The Ink-Sovereign*, *The Palimpsest Town*, *The Quiet Rescue*), zero-turn observation, and authenticated save/restore.
- **Differential check (`tools/verify_errata_differential.py`):** 123/123 side-by-side commands across 5 playthrough traces matched on room, inventory, turn count, official records, stamp count, `ended`, and `ending_id` between Python `ErrataClerkAdventure` and declarative `story.json`.
- **Recorded R0 limitations (retained for R0 closeout disposition before R2):**
  1. Static prose blocks do not interpolate live turn/stamp counters into footer strings (structured counts live in `ObservationSnapshot` and `status`/`diff` views).
  2. `REC-104` canonical value token uses `WALLED_OFF` (`RECORD_VALUE_RE`), preserving `"walled off"` player input and display label.
  3. `"inspect ledger"` is intentionally disallowed as a Looking Glass alias under the reserved-leading-verb guard (`"ledger"`, `"records"`, `"read ledger"`, `"check ledger"` remain active).
  4. Full Android package/bridge qualification at `2a358130` remains a separate downstream gate outside R1a.
