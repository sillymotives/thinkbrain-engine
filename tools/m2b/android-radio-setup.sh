#!/usr/bin/env bash
# CI disposable emulator ONLY. Do not invoke on a physical device.
set -euo pipefail
out="$1"
phase="$2"
case "$phase" in
    pre-install|post-install) ;;
    *) echo "Invalid radio setup phase" >&2; exit 2 ;;
esac
mkdir -p "$out"
kernel_qemu="$(adb shell getprop ro.kernel.qemu | tr -d '\r')"
boot_qemu="$(adb shell getprop ro.boot.qemu | tr -d '\r')"
if [[ "$kernel_qemu" != 1 && "$boot_qemu" != 1 ]]; then
    echo "Refusing to change network settings on a non-emulator device." >&2
    exit 1
fi
# Keep separate evidence from both sides of the package installation.
diagnostics() {
    adb shell dumpsys wifi > "$out/radio-$phase-wifi.txt" 2>&1 || true
    adb shell dumpsys connectivity > "$out/radio-$phase-connectivity.txt" 2>&1 || true
}
trap diagnostics EXIT
stable=0
for attempt in $(seq 1 60); do
    if [[ "$stable" == 0 ]]; then
        adb shell cmd connectivity airplane-mode enable
        adb shell svc data disable
        adb shell svc wifi disable
    fi
    airplane="$(adb shell settings get global airplane_mode_on | tr -d '\r')"
    persisted="$(adb shell settings get global wifi_on | tr -d '\r')"
    wifi_status="$(adb shell cmd wifi status | tr -d '\r' | sed -n '1p')"
    printf 'phase=%s attempt=%s airplane=%s persisted_wifi_on=%s radio=%s\n' \
        "$phase" "$attempt" "$airplane" "$persisted" "$wifi_status" |
        tee -a "$out/radio-setup.txt"
    # wifi_on is policy, not proof of radio state. Require both shell signals,
    # then the independent app-visible state in ProbeInstrumentation.
    if [[ "$airplane" == 1 && "$persisted" == 0 && "$wifi_status" == "Wifi is disabled" ]]; then
        stable=$((stable + 1))
        if [[ "$stable" -ge 3 ]]; then
            exit 0
        fi
    else
        stable=0
    fi
    sleep 1
done
echo "Emulator radio policy did not settle ($phase); see radio evidence." >&2
exit 1
