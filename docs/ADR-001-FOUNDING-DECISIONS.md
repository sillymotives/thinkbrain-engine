# ADR-001: Founding decisions

**Status:** Accepted product and architecture direction, 2 December 2026. Implementation, publication and commercial release remain gated.

This record captures the owner's answers to the founding questions for Operation Rusty Nails. It does not amend the historical Python engine's ADRs or authorize a migration, release, change of repository visibility, or retroactive licensing of existing works.

## Purpose and audience

ThinkBrain exists to make interactive fiction easier to create, share and experience. Traditional interactive fiction players, casual readers, independent authors and people creating with their own AI agents are all intended participants. We have not selected a single commercial demographic or established market demand.

Success means having built something worthwhile. Revenue may support the work, but growth, profitability and replacing the owner's employment are not conditions of success. Let actual adoption inform later business decisions.

## Accepted direction

| Area | Decision |
| --- | --- |
| Interaction | Support typed commands and accessible discoverable actions through the same underlying semantics. Do not require players to type every command. Preserve an author's ability to design mysteries and meaningful discovery; action presentation must not reveal hidden solutions. |
| Multimedia | Permit optional illustrations, audio/music, effects and maps. Text remains central; multimedia capability does not authorize its immediate implementation. Assets and cues require bounded validation, accessible alternatives and resource budgets. |
| Time | Deterministic turn-based behaviour is the foundation. Real-time mechanics are desirable later, but should be explicit, host-supplied and replayable where appropriate. No hidden wall-clock dependency in the core. |
| Expressiveness | Prefer expressive, composable, reusable declarative mechanics over an artificially simple authoring format. Keep the execution model bounded and safe, without arbitrary executable adventure content. Good diagnostics and authoring tools should make complexity manageable. |
| Series | Defer cross-adventure state and sequel mechanics. A future reviewed, versioned chapter-context mechanism may allow authored choices to influence later instalments without sharing arbitrary mutable state between packages. |
| Engine licence | Mozilla Public License 2.0 (MPL-2.0) is the selected intended licence for the new Rust core. Complete rights, contribution and dependency-licence checks and apply the actual licence before distributing covered software. No automatic relicensing of Python, adventure assets, trademarks or unrelated applications. |
| Creator tools | Basic authoring, documentation and validation must be freely available. Public content contracts and independent creator workflows remain essential. No mandatory paid player, AI subscription or catalogue approval to create and locally test an adventure. |
| Official player | Start with a nominal paid official app-store player: GBP 1, or one unit of local currency where permitted and appropriate under store pricing constraints. This is the owner's One Pound Feesh principle, not a price already configured in a store or a guarantee of global uniform pricing. Leave room to make the official player free later. |
| Distribution | Independent creators may distribute their own compatible packages outside any future official catalogue, subject to platform constraints and appropriate security checks. Authors retain control of their works and choose their own content terms. |
| Commercial protection | Allow only proportionate, low-friction protection of separately licensed commercial content. Aim to deter opportunistic unauthorised copying without punishing legitimate customers. Prefer offline-capable purchase verification when needed; no mandatory recurring online checks, invasive device fingerprinting or barriers to save export. No specific DRM implementation authorized. |
| Saves | Design new progress exports for portability across platforms without mandatory cloud synchronization. Separate portable progress from device-specific authentication and local key custody; define validation and trust boundaries. |
| First product | A dependable player, complete Errata, independently installable declarative adventure packages and a modest documented creator toolchain. Graphical Studio, iOS, a marketplace, series state and other expansions are later missions, not first-release prerequisites. |
| Compatibility | The Rust generation may replace unpublished Python interfaces, package formats and prototype save formats. Preserve intentional gameplay and original editions, document deliberate differences, use distinct storage identities and protect all existing data. No requirement to reproduce accidental historical behaviour or maintain an indefinite dual runtime. |

## Licence and price are separate

MPL-2.0 permits commercial use, redistribution and modification. Its file-level copyleft applies to covered source files when distributed, while allowing larger works under separate terms where the licence's requirements are met. An official store build can be sold for a nominal fee, but recipients must retain their MPL rights in covered source. Independent free or commercial implementations are acceptable. Do not use DRM, store terms or other restrictions to abridge those rights.

The official player application, bundled adventures, artwork, audio, branding and any separately licensed content require their own scope and ownership decisions. Nothing in this record claims those works are currently MPL licensed. Do not import proprietary source or assets into the new repository without establishing permission.

References:
- [Mozilla Public License 2.0](https://www.mozilla.org/en-US/MPL/2.0/)
- [Mozilla MPL 2.0 FAQ](https://www.mozilla.org/en-US/MPL/2.0/FAQ/)
- [Google Play pricing guidance](https://support.google.com/googleplay/android-developer/answer/6334373): a paid app may become free; an app previously offered free cannot become paid under the same package identity.

The nominal price reflects the owner's preference for a small deliberate purchase rather than a free initial store listing. This is a product choice, not evidence that payment universally increases perceived value. Verify permitted prices, taxes, distribution rules and the final listing before release.

## Consequences for engineering

- The runtime must remain usable independently of the official paid player. A free creator CLI and validation/playtest workflow are first-class deliverables.
- Typed input and structured UI actions must converge on validated command execution. Observations and asset presentation cannot independently mutate gameplay.
- Optional real-time and series features should not distort the initial engine or force implementation before an actual author requirement exists.
- Portability includes content, deterministic behaviour and progress exports, not just compilation to several platforms.
- Security, accessibility and resource frugality remain gates: mobile device-specific initial download target below 50 MB, strict ceiling below 100 MB, and measured installed size, memory and startup.
- The first-release target is intentionally smaller than the eventual ecosystem. R0 reference qualification and explicit R1 approval remain mandatory.

## Deliberately open

Precise licensing scope and notices for non-core components, public-release timing, dependency/toolchain choices, package and save schema details, approved content protection mechanism, store listing and tax arrangements, graphical UI technology, and future commercial services. Record new decisions when evidence or owner authorization warrants them. No new code or repository publication is approved by this ADR.
