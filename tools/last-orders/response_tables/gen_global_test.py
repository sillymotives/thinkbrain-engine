#!/usr/bin/env python3
"""Measurement-only: synthesize room-independent (global) rows on top of v3_lean and prove local-before-global.
Global rows are NOT in the corpus (zero room-None keys); this tests that the lean tree can express them without new Core.
Usage: gen_global_test.py <out-dir>  (reads v3_lean.json, rows.json; writes v4_global.json, queries_global.json)"""
import json, sys, copy
out = sys.argv[1]
w = json.load(open(f"{out}/v3_lean.json")); R = json.load(open(f"{out}/rows.json"))["rows"]
slug = lambda s: __import__("re").sub(r"[^a-z0-9]+", "_", s.lower()).strip("_")
tid = lambda room, tg: f"{room}__{slug(tg)}"
NEQ = lambda a, b: {"op": "not", "item": {"op": "entity_neq", "a": a, "b": b}}
# synthetic globals: (verb, target-name, lines)
targets_by_name = {}
for r in R: targets_by_name.setdefault(r["target"], set()).add(tid(r["room"], r["target"]))
G = {}
for verb in ("poke", "inspect", "kick", "sit", "lick", "pet"):
    for tg, ids in sorted(targets_by_name.items()):
        rooms = {i.split("__")[0] for i in ids}
        has = {r["room"] for r in R if r["verb"] == verb and r["target"] == tg and not r["item"]}
        if has and "shadow" not in G.get("_k", ()):            # local rows exist -> local must win
            G[(verb, tg)] = [f"GLOBAL {verb} {tg}."]; G.setdefault("_k", set()).add("shadow"); break
        if not has and "fallback" not in G.get("_k", ()):      # no local row in any room -> global must answer
            G[(verb, tg)] = [f"GLOBAL {verb} {tg}."]; G.setdefault("_k", set()).add("fallback"); break
G.pop("_k", None)
blocks = {}
for verb in {v for v, _ in G}:
    arms = []
    for (gv, gt), lines in G.items():
        if gv != verb: continue
        ids = sorted(targets_by_name[gt])
        arms.append({"when": {"op": "or", "items": [NEQ("$target", i) for i in ids]},
                     "effects": [{"op": "emit", "text": t} for t in lines]})
    blocks[f"g_{verb}"] = {"params": {"target": "Target"},
        "effects": [{"op": "first_match", "arms": arms, "else": [{"op": "emit", "text": "Nothing much happens."}]}]}
CALL = lambda v: [{"op": "call", "block": f"g_{v}", "args": {"target": "$target"}}]
def is_fb(e): return e == [{"op": "emit", "text": "Nothing much happens."}]
def patch(node, verb):
    if isinstance(node, dict):
        for k in ("else",):
            if k in node and is_fb(node[k]): node[k] = CALL(verb)
        for v in node.values(): patch(v, verb)
    elif isinstance(node, list):
        for v in node: patch(v, verb)
for a in w["actions"]:
    if a["id"] in {v for v, _ in G}: patch(a["rules"], a["id"])
w["blocks"] = blocks; w["world_id"] = "rt_global"
json.dump(w, open(f"{out}/v4_global.json", "w"), separators=(",", ":"))
# expected: production order = ranked(any matching) > static local > global > fallback; use rows with flags=[]
have = {(r["verb"], r["room"], r["target"]) for r in R}
qs = []
for (gv, gt), lines in G.items():
    for room in sorted({r["room"] for r in R if r["target"] == gt}):
        if False: pass
        local = [r for r in R if r["verb"] == gv and r["room"] == room and r["target"] == gt and not r["req"]]
        exp = local[0]["lines"] if local else lines
        qs.append({"id": len(qs), "verb": gv, "target": tid(room, gt), "item": None, "flags": [], "expect": exp,
                   "why": "global-shadowed-by-local" if local else "global-fallback"})
json.dump(qs, open(f"{out}/queries_global.json", "w"))
print(len(qs), sum(q["why"] == "global-fallback" for q in qs), "fallbacks;", sum(q["why"] != "global-fallback" for q in qs), "local-wins")
