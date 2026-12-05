#!/usr/bin/env python3
"""exp-1 acceptance fixture for LO #27 (wrong-place drink obsession). Strings are copied from the
pinned production source game/transactional_drink_obsession.py @ 5c4eec8021ef (static reference
bundle, KAI-019). One attempt counter; no phase state. Usage: gen_thirst.py <room> > world.json"""
import json, sys, textwrap
room = sys.argv[1] if len(sys.argv) > 1 else "forest_path"
OPEN = ["You reach for a glass that is emphatically not here.",
 "You raise an imaginary pint to absolutely nobody.",
 "You stare hopefully at your empty hand.",
 "You mime taking a long drink from the surrounding atmosphere.",
 "You check the immediate area for emergency ale. Again.",
 "You perform the ancient ritual of looking thirsty at architecture."]
THOUGHT = ['"Am I an alcoholic?"',
 '"Damn... was there something else in that first drink? Kind of want to, er... drink."',
 '"This is becoming less of a request and more of a lifestyle."',
 '"I do understand that drinks normally require... drinks, right?"',
 '"Maybe the tavern has ruined beverages everywhere else for me."',
 '"I am beginning to miss that deeply suspicious ale."',
 '"At some point thirst became a side quest."']
ROOM = {"root_cellar": "The cellar contains several liquids. Every single one is a terrible candidate.",
 "cave_entrance": "The cave entrance offers darkness, damp stone, and absolutely no table service.",
 "cave_chamber": "The cave contains monsters, bones, and no functioning bar staff.",
 "forest_path": "The forest remains stubbornly unlicensed."}
DEFAULT_ROOM = "The universe declines to provide a drink here."
ART = textwrap.dedent(r"""
      .  o    *  .
        .-~~~~-.
      .'  ???   '.
     /  ~~~~~~~~  \
    |  ~~~ /\ ~~~  |
     \ ~~~ \/ ~~~ /
      '.  ~~~~  .'
       '-.____.-'
          |  |
         _[==]_
       .--------.
      '=========='
""").strip("\n")
P = "player"
emit = lambda t: {"op": "emit", "text": t}
at = lambda r: {"op": "rel_has", "rel": "located_in", "from": P, "to": r}
eq = lambda n: {"op": "prop_eq", "entity": P, "prop": "attempts", "value": n}
has = {"op": "prop_eq", "entity": P, "prop": "has_drink", "value": True}
setp = lambda p: {"op": "set_prop", "entity": P, "prop": p, "value": True}
def idx(mod): return {"rem": [{"sub": [{"prop": {"entity": P, "prop": "attempts"}}, {"int": 1}]}, {"int": mod}]}
head = lambda n, t: emit(t)
milestones = [
 {"when": eq(5), "effects": [emit("[Drink obsession milestone] Five attempts. This is becoming a pattern.")]},
 {"when": eq(10), "effects": [emit("[Drink obsession milestone] Ten attempts. This has officially become a habit.")]},
 {"when": eq(20), "effects": [setp("ev_20"), setp("has_drink"),
   emit("[Drink obsession milestone] Twenty attempts. Reality has filed a complaint."), emit("There is a small pop."),
   emit(ART), emit("A sealed drink appears in your hand."), emit("It is cold. It is real."), emit("The universe has capitulated.")]},
 {"when": eq(50), "effects": [setp("ev_50"), emit("[Drink obsession milestone] Fifty attempts."),
   {"op": "first_match", "arms": [{"when": has, "effects": [emit("You are carrying a perfectly valid ending."),
      emit("You have chosen instead to keep trying to drink the atmosphere.")]}],
    "else": [emit("Somewhere, the bartender feels a disturbance in the ale.")]}]},
 {"when": eq(100), "effects": [setp("ev_100"), emit("[Drink obsession milestone] Attempt 100."),
   {"op": "first_match", "arms": [{"when": has, "effects": [emit("You still have a perfectly valid ending in your pocket.")]}]},
   emit("This is no longer thirst."), emit("This is a completed research programme.")]},
 {"when": eq(250), "effects": [setp("ev_250"), emit("[Drink obsession milestone] Attempt 250."),
   emit("You have now attempted to drink the atmosphere two hundred and fifty times."),
   emit("The atmosphere has retained legal counsel.")]},
 {"when": eq(500), "effects": [setp("ev_500"), emit("[Drink obsession milestone] Attempt 500."),
   emit("This stopped being a habit several hundred attempts ago."), emit("It is now infrastructure.")]},
 {"when": eq(1000), "effects": [setp("ev_1000"), emit("[Drink obsession milestone] Attempt 1000."),
   emit("One thousand attempts."), emit("Please tell me you ran scripts.")]},
]
drink_fx = [
 {"op": "adjust_int", "entity": P, "prop": "attempts", "delta": 1},
 {"op": "emit", "select": {"index": idx(6), "texts": [f"Attempt {{player.attempts}}: {o}" for o in OPEN]}},
 {"op": "emit", "select": {"index": idx(7), "texts": THOUGHT}},
 {"op": "first_match", "arms": [{"when": at(r), "effects": [emit(t)]} for r, t in ROOM.items()],
  "else": [emit(DEFAULT_ROOM)]},
 {"op": "first_match", "arms": milestones},
]
boolp = lambda: {"type": "bool", "default": False}
world = {
 "schema_version": "thinkbrain-core-exp-1", "world_id": "thirst_fixture",
 "kinds": {"Actor": {"properties": {"attempts": {"type": "int", "default": 0, "min": 0, "max": 100000,
     "overflow_policy": "clamp", "underflow_policy": "clamp"},
   **{k: boolp() for k in ["has_drink", "victory", "ev_20", "ev_50", "ev_100", "ev_250", "ev_500", "ev_1000"]}}},
  "Room": {"properties": {}}},
 "relations": {"located_in": {"from_kinds": ["Actor"], "to_kinds": ["Room"], "cardinality": "many_to_one", "mutable": True}},
 "entities": [{"id": P, "kind": "Actor", "props": {}}] + [{"id": r, "kind": "Room", "props": {}} for r in
   ["tavern", "root_cellar", "cave_entrance", "cave_chamber", "forest_path"]],
 "initial_relations": [{"rel": "located_in", "from": P, "to": room}],
 "actions": [
  {"id": "drink", "category": "t", "label": "Drink", "params": {},
   "allow_when": {"op": "not", "item": at("tavern")}, "discover_when": {"op": "true"},
   "rules": [{"effects": drink_fx}]},
  {"id": "drink_impossible", "category": "t", "label": "Drink the Impossible Drink", "params": {},
   "allow_when": {"op": "true"}, "discover_when": {"op": "true"},
   "rules": [{"when": has, "effects": [{"op": "set_prop", "entity": P, "prop": "has_drink", "value": False}, setp("victory"),
      emit("You break the seal."), emit("It tastes like every drink you tried to summon and none of them."),
      emit("Rain. Smoke. Ale. Cold stone. Something faintly impossible."),
      emit("The tavern, the cave, the forest, the treasure... all of it seems suddenly very far away."),
      emit("You were never looking for the secret."), emit("You were thirsty."), emit("And now you are not.")]},
     {"effects": [emit("You do not have an Impossible Drink.")]}]},
  {"id": "go_tavern", "category": "t", "label": "Go to the tavern", "params": {},
   "allow_when": {"op": "true"}, "discover_when": {"op": "true"},
   "rules": [{"effects": [{"op": "set_rel", "rel": "located_in", "from": P, "to": "tavern"}, emit("You walk into the tavern.")]}]},
 ],
 "views": [], "triggers": [],
 "endings": [{"id": "impossible_drink", "when": {"op": "prop_eq", "entity": P, "prop": "victory", "value": True}, "text": "You win."}],
}
json.dump(world, sys.stdout, indent=1, ensure_ascii=False)
