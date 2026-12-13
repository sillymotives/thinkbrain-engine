"""PALIMPSEST-002 T4: Errata's supplemental interactions, derived from the frozen story.

    python3 -I tools/errata/t4.py <story.json> <author.json> <grammar.json> \
        <out-author.json> <out-grammar.json>

Applies to the T3 fixtures. All wording is copied from the story or from the Python engine's
fixed responses (thinkbrain/command.py and the declarative adapter at oracle 2a358130); nothing
here is game logic in the text adapter.

Author (Core, raw declarations; no new preset):
- `look`: a hidden action that replays the shared `arrival` block (Python's look and arrival
  descriptions are the same text).
- `inspect_person`: a hidden action printing a present character's description.
- `inventory` view: one entity list of carried items labelled "- NAME".
- notebook: insight entries read "Title: summary", as Python's notebook prints them.

Sidecar (text-exp-1 data only):
- routes for look / l / look around and bare talk/speak (bound per character; Core visibility
  decides which applies); patterns for talk/speak/examine/x/look [at] a character, item or
  scenery.
- the inventory read; diagnostics for non-record "amend" targets, absent characters, verbs on
  present characters, an empty room for bare talk, and dropping what is not carried.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

DRAFT = ["amend", "edit", "rewrite", "change", "revise"]
REDACT = ["redact", "strike", "censor", "erase"]
INSPECT = ["inspect", "examine", "x", "look at", "look", "l at", "l"]
TALK = ["talk to", "speak to", "talk", "speak"]
# Python answers any verb on a character. Diagnostics cannot start with a capture, so the verbs a
# player is likely to try are enumerated; others fall to "Nothing interesting happens." (T4
# residual, recorded with the text-layer request).
# The compiled-diagnostic cap (512) bounds how many are listed; see docs/PALIMPSEST-002.md T4.
CHARACTER_VERBS = ["kick", "push", "pull", "poke", "hit", "hug", "kiss", "pat", "tickle",
                   "touch", "smell", "lick", "shake", "thank", "greet", "ask", "tell", "follow"]


def main() -> None:
    story, author, grammar = (json.load(open(p)) for p in sys.argv[1:4])
    # Python's own record/value normalisers, from the pinned oracle checkout the story is in.
    sys.path.insert(0, str(Path(sys.argv[1]).resolve().parents[2] / "src"))
    from thinkbrain.declarative_v2.living_records import _norm_token
    from thinkbrain.names import normalise_noun
    core = author["core"]

    # --- notebook entries: "Title: summary" -------------------------------------------
    notebook = next(v for v in core["views"] if v["id"] == "notebook")
    for section in notebook["sections"]:
        for variant in section.get("variants", []):
            title, sep, summary = variant["text"].partition("\n")
            assert sep and "\n" not in summary, variant["text"]
            variant["text"] = f"{title}: {summary}"

    # --- look, character inspection, inventory ------------------------------------------
    ids = {a["id"] for a in core["actions"]}
    assert not ids & {"look", "inspect_person"}
    here = {"rel_target": "located_in", "of": "player"}
    core["actions"].append({
        "id": "look", "label": "Look around", "params": {},
        "allow_when": {"op": "true"}, "discover_when": {"op": "false"},
        "rules": [{"when": {"op": "true"}, "effects": [{"op": "call", "block": "arrival", "args": {}}]}],
    })
    core["actions"].append({
        "id": "inspect_person", "label": "Inspect {$person.name}", "params": {"person": "Character"},
        "allow_when": {"op": "rel_has", "rel": "character_at", "from": "$person", "to": here},
        "discover_when": {"op": "false"},
        "rules": [{"when": {"op": "true"}, "effects": [{"op": "emit", "text": "{$person.description}"}]}],
    })
    assert all(v["id"] != "inventory" for v in core["views"])
    carried_any = {"op": "or", "items": [
        {"op": "rel_has", "rel": "contained_in", "from": e["id"], "to": "player"}
        for e in core["entities"] if e["kind"] == "Item"]}
    core["views"].append({"id": "inventory", "title": "Inventory", "sections": [
        {"kind": "text", "variants": [{"when": carried_any, "text": "You are carrying:"}],
         "fallback": "You are carrying nothing."},
        {"kind": "entity_list", "title": "Carrying", "entity_kind": "Item",
         "filter": {"op": "rel_has", "rel": "contained_in", "from": "$self", "to": "player"},
         "label": "- {$self.name}"}]})

    # Record index: makes each record's state entity visible to the text layer (one entity
    # list per record kind), so diagnostics can name a record with one entity slot instead of
    # expanding every verb x alias spelling.
    records = story["records"]
    slug = lambda rid: rid.lower().replace("-", "")
    assert all(v["id"] != "record_index" for v in core["views"])
    core["views"].append({"id": "record_index", "title": "Record Index", "sections": [
        {"kind": "entity_list", "title": r["id"], "entity_kind": f"{slug(r['id'])}_record_kind",
         "filter": {"op": "true"}, "label": r["id"]} for r in records]})

    # --- sidecar ------------------------------------------------------------------------
    lexicon = {(e["phrase"], e["entity"]) for e in grammar["lexicon"]}
    def spell(phrase, entity):
        if (phrase, entity) not in lexicon:
            lexicon.add((phrase, entity))
            grammar["lexicon"].append({"phrase": phrase, "entity": entity})
    # Python's cross-reference evidence aliases for records (deductions.evidence).
    for ev in story["deductions"]["evidence"]:
        if ev["kind"] == "record":
            for alias in ev["aliases"]:
                spell(alias, f"ev_{ev['id']}")
    # Every spelling Python's resolve_record accepts (id, title and aliases; lower-case,
    # _norm_token and normalise_noun forms), with or without a leading article.
    for r in records:
        words = [r["id"], r["title"], *r["aliases"]]
        forms = {f(w) for w in words for f in (str.lower, _norm_token, normalise_noun)}
        for form in sorted(forms):
            for article in ("", "the ", "a ", "an "):
                spell(article + form, f"{slug(r['id'])}_record")
    # Python's record command grammar (living_records.py): verb + record + optional connector
    # (to/as/into/=) + any value spelling (value, label, aliases; lower and _norm_token forms).
    # A match-only record slot carries every record spelling; values are phrase groups.
    # Record actions are lowered by the record presets: draft_<value> per value, plus restore,
    # discard and commit.
    actions = set()
    for preset in author["presets"]:
        if preset["kind"] == "record":
            actions |= {f"{preset['id']}_draft_{v['id']}" for v in preset["values"]}
            actions |= {f"{preset['id']}_{a}" for a in ("restore", "discard", "commit")}
    ra = story["record_actions"]
    verb_groups = {"draftverb": ra["draft_aliases"], "redactverb": ra["redact_aliases"],
                   "restoreverb": ra["restore_aliases"], "discardverb": ra["discard_aliases"],
                   "commitverb": ra["commit_aliases"]}
    for name, verbs in verb_groups.items():
        assert name not in grammar["phrases"]
        grammar["phrases"][name] = verbs
    record_action = re.compile(r"^rec\d+_(draft_|redact|restore|discard|commit)")
    before = len(grammar["routes"])
    grammar["routes"] = [x for x in grammar["routes"] if not record_action.match(x["action_id"])]
    replaced_routes = before - len(grammar["routes"])
    for r in records:
        sl = slug(r["id"])
        slot = {"rec": {"allow": [f"{sl}_record"]}}
        for v in r["values"]:
            action = f"{sl}_draft_{v['value'].lower()}"
            if action not in actions:
                continue
            group = f"{sl}_{v['value'].lower()}"
            # Python also accepts the full display label ("sound (40 stone — …)"); omitted to
            # stay inside the 4,096 compiled-pattern cap (T4 residual).
            words = [v["value"], *v.get("aliases", [])]
            grammar["phrases"][group] = sorted({f(w) for w in words for f in (str.lower, _norm_token)})
            for conn in ("to ", "as ", "into ", "= ", ""):
                grammar["patterns"].append({"template": f"@draftverb {{rec}} {conn}@{group}",
                                            "action_id": action, "slots": slot})
        for verb, suffix in (("redactverb", "draft_redacted"), ("restoreverb", "restore"),
                             ("discardverb", "discard"), ("commitverb", "commit")):
            if f"{sl}_{suffix}" in actions:
                grammar["patterns"].append({"template": f"@{verb} {{rec}}",
                                            "action_id": f"{sl}_{suffix}", "slots": slot})
    # Record inspection reads: the same slot instead of phrase expansion.
    for rd in grammar["reads"]:
        for r in records:
            at = "@" + slug(r["id"])
            if any(at in t for t in rd.get("templates", [])):
                rd["templates"] = [t.replace(at, "{rec}") for t in rd["templates"]]
                rd["slots"] = {"rec": {"allow": [f"{slug(r['id'])}_record"]}}
    # T3 record diagnostics: "@recNNN" phrase expansion -> one visible-entity slot.
    for d in grammar["diagnostics"]:
        for r in records:
            at = "@" + slug(r["id"])
            if any(at in t for t in d["templates"]):
                d["templates"] = [t.replace(at, "{rec}") for t in d["templates"]]
                d["slots"] = {"rec": {"allow": [f"{slug(r['id'])}_record"]}}
    chars = story["characters"]
    for c in chars:
        words = [c["name"].lower(), c["id"], *c["aliases"]]
        grammar["phrases"][c["id"]] = list(dict.fromkeys(w.lower() for w in words))

    for phrase in ["look", "l", "look around", "l around"]:
        grammar["routes"].append({"phrase": phrase, "action_id": "look", "bindings": {}})
    for phrase in TALK:
        for c in chars:
            grammar["routes"].append({"phrase": phrase, "action_id": "speak",
                                      "bindings": {"person": c["id"]}})
    have = {p["template"] for p in grammar["patterns"]}
    for verb in TALK:
        if f"{verb} {{person}}" not in have:
            grammar["patterns"].append({"template": f"{verb} {{person}}", "action_id": "speak"})
    for verb in INSPECT:
        for slot, action in (("person", "inspect_person"), ("item", "inspect_item"),
                             ("target", "inspect_scenery")):
            t = f"{verb} {{{slot}}}"
            if t not in have:
                grammar["patterns"].append({"template": t, "action_id": action})

    grammar["reads"].append({
        "templates": ["inventory", "i", "inv"], "view": "inventory", "show_view_title": False,
        "show_section_titles": False, "inline_lists": True, "list_separator": "\n",
        "declared_order": True})

    # Python's cross-reference forms: every command alias, with or without each connector.
    xref = story["deductions"]
    for alias in xref["command_aliases"]:
        for conn in [None, *xref["connectors"]]:
            t = f"{alias} {{a}} {conn} {{b}}" if conn else f"{alias} {{a}} {{b}}"
            if t not in have:
                have.add(t)
                grammar["patterns"].append({"template": t, "action_id": "errata_compare"})

    diags = []
    # Non-record drafts come before the generic "No record matches" diagnostics.
    for rule in story["record_actions"]["non_record_draft_rules"]:
        bare = [f"{v} {t}" for t in rule["targets"] for v in DRAFT + REDACT]
        valued = [f"{v} {t} to {{*value}}" for t in rule["targets"] for v in DRAFT]
        diags.append({"templates": bare, "lines": rule["lines"]})
        diags.append({"templates": valued, "lines": rule["lines"]})
    # Characters: bare talk to an empty room, verbs on present characters, absent ones.
    diags.append({"templates": TALK, "lines": ["There is nobody here to speak to."]})
    for c in chars:
        for verb in CHARACTER_VERBS:
            diags.append({"templates": [f"{verb} {{who}}"], "slots": {"who": {"allow": [c["id"]]}},
                          "lines": [f"Nothing interesting happens when you {verb.split()[0]} the {c['name']}."]})
    absent_verbs = TALK + ["inspect", "examine", "x", "look at", "look"]
    for c in chars:
        diags.append({"templates": [f"{v} @{c['id']}" for v in absent_verbs],
                      "lines": [f"There is no {c['name']} here."]})
    grammar["diagnostics"] = diags + grammar["diagnostics"]
    grammar["diagnostics"].append({"templates": ["drop {*target}"],
                                   "lines": ["You are not carrying {target}."]})

    json.dump(author, open(sys.argv[4], "w"), ensure_ascii=False, indent=1)
    open(sys.argv[4], "a").write("\n")
    json.dump(grammar, open(sys.argv[5], "w"), ensure_ascii=False, indent=1)
    open(sys.argv[5], "a").write("\n")


if __name__ == "__main__":
    main()
