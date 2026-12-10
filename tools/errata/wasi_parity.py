"""HOMECOMING-001: byte-for-byte native vs WASI parity on Errata's full harness inputs.

    python3 -I tools/errata/wasi_parity.py <oracle-root> <native-bin> <wasi-wrapper> [sessions]

<wasi-wrapper> runs the wasm32-wasip1 CLI under wasmtime with the filesystem pre-opened, e.g.
    exec wasmtime --dir=/::/ target/wasm32-wasip1/release/thinkbrain.wasm "$@"
Every T5 suite and `sessions` oracle-guided exploration sessions (default 40) are played through
both binaries with absolute fixture paths; their complete stdout must be identical.
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import explore  # noqa: E402
import t5  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]


def main() -> None:
    root, native, wasi = sys.argv[1:4]
    n = int(sys.argv[4]) if len(sys.argv) > 4 else 40
    world = os.fspath(ROOT / "fixtures/errata/world.json")
    grammar = os.fspath(ROOT / "fixtures/errata/grammar.json")

    def run(binary, cmds, seed):
        return subprocess.run([binary, "play-text", world, "--aliases", grammar, "--seed", str(seed)],
                              input=("\n".join(cmds) + "\n").encode(), capture_output=True,
                              timeout=600).stdout

    story = json.load(open(root + "/examples/errata_clerk_v2/story.json"))
    runs = [(name, seed, cmds) for name, (seed, cmds) in t5.suites(story)[0].items()]
    oracle = json.load(open(ROOT / "fixtures/errata/oracle.json"))
    prefixes = [[s["command"] for s in w["steps"] if s.get("skip") is None] for w in oracle["walkthroughs"]]
    for k in range(n):
        seed, cmds, _ = explore.session((root, 5000 + k, 200, prefixes))
        runs.append((f"explore:{seed}", seed, cmds))
    report = {"runs": 0, "identical": 0, "commands": 0, "stdout_bytes": 0, "differing": []}
    for name, seed, cmds in runs:
        a, b = run(native, cmds, seed), run(wasi, cmds, seed)
        assert a, f"{name}: native produced no output"
        report["runs"] += 1
        report["commands"] += len(cmds)
        report["stdout_bytes"] += len(a)
        if a == b:
            report["identical"] += 1
        else:
            report["differing"].append(name)
    print(json.dumps(report))
    sys.exit(1 if report["differing"] else 0)


if __name__ == "__main__":
    main()
