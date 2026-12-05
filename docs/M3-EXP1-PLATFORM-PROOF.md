# exp-1 platform proof overlay (test-only proposal, KAI-023)

Branch `verify/exp1-platform-proof`, one overlay commit on top of the green candidate #33
(`4d981f6a948d976a2d8735767586194b2d59cd71abb76109c9c5992b69cc9d2b`). The candidate itself is not edited. Nothing here is a
Reader ABI, schema freeze, runtime change or creator change.

## Gap

`thinkbrain-platform-probe` replays six exp-0 worlds and 64-bit decimal transport on browser WASM and Android arm64. None of
those worlds executes exp-1 effects, so `call`, `first_match`, `emit.select`, the bounded `Expr` arithmetic and the iterative
effect executor have no browser or Android evidence. The existing probe, its report bytes (`tb_m2a_probe_*`), the six
worlds and every existing workflow/script are left byte-for-byte unchanged and remain gates.

## What the overlay adds (additive only)

| Path | Purpose |
|---|---|
| `fixtures/m3_exp1_probe/{gen.py,world.json,events.json,expect.txt}` | One exp-1 world (generated, deterministic) and a 17-event script with an expected `C`ommit / `R`efuse letter per step |
| `crates/thinkbrain-platform-probe/src/exp1.rs` (+ `pub mod exp1;` in `lib.rs`, `src/bin/exp1.rs`) | `run_exp1_report()`, native bin, and uniquely named exports `tb_m3_exp1_probe_run` / `tb_m3_exp1_probe_byte` (same checked-index transport as the existing probe) |
| `tools/m3/exp1-browser-probe.cjs` | Copy of the m2a Chromium runner pointed at the new exports: loopback gzip transfer, then offline run, byte comparison with the native report |
| `tools/m3/android-exp1.patch` | **Not applied.** Opt-in patch to the m2b JNI bridge, `NativeProbe`, `ProbeInstrumentation` and `android-device.sh` |

### What the world exercises
- Named blocks and `call` through a chain at the exact depth limit (chain1..chain7 then a leaf; an eighth link is refused at compile time, asserted in a test); entity argument binding; `first_match` arms and `else`.
- `emit.select` with computed indexes, plus text interpolation.
- Integer edges on i64 bounds: `rem` euclid of i64::MIN by 3 (= 1), `sub` of i64::MAX by (i64::MAX-1) (= 1).
- Three transaction rollbacks after a prior mutation, each for its own cause (checked natively through the author diagnostic): `expr_overflow` (i64::MIN - 1), `expr_rem_divisor` (zero divisor), `select_index_out_of_range` raised inside a called block. Each must be scrubbed ("That action could not be completed."), leave the snapshot byte-identical, and match on the restored continuation.
- `choose_weighted` (RNG) with a call inside an option, at seeds 42 and u64::MAX.
- At every step: uninterrupted session versus a session restored from the previous snapshot must agree on outcome, snapshot and observation; the exp-1 conservative profile id (`afef11d8...6c36`) is asserted in the initial snapshot.

## Evidence obtained here (candidate #33 + overlay)

| Target | Result |
|---|---|
| Native x86_64 | probe crate tests pass (3); report 61,378 bytes |
| wasm32-wasip1 (Node 22) | report byte-identical to native |
| Real Chrome 158 (headless, desktop Linux x86_64), gzip transfer then context set offline, via Playwright 1.51.1 | report byte-identical to native; 187,150 B gzip of 690,088 B wasm; startup 5.8 ms; replay 30.1 ms (indicative, one run) |
| Android arm64 / emulator | **not run** (no NDK, SDK or device here) |

The browser row is the same desktop Chromium path the existing browser-wasm job uses; it is not a mobile browser.

## Android: what is needed, and what is not claimed

`tools/m3/android-exp1.patch` applies cleanly to this branch (`git apply --check`), shares one `read_report` helper in the JNI
bridge between the old and new exports, writes `files/landfall-exp1-report.json`, and makes `android-device.sh` compare it with
a native reference when `EXP1_REFERENCE` is set. **It has not been compiled, installed or run**: C, Kotlin and the shell edit are
unverified beyond a shell syntax check and a successful `javac` of the Java stub. Do not cite it as evidence.

Owner/CI procedure (physical arm64 needs the owner to attach a device):
1. `git apply tools/m3/android-exp1.patch`
2. `cargo run --locked --release -p thinkbrain-platform-probe --bin exp1 > "$out/exp1-native.json"`
3. Build as today with `tools/m2b/android-build.sh <ndk> <out>`; the new exports are in the same cdylib.
4. Run `EXP1_REFERENCE="$out/exp1-native.json" bash tools/m2b/android-device.sh <apk> "$out/native.json" <out-dir> physical-arm64` (or the emulator script with the variable exported).
5. Pass means the existing exp-0 checks still pass **and** the exp-1 report is byte-identical.
Note the APKs/`.so` from this branch differ from #33 (two new exports plus the world bytes), so existing APK hashes will change; do not mix them with #33's evidence.

## Browser reproduction
```
cargo build --release -p thinkbrain-platform-probe --lib --target wasm32-unknown-unknown
cargo run --release -p thinkbrain-platform-probe --bin exp1 > exp1-native.json
npm install --prefix "$TMP/pw" --no-package-lock --no-save playwright@1.51.1
NODE_PATH="$TMP/pw/node_modules" node tools/m3/exp1-browser-probe.cjs \
  target/wasm32-unknown-unknown/release/thinkbrain_platform_probe.wasm exp1-native.json evidence.json
```

## Limits of this proof
Single world, two seeds, 17 steps: it proves cross-platform byte agreement for the listed capabilities, not exhaustive
exp-1 coverage and not Python parity. No new limits, profile, schema or format is introduced. Promotion decisions remain with
the owner and Kai.

## Follow-up qualification branch

On `verify/exp1-android-qualification`, the Android patch above has been applied and the device script strengthened to require both native references, verify exp-1 report framing, byte parity, 20 events per seed, and record hashes. Do not apply the patch again. Added the default-run setting to preserve existing cargo run invocations and added three probe events: exact DecimalI64 2^53+1 rem 6 = 3, MIN rem 6 = 4, and a dynamic 2^32 out-of-range index (refused, not truncated to zero). The original 17-event results above belong only to `af1aa3c1e0004499f03f4d7c7d569fd50b6f604e41429878d9c0ef0bdbd325c8`. This 20-event corpus requires new exact-head results. No Core or creator changes.

CI uses the existing M2a and M2b jobs, retaining original offline and permission gates and old report comparisons. The M2a browser job additionally runs the exp-1 report. M2b's Android artifact contains the original and new reference JSON, exact build commit, SHA256SUMS and debug APKs. The patched device script requires the exp-1 reference beside native.json (or EXP1_REFERENCE explicitly). For physical ARM64, fetch the exact qualification head in a separate worktree, download and verify the matching artifact, attach exactly one authorised device, and run:

```bash
(cd "$artifact" && sha256sum -c SHA256SUMS)
test "$(cat "$artifact/build-commit.txt")" = "$(git rev-parse HEAD)"
bash tools/m2b/android-device.sh "$artifact/apks/app-arm64-v8a-debug.apk" \
    "$artifact/native.json" "$artifact/physical" physical-arm64
```

Do not uninstall or overwrite a differently signed package to work around an install failure without owner approval. No production Reader installation, no network settings changed in physical mode. The final evidence is the generated physical/evidence.json plus both device reports and instrumentation log. This branch is test infrastructure only; the green #33 candidate remains untouched. Do not claim the expanded proof or Android parity until actual execution succeeds.
