#!/usr/bin/env bash
# CI emulator ONLY. Never run this script on an owner's physical device.
set -euo pipefail
out="$(realpath "$1")"
mkdir -p "$out/device"
adb shell cmd connectivity airplane-mode enable
adb shell cmd wifi set-wifi-enabled disabled
adb shell svc data disable
ready=false
stable_samples=0
for attempt in $(seq 1 60); do
    airplane="$(adb shell settings get global airplane_mode_on | tr -d '\r')"
    persisted="$(adb shell settings get global wifi_on | tr -d '\r')"
    wifi_status="$(adb shell cmd wifi status | tr -d '\r' | sed -n '1p')"
    printf 'attempt=%s airplane=%s persisted_wifi_on=%s radio=%s\n' \
        "$attempt" "$airplane" "$persisted" "$wifi_status" |
        tee -a "$out/device/radio-setup.txt"
    if [[ "$airplane" == 1 && "$wifi_status" == "Wifi is disabled" ]]; then
        stable_samples=$((stable_samples + 1))
        if [[ "$stable_samples" -ge 3 ]]; then
            ready=true
            break
        fi
    else
        stable_samples=0
        # Only the disposable CI emulator is modified. Reassert offline mode
        # while asynchronous Android radio policy settles.
        adb shell cmd connectivity airplane-mode enable
        adb shell cmd wifi set-wifi-enabled disabled
        adb shell svc data disable
    fi
    sleep 1
done
if [[ "$ready" != true ]]; then
    echo "Emulator radio state did not settle; see radio-setup.txt" >&2
    exit 1
fi
test "$(adb shell getconf PAGE_SIZE | tr -d '\r')" = 16384
shopt -s nullglob
apks=("$out"/apks/*x86_64*.apk)
test "${#apks[@]}" -eq 1
bash tools/m2b/android-device.sh "${apks[0]}" "$out/native.json" "$out/device" offline-emulator
