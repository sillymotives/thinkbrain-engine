# ADR-001: Founding decisions

**Status:** Accepted product and architecture direction, 2 December 2026, with a product clarification accepted 3 December 2026 (see addendum). Implementation, publication and commercial release remain gated.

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
| First product | Original internal qualification target (see 3 December addendum for commercial launch): a dependable player, complete Errata, independently installable declarative adventure packages and a modest documented creator toolchain. Graphical Studio, iOS, a marketplace, series state and other expansions are later missions, not first-release prerequisites. |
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
- The technical qualification target is intentionally smaller than the eventual ecosystem. Historical R0/R1a evidence remains preserved; current milestone approvals and release gates are in [ROADMAP.md](ROADMAP.md).

## Deliberately open

Precise licensing scope and notices for non-core components, public-release timing, dependency/toolchain choices, package and save schema details, approved content protection mechanism, store listing and tax arrangements, graphical UI technology, and future commercial services. Record new decisions when evidence or owner authorization warrants them. No new code or repository publication is approved by this ADR.

## 3 December 2026 — Reader, Bookshop and product boundaries

**Accepted owner direction; supersedes conflicting first-product wording above.** This decision authorizes documentation only, not new repositories, billing implementation, licensing changes or public release.

### Three products

- **Engine:** keep the intended MPL-2.0 core, free creator CLI, compiler/lowering tools, text adapter, package tooling and public specifications together in the `thinkbrain-rust` Cargo workspace. Do not split individual crates into separate repositories.
- **Reader:** the official application, with a separate product repository (proposed `thinkbrain-reader`) when host work warrants it. Reuse suitable existing Android prototype work. Reader owns accessible presentation, multimedia, local library, portable saves and the integrated Bookshop. Use public engine contracts only.
- **Studio:** future graphical authoring product, with a separate repository (proposed `thinkbrain-studio`) when authorized. Studio pricing and licensing are undecided; free authoring, validation and local playtesting do not depend on it.
- The Bookshop is embedded in Reader, not a separate consumer app. Future commercial backend infrastructure may have a separate repository and security/release boundary. Neither store services nor entitlements belong in the core or standard package format. No empty repositories in M0.

### One Pound Feesh

| Offering | Intended UK price |
| --- | --- |
| Reader, including the complete *The Secret That Wasn't* | GBP 1 |
| *The Errata Clerk*, separate adventure | GBP 1 |
| *Energy Never Dies… But You Can*, separate adventure | GBP 1 |
| Basic creator tools and independent compatible package imports | Free |

The complete first-party collection would cost GBP 3 including Reader once all three games are available. Prefer one whole local currency unit where permitted and appropriate. These are intended prices, not configured listings. The owner accepts ordinary platform commissions. Use supported platform billing where applicable for one-time first-party purchases, with purchase restoration and offline play after valid installation. Verify actual store policies, prices, fees, taxes, refunds and content rights before implementation and release.

No subscription, advertising, mandatory account for local imports, or recurring online gameplay check is part of this decision. Independent creators retain ownership, control their prices and may distribute elsewhere. Preserve original Python editions in history; replace existing deployments with their qualified Rust counterparts at cutover (see retirement policy below). A minimal signed free catalogue can support independent feeds; the Reader must remain usable when the Bookshop is unavailable. First-party purchases are a pilot for distribution, not authorization to build third-party payment/payout infrastructure.

### Qualification versus launch

*Errata* remains the first full Rust conversion and internal engineering/authoring qualification title. M4 qualifies Reader and packages with Errata; this does not authorize a paid app-store launch. *Secret* is the commercial flagship bundled with Reader because its playful experimentation best demonstrates ThinkBrain. Qualify it before any paid public launch. Offer Errata and Energy as separate purchases when qualified; aim for the complete three-title offering, with any staged launch requiring explicit owner approval. Revalidate compatibility against the returning worlds before freezing public v1 contracts. See the roadmap for technical qualification, launch, recovery and third-party commerce gates.

### Pre-release cutover and retirement policy (owner clarification, 3 December 2026)

The current Python deployments and Android prototype are pre-release test systems. The owner reports no established returning player base; there is no commitment to support experimental Python saves or formats in the Rust generation.

- Retain the existing game repositories and `thinkbrain-android`. Prefer evolving the latter into Reader (rename only when useful and authorized) and converting the game repositories into adventure authoring projects producing portable packages. Keep the shared engine/toolchain in `thinkbrain-rust`; establish Studio and commercial backend repositories only when justified.
- Freeze and identify final qualified Python editions, exact engine pins, assets, build instructions and regression evidence before replacing them. Preserve source, tags and history.
- Qualify each Rust replacement before switching its active deployment. A short transition is acceptable, not a permanent dual-runtime maintenance obligation. Preserve intended free web access through the replacement games.
- After verified cutover, retire obsolete Python host code, CPython/Chaquopy dependencies and redundant deployment jobs/services from active maintenance. The historical Python engine and editions become reference archives, not supported parallel products. Archive the standalone Python engine repository only after dependent deployments and the parity-oracle workflow no longer need active changes.
- No automatic migration or backward-compatibility guarantee for prototype saves. Use separate storage identities or explicit opt-in reset/export paths; retain original data rather than silently overwriting it. Explain experimental incompatibility to testers. Maintenance retirement does not authorize deletion of user data, repositories, branches, assets or historical evidence.

Only one engine generation will be actively maintained after completed cutover. This clarification does not authorize immediate deployment changes or repository archival/renaming during M1a.
