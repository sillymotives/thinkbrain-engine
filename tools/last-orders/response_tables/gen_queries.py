#!/usr/bin/env python3
"""Measurement-only: build oracle queries by calling the PINNED PRODUCTION lookup functions read-only.
Usage: gen_queries.py <production-checkout> <rows.json> <out.json>"""
import sys, json, itertools, collections
prod, rows_path, out = sys.argv[1:4]
sys.path.insert(0, prod)
import game.interactions as I
rows = json.load(open(rows_path))["rows"]
slug = lambda s: __import__("re").sub(r"[^a-z0-9]+", "_", s.lower()).strip("_")
tid = lambda room, tg: f"{room}__{slug(tg)}"
iid = lambda it: "i_" + slug(it)
TABS = [I.TAVERN_STATE_INTERACTIONS, I.BEAST_STATE_INTERACTIONS, I.RAIDER_STATE_INTERACTIONS]
def oracle(room, verb, item, target, flags):
    fl = frozenset(flags)
    for t in TABS:                      # key spaces are disjoint across the three tables
        r = I.get_state_interaction(t, fl, verb, item, target)
        if r is not None: return list(r)
    r = I.get_static_interaction(verb, item, target, room)
    return list(r) if r else ["Nothing much happens."]
cells = collections.defaultdict(list)
for r in rows:
    cells[(r["room"], r["verb"], r["item"], r["target"])].append(r)
qs, seen = [], set()
def add(room, verb, item, target, flags, why):
    k = (room, verb, item, target, tuple(sorted(flags)))
    if k in seen: return
    seen.add(k)
    qs.append({"id": len(qs), "why": why, "verb": verb, "target": tid(room, target),
               "item": iid(item) if item else None, "flags": [f"f_{f}" for f in sorted(flags)],
               "expect": oracle(room, verb, item, target, flags)})
for r in rows:                                       # every corpus key, in its own state
    add(r["room"], r["verb"], r["item"], r["target"], r["req"], "row")
for (room, verb, item, target), rs in cells.items():
    ranked = [r for r in rs if r["kind"] == "ranked"]
    if not ranked: continue
    union = sorted({f for r in ranked for f in r["req"]})
    add(room, verb, item, target, [], "cell-empty")
    add(room, verb, item, target, union, "cell-union")
    for f in union: add(room, verb, item, target, [x for x in union if x != f], "cell-minus-one")
    for a, b in itertools.combinations(union, 2): add(room, verb, item, target, [a, b], "cell-pair")
# keys with no row (fallback), including cross-room targets that exist as entities
for (room, tg) in sorted({(r["room"], r["target"]) for r in rows}):
    for verb in sorted({r["verb"] for r in rows}):
        if verb in ("use", "rub"):
            for it in sorted({r["item"] for r in rows if r["item"]})[:3]:
                add(room, verb, it, tg, [], "sweep")
        else: add(room, verb, None, tg, [], "sweep")
json.dump(qs, open(out, "w"))
print(len(qs), collections.Counter(q["why"] for q in qs))
