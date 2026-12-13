"""PALIMPSEST-002 T3: Errata's record views and discard-all through the record_desk preset.

    python3 -I tools/errata/author_t3.py <oracle story.json> fixtures/errata/author.json > /tmp/author.json

Adds Python's record descriptions, value labels and effect summaries to the five record
presets, adds a `record_desk` preset owning the `ledger`, `records` (inspection), `diff` and
`pending` views plus `desk_discard_all`, removes the previously generated raw `ledger` and
`diff` views, and adds a raw `help` view mirroring Python's contextual help. Python diff sections become Core text sections: a group's members become ordered
variants (first match wins), and `show_title` becomes the section title. Asserts its inputs.
"""
from __future__ import annotations

import json
import re
import sys

REC = re.compile(r"^REC-(\d{3})$")


def state(rid: str) -> str:
    return "rec" + REC.match(rid).group(1) + "_record"


def cond(c: dict) -> dict:
    op = c["op"]
    if op == "not":
        return {"op": "not", "item": cond(c["condition"])}
    if op == "all":
        return {"op": "and", "items": [cond(x) for x in c["conditions"]]}
    if op == "any":
        return {"op": "or", "items": [cond(x) for x in c["conditions"]]}
    if op == "record_is":
        return {"op": "prop_eq", "entity": state(c["record"]), "prop": "official", "value": c["value"].lower()}
    raise SystemExit(f"untranslated diff condition op {op!r}")


def literal(s: str) -> str:
    return s.replace("{", "{{").replace("}", "}}")


def main() -> None:
    story = json.load(open(sys.argv[1]))
    doc = json.load(open(sys.argv[2]))
    presets = {p["id"]: p for p in doc["presets"]}
    for r in story["records"]:
        p = presets["rec" + REC.match(r["id"]).group(1)]
        assert p["kind"] == "record" and p["name"] == r["id"]
        p["description"] = r["description"]
        by_id = {v["id"]: v for v in p["values"]}
        for v in r["values"]:
            out = by_id[v["value"].lower()]
            out["label"] = v["label"]
            if v.get("effect_summary"):
                out["summary"] = v["effect_summary"]

    diff = next(v for v in story["views"] if v["id"] == "diff")
    assert diff["kind"] == "diff"
    sections: list[dict] = []
    groups: dict[str, dict] = {}
    for sec in diff["sections"]:
        text = "\n".join(literal(line) for line in sec["lines"])
        variant = {"when": cond(sec["when"]), "text": text}
        group = sec.get("group")
        if group and group in groups:
            assert sec.get("show_title", True) is False
            groups[group]["variants"].append(variant)
            continue
        out = {"kind": "text", "variants": [variant], "fallback": ""}
        if sec.get("show_title", True):
            out["title"] = sec["title"]
        sections.append(out)
        if group:
            groups[group] = out
    ledger = next(v for v in story["views"] if v["id"] == "ledger")
    doc["presets"].append({
        "kind": "record_desk",
        "id": "desk",
        "records": ["rec" + REC.match(r["id"]).group(1) for r in story["records"]],
        "ledger": {"id": "ledger", "title": ledger["title"]},
        "inspect": {"id": "records", "title": "Civic Records"},
        "diff": {"id": "diff", "title": diff["title"], "sections": sections},
        "pending": {"id": "pending", "title": "Pending Drafts"},
    })

    # Help: Python's contextual help (adapter.contextual_help) as a read-only Core view.
    here = {"rel_target": "located_in", "of": "player"}
    chars = [e["id"] for e in doc["core"]["entities"] if e["kind"] == "Character"]
    base = ["look (l)", "inspect <target> / look at <target>", "take <item> / drop <item>",
            "inventory (i)", "go <exit>", "help"]
    someone = {"op": "or", "items": [
        {"op": "rel_has", "rel": "character_at", "from": c, "to": here} for c in chars]}
    special = []
    for verb in story["verbs"]:
        h = verb.get("help")
        if not h:
            continue
        assert h["visible_when"]["op"] == "in_room" and h.get("show_in_help", True)
        special.append({"when": {"op": "rel_has", "rel": "located_in", "from": "player", "to": h["visible_when"]["room"]},
                        "text": literal(f"Special actions: {h['syntax']} — {h['summary']}")})
    doc["core"]["views"].append({"id": "help", "title": "Help", "sections": [
        {"kind": "text", "text": "Help — {rel_target(located_in, player).name}"},
        {"kind": "entity_list", "title": "Exits", "entity_kind": "Exit",
         "filter": {"op": "rel_has", "rel": "exit_from", "from": "$self", "to": here}, "label": "{$self.name}"},
        {"kind": "entity_list", "title": "Visible here", "entity_kind": "Item",
         "filter": {"op": "rel_has", "rel": "contained_in", "from": "$self", "to": here}, "label": "{$self.name}"},
        {"kind": "text", "variants": [
            {"when": {"op": "rel_has", "rel": "character_at", "from": c, "to": here}, "text": f"Present: {{{c}.name}}."}
            for c in chars], "fallback": ""},
        {"kind": "entity_list", "title": "Carrying", "entity_kind": "Item",
         "filter": {"op": "rel_has", "rel": "contained_in", "from": "$self", "to": "player"}, "label": "{$self.name}"},
        {"kind": "text", "variants": [
            {"when": someone, "text": literal("Commands: " + " | ".join(base + ["talk to <character>"]))}],
         "fallback": literal("Commands: " + " | ".join(base))},
        {"kind": "text", "variants": special, "fallback": ""},
    ]})
    before = len(doc["core"]["views"])
    doc["core"]["views"] = [v for v in doc["core"]["views"] if v["id"] not in ("ledger", "diff")]
    assert len(doc["core"]["views"]) == before - 2
    json.dump(doc, sys.stdout, indent=1, ensure_ascii=False)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
