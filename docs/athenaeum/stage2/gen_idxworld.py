#!/usr/bin/env python3
"""World that exercises every index fast-path shape and its fallbacks (evidence harness; not Core):
RelTo/RelFrom over a non-symmetric many_to_one, a symmetric many_to_many and a many_to_many between
kinds; a scope that references another parameter; an unresolvable anchor; a mutable-relation scope
(must fall back to the scan); an `and` scope (fallback); and entity_list filters in both directions."""
import json, sys
def L(op, **k): d = {"op": op}; d.update(k); return d
NA, NB = 40, 12
a = lambda i: f"a{i:03d}"
b = lambda i: f"b{i:03d}"
focus = {"rel_target": "at", "of": "reader"}
init = [{"rel": "at", "from": "reader", "to": a(0)}]
for i in range(1, NA): init.append({"rel": "parent", "from": a(i), "to": a((i - 1) // 3)})
seen = set()
for i in range(NA):
    for j in ((i * 5 + 1) % NA, (i * 11 + 7) % NA):
        if i != j and (min(i, j), max(i, j)) not in seen:
            seen.add((min(i, j), max(i, j))); init.append({"rel": "peer", "from": a(min(i, j)), "to": a(max(i, j))})
for i in range(NA):
    for j in ((i * 3) % NB, (i * 7 + 2) % NB):
        init.append({"rel": "owns", "from": a(i), "to": b(j)})
for i in range(NA):
    init.append({"rel": "link", "from": a(i), "to": a((i * 2 + 1) % NA)})
    init.append({"rel": "link", "from": a(i), "to": b((i * 5) % NB)})
def act(id, params, label, extra=None):
    d = {"id": id, "label": label, "params": params, "allow_when": L("true"), "discover_when": L("true"),
         "rules": [{"effects": [L("emit", text=label)]}]}
    return d
acts = [
  {**act("goto", {"c": "A"}, "Go to {$c.name}"), "discover_when": L("false"), "rules": [{"effects": [L("set_rel", rel="at", **{"from": "reader"}, to="$c")]}]},
  act("children", {"c": {"kind": "A", "scope": {"op": "rel_to", "rel": "parent", "target": focus}}}, "Child {$c.name}"),
  act("up", {"c": {"kind": "A", "scope": {"op": "rel_from", "rel": "parent", "source": focus}}}, "Parent {$c.name}"),
  act("peers_from", {"c": {"kind": "A", "scope": {"op": "rel_from", "rel": "peer", "source": focus}}}, "PeerF {$c.name}"),
  act("peers_to", {"c": {"kind": "A", "scope": {"op": "rel_to", "rel": "peer", "target": focus}}}, "PeerT {$c.name}"),
  act("owned", {"x": {"kind": "B", "scope": {"op": "rel_from", "rel": "owns", "source": focus}}}, "Owned {$x.name}"),
  act("owners", {"c": {"kind": "A", "scope": {"op": "rel_to", "rel": "owns", "target": "b003"}}}, "Owner {$c.name}"),
  act("pair", {"c": {"kind": "A", "scope": {"op": "rel_to", "rel": "peer", "target": focus}},
               "x": {"kind": "B", "scope": {"op": "rel_from", "rel": "owns", "source": "$c"}}}, "Pair {$c.name}/{$x.name}"),
  act("self_scope_param", {"c": {"kind": "A", "scope": {"op": "rel_to", "rel": "parent", "target": "a001"}}}, "Under a001 {$c.name}"),
  act("mutable_scope", {"c": {"kind": "A", "scope": {"op": "rel_from", "rel": "at", "source": "reader"}}}, "Mutable {$c.name}"),
  act("and_scope", {"c": {"kind": "A", "scope": {"op": "and", "items": [
      {"op": "rel_to", "rel": "peer", "target": focus}, {"op": "prop_eq", "prop": "tag", "value": "even"}]}}}, "And {$c.name}"),
  act("linked_a", {"c": {"kind": "A", "scope": {"op": "rel_from", "rel": "link", "source": focus}}}, "LinkedA {$c.name}"),
  act("linked_b", {"x": {"kind": "B", "scope": {"op": "rel_from", "rel": "link", "source": focus}}}, "LinkedB {$x.name}"),
  act("linkers_a", {"c": {"kind": "A", "scope": {"op": "rel_to", "rel": "link", "target": "a005"}}}, "LinkersA {$c.name}"),
  act("no_anchor", {"c": {"kind": "A", "scope": {"op": "rel_to", "rel": "parent", "target": {"rel_target": "parent", "of": "a000"}}}}, "NoAnchor {$c.name}"),
]
secs = [{"kind": "entity_list", "title": t, "entity_kind": k, "filter": f, "label": "{$self.name}"} for t, k, f in [
  ("kids", "A", L("rel_has", rel="parent", **{"from": "$self"}, to=focus)),
  ("parent", "A", L("rel_has", rel="parent", **{"from": focus}, to="$self")),
  ("peers_a", "A", L("rel_has", rel="peer", **{"from": "$self"}, to=focus)),
  ("peers_b", "A", L("rel_has", rel="peer", **{"from": focus}, to="$self")),
  ("linked_b", "B", L("rel_has", rel="link", **{"from": focus}, to="$self")),
  ("linked_a", "A", L("rel_has", rel="link", **{"from": focus}, to="$self")),
  ("owned", "B", L("rel_has", rel="owns", **{"from": focus}, to="$self")),
  ("owners3", "A", L("rel_has", rel="owns", **{"from": "$self"}, to="b003")),
  ("mutable", "A", L("rel_has", rel="at", **{"from": "reader"}, to="$self")),
  ("no_anchor", "A", L("rel_has", rel="parent", **{"from": "$self"}, to={"rel_target": "parent", "of": "a000"})),
]]
w = {
  "schema_version": "thinkbrain-core-exp-0", "world_id": "index_semantics",
  "kinds": {"A": {"properties": {"name": {"type": "text", "max_bytes": 16, "default": ""}, "tag": {"type": "enum", "values": ["even", "odd"], "default": "even"}}},
            "B": {"properties": {"name": {"type": "text", "max_bytes": 16, "default": ""}}}, "Reader": {}},
  "entities": [{"id": "reader", "kind": "Reader"}] + [{"id": a(i), "kind": "A", "props": {"name": f"A{i}", "tag": "even" if i % 2 == 0 else "odd"}} for i in range(NA)]
              + [{"id": b(i), "kind": "B", "props": {"name": f"B{i}"}} for i in range(NB)],
  "relations": {
    "parent": {"from_kinds": ["A"], "to_kinds": ["A"], "cardinality": "many_to_one", "mutable": False},
    "peer": {"from_kinds": ["A"], "to_kinds": ["A"], "cardinality": "many_to_many", "symmetric": True, "mutable": False},
    "owns": {"from_kinds": ["A"], "to_kinds": ["B"], "cardinality": "many_to_many", "mutable": False},
    "link": {"from_kinds": ["A"], "to_kinds": ["A", "B"], "cardinality": "many_to_many", "mutable": False},
    "at": {"from_kinds": ["Reader"], "to_kinds": ["A"], "cardinality": "many_to_one", "mutable": True}},
  "initial_relations": init, "actions": acts,
  "views": [{"id": "v", "title": "V", "sections": secs}],
}
print(json.dumps(w, separators=(",", ":"), sort_keys=True))
