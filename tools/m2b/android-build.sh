#!/usr/bin/env bash
set -euo pipefail

ndk="$(realpath "$1")"
out="$(realpath -m "$2")"
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
mkdir -p "$out"
toolbin="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
project="$root/tools/m2b/android"
staging="$project/app/build/qualification-jni"
mkdir -p "$staging"

cargo run --locked --release -p thinkbrain-platform-probe > "$out/native.json"
cargo run --locked --release -p thinkbrain-platform-probe --bin exp1 > "$out/exp1-native.json"
bash tools/m2a/android-build.sh "$ndk" "$out/native"
for entry in \
    "arm64-v8a:aarch64-linux-android" \
    "armeabi-v7a:armv7a-linux-androideabi" \
    "x86_64:x86_64-linux-android"; do
    IFS=: read -r abi target <<< "$entry"
    mkdir -p "$staging/$abi"
    cp "$out/native/$abi/libthinkbrain_platform_probe.so" "$staging/$abi/"
    "$toolbin/${target}26-clang" -std=c11 -O2 -Wall -Wextra -Werror \
        -shared -fPIC -Wl,-z,max-page-size=16384 -Wl,--no-undefined \
        -Wl,-soname,libthinkbrain_qualification_jni.so \
        "$project/qualification_jni.c" -L"$staging/$abi" \
        -lthinkbrain_platform_probe -o "$staging/$abi/libthinkbrain_qualification_jni.so"
    "$toolbin/llvm-readelf" -dW "$staging/$abi/libthinkbrain_qualification_jni.so" |
        grep -F '(NEEDED)' | grep -F '[libthinkbrain_platform_probe.so]'
done

gradle --no-daemon -p "$project" :app:assembleDebug
mkdir -p "$out/apks"
cp "$project/app/build/outputs/apk/debug/"*.apk "$out/apks/"
python3 tools/m2b/check-apks.py "$out/apks" "$staging" "$toolbin/llvm-readelf" \
    "${ANDROID_HOME:?ANDROID_HOME must point to the Android SDK}/build-tools/36.0.0"
git rev-parse HEAD > "$out/build-commit.txt"
(cd "$out" && sha256sum native.json exp1-native.json build-commit.txt apks/*.apk > SHA256SUMS)
