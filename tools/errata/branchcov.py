"""PALIMPSEST-002 T4: branch-coverage differential for Errata's dialogue and supplemental
interactions against the frozen Python oracle.

    python3 -I tools/errata/branchcov.py <oracle-root> <thinkbrain-bin> <world.json> \
        <grammar.json> <oracle.json> <out.json> [--stride N]

Branch universe: every lines-bearing structure in the story (dialogue blocks, verb rules,
non-record draft rules, scenery/description/exit blocks, events, endings, guards), every
scenery target, room description and item description. At each checkpoint of each corpus
walkthrough the prefix is replayed and a fixed probe battery runs (talk first/repeat, use X on
Y, unlock, non-record amends, mischief verbs, inspection of every target and item). Both
engines see identical command sequences; every response is compared exactly (difftest.py's
normalisation). A branch is covered when its signature line appears in a Python response
that Rust matched exactly.
"""
from __future__ import annotations

import json
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from difftest import python_run, rust_run  # noqa: E402


def universe(story: dict) -> dict[str, str]:
    """branch id -> signature line (first player-facing line)."""
    out: dict[str, str] = {}

    def walk(x, path):
        if isinstance(x, dict):
            lines = x.get("lines")
            if isinstance(lines, list) and lines and all(isinstance(l, str) for l in lines):
                out[path] = lines[0]
            for k, v in x.items():
                walk(v, f"{path}.{k}")
        elif isinstance(x, list):
            for i, v in enumerate(x):
                tag = v.get("id") if isinstance(v, dict) and isinstance(v.get("id"), str) else i
                walk(v, f"{path}[{tag}]")

    for key in ("dialogues", "verbs", "record_actions", "rooms", "events", "endings", "records"):
        walk(story[key], key)
    for room in story["rooms"]:
        out[f"rooms[{room['id']}].description"] = room["description"]
        for name, text in room.get("targets", {}).items():
            out[f"rooms[{room['id']}].targets.{name}"] = text
    for item in story["items"]:
        out[f"items[{item['id']}].description"] = item["description"]
    return out


def probes(story: dict) -> list[str]:
    cmds: list[str] = []
    for c in story["characters"]:
        first = c["name"].split()[0].lower()
        cmds += [f"talk to {first}", f"talk to {first}"]
    items = ["loupe", "key", "seal", "verdigris ink", "vermilion ink", "folio"]
    targets = ["charter rubbing", "charter stone", "folio", "locked cabinet", "cabinet", "desk"]
    cmds += [f"use {i} on {t}" for i in items for t in targets]
    cmds += ["use loupe", "unlock cabinet", "open cabinet"]
    for rule in story["record_actions"]["non_record_draft_rules"]:
        cmds.append(f"amend {rule['targets'][0]}")
    for verb in story["verbs"]:
        if verb["id"].startswith("errata:mischief_"):
            cmds.append(verb["aliases"][0])
    names = set()
    for room in story["rooms"]:
        names |= set(room.get("targets", {})) | set(room.get("target_aliases", {}))
    cmds += [f"inspect {n}" for n in sorted(names)]
    cmds += [f"inspect {i['aliases'][0]}" for i in story["items"]]
    cmds += ["look", "l", "look around", "inventory", "i", "notebook", "talk", "speak to",
             "x bramwell", "examine maren", "look at tamsin", "look bramwell", "kick bramwell",
             "greet maren", "hug tamsin", "drop dragon", "drop folio", "take dragon",
             "xref folio 101", "xref folio with rec-101", "compare map with millrace",
             "xref deed gate", "xref memo 104", "cross-reference rubbing with 105",
             "redact weather", "amend weather to dry", "edit time", "strike bramwell"]
    return cmds


def run_case(args):
    root, binary, world, grammar, walk, seed, prefix, battery = args
    cmds = prefix + battery
    _, py = python_run(root, cmds, seed)
    rs = rust_run(binary, world, grammar, cmds, seed)
    rows = []
    for i, c in enumerate(cmds):
        p, r = py[i], rs[i]
        rows.append({"walk": walk, "k": len(prefix), "i": i, "cmd": c, "probe": i >= len(prefix),
                     "py": p, "rs": r, "match": p == r})
    return rows


def main() -> None:
    root, binary, world, grammar, oracle_path, out_path = sys.argv[1:7]
    stride = int(sys.argv[sys.argv.index("--stride") + 1]) if "--stride" in sys.argv else 1
    story = json.load(open(root + "/examples/errata_clerk_v2/story.json"))
    oracle = json.load(open(oracle_path))
    battery = probes(story)
    cases = []
    for w in oracle["walkthroughs"]:
        cmds = [s["command"] for s in w["steps"] if s.get("skip") is None]
        for k in range(0, len(cmds) + 1, stride):
            cases.append((root, binary, world, grammar, w["name"], w["seed"], cmds[:k], battery))
    with ProcessPoolExecutor() as pool:
        rows = [r for rs in pool.map(run_case, cases) for r in rs]

    sigs = universe(story)
    covered = {b: False for b in sigs}
    seen_py = {b: False for b in sigs}
    for row in rows:
        text = "\n".join(row["py"])
        for b, sig in sigs.items():
            if sig and sig in text:
                seen_py[b] = True
                if row["match"]:
                    covered[b] = True
    mism = [r for r in rows if not r["match"]]
    report = {
        "cases": len(cases), "comparisons": len(rows), "matches": len(rows) - len(mism),
        "probe_comparisons": sum(r["probe"] for r in rows),
        "probe_matches": sum(r["probe"] and r["match"] for r in rows),
        "branches": len(sigs), "covered": sum(covered.values()),
        "exercised_by_python": sum(seen_py.values()),
        "uncovered": sorted(b for b, v in covered.items() if not v),
        "seen_but_mismatched": sorted(b for b in sigs if seen_py[b] and not covered[b]),
        "battery": battery,
    }
    # HOMECOMING-004: every mismatching row is classified strictly (residuals.py).
    import residuals
    vocab = residuals.Vocabulary(story)
    classes = {}
    for r in mism:
        r["class"] = "+".join(residuals.classify(r["py"], r["rs"] or [], vocab))
        classes[r["class"]] = classes.get(r["class"], 0) + 1
    report["mismatch_classes"] = classes
    distinct = {}
    for r in mism:
        distinct.setdefault((r["cmd"], tuple(r["py"]), tuple(r["rs"] or [])), r)
    report["distinct_mismatches"] = [
        {"walk": r["walk"], "k": r["k"], "cmd": r["cmd"], "py": r["py"], "rs": r["rs"],
         "class": r["class"]}
        for r in distinct.values()]
    json.dump(report, open(out_path, "w"), ensure_ascii=False, indent=1)
    print(json.dumps({k: v for k, v in report.items() if k not in ("battery", "distinct_mismatches", "uncovered", "seen_but_mismatched")}))
    print("distinct mismatches:", len(report["distinct_mismatches"]))
    print("uncovered:", len(report["uncovered"]))


if __name__ == "__main__":
    main()
