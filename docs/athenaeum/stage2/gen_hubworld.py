#!/usr/bin/env python3
"""Hub world: one entity linked to many entities of ANOTHER kind (the mixed-kind hub case from the
GEM-004 review), plus a relation used only inside an `and` scope. Evidence harness; not Core."""
import json
def L(op, **k): d = {"op": op}; d.update(k); return d
NA, NB = 50, 120
a = lambda i: f"a{i:03d}"; b = lambda i: f"b{i:03d}"
init = [{"rel": "link", "from": a(0), "to": b(i)} for i in range(0, NB, 3)]
init += [{"rel": "link", "from": a(0), "to": a(i)} for i in range(1, 11)]
init += [{"rel": "link", "from": a(i), "to": a(0)} for i in range(30, 38)]
init += [{"rel": "tag", "from": a(i), "to": b((i * 3) % NB)} for i in range(NA)]
def act(id, params, label, disc=True):
    return {"id": id, "label": label, "params": params, "allow_when": L("true"),
            "discover_when": L("true") if disc else L("false"), "rules": [{"effects": [L("emit", text=label)]}]}
acts = [
  act("linked_a", {"c": {"kind": "A", "scope": {"op": "rel_from", "rel": "link", "source": a(0)}}}, "LinkedA {$c.name}"),
  act("linked_b", {"x": {"kind": "B", "scope": {"op": "rel_from", "rel": "link", "source": a(0)}}}, "LinkedB {$x.name}", False),
  act("linkers", {"c": {"kind": "A", "scope": {"op": "rel_to", "rel": "link", "target": a(0)}}}, "Linkers {$c.name}"),
  act("and_only", {"c": {"kind": "A", "scope": {"op": "and", "items": [
      {"op": "rel_to", "rel": "link", "target": a(0)}, {"op": "prop_eq", "prop": "tag", "value": "even"}]}}}, "AndOnly {$c.name}"),
]
secs = [{"kind": "entity_list", "title": "hub_a", "entity_kind": "A",
         "filter": L("rel_has", rel="link", **{"from": a(0)}, to="$self"), "label": "{$self.name}"},
        {"kind": "entity_list", "title": "hub_b", "entity_kind": "B",
         "filter": L("rel_has", rel="link", **{"from": a(0)}, to="$self"), "label": "{$self.name}"}]
w = {"schema_version": "thinkbrain-core-exp-0", "world_id": "hub_semantics",
  "kinds": {"Reader": {}, "A": {"properties": {"name": {"type": "text", "max_bytes": 16, "default": ""}, "tag": {"type": "enum", "values": ["even", "odd"], "default": "even"}}},
            "B": {"properties": {"name": {"type": "text", "max_bytes": 16, "default": ""}}}},
  "entities": [{"id": "reader", "kind": "Reader"}] + [{"id": a(i), "kind": "A", "props": {"name": f"A{i}", "tag": "even" if i % 2 == 0 else "odd"}} for i in range(NA)]
              + [{"id": b(i), "kind": "B", "props": {"name": f"B{i}"}} for i in range(NB)],
  "relations": {
    "link": {"from_kinds": ["A"], "to_kinds": ["A", "B"], "cardinality": "many_to_many", "mutable": False},
    "tag": {"from_kinds": ["A"], "to_kinds": ["B"], "cardinality": "many_to_many", "mutable": False}},
  "initial_relations": init, "actions": acts, "views": [{"id": "v", "title": "V", "sections": secs}]}
print(json.dumps(w, separators=(",", ":"), sort_keys=True))
