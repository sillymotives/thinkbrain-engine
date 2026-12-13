"""PALIMPSEST-002 differential transcript runner: frozen Python oracle vs Rust CLI, per command.

    python3 -I tools/errata/difftest.py <oracle checkout> <thinkbrain binary> <world.json> <grammar.json> <commands.txt> [seed]

Prints one JSON line per command: {"cmd", "py", "rs", "match"}. Compares narrative only: the
oracle's TurnResult lines against the lines the Rust `play-text` CLI prints after each prompt.
Observation dumps, the "Committed step N." line and the CLI's "Not completed: " refusal
prefix are host presentation and are reported separately by the caller, not hidden here.
The oracle must be sillymotives/think-brain-engine@2a3581306b2c4bad1125395189d96da60248e233.
Evidence tool only: it does not modify either engine.
"""
from __future__ import annotations

import json
import subprocess
import sys


ORACLE = "2a3581306b2c4bad1125395189d96da60248e233"


def python_run(root: str, commands: list[str], seed: int) -> tuple[list[str], list[list[str]]]:
    head = subprocess.run(["git", "-C", root, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    if head != ORACLE:
        sys.exit(f"oracle checkout is at {head!r}, expected {ORACLE}")
    sys.path.insert(0, root + "/src")
    from thinkbrain import Engine
    from thinkbrain.declarative_v2 import DeclarativeAdventureV2

    adv = DeclarativeAdventureV2.from_dict(json.load(open(root + "/examples/errata_clerk_v2/story.json")))
    engine = Engine(adv, seed=seed)
    opening = list(engine.start().lines)
    out = []
    for c in commands:
        out.append(list(engine.command(c).lines))
    return opening, out


PROMPT = "Type a command, an advertised number, or q: "


def rust_run(binary: str, world: str, grammar: str, commands: list[str], seed: int) -> list[list[str]]:
    proc = subprocess.run(
        [binary, "play-text", world, "--aliases", grammar, "--seed", str(seed)],
        input="\n".join(commands) + "\n",
        capture_output=True, text=True, timeout=120,
    )
    chunks = proc.stdout.split(PROMPT)[1:]
    out = []
    for chunk in chunks[: len(commands)]:
        lines = []
        for line in chunk.split("\n"):
            if line.startswith("errata_clerk | Step") or line == "End of input.":
                break
            if line.startswith("Committed step "):
                continue
            lines.append(line)
        while lines and not lines[0].strip():
            lines.pop(0)
        while lines and not lines[-1].strip():
            lines.pop()
        out.append(lines)
    while len(out) < len(commands):
        out.append(["<no output>"])
    return out


def main() -> None:
    root, binary, world, grammar, cmds = sys.argv[1:6]
    seed = int(sys.argv[6]) if len(sys.argv) > 6 else 101
    commands = [c for c in open(cmds).read().split("\n") if c.strip()]
    _, py = python_run(root, commands, seed)
    rs = rust_run(binary, world, grammar, commands, seed)
    for c, p, r in zip(commands, py, rs):
        print(json.dumps({"cmd": c, "py": p, "rs": r, "match": p == r}))


if __name__ == "__main__":
    main()
