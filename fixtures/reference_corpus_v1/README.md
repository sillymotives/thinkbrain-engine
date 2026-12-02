# ThinkBrain Executable Conformance Corpus v1

Language-independent JSON fixtures defining the executable behavioural contract for
ThinkBrain's declarative runtime (`story_schema_version = 2`, including ENGINE-003a/b/c,
ENGINE-004, and ENGINE-005a/b/c/d).

Any runtime implementation (Python reference, future Rust `thinkbrain-core`, or other
portable targets) can load these files directly without depending on Python code.

## Fixture Inventory

| File | Coverage |
|---|---|
| `rng_vectors.json` | Deterministic 64-bit SplitMix64 `next_u64` and `randbelow` bit-exact vectors |
| `validation_cases.json` | Valid story fingerprints + fail-closed invalid/adversarial schema cases and exact error codes |
| `observation_cases.json` | Pure zero-turn Looking Glass `observe()`, `list_views()`, and `render_view()` structured projections |
| `rollback_cases.json` | Atomic transaction rejection & full state rollback on record commit and deduction underflow |
| `parser_unicode_cases.json` | Ambiguity prompts, Unicode aliases/connectors (`café`, `éclairer`, `avec`), connector-less `xref`, and `MAX_COMMAND_LENGTH` |
| `persistence_cases.json` | Authenticated HMAC-SHA256 `save_schema = 4` round-trip, tampered MAC, wrong profile/adventure, `SAVE_FROM_NEWER_VERSION`, duplicate JSON keys |
| `errata_walkthroughs.json` | Complete turn-by-turn walkthroughs of all 4 endings + flood/lighting/darkness ripples on `examples/errata_clerk_v2/story.json` |

## Verification (Python Reference)

```bash
PYTHONPATH=src pytest tests/test_conformance_corpus_v1.py -v
```
