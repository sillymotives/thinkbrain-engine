"""HOMECOMING-001: Errata data for the six BABEL-004 text-layer capabilities.

    python3 -I tools/errata/homecoming.py <story.json> <author.json> <grammar.json> \
        <out-author.json> <out-grammar.json>
    thinkbrain compile <out-author.json> --emit-core > fixtures/errata/world.json

Applies to the T4 fixtures (output of t4.py). Wording comes from the frozen story or the Python
engine's fixed responses at oracle 2a358130 (declarative_v2/lexicon.py `_slot_failure`,
engine.py `_interact` and the character-verb fallback). No game logic moves into the adapter;
the only Core-side change is a presentation-only view.

Capabilities used (docs/palimpsest/T4-TEXT-LAYER-REQUEST.md):
 1 slot spelling echo     `use` fallbacks echo the typed target ("... on desk.")
 2 section-scoped slots   carried tool (`inventory`/`Carrying`) vs tool lying in the room
                          (`help`/`Visible here`)
 3 capture-first          any verb on a present or absent character
 4 compact phrase groups  @useprep / character groups count once per rule
 5 requires_advertised    `drop {item}` falls through to "You are not carrying X."
 6 inline list titles     inventory already sets show_section_titles: false (no data change)

Python's `use` (verb errata:use_tools, arity 2, connectors on/with, direct scope
inventory_items, indirect any), in its own order:
  tool not carried: in the room -> "You need to take the NAME first."; else "There is no X here."
  target absent character -> "There is no NAME here."; target not visible -> "There is no X here."
  rules in story order (key/cabinet, loupe x3, seal and inks)
  otherwise -> "Nothing happens when you use the NAME on|with TARGET."
"""
from __future__ import annotations

import json
import sys

CARRIED = {"view": "inventory", "section": "Carrying"}
IN_ROOM = {"view": "help", "section": "Visible here"}


def main() -> None:
    story, author, grammar = (json.load(open(p)) for p in sys.argv[1:4])
    world = author["core"]
    items = {i["id"]: i["name"] for i in story["items"]}
    chars = {c["id"]: c["name"] for c in story["characters"]}
    scenery = [e["id"] for e in world["entities"] if e["kind"] == "Scenery"]
    names = {e["id"]: e.get("props", {}).get("name") for e in world["entities"]}
    by_name = {n: i for i, n in names.items() if i in scenery}

    # --- Core: presentation-only list of the room's scenery --------------------------------
    # Scenery is otherwise never in the Observation (inspect_scenery is a hidden action), so a
    # diagnostic slot could not see it. This view lists it; nothing reads it as prose.
    assert all(v["id"] != "surroundings" for v in world["views"])
    world["views"].append({"id": "surroundings", "title": "Surroundings", "sections": [
        {"kind": "entity_list", "title": "Scenery", "entity_kind": "Scenery",
         "filter": {"op": "rel_has", "rel": "scenery_at", "from": "$self",
                    "to": {"rel_target": "located_in", "of": "player"}},
         "label": "{$self.name}"}]})

    verb = next(v for v in story["verbs"] if v["id"] == "errata:use_tools")
    (pattern,) = verb["patterns"]
    assert pattern["direct_scopes"] == ["inventory_items"] and verb["aliases"] == ["use"]
    preps = pattern["connectors"]
    assert "useprep" not in grammar["phrases"]
    grammar["phrases"]["useprep"] = preps
    for c in chars:
        assert c in grammar["phrases"], c  # t4.py's character groups

    # --- the key: routes -> one scoped pattern ----------------------------------------------
    key_rule = verb["rules"][1]
    assert any(c.get("id") == "bindery_key" for c in key_rule["when"]["conditions"])
    cabinet = by_name["locked cabinet"]
    before = len(grammar["routes"])
    grammar["routes"] = [r for r in grammar["routes"] if not r["phrase"].startswith("use ")]
    assert before - len(grammar["routes"]) == 2
    grammar["patterns"].append({
        "template": "use {tool} @useprep {target}", "action_id": "unlock_cabinet",
        "slots": {"tool": {"allow": ["bindery_key"], "scope": CARRIED},
                  "target": {"allow": [cabinet]}}})

    # --- drop: only an advertised (carried) item binds --------------------------------------
    drop = [p for p in grammar["patterns"] if p["template"] == "drop {item}"]
    assert len(drop) == 1
    drop[0]["requires_advertised"] = True

    # --- use diagnostics, in Python's order --------------------------------------------------
    anything = sorted(items) + scenery + sorted(chars)
    def tool(ids, scope=CARRIED):
        return {"allow": sorted(ids), "scope": scope}
    diags = []
    rule_ids = {}
    for rule in verb["rules"][2:]:
        conds = rule["when"]["conditions"] if rule["when"]["op"] in ("all", "any") else [rule["when"]]
        flat = []
        for c in conds:
            flat += c["conditions"] if c["op"] == "any" else [c]
        tools = [c["id"] for c in flat if c["op"] == "direct_is"]
        targets = [c["id"] for c in flat if c["op"] == "indirect_is"]
        targets = [t if t in items else by_name[t] for t in targets] or anything
        assert "effects" not in rule
        diags.append({"templates": ["use {tool} @useprep {target}"],
                      "slots": {"tool": tool(tools), "target": {"allow": targets}},
                      "lines": rule["lines"]})
        rule_ids.update(dict.fromkeys(tools))
    # The fallback, for every tool no rule claims for every target (the key with anything but
    # the cabinet reaches here too). Python prints the item's name, so one rule per item.
    for item, name in items.items():
        if item in rule_ids:
            continue
        for prep in preps:
            diags.append({"templates": [f"use {{tool}} {prep} {{target}}"],
                          "slots": {"tool": tool([item]), "target": {"allow": anything}},
                          "lines": [f"Nothing happens when you use the {name} {prep} {{target}}."]})
    for c, name in chars.items():
        diags.append({"templates": [f"use {{tool}} @useprep @{c}"], "slots": {"tool": tool(items)},
                      "lines": [f"There is no {name} here."]})
    diags.append({"templates": ["use {tool} @useprep {*target}"], "slots": {"tool": tool(items)},
                  "lines": ["There is no {target} here."]})
    for item, name in items.items():
        diags.append({"templates": ["use {tool} @useprep {*target}"],
                      "slots": {"tool": tool([item], IN_ROOM)},
                      "lines": [f"You need to take the {name} first."]})
    diags.append({"templates": ["use {*tool} @useprep {*target}"],
                  "lines": ["There is no {tool} here."]})

    # --- characters: any verb (capture-first replaces the enumerated verbs) -----------------
    present = {f"Nothing interesting happens when you {{verb}} the {n}." for n in chars.values()}
    kept = []
    for d in grammar["diagnostics"]:
        if d.get("lines", [None])[0].split(" when you ")[0] == "Nothing interesting happens" \
                and "{who}" in d["templates"][0] and d["templates"][0].split()[0] != "{*verb}":
            continue  # t4.py's CHARACTER_VERBS enumeration
        kept.append(d)
    removed = len(grammar["diagnostics"]) - len(kept)
    assert removed == 18 * len(chars), removed
    capture_first = []
    for c, name in chars.items():
        capture_first.append({"templates": ["{*verb} {who}"], "slots": {"who": {"allow": [c]}},
                              "lines": [f"Nothing interesting happens when you {{verb}} the {name}."]})
        capture_first.append({"templates": [f"{{*verb}} @{c}"],
                              "lines": [f"There is no {name} here."]})
    assert len(present) == len(chars)
    # --- cross-reference: evidence the player cannot use right now -------------------------
    # Python (deductionist.py handle_command) resolves both operands, then checks access for
    # the left one before the right one. An item is accessible when carried; a record when it
    # is visible. Evidence the player can use is listed in the scene view, so a visible `{a}`
    # slot means "accessible". Groups use the lexicon's own evidence spellings, the same ones
    # the errata_compare pattern binds, so a rule here never claims an operand the pattern
    # would have accepted.
    dd = story["deductions"]
    xa = "xrefverb"
    assert xa not in grammar["phrases"]
    grammar["phrases"][xa] = dd["command_aliases"]
    ev_spell = {}
    for e in grammar["lexicon"]:
        if e["entity"].startswith("ev_"):
            ev_spell.setdefault(e["entity"], []).append(e["phrase"])
    evidence = [f"ev_{ev['id']}" for ev in dd["evidence"]]
    # In Errata every record is always accessible (no record has visible_when), and the lexicon
    # spells each item's evidence exactly one way; the rules below rely on both and fail here if
    # either stops holding. So an accessible operand is a visible `{a}`/`{b}` slot, and an
    # inaccessible one can only be an uncarried item, matched by its literal spelling (a template
    # may name at most two phrase groups).
    assert all(not r.get("visible_when") for r in story["records"]), "records must stay accessible"
    for ev in dd["evidence"]:
        assert not ev.get("inaccessible_lines") and not ev.get("access_when")
    items = [ev for ev in dd["evidence"] if ev["kind"] == "item"]
    for ev in items:
        assert len(ev_spell[f"ev_{ev['id']}"]) == 1, "one spelling per item evidence"
    assert not {"xrefconn", "xrefitem"} & set(grammar["phrases"])
    grammar["phrases"]["xrefconn"] = dd["connectors"]
    grammar["phrases"]["xrefitem"] = sorted(ev_spell[f"ev_{ev['id']}"][0] for ev in items)
    unknown = "You don't recognize '{%s}' as a piece of evidence to cross-reference."
    (usage,) = dd["usage_lines"]
    carrying = {ev["id"]: f"You aren't carrying {ev['label']} to cross-reference right now."
                for ev in items}
    xref = []
    # Python's order (deductionist.handle_command), for commands the errata_compare pattern
    # did not bind:
    # 1. An empty body, or a single word, gets the usage line.
    xref.append({"templates": [f"@{xa}"], "lines": [usage]})
    single = sorted({p for e in evidence for p in ev_spell[e] if " " not in p})
    assert "xrefsingle" not in grammar["phrases"]
    grammar["phrases"]["xrefsingle"] = single
    for alias in dd["command_aliases"]:  # one source per alias: <=128 expansions each
        xref.append({"templates": [f"{alias} @xrefsingle"], "lines": [usage]})
    # 2. Both operands recognised: the left operand's access, then the right one's.
    #    Right operand uncarried while the left is accessible (a visible {a}); these come first
    #    because they cannot match when the left operand is itself inaccessible.
    for ev in items:
        (x,) = ev_spell[f"ev_{ev['id']}"]
        xref.append({"templates": [f"@{xa} {{a}} @xrefconn {x}", f"@{xa} {{a}} {x}"],
                     "slots": {"a": {"allow": evidence}}, "lines": [carrying[ev["id"]]]})
    #    Left operand uncarried (any recognised right operand).
    for ev in items:
        (x,) = ev_spell[f"ev_{ev['id']}"]
        for alias in dd["command_aliases"]:
            xref.append({"templates": [f"{alias} {x} @xrefconn @xrefitem"], "lines": [carrying[ev["id"]]]})
        xref.append({"templates": [f"@{xa} {x} @xrefitem"], "lines": [carrying[ev["id"]]]})
        xref.append({"templates": [f"@{xa} {x} @xrefconn {{b}}", f"@{xa} {x} {{b}}"],
                     "slots": {"b": {"allow": evidence}}, "lines": [carrying[ev["id"]]]})
    # 3. Left operand recognised, right operand not (connector splits are tried first, so the
    #    named operand excludes the connector).
    for ev in items:
        (x,) = ev_spell[f"ev_{ev['id']}"]
        xref.append({"templates": [f"@{xa} {x} @xrefconn {{*rest}}", f"@{xa} {x} {{*rest}}"],
                     "lines": [unknown % "rest"]})
    xref.append({"templates": [f"@{xa} {{a}} @xrefconn {{*rest}}", f"@{xa} {{a}} {{*rest}}"],
                 "slots": {"a": {"allow": evidence}}, "lines": [unknown % "rest"]})
    # 4. Left operand not recognised, before a connector. (Without a connector Python names the
    #    first word only; no capture can match exactly one word, so that case stays unmatched.)
    xref.append({"templates": [f"@{xa} {{*lhs}} @xrefconn {{*rest}}"], "lines": [unknown % "lhs"]})

    grammar["diagnostics"] = diags + xref + kept + capture_first

    json.dump(author, open(sys.argv[4], "w"), ensure_ascii=False, indent=1)
    open(sys.argv[4], "a").write("\n")
    json.dump(grammar, open(sys.argv[5], "w"), ensure_ascii=False, indent=1)
    open(sys.argv[5], "a").write("\n")


if __name__ == "__main__":
    main()
