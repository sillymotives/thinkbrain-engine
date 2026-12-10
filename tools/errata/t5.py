"""PALIMPSEST-002 T5: Errata's extended differential qualification against the frozen oracle.

    python3 -I tools/errata/t5.py <oracle-root> <thinkbrain-bin> <world.json> <grammar.json> <out.json>

Every suite runs through the real `play-text` CLI and the Python oracle with identical commands;
every response is compared exactly (difftest.py's normalisation):

- deduction_matrix: carrying all seven evidence items (plus the five records), every ordered
  pair (a, b) of the twelve, self-pairs included, twice in a row (first and repeat), cycling
  through Python's command aliases and connectors: 288 cross-references.
- bare_record_commands (GEM-033): bare stamp / discard / discard all with zero, one and several
  pending drafts, interleaved with fallback record inspection (record words that are also
  scenery or items), ledger and diff, before and after a commit.
- ending_scenarios: tools/errata/probes/t4_scenarios.json (three ending variants, each followed by
  fourteen post-ending commands).
- corpus: the five oracle walkthroughs and the 17-command probe (seeds from the oracle).
- xref_precedence (HOMECOMING-006): tools/errata/probes/xref_precedence.txt, 27 cross-reference
  forms (usage, unknown left or right operand with and without a connector, uncarried operands)
  with the folio uncarried, then `take folio`, then the same 27 carried: 55 commands.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from difftest import python_run, rust_run  # noqa: E402
from branchcov import universe  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]


def corpus():
    oracle = json.load(open(ROOT / "fixtures/errata/oracle.json"))
    return {w["name"]: (w["seed"], [s["command"] for s in w["steps"] if s.get("skip") is None])
            for w in oracle["walkthroughs"]}


def suites(story):
    walks = corpus()
    e1 = walks["ending_1_open_ledger"][1]
    gather = e1[: e1.index("take rubbing") + 1] + [
        "west", "up", "north", "west", "talk to maren", "east", "north", "east", "take deed",
        "west", "west", "take scarf"]
    ded = story["deductions"]
    names = [e["aliases"][0] for e in ded["evidence"]]
    aliases, conns = ded["command_aliases"], ded["connectors"]
    matrix, k = [], 0
    for a in names:
        for b in names:
            for _ in range(2):
                alias, conn = aliases[k % len(aliases)], conns[k % len(conns)]
                matrix.append(f"{alias} {a} {conn} {b}" if k % 3 else f"{alias} {a} {b}")
                k += 1
    bindery = e1[: e1.index("take verdigris") + 1]
    bare = bindery + [
        "stamp", "discard", "discard all", "inspect rec-105", "inspect charter",
        "amend bridge to sound", "stamp", "ledger", "west", "south", "inspect lamps",
        "amend sluice to open", "stamp", "discard", "inspect bridge", "diff",
        "amend lamps to bright", "discard", "redact corridor", "stamp", "discard", "discard all",
        "stamp", "discard", "amend bridge to sound", "stamp", "diff", "stamp", "discard",
        "amend charter to public commons", "amend sluice to open", "stamp", "discard",
        "discard charter", "stamp", "stamp sluice", "stamp", "discard", "ledger"]
    out = {
        "deduction_matrix": (101, gather + matrix),
        "bare_record_commands": (101, bare),
    }
    scen = json.load(open(ROOT / "tools/errata/probes/t4_scenarios.json"))["scenarios"]
    for s in scen:
        out[f"ending_scenario:{s['name']}"] = (s["seed"], s["commands"])
    for name, (seed, cmds) in walks.items():
        out[f"corpus:{name}"] = (seed, cmds)
    out["corpus:feature_probe"] = (101, [c for c in open(ROOT / "tools/errata/probes/feature_probe.txt").read().split("\n") if c.strip()])
    out["xref_precedence"] = (101, [c for c in open(ROOT / "tools/errata/probes/xref_precedence.txt").read().split("\n") if c.strip()])
    return out, len(gather), len(matrix)


def main() -> None:
    root, binary, world, grammar, out_path = sys.argv[1:6]
    story = json.load(open(root + "/examples/errata_clerk_v2/story.json"))
    all_suites, gather_len, matrix_len = suites(story)
    report = {"suites": {}, "mismatches": []}
    sigs = universe(story)
    covered = set()
    for name, (seed, cmds) in all_suites.items():
        _, py = python_run(root, cmds, seed)
        rs = rust_run(binary, world, grammar, cmds, seed)
        rows = [(c, p, r) for c, p, r in zip(cmds, py, rs)]
        matched = sum(p == r for _, p, r in rows)
        entry = {"seed": seed, "commands": len(cmds), "matched": matched}
        if name == "deduction_matrix":
            seg = rows[gather_len:]
            entry["matrix_commands"] = matrix_len
            entry["matrix_matched"] = sum(p == r for _, p, r in seg)
        report["suites"][name] = entry
        for i, (c, p, r) in enumerate(rows):
            if p == r:
                text = "\n".join(p)
                covered |= {b for b, sig in sigs.items() if sig and sig in text}
            if p != r:
                report["mismatches"].append({"suite": name, "i": i, "cmd": c, "py": p, "rs": r})
        print(f"{name}: {matched}/{len(cmds)}")
    report["total_commands"] = sum(s["commands"] for s in report["suites"].values())
    report["total_matched"] = sum(s["matched"] for s in report["suites"].values())
    report["covered_ids"] = sorted(covered)
    json.dump(report, open(out_path, "w"), ensure_ascii=False, indent=1)
    print(f"total: {report['total_matched']}/{report['total_commands']}")


if __name__ == "__main__":
    main()
