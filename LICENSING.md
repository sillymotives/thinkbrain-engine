# Licensing scope

ThinkBrain's engine is intended to remain open and independent of the commercial Reader and adventure catalogue. The selected engine licence is the Mozilla Public License, version 2.0 (MPL-2.0); the full unmodified licence text is in [LICENSE](LICENSE).

## Covered software

Original ThinkBrain Rust software source in `crates/thinkbrain-core/`, `crates/thinkbrain-cli/` and `crates/thinkbrain-platform-probe/` is covered by MPL-2.0, consistent with the workspace's Cargo licence declaration. This notice applies to the original software in those paths, not separately identified third-party materials or separately authored adventure content embedded in a test or fixture.

This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

## Public test fixtures

Fixtures listed in [fixtures/PROVENANCE.md](fixtures/PROVENANCE.md) as original synthetic or engine test material, including everything under `fixtures/synthetic/`, were written for this engine's test suite and are covered by MPL-2.0 together with the software. Their narrative is intentionally reusable. Commercial adventure material is not part of the public tree.

## Separate rights

- Adventure manuscripts, dialogue, narrative data, characters, world content, artwork, audio and other commercial assets (including adventure content in `fixtures/` or test material) are not granted an MPL licence merely because they appear in this repository. Use separately stated permissions where available.
- Third-party components retain their own licences and notices.
- This notice does not grant rights to the ThinkBrain name or branding, the original Python engine, unrelated repositories, the planned Reader or Studio products, or any separately licensed material.
- Other repository material is not licensed by this notice unless separately identified as covered software or accompanied by its own licence.

MPL-2.0 allows commercial use and independent implementations subject to its terms. The planned paid Reader is a separate product; purchase of the Reader will not be required to exercise rights in MPL-covered source. Independent creators retain ownership of their own works.

See [ADR-001](docs/ADR-001-FOUNDING-DECISIONS.md) for the product boundaries. Dependency licence, contribution provenance and distribution checks remain required before a product release.
