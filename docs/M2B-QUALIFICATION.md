# M2b: Landfall (internal qualification)

Baseline: M2a merged PR #10 at c23416f4a2e439355a8ad505d753df18ba8d5047945e7d80b152979b8e2ab845, post-merge Rust CI [#47156368111](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47156368111) and platform CI [#47156368325](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47156368325) successful. Owner authorized this isolated slice.

## Scope and boundaries

The app is a disposable debug qualification host, not the commercial Reader, not a public ABI and not a new product repository. Keep the existing Python prototype, package identity and data untouched. Application ID: com.sillymotives.thinkbrain.qualification. No Internet permission, backups, store upload, release signing, new Rust dependencies or core changes. All engine decisions remain in Rust. The native adapter only marshals the trusted embedded M2a corpus report from the existing thread-local probe; it is not a general session API. The C translation unit uses the NDK's JNI headers, a bounded 4 KiB stack buffer and checked Java array allocation/copy, without exposing pointers or handles to managed code. Kotlin's standard library is part of the selected host toolchain, not an engine dependency. No player saves are implemented; the two test reports are isolated in the qualification application's private files directory. The browser cache is separately namespaced, contains only probe assets and is not a save namespace or Reader PWA.

## Required evidence

- Unchanged Rust workspace tests and M2a cross-target qualification green.
- Android host: JDK 21, Gradle 8.13, AGP 8.11.1, Kotlin 2.2.21, Android SDK 36, minimum API 26, pinned NDK r28c. Build debug-signed per-ABI APKs for arm64-v8a, armeabi-v7a and x86_64 plus a universal APK.
- Inspect the actual APK archives: all expected ABIs, both libraries per ABI, signatures, no Internet permission, uncompressed native entries matching the cross-built bytes, all ELF LOAD segments aligned/congruent to at least 16 KiB, zipalign -c -P 16 -v 4. Record actual ZIP/APK file bytes, raw and compressed entry bytes, and native gzip comparison bytes. APK size is not Play delivery or installed size. Enforce the strict 100 MB qualification ceiling; product Reader target remains below 50 MB device-specific initial download.
- Real Android app process: instrumentation calls the JNI adapter, verifies absent Internet permission in both modes and airplane mode plus disabled Wi-Fi in strict offline-emulator mode, runs the entire twelve-replay corpus and verifies decimal boundaries. Pull the private report via run-as and compare its bytes with the native oracle (excluding the CLI's single terminal newline). CI must exercise the x86_64 app on an actual 16 KiB Android emulator and record measured page size and replay time. This is not proof on the owner's ARM64 Pixel.
- Browser: fresh Chromium profile; online Service Worker installs a content-addressed cache of the HTML, JS and WASM. Stop the browser and HTTP server, reopen the same profile offline, assert Service Worker navigation and exact native report equality, repeat after reload, prove an uncached request is blocked and a missing cached WASM fails closed. Record install, cold navigation/replay and reload timings. Browser asset version is qualification-only. No public cache update policy or production deployment.
- All actual observed evidence, including any failure, is published as CI artifacts. No claim of Android device parity without a device result.

## Physical Pixel gate

Download the exact successful draft PR run's m2b-android-apks artifact on Darkstar; verify SHA256SUMS from its root. Use the existing wireless ADB pairing (or USB) with exactly one authorized device or set ANDROID_SERIAL. Leave Wi-Fi on for wireless ADB. Explicit physical-arm64 mode verifies the ARM64-only APK, a 64-bit ARM process, absent Internet permission and native replay parity, and records actual radio settings using WifiManager.wifiState (read-only ACCESS_WIFI_STATE, not INTERNET). It is not the fully disconnected test; the separate CI 16 KiB emulator remains strictly offline. Do not change any owner network settings from a script.

    sha256sum -c SHA256SUMS
    adb devices -l
    bash /path/to/thinkbrain-rust/tools/m2b/android-device.sh apks/app-arm64-v8a-debug.apk native.json pixel-evidence physical-arm64

Use the actual ARM64 APK filename from the artifact. The script installs only the qualification package, force-stops it, executes instrumentation, verifies the full report and records the actual device page size. It never uninstalls or touches the prototype. The APK is debug signed using a CI-generated ephemeral key; an existing qualification installation signed with a different key may reject installation. Do not uninstall or erase data without owner approval. Return the evidence JSON (including the exact APK checksum). A 4 KiB Pixel still demonstrates physical ARM64 parity; the CI 16 KiB emulator separately qualifies 16 KiB runtime execution. Physical testing and owner review are required before closing M2; no M3 work, merge, tag, release or Reader repository creation without the appropriate gate.

Android alignment reference: https://developer.android.com/guide/practices/page-sizes

CI runner disk budget: the first three attempts built and verified all four APKs but failed before boot due to userdata allocation (7372.80 MB required, initially 4765.92 MB and subsequently 7171.47 / 7078.17 MB available despite requesting a smaller partition). The emulator now runs on a separate fresh hosted runner after the APK build job, downloads the same-run artifact and verifies SHA256SUMS, removes only unused preinstalled NDK and .NET toolchains on that disposable runner, installs the exact API 35 google_apis_ps16k x86_64 image, and requires at least 10 GiB free before attempting boot. Keep the actual 16 KiB runtime and offline assertions; never mark boot or replay successful without evidence.

Radio verification: the dedicated runner booted the API 35 16 KiB image in 59.366 seconds on run 47169006458, then rejected the offline preflight before installation. The persisted Settings.Global.WIFI_ON field is not a Boolean (Android 15 also represents Wi-Fi disabled by airplane mode as 3; see https://android.googlesource.com/platform/packages/modules/Wifi/+/refs/heads/android15-release/service/java/com/android/server/wifi/WifiSettingsStore.java). Do not use that field as the gate. The shell now records persisted and actual status, checks cmd wifi status, and the in-process test independently requires WifiManager.WIFI_STATE_DISABLED plus airplane mode in offline-emulator mode. Read-only ACCESS_WIFI_STATE is confined to the qualification APK; INTERNET remains forbidden and neither mode changes physical device network settings. The actual radio values for the failed run were not recorded, so the exact cause remains unconfirmed. CI retains radio setup evidence on failure and opts out of emulator metrics.

Instrumentation output: run [47170534827](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47170534827) successfully booted the 16 KiB emulator, disabled its radios, installed the qualification APK, and printed LANDFALL_PASS. The host script then failed because Android's pretty instrumentation output suppressed the required final result code when stream text was present; the report was not pulled or compared. Use `am instrument -w -r` (raw mode) to retain the result code, require exactly one final success code and the pass marker, and still require byte-for-byte native oracle equality. See [AOSP instrumentation reporter](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/cmds/am/src/com/android/commands/am/Instrument.java). No application, engine or offline requirement changes.

## Qualified source and physical evidence (2026-12-03)

Tested source: `3daeee3b009ea9d8a7b8e5ec964d56e3045bbca31e7cd930249c6d29bc416fc9`. All three exact-source workflows completed successfully: [Rust regression #47176280616](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47176280616), [M2a #47176280603](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47176280603), and [M2b #47176280558](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47176280558). No Rust core, Cargo dependency, world fixture or public-format changes in PR #11.

| Measurement | CI x86_64 emulator | Owner Pixel 10 Pro |
| --- | --- | --- |
| Android API | 35 | 37 |
| Mode | offline-emulator | physical-arm64 |
| ABI | x86_64 (primary) | arm64-v8a |
| 64-bit process | true | true |
| Page size (bytes) | 16384 | 4096 |
| Airplane mode | true | false |
| Wi-Fi off | true | false |
| WifiManager radio state | 1 (disabled) | 3 (enabled) |
| Internet permission | false | false |
| Fixture/seed replays | 12 | 12 |
| Report bytes | 275028 | 275028 |
| Native load and replay (ms) | 203.410137 | 61.979817 |
| Byte-for-byte native report parity | true | true |

Both runs returned `LANDFALL_PASS` and `INSTRUMENTATION_CODE: -1`. The Pixel evidence was supplied by the owner from the exact qualified script over wireless ADB; the host checked the downloaded archive digest, the native reference and ARM64 APK checksums, the ABI, and the full report bytes. Owner device identifiers are intentionally omitted. The physical test is not evidence of a disconnected physical device or a physical 16 KiB ARM device.

- Native report SHA-256 (both): `3f14210362750326e2c624d9da2b6bbffbb43582ea530604420d14a656c407f5`.
- Tested x86_64 APK SHA-256: `17d8b0bf4bc9ee8a6888129c5f31cc909790125bb802e075e067d263147d2d8f`.
- Owner-tested ARM64 APK SHA-256: `1292356c25b9ed95a9b7a293822527808687d04d87d52feaadb4d51dcbda85c0`.
- [Exact APK archive #15760234503](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47176280558/artifacts/15760234503), SHA-256 `6b5aeaede666b5edcf66ba2763a9eed14d5d4e3d53fdfecc89254072e623de76`.
- [Automated Android evidence #15759933698](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47176280558/artifacts/15759933698) and [browser evidence #15761590932](https://github.com/sillymotives/thinkbrain-rust/actions/runs/47176280558/artifacts/15761590932). Artifacts are retention-limited.

Verified debug APK sizes in bytes: arm64-v8a 1729121; armeabi-v7a 1465425; x86_64 1876155; universal 3351089. All four passed signature, native library equality, ELF/ZIP 16 KiB alignment and absent INTERNET checks. These are qualification APK sizes, not Reader download or installed-size claims. Browser persistent cache installation 179.2 ms, cold offline navigation and replay 219 ms (startup 10.1 ms; replay 111.6 ms), reload startup 9 ms and replay 77.3 ms. Browser and server were stopped before reopening offline; missing cached WASM and uncached requests failed, and replay matched native. Measurements are observations on the specified workloads, not general performance guarantees.

Owner download note: the local `gh run download` rejected the artifact with a path-traversal warning. The owner instead fetched the exact artifact ZIP using `gh api repos/sillymotives/thinkbrain-rust/actions/artifacts/15760234503/zip`, verified its published archive SHA-256, then read only the explicitly named SHA256SUMS, native.json and apks/app-arm64-v8a-debug.apk entries (rejecting duplicate matches; writing only fixed local paths in a fresh directory). The individual file digests matched SHA256SUMS. Do not bypass path-traversal guards or extract unknown archive paths. The cause of the CLI rejection was not established.

**Review disposition:** all M2b technical acceptance criteria are met on the tested source. This evidence-only documentation change does not modify the qualified executable inputs; subsequent CI/build artifacts may have different ephemeral debug signatures and must not be confused with the owner-tested APK. Keep the exact tested source and artifact identities above. No product Reader, full game port, stable ABI, public release, or M3 work authorized by this result. Merge remains at the owner gate.


### Offline emulator radio-state follow-up (experimental harness)

The strict CI wrapper checks shell radio policy before and after APK installation, requiring three consecutive samples of airplane mode enabled, persisted Wi-Fi policy off and shell radio disabled. The app independently requires stable actual WifiManager disabled state before replay and rechecks after replay. These are sampled environment-hygiene checks, not continuous radio monitoring; the absent/denied INTERNET permission is the app-level network isolation guard. Neither shell policy alone nor a timeout is sufficient to pass. Physical-arm64 mode is not modified. Capture setup and dumpsys diagnostics at each phase. Earlier shell/app disagreement remains a hypothesis to investigate until exact-head emulator results are available.
