"""PALIMPSEST-002 T1: one-off migration of Errata to a Rust-native author document.

    python3 -I tools/errata/author_migrate.py <oracle story.json> <old generated world.json> <out dir>

Writes <out>/author.json and renamed copies of the sidecars and oracle (aliases.json,
grammar.json, oracle.json) taken from the old world's directory. Records, deductions and the
revision journal come from presets built from the frozen Python story; every other declaration
is carried over unchanged from the previously generated world as raw Core. After this tranche
author.json is the hand-maintained source and this script is provenance only.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

REC = re.compile(r"^REC-(\d{3})$")
JOURNAL = "ledger"
DEDUCTIONS = "errata"
MAX_REVISIONS = 2147483647  # same bound as the generated world


def rec_id(python_id: str) -> str:
    return "rec" + REC.match(python_id).group(1)


def state(python_id: str) -> str:
    return rec_id(python_id) + "_record"


def low(value: str) -> str:
    return value.lower()


def cond(c: dict) -> dict:
    """Exact translation of the seven Python condition ops Errata's records use."""
    op = c["op"]
    if op == "not":
        return {"op": "not", "item": cond(c["condition"])}
    if op == "any":
        return {"op": "or", "items": [cond(x) for x in c["conditions"]]}
    if op == "all":
        return {"op": "and", "items": [cond(x) for x in c["conditions"]]}
    if op == "has_item":
        return {"op": "rel_has", "rel": "contained_in", "from": c["item"], "to": "player"}
    if op == "record_is":
        return {"op": "prop_eq", "entity": state(c["record"]), "prop": "official", "value": low(c["value"])}
    if op == "flag_is":
        return {"op": "prop_eq", "entity": "player", "prop": c["flag"], "value": c["value"]}
    raise SystemExit(f"untranslated condition op {op!r}")


def effect(e: dict) -> dict:
    if e["op"] == "set_flag":
        return {"op": "set_prop", "entity": "player", "prop": e["flag"], "value": e["value"]}
    raise SystemExit(f"untranslated effect op {e['op']!r}")


def adjust(prop: str) -> dict:
    return {"op": "adjust_int", "entity": "player", "prop": prop, "delta": 1}


def record_preset(r: dict) -> dict:
    values = []
    for v in r["values"]:
        out = {"id": low(v["value"]), "name": v["value"]}
        if v.get("allow_draft") is False:
            out["draftable"] = False
        if v.get("draft_lines"):
            out["draft_lines"] = v["draft_lines"]
        if v.get("is_redacted") or v["value"] == r.get("redacted_value"):
            out["on_commit"] = [adjust("redaction_commits")]
        values.append(out)
    rules = []
    for rule in r["on_commit"]:
        out = {}
        if "value" in rule:
            out["value"] = low(rule["value"])
        if "group" in rule:
            out["group"] = rule["group"]
        if "when" in rule:
            out["when"] = cond(rule["when"])
        if rule.get("lines"):
            out["lines"] = rule["lines"]
        if rule.get("effects"):
            out["effects"] = [effect(e) for e in rule["effects"]]
        rules.append(out)
    return {
        "kind": "record",
        "id": rec_id(r["id"]),
        "name": r["id"],
        "title": r["title"],
        "initial": low(r["initial_value"]),
        "max_revisions": MAX_REVISIONS,
        "journal": JOURNAL,
        "values": values,
        "commit_guards": [
            {"deny_when": cond(g["when"]), "text": " ".join(g["lines"])} for g in r["commit_guards"]
        ],
        "on_commit": [adjust("total_commits")],
        "commit_rules": rules,
    }


def main() -> None:
    story_path, world_path, out_dir = sys.argv[1:4]
    story = json.load(open(story_path))
    world = json.load(open(world_path))
    src = Path(world_path).parent
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)

    for g in (g for r in story["records"] for g in r["commit_guards"]):
        if len(g["lines"]) != 1:
            raise SystemExit("commit guard with other than one line")

    pairs = story["deductions"]["pairs"]
    flags = [p["id"] for p in pairs]
    record_ids = {r["id"] for r in story["records"]}

    old_actions = {"xref"}
    for r in story["records"]:
        n = REC.match(r["id"]).group(1)
        old_actions |= {f"stamp_{n}", f"restore_{n}", f"discard_{n}"}
        old_actions |= {f"draft_{n}_{low(v['value'])}" for v in r["values"]}
    renames = {"xref": f"{DEDUCTIONS}_compare"}
    for r in story["records"]:
        n = REC.match(r["id"]).group(1)
        rid = rec_id(r["id"])
        renames[f"stamp_{n}"] = f"{rid}_commit"
        renames[f"restore_{n}"] = f"{rid}_restore"
        renames[f"discard_{n}"] = f"{rid}_discard"
        for v in r["values"]:
            renames[f"draft_{n}_{low(v['value'])}"] = f"{rid}_draft_{low(v['value'])}"
    entity_renames = {f"record_{REC.match(r).group(1)}": state(r) for r in record_ids}

    xref = next(a for a in world["actions"] if a["id"] == "xref")
    core = {k: v for k, v in world.items() if k not in ("schema_version", "world_id")}
    core["kinds"] = {k: v for k, v in core["kinds"].items() if not k.startswith("Record")}
    for f in flags:
        del core["kinds"]["Player"]["properties"][f]
    core["entities"] = [e for e in core["entities"] if e["id"] not in entity_renames]
    core["actions"] = [a for a in core["actions"] if a["id"] not in old_actions]

    def rewrite(x):
        if isinstance(x, dict):
            x = {k: rewrite(v) for k, v in x.items()}
            if x.get("entity") in entity_renames:
                x["entity"] = entity_renames[x["entity"]]
            if x.get("entity") == "player" and x.get("prop") in flags:
                x["entity"] = f"{DEDUCTIONS}_insight_{x['prop']}"
                x["prop"] = "seen"
            return x
        if isinstance(x, list):
            return [rewrite(v) for v in x]
        return x

    core = rewrite(core)
    leftovers = [k for k in entity_renames if k in json.dumps(core)]
    if leftovers:
        raise SystemExit(f"unrewritten references: {leftovers}")

    deductions = {
        "kind": "deductions",
        "id": DEDUCTIONS,
        "evidence_kind": "Evidence",
        "allow_when": xref["allow_when"],
        "self_lines": story["deductions"]["self_pair_lines"],
        "no_match_lines": story["deductions"]["no_match_lines"],
        "pairs": [
            {
                "id": p["id"],
                "evidence": [f"ev_{p['evidence'][0]}", f"ev_{p['evidence'][1]}"],
                "first_lines": p["lines"],
                "repeat_lines": p["repeat_lines"],
            }
            for p in pairs
        ],
    }
    author = {
        "schema_version": "thinkbrain-author-exp-1",
        "world_id": world["world_id"],
        "core": core,
        "presets": [{"kind": "journal", "id": JOURNAL, "capacity": 64, "max_sequence": 1000000}]
        + [record_preset(r) for r in story["records"]]
        + [deductions],
    }
    (out / "author.json").write_text(json.dumps(author, indent=1, ensure_ascii=False) + "\n")

    def rename_ids(x):
        if isinstance(x, dict):
            return {k: rename_ids(v) for k, v in x.items()}
        if isinstance(x, list):
            return [rename_ids(v) for v in x]
        if isinstance(x, str) and x in renames:
            return renames[x]
        return x

    for name in ("aliases.json", "grammar.json", "oracle.json"):
        data = rename_ids(json.load(open(src / name)))
        # Same compact form as the generated originals, so the rename diff stays reviewable.
        (out / name).write_text(json.dumps(data, separators=(",", ":"), ensure_ascii=False) + "\n")
    json.dump(renames, open(out / "renames.json", "w"), indent=1, sort_keys=True)


if __name__ == "__main__":
    main()
