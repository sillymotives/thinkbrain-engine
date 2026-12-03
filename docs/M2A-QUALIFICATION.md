# M2a: Sea Trials (internal qualification)

Baseline: M1c merged PR #9 at e5edde3b5533b582ae82f4ee91c22e9ab13b6d22916c3366b07e135d6b47d67a, post-merge CI #47154359063 successful.

## Boundaries

M2 is split into two reviewable slices. M2a is a qualification probe, not the public ABI or Reader. M2b is the thin Android host binding, APK packaging and device/offline qualification. Do not merge M2a or begin M2b without explicit approval. No M3 work, production deployment, format freeze or repository changes outside this project.

M2a adds a non-publishable workspace crate using the existing core and serde_json dependencies. No new Rust dependency, core change, or world format change. The byte-at-index export is a temporary test transport, not a production API. Two explicitly scoped export-name attributes are needed for native/WASM linking; no unsafe blocks or raw pointers. Playwright is pinned test infrastructure only, not a product runtime dependency.

## Evidence required

- Existing workspace format/lint/tests and six CLI walkthroughs pass.
- A single embedded corpus replays all six worlds at seeds 42 and u64::MAX, compares full observations, typed outcomes, ordered outputs and snapshots, checks rejection rollback, and compares each restored-session continuation with an independently uninterrupted session. The native report is the cross-target oracle, not a substitute for the existing semantic tests.
- A real headless Chromium session transfers the actual gzip-compressed WASM on loopback, records resource timing and size, then switches offline, checks requests fail, instantiates cached-in-memory bytes, checks JSON decimal strings including signed/unsigned extrema, and compares the complete report against the native result. Startup/replay are local CI measurements, not user-device launch time.
- NDK 28.2.13676358 (r28c) is fetched directly from Google's archive and checked against the published byte size and SHA-1 checksum, independent of runner SDK tools. See [upstream release](https://github.com/android/ndk/releases/tag/r28c). This older pinned NDK is retained for qualification consistency, not selected for final Reader release. It builds the probe shared library and command-line executable for arm64-v8a, armeabi-v7a and x86_64 (API 26). Record raw/gzip sizes, verify exported probe symbols and every shared-library PT_LOAD alignment/congruence at 16 KiB.
- CI artifacts carry JSON evidence, native reference, WASM and Android binaries. No APK-size claims until a real APK is built. Native shared library sizes include the embedded test corpus and replay code.

## Remaining qualification

Android executable execution is not implied by cross-compilation. For physical device qualification, extract the CI artifact on a trusted developer machine and run the matching ABI executable via adb in /data/local/tmp, then compare its JSON report with native.json (no world state or device permissions are required). Example for arm64-v8a:

    adb push arm64-v8a/thinkbrain-platform-probe /data/local/tmp/tb-m2a-probe
    adb shell chmod 700 /data/local/tmp/tb-m2a-probe
    adb shell /data/local/tmp/tb-m2a-probe > device.json
    cmp native.json device.json
    adb shell rm /data/local/tmp/tb-m2a-probe

Do not claim Android runtime parity without a device/emulator result. M2b must implement and exercise a real thin Android host binding, package APK(s), measure zip alignment/compressed APK sizes and run the complete offline host test; also qualify the browser's actual offline asset lifecycle (not merely in-memory execution). The M2a probe is not the save namespace or product bridge. Canonical DecimalU64 restore policy and larger-world optimization remain separately gated.
