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

## STUDIO-006 · The Dramatis Personae

Open **Characters** in the outline. Select a cast member to edit declared text
and boolean properties (including defaults), existing room links and simple
command names when a text lexicon is present. Apply checks the whole draft
with the Rust bridge. Undo and Redo include grammar changes.

Try **Add NPC** in Seed Vault. Give Corvin a name, a starting room, a command
name such as “professor” and a personal reply. In the same room, try
“talk to professor” and “talk to ines”. A new speaker gets a leading identity
check in the shared Talk action. Only that speaker takes the new branch.
Existing branches, including Ines’s knowledge changes, retain their order.

Creation needs Character.name and a many-to-one character_at relation to a
room. Studio supports no shared Character actions or a single compatible
Talk first_match. It blocks other shared action shapes for review. Authors
should still check world triggers and views that apply to the entire kind.

This first increment preserves complex dialogue. It does not edit conditional
branches, schedules, portraits, relationships or selectable player backgrounds.
It introduces no new schema, Reader dependency or language model.
