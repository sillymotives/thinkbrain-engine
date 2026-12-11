#!/usr/bin/env python3
"""Unit and mutation tests for tools/shipyard/qualify.py (ANCIENT-DRAGON-001).

Run from repository root:
    python3 -I tools/shipyard/test_qualify.py -v
"""
from __future__ import annotations

import json
import pathlib
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import qualify  # noqa: E402


def fake_toolchains(**overrides):
    base = {
        "rustc": f"rustc {qualify.PINNED_RUSTC} (fake)",
        "cargo": f"cargo {qualify.PINNED_RUSTC} (fake)",
        "rust_targets": [
            "x86_64-unknown-linux-gnu",
            "wasm32-wasip1",
            "wasm32-unknown-unknown",
            "aarch64-linux-android",
            "armv7-linux-androideabi",
            "x86_64-linux-android",
        ],
        "python3": "Python 3.13.0",
        "wasmtime_path": "/usr/local/bin/wasmtime",
        "wasmtime": "wasmtime 31.0.0",
        "node": "v22.0.0",
        "npm": "10.0.0",
        "chromium_path": "/usr/bin/chromium",
        "chromium": "Chromium 135.0",
        "firefox_path": "/usr/bin/firefox",
        "firefox": "Mozilla Firefox 128.0",
        "java": 'openjdk version "21.0.6"',
        "gradle": "Gradle 8.13",
        "adb": "Android Debug Bridge version 1.0.41",
        "android_home": None,
        "android_ndk": "/opt/ndk",
        "android_ndk_revision": qualify.PINNED_NDK_REVISION,
    }
    base.update(overrides)
    return base


class TestArgDefaults(unittest.TestCase):
    def test_darkstar_defaults_to_firefox(self) -> None:
        args = qualify.parse_args(["--profile", "darkstar", "--out", "/tmp/x"])
        self.assertEqual(args.browser_engine, "firefox")

    def test_sanctuary_defaults_to_chromium(self) -> None:
        args = qualify.parse_args(["--profile", "sanctuary", "--out", "/tmp/x"])
        self.assertEqual(args.browser_engine, "chromium")

    def test_explicit_browser_engine_overrides_profile(self) -> None:
        args = qualify.parse_args(["--profile", "darkstar", "--browser-engine", "chromium", "--out", "/tmp/x"])
        self.assertEqual(args.browser_engine, "chromium")

    def test_host_label_defaults_redacted_and_allows_override(self) -> None:
        args_default = qualify.parse_args(["--suites", "native", "--out", "/tmp/x"])
        self.assertEqual(args_default.host_label, "local-host")
        self.assertEqual(qualify.machine_specs(args_default.host_label)["hostname"], "local-host")
        args_named = qualify.parse_args(["--suites", "native", "--host-label", "darkstar", "--out", "/tmp/x"])
        self.assertEqual(qualify.machine_specs(args_named.host_label)["hostname"], "darkstar")


class TestFailClosedDependencies(unittest.TestCase):
    def test_rejects_unpinned_rustc(self) -> None:
        args = qualify.parse_args(["--suites", "native", "--out", "/tmp/x"])
        tc = fake_toolchains(rustc="rustc 1.99.0 (wrong)")
        missing = qualify.check_suite_deps("native", args, tc, pathlib.Path("/tmp/x"))
        self.assertTrue(any(qualify.PINNED_RUSTC in m for m in missing))

    def test_rejects_missing_wasmtime(self) -> None:
        args = qualify.parse_args(["--suites", "wasi", "--out", "/tmp/x"])
        tc = fake_toolchains(wasmtime_path=None, wasmtime=None)
        missing = qualify.check_suite_deps("wasi", args, tc, pathlib.Path("/tmp/x"))
        self.assertTrue(any("wasmtime" in m for m in missing))

    def test_rejects_unpinned_ndk_revision(self) -> None:
        args = qualify.parse_args(["--suites", "android-m2a", "--out", "/tmp/x"])
        tc = fake_toolchains(android_ndk_revision="27.2.12479018")
        missing = qualify.check_suite_deps("android-m2a", args, tc, pathlib.Path("/tmp/x"))
        self.assertTrue(any(qualify.PINNED_NDK_REVISION in m for m in missing))

    def test_rejects_missing_oracle_for_errata(self) -> None:
        args = qualify.parse_args(["--suites", "errata", "--oracle", "/nonexistent/oracle", "--out", "/tmp/x"])
        tc = fake_toolchains()
        missing = qualify.check_suite_deps("errata", args, tc, pathlib.Path("/tmp/x"))
        self.assertTrue(any("--oracle" in m for m in missing))

    def test_android_emulator_requires_sha256sums_when_standalone(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            out = pathlib.Path(td)
            args = qualify.parse_args(["--suites", "android-emulator", "--out", td])
            args._selected_suites = ["android-emulator"]
            tc = fake_toolchains()
            with mock.patch.object(qualify, "capture_cmd", return_value=(0, "List of devices attached\n")):
                missing = qualify.check_suite_deps("android-emulator", args, tc, out)
            self.assertTrue(any("SHA256SUMS" in m for m in missing))
            self.assertTrue(any("adb devices" in m for m in missing))

    def test_unknown_suite_fails_closed(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            rc = qualify.main(["--suites", "not-a-suite", "--out", td])
            self.assertEqual(rc, 2)

    def test_require_clean_fails_on_dirty_tree(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            dirty_git = {
                "head": "deadbeef" * 5,
                "branch": "test",
                "dirty": True,
                "dirty_entries": [" M foo.rs"],
                "dirty_count": 1,
            }
            with mock.patch.object(qualify, "git_provenance", return_value=dirty_git):
                rc = qualify.main(["--suites", "native", "--out", td, "--require-clean"])
            self.assertEqual(rc, 1)


class TestResumeIntegrity(unittest.TestCase):
    def _seed_pass(self, out: pathlib.Path, git: dict, opts: dict) -> tuple[pathlib.Path, pathlib.Path, pathlib.Path]:
        (out / "suites").mkdir(parents=True, exist_ok=True)
        (out / "logs").mkdir(parents=True, exist_ok=True)
        (out / "artifacts" / "native").mkdir(parents=True, exist_ok=True)
        art = out / "artifacts" / "native" / "release-binary.json"
        art.write_text('{"raw_bytes": 123}\n', encoding="utf-8")
        log = out / "logs" / "native.log"
        log.write_text("ok\n", encoding="utf-8")
        rec = {
            "suite": "native",
            "status": "pass",
            "exit_code": 0,
            "duration_s": 1.25,
            "git_head": git["head"],
            "git_dirty": git["dirty"],
            "suite_options": opts,
            "missing_dependencies": [],
            "log": "logs/native.log",
            "artifacts": [qualify.artifact_entry(art, out)],
            "details": {},
        }
        sf = out / "suites" / "native.json"
        sf.write_text(json.dumps(rec, indent=2) + "\n", encoding="utf-8")
        return sf, art, log

    def test_resume_accepts_intact_and_rejects_every_mutation(self) -> None:
        git = {"head": "a" * 40, "branch": "main", "dirty": False, "dirty_entries": [], "dirty_count": 0}
        opts = {"browser_engine": "firefox"}
        with tempfile.TemporaryDirectory() as td:
            out = pathlib.Path(td)
            sf, art, log = self._seed_pass(out, git, opts)

            # Intact record resumes cleanly.
            self.assertIsNotNone(qualify.can_resume_suite(sf, out, git, opts))

            # Mutation 1: different commit hash -> refused.
            self.assertIsNone(qualify.can_resume_suite(sf, out, {**git, "head": "b" * 40}, opts))

            # Mutation 2: dirty tree mismatch -> refused.
            self.assertIsNone(qualify.can_resume_suite(sf, out, {**git, "dirty": True}, opts))

            # Mutation 3: changed suite options -> refused.
            self.assertIsNone(qualify.can_resume_suite(sf, out, git, {"browser_engine": "chromium"}))

            # Mutation 4: 1-byte artifact tamper -> refused.
            orig = art.read_bytes()
            art.write_bytes(orig + b" ")
            self.assertIsNone(qualify.can_resume_suite(sf, out, git, opts))
            art.write_bytes(orig)
            self.assertIsNotNone(qualify.can_resume_suite(sf, out, git, opts))

            # Mutation 5: missing log file -> refused.
            log.unlink()
            self.assertIsNone(qualify.can_resume_suite(sf, out, git, opts))
            log.write_text("ok\n", encoding="utf-8")
            self.assertIsNotNone(qualify.can_resume_suite(sf, out, git, opts))

            # Mutation 6: non-pass status -> refused.
            rec = json.loads(sf.read_text(encoding="utf-8"))
            rec["status"] = "fail"
            sf.write_text(json.dumps(rec), encoding="utf-8")
            self.assertIsNone(qualify.can_resume_suite(sf, out, git, opts))

    def test_end_to_end_resume_skips_then_reruns_on_tamper(self) -> None:
        git = {"head": "c" * 40, "branch": "main", "dirty": False, "dirty_entries": [], "dirty_count": 0}
        tc = fake_toolchains()
        with tempfile.TemporaryDirectory() as td:
            out = pathlib.Path(td)
            sf, art, _ = self._seed_pass(out, git, {})

            with mock.patch.object(qualify, "git_provenance", return_value=git), \
                 mock.patch.object(qualify, "collect_toolchains", return_value=tc), \
                 mock.patch.object(qualify, "execute_suite") as exec_mock:
                rc = qualify.main(["--suites", "native", "--out", td, "--resume"])
                self.assertEqual(rc, 0)
                exec_mock.assert_not_called()
                manifest = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
                self.assertEqual(manifest["schema_version"], "thinkbrain-shipyard-evidence-1")
                self.assertEqual(manifest["overall_verdict"], "PASS")
                self.assertEqual(manifest["suites"][0]["status"], "skipped_resumed")
                self.assertTrue((out / "SUMMARY.txt").is_file())

                # Tamper artifact -> must re-execute instead of resuming.
                art.write_text('{"raw_bytes": 999}\n', encoding="utf-8")
                exec_mock.return_value = (0, [qualify.artifact_entry(art, out)], {})
                rc2 = qualify.main(["--suites", "native", "--out", td, "--resume"])
                self.assertEqual(rc2, 0)
                exec_mock.assert_called_once()
                manifest2 = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
                self.assertEqual(manifest2["suites"][0]["status"], "pass")


class TestCheckOnlyLive(unittest.TestCase):
    def test_check_only_writes_manifest_and_summary(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            rc = qualify.main(["--suites", "native", "--out", td, "--check-only"])
            self.assertEqual(rc, 0)
            out = pathlib.Path(td)
            manifest = json.loads((out / "manifest.json").read_text(encoding="utf-8"))
            self.assertEqual(manifest["mode"], "check_only")
            self.assertEqual(manifest["overall_verdict"], "READY")
            summary = (out / "SUMMARY.txt").read_text(encoding="utf-8")
            self.assertIn("Overall Verdict: READY", summary)
            self.assertIn("native", summary)


if __name__ == "__main__":
    unittest.main()
