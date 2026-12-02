#!/usr/bin/env python3
"""Reproducible side-by-side differential checker: Python Errata vs. Declarative v2 Errata.

Usage:
    python3 tools/verify_errata_differential.py \
        --engine-repo /path/to/think-brain-engine \
        --errata-repo /path/to/The-Errata-Clerk
"""
from __future__ import annotations

import argparse
from pathlib import Path
import sys


def _norm_rec(val: str) -> str:
    return "WALLED_OFF" if val == "WALLED OFF" else val


TRACES: dict[str, list[str]] = {
    "ending_1_open_ledger": [
        "take folio", "east", "take seal", "take verdigris", "west",
        "west", "take map", "speak maren", "north", "take memo", "south", "east",
        "south", "down", "take key", "amend corridor to open", "stamp corridor",
        "east", "take rubbing", "west", "up", "north",
        "speak bramwell", "east", "unlock cabinet", "xref rubbing charter",
        "amend charter to public", "stamp charter", "west",
        "amend sluice to open", "stamp sluice", "amend bridge to sound", "stamp bridge",
        "north", "north", "north", "speak tamsin", "conclude", "look",
    ],
    "ending_2_ink_sovereign": [
        "east", "take seal", "take verdigris", "west",
        "south", "down", "take key", "up", "north",
        "east", "unlock cabinet", "west",
        "amend charter to clerk", "stamp charter",
        "amend bridge to sound", "stamp bridge",
        "north", "north", "north", "speak tamsin", "ring bell", "look",
    ],
    "ending_3_palimpsest_town": [
        "east", "take seal", "take verdigris", "west",
        "amend lamps to bright", "stamp lamps",
        "redact lamps", "stamp lamps",
        "restore lamps", "stamp lamps",
        "amend corridor to open", "stamp corridor",
        "amend sluice to open", "stamp sluice",
        "amend bridge to sound", "stamp bridge",
        "north", "north", "north", "conclude", "look",
    ],
    "ending_4_quiet_rescue": [
        "east", "take seal", "take verdigris", "west",
        "amend bridge to sound", "stamp bridge",
        "north", "north", "north", "speak tamsin", "conclude", "look",
    ],
    "flood_darkness_and_recovery": [
        "amend bridge to sound", "stamp bridge",
        "east", "take seal", "take verdigris", "west",
        "stamp bridge", "north", "east", "diff",
        "amend sluice to open", "stamp sluice", "east", "take deed", "west",
        "amend lamps to bright", "stamp lamps", "inspect fountain",
        "redact lamps", "stamp lamps", "inspect chalk", "north",
        "west", "take lantern", "take scarf", "east", "north",
        "amend charter to public", "stamp charter",
    ],
}


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Verify side-by-side Errata parity.")
    parser.add_argument("--engine-repo", type=Path, required=True, help="Path to think-brain-engine checkout.")
    parser.add_argument("--errata-repo", type=Path, required=True, help="Path to The-Errata-Clerk checkout.")
    parser.add_argument("--seed", type=int, default=101, help="Deterministic seed.")
    args = parser.parse_args(argv)

    sys.path.insert(0, str(args.engine_repo / "src"))
    sys.path.insert(0, str(args.errata_repo))

    from thinkbrain import DeclarativeAdventureV2, Engine
    from clerk import ErrataClerkAdventure

    story_path = args.engine_repo / "examples" / "errata_clerk_v2" / "story.json"
    story_bytes = story_path.read_bytes()

    total_cmds = 0
    for name, commands in TRACES.items():
        py_eng = Engine(ErrataClerkAdventure(), seed=args.seed)
        decl_eng = Engine(DeclarativeAdventureV2.from_json_bytes(story_bytes), seed=args.seed)
        py_eng.start()
        decl_eng.start()

        for idx, cmd in enumerate(commands, start=1):
            py_res = py_eng.command(cmd)
            decl_res = decl_eng.command(cmd)
            total_cmds += 1

            assert py_eng.state.current_room == decl_eng.state.current_room, f"[{name}] step {idx} ({cmd!r}) room mismatch"
            assert sorted(py_eng.state.inventory) == sorted(decl_eng.state.inventory), f"[{name}] step {idx} ({cmd!r}) inventory mismatch"
            assert py_eng.state.ended == decl_eng.state.ended, f"[{name}] step {idx} ({cmd!r}) ended mismatch"
            assert py_eng.state.ending_id == decl_eng.state.ending_id, f"[{name}] step {idx} ({cmd!r}) ending_id mismatch"
            assert py_res.ended == decl_res.ended, f"[{name}] step {idx} ({cmd!r}) TurnResult.ended mismatch"
            assert py_eng.state.turn == decl_eng.state.turn, f"[{name}] step {idx} ({cmd!r}) turn mismatch"

            py_off = {k: _norm_rec(v) for k, v in py_eng.state.flags["ledger_official"].items()}
            decl_off = dict(decl_eng.state.flags["_tb_records_official"])
            assert py_off == decl_off, f"[{name}] step {idx} ({cmd!r}) official records mismatch"

            py_stamps = py_eng.state.flags["ledger_stamps_count"]
            decl_stamps = decl_eng.state.flags["_tb_records_total_commits"]
            assert py_stamps == decl_stamps, f"[{name}] step {idx} ({cmd!r}) stamp count mismatch"

        print(
            f"PASS {name}: {len(commands)} commands | room={decl_eng.state.current_room} | "
            f"ended={decl_eng.state.ended} | ending_id={decl_eng.state.ending_id} | "
            f"stamps={decl_eng.state.flags['_tb_records_total_commits']} | turn={decl_eng.state.turn}"
        )

    print(f"ALL {len(TRACES)} TRACES ({total_cmds} COMMANDS) MATCHED 100%.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
