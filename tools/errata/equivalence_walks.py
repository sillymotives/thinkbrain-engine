"""PALIMPSEST-002: behavioural equivalence of two Errata worlds by seeded random sessions.

    python3 -I tools/errata/equivalence_walks.py <thinkbrain binary> <world A> <world B> [walks] [length]

Each session draws commands from every phrase in fixtures/errata/aliases.json (60% movement and
item handling, so drops and re-entries happen often) and runs `play-text` on both worlds with
fixtures/errata/grammar.json and the same seed. Complete stdout, including every observation
screen, must be byte-identical. Prints how many sessions matched and how much item handling they
exercised. Evidence tool only; exits non-zero on any difference.
"""
from __future__ import annotations

import json
import random
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2] / "fixtures" / "errata"
PROMPT = "Type a command, an advertised number, or q: "


def main() -> None:
    binary, world_a, world_b = sys.argv[1:4]
    walks = int(sys.argv[4]) if len(sys.argv) > 4 else 30
    length = int(sys.argv[5]) if len(sys.argv) > 5 else 250
    phrases = sorted({r["phrase"] for r in json.load(open(ROOT / "aliases.json"))["routes"]})
    movey = [p for p in phrases if p.split()[0] in ("north", "south", "east", "west", "up", "down", "take", "drop", "go", "look")]
    differ = 0
    counts = {"dropped": 0, "taken": 0, "item_lines": 0, "multi_item_listings": 0}
    for w in range(walks):
        rng = random.Random(1000 + w)
        commands = [rng.choice(movey if rng.random() < 0.6 else phrases) for _ in range(length)]
        outs = [
            subprocess.run(
                [binary, "play-text", world, "--aliases", str(ROOT / "grammar.json"), "--seed", str(w)],
                input="\n".join(commands) + "\n", capture_output=True, text=True, timeout=300,
            ).stdout
            for world in (world_a, world_b)
        ]
        if outs[0] != outs[1]:
            differ += 1
            a, b = outs[0].split("\n"), outs[1].split("\n")
            i = next((k for k in range(min(len(a), len(b))) if a[k] != b[k]), min(len(a), len(b)))
            print(f"session {w}: first difference at line {i}")
        for chunk in outs[0].split(PROMPT)[1:]:
            body = chunk.split("errata_clerk | Step")[0]
            counts["dropped"] += body.count("Dropped")
            counts["taken"] += body.count("Taken:")
            seen = re.findall(r"^You see: (.+)\.$", body, re.M)
            counts["item_lines"] += len(seen)
            counts["multi_item_listings"] += len(seen) >= 2
    print(f"{walks} sessions x {length} commands: {walks - differ} identical, {differ} differ; exercised {counts}")
    sys.exit(1 if differ else 0)


if __name__ == "__main__":
    main()
