#!/usr/bin/env python3
"""Independent check (no register helpers): import the pinned production modules read-only, take the
EFFECTIVE merged tables, and compare keys, order and prose with the recovered payload+register."""
import sys, json, hashlib, collections
prod, lo = sys.argv[1], sys.argv[2]
sys.path.insert(0, prod)
import game.interactions as I
reg = json.load(open(f"{lo}/docs/last-orders/interaction-catalogue.json"))
pay = json.load(open(f"{lo}/fixtures/last_orders/interaction_payload.json"))
out = {}
# --- static: effective dict order == ordinal order; key = (verb,item,target,room)
eff = list(I.STATIC_INTERACTIONS.items())
assert len(eff) == len(reg["static"]) == len(pay["static"]) == 654
bad = 0
for o, ((v, it, tg, rm), lines) in enumerate(eff):
    r, p = reg["static"][o], pay["static"][o]
    assert r["ordinal"] == p["ordinal"] == o
    if [r["verb"], r["item"], r["target"], r["room"]] != [v, it, tg, rm] or list(lines) != p["lines"]:
        bad += 1
assert bad == 0, f"static mismatches: {bad}"
out["static_rows"] = len(eff); out["static_global_room_none"] = sum(1 for k in I.STATIC_INTERACTIONS if k[3] is None)
# --- ranked: three effective dicts; payload ordinals follow register order (record the mapping)
tabs = {"TAVERN_STATE_INTERACTIONS": I.TAVERN_STATE_INTERACTIONS,
        "BEAST_STATE_INTERACTIONS": I.BEAST_STATE_INTERACTIONS,
        "RAIDER_STATE_INTERACTIONS": I.RAIDER_STATE_INTERACTIONS}
flat = []
for name, t in tabs.items():
    for (req, v, it, tg), lines in t.items():
        flat.append((name, sorted(req), v, it, tg, list(lines)))
assert len(flat) == len(reg["ranked"]) == len(pay["ranked"]) == 149
eff_index = {}
for name, t in tabs.items():
    for pos, ((req, v, it, tg), lines) in enumerate(t.items()):
        k = (name, tuple(sorted(req)), v, it, tg)
        assert k not in eff_index
        eff_index[k] = (pos, list(lines))
seen = collections.defaultdict(list)
for r, p in zip(reg["ranked"], pay["ranked"]):
    k = None
    cands = [(n, tuple(r["required"]), r["verb"], r["item"], r["target"]) for n in tabs]
    hits = [c for c in cands if c in eff_index]
    assert len(hits) == 1, ("ambiguous or missing effective row", r["ordinal"], hits)
    k = hits[0]
    pos, lines_ = eff_index[k]
    assert p["lines"] == lines_, ("prose differs", r["ordinal"])
    seen[k[0]].append(pos)
for name, t in tabs.items():
    assert seen[name] == list(range(len(t))), ("order differs", name)   # register order == dict insertion order per table
out["ranked_rows"] = len(flat)
out["ranked_tables"] = {n: len(t) for n, t in tabs.items()}
lines = [l for p in pay["static"] + pay["ranked"] for l in p["lines"]]
out["prose_lines"] = len(lines)
out["payload_bytes_json"] = len(open(f"{lo}/fixtures/last_orders/interaction_payload.json", "rb").read())
out["unique_texts"] = len(set(lines))
out["prose_utf8_bytes"] = sum(len(l.encode()) for l in lines)
out["distinct_response_tuples"] = len({tuple(p["lines"]) for p in pay["static"] + pay["ranked"]})
print(json.dumps(out, indent=1))
