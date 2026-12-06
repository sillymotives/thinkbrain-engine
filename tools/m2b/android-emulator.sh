#!/usr/bin/env bash
# CI emulator ONLY. Never run this script on an owner's physical device.
set -euo pipefail
out="$(realpath "$1")"
mkdir -p "$out/device"
bash tools/m2b/android-radio-setup.sh "$out/device" pre-install
test "$(adb shell getconf PAGE_SIZE | tr -d '\r')" = 16384
shopt -s nullglob
apks=("$out"/apks/*x86_64*.apk)
test "${#apks[@]}" -eq 1
THINKBRAIN_CI_OFFLINE_RADIOS=1 bash tools/m2b/android-device.sh "${apks[0]}" "$out/native.json" "$out/device" offline-emulator
