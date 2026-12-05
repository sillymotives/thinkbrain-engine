#!/usr/bin/env bash
# Default: strict offline emulator. Explicit physical-arm64 mode permits wireless ADB.
# Does not change device network settings or uninstall apps.
set -euo pipefail
if [[ $# -lt 3 || $# -gt 4 ]]; then
    echo "Usage: $0 APK NATIVE_JSON OUT_DIR [offline-emulator|physical-arm64]" >&2
    exit 2
fi
mode="${4:-offline-emulator}"
case "$mode" in
    offline-emulator|physical-arm64) ;;
    *) echo "Unknown qualification mode: $mode" >&2; exit 2 ;;
esac
apk="$(realpath "$1")"
reference="$(realpath "$2")"
# This qualification-only branch always requires both references. Never pass
# an exp-1 run without comparing it to a native report.
exp1_reference="${EXP1_REFERENCE:-$(dirname "$reference")/exp1-native.json}"
exp1_reference="$(realpath "$exp1_reference")"
test -s "$reference"
test -s "$exp1_reference"
out="$(realpath -m "$3")"
pkg=com.sillymotives.thinkbrain.qualification
mkdir -p "$out"
if [[ "$mode" == offline-emulator ]]; then
    airplane="$(adb shell settings get global airplane_mode_on | tr -d '\r')"
    wifi_status="$(adb shell cmd wifi status | tr -d '\r' | sed -n '1p')"
    printf 'airplane_mode_on=%s\nwifi_status=%s\n' "$airplane" "$wifi_status" |
        tee "$out/radio-preflight.txt"
    if [[ "$airplane" != 1 || "$wifi_status" != "Wifi is disabled" ]]; then
        echo "Enable airplane mode and switch Wi-Fi off on the selected test device." >&2
        exit 1
    fi
else
    # Validate the actual APK ABI rather than trusting a filename or device claim.
    python3 - "$apk" <<'PY'
import sys
import zipfile
with zipfile.ZipFile(sys.argv[1]) as apk:
    abis = {name.split("/")[1] for name in apk.namelist()
            if name.startswith("lib/") and name.endswith(".so")}
assert abis == {"arm64-v8a"}, "physical mode requires the ARM64-only APK"
PY
    test "$(adb shell getprop ro.product.cpu.abilist | tr -d '\r' | cut -d, -f1)" = arm64-v8a
fi
adb shell getprop ro.product.cpu.abilist > "$out/abis.txt"
adb shell getconf PAGE_SIZE > "$out/page-size.txt"
adb install -r "$apk"
adb shell am force-stop "$pkg"
# Raw mode preserves the final result code even when the result bundle has stream text.
adb shell am instrument -w -r -e mode "$mode" "$pkg/.ProbeInstrumentation" | tr -d '\r' | tee "$out/instrumentation.txt"
if ! grep -Fxq 'LANDFALL_PASS' "$out/instrumentation.txt" ||
   ! grep -Fxq 'INSTRUMENTATION_CODE: -1' "$out/instrumentation.txt" ||
   [[ "$(grep -c '^INSTRUMENTATION_CODE:' "$out/instrumentation.txt")" != 1 ]] ||
   grep -q '^LANDFALL_FAIL:' "$out/instrumentation.txt"; then
    echo "Android instrumentation did not report an unambiguous successful completion." >&2
    exit 1
fi
adb exec-out run-as "$pkg" cat files/landfall-report.json > "$out/report.json"
adb exec-out run-as "$pkg" cat files/landfall-evidence.json > "$out/host-evidence.json"
adb exec-out run-as "$pkg" cat files/landfall-exp1-report.json > "$out/exp1-report.json"
python3 - "$reference" "$out" "$apk" "$mode" "$exp1_reference" <<'PY'
import hashlib
import json
import pathlib
import sys
reference = pathlib.Path(sys.argv[1]).read_bytes()
out = pathlib.Path(sys.argv[2])
assert reference.endswith(b"\n"), "unexpected reference framing"
report = (out / "report.json").read_bytes()
assert report == reference[:-1], "Android host report differs from native reference"
evidence = json.loads((out / "host-evidence.json").read_text())
assert evidence["fixture_seed_runs"] == 12 and evidence["report_bytes"] == len(report)
assert evidence["mode"] == sys.argv[4], "instrumentation mode mismatch"
assert evidence["internet_permission"] is False
exp1_reference = pathlib.Path(sys.argv[5]).read_bytes()
exp1 = (out / "exp1-report.json").read_bytes()
assert exp1_reference.endswith(b"\n"), "unexpected exp-1 reference framing"
assert exp1 == exp1_reference[:-1], "Android exp-1 report differs from native"
assert evidence["exp1_report_bytes"] == len(exp1)
parsed_exp1 = json.loads(exp1)
assert parsed_exp1["probe"] == "m3-exp1-overlay"
assert len(parsed_exp1["traces"]) == 2
assert all(len(trace["steps"]) == 20 for trace in parsed_exp1["traces"])
page_size = int((out / "page-size.txt").read_text().strip())
if sys.argv[4] == "offline-emulator":
    assert evidence["airplane_mode"] and evidence["wifi_off"]
    assert evidence["wifi_radio_state"] == 1, "Android WifiManager.WIFI_STATE_DISABLED required"
    assert page_size == 16384, "16 KiB emulator required"
else:
    assert evidence["abis"][0] == "arm64-v8a" and evidence["process_64_bit"]
evidence.update({"identical_native_report": True,
                 "report_sha256": hashlib.sha256(report).hexdigest(),
                 "apk_sha256": hashlib.sha256(pathlib.Path(sys.argv[3]).read_bytes()).hexdigest(),
                 "page_size": page_size,
                 "identical_exp1_native_report": True,
                 "exp1_report_sha256": hashlib.sha256(exp1).hexdigest(),
                 "exp1_reference_sha256": hashlib.sha256(exp1_reference).hexdigest(),
                 "exp1_seed_runs": 2,
                 "exp1_steps_per_run": 20})
(out / "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n")
print(json.dumps(evidence, indent=2))
PY
