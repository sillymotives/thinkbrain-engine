"""Validate actual packaged bytes, both ELF libraries and APK alignment."""
import gzip
import json
import pathlib
import subprocess
import sys
import tempfile
import zipfile

apk_dir, staging, readelf, build_tools = map(pathlib.Path, sys.argv[1:])
abis = {"arm64-v8a", "armeabi-v7a", "x86_64"}
libraries = {"libthinkbrain_platform_probe.so", "libthinkbrain_qualification_jni.so"}
expected_sets = {frozenset([abi]) for abi in abis} | {frozenset(abis)}
seen = set()
reports = []

def run(*args):
    return subprocess.check_output(list(map(str, args)), text=True)

for apk in sorted(apk_dir.glob("*.apk")):
    subprocess.run([str(build_tools / "zipalign"), "-c", "-P", "16", "-v", "4", str(apk)],
                   check=True, stdout=subprocess.DEVNULL)
    subprocess.run([str(build_tools / "apksigner"), "verify", str(apk)], check=True)
    permissions = run(build_tools / "aapt2", "dump", "permissions", apk)
    assert "android.permission.INTERNET" not in permissions
    assert "com.sillymotives.thinkbrain.qualification" in permissions
    with zipfile.ZipFile(apk) as archive, tempfile.TemporaryDirectory() as work:
        assert archive.testzip() is None
        entries = [item for item in archive.infolist() if item.filename.startswith("lib/")
                   and item.filename.endswith(".so")]
        packaged_abis = frozenset(item.filename.split("/")[1] for item in entries)
        assert packaged_abis in expected_sets and packaged_abis not in seen
        seen.add(packaged_abis)
        assert {item.filename for item in entries} == {
            f"lib/{abi}/{lib}" for abi in packaged_abis for lib in libraries
        }
        assert len(entries) == len(packaged_abis) * len(libraries)
        native = []
        for item in entries:
            _, abi, name = item.filename.split("/")
            data = archive.read(item)
            assert item.compress_type == zipfile.ZIP_STORED, "native library not mmap-ready"
            assert data == (staging / abi / name).read_bytes(), "packaging changed native bytes"
            path = pathlib.Path(work) / name
            path.write_bytes(data)
            rows = [line.split() for line in run(readelf, "-lW", path).splitlines()
                    if line.strip().startswith("LOAD ")]
            assert rows
            for row in rows:
                off, virt, align = int(row[1], 16), int(row[2], 16), int(row[-1], 16)
                assert align >= 16384 and (off - virt) % 16384 == 0
            native.append({"path": item.filename, "raw_bytes": len(data),
                           "zip_entry_bytes": item.compress_size,
                           "gzip_bytes": len(gzip.compress(data, compresslevel=9, mtime=0)),
                           "elf_alignment": "16 KiB or greater"})
        size = apk.stat().st_size
        assert size < 100_000_000, "qualification APK exceeds 100 MB ceiling"
        reports.append({"apk": apk.name, "abis": sorted(packaged_abis), "apk_bytes": size,
                        "zipalign_16k": True, "signature_verified": True,
                        "internet_permission": False, "native": native})

assert seen == expected_sets, f"missing ABI variants: {expected_sets - seen}"
result = json.dumps({"apks": reports}, indent=2) + "\n"
(apk_dir / "evidence.json").write_text(result)
print(result)
