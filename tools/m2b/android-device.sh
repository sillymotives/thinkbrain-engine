#!/usr/bin/env bash
# Run against one deliberately offline emulator or owner-authorized physical device.
# Does not change device network settings or uninstall apps.
set -euo pipefail
apk="$(realpath "$1")"
reference="$(realpath "$2")"
out="$(realpath -m "$3")"
pkg=com.sillymotives.thinkbrain.qualification
mkdir -p "$out"
if [[ "$(adb shell settings get global airplane_mode_on | tr -d '\r')" != 1 ||
      "$(adb shell settings get global wifi_on | tr -d '\r')" != 0 ]]; then
    echo "Enable airplane mode and switch Wi-Fi off on the selected test device." >&2
    exit 1
fi
adb shell getprop ro.product.cpu.abilist > "$out/abis.txt"
adb shell getconf PAGE_SIZE > "$out/page-size.txt"
adb install -r "$apk"
adb shell am force-stop "$pkg"
adb shell am instrument -w "$pkg/.ProbeInstrumentation" | tr -d '\r' | tee "$out/instrumentation.txt"
grep -Fx 'LANDFALL_PASS' "$out/instrumentation.txt"
grep -Fx 'INSTRUMENTATION_CODE: -1' "$out/instrumentation.txt"
adb exec-out run-as "$pkg" cat files/landfall-report.json > "$out/report.json"
adb exec-out run-as "$pkg" cat files/landfall-evidence.json > "$out/host-evidence.json"
python3 - "$reference" "$out" <<'PY'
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
assert evidence["airplane_mode"] and evidence["wifi_off"] and not evidence["internet_permission"]
evidence.update({"identical_native_report": True,
                 "report_sha256": hashlib.sha256(report).hexdigest(),
                 "page_size": int((out / "page-size.txt").read_text().strip())})
(out / "evidence.json").write_text(json.dumps(evidence, indent=2) + "\n")
print(json.dumps(evidence, indent=2))
PY
