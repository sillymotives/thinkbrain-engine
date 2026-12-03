#!/usr/bin/env bash
# CI emulator ONLY. Never run this script on an owner's physical device.
set -euo pipefail
out="$(realpath "$1")"
adb shell cmd connectivity airplane-mode enable
adb shell svc wifi disable
adb shell svc data disable
for attempt in $(seq 1 30); do
    if [[ "$(adb shell settings get global airplane_mode_on | tr -d '\r')" == 1 &&
          "$(adb shell settings get global wifi_on | tr -d '\r')" == 0 ]]; then
        break
    fi
    sleep 1
done
test "$(adb shell getconf PAGE_SIZE | tr -d '\r')" = 16384
shopt -s nullglob
apks=("$out"/apks/*x86_64*.apk)
test "${#apks[@]}" -eq 1
bash tools/m2b/android-device.sh "${apks[0]}" "$out/native.json" "$out/device" offline-emulator
