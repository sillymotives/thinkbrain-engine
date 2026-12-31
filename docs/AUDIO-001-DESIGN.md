# Mission AUDIO-001 — The Sound of Silence
## Reconnaissance, Format Contract & Architecture (`AUDIO-001A`)

- **Mission:** `AUDIO-001` (*The Sound of Silence*)
- **Engine Baseline:** `sillymotives/thinkbrain-rust` @ `f683e6faf3b99a5036ca74874c659f9eb374acf7bb387b08d943c46203ab7517`
- **Android Baseline:** `sillymotives/thinkbrain-android` @ `c4e563ec3a39be643566246be357f448785a1b0e`
- **Qualification Adventure:** `sillymotives/Energy-never-dies-but-you-can` (`ENERGY-002`, `feat/energy-002h-qualification` @ `66bc528`, Core `world_digest = 3befebbe2598533123b62123b9130b21d228eb4d1cb7d7ec0ba684afa2ae6aa9`)
- **Status:** Architecture contract and reconnaissance complete; zero Core modifications required.

---

## 1. Existing Architecture Audit

### 1.1 `thinkbrain-core` `MediaCue` & `MediaChannel` Semantics
- `crates/thinkbrain-core/src/model.rs:114-132` already defines `MediaChannel` with all four audio channels plus image:
  - `Voice` (`"voice"`) — dialogue & recordings (foreground, replayable)
  - `Sfx` (`"sfx"`) — machinery, doors, impacts (short, bounded)
  - `Ambience` (`"ambience"`) — environmental atmosphere (optional looping)
  - `Music` (`"music"`) — original adventure scores (optional looping)
  - `Image` (`"image"`) — deferred outside `AUDIO-001`
- `Session::step()` deterministically emits `StepOutput::MediaCue(MediaCue { order, asset_id, channel, alt_text })` alongside `Narrative` lines, bounded by `max_media_cues_step = 16` and `MAX_CUE_ALT_TEXT_BYTES = 512`.
- **Zero Core modifications are required.** Audio playback, pause/resume, stop, and replay are pure host presentation operations that never invoke `Session::step()`, never mutate world state/RNG/step count, and never alter snapshots.

### 1.2 World Digest & Save Compatibility Audit (Section 8)
- `crates/thinkbrain-core/src/compiler.rs:53-60` computes `world_digest = SHA-256(serde_json::to_vec(&data))` over the full compiled `WorldData` struct, including `Effect::EmitCue { asset_id, channel, alt_text }`.
- **Explicit Compatibility Contract:**
  1. **Audio-only package updates preserve saves 100% automatically without weakening save validation:** replacing an audio recording with improved mastering, adjusting recording volume, changing an asset's distribution codec (e.g. `audio/wav` ↔ `audio/ogg` ↔ `audio/opus`) under the same stable `asset_id`, adding an unreferenced audio asset, or replacing room ambience audio under the same `asset_id` modifies only `payload.zip` audio entries and `manifest.json` inventory — `world.json` and `world_digest` remain **bit-for-bit identical**, so SAVE-001 (`SaveIdentity::gameplay_compatibility_id`) preserves existing autosaves and manual slots automatically.
  2. **Adding or modifying an `emit_cue` inside `world.json` (changing `asset_id`, `channel`, or `alt_text`) DOES change `world_digest`:** because `WorldData` includes `Effect::EmitCue`, altering cues inside `world.json` produces a new gameplay compatibility lineage under SAVE-001 (preserving old saves untouched as historical incompatible saves rather than silently breaking them).
  3. **Qualification note for Energy Never Dies:** `ENERGY-002` already emits all eight canonical `emit_cue` asset IDs (`monday_tape`..`sunday_tape` + `wednesday_tape_v2`) in `world.json` (`3befebbe...`). Packaging its audio binaries inside `.tbp` v2 therefore preserves 100% save compatibility with the ENERGY-002 text-only build.

### 1.3 Existing `.tbp` v2 Extensibility Audit
- `crates/thinkbrain-package/src/lib.rs:763` explicitly reserved the `"audio"` inventory role in `tbp-v2` (`"reserved future asset role ... is not yet enabled in tbp-v2"`).
- **Verdict: `tbp-v2` extensibility is sufficient; NO format version increment (`tbp-v3`) is required.**
  - Existing text-only `tbp-v2` packages remain 100% valid and byte-for-byte compatible.
  - Existing `manifest.json` top-level keys (`schema_version: 2`, `package_format: "tbp-v2"`, `inventory`, `payload`, etc.) remain unchanged; audio entries appear cleanly inside `inventory[]` with `"role": "audio"` and verified `path`, `size_bytes`, `sha256`, `media_type`.
  - **Key security catch from audit:** `lib.rs:70` includes `b"RIFF"` in `FORBIDDEN_MAGIC_PREFIXES` for `check_text_payload_safety()`. That check must apply **only** to text/JSON roles (`world`, `grammar`, `presentation`). Audio roles undergo a dedicated, strict binary container validator (`audio.rs`) that validates exact container magic (`RIFF..WAVE`, `OggS..vorbis`, `OggS..OpusHead`) while still rejecting executable/image/archive polyglots (`ELF`, `PK`, `dex`, `wasm`, `PNG`, `JPEG`, `MZ`).

---

## 2. Measured Energy Recording Assets & Format Policy

### 2.1 Measured Energy Never Dies Audio Inventory (8 Recordings)

All 8 existing recordings in `sillymotives/Energy-never-dies-but-you-can/assets/audio/` are 16 kHz, 16-bit signed PCM, mono WAV:

| Asset ID | Filename | Duration | Size (bytes) |
|---|---|---:|---:|
| `monday_tape` | `monday_tape.wav` | `16.58 s` | `530,604` |
| `tuesday_tape` | `tuesday_tape.wav` | `18.16 s` | `581,004` |
| `wednesday_tape` | `wednesday_tape.wav` | `8.54 s` | `273,472` |
| `wednesday_tape_v2` | `wednesday_tape_v2.wav` | `9.61 s` | `307,594` |
| `thursday_tape` | `thursday_tape.wav` | `15.11 s` | `483,564` |
| `friday_tape` | `friday_tape.wav` | `15.26 s` | `488,204` |
| `saturday_tape` | `saturday_tape.wav` | `18.32 s` | `586,124` |
| `sunday_tape` | `sunday_tape.wav` | `15.73 s` | `503,564` |
| **Total (8 assets)** | — | **`117.31 s`** | **`3,754,130` (`3.58 MiB`)** |

Combined with `ENERGY-002` text payloads (`world.json` `367,595 B` + `grammar.json` `26,517 B` + `presentation.json` `3,419 B` = `397,531 B`), the complete uncompressed WAV `.tbp` totals **`~4,158 KiB` (`3.97 MiB`)** — leaving only ~36 KiB under the old flat `4 MiB` `MAX_ENVELOPE_BYTES` ceiling. A single additional clip or 44.1 kHz studio voice track would exceed 4 MiB.

### 2.2 Approved Format Policy

| Format | Media Type | Canonical Path | Support | Validation & Host Decoding |
|---|---|---|---|---|
| **WAV PCM** | `audio/wav` | `audio/<asset_id>.wav` | **Required (v1)** | Pure-Rust RIFF/WAVE header parser: PCM (`format == 1`), 8/16/24-bit, `8..=48 kHz`, 1–2 ch, exact `data` chunk length & duration bounds. Native decode on Android `MediaPlayer`, browsers, and desktop. |
| **Ogg Vorbis** | `audio/ogg` | `audio/<asset_id>.ogg` | **Included (v1)** | Pure-Rust `OggS` page framing + `\x01vorbis` identification header & EOS granule duration bounds. Native offline decode in Android `MediaPlayer` & modern browsers (zero new Android deps). |
| **Ogg Opus** | `audio/opus` | `audio/<asset_id>.opus` | **Included (v1)** | Pure-Rust `OggS` page framing + `OpusHead` header (version 1, 1–2 ch, 48 kHz Opus granule clock) & EOS granule duration bounds. Native offline decode in Android API 29+ `MediaPlayer` & browsers. |
| **MP3** | — | — | **Deferred** | Rejected fail-closed (`UnsupportedMediaType`). |
| **External URLs / Executables** | — | — | **Prohibited** | Rejected fail-closed. |

---

## 3. Separate, Justified Media Budgets (No Text Budget Relaxation)

Existing text budgets (`MAX_MANIFEST_BYTES = 64 KiB`, `MAX_GRAMMAR_BYTES = 512 KiB`, `MAX_PRESENTATION_BYTES = 64 KiB`, `world.json` `256 KiB` conservative / `2 MiB` workshop-large) remain **strictly unchanged**.

Dedicated audio budgets added in `thinkbrain-package`:

| Budget Constant | Value | Justification |
|---|---:|---|
| `MAX_AUDIO_ASSETS` | `64` | Covers commercial adventures with rich voice clips, SFX, and ambience while capping inner ZIP entries at `3 + 64 = 67` (`MAX_INNER_ENTRIES = 67`). |
| `MAX_SINGLE_AUDIO_BYTES` | `4 MiB` (`4,194,304 B`) | Allows ~60 s of 16 kHz mono WAV or ~10 min of 48 kbps Ogg Opus/Vorbis per clip; prevents single-asset memory spikes. |
| `MAX_TOTAL_AUDIO_BYTES` | `24 MiB` (`25,165,824 B`) | Separate aggregate audio budget: supports ~12 min of 16 kHz WAV or ~60 min of Ogg Opus/Vorbis voice acting without touching text/JSON limits. |
| `MAX_ENVELOPE_BYTES` | `28 MiB` (`29,360,128 B`) | `4 MiB` core text envelope + `24 MiB` aggregate audio budget. Text-only packages still enforce all individual text limits (`<= 4 MiB`). |
| `MAX_AUDIO_DURATION_SECONDS` | `600` (`10 min`) | Bounds decoded playback & prevents compressed duration bombs (e.g., 10-hour silent Ogg streams). |
| `MIN_AUDIO_SAMPLE_RATE` / `MAX_AUDIO_SAMPLE_RATE` | `8,000` / `48,000 Hz` | Standard telephony-to-broadcast playback range across Android/WASM/desktop. |
| `MAX_AUDIO_CHANNELS` | `2` | Mono or stereo only. |
| `MAX_CONCURRENT_PLAYBACK` (Host) | `2` active (`1` foreground Voice + `1` optional Sfx/Ambience) | Bounded Android `MediaPlayer` instances to protect 3.62 GiB budget devices (Moto G05). |

### Security & Integrity Rules (`thinkbrain-package`)
1. **Path & Asset ID rules:** Audio paths MUST match `audio/<asset_id>.<ext>` where `<asset_id>` matches `^[a-z0-9][a-z0-9_-]{0,63}$` and `<ext>` matches `media_type` (`wav` ↔ `audio/wav`, `ogg` ↔ `audio/ogg`, `opus` ↔ `audio/opus`). Escaping paths (`..`, `\`, leading `/`, nested subdirs) and mismatched extensions fail closed.
2. **Duplicate Asset IDs:** Two inventory entries mapping to the same `<asset_id>` (e.g. `audio/foo.wav` and `audio/foo.ogg`) are rejected fail-closed (`DuplicateAssetId`).
3. **ZIP & Integrity:** Every declared audio entry must exist 1-to-1 inside `payload.zip`, satisfy strict ZIP rules (no compression bombs, exact uncompressed length, exact SHA-256), and pass independent container header inspection before verification succeeds.
4. **On-Demand Access:** `thinkbrain-package` provides `PackageAudioAsset` metadata (`asset_id`, `path`, `media_type`, `size_bytes`, `sha256`, `duration_ms`, `sample_rate`, `channels`) and on-demand raw byte extraction (`extract_audio_asset(&payload_zip, &path)` or indexed access in `LoadedPackage`), so hosts never need to decode or hold all audio PCM in RAM simultaneously.

---

## 4. Cross-Component Integration Plan

### 4.1 Android Reader (`AUDIO-001C`, `sillymotives/thinkbrain-android`)
- **Zero new third-party dependencies, zero Internet permission in Offline flavour:** uses Android's built-in `android.media.MediaPlayer`, `AudioAttributes`, `AudioFocusRequest`, and `ACTION_AUDIO_BECOMING_NOISY` broadcast receiver.
- **Storage & Memory:** On verified `.tbp` import, `LocalWorldLibrary` writes verified audio files directly to app-private `worldsDir/<storageId>/audio/<asset_id>.<ext>` with an `audio_index.json` manifest (automatically cleaned up by existing `deleteRecursively()` on update or removal). `MediaPlayer` streams directly from disk on demand, keeping Moto G05 PSS well below `100 MiB`.
- **JNI Bridge:** `reader/native/src/lib.rs` emits `"media_cues": [{order, asset_id, channel, alt_text}]` on committed `act` / `submit_text` frames ONLY (always `[]` on `open` / `restore` / `openStagedAndRestore` so process death recovery and save loads NEVER trigger unintended playback). `package_bridge.rs` exposes verified audio asset metadata + bulk byte-array transfer to Kotlin during import.
- **Controls & Preferences:** Persistent user preferences (global audio enabled/disabled, voice volume, effects volume), in-Reader playback bar for the latest foreground recording (**Play / Pause / Resume / Stop / Replay**), always-visible transcripts, audio focus handling, headphone disconnect pause (`ACTION_AUDIO_BECOMING_NOISY`), and background pause on `onStop()`.

### 4.2 ThinkBrain Studio (`AUDIO-001D`, `crates/thinkbrain-studio` + `studio/`)
- **WASM Audio Store:** `crates/thinkbrain-studio/src/lib.rs` maintains verified raw audio blobs in a `BTreeMap<String, StoredAudio>` inside WASM memory across `open` → edit → `save`, guaranteeing **byte-for-byte round-trip preservation** of unchanged audio assets without bloating JS JSON strings.
- **Audio Library UI (`studio/audio.js`):** Standalone Audio Library panel/modal supporting local `.wav`/`.ogg`/`.opus` import, `<audio>` blob preview (offline CSP `media-src blob:`), stable `asset_id` generation/renaming, duration/format/size & 24 MiB budget meter, in-place asset replacement preserving references, unused-asset detection, and accidental-deletion protection for referenced assets.
- **Cue Authoring & PR #122 (`STUDIO-006`) Coordination:** Adds a Cue editor on action rules/effects (`asset_id`, `channel`, `alt_text`) and exposes a clean `window.thinkbrainAudioCueHook` helper so `STUDIO-006` (`studio/characters.js`) can attach recordings to character dialogue directly without creating a hard merge dependency.

### 4.3 Energy Never Dies Integration (`AUDIO-001E`, `sillymotives/Energy-never-dies-but-you-can`)
- Updates `rust/package_tbp.py` to bundle all 8 verified WAV recordings from `assets/audio/` (`monday_tape.wav`..`sunday_tape.wav` + `wednesday_tape_v2.wav`) into a single `.tbp` v2 archive (`audio/<asset_id>.wav`), preserving original provenance and 100% save compatibility (`world_digest` unchanged).

---

## 5. Risks & Mitigations
1. **WASM linear memory on large audio packages (Studio):** Holding >24 MiB of binary audio in WASM + JS copies could spike browser tab memory. *Mitigation:* Store raw bytes once in WASM `BTreeMap`, return only lightweight metadata JSON to JS, and fetch a single clip's bytes on demand only when the author clicks Preview.
2. **JNI transfer speed on Moto G05:** Byte-at-a-time JNI loops for 3.75 MiB audio would stall import. *Mitigation:* Use direct `SetByteArrayRegion` bulk copy in `jni_bridge.c` (`readVerifiedAudioAsset`), transferring 3.75 MiB in `< 5 ms`.
3. **Audio-only update vs. save compatibility:** Verified above — `world.json` digest excludes `audio/*` entries, so re-mastering or re-encoding audio preserves SAVE-001 saves cleanly without weakening validation.
