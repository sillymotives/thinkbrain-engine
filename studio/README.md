# ThinkBrain Studio 0.5 · experimental offline editor

Build and open one offline HTML file. This experiment remains in the engine repository
during the current evaluation phase; long-term repository placement remains open
(see ADR-001, KDD-18 #104, and TBP-001 #112).

## Try it

From the repository root with Python 3.10+ and the workspace Rust toolchain:

```sh
rustup target add wasm32-unknown-unknown
python3 studio/build.py
```

Open the path printed by the script (normally `target/ThinkBrain-Studio-0.5.html`). After dependencies are cached, set
`CARGO_NET_OFFLINE=true` for offline builds. No web server, account, or network access
is required to edit or play. Build only in a clean public checkout, as the source
archive includes workspace Rust source files.

## Architecture & Review Boundaries

- **Domain-independent `presentation.json` v1:** Studio writes optional `presentation.json`
  (`role: "presentation"`, `media_type: "application/vnd.thinkbrain.presentation+json"`,
  `<= 64 KiB`, `<= 4,096` scenes):
  `{"schema_version":1,"scenes":{"vault_hall":{"art":"preset:tavern"}}}`.
- **Zero Studio 0.3 legacy machinery:** No `tb_studio_room_art` world properties, no
  `"auto"` override sentinel, and no compatible-copy export stripping. Absence of a scene
  entry means default/unassigned.
- **Graceful preset fallback:** `thinkbrain-package` enforces identifier syntax without
  hardcoding Studio's 16 built-in starter sprites. Studio gracefully preserves unavailable
  external `preset:*` bindings and falls back to an auto preview sprite; text-only hosts
  (CLI / Android text mode) ignore unavailable presets cleanly.
- **Explicit WASM bridge framing:** `crates/thinkbrain-studio` prefixes every `process()`
  response with `0x00` (OK payload) or `0x01` (UTF-8 error JSON). Signed `.tbp` files
  require an independently trusted `trusted_keys.json` registry and open explicitly as
  unsigned local working copies.
- **Deferred binary media:** Binary artwork, audio, and font embedding (`asset:*` and
  `artwork`/`audio`/`localisation` inventory roles) remain rejected fail-closed until
  lazy per-entry extraction and memory caps are designed.
- **Prototype artwork notice:** `studio/rooms.png` is prototype art for this review build.
  Verify provenance and licensing before any public distribution.

## Checks

```sh
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p thinkbrain-studio --target wasm32-unknown-unknown -- -D warnings
python3 studio/smoke.py <built-studio-html>
```

## Story flow

Worlds without Room or Location entities open on Story flow. For a spatial
world, switch between World map and Story flow in the map toolbar. Pick an
action or ending to edit it in the inspector. Follow the inspector links
to see which property connects two cards. Pan, zoom and Fit work in both views.

Start shows matching initial availability or ending conditions for entries
without parameters. Other arrows match literal set_prop effects (including
first_match alternatives) to property tests in allow_when or ending conditions.
The chart recognises direct equality and integer comparisons under AND/OR.
A single matching term can draw a link. Other terms, rule guards, visibility,
triggers and runtime effects can change the outcome. Untraced cards remain
editable. Use Playtest to verify paths. Dense graphs report partial coverage
when link or comparison limits are reached.

Core permits initial_relations to be absent. Studio uses an empty list in
memory in that case and retains the original source until a world edit.
Explicit null, non-arrays and malformed relation entries are still rejected.

### Adventure compatibility check

In Studio, choose **Check package → Test opening choices** to probe each
choice from the same starting snapshot. A refusal may be intentional.

For batch checks, run from the repository root after building, with Playwright and Chromium.
Append any number of raw Core worlds or TBP files. For signed books pass
`--registry /path/to/trusted_keys.json` with independently trusted public keys.

```sh
python3 studio/compatibility.py target/ThinkBrain-Studio-0.5.html
```

The runner always includes seven public worlds. It uses a fresh browser
context per case, imports through the file picker, checks the package,
renders Playtest and probes every opening choice from seed 42. A nonterminal
world needs a committed first turn to pass. It downloads an unsigned working
copy, reopens it in a fresh page and compares the world digest, initial view,
first-turn results and card count. Counts distinguish refusals from turns.
Failure returns a nonzero exit code. Keep reports private for private inputs.

This checks entry into play and round-trip behaviour. It does not prove every
branch, ending, free-text command or media asset. Use adventure-specific
playthroughs for those. Raw worlds use Studio's default conservative tier.
