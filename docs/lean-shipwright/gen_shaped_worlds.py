#!/usr/bin/env python3
"""Shaped-world generator for resource-policy research (stress cases, not authored worlds).
Usage: gen_shaped_worlds.py <base-world.json> <out-dir>
Pads a valid exp-1 world to 0.5/1/2/4/8 MiB with either long prose arms or nested predicate arms."""
import copy, json, os, sys
base = json.load(open(sys.argv[1])); out = sys.argv[2]; os.makedirs(out, exist_ok=True)
NEQ = lambda a, b: {"op": "not", "item": {"op": "entity_neq", "a": a, "b": b}}
def pad(kind, target):
    w = copy.deepcopy(base); w["world_id"] = "pad_" + kind
    arms, size, i = [], len(json.dumps(w, separators=(",", ":"))), 0
    while size < target:
        if kind == "prose":
            arm = {"when": NEQ("$target", "tavern__bar"), "effects": [{"op": "emit", "text": ("Lorem ipsum %d " % i) * 20}]}
        else:
            e = NEQ("$target", "tavern__bar")
            for _ in range(4): e = {"op": "and", "items": [e, NEQ("$target", "tavern__bar")]}
            arm = {"when": e, "effects": [{"op": "emit", "text": "x%d" % i}]}
        arms.append(arm); size += len(json.dumps(arm, separators=(",", ":"))) + 1; i += 1
    w["blocks"] = {"pad": {"params": {"target": "Target"},
                           "effects": [{"op": "first_match", "arms": arms, "else": [{"op": "emit", "text": "."}]}]}}
    return w
for kind in ("prose", "pred"):
    for mb in (0.5, 1, 2, 4, 8):
        json.dump(pad(kind, int(mb * 1048576)), open(f"{out}/pad_{kind}_{mb}.json", "w"), separators=(",", ":"))
