"""PALIMPSEST-002 T4/T5: Python-guided exploration differential for Errata.

    python3 -I tools/errata/explore.py <oracle-root> <thinkbrain-bin> <world.json> \
        <grammar.json> <out.json> [sessions] [length] [first-seed]

Each session is chosen step by step from the oracle's own state (never from Rust): moves through
current exits, taking and dropping items, drafting, redacting, restoring, discarding and stamping
records with random values, talking to present characters, inspecting targets and items,
cross-referencing carried evidence, supplemental verbs, and (rarely, in the Belltower) concluding
followed by post-ending commands. The finished command list is replayed through Rust
`play-text`, and every response is compared exactly (difftest.py's normalisation). Branch coverage
uses branchcov.py's universe. Evidence tool only.
"""
from __future__ import annotations

import json
import random
import re
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from branchcov import universe  # noqa: E402
from difftest import ORACLE, rust_run  # noqa: E402

EXTRA = ["look", "inventory", "notebook", "ledger", "diff", "help", "talk", "sleep", "dance",
         "xyzzy", "eat ink", "amend weather", "redact bramwell", "discard", "stamp", "discard all",
         "conclude", "unlock cabinet", "use key on cabinet", "use loupe on rubbing"]
POST_END = ["look", "ledger", "north", "talk", "stamp", "conclude", "inventory"]


def session(args):
    root, seed, length, prefixes = args
    import subprocess
    sys.path.insert(0, root + "/src")
    from thinkbrain import Engine
    from thinkbrain.declarative_v2 import DeclarativeAdventureV2
    head = subprocess.run(["git", "-C", root, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    assert head == ORACLE, head
    story = json.load(open(root + "/examples/errata_clerk_v2/story.json"))
    adv = DeclarativeAdventureV2.from_dict(story)
    items = {i["id"]: i for i in story["items"]}
    records = story["records"]
    alias = lambda r: r["aliases"][0]
    evidence = story["deductions"]["evidence"]
    rng = random.Random(seed)
    engine = Engine(adv, seed=seed)
    engine.start()
    cmds, outs = [], []
    # Most sessions resume from a random point of a corpus walkthrough, so late-game states,
    # the Belltower and all endings are reached; the rest start fresh.
    if prefixes and rng.random() < 0.7:
        walk = rng.choice(prefixes)
        for c in walk[: rng.randrange(len(walk))]:
            cmds.append(c)
            outs.append(list(engine.command(c).lines))
    while len(cmds) < length:
        st = engine.state
        if st.ended:
            batch = rng.sample(POST_END, 3)
        else:
            room = engine.current_room
            here_items = list(st.room_items.get(st.current_room, []))
            choices = [(4, lambda: [d for d in room.exits][rng.randrange(len(room.exits))] if room.exits else "look")]
            if here_items:
                choices.append((3, lambda: "take " + items[rng.choice(here_items)]["aliases"][0]))
            if st.inventory:
                choices.append((1, lambda: "drop " + items[rng.choice(list(st.inventory))]["aliases"][0]))
            def record_op():
                r = rng.choice(records)
                vals = [v["value"].lower() for v in r["values"] if v.get("allow_draft", True)]
                verb = rng.choice(["amend", "amend", "redact", "restore", "discard", "stamp", "stamp", "inspect"])
                if verb == "amend":
                    return f"amend {alias(r)} to {rng.choice(vals)}"
                return f"{verb} {alias(r)}"
            choices.append((5, record_op))
            if room.characters:
                choices.append((2, lambda: "talk to " + rng.choice(room.characters)))
            if room.targets:
                choices.append((1, lambda: "inspect " + rng.choice(list(room.targets))))
            carried_ev = [e for e in evidence if e["kind"] == "record" or e.get("item") in st.inventory]
            if len(carried_ev) >= 2:
                def xref():
                    a, b = rng.sample(carried_ev, 2)
                    return f"xref {a['aliases'][0]} with {b['aliases'][0]}"
                choices.append((2, xref))
            choices.append((1, lambda: rng.choice(EXTRA)))
            if st.current_room == "belltower":
                choices.append((3, lambda: "conclude"))
            total = sum(w for w, _ in choices)
            pick = rng.uniform(0, total)
            for w, f in choices:
                pick -= w
                if pick <= 0:
                    batch = [f()]
                    break
            else:
                batch = [choices[-1][1]()]
        for c in batch:
            cmds.append(c)
            outs.append(list(engine.command(c).lines))
    return seed, cmds, outs


def classify(r) -> str:
    """Assign a mismatch to a documented residual class, or 'unexplained'."""
    py, rs, cmd = r["py"], r["rs"], r["cmd"]
    # HOMECOMING: BABEL-004 removed the `use` and inventory-prefix text-layer classes, so
    # those commands get no blanket class. Inventory may differ only in acquisition order
    # (the accepted T3 world-state residual): same header, same lines, different order.
    if cmd in ("inventory", "i", "inv") and py[:1] == rs[:1] and sorted(py) == sorted(rs):
        return "inventory-acquisition-order"
    if py and py[0].startswith("Help — "):
        return "help-residual"
    if sorted(py) == sorted(rs):
        return "order-only"
    lead = lambda ls: [l for l in ls if not l.startswith("You see: ")]
    if lead(py) == lead(rs) and any(l.startswith("You see: ") for l in py + rs):
        return "starts_in-arrival"
    # Comma lists whose members only differ in order (pending drafts, insight lists).
    norm = lambda ls: [", ".join(sorted(re.split(r"[,.():]\s*", l))) for l in ls]
    if norm(py) == norm(rs):
        return "order-only"
    return "unexplained"


def compare(args):
    binary, world, grammar, seed, cmds, py = args
    rs = rust_run(binary, world, grammar, cmds, seed)
    return [{"seed": seed, "i": i, "cmd": c, "py": py[i], "rs": rs[i], "match": py[i] == rs[i]}
            for i, c in enumerate(cmds)]


def main() -> None:
    root, binary, world, grammar, out = sys.argv[1:6]
    n = int(sys.argv[6]) if len(sys.argv) > 6 else 60
    length = int(sys.argv[7]) if len(sys.argv) > 7 else 200
    first = int(sys.argv[8]) if len(sys.argv) > 8 else 5000
    oracle = json.load(open(Path(__file__).resolve().parents[2] / "fixtures/errata/oracle.json"))
    prefixes = [[s["command"] for s in w["steps"] if s.get("skip") is None] for w in oracle["walkthroughs"]]
    with ProcessPoolExecutor() as pool:
        sessions = list(pool.map(session, [(root, first + k, length, prefixes) for k in range(n)]))
        rows = [r for rs in pool.map(compare, [(binary, world, grammar, s, c, o) for s, c, o in sessions]) for r in rs]
    story = json.load(open(root + "/examples/errata_clerk_v2/story.json"))
    sigs = universe(story)
    covered = {b: False for b in sigs}
    for row in rows:
        if row["match"]:
            text = "\n".join(row["py"])
            for b, sig in sigs.items():
                if sig and sig in text:
                    covered[b] = True
    distinct = {}
    classes = {}
    for r in rows:
        if not r["match"]:
            r["class"] = classify(r)
            classes[r["class"]] = classes.get(r["class"], 0) + 1
            distinct.setdefault((r["class"], r["cmd"].split()[0], tuple(r["py"])[:1], tuple(r["rs"])[:1]), r)
    report = {"sessions": n, "length": length, "comparisons": len(rows),
              "matches": sum(r["match"] for r in rows),
              "endings": sum(1 for _, c, o in sessions if any("MIDNIGHT STRIKES" in "\n".join(x) for x in o)),
              "covered": sum(covered.values()), "branches": len(sigs),
              "mismatch_classes": classes,
              "covered_ids": sorted(b for b, v in covered.items() if v),
              "distinct_mismatches": list(distinct.values())}
    json.dump(report, open(out, "w"), ensure_ascii=False, indent=1)
    print(json.dumps({k: v for k, v in report.items() if k not in ("distinct_mismatches", "covered_ids")}))
    print("distinct mismatch classes:", len(distinct))


if __name__ == "__main__":
    main()
