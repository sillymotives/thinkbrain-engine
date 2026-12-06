#!/usr/bin/env python3
"""Athenaeum stage-1 world generator (evidence harness; NOT part of Core).

Usage: gen_athenaeum.py <variant> <N>   -> writes a thinkbrain-core-exp-1 world to stdout.

Variants (identical content; they differ only in HOW the reader retrieves):
  direct  : retrieval by stable id only (`consult`, discover_when=false); the view reads the focus entry.
  scoped  : direct + advertised `follow`/`up` actions whose candidates are scoped by relation.
  scan    : direct + a view entity_list that filters ALL concepts for those related to the focus.
  cast    : direct, but each concept also carries a ~400-byte immutable `history` and two MUTABLE
            properties (`location`, `mood`); `consult` writes them for the one entity consulted.
            Models a character whose name/history never change while location/disposition do.
Content: N immutable Concept entities (title, field), a `broader` tree (fan-out 4) and two
symmetric `related` links per concept, plus one Reader whose only mutable state is `focus`.
Everything is deterministic and derived from the index only.
"""
import json, sys

FIELDS = ["physics", "biology", "chemistry", "maths", "earth", "history"]

def cid(i): return f"c{i:04d}"

def focus_ref(): return {"rel_target": "focus", "of": "reader"}

def build(variant, n):
    concepts = []
    for i in range(n):
        concepts.append({"id": cid(i), "kind": "Concept",
                         "props": dict({"title": f"Concept {i:04d}", "field": FIELDS[i % len(FIELDS)]},
                                       **({"history": (f"Background of {i:04d}. " * 24)[:400]} if variant == "cast" else {}))})
    entities = [{"id": "reader", "kind": "Reader"}] + concepts
    init = []
    for i in range(1, n):
        init.append({"rel": "broader", "from": cid(i), "to": cid((i - 1) // 4)})
    seen = set()
    for i in range(n):
        for j in ((i * 7 + 3) % n, (i * 13 + 5) % n):
            if j != i and (min(i, j), max(i, j)) not in seen:
                seen.add((min(i, j), max(i, j)))
                init.append({"rel": "related", "from": cid(min(i, j)), "to": cid(max(i, j))})
    init.append({"rel": "focus", "from": "reader", "to": cid(0)})

    consult0 = {
        "id": "consult", "category": "consult", "label": "Consult {$concept.title}",
        "params": {"concept": "Concept"},
        "allow_when": {"op": "true"}, "discover_when": {"op": "false"},
        "rules": [{"effects": [
            {"op": "set_rel", "rel": "focus", "from": "reader", "to": "$concept"},
            {"op": "emit", "text": "You consult {$concept.title} ({$concept.field})."}]}],
    }
    consult = consult0
    if variant == "cast":
        consult = json.loads(json.dumps(consult0))
        consult["rules"][0]["effects"] = [
            {"op": "set_rel", "rel": "focus", "from": "reader", "to": "$concept"},
            {"op": "adjust_int", "entity": "$concept", "prop": "mood", "delta": 1},
            {"op": "set_prop", "entity": "$concept", "prop": "location", "value": "market"},
            {"op": "emit", "text": "You consult {$concept.title} ({$concept.field}) at {$concept.location}."}]
    actions = [consult]
    if variant == "scoped":
        actions.append({
            "id": "follow", "category": "follow", "label": "Follow to {$c.title}",
            "params": {"c": {"kind": "Concept", "scope": {"op": "rel_to", "rel": "related", "target": focus_ref()}}},
            "allow_when": {"op": "true"}, "discover_when": {"op": "true"},
            "rules": [{"effects": [{"op": "set_rel", "rel": "focus", "from": "reader", "to": "$c"}]}]})
        actions.append({
            "id": "up", "category": "up", "label": "Up to {$p.title}",
            "params": {"p": {"kind": "Concept", "scope": {"op": "rel_from", "rel": "broader", "source": focus_ref()}}},
            "allow_when": {"op": "true"}, "discover_when": {"op": "true"},
            "rules": [{"effects": [{"op": "set_rel", "rel": "focus", "from": "reader", "to": "$p"}]}]})
    sections = [{"kind": "property_list", "title": "Entry", "entries": [
        {"entity": focus_ref(), "prop": "title", "label": "Title"},
        {"entity": focus_ref(), "prop": "field", "label": "Field"}]}]
    if variant == "scan":
        sections.append({"kind": "entity_list", "title": "Related", "entity_kind": "Concept",
                         "filter": {"op": "rel_has", "rel": "related", "from": "$self", "to": focus_ref()},
                         "label": "{$self.title}"})
    world = {
        "schema_version": "thinkbrain-core-exp-1",
        "world_id": f"athenaeum_{variant}_{n}",
        "kinds": {
            "Concept": {"properties": {
                "title": {"type": "text", "max_bytes": 48, "default": ""},
                "field": {"type": "enum", "values": FIELDS, "default": "physics"},
                **({"history": {"type": "text", "max_bytes": 512, "default": ""},
                    "location": {"type": "enum", "values": ["home", "market", "road"], "default": "home"},
                    "mood": {"type": "int", "default": 0, "min": 0, "max": 9, "overflow_policy": "clamp", "underflow_policy": "clamp"}}
                   if variant == "cast" else {})}},
            "Reader": {}},
        "entities": entities,
        "relations": {
            "broader": {"from_kinds": ["Concept"], "to_kinds": ["Concept"], "cardinality": "many_to_one", "mutable": False},
            "related": {"from_kinds": ["Concept"], "to_kinds": ["Concept"], "cardinality": "many_to_many", "symmetric": True, "mutable": False},
            "focus": {"from_kinds": ["Reader"], "to_kinds": ["Concept"], "cardinality": "many_to_one", "mutable": True}},
        "initial_relations": init,
        "actions": actions,
        "views": [{"id": "reading", "title": "Reading", "sections": sections}],
    }
    return world

if __name__ == "__main__":
    v, n = sys.argv[1], int(sys.argv[2])
    assert v in ("direct", "scoped", "scan", "cast")
    json.dump(build(v, n), sys.stdout, separators=(",", ":"), sort_keys=True)
