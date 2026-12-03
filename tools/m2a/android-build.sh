#!/usr/bin/env bash
set -euo pipefail

ndk="$(realpath "$1")"
out="$(realpath -m "$2")"
toolbin="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
mkdir -p "$out"
for entry in \
  "aarch64-linux-android:arm64-v8a:aarch64-linux-android" \
  "armv7-linux-androideabi:armeabi-v7a:armv7a-linux-androideabi" \
  "x86_64-linux-android:x86_64:x86_64-linux-android"; do
  IFS=: read -r target abi clang_target <<< "$entry"
  key="CARGO_TARGET_$(echo "$target" | tr '[:lower:]-' '[:upper:]_')_LINKER"
  export "$key=$toolbin/$clang_target"26-clang
  export RUSTFLAGS="-C link-arg=-Wl,-z,max-page-size=16384"
  cargo build --locked --release -p thinkbrain-platform-probe --target "$target"
  mkdir -p "$out/$abi"
  cp "target/$target/release/libthinkbrain_platform_probe.so" "$out/$abi/"
  cp "target/$target/release/thinkbrain-platform-probe" "$out/$abi/"
  "$toolbin/llvm-readelf" -lW "$out/$abi/libthinkbrain_platform_probe.so" > "$out/$abi/elf.txt"
  "$toolbin/llvm-readelf" --dyn-syms --wide "$out/$abi/libthinkbrain_platform_probe.so" > "$out/$abi/symbols.txt"
  grep -q 'tb_m2a_probe_run' "$out/$abi/symbols.txt"
  grep -q 'tb_m2a_probe_byte' "$out/$abi/symbols.txt"
  python3 - "$out/$abi" <<'PY'
import gzip
import json
import pathlib
import sys

directory = pathlib.Path(sys.argv[1])
rows = [
    line.split()
    for line in (directory / "elf.txt").read_text().splitlines()
    if line.strip().startswith("LOAD ")
]
assert rows, "no ELF LOAD segments found"
segments = []
for row in rows:
    offset, virtual, align = int(row[1], 16), int(row[2], 16), int(row[-1], 16)
    assert align >= 16384, f"LOAD segment alignment is {align}, below 16 KiB"
    assert (offset - virtual) % 16384 == 0, "LOAD offset/vaddr mismatch"
    segments.append({"offset": offset, "virtual_address": virtual, "alignment": align})
sizes = {}
for name in ("libthinkbrain_platform_probe.so", "thinkbrain-platform-probe"):
    data = (directory / name).read_bytes()
    sizes[name] = {"raw_bytes": len(data), "gzip_bytes": len(gzip.compress(data, compresslevel=9, mtime=0))}
report = {"abi": directory.name, "load_segments": segments, "files": sizes}
(directory / "evidence.json").write_text(json.dumps(report, indent=2) + "\n")
print(json.dumps(report, indent=2))
PY
done
