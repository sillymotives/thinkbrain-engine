#!/usr/bin/env python3
"""A small world that exercises every transaction semantic the overlay must preserve:
provisional reads, rollback after mutation, RNG (roll_int, choose_weighted) and RNG rollback,
copy_prop, int bound policies, mutable relations (many_to_one, many_to_many symmetric, clear),
becomes_true triggers, endings, and step-budget exhaustion. Evidence harness; not Core."""
import json
def lit(op, **k): d = {"op": op}; d.update(k); return d
cells = [{"id": f"cell{i}", "kind": "Cell", "props": {"name": f"Cell {i}", "n": i}} for i in range(6)]
heavy = {"op": "and", "items": [lit("prop_eq", entity="cell0", prop="flag", value=False) for _ in range(2100)]}
w = {
  "schema_version": "thinkbrain-core-exp-0", "world_id": "tx_semantics",
  "kinds": {
    "Cell": {"properties": {
      "name": {"type": "text", "max_bytes": 32, "default": ""},
      "n": {"type": "int", "default": 0, "min": 0, "max": 9, "overflow_policy": "reject", "underflow_policy": "clamp"},
      "m": {"type": "int", "default": 0, "min": 0, "max": 5, "overflow_policy": "clamp", "underflow_policy": "reject"},
      "flag": {"type": "bool", "default": False},
      "mode": {"type": "enum", "values": ["idle", "warm", "done"], "default": "idle"}}},
    "Hub": {}},
  "entities": [{"id": "hub", "kind": "Hub"}] + cells,
  "relations": {
    "link": {"from_kinds": ["Hub"], "to_kinds": ["Cell"], "cardinality": "many_to_one", "mutable": True},
    "pair": {"from_kinds": ["Cell"], "to_kinds": ["Cell"], "cardinality": "many_to_many", "symmetric": True, "mutable": True},
    "fixed": {"from_kinds": ["Cell"], "to_kinds": ["Cell"], "cardinality": "many_to_many", "mutable": False}},
  "initial_relations": [{"rel": "link", "from": "hub", "to": "cell0"},
                        {"rel": "fixed", "from": "cell0", "to": "cell1"}, {"rel": "fixed", "from": "cell2", "to": "cell3"}],
  "predicates": {"warm": {"params": {"c": "Cell"}, "expr": lit("prop_eq", entity="$c", prop="mode", value="warm")}},
  "actions": [
    {"id": "bump", "label": "Bump {$c.name}", "params": {"c": "Cell"}, "allow_when": lit("true"), "discover_when": lit("true"),
     "rules": [{"effects": [lit("adjust_int", entity="$c", prop="n", delta=1), lit("set_prop", entity="$c", prop="flag", value=True),
                            lit("emit", text="{$c.name} is now {$c.n}")]}]},
    {"id": "drain", "label": "Drain {$c.name}", "params": {"c": "Cell"}, "allow_when": lit("true"), "discover_when": lit("true"),
     "rules": [{"effects": [lit("adjust_int", entity="$c", prop="m", delta=-2), lit("emit", text="drained {$c.m}")]}]},
    {"id": "roll", "label": "Roll {$c.name}", "params": {"c": "Cell"}, "allow_when": lit("true"), "discover_when": lit("true"),
     "rules": [{"effects": [lit("roll_int", entity="$c", prop="n", min=0, max=11), lit("emit", text="rolled {$c.n}")]}]},
    {"id": "gamble", "label": "Gamble on {$c.name}", "params": {"c": "Cell"}, "allow_when": lit("true"), "discover_when": lit("true"),
     "rules": [{"effects": [lit("choose_weighted", options=[
        {"weight": 3, "effects": [lit("set_prop", entity="$c", prop="mode", value="warm"), lit("emit", text="warm")]},
        {"weight": 1, "effects": [lit("set_prop", entity="$c", prop="mode", value="done"), lit("adjust_int", entity="$c", prop="m", delta=3)]},
        {"weight": 2, "effects": [lit("roll_int", entity="$c", prop="m", min=0, max=7)]}])]}]},
    {"id": "copy", "label": "Copy", "params": {"a": "Cell", "b": "Cell"}, "allow_when": lit("entity_neq", a="$a", b="$b"), "discover_when": lit("true"),
     "rules": [{"effects": [lit("copy_prop", from_entity="$a", from_prop="n", to_entity="$b", to_prop="n"),
                            lit("adjust_int_by_prop", entity="$b", prop="m", mode="add", by_entity="$a", by_prop="n"),
                            lit("emit", text="{$b.n}/{$b.m}")]}]},
    {"id": "move", "label": "Move to {$c.name}", "params": {"c": "Cell"}, "allow_when": lit("true"), "discover_when": lit("true"),
     "rules": [{"effects": [lit("set_rel", rel="link", **{"from": "hub"}, to="$c"), lit("emit", text="hub at {$c.name}")]}]},
    {"id": "pair", "label": "Pair", "params": {"a": "Cell", "b": "Cell"}, "allow_when": lit("entity_neq", a="$a", b="$b"), "discover_when": lit("true"),
     "rules": [{"effects": [lit("set_rel", rel="pair", **{"from": "$a"}, to="$b"),
                            lit("set_prop", entity="$a", prop="flag", value=True)]}]},
    {"id": "unpair", "label": "Unpair", "params": {"a": "Cell"}, "allow_when": lit("true"), "discover_when": lit("true"),
     "rules": [{"effects": [lit("clear_rel", rel="pair", **{"from": "$a"})]}]},
    {"id": "peek", "label": "Peek", "params": {}, "allow_when": lit("true"), "discover_when": lit("true"),
     "rules": [{"effects": [lit("emit", text="hub sees {rel_target(link, hub).name}")]}]},
    {"id": "heavy", "label": "Heavy", "params": {}, "allow_when": heavy, "discover_when": lit("false"),
     "rules": [{"effects": [lit("emit", text="heavy ok")]}]},
    {"id": "reject_after", "label": "Reject after", "params": {"c": "Cell"}, "allow_when": lit("true"), "discover_when": lit("true"),
     "rules": [{"effects": [lit("set_prop", entity="$c", prop="mode", value="done"), lit("reject", code="nope", text="Not that.")]}]}],
  "triggers": [
    {"id": "warmup", "activation": "becomes_true",
     "when": {"op": "and", "items": [lit("prop_eq", entity="cell0", prop="flag", value=True), lit("prop_cmp", entity="cell0", prop="n", cmp="gte", value=3)]},
     "effects": [lit("set_prop", entity="cell1", prop="mode", value="warm"), lit("emit", text="Cell 1 warms.")]},
    {"id": "echo", "activation": "becomes_true", "when": lit("prop_eq", entity="cell1", prop="mode", value="warm"),
     "effects": [lit("adjust_int", entity="cell2", prop="m", delta=1), lit("emit", text="Echo.")]}],
  "views": [{"id": "v", "title": "V", "sections": [{"kind": "property_list", "title": "P", "entries": [
      {"entity": {"rel_target": "link", "of": "hub"}, "prop": "name", "label": "Hub at"},
      {"entity": "cell0", "prop": "n", "label": "n0"}]},
      {"kind": "entity_list", "title": "Warm", "entity_kind": "Cell", "filter": lit("call_pred", name="warm", args={"c": "$self"}), "label": "{$self.name}"}]}],
  "endings": [{"id": "all_done", "when": {"op": "and", "items": [lit("prop_eq", entity=f"cell{i}", prop="mode", value="done") for i in range(6)]}, "text": "Everything is done."}],
}
print(json.dumps(w, separators=(",", ":"), sort_keys=True))
