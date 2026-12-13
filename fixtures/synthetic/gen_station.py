"""Synthetic public regression worlds for ordered and ranked evaluation (CLEAN-CARGO-001 C3).

Original material written for the ThinkBrain engine test suite and licensed with it under MPL-2.0.
No line, name or route comes from a commercial adventure. Usage:

    python3 -I fixtures/synthetic/gen_station.py certification > fixtures/synthetic/station_certification.json
    python3 -I fixtures/synthetic/gen_station.py author        > fixtures/synthetic/station_certification_author.json
    python3 -I fixtures/synthetic/gen_station.py drill         > fixtures/synthetic/station_drill.json

certification: an inspector opens a review; the player must take four distinct instrument readings in
  any order (24 orders). Every reading after the first is ordered evaluation: first_match arms over
  closed/withdrawn/open/repeat/elsewhere. Completing the set calls one shared block whose badge award is
  a single first_match, so an already-held badge is never duplicated. Two other routes close the review
  (submitting the logbook, or a purchased forecast that also grants the badge), one fatal ending and one
  commerce ending exist.
drill: a counter with rotating texts selected by integer arithmetic, a per-room first_match with a default,
  and ranked milestones (exact counts) whose prose varies with possession of an item granted at one of them.
"""
import json
import sys

P, I = "player", "inspector"
READINGS = ("barometer", "anemometer", "gauge", "thermometer")


def emit(t):
    return {"op": "emit", "text": t}


def at(room, who=P):
    return {"op": "rel_has", "rel": "located_in", "from": who, "to": room}


def flag(ent, p, v=True):
    return {"op": "prop_eq", "entity": ent, "prop": p, "value": v}


def setp(ent, p, v=True):
    return {"op": "set_prop", "entity": ent, "prop": p, "value": v}


def AND(*i):
    return {"op": "and", "items": list(i)}


def OR(*i):
    return {"op": "or", "items": list(i)}


def NOT(i):
    return {"op": "not", "item": i}


def act(i, label, rules, allow=None, category="station"):
    return {"id": i, "category": category, "label": label, "params": {}, "allow_when": allow or {"op": "true"},
            "discover_when": {"op": "true"}, "rules": rules}


def intp(default, hi):
    return {"type": "int", "default": default, "min": 0, "max": hi, "overflow_policy": "clamp",
            "underflow_policy": "clamp"}


def certification():
    hut = at("instrument_hut")
    held = OR(flag(P, "badge"), flag(I, "badge_given"))
    blocks = {
        "award_badge": {"params": {}, "effects": [
            {"op": "first_match", "arms": [{"when": held, "effects": [
                emit("Inspector: \"Your badge is already on file. I will not print a second.\"")]}],
             "else": [setp(P, "badge"), setp(I, "badge_given"),
                      emit("The inspector pins a brass observer's badge to your coat.")]}]},
        "close_review": {"params": {}, "effects": [
            setp(I, "review_open", False), setp(I, "review_passed")]},
        "certify": {"params": {}, "effects": [
            emit("You read the last dial aloud and the inspector underlines the sheet twice."),
            emit("Inspector: \"Four instruments, four honest numbers. That is a working station.\""),
            {"op": "call", "block": "award_badge", "args": {}},
            {"op": "call", "block": "close_review", "args": {}}]},
    }
    LINE = {"barometer": "The barometer needle settles on steady pressure.",
            "anemometer": "The anemometer cups spin up and you count the gusts.",
            "gauge": "You tip the rain gauge and measure a thumb of water.",
            "thermometer": "The thermometer reads a cool, honest number."}

    def reading(m):
        seen = f"seen_{m}"
        return act(f"read_{m}", f"Read the {m}", [
            {"when": AND(hut, flag(I, "review_passed")), "effects": [
                emit(f"You read the {m} again for your own satisfaction."),
                emit("Inspector: \"The review is closed. Enjoy the weather.\"")]},
            {"when": AND(hut, flag(I, "withdrawn")), "effects": [
                emit(f"You read the {m}. Nobody is marking the sheet any more.")]},
            {"when": AND(hut, flag(I, "review_open"), NOT(flag(I, seen))), "effects": [
                setp(I, seen), {"op": "adjust_int", "entity": I, "prop": "score", "delta": 1},
                {"op": "first_match", "arms": [{"when": AND(*[flag(I, f"seen_{r}") for r in READINGS]),
                                                "effects": [{"op": "call", "block": "certify", "args": {}}]}],
                 "else": [emit(LINE[m]),
                          emit("The inspector ticks a box: {inspector.score} of 4 instruments read.")]}]},
            {"when": AND(hut, flag(I, "review_open")), "effects": [
                emit(f"You read the {m} a second time."),
                emit("Inspector: \"I need four different instruments, not one instrument four times.\"")]},
            {"when": hut, "effects": [emit(LINE[m]), emit("Nobody writes it down.")]},
            {"effects": [emit(f"The {m} is down in the hut. Up here there is only wind.")]}])

    request = act("request_review", "Ask the inspector for a review", [
        {"when": NOT(hut), "effects": [emit("You call for a review, but the inspector is down in the hut.")]},
        {"when": flag(I, "review_passed"), "effects": [emit("Inspector: \"You passed already. Go and watch clouds.\"")]},
        {"when": flag(I, "withdrawn"), "effects": [emit("Inspector: \"I have closed my folder for today.\"")]},
        {"when": flag(I, "review_open"), "effects": [
            emit("Inspector: \"The review is open. Four instruments, any order.\"")]},
        {"effects": [setp(I, "review_open"), emit("The inspector opens a folder and uncaps a green pen."),
                     emit("Inspector: \"Read me the barometer, anemometer, gauge and thermometer. Any order.\""),
                     {"op": "first_match", "arms": [{"when": held, "effects": [
                         emit("Inspector: \"You hold a badge already, so this is for the record only.\"")]}],
                      "else": [emit("Inspector: \"Pass, and you earn an observer's badge.\"")]}]}])
    actions = [request] + [reading(m) for m in READINGS] + [
        act("take_logbook", "Take the logbook", [{"effects": [setp(P, "logbook"), emit("You tuck the logbook under your arm.")]}]),
        act("submit_logbook", "Submit the logbook", [
            {"when": flag(P, "logbook"), "effects": [
                emit("The inspector leafs through a season of careful entries."),
                {"op": "call", "block": "award_badge", "args": {}}, setp(I, "withdrawn"),
                setp(I, "review_open", False)]},
            {"effects": [emit("You have no logbook to submit.")]}], allow=hut),
        act("climb_mast", "Climb the mast", [
            {"when": flag(P, "harness"), "effects": [emit("You clip in, climb, and come down windswept.")]},
            {"effects": [setp(P, "struck"), emit("You climb without a harness and the storm finds you first.")]}],
            allow=at("ridge")),
        act("buy_forecast", "Buy a printed forecast", [{"effects": [
            {"op": "adjust_int", "entity": P, "prop": "coins", "delta": -1},
            {"op": "adjust_int", "entity": P, "prop": "forecasts", "delta": 1},
            {"op": "first_match", "arms": [{"when": held, "effects": [
                emit("Inspector: \"Here is your forecast. You already have a badge.\"")]}],
             "else": [setp(P, "badge"), setp(I, "badge_given"),
                      emit("The inspector sells you a forecast and, with a sigh, a badge to go with it.")]}]}],
            allow=AND(hut, {"op": "prop_cmp", "entity": P, "prop": "coins", "cmp": "gte", "value": 1})),
        act("go_up", "Climb to the ridge", [{"effects": [
            {"op": "set_rel", "rel": "located_in", "from": P, "to": "ridge"}, emit("You climb the path to the ridge.")]}],
            allow=hut),
        act("go_down", "Return to the hut", [{"effects": [
            {"op": "set_rel", "rel": "located_in", "from": P, "to": "instrument_hut"},
            emit("You walk back down to the instrument hut.")]}], allow=at("ridge")),
    ]
    bools = ["badge", "badge_given", "review_open", "review_passed", "withdrawn", "logbook", "harness", "struck"] + \
            [f"seen_{r}" for r in READINGS]
    return {
        "schema_version": "thinkbrain-core-exp-1", "world_id": "station_certification",
        "kinds": {"Actor": {"properties": {**{k: {"type": "bool", "default": False} for k in bools},
                                           "score": intp(0, 4), "coins": intp(1, 99), "forecasts": intp(0, 9)}},
                  "Room": {"properties": {}}},
        "relations": {"located_in": {"from_kinds": ["Actor"], "to_kinds": ["Room"], "cardinality": "many_to_one",
                                     "mutable": True}},
        "entities": [{"id": P, "kind": "Actor", "props": {}}, {"id": I, "kind": "Actor", "props": {}},
                     {"id": "instrument_hut", "kind": "Room", "props": {}}, {"id": "ridge", "kind": "Room", "props": {}}],
        "initial_relations": [{"rel": "located_in", "from": P, "to": "instrument_hut"},
                              {"rel": "located_in", "from": I, "to": "instrument_hut"}],
        "blocks": blocks, "actions": actions, "triggers": [], "views": [],
        "endings": [{"id": "struck", "when": flag(P, "struck"), "text": "The storm wins. The station log ends here."},
                    {"id": "two_forecasts", "when": {"op": "prop_cmp", "entity": P, "prop": "forecasts", "cmp": "gte",
                                                     "value": 2},
                     "text": "Two forecasts and no weather left to predict."}],
    }


OPENERS = ["Drill {player.drills}: you tap the barometer glass.",
           "Drill {player.drills}: you reset the alarm lever.",
           "Drill {player.drills}: you check the storm shutters.",
           "Drill {player.drills}: you count the flag halyards.",
           "Drill {player.drills}: you rehearse the radio call sign."]
ASIDES = ["The kettle rattles in sympathy.",
          "A gull watches, unimpressed.",
          "The wind takes notes.",
          "Somewhere a weathervane approves."]
ROOMS = {"instrument_hut": "The hut smells of brass polish and damp paper.",
         "ridge": "Up on the ridge the drill sounds braver.",
         "boathouse": "The boathouse echoes every word back twice."}
DEFAULT_ROOM = "The drill sounds the same anywhere."


def drill():
    has = flag(P, "storm_flag")

    def eq(n):
        return {"op": "prop_eq", "entity": P, "prop": "drills", "value": n}

    def idx(mod):
        return {"rem": [{"sub": [{"prop": {"entity": P, "prop": "drills"}}, {"int": 1}]}, {"int": mod}]}

    milestones = [
        {"when": eq(3), "effects": [emit("[Drill record] Three drills. A routine is forming.")]},
        {"when": eq(12), "effects": [emit("[Drill record] Twelve drills. The station runs like a clock.")]},
        {"when": eq(30), "effects": [setp(P, "ev_30"), setp(P, "storm_flag"),
                                     emit("[Drill record] Thirty drills. The keeper hands you the storm flag."),
                                     emit("It is heavy canvas and smells of salt.")]},
        {"when": eq(60), "effects": [setp(P, "ev_60"), emit("[Drill record] Sixty drills."),
                                     {"op": "first_match", "arms": [{"when": has, "effects": [
                                         emit("The storm flag is folded in your pack, ready.")]}],
                                      "else": [emit("Without a flag you signal with your arms.")]}]},
        {"when": eq(120), "effects": [setp(P, "ev_120"), emit("[Drill record] One hundred and twenty drills."),
                                      {"op": "first_match", "arms": [{"when": has, "effects": [
                                          emit("You raise the storm flag in salute.")]}]},
                                      emit("The keeper writes your name in the margin.")]},
        {"when": eq(300), "effects": [setp(P, "ev_300"), emit("[Drill record] Three hundred drills."),
                                      emit("The alarm lever has worn a groove to fit your hand.")]},
        {"when": eq(600), "effects": [setp(P, "ev_600"), emit("[Drill record] Six hundred drills."),
                                      emit("The station could run itself, but it prefers you.")]},
        {"when": eq(1000), "effects": [setp(P, "ev_1000"), emit("[Drill record] One thousand drills."),
                                       emit("The keeper asks whether you used a script.")]},
    ]
    fx = [{"op": "adjust_int", "entity": P, "prop": "drills", "delta": 1},
          {"op": "emit", "select": {"index": idx(len(OPENERS)), "texts": OPENERS}},
          {"op": "emit", "select": {"index": idx(len(ASIDES)), "texts": ASIDES}},
          {"op": "first_match", "arms": [{"when": at(r), "effects": [emit(t)]} for r, t in ROOMS.items()],
           "else": [emit(DEFAULT_ROOM)]},
          {"op": "first_match", "arms": milestones}]
    rooms = list(ROOMS) + ["lighthouse"]
    actions = [act("drill", "Run a storm drill", [{"effects": fx}], category="drill"),
               act("hoist_storm_flag", "Hoist the storm flag", [
                   {"when": has, "effects": [setp(P, "hoisted"), emit("The storm flag cracks open in the wind.")]},
                   {"effects": [emit("You have no storm flag to hoist.")]}], category="drill"),
               act("drill_in_hut", "Drill in the hut", [
                   {"when": at("instrument_hut"), "effects": [emit("The hut has its own drill card. You follow it.")]}],
                   allow=at("instrument_hut"), category="drill")]
    for r in rooms:
        actions.append(act(f"go_{r}", f"Go to {r}", [{"effects": [
            {"op": "set_rel", "rel": "located_in", "from": P, "to": r}, emit(f"You go to the {r}.")]}],
            category="move"))
    boolp = {"type": "bool", "default": False}
    return {
        "schema_version": "thinkbrain-core-exp-1", "world_id": "station_drill",
        "kinds": {"Actor": {"properties": {"drills": intp(0, 100000),
                                           **{k: boolp for k in ["storm_flag", "hoisted", "ev_30", "ev_60", "ev_120",
                                                                 "ev_300", "ev_600", "ev_1000"]}}},
                  "Room": {"properties": {}}},
        "relations": {"located_in": {"from_kinds": ["Actor"], "to_kinds": ["Room"], "cardinality": "many_to_one",
                                     "mutable": True}},
        "entities": [{"id": P, "kind": "Actor", "props": {}}] + [{"id": r, "kind": "Room", "props": {}} for r in rooms],
        "initial_relations": [{"rel": "located_in", "from": P, "to": "lighthouse"}],
        "blocks": {}, "actions": actions, "triggers": [], "views": [],
        "endings": [{"id": "hoisted", "when": flag(P, "hoisted"), "text": "The storm flag flies over the station."}],
    }


if __name__ == "__main__":
    which = sys.argv[1] if len(sys.argv) > 1 else "certification"
    if which == "certification":
        out = certification()
    elif which == "author":
        out = {"schema_version": "thinkbrain-author-exp-1", "world_id": "station_certification",
               "core": {k: v for k, v in certification().items() if k not in ("schema_version", "world_id")},
               "presets": []}
    elif which == "drill":
        out = drill()
    else:
        sys.exit(f"unknown world {which}")
    json.dump(out, sys.stdout, indent=1, ensure_ascii=False)
    sys.stdout.write("\n")
