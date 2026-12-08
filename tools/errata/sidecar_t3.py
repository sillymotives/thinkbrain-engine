"""PALIMPSEST-002 T3: extend the Errata text sidecar with read-only routes, selectors,
diagnostics and presentation, derived from the frozen Python story.

    python3 -I tools/errata/sidecar_t3.py <story.json> <grammar.json> > grammar.json

Keeps every existing route, lexicon entry and pattern of the input sidecar unchanged and
adds only `thinkbrain-text-exp-1` presentation data (see docs/TEXT-ADAPTER-EXP1.md). All
wording is copied from the story; nothing here is game logic. The views it reads (`ledger`,
`records`, `diff`, `pending`, `notebook`, `help`) are authored in fixtures/errata/author.json.
"""
from __future__ import annotations

import json
import re
import sys

# Python Living Records command vocabulary (living_records.py at the pinned oracle).
DRAFT = ["amend", "edit", "rewrite", "change", "revise"]
REDACT = ["redact", "strike", "censor", "erase"]
RESTORE = ["restore", "revert", "undo"]
DISCARD = ["discard", "clear draft"]
COMMIT = ["stamp", "seal", "notarise", "notarize", "enact"]
INSPECT = ["inspect", "examine", "x", "look at"]


def slug(record_id: str) -> str:
    return record_id.lower().replace("-", "")


def main() -> None:
    story = json.load(open(sys.argv[1]))
    side = json.load(open(sys.argv[2]))
    assert side["schema_version"] == "thinkbrain-text-exp-1"
    for key in ("phrases", "reads", "selectors", "diagnostics", "presentation"):
        assert key not in side, key

    records = story["records"]
    views = {v["id"]: v for v in story["views"]}

    phrases = {}
    for r in records:
        words = [r["id"].lower(), slug(r["id"]), r["title"].lower(), *r["aliases"]]
        phrases[slug(r["id"])] = list(dict.fromkeys(w.lower() for w in words))
    side["phrases"] = phrases

    reads = []
    for vid, extra in (("ledger", {}), ("diff", {"show_section_titles": True}), ("notebook", {})):
        v = views[vid]
        read = {"templates": v["command_aliases"], "view": vid, "header": v["header_lines"],
                "show_view_title": False, **extra}
        if v.get("footer_lines"):
            read["footer"] = v["footer_lines"]
        if v.get("empty_lines"):
            read["empty"] = v["empty_lines"]
        reads.append(read)
    for r in records:
        reads.append({"templates": [f"{verb} @{slug(r['id'])}" for verb in INSPECT],
                      "view": "records", "section_titles": [r["id"]],
                      "show_view_title": False, "fallback": True})
    reads.append({"templates": ["help", "?"], "view": "help", "show_view_title": False,
                  "inline_lists": True, "declared_order": True,
                  "section_separators": {"Exits": "; "}})
    side["reads"] = reads

    cases = lambda action: [{"label": r["id"], "inactive_values": ["none"], "display": r["id"],
                             "action_id": f"{slug(r['id'])}_{action}"} for r in records]
    side["selectors"] = [
        {"templates": COMMIT, "view": "pending", "section_titles": ["Pending drafts"],
         "cases": cases("commit"),
         "none_lines": ["There are no pending pencil drafts to stamp. Draft an edit with 'amend' or 'redact' first."],
         "many_lines": ["Multiple drafts are waiting. Specify which record to stamp, e.g. 'stamp bridge'.",
                        "Pending drafts: {matches}."]},
        {"templates": DISCARD, "view": "pending", "section_titles": ["Pending drafts"],
         "cases": cases("discard"),
         "none_lines": ["There are no pending drafts to discard."],
         "many_lines": ["Multiple drafts are pending ({matches}). Specify which one to discard, or 'discard all'."]},
    ]

    # `discard all` is an ordinary route to the Workshop-authored atomic action.
    side["routes"].append({"phrase": "discard all", "action_id": "desk_discard_all", "bindings": {}})

    ids = ", ".join(r["id"] for r in records)
    diags = []
    for r in records:
        name = f"{r['id']} ({r['title']})"
        valid = ", ".join(v["value"] for v in r["values"] if v.get("allow_draft", True))
        at = "@" + slug(r["id"])
        diags.append({"templates": [f"{v} {at} to {{*value}}" for v in DRAFT],
                      "lines": [f"'{{value}}' is not a valid setting for {name}. Valid values: {valid}."]})
        diags.append({"templates": [f"{v} {at}" for v in DRAFT],
                      "lines": [f"Amend {name} to what? Valid values: {valid}."]})
    diags += [
        {"templates": DRAFT, "lines": ["Specify a record and target value (e.g. 'amend <record> to <value>')."]},
        {"templates": [f"{v} {{*body}}" for v in DRAFT],
         "lines": [f"No record matches '{{body}}'. Available records: {ids}."]},
        {"templates": REDACT, "lines": ["Redact which record?"]},
        {"templates": RESTORE, "lines": ["Restore which record to its original value?"]},
        {"templates": [f"{v} {{*body}}" for v in REDACT + RESTORE + COMMIT + DISCARD],
         "lines": ["No record matches '{body}'."]},
        {"templates": ["take {*target}", "inspect {*target}", "examine {*target}", "x {*target}",
                       "look at {*target}"],
         "lines": ["There is no {target} here."]},
    ]
    side["diagnostics"] = diags

    side["presentation"] = {
        "opening_lines": story["opening_lines"],
        "ended_lines": story["ended_lines"],
        "ended_by_id": {e["id"]: e["reminder_lines"] for e in story["endings"]},
        "refusal_prefix": "",
        "unknown_message": "Nothing interesting happens.",
    }
    json.dump(side, sys.stdout, ensure_ascii=False, indent=1)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
