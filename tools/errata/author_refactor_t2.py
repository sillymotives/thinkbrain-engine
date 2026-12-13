"""PALIMPSEST-002 T2: replace generated repetition in Errata's author document with data.

    python3 -I tools/errata/author_refactor_t2.py fixtures/errata/author.json > /tmp/author.json

One-off and behaviour-preserving (checked by the differential runner and the test suites):
  * arrival: room name and description come from the room's own properties; the item listing
    is one shared pass in a fixed order (items that start in the room first, then the rest,
    each in entity order), using a new immutable `starts_in` relation; presence comes from
    `character_at`. Only genuinely room-specific state lines stay per room.
  * inspect_scenery: plain descriptions move onto the scenery entities as `description`;
    one rule prints `{$target.description}` after the state-dependent rules.
Every assumption is asserted before rewriting; the script aborts rather than guess.
"""
from __future__ import annotations

import json
import sys

HERE = {"rel_target": "located_in", "of": "player"}


def at(rel: str, a: str) -> dict:
    return {"op": "rel_has", "rel": rel, "from": a, "to": HERE}


def emit(text: str) -> dict:
    return {"op": "emit", "text": text}


def is_listing(e: dict) -> bool:
    return (
        e["op"] == "first_match"
        and len(e["arms"]) == 1
        and e["arms"][0]["when"].get("rel") == "contained_in"
    )


def main() -> None:
    doc = json.load(open(sys.argv[1]))
    core = doc["core"]
    ents = {e["id"]: e for e in core["entities"]}
    items = [e["id"] for e in core["entities"] if e["kind"] == "Item"]
    chars = [e["id"] for e in core["entities"] if e["kind"] == "Character"]
    start = {r["from"]: r["to"] for r in core["initial_relations"] if r["rel"] == "contained_in"}

    # ---- arrival ----------------------------------------------------------------
    arrival = core["blocks"]["arrival"]
    assert arrival["params"] == {} and len(arrival["effects"]) == 1
    arms = arrival["effects"][0]["arms"]
    state_arms = []
    for arm in arms:
        when = arm["when"]
        assert when == {"op": "rel_has", "rel": "located_in", "from": "player", "to": when["to"]}
        room = when["to"]
        props = ents[room]["props"]
        effs = arm["effects"]
        assert effs[0] == emit(props["name"]) and effs[1] == emit(props["description"]), room
        rest = effs[2:]
        listing = [e for e in rest if is_listing(e)]
        order = [e["arms"][0]["when"]["from"] for e in listing]
        assert order == [i for i in items if start.get(i) == room] + [i for i in items if start.get(i) != room], room
        for e in listing:
            i = e["arms"][0]["when"]["from"]
            assert e["arms"][0]["effects"] == [emit(f"You see: {ents[i]['props']['name']}.")], i
        first = rest.index(listing[0])
        assert rest[first : first + len(listing)] == listing, f"{room}: listing not contiguous"
        before, after = rest[:first], rest[first + len(listing) :]
        present = [c for c in chars if {"rel": "character_at", "from": c, "to": room} in core["initial_relations"]]
        assert after == [emit(f"Present: {ents[c]['props']['name']}.") for c in present], room
        if before:
            state_arms.append({"when": when, "effects": before})

    listing = []
    for home_first in (True, False):
        for i in items:
            here = at("contained_in", i)
            if i in start:
                home = at("starts_in", i)
                cond = {"op": "and", "items": [here, home if home_first else {"op": "not", "item": home}]}
            elif home_first:
                continue
            else:
                cond = here
            listing.append({"op": "first_match", "arms": [
                {"when": cond, "effects": [emit(f"You see: {{{i}.name}}.")]}
            ]})
    presence = [
        {"op": "first_match", "arms": [
            {"when": at("character_at", c), "effects": [emit(f"Present: {{{c}.name}}.")]}
        ]}
        for c in chars
    ]
    core["blocks"]["arrival"] = {"params": {}, "effects": [
        emit("{rel_target(located_in, player).name}"),
        emit("{rel_target(located_in, player).description}"),
        {"op": "first_match", "arms": state_arms},
        *listing,
        *presence,
    ]}
    core["relations"]["starts_in"] = {
        "from_kinds": ["Item"], "to_kinds": ["Room"], "cardinality": "many_to_one", "mutable": False,
    }
    for i in items:
        if i in start:
            core["initial_relations"].append({"rel": "starts_in", "from": i, "to": start[i]})

    # ---- inspect_scenery ---------------------------------------------------------
    action = next(a for a in core["actions"] if a["id"] == "inspect_scenery")
    kept = []
    for rule in action["rules"]:
        w = rule["when"]
        assert w["op"] == "not" and w["item"]["op"] == "entity_neq" and w["item"]["a"] == "$target"
        target = w["item"]["b"]
        if [e["op"] for e in rule["effects"]] == ["emit"]:
            text = rule["effects"][0]["text"]
            assert "{" not in text and "}" not in text and "description" not in ents[target]["props"]
            ents[target]["props"]["description"] = text
        else:
            kept.append(rule)
    core["kinds"]["Scenery"]["properties"]["description"] = {"type": "text", "default": "", "max_bytes": 1024}
    action["rules"] = kept + [{"when": {"op": "true"}, "effects": [emit("{$target.description}")]}]

    json.dump(doc, sys.stdout, indent=1, ensure_ascii=False)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
