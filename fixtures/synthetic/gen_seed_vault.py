"""Synthetic public regression world: The Seed Vault (CLEAN-CARGO-001 C3).

Original material written for the ThinkBrain engine test suite and licensed with it under MPL-2.0.
It exists so that records, deductions, the revision journal, the record desk, dialogue, items, rooms,
endings and the exp-1 text layer can be regression-tested in public without any commercial adventure.
It is deliberately small and reusable. Usage:

    python3 -I fixtures/synthetic/gen_seed_vault.py author  > fixtures/synthetic/seed_vault/author.json
    python3 -I fixtures/synthetic/gen_seed_vault.py grammar > fixtures/synthetic/seed_vault/grammar.json
    python3 -I fixtures/synthetic/gen_seed_vault.py aliases > fixtures/synthetic/seed_vault/aliases.json
    thinkbrain compile fixtures/synthetic/seed_vault/author.json --emit-core   # pretty-printed as world.json

Story: on a night shift at a mountain seed vault, the keeper reconciles two lot cards before the morning
truck. LOT-1 (rye germination) is filed DORMANT; LOT-2 (cold-room door) is filed SHUT. Comparing the
vault's evidence shows the rye is VIABLE and the door must be VENTED. Stamping needs the keeper's seal.
"""
import json
import sys

P = "keeper"


def emit(t):
    return {"op": "emit", "text": t}


def eq(e, p, v):
    return {"op": "prop_eq", "entity": e, "prop": p, "value": v}


def here(rel, ent):
    return {"op": "rel_has", "rel": rel, "from": ent, "to": {"rel_target": "located_in", "of": P}}


def text(n=128):
    return {"type": "text", "default": "", "max_bytes": n}


ROOMS = {
    "vault_hall": ("Vault Hall", "Steel shelves of labelled trays hum under night lights."),
    "cold_room": ("Cold Room", "Frost feathers the walls. A door gasket ticks as it settles."),
    "office": ("Shift Office", "A kettle, a clipboard rack and a calendar three months behind."),
    "loading_dock": ("Loading Dock", "The morning truck's bay, swept and waiting."),
    "stairwell": ("Stairwell", "Concrete steps spiral down to the boiler room."),
}
# Declared in compass order (north, west, east, south); entity IDs sort differently on purpose so that
# text-layer tests can tell declared order from ID order.
EXITS = {"hall_north": ("north", "vault_hall", "cold_room"), "hall_west": ("west", "vault_hall", "office"),
         "hall_east": ("east", "vault_hall", "loading_dock"), "hall_south": ("south", "vault_hall", "stairwell"),
         "cold_south": ("south", "cold_room", "vault_hall"), "office_east": ("east", "office", "vault_hall"),
         "dock_west": ("west", "loading_dock", "vault_hall"), "stair_north": ("north", "stairwell", "vault_hall")}
ITEMS = {
    "keeper_seal": ("Keeper's Seal", "A rubber seal inked in vault green.", "vault_hall"),
    "tray_seven": ("Seed Tray 7", "Rye seedlings, pale but upright.", "cold_room"),
    "thermos": ("Thermos", "Still warm. Someone thoughtful left it.", "vault_hall"),
}
EVIDENCE = {
    "lot_card": ("Lot Card", "LOT-1 is stamped DORMANT in faded ink."),
    "germ_log": ("Germination Log", "Last week's count: eighty-one sprouts in a hundred."),
    "hygrometer": ("Hygrometer Strip", "The cold-room humidity line climbs every night."),
}


def core():
    kinds = {
        "Keeper": {"properties": {"met_ines": {"type": "bool", "default": False},
                                  "asked_twice": {"type": "bool", "default": False}}},
        "Room": {"properties": {"name": text(), "description": text(512)}},
        "Exit": {"properties": {"name": text(32)}},
        "Item": {"properties": {"name": text(), "description": text(512)}},
        "Character": {"properties": {"name": text(), "description": text(512)}},
        "Evidence": {"properties": {"name": text(), "description": text(512),
                                    "visible": {"type": "bool", "default": True}}},
    }
    rel = lambda f, t, m=False: {"from_kinds": f, "to_kinds": t, "cardinality": "many_to_one", "mutable": m}
    relations = {"located_in": rel(["Keeper"], ["Room"], True), "contained_in": rel(["Item"], ["Keeper", "Room"], True),
                 "exit_from": rel(["Exit"], ["Room"]), "exit_to": rel(["Exit"], ["Room"]),
                 "character_at": rel(["Character"], ["Room"])}
    ents = [{"id": P, "kind": "Keeper", "props": {}}]
    ents += [{"id": r, "kind": "Room", "props": {"name": n, "description": d}} for r, (n, d) in ROOMS.items()]
    ents += [{"id": x, "kind": "Exit", "props": {"name": n}} for x, (n, _, _) in EXITS.items()]
    ents += [{"id": i, "kind": "Item", "props": {"name": n, "description": d}} for i, (n, d, _) in ITEMS.items()]
    ents += [{"id": "ines", "kind": "Character", "props": {"name": "Ines the botanist",
                                                           "description": "She wears two scarves and a pencil."}}]
    ents += [{"id": e, "kind": "Evidence", "props": {"name": n, "description": d}} for e, (n, d) in EVIDENCE.items()]
    init = [{"rel": "located_in", "from": P, "to": "vault_hall"}, {"rel": "character_at", "from": "ines", "to": "vault_hall"}]
    init += [{"rel": "exit_from", "from": x, "to": a} for x, (_, a, _) in EXITS.items()]
    init += [{"rel": "exit_to", "from": x, "to": b} for x, (_, _, b) in EXITS.items()]
    init += [{"rel": "contained_in", "from": i, "to": r} for i, (_, _, r) in ITEMS.items()]
    actions = [
        {"id": "move", "label": "Go {$exit.name}", "params": {"exit": "Exit"},
         "allow_when": {"op": "rel_has", "rel": "exit_from", "from": "$exit",
                        "to": {"rel_target": "located_in", "of": P}},
         "discover_when": {"op": "true"},
         "rules": [{"effects": [{"op": "set_rel", "rel": "located_in", "from": P,
                                 "to": {"rel_target": "exit_to", "of": "$exit"}},
                                emit("You walk {$exit.name} into {rel_target(located_in, keeper).name}.")]}]},
        {"id": "take", "label": "Take {$item.name}", "params": {"item": "Item"},
         "allow_when": here("contained_in", "$item"), "discover_when": {"op": "true"},
         "rules": [{"effects": [{"op": "set_rel", "rel": "contained_in", "from": "$item", "to": P},
                                emit("Taken: {$item.name}.")]}]},
        {"id": "talk", "label": "Talk to {$person.name}", "params": {"person": "Character"},
         "allow_when": here("character_at", "$person"), "discover_when": {"op": "true"},
         "rules": [{"effects": [{"op": "first_match", "arms": [
             {"when": eq("lot1_record", "official", "viable"), "effects": [
                 emit("Ines grins. \"Viable. I told the morning truck it would be.\"")]},
             {"when": eq(P, "met_ines", False), "effects": [
                 emit("Ines looks up from her clipboard. \"Rye on LOT-1 is filed dormant. I am not sure it is.\""),
                 {"op": "set_prop", "entity": P, "prop": "met_ines", "value": True}]},
             {"when": eq(P, "asked_twice", False), "effects": [
                 emit("\"Compare the lot card with the germination log,\" Ines says. \"Then stamp what is true.\""),
                 {"op": "set_prop", "entity": P, "prop": "asked_twice", "value": True}]}],
             "else": [emit("Ines taps her pencil. \"You know what to do.\"")]}]}]},
        {"id": "look", "label": "Look around", "params": {}, "allow_when": {"op": "true"},
         "discover_when": {"op": "true"}, "rules": [{"effects": [
             emit("{rel_target(located_in, keeper).name}: {rel_target(located_in, keeper).description}")]}]},
    ]
    sel = lambda: {"rel_target": "located_in", "of": P}
    views = [
        {"id": "scene", "title": "Seed Vault", "sections": [
            {"kind": "text", "text": "{rel_target(located_in, keeper).name}\n{rel_target(located_in, keeper).description}"},
            {"kind": "entity_list", "title": "Exits", "entity_kind": "Exit",
             "filter": {"op": "rel_has", "rel": "exit_from", "from": "$self", "to": sel()}, "label": "{$self.name}"},
            {"kind": "entity_list", "title": "Objects", "entity_kind": "Item",
             "filter": {"op": "rel_has", "rel": "contained_in", "from": "$self", "to": sel()}, "label": "{$self.name}"},
            {"kind": "entity_list", "title": "Nearby", "entity_kind": "Character",
             "filter": {"op": "rel_has", "rel": "character_at", "from": "$self", "to": sel()}, "label": "{$self.name}"}]},
        {"id": "help", "title": "Help", "sections": [
            {"kind": "entity_list", "title": "Exits", "entity_kind": "Exit",
             "filter": {"op": "rel_has", "rel": "exit_from", "from": "$self", "to": sel()}, "label": "{$self.name}"}]},
        {"id": "papers", "title": "Papers", "sections": [
            {"kind": "entity_list", "title": "On the desk", "entity_kind": "Evidence",
             "filter": eq("$self", "visible", True), "label": "{$self.name}"}]},
        {"id": "inventory", "title": "Inventory", "sections": [
            {"kind": "entity_list", "title": "Carried", "entity_kind": "Item",
             "filter": {"op": "rel_has", "rel": "contained_in", "from": "$self", "to": P}, "label": "{$self.name}"}]},
        {"id": "notebook", "title": "Shift Notebook", "sections": [
            {"kind": "text", "variants": [{"when": eq("study_insight_sprouts", "seen", True),
                                           "text": "Sprouts: the germination log proves LOT-1 is viable."}],
             "fallback": ""},
            {"kind": "text", "variants": [{"when": eq("study_insight_damp", "seen", True),
                                           "text": "Damp: the hygrometer shows the cold-room door must vent."}],
             "fallback": ""}]},
    ]
    endings = [
        {"id": "morning_truck", "when": {"op": "and", "items": [eq("lot1_record", "official", "viable"),
                                                                eq("lot2_record", "official", "vented")]},
         "text": "The morning truck leaves with live rye and a dry cold room."},
        {"id": "spoiled", "when": eq("lot1_record", "official", "spoiled"),
         "text": "LOT-1 is written off. The rye is composted by noon."},
    ]
    return {"kinds": kinds, "entities": ents, "relations": relations, "initial_relations": init,
            "actions": actions, "blocks": {}, "triggers": [], "views": views, "endings": endings}


def presets():
    guard = [{"deny_when": {"op": "not", "item": {"op": "rel_has", "rel": "contained_in", "from": "keeper_seal",
                                                  "to": P}},
              "text": "You need the Keeper's Seal to stamp a lot card."}]
    return [
        {"kind": "journal", "id": "shiftlog", "capacity": 16, "max_sequence": 1000000},
        {"kind": "record", "id": "lot1", "name": "LOT-1", "title": "Rye Germination", "initial": "dormant",
         "max_revisions": 8, "journal": "shiftlog", "commit_guards": guard, "values": [
             {"id": "dormant", "name": "DORMANT", "label": "DORMANT (filed last winter)",
              "draft_lines": ["Draft: LOT-1 -> DORMANT."]},
             {"id": "viable", "name": "VIABLE", "label": "VIABLE (eighty-one in a hundred)",
              "draft_lines": ["Draft: LOT-1 -> VIABLE.", "Stamp it to make it official."],
              "commit_lines": ["LOT-1 is now VIABLE. Tray 7 goes on the truck."]},
             {"id": "spoiled", "name": "SPOILED", "label": "SPOILED",
              "draft_lines": ["Draft: LOT-1 -> SPOILED."]}]},
        {"kind": "record", "id": "lot2", "name": "LOT-2", "title": "Cold Room Door", "initial": "shut",
         "max_revisions": 8, "journal": "shiftlog", "commit_guards": guard, "values": [
             {"id": "shut", "name": "SHUT", "label": "SHUT"},
             {"id": "vented", "name": "VENTED", "label": "VENTED (gasket eased)",
              "draft_lines": ["Draft: LOT-2 -> VENTED."],
              "commit_lines": ["LOT-2 is now VENTED. The frost begins to soften."]}]},
        {"kind": "deductions", "id": "study", "evidence_kind": "Evidence",
         "allow_when": {"op": "and", "items": [eq("$a", "visible", True), eq("$b", "visible", True)]},
         "self_lines": ["One sheet cannot confirm itself."],
         "no_match_lines": ["Those two do not speak to each other."],
         "pairs": [
             {"id": "sprouts", "evidence": ["lot_card", "germ_log"],
              "first_lines": ["The log contradicts the card: LOT-1 is alive."],
              "repeat_lines": ["You already proved the rye is alive."]},
             {"id": "damp", "evidence": ["hygrometer", "germ_log"],
              "first_lines": ["Humidity and sprouting rise together: vent the door."],
              "repeat_lines": ["The damp is already explained."]}]},
        {"kind": "record_desk", "id": "desk", "records": ["lot1", "lot2"],
         "ledger": {"id": "ledger", "title": "Vault Ledger"},
         "inspect": {"id": "records", "title": "Lot Cards"},
         "diff": {"id": "diff", "title": "Shift Diff", "sections": [
             {"kind": "text", "title": "Consequences", "variants": [
                 {"when": eq("lot1_record", "official", "viable"), "text": "* Tray 7 is booked on the morning truck."}],
              "fallback": ""}]},
         "pending": {"id": "pending", "title": "Pending Cards"}},
    ]


def author():
    return {"schema_version": "thinkbrain-author-exp-1", "world_id": "seed_vault", "core": core(), "presets": presets()}


def grammar():
    return {
        "schema_version": "thinkbrain-text-exp-1", "world_id": "seed_vault",
        "phrases": {"lot1": ["rye", "lot-1", "lot 1"], "lot2": ["door", "lot-2", "lot 2"],
                    "inspect": ["inspect", "examine"]},
        "lexicon": [{"entity": "keeper_seal", "phrases": ["seal", "keeper's seal"]},
                    {"entity": "tray_seven", "phrases": ["tray", "tray 7", "seed tray"]},
                    {"entity": "thermos", "phrases": ["thermos"]},
                    {"entity": "ines", "phrases": ["ines", "botanist"]},
                    {"entity": "hall_north", "phrases": ["north", "n"]},
                    {"entity": "cold_south", "phrases": ["south", "s"]}],
        "patterns": [{"template": "take {item}", "action_id": "take"},
                     {"template": "talk to {person}", "action_id": "talk"},
                     {"template": "go {exit}", "action_id": "move"}],
        "routes": [{"phrase": "look", "action_id": "look"},
                   {"phrase": "amend rye to viable", "action_id": "lot1_draft_viable"},
                   {"phrase": "amend rye to spoiled", "action_id": "lot1_draft_spoiled"},
                   {"phrase": "amend door to vented", "action_id": "lot2_draft_vented"},
                   {"phrase": "stamp rye", "action_id": "lot1_commit"},
                   {"phrase": "stamp door", "action_id": "lot2_commit"},
                   {"phrase": "discard rye", "action_id": "lot1_discard"},
                   {"phrase": "compare card with log", "action_id": "study_compare",
                    "bindings": {"a": "lot_card", "b": "germ_log"}},
                   {"phrase": "compare chart with log", "action_id": "study_compare",
                    "bindings": {"a": "hygrometer", "b": "germ_log"}}],
        "selectors": [{"template": "stamp", "view": "pending", "section_titles": ["Pending drafts"],
                       "cases": [{"label": "LOT-1", "inactive_values": ["none", ""], "display": "LOT-1",
                                  "action_id": "lot1_commit"},
                                 {"label": "LOT-2", "inactive_values": ["none", ""], "display": "LOT-2",
                                  "action_id": "lot2_commit"}],
                       "none_lines": ["There are no pending cards to stamp."],
                       "many_lines": ["Several cards are waiting. Say which, e.g. 'stamp rye'.",
                                      "Pending cards: {matches}."]}],
        "reads": [{"template": "ledger", "view": "ledger", "header": ["=== VAULT LEDGER ==="],
                   "footer": ["Tip: amend <lot> to <value>."]},
                  {"template": "diff", "view": "diff", "header": ["=== SHIFT DIFF ==="],
                   "empty": ["No differences tonight."]},
                  {"template": "notebook", "view": "notebook", "header": ["=== SHIFT NOTEBOOK ==="],
                   "empty": ["No insights logged yet."]},
                  {"templates": ["@inspect rye", "@inspect lot-1"], "view": "records", "section_titles": ["LOT-1"],
                   "show_view_title": False},
                  {"template": "help", "view": "scene", "section_titles": ["Exits", "Objects", "Nearby"],
                   "section_labels": {"Objects": "Visible here", "Nearby": "Present"}, "inline_lists": True,
                   "list_separator": "; ", "header": ["Help"], "footer": ["Commands: look | help"]}],
        "diagnostics": [{"template": "amend @lot1 to {*value}",
                         "lines": ["'{value}' is not a value LOT-1 can take."]},
                        {"template": "amend @lot2 to {*value}",
                         "lines": ["'{value}' is not a value LOT-2 can take."]},
                        {"template": "amend", "lines": ["Amend what? Try 'amend rye to viable'."]},
                        {"template": "take {*thing}", "lines": ["There is no {thing} here."]}],
        "presentation": {"opening_lines": ["=== THE SEED VAULT ===",
                                           "Night shift. Two lot cards must be right before the morning truck.",
                                           "(Type 'help' for commands or 'ledger' to see the cards.)"],
                         "ended_lines": ["The shift is over. Start again to try another night."]},
    }


def aliases():
    """The flat exp-0 sidecar the factored grammar must reproduce: every pattern expanded over the lexicon."""
    g = grammar()
    lex = {e["entity"]: e["phrases"] for e in g["lexicon"]}
    slot_kind = {"item": ["keeper_seal", "tray_seven", "thermos"], "person": ["ines"],
                 "exit": ["hall_north", "cold_south"]}
    routes = []
    for r in g["routes"]:
        routes.append({"phrase": r["phrase"], "action_id": r["action_id"], "bindings": r.get("bindings", {}),
                       "requires_visible": sorted(set(r.get("bindings", {}).values()))})
    for pat in g["patterns"]:
        slot = pat["template"].split("{")[1].rstrip("}")
        for ent in slot_kind[slot]:
            for word in lex[ent]:
                routes.append({"phrase": pat["template"].replace("{" + slot + "}", word), "action_id": pat["action_id"],
                               "bindings": {slot: ent}, "requires_visible": [ent]})
    return {"schema_version": "thinkbrain-text-exp-0", "world_id": "seed_vault", "routes": routes}


if __name__ == "__main__":
    which = sys.argv[1] if len(sys.argv) > 1 else "author"
    out = {"author": author, "grammar": grammar, "aliases": aliases}[which]()
    json.dump(out, sys.stdout, indent=1, ensure_ascii=False)
    sys.stdout.write("\n")
