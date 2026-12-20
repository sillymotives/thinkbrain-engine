# ThinkBrain Studio 0.4 · review prototype

Build and open one offline HTML file. This experiment lives beside the engine for review.
It does not select the eventual Studio framework, licensing model or repository boundary.
See ADR-001, the KDD-18 proposal (#104) and the package work in #112.

## Try it

From the repository root with Python 3.10+ and the workspace Rust toolchain:

```sh
rustup target add wasm32-unknown-unknown
python3 studio/build.py
```

Open the path printed by the script (normally `target/ThinkBrain-Studio-0.4.html`).
The first build needs Cargo dependencies. After fetching them, set `CARGO_NET_OFFLINE=true`
for offline builds. No web server, account or network access is required to edit or play.
The Guide includes build sources and dependency notices. Build only in a clean public checkout,
as the source archive includes workspace Rust source files.

1. Open Seed Vault, select the starting room, choose Change and pick Tavern.
2. Edit a description. Check the package, then Playtest using a command or action.
3. Save an unsigned local .tbp, reload Studio and reopen the downloaded book.
4. Try New and choose The Locked Door. Type “take key”, “unlock door”, “go door”.

## Review boundaries

- The UI edits Core worlds directly. It does not preserve higher-level authoring sources or
  comments. New starts from a template. Save downloads a copy and cannot confirm disk writes.
- The browser bridge uses synchronous WebAssembly and seed 42. Inputs are local.
  Signed books need an independently trusted public key registry and open as unsigned copies.
  Studio has no publisher signing workflow.
- This draft extends the package inventory with optional `presentation.json`.
  The role is `presentation`, media type `application/vnd.thinkbrain.presentation+json`.
  Example: `{"version":1,"rooms":{"vault_hall":"tavern"}}`.
  The loader checks hashes, strict JSON, a 64 KiB cap, up to 4,096 entries and a closed
  list of styles. Studio checks room references. The sprite sheet is built into Studio.
  Room art stays outside Core and the snapshot digest. Legacy 0.3 properties stay in the
  world, with explicit overrides (including auto) in presentation data.
- Older loaders can reject that entry. Guide → Export compatible copy omits it, losing
  new overrides. Android and production catalogues are outside this draft.
- The room sheet was generated for this prototype. Review artwork and distribution terms
  before release. No commercial adventures or publisher credentials are required.

## Checks

```sh
cargo test --locked -p thinkbrain-package
cargo clippy --locked -p thinkbrain-studio --target wasm32-unknown-unknown -- -D warnings
python3 studio/smoke.py target/ThinkBrain-Studio-0.4.html
```

The optional smoke test uses Python Playwright and Chromium. Set CHROMIUM to an existing
Chromium executable or use Playwright's installed browser. The native regression test
restores a progressed session across both fresh and legacy visual overrides.
