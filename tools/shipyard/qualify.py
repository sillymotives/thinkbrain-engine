#!/usr/bin/env python3
"""Sovereign local qualification runner for ThinkBrain (ANCIENT-DRAGON-001).

Single documented entry point for running ThinkBrain's native, Errata, memory,
WASI, browser (M2a/M2b), and Android (M2a/M2b/emulator/physical) qualification
suites locally on owner-controlled hardware without paid hosted CI.

Reuses existing repository scripts verbatim and fails closed whenever a
required dependency, pinned toolchain, checksum, or qualification assertion is
missing or fails.
"""
from __future__ import annotations

import argparse
import datetime
import gzip
import hashlib
import json
import os
import pathlib
import platform
import re
import shlex
import shutil
import subprocess
import sys
import time
from typing import Any

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
PINNED_RUSTC = "1.100.1"
PINNED_NDK_REVISION = "28.2.13676358"
PINNED_ANDROID_PLATFORM = "platforms;android-36"
PINNED_ANDROID_BUILD_TOOLS = "36.0.0"

MICRO_WORLDS = [
    ("locked_door", "fixtures/scenarios/locked_door.json", "fixtures/scenarios/locked_door_events.json"),
    ("errant_record", "fixtures/scenarios/errant_record.json", "fixtures/scenarios/errant_record_events.json"),
    ("the_witness", "fixtures/scenarios/the_witness.json", "fixtures/scenarios/the_witness_events.json"),
    ("trial_world", "fixtures/authoring_trial/trial_world.json", "fixtures/authoring_trial/trial_events.json"),
    ("merchants_stall", "fixtures/scenarios/merchants_stall.json", "fixtures/scenarios/merchants_stall_events.json"),
    ("the_relay_tape", "fixtures/scenarios/the_relay_tape.json", "fixtures/scenarios/the_relay_tape_events.json"),
]

ANDROID_TARGETS = [
    "aarch64-linux-android",
    "armv7-linux-androideabi",
    "x86_64-linux-android",
]

ALL_SUITES = [
    "native",
    "errata",
    "memory",
    "wasi",
    "browser-m2a",
    "browser-m2b",
    "android-m2a",
    "android-apk",
    "android-emulator",
    "android-physical",
]

PROFILES: dict[str, list[str]] = {
    "m3-local": ["native", "memory", "wasi"],
    "darkstar": ["native", "memory", "wasi", "browser-m2a", "browser-m2b"],
    "sanctuary": [
        "native",
        "memory",
        "wasi",
        "browser-m2a",
        "browser-m2b",
        "android-m2a",
        "android-apk",
        "android-emulator",
    ],
    "pixel10pro": ["android-physical"],
    "all": [
        "native",
        "errata",
        "memory",
        "wasi",
        "browser-m2a",
        "browser-m2b",
        "android-m2a",
        "android-apk",
        "android-emulator",
    ],
}


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def artifact_entry(path: pathlib.Path, base: pathlib.Path) -> dict[str, Any]:
    rel = os.path.relpath(path, base)
    return {
        "path": rel,
        "bytes": path.stat().st_size,
        "sha256": sha256_file(path),
    }


def capture_cmd(cmd: list[str], cwd: pathlib.Path = REPO_ROOT) -> tuple[int, str]:
    try:
        proc = subprocess.run(
            cmd,
            cwd=cwd,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            check=False,
        )
        return proc.returncode, proc.stdout.strip()
    except FileNotFoundError:
        return 127, ""


def git_provenance() -> dict[str, Any]:
    rc_head, head = capture_cmd(["git", "rev-parse", "HEAD"])
    _, branch = capture_cmd(["git", "rev-parse", "--abbrev-ref", "HEAD"])
    _, porcelain = capture_cmd(["git", "status", "--porcelain"])
    dirty_lines = [ln for ln in porcelain.splitlines() if ln.strip()]
    return {
        "head": head if rc_head == 0 else "UNKNOWN",
        "branch": branch or "UNKNOWN",
        "dirty": bool(dirty_lines),
        "dirty_entries": dirty_lines[:50],
        "dirty_count": len(dirty_lines),
    }


def machine_specs(host_label: str = "local-host") -> dict[str, Any]:
    os_pretty = platform.platform()
    os_release = pathlib.Path("/etc/os-release")
    if os_release.exists():
        for line in os_release.read_text(errors="replace").splitlines():
            if line.startswith("PRETTY_NAME="):
                os_pretty = line.split("=", 1)[1].strip().strip('"')
                break
    cpu_model = platform.processor() or "unknown"
    cpuinfo = pathlib.Path("/proc/cpuinfo")
    if cpuinfo.exists():
        for line in cpuinfo.read_text(errors="replace").splitlines():
            if line.startswith("model name"):
                cpu_model = line.split(":", 1)[1].strip()
                break
    mem_total_kib = None
    mem_avail_kib = None
    meminfo = pathlib.Path("/proc/meminfo")
    if meminfo.exists():
        for line in meminfo.read_text(errors="replace").splitlines():
            if line.startswith("MemTotal:"):
                mem_total_kib = int(line.split()[1])
            elif line.startswith("MemAvailable:"):
                mem_avail_kib = int(line.split()[1])
    kvm = pathlib.Path("/dev/kvm")
    kvm_status = "missing"
    if kvm.exists():
        kvm_status = "rw" if os.access(kvm, os.R_OK | os.W_OK) else "present_no_rw"
    return {
        "hostname": host_label,
        "os": os_pretty,
        "kernel": platform.release(),
        "arch": platform.machine(),
        "cpu_model": cpu_model,
        "cpu_count": os.cpu_count(),
        "mem_total_kib": mem_total_kib,
        "mem_available_kib": mem_avail_kib,
        "kvm": kvm_status,
    }


def resolve_chromium_bin(explicit: str | None) -> str | None:
    if explicit:
        return explicit if pathlib.Path(explicit).exists() else None
    env_bin = os.environ.get("CHROME_BIN")
    if env_bin:
        return env_bin if pathlib.Path(env_bin).exists() else None
    for cand in ("/usr/bin/google-chrome", "/usr/bin/chromium", "/usr/bin/chromium-browser"):
        if pathlib.Path(cand).exists():
            return cand
    for name in ("google-chrome", "chromium", "chromium-browser"):
        found = shutil.which(name)
        if found:
            return found
    return None


def resolve_firefox_bin(explicit: str | None) -> str | None:
    if explicit:
        return explicit if pathlib.Path(explicit).exists() else None
    env_bin = os.environ.get("FIREFOX_BIN")
    if env_bin:
        return env_bin if pathlib.Path(env_bin).exists() else None
    return shutil.which("firefox")


def resolve_wasmtime(explicit: str | None) -> str | None:
    cand = explicit or os.environ.get("WASMTIME") or shutil.which("wasmtime")
    if cand and os.access(cand, os.X_OK):
        return cand
    return None


def resolve_ndk(explicit: str | None) -> tuple[pathlib.Path | None, str | None]:
    raw = explicit or os.environ.get("ANDROID_NDK_HOME") or os.environ.get("ANDROID_NDK_ROOT")
    if not raw:
        return None, None
    p = pathlib.Path(raw)
    props = p / "source.properties"
    if not props.is_file():
        return p, None
    rev = None
    for line in props.read_text(errors="replace").splitlines():
        m = re.match(r"^Pkg\.Revision\s*=\s*(.+)$", line.strip())
        if m:
            rev = m.group(1).strip()
            break
    return p, rev


def installed_rust_targets() -> list[str]:
    rc, out = capture_cmd(["rustup", "target", "list", "--installed"])
    if rc != 0:
        return []
    return [line.strip() for line in out.splitlines() if line.strip()]


def collect_toolchains(args: argparse.Namespace) -> dict[str, Any]:
    def ver(cmd: list[str], use_stderr: bool = False) -> str | None:
        try:
            proc = subprocess.run(
                cmd,
                cwd=REPO_ROOT,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                check=False,
            )
        except FileNotFoundError:
            return None
        if proc.returncode != 0:
            return None
        stream = proc.stderr if use_stderr and proc.stderr.strip() else (proc.stdout or proc.stderr)
        lines = [ln.strip() for ln in stream.splitlines() if ln.strip()]
        return lines[0] if lines else None

    wasmtime = resolve_wasmtime(args.wasmtime)
    chrome = resolve_chromium_bin(args.chrome_bin)
    firefox = resolve_firefox_bin(args.firefox_bin)
    ndk_path, ndk_rev = resolve_ndk(args.ndk)
    android_home = args.android_home or os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT")
    return {
        "rustc": ver(["rustc", "--version"]),
        "cargo": ver(["cargo", "--version"]),
        "rust_targets": installed_rust_targets(),
        "python3": ver(["python3", "--version"]),
        "wasmtime_path": wasmtime,
        "wasmtime": ver([wasmtime, "--version"]) if wasmtime else None,
        "node": ver(["node", "--version"]),
        "npm": ver(["npm", "--version"]),
        "chromium_path": chrome,
        "chromium": ver([chrome, "--version"]) if chrome else None,
        "firefox_path": firefox,
        "firefox": ver([firefox, "--version"]) if firefox else None,
        "java": ver(["java", "-version"], use_stderr=True),
        "gradle": ver(["gradle", "--version"]),
        "adb": ver(["adb", "version"]),
        "android_home": android_home,
        "android_ndk": str(ndk_path) if ndk_path else None,
        "android_ndk_revision": ndk_rev,
    }


def check_playwright(node_path: str | None) -> bool:
    if not shutil.which("node"):
        return False
    env = os.environ.copy()
    if node_path:
        env["NODE_PATH"] = node_path
    proc = subprocess.run(
        ["node", "-e", "require('playwright')"],
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=False,
    )
    return proc.returncode == 0


def check_suite_deps(
    suite: str,
    args: argparse.Namespace,
    tc: dict[str, Any],
    out_dir: pathlib.Path,
) -> list[str]:
    missing: list[str] = []
    targets = set(tc["rust_targets"])

    if suite in ("native", "errata", "memory", "wasi", "browser-m2a", "browser-m2b", "android-m2a", "android-apk"):
        if not tc["rustc"]:
            missing.append("rustc")
        elif PINNED_RUSTC not in tc["rustc"]:
            missing.append(f"pinned rustc {PINNED_RUSTC} (found: {tc['rustc']})")
        if not tc["cargo"]:
            missing.append("cargo")

    if suite == "errata":
        oracle = args.oracle or os.environ.get("ORACLE")
        if not oracle or not pathlib.Path(oracle).is_dir():
            missing.append("--oracle / ORACLE pointing at frozen think-brain-engine@2a358130 checkout")

    if suite == "wasi":
        if "wasm32-wasip1" not in targets:
            missing.append("rustup target wasm32-wasip1")
        if not tc["wasmtime_path"]:
            missing.append("wasmtime (--wasmtime or WASMTIME or PATH)")

    if suite in ("browser-m2a", "browser-m2b"):
        if "wasm32-unknown-unknown" not in targets:
            missing.append("rustup target wasm32-unknown-unknown")
        if not tc["node"]:
            missing.append("node")
        node_path = args.playwright_node_path or os.environ.get("NODE_PATH")
        if tc["node"] and not check_playwright(node_path):
            missing.append("playwright npm package (set NODE_PATH or --playwright-node-path)")
        if args.browser_engine == "chromium" and not tc["chromium_path"]:
            missing.append("Chromium/Chrome binary (--chrome-bin or CHROME_BIN)")
        if args.browser_engine == "firefox" and not tc["firefox_path"] and not args.playwright_bundled_firefox:
            missing.append("Firefox binary (--firefox-bin or FIREFOX_BIN or --playwright-bundled-firefox)")

    if suite in ("android-m2a", "android-apk"):
        for t in ANDROID_TARGETS:
            if t not in targets:
                missing.append(f"rustup target {t}")
        if not tc["android_ndk"]:
            missing.append("Android NDK r28c (--ndk or ANDROID_NDK_HOME)")
        elif tc["android_ndk_revision"] != PINNED_NDK_REVISION:
            missing.append(
                f"pinned Android NDK r28c Pkg.Revision={PINNED_NDK_REVISION} "
                f"(found: {tc['android_ndk_revision']})"
            )

    if suite == "android-apk":
        if not tc["java"]:
            missing.append("java (Temurin/OpenJDK 21)")
        if not tc["gradle"]:
            missing.append("gradle (8.13)")
        ah = tc["android_home"]
        if not ah or not pathlib.Path(ah).is_dir():
            missing.append("ANDROID_HOME (--android-home or env)")
        else:
            bt = pathlib.Path(ah) / "build-tools" / PINNED_ANDROID_BUILD_TOOLS
            plat = pathlib.Path(ah) / "platforms" / "android-36"
            if not bt.is_dir():
                missing.append(f"Android SDK build-tools;{PINNED_ANDROID_BUILD_TOOLS} in {ah}")
            if not plat.is_dir():
                missing.append(f"Android SDK {PINNED_ANDROID_PLATFORM} in {ah}")

    if suite in ("android-emulator", "android-physical"):
        if not tc["adb"]:
            missing.append("adb (Android platform-tools)")
        art_dir = (
            pathlib.Path(args.android_artifacts)
            if args.android_artifacts
            else out_dir / "artifacts" / "android-apk"
        )
        # During --check-only, if android-apk is scheduled earlier in the same run, don't flag its future output.
        apk_planned = "android-apk" in getattr(args, "_selected_suites", [])
        if not (args.check_only and apk_planned and not args.android_artifacts):
            if not (art_dir / "SHA256SUMS").is_file():
                missing.append(f"verified android-apk artifacts ({art_dir / 'SHA256SUMS'})")
        if suite == "android-emulator":
            rc_dev, dev_out = capture_cmd(["adb", "devices"])
            online = [
                ln for ln in dev_out.splitlines()[1:]
                if ln.strip() and ln.split()[-1] == "device"
            ] if rc_dev == 0 else []
            if not online:
                missing.append("running Android 16 KiB emulator visible to `adb devices`")
        if suite == "android-physical":
            rc_dev, dev_out = capture_cmd(["adb", "devices"])
            online = [
                ln for ln in dev_out.splitlines()[1:]
                if ln.strip() and ln.split()[-1] == "device"
            ] if rc_dev == 0 else []
            if not online:
                missing.append("connected physical ARM64 Android device visible to `adb devices`")

    return missing


def run_step(
    cmd: list[str],
    log_fh: Any,
    env: dict[str, str] | None = None,
    cwd: pathlib.Path = REPO_ROOT,
) -> int:
    log_fh.write(f"\n$ {' '.join(cmd)}\n")
    log_fh.flush()
    proc = subprocess.run(
        cmd,
        cwd=cwd,
        env=env,
        stdout=log_fh,
        stderr=subprocess.STDOUT,
        check=False,
    )
    log_fh.write(f"[exit={proc.returncode}]\n")
    log_fh.flush()
    return proc.returncode


def execute_suite(
    suite: str,
    args: argparse.Namespace,
    tc: dict[str, Any],
    out_dir: pathlib.Path,
    log_path: pathlib.Path,
) -> tuple[int, list[dict[str, Any]], dict[str, Any]]:
    art_dir = out_dir / "artifacts" / suite
    art_dir.mkdir(parents=True, exist_ok=True)
    artifacts: list[dict[str, Any]] = []
    details: dict[str, Any] = {}

    with log_path.open("w", encoding="utf-8") as log_fh:
        if suite == "native":
            steps = [
                ["cargo", "fmt", "--all", "--", "--check"],
                ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
                ["cargo", "test", "--workspace", "--locked"],
            ]
            for _, world, _ in MICRO_WORLDS:
                steps.append(["cargo", "run", "--locked", "-p", "thinkbrain-cli", "--", "validate", world, "--json"])
            for _, world, events in MICRO_WORLDS:
                steps.append([
                    "cargo", "run", "--locked", "-p", "thinkbrain-cli", "--",
                    "run", world, "--events", events, "--seed", "42", "--json",
                ])
            steps.append(["cargo", "build", "--release", "--locked", "-p", "thinkbrain-cli"])
            for cmd in steps:
                rc = run_step(cmd, log_fh)
                if rc != 0:
                    return rc, artifacts, details
            bin_path = REPO_ROOT / "target/release/thinkbrain"
            raw_bytes = bin_path.read_bytes()
            gz_bytes = gzip.compress(raw_bytes, compresslevel=9, mtime=0)
            size_report = {
                "binary": "target/release/thinkbrain",
                "raw_bytes": len(raw_bytes),
                "gzip9_bytes": len(gz_bytes),
                "sha256": hashlib.sha256(raw_bytes).hexdigest(),
            }
            rep_path = art_dir / "release-binary.json"
            rep_path.write_text(json.dumps(size_report, indent=2) + "\n")
            artifacts.append(artifact_entry(rep_path, out_dir))
            details["release_binary"] = size_report
            return 0, artifacts, details

        if suite == "errata":
            oracle = args.oracle or os.environ.get("ORACLE", "")
            env = os.environ.copy()
            env["ORACLE"] = oracle
            for cmd in [
                ["python3", "-I", "tools/errata/test_residuals.py"],
                ["bash", "tools/errata/verify_author_example.sh"],
            ]:
                rc = run_step(cmd, log_fh, env=env)
                if rc != 0:
                    return rc, artifacts, details
            for name, cmd in [
                ("errata_list_actions.json", ["cargo", "run", "--locked", "-p", "thinkbrain-cli", "--", "compile", "fixtures/errata/author.json", "--list-actions", "--json"]),
                ("errata_compile_report.json", ["cargo", "run", "--locked", "-p", "thinkbrain-cli", "--", "compile", "fixtures/errata/author.json", "--report", "--json"]),
                ("errata_check_text.json", ["cargo", "run", "--locked", "-p", "thinkbrain-cli", "--", "check-text", "fixtures/errata/author.json", "--aliases", "fixtures/errata/grammar.json", "--json"]),
            ]:
                proc = subprocess.run(cmd, cwd=REPO_ROOT, stdout=subprocess.PIPE, stderr=log_fh, text=True, check=False)
                if proc.returncode != 0:
                    return proc.returncode, artifacts, details
                p = art_dir / name
                p.write_text(proc.stdout)
                artifacts.append(artifact_entry(p, out_dir))
            return 0, artifacts, details

        if suite == "memory":
            rc = run_step(["cargo", "build", "--release", "--locked", "-p", "thinkbrain-cli", "--example", "m11_heap"], log_fh)
            if rc != 0:
                return rc, artifacts, details
            nat_tsv = art_dir / "m11_native.tsv"
            m11_args = ["--all"] if args.memory_all else []
            proc = subprocess.run(
                [str(REPO_ROOT / "target/release/examples/m11_heap")] + m11_args,
                cwd=REPO_ROOT,
                stdout=subprocess.PIPE,
                stderr=log_fh,
                text=True,
                check=False,
            )
            if proc.returncode != 0:
                return proc.returncode, artifacts, details
            nat_tsv.write_text(proc.stdout)
            artifacts.append(artifact_entry(nat_tsv, out_dir))
            # Verify zero retained heap leak across 10 repeated Errata sessions.
            rep_rows = [ln.split("\t") for ln in proc.stdout.splitlines() if "repeated_10_sessions" in ln]
            if not rep_rows or int(rep_rows[0][5]) != 0:
                log_fh.write("ERROR: repeated_10_sessions retained_B != 0\n")
                return 1, artifacts, details
            details["native_repeated_10_retained_B"] = int(rep_rows[0][5])
            if tc["wasmtime_path"] and "wasm32-wasip1" in set(tc["rust_targets"]):
                rc = run_step(
                    ["cargo", "build", "--release", "--locked", "--target", "wasm32-wasip1", "-p", "thinkbrain-cli", "--example", "m11_heap"],
                    log_fh,
                )
                if rc != 0:
                    return rc, artifacts, details
                wasi_tsv = art_dir / "m11_wasi.tsv"
                proc_w = subprocess.run(
                    [tc["wasmtime_path"], "--dir=.", str(REPO_ROOT / "target/wasm32-wasip1/release/examples/m11_heap.wasm")] + m11_args,
                    cwd=REPO_ROOT,
                    stdout=subprocess.PIPE,
                    stderr=log_fh,
                    text=True,
                    check=False,
                )
                if proc_w.returncode != 0:
                    return proc_w.returncode, artifacts, details
                wasi_tsv.write_text(proc_w.stdout)
                artifacts.append(artifact_entry(wasi_tsv, out_dir))
                details["wasi_memory_measured"] = True
            else:
                details["wasi_memory_measured"] = False
            return 0, artifacts, details

        if suite == "wasi":
            env = os.environ.copy()
            env["WASMTIME"] = tc["wasmtime_path"]
            rc = run_step(["bash", "tools/wasi/verify-wasi.sh"], log_fh, env=env)
            if rc != 0:
                return rc, artifacts, details
            wasm_bin = REPO_ROOT / "target/wasm32-wasip1/release/thinkbrain.wasm"
            if wasm_bin.is_file():
                meta = {
                    "binary": "target/wasm32-wasip1/release/thinkbrain.wasm",
                    "raw_bytes": wasm_bin.stat().st_size,
                    "sha256": sha256_file(wasm_bin),
                }
                p = art_dir / "wasi-binary.json"
                p.write_text(json.dumps(meta, indent=2) + "\n")
                artifacts.append(artifact_entry(p, out_dir))
                details["wasi_binary"] = meta
            oracle = args.oracle or os.environ.get("ORACLE")
            if oracle and pathlib.Path(oracle).is_dir():
                wrap = art_dir / "wasi-wrap.sh"
                wrap.write_text(
                    "#!/usr/bin/env bash\n"
                    f"exec {shlex.quote(tc['wasmtime_path'])} --dir=. "
                    f"--dir={shlex.quote(f'{REPO_ROOT}::{REPO_ROOT}')} "
                    f"{shlex.quote(str(REPO_ROOT / 'target/wasm32-wasip1/release/thinkbrain.wasm'))} \"$@\"\n"
                )
                wrap.chmod(0o755)
                rc = run_step(
                    [
                        "python3", "-I", "tools/errata/wasi_parity.py",
                        oracle, str(REPO_ROOT / "target/release/thinkbrain"), str(wrap), "40",
                    ],
                    log_fh,
                )
                wrap.unlink(missing_ok=True)
                if rc != 0:
                    return rc, artifacts, details
                details["errata_wasi_parity"] = "verified (40 sessions + T5 suites)"
            return 0, artifacts, details

        if suite in ("browser-m2a", "browser-m2b"):
            native_json = art_dir / "native.json"
            probe_wasm = art_dir / "probe.wasm"
            evidence_json = art_dir / "evidence.json"
            proc_ref = subprocess.run(
                ["cargo", "run", "--locked", "--release", "-p", "thinkbrain-platform-probe"],
                cwd=REPO_ROOT,
                stdout=subprocess.PIPE,
                stderr=log_fh,
                check=False,
            )
            if proc_ref.returncode != 0:
                return proc_ref.returncode, artifacts, details
            native_json.write_bytes(proc_ref.stdout)
            rc = run_step(
                ["cargo", "build", "--locked", "--release", "-p", "thinkbrain-platform-probe", "--lib", "--target", "wasm32-unknown-unknown"],
                log_fh,
            )
            if rc != 0:
                return rc, artifacts, details
            shutil.copy2(
                REPO_ROOT / "target/wasm32-unknown-unknown/release/thinkbrain_platform_probe.wasm",
                probe_wasm,
            )
            env = os.environ.copy()
            env["BROWSER_ENGINE"] = args.browser_engine
            if args.playwright_node_path:
                env["NODE_PATH"] = args.playwright_node_path
            if tc["chromium_path"]:
                env["CHROME_BIN"] = tc["chromium_path"]
            if tc["firefox_path"] and not args.playwright_bundled_firefox:
                env["FIREFOX_BIN"] = tc["firefox_path"]
            script = "tools/m2a/browser-probe.cjs" if suite == "browser-m2a" else "tools/m2b/browser-persistent.cjs"
            rc = run_step(["node", script, str(probe_wasm), str(native_json), str(evidence_json)], log_fh, env=env)
            if rc != 0:
                return rc, artifacts, details
            for p in (native_json, probe_wasm, evidence_json):
                artifacts.append(artifact_entry(p, out_dir))
            details["browser_engine"] = args.browser_engine
            return 0, artifacts, details

        if suite == "android-m2a":
            native_json = art_dir / "native.json"
            proc_ref = subprocess.run(
                ["cargo", "run", "--locked", "--release", "-p", "thinkbrain-platform-probe"],
                cwd=REPO_ROOT,
                stdout=subprocess.PIPE,
                stderr=log_fh,
                check=False,
            )
            if proc_ref.returncode != 0:
                return proc_ref.returncode, artifacts, details
            native_json.write_bytes(proc_ref.stdout)
            rc = run_step(["bash", "tools/m2a/android-build.sh", tc["android_ndk"], str(art_dir)], log_fh)
            if rc != 0:
                return rc, artifacts, details
            artifacts.append(artifact_entry(native_json, out_dir))
            for ev in sorted(art_dir.glob("*/evidence.json")):
                artifacts.append(artifact_entry(ev, out_dir))
            return 0, artifacts, details

        if suite == "android-apk":
            env = os.environ.copy()
            env["ANDROID_HOME"] = tc["android_home"]
            rc = run_step(["bash", "tools/m2b/android-build.sh", tc["android_ndk"], str(art_dir)], log_fh, env=env)
            if rc != 0:
                return rc, artifacts, details
            for p in [art_dir / "SHA256SUMS", art_dir / "native.json", art_dir / "apks/evidence.json"]:
                if p.is_file():
                    artifacts.append(artifact_entry(p, out_dir))
            for apk in sorted((art_dir / "apks").glob("*.apk")):
                artifacts.append(artifact_entry(apk, out_dir))
            return 0, artifacts, details

        if suite == "android-emulator":
            src_dir = (
                pathlib.Path(args.android_artifacts)
                if args.android_artifacts
                else out_dir / "artifacts" / "android-apk"
            )
            rc = run_step(["sha256sum", "-c", "SHA256SUMS"], log_fh, cwd=src_dir)
            if rc != 0:
                return rc, artifacts, details
            rc = run_step(["bash", "tools/m2b/android-emulator.sh", str(src_dir)], log_fh)
            if rc != 0:
                return rc, artifacts, details
            dev_ev = src_dir / "device" / "evidence.json"
            if dev_ev.is_file():
                dst = art_dir / "evidence.json"
                shutil.copy2(dev_ev, dst)
                artifacts.append(artifact_entry(dst, out_dir))
            return 0, artifacts, details

        if suite == "android-physical":
            src_dir = (
                pathlib.Path(args.android_artifacts)
                if args.android_artifacts
                else out_dir / "artifacts" / "android-apk"
            )
            rc = run_step(["sha256sum", "-c", "SHA256SUMS"], log_fh, cwd=src_dir)
            if rc != 0:
                return rc, artifacts, details
            arm64_apks = sorted((src_dir / "apks").glob("*arm64-v8a*.apk"))
            if len(arm64_apks) != 1:
                log_fh.write(f"ERROR: expected 1 arm64-v8a APK in {src_dir / 'apks'}, found {len(arm64_apks)}\n")
                return 2, artifacts, details
            rc = run_step(
                [
                    "bash", "tools/m2b/android-device.sh",
                    str(arm64_apks[0]), str(src_dir / "native.json"), str(art_dir), "physical-arm64",
                ],
                log_fh,
            )
            if rc != 0:
                return rc, artifacts, details
            ev = art_dir / "evidence.json"
            if ev.is_file():
                artifacts.append(artifact_entry(ev, out_dir))
            return 0, artifacts, details

    return 2, artifacts, details


def suite_options(suite: str, args: argparse.Namespace) -> dict[str, Any]:
    if suite in ("browser-m2a", "browser-m2b"):
        return {
            "browser_engine": args.browser_engine,
            "playwright_bundled_firefox": bool(args.playwright_bundled_firefox),
        }
    if suite == "memory":
        return {"memory_all": bool(args.memory_all)}
    if suite in ("errata", "wasi"):
        oracle = args.oracle or os.environ.get("ORACLE")
        return {"oracle": str(pathlib.Path(oracle).resolve()) if oracle else None}
    if suite in ("android-emulator", "android-physical"):
        return {
            "android_artifacts": str(pathlib.Path(args.android_artifacts).resolve())
            if args.android_artifacts
            else None,
        }
    return {}


def can_resume_suite(
    suite_file: pathlib.Path,
    out_dir: pathlib.Path,
    git: dict[str, Any],
    expected_options: dict[str, Any],
) -> dict[str, Any] | None:
    if not suite_file.is_file():
        return None
    try:
        prev = json.loads(suite_file.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return None
    if prev.get("status") != "pass":
        return None
    if prev.get("git_head") != git["head"] or prev.get("git_dirty") != git["dirty"]:
        return None
    if prev.get("suite_options") != expected_options:
        return None
    if prev.get("log") and not (out_dir / prev["log"]).is_file():
        return None
    for art in prev.get("artifacts", []):
        p = out_dir / art["path"]
        if not p.is_file() or sha256_file(p) != art["sha256"]:
            return None
    return prev


def write_summary_txt(manifest: dict[str, Any], path: pathlib.Path) -> None:
    g = manifest["git"]
    m = manifest["machine"]
    tc = manifest["toolchains"]
    lines = [
        "=== ThinkBrain Sovereign Shipyard Qualification Summary ===",
        f"Timestamp UTC : {manifest['timestamp_utc']}",
        f"Overall Verdict: {manifest['overall_verdict']}",
        f"Commit        : {g['head']} (branch={g['branch']}, dirty={g['dirty']})",
        f"Host          : {m['hostname']} | {m['os']} | kernel {m['kernel']} | {m['arch']}",
        f"CPU / RAM/KVM : {m['cpu_model']} ({m['cpu_count']} CPUs) | RAM={m['mem_total_kib']} KiB | KVM={m['kvm']}",
        f"Rust          : {tc['rustc']} | targets={','.join(tc['rust_targets'])}",
        f"WASI / Node   : wasmtime={tc['wasmtime']} | node={tc['node']}",
        f"Browsers      : selected={manifest['browser_engine']} | chromium={tc['chromium']} | firefox={tc['firefox']}",
        f"Android       : ndk={tc['android_ndk_revision']} | home={tc['android_home']} | adb={tc['adb']}",
        "",
        "Suites:",
    ]
    for s in manifest["suites"]:
        extra = ""
        if s.get("missing_dependencies"):
            extra = " | missing: " + "; ".join(s["missing_dependencies"])
        lines.append(
            f"  - {s['suite']:<18} status={s['status']:<26} rc={s['exit_code']} "
            f"duration={s['duration_s']:.2f}s{extra}"
        )
        for art in s.get("artifacts", []):
            lines.append(f"      artifact: {art['path']} ({art['bytes']} B, sha256={art['sha256']})")
    if g["dirty"]:
        lines.append("")
        lines.append(f"WARNING: working tree was dirty ({g['dirty_count']} entries); not a clean release gate.")
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def parse_args(argv: list[str]) -> argparse.Namespace:
    ap = argparse.ArgumentParser(
        description="Sovereign local qualification runner for ThinkBrain (ANCIENT-DRAGON-001)."
    )
    ap.add_argument("--profile", choices=sorted(PROFILES.keys()), help="Named hardware/qualification profile")
    ap.add_argument("--suites", help=f"Comma-separated suite list from: {','.join(ALL_SUITES)}")
    ap.add_argument("--out", required=True, help="Output directory for manifest.json, SUMMARY.txt, logs, and artifacts")
    ap.add_argument("--resume", action="store_true", help="Skip suites already passed on this exact commit with verified artifact hashes")
    ap.add_argument("--check-only", action="store_true", help="Audit host specs and suite dependencies without executing builds/tests")
    ap.add_argument("--require-clean", action="store_true", help="Fail closed (rc=1) if the git working tree is dirty")
    ap.add_argument("--oracle", help="Path to frozen think-brain-engine@2a358130 checkout (or set ORACLE)")
    ap.add_argument("--wasmtime", help="Path to pinned wasmtime binary (or set WASMTIME)")
    ap.add_argument(
        "--browser-engine",
        choices=["chromium", "firefox"],
        default=None,
        help="Browser engine for M2a/M2b (default: firefox for --profile darkstar, chromium otherwise)",
    )
    ap.add_argument("--chrome-bin", help="Path to Chrome/Chromium binary (or set CHROME_BIN)")
    ap.add_argument("--firefox-bin", help="Path to Firefox binary (or set FIREFOX_BIN)")
    ap.add_argument("--playwright-node-path", help="NODE_PATH containing playwright@1.51.1")
    ap.add_argument("--playwright-bundled-firefox", action="store_true", help="Use Playwright's bundled Firefox instead of system FIREFOX_BIN")
    ap.add_argument("--ndk", help="Path to pinned Android NDK r28c (or set ANDROID_NDK_HOME)")
    ap.add_argument("--android-home", help="Path to Android SDK (or set ANDROID_HOME)")
    ap.add_argument("--android-artifacts", help="Reuse verified android-apk output directory (must contain SHA256SUMS)")
    ap.add_argument(
        "--host-label",
        default="local-host",
        help="Public-safe host label recorded in manifest.json/SUMMARY.txt (default: local-host; avoids leaking private machine hostnames)",
    )
    ap.add_argument("--memory-all", action="store_true", help="Pass --all to m11_heap (includes workshop_experimental synthetic families)")
    args = ap.parse_args(argv)
    if not args.profile and not args.suites:
        ap.error("specify --profile <name> or --suites <comma-list>")
    if args.browser_engine is None:
        args.browser_engine = "firefox" if args.profile == "darkstar" else "chromium"
    return args


def main(argv: list[str] | None = None) -> int:
    args = parse_args(sys.argv[1:] if argv is None else argv)
    selected: list[str] = []
    if args.profile:
        selected.extend(PROFILES[args.profile])
    if args.suites:
        for item in args.suites.split(","):
            s = item.strip()
            if s not in ALL_SUITES:
                print(f"error: unknown suite {s!r}; expected one of {', '.join(ALL_SUITES)}", file=sys.stderr)
                return 2
            if s not in selected:
                selected.append(s)
    args._selected_suites = selected

    out_dir = pathlib.Path(args.out).resolve()
    (out_dir / "suites").mkdir(parents=True, exist_ok=True)
    (out_dir / "logs").mkdir(parents=True, exist_ok=True)

    git = git_provenance()
    if args.require_clean and git["dirty"]:
        print(f"error: working tree is dirty ({git['dirty_count']} entries) and --require-clean was set", file=sys.stderr)
        return 1

    machine = machine_specs(args.host_label)
    tc = collect_toolchains(args)
    suite_results: list[dict[str, Any]] = []
    any_failed = False
    any_missing = False

    for suite in selected:
        suite_file = out_dir / "suites" / f"{suite}.json"
        log_path = out_dir / "logs" / f"{suite}.log"

        cur_opts = suite_options(suite, args)

        if args.check_only:
            missing = check_suite_deps(suite, args, tc, out_dir)
            if missing:
                any_missing = True
                status = "blocked_missing_dependency"
                rc = 2
            else:
                status = "ready"
                rc = 0
            rec = {
                "suite": suite,
                "status": status,
                "exit_code": rc,
                "duration_s": 0.0,
                "git_head": git["head"],
                "git_dirty": git["dirty"],
                "suite_options": cur_opts,
                "missing_dependencies": missing,
                "artifacts": [],
                "details": {},
            }
            suite_results.append(rec)
            continue

        if args.resume:
            resumed = can_resume_suite(suite_file, out_dir, git, cur_opts)
            if resumed is not None:
                resumed_copy = dict(resumed)
                resumed_copy["status"] = "skipped_resumed"
                suite_results.append(resumed_copy)
                print(f"[RESUME] {suite}: verified cached pass ({len(resumed.get('artifacts', []))} artifacts)", flush=True)
                continue

        missing = check_suite_deps(suite, args, tc, out_dir)
        if missing:
            any_missing = True
            rec = {
                "suite": suite,
                "status": "blocked_missing_dependency",
                "exit_code": 2,
                "duration_s": 0.0,
                "git_head": git["head"],
                "git_dirty": git["dirty"],
                "suite_options": cur_opts,
                "missing_dependencies": missing,
                "artifacts": [],
                "details": {},
            }
            suite_file.write_text(json.dumps(rec, indent=2) + "\n")
            suite_results.append(rec)
            print(f"[BLOCKED] {suite}: missing {'; '.join(missing)}", file=sys.stderr, flush=True)
            continue

        print(f"[RUN] {suite} ...", flush=True)
        t0 = time.monotonic()
        rc, artifacts, details = execute_suite(suite, args, tc, out_dir, log_path)
        dur = time.monotonic() - t0
        status = "pass" if rc == 0 else "fail"
        if rc != 0:
            any_failed = True
        rec = {
            "suite": suite,
            "status": status,
            "exit_code": rc,
            "duration_s": round(dur, 3),
            "git_head": git["head"],
            "git_dirty": git["dirty"],
            "suite_options": cur_opts,
            "missing_dependencies": [],
            "log": os.path.relpath(log_path, out_dir),
            "artifacts": artifacts,
            "details": details,
        }
        suite_file.write_text(json.dumps(rec, indent=2) + "\n")
        suite_results.append(rec)
        print(f"[{status.upper()}] {suite} (rc={rc}, {dur:.2f}s)", flush=True)

    if any_failed:
        verdict = "FAIL"
        exit_code = 1
    elif any_missing:
        verdict = "INCOMPLETE_MISSING_DEPENDENCY"
        exit_code = 2
    else:
        verdict = "READY" if args.check_only else "PASS"
        exit_code = 0

    manifest = {
        "schema_version": "thinkbrain-shipyard-evidence-1",
        "timestamp_utc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "mode": "check_only" if args.check_only else "execute",
        "profile": args.profile,
        "browser_engine": args.browser_engine,
        "selected_suites": selected,
        "overall_verdict": verdict,
        "git": git,
        "machine": machine,
        "toolchains": tc,
        "suites": suite_results,
    }
    manifest_path = out_dir / "manifest.json"
    summary_path = out_dir / "SUMMARY.txt"
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    write_summary_txt(manifest, summary_path)
    print(f"\nManifest: {manifest_path}\nSummary : {summary_path}\nVerdict : {verdict}")
    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
