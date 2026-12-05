#!/usr/bin/env python3
"""Generate the exp-1 platform-proof probe world and event script (test-only overlay)."""
import json, os
I64MIN, I64MAX = -(1 << 63), (1 << 63) - 1
CHAIN = 7  # chain1..chain7 then leaf; adjusted to the profile's depth limit
def ip(default, lo=I64MIN, hi=I64MAX, pol="clamp"):
    return {"type": "int", "default": default, "min": lo, "max": hi,
            "overflow_policy": pol, "underflow_policy": pol}
def sel(idx, texts): return {"op": "emit", "select": {"index": idx, "texts": texts}}
N = {"prop": {"entity": "hero", "prop": "n"}}
def i(v): return {"int": v}
blocks = {
  "leaf": {"params": {"x": "Actor"}, "effects": [
    sel({"rem": [{"prop": {"entity": "$x", "prop": "n"}}, i(3)]},
        ["leaf: zero {$x.n}", "leaf: one {$x.n}", "leaf: two {$x.n}"])]},
  "boom": {"params": {"x": "Actor"}, "effects": [
    sel({"sub": [{"prop": {"entity": "$x", "prop": "zero"}}, i(1)]}, ["unreachable"])]},
}
for k in range(CHAIN, 0, -1):
    nxt = "leaf" if k == CHAIN else f"chain{k+1}"
    blocks[f"chain{k}"] = {"params": {"x": "Actor"}, "effects": [
        {"op": "call", "block": nxt, "args": {"x": "$x"}}]}
world = {
  "schema_version": "thinkbrain-core-exp-1", "world_id": "m3_exp1_platform_probe",
  "kinds": {"Actor": {"properties": {
      "n": ip(0, 0, 1000), "zero": ip(0, 0, 10), "mark": ip(0, 0, 100),
      "lo": ip(I64MIN), "hi": ip(I64MAX), "flag": {"type": "bool", "default": False}}}},
  "relations": {},
  "entities": [{"id": "hero", "kind": "Actor"}, {"id": "foil", "kind": "Actor"}],
  "initial_relations": [],
  "blocks": blocks,
  "actions": [
    {"id": "tick", "category": "t", "label": "Tick", "params": {}, "allow_when": {"op": "true"},
     "discover_when": {"op": "true"}, "rules": [{"effects": [
       {"op": "adjust_int", "entity": "hero", "prop": "n", "delta": 1},
       {"op": "call", "block": "chain1", "args": {"x": "hero"}},
       {"op": "first_match", "arms": [
         {"when": {"op": "prop_eq", "entity": "hero", "prop": "n", "value": 3},
          "effects": [{"op": "emit", "text": "arm: three"}]},
         {"when": {"op": "prop_eq", "entity": "hero", "prop": "n", "value": 5},
          "effects": [{"op": "emit", "text": "arm: five"}]}],
        "else": [{"op": "emit", "text": "arm: else {hero.n}"}]}]}]},
    {"id": "edge_rem_min", "category": "t", "label": "Euclid", "params": {},
     "allow_when": {"op": "true"}, "discover_when": {"op": "true"}, "rules": [{"effects": [
       sel({"rem": [{"prop": {"entity": "hero", "prop": "lo"}}, i(3)]},
           ["min mod3 = 0", "min mod3 = 1", "min mod3 = 2"])]}]},
    {"id": "edge_sub_ok", "category": "t", "label": "Max minus", "params": {},
     "allow_when": {"op": "true"}, "discover_when": {"op": "true"}, "rules": [{"effects": [
       sel({"sub": [{"prop": {"entity": "hero", "prop": "hi"}}, i(I64MAX - 1)]},
           ["max-(max-1) = 0", "max-(max-1) = 1", "max-(max-1) = 2"])]}]},
    {"id": "edge_sub_overflow", "category": "t", "label": "Overflow", "params": {},
     "allow_when": {"op": "true"}, "discover_when": {"op": "true"}, "rules": [{"effects": [
       {"op": "set_prop", "entity": "hero", "prop": "flag", "value": True},
       sel({"sub": [{"prop": {"entity": "hero", "prop": "lo"}}, i(1)]}, ["unreachable"])]}]},
    {"id": "edge_rem_zero", "category": "t", "label": "Div zero", "params": {},
     "allow_when": {"op": "true"}, "discover_when": {"op": "true"}, "rules": [{"effects": [
       {"op": "set_prop", "entity": "hero", "prop": "mark", "value": 7},
       sel({"rem": [N, {"sub": [N, N]}]}, ["unreachable"])]}]},
    {"id": "edge_index_range", "category": "t", "label": "Index", "params": {},
     "allow_when": {"op": "true"}, "discover_when": {"op": "true"}, "rules": [{"effects": [
       {"op": "set_prop", "entity": "hero", "prop": "flag", "value": True},
       {"op": "call", "block": "boom", "args": {"x": "foil"}}]}]},
    {"id": "roll", "category": "t", "label": "Roll", "params": {}, "allow_when": {"op": "true"},
     "discover_when": {"op": "true"}, "rules": [{"effects": [
       {"op": "choose_weighted", "options": [
         {"weight": 1, "effects": [{"op": "emit", "text": "roll: a"}]},
         {"weight": 2, "effects": [{"op": "emit", "text": "roll: b"},
                                    {"op": "adjust_int", "entity": "foil", "prop": "mark", "delta": 1}]},
         {"weight": 3, "effects": [{"op": "call", "block": "leaf", "args": {"x": "foil"}}]}]}]}]},
  ],
  "triggers": [], "views": [], "endings": []
}
# Additional architecture-width cases: exact large literal, MIN rem 6, and a
# dynamic 2^32 index that must not wrap to zero on wasm32/armv7.
world["actions"].extend([
 {
  "id": "edge_rem_large",
  "category": "t",
  "label": "Large exact remainder",
  "params": {},
  "allow_when": {
   "op": "true"
  },
  "discover_when": {
   "op": "true"
  },
  "rules": [
   {
    "effects": [
     {
      "op": "emit",
      "select": {
       "index": {
        "rem": [
         {
          "int": "9007199254740993"
         },
         {
          "int": 6
         }
        ]
       },
       "texts": [
        "large mod6 = 0",
        "large mod6 = 1",
        "large mod6 = 2",
        "large mod6 = 3",
        "large mod6 = 4",
        "large mod6 = 5"
       ]
      }
     }
    ]
   }
  ]
 },
 {
  "id": "edge_rem_min6",
  "category": "t",
  "label": "Minimum remainder six",
  "params": {},
  "allow_when": {
   "op": "true"
  },
  "discover_when": {
   "op": "true"
  },
  "rules": [
   {
    "effects": [
     {
      "op": "emit",
      "select": {
       "index": {
        "rem": [
         {
          "prop": {
           "entity": "hero",
           "prop": "lo"
          }
         },
         {
          "int": 6
         }
        ]
       },
       "texts": [
        "min mod6 = 0",
        "min mod6 = 1",
        "min mod6 = 2",
        "min mod6 = 3",
        "min mod6 = 4",
        "min mod6 = 5"
       ]
      }
     }
    ]
   }
  ]
 },
 {
  "id": "edge_index_wide",
  "category": "t",
  "label": "Wide index",
  "params": {},
  "allow_when": {
   "op": "true"
  },
  "discover_when": {
   "op": "true"
  },
  "rules": [
   {
    "effects": [
     {
      "op": "set_prop",
      "entity": "hero",
      "prop": "flag",
      "value": True
     },
     {
      "op": "emit",
      "select": {
       "index": {
        "sub": [
         {
          "prop": {
           "entity": "hero",
           "prop": "zero"
          }
         },
         {
          "int": -4294967296
         }
        ]
       },
       "texts": [
        "unreachable"
       ]
      }
     }
    ]
   }
  ]
 }
])
def ev(a): return {"kind": "player_action", "action_id": a, "bindings": {}}
script = (["tick"] * 4 + ["edge_rem_min", "edge_sub_ok", "roll", "roll", "edge_sub_overflow",
          "edge_rem_zero", "edge_index_range", "tick", "tick", "roll", "roll", "roll", "tick",
          "edge_rem_large", "edge_rem_min6", "edge_index_wide"])
d = os.path.dirname(os.path.abspath(__file__))
json.dump(world, open(os.path.join(d, "world.json"), "w"), indent=1, sort_keys=True)
json.dump([ev(a) for a in script], open(os.path.join(d, "events.json"), "w"), indent=1)
open(os.path.join(d, "expect.txt"), "w").write(
    "\n".join("R" if a in ("edge_sub_overflow", "edge_rem_zero", "edge_index_range", "edge_index_wide") else "C" for a in script) + "\n")
