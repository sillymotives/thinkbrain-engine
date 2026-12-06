#!/usr/bin/env python3
"""Measurement-only generator: express the 803-row corpus as Core worlds with *existing* primitives.
No Core change, no runtime table format. Usage: gen_variants.py <repo-root> <out-dir>"""
import json, re, sys, collections
root, out = sys.argv[1], sys.argv[2]
reg = json.load(open(f"{root}/docs/last-orders/interaction-catalogue.json"))
pay = json.load(open(f"{root}/fixtures/last_orders/interaction_payload.json"))
slug = lambda s: re.sub(r"[^a-z0-9]+", "_", s.lower()).strip("_")
ROOMS = ["tavern", "root_cellar", "cave_entrance", "cave_chamber", "forest_path"]
rows = []  # unified rows in production precedence order within a verb: ranked first, then static
for r, p in zip(reg["static"], pay["static"]):
    rows.append(dict(kind="static", room=r["room"], verb=r["verb"], item=r["item"], target=r["target"],
                     req=[], lines=p["lines"], ordinal=r["ordinal"]))
for r, p in zip(reg["ranked"], pay["ranked"]):
    rows.append(dict(kind="ranked", room=r["room"], verb=r["verb"], item=r["item"], target=r["target"],
                     req=sorted(r["required"]), lines=p["lines"], ordinal=r["ordinal"]))
FLAGS = sorted({f for r in rows for f in r["req"]})
TARGETS = sorted({(r["room"], r["target"]) for r in rows})
ITEMS = sorted({r["item"] for r in rows if r["item"]})
VERBS = sorted({r["verb"] for r in rows})
ITEM_VERBS = sorted({r["verb"] for r in rows if r["item"]})
assert all((r["item"] is not None) == (r["verb"] in ITEM_VERBS) for r in rows)
tid = lambda room, tg: f"{room}__{slug(tg)}"
iid = lambda it: "i_" + slug(it)
NEQ = lambda a, b: {"op": "not", "item": {"op": "entity_neq", "a": a, "b": b}}  # a == b
def ip_bool(): return {"type": "bool", "default": False}
def kinds():
    return {"Player": {"properties": {f"f_{f}": ip_bool() for f in FLAGS}},
            "Room": {}, "Target": {}, "Item": {}}
def base_world(world_id, actions, blocks=None):
    ents = [{"id": "player", "kind": "Player"}] + [{"id": r, "kind": "Room"} for r in ROOMS]
    ents += [{"id": tid(*t), "kind": "Target"} for t in TARGETS] + [{"id": iid(i), "kind": "Item"} for i in ITEMS]
    rels = [{"rel": "located_in", "from": "player", "to": "tavern"}] + \
           [{"rel": "scenery_at", "from": tid(*t), "to": t[0]} for t in TARGETS]
    w = {"schema_version": "thinkbrain-core-exp-1", "world_id": world_id, "kinds": kinds(),
         "relations": {
            "located_in": {"from_kinds": ["Player"], "to_kinds": ["Room"], "cardinality": "many_to_one", "mutable": True},
            "scenery_at": {"from_kinds": ["Target"], "to_kinds": ["Room"], "cardinality": "many_to_one", "mutable": False}},
         "entities": ents, "initial_relations": rels, "actions": actions, "triggers": [], "views": [], "endings": []}
    if blocks is not None: w["blocks"] = blocks
    return w
def emit_lines(lines): return [{"op": "emit", "text": t} for t in lines]
FALLBACK = "Nothing much happens."
def guard(r, with_room=False, with_target=True):
    items = []
    if with_target: items.append(NEQ("$target", tid(r["room"], r["target"])))
    if r["item"]: items.append(NEQ("$item", iid(r["item"])))
    for f in r["req"]:
        items.append({"op": "prop_eq", "entity": "player", "prop": f"f_{f}", "value": True})
    return items[0] if len(items) == 1 else {"op": "and", "items": items}
def action(verb, body):
    params = {"item": "Item", "target": "Target"} if verb in ITEM_VERBS else {"target": "Target"}
    return {"id": verb, "category": "t", "label": verb, "params": params,
            "allow_when": {"op": "rel_has", "rel": "scenery_at", "from": "$target",
                           "to": {"rel_target": "located_in", "of": "player"}},
            "discover_when": {"op": "false"}, "rules": [{"effects": body}]}
def rank_sorted(rs):  # production: required-set size desc, ties by declaration order (stable)
    return sorted(rs, key=lambda r: -len(r["req"]))
def flat_body(verb):
    rs = [r for r in rows if r["verb"] == verb]
    ordered = rank_sorted([r for r in rs if r["kind"] == "ranked"]) + [r for r in rs if r["kind"] == "static"]
    arms = [{"when": guard(r), "effects": emit_lines(r["lines"])} for r in ordered]
    return [{"op": "first_match", "arms": arms, "else": [{"op": "emit", "text": FALLBACK}]}]
def tree_body(verb):
    rs = [r for r in rows if r["verb"] == verb]
    room_arms = []
    for room in ROOMS:
        rr = [r for r in rs if r["room"] == room]
        if not rr: continue
        t_arms = []
        for tg in sorted({r["target"] for r in rr}):
            tr = [r for r in rr if r["target"] == tg]
            def leaf(group):
                g = rank_sorted([r for r in group if r["kind"] == "ranked"]) + [r for r in group if r["kind"] == "static"]
                return [{"when": guard(r, with_target=False) if (r["req"] or False) else {"op": "true"},
                         "effects": emit_lines(r["lines"])} for r in g]
            if verb in ITEM_VERBS:
                i_arms = []
                for it in sorted({r["item"] for r in tr}):
                    ir = [r for r in tr if r["item"] == it]
                    i_arms.append({"when": NEQ("$item", iid(it)), "effects": [
                        {"op": "first_match", "arms": leaf(ir), "else": [{"op": "emit", "text": FALLBACK}]}]})
                inner = [{"op": "first_match", "arms": i_arms, "else": [{"op": "emit", "text": FALLBACK}]}]
            else:
                inner = [{"op": "first_match", "arms": leaf(tr), "else": [{"op": "emit", "text": FALLBACK}]}]
            t_arms.append({"when": NEQ("$target", tid(room, tg)), "effects": inner})
        room_arms.append({"when": {"op": "rel_has", "rel": "located_in", "from": "player", "to": room},
                          "effects": [{"op": "first_match", "arms": t_arms, "else": [{"op": "emit", "text": FALLBACK}]}]})
    return [{"op": "first_match", "arms": room_arms, "else": [{"op": "emit", "text": FALLBACK}]}]
worlds = {
  "v1_flat": base_world("rt_flat", [action(v, flat_body(v)) for v in VERBS]),
  "v2_tree": base_world("rt_tree", [action(v, tree_body(v)) for v in VERBS]),
}
# queries: every corpus key once, with the flags needed by the row; expect = production lines.
# Ranked rows: also verify specificity by setting ALL flags of the cell's most specific row.
qs = []
for r in rows:
    qs.append({"ordinal": r["ordinal"], "kind": r["kind"], "verb": r["verb"], "room": r["room"],
               "item": iid(r["item"]) if r["item"] else None, "target": tid(r["room"], r["target"]),
               "flags": [f"f_{f}" for f in r["req"]], "expect_row": r["ordinal"]})
json.dump(qs, open(f"{out}/queries_stub.json", "w"))
for name, w in worlds.items():
    json.dump(w, open(f"{out}/{name}.json", "w"), separators=(",", ":"))
    print(name, len(json.dumps(w, separators=(",", ":"))))
json.dump({"rows": rows, "flags": FLAGS}, open(f"{out}/rows.json", "w"))

# ---- v3: lean tree. Room level dropped (allow_when already pins target to current room);
# single-row cells collapse to bare emits; item level only when the verb takes an item.
def lean_body(verb):
    rs = [r for r in rows if r["verb"] == verb]
    t_arms = []
    for room, tg in sorted({(r["room"], r["target"]) for r in rs}):
        tr = [r for r in rs if r["room"] == room and r["target"] == tg]
        def leaf(group):
            g = rank_sorted([r for r in group if r["kind"] == "ranked"]) + [r for r in group if r["kind"] == "static"]
            if len(g) == 1 and not g[0]["req"]: return emit_lines(g[0]["lines"])
            arms = [{"when": guard(r, with_target=False), "effects": emit_lines(r["lines"])} for r in g if r["req"]]
            tail = [r for r in g if not r["req"]]
            els = emit_lines(tail[0]["lines"]) if tail else [{"op": "emit", "text": FALLBACK}]
            return [{"op": "first_match", "arms": arms, "else": els}]
        if verb in ITEM_VERBS:
            i_arms = [{"when": NEQ("$item", iid(it)), "effects": leaf([r for r in tr if r["item"] == it])}
                      for it in sorted({r["item"] for r in tr})]
            inner = [{"op": "first_match", "arms": i_arms, "else": [{"op": "emit", "text": FALLBACK}]}]
        else: inner = leaf(tr)
        t_arms.append({"when": NEQ("$target", tid(room, tg)), "effects": inner})
    return [{"op": "first_match", "arms": t_arms, "else": [{"op": "emit", "text": FALLBACK}]}]
w3 = base_world("rt_lean", [action(v, lean_body(v)) for v in VERBS])
json.dump(w3, open(f"{out}/v3_lean.json", "w"), separators=(",", ":"))
print("v3_lean", len(json.dumps(w3, separators=(",", ":"))))
