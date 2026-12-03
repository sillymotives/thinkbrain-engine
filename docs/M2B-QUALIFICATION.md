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

Download the exact successful draft PR run's m2b-android-apks artifact on Darkstar; verify SHA256SUMS from its root. Use the existing wireless ADB pairing (or USB) with exactly one authorized device or set ANDROID_SERIAL. Leave Wi-Fi on for wireless ADB. Explicit physical-arm64 mode verifies the ARM64-only APK, a 64-bit ARM process, absent Internet permission and native replay parity, and records actual radio settings. It is not the fully disconnected test; the separate CI 16 KiB emulator remains strictly offline. Do not change any owner network settings from a script.

    sha256sum -c SHA256SUMS
    adb devices -l
    bash /path/to/thinkbrain-rust/tools/m2b/android-device.sh apks/app-arm64-v8a-debug.apk native.json pixel-evidence physical-arm64

Use the actual ARM64 APK filename from the artifact. The script installs only the qualification package, force-stops it, executes instrumentation, verifies the full report and records the actual device page size. It never uninstalls or touches the prototype. The APK is debug signed using a CI-generated ephemeral key; an existing qualification installation signed with a different key may reject installation. Do not uninstall or erase data without owner approval. Return the evidence JSON (including the exact APK checksum). A 4 KiB Pixel still demonstrates physical ARM64 parity; the CI 16 KiB emulator separately qualifies 16 KiB runtime execution. Physical testing and owner review are required before closing M2; no M3 work, merge, tag, release or Reader repository creation without the appropriate gate.

Android alignment reference: https://developer.android.com/guide/practices/page-sizes

CI runner disk budget: the first three attempts built and verified all four APKs but failed before boot due to userdata allocation (7372.80 MB required, initially 4765.92 MB and subsequently 7171.47 / 7078.17 MB available despite requesting a smaller partition). The emulator now runs on a separate fresh hosted runner after the APK build job, downloads the same-run artifact and verifies SHA256SUMS, removes only unused preinstalled NDK and .NET toolchains on that disposable runner, installs the exact API 35 google_apis_ps16k x86_64 image, and requires at least 10 GiB free before attempting boot. Keep the actual 16 KiB runtime and offline assertions; never mark boot or replay successful without evidence.
