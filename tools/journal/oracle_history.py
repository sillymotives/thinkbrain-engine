"""Generate the M3a.2 history-journal parity oracle from the frozen Python engine.

Usage (read-only against a checkout of the oracle):

    python3 -I tools/journal/oracle_history.py /path/to/think-brain-engine > fixtures/authoring/journal_parity_oracle.json

The checkout must be at the frozen reference commit below; the script refuses
otherwise. It reuses the oracle's own non-Errata living-records fixture
(`tests/test_engine_005b_living_records.py::_hydro_registry_story`) so the
Python side is exactly what the oracle tests, and records the bounded history
after every command for history caps 2 and 64.
"""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
from pathlib import Path

ORACLE = "2a3581306b2c4bad1125395189d96da60248e233"

# Player commands. Refusals, non-record commands and unknown verbs are included
# on purpose: Python advances `turn` for each of them, Core does not.
COMMANDS = [
    "stamp spillway",          # no draft: refused
    "amend spillway to sound",
    "stamp spillway",          # no badge: guard refusal
    "look",
    "take badge",
    "stamp spillway",          # commit 1: REG-01 CONDEMNED -> SOUND
    "dance",                   # unknown verb
    "amend valve to open",
    "stamp valve",             # commit 2: REG-02 CLOSED -> OPEN
    "redact spillway",
    "stamp spillway",          # commit 3: REG-01 SOUND -> REDACTED
    "discard valve",           # nothing pending: refused
    "restore spillway",
    "stamp spillway",          # commit 4: REG-01 REDACTED -> CONDEMNED
    "amend valve to closed",
    "discard valve",
    "amend valve to closed",
    "stamp valve",             # commit 5: REG-02 OPEN -> CLOSED
    "amend spillway to sound",
    "stamp spillway",          # commit 6: REG-01 CONDEMNED -> SOUND
]


def main() -> None:
    root = Path(sys.argv[1]).resolve()
    head = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "HEAD"],
        check=True, capture_output=True, text=True,
    ).stdout.strip()
    if head != ORACLE:
        sys.exit(f"oracle checkout is at {head}, expected {ORACLE}")
    sys.path.insert(0, str(root / "src"))

    from thinkbrain import Engine  # noqa: E402
    from thinkbrain.declarative_v2 import DeclarativeAdventureV2  # noqa: E402
    from thinkbrain.declarative_v2.schema import DeclarativeStoryV2Limits  # noqa: E402

    spec = importlib.util.spec_from_file_location(
        "oracle_records_test", root / "tests" / "test_engine_005b_living_records.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)

    runs = []
    for cap in (2, 64):
        adv = DeclarativeAdventureV2.from_dict(
            module._hydro_registry_story(),
            limits=DeclarativeStoryV2Limits(max_record_history=cap),
        )
        engine = Engine(adv, seed=40)
        engine.start()
        steps = []
        for command in COMMANDS:
            result = engine.command(command)
            flags = engine.state.flags
            steps.append({
                "command": command,
                "turn": engine.state.turn,
                "first_line": result.lines[0] if result.lines else "",
                "total_commits": flags.get("_tb_records_total_commits", 0),
                "official": dict(sorted(flags.get("_tb_records_official", {}).items())),
                "history": [dict(entry) for entry in flags.get("_tb_records_history", [])],
            })
        runs.append({"history_cap": cap, "steps": steps})

    json.dump(
        {
            "oracle": f"sillymotives/think-brain-engine@{ORACLE}",
            "story": "tests/test_engine_005b_living_records.py::_hydro_registry_story",
            "seed": 40,
            "generator": "tools/journal/oracle_history.py",
            "runs": runs,
        },
        sys.stdout,
        indent=1,
        sort_keys=True,
    )
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
