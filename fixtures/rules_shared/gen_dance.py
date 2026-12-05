#!/usr/bin/env python3
"""exp-1 acceptance fixture for LO #24 (keyless dance-duel route). Prose copied from the pinned
production source game/transactional_parser_friction.py @ 5c4eec8021ef (static reference bundle,
KAI-019). Prose marked NON-ORACLE below is not in the bundle and is authored here.
One shared victory block (`dance_victory`) serves dance, jig and boogie; the key award is a single
conditional inside it. Parser aliases ('dance a jig', 'dance with bartender') are a host/parser
concern and are not representable in Core: they are NOT modelled."""
import json, sys
emit = lambda t: {"op": "emit", "text": t}
B, P = "bartender", "player"
def at(room, who=P): return {"op": "rel_has", "rel": "located_in", "from": who, "to": room}
def flag(ent, p, v=True): return {"op": "prop_eq", "entity": ent, "prop": p, "value": v}
def setp(ent, p, v=True): return {"op": "set_prop", "entity": ent, "prop": p, "value": v}
AND = lambda *i: {"op": "and", "items": list(i)}
NOT = lambda i: {"op": "not", "item": i}
OR = lambda *i: {"op": "or", "items": list(i)}
tav = at("tavern")
had_key = OR(flag(P, "has_key"), flag(B, "key_given"))
LEAD = {"dance": "You sweep across the tavern floor with misplaced confidence.",
        "jig": "Your jig rattles every glass on the bar.",
        "boogie": "You boogie with such conviction that the chairs lose confidence."}
CELLAR = lambda m: [emit(f"You {m} on the cold cellar floor. Your footsteps echo between the casks."),
                    emit("Even the damp stone has better timing.")]
def move_action(m):
    seen = f"seen_{m}"
    return {"id": m, "category": "dance", "label": m.capitalize(), "params": {},
     "allow_when": {"op": "true"}, "discover_when": {"op": "true"}, "rules": [
      {"when": AND(tav, flag(B, "duel_won")), "effects": [emit("You consider an encore. The bartender flinches."),
        emit('Bartender: "Dancing is now forbidden by local ordinance."')]},
      {"when": AND(tav, flag(B, "defeated")), "effects": [emit("You perform a victory dance by the ruined chair."),
        emit('Bartender: "I surrendered the fight, not my right to judge your rhythm."')]},
      {"when": AND(tav, flag(B, "duel_open"), NOT(flag(B, seen))), "effects": [
        setp(B, seen), {"op": "adjust_int", "entity": B, "prop": "score", "delta": 1},
        {"op": "first_match", "arms": [{"when": AND(flag(B, "seen_dance"), flag(B, "seen_jig"), flag(B, "seen_boogie")),
            "effects": [{"op": "call", "block": "dance_victory", "args": {}}]}],
         "else": [emit(LEAD[m]), emit("The bartender marks your score: {bartender.score} of 3 distinct moves."),
                  emit('Bartender: "Keep going. I have not conceded to your knees yet."')]}]},
      {"when": AND(tav, flag(B, "duel_open")), "effects": [emit(f"You repeat your {m}."),
        emit('Bartender: "Repetition? I asked for three DIFFERENT moves."')]},
      {"when": tav, "effects": [emit(f"You perform a {m} between the bar stools."),
        emit("The bartender watches until he is certain it will not become contagious."),
        emit('Bartender: "Next time, buy a drink before you put on a show."')]},
      {"effects": CELLAR(m)}]}
blocks = {"dance_victory": {"params": {}, "effects": [
  emit("Your final flourish strikes the tavern floor like an official verdict."),
  emit("The bartender counters with a surprisingly graceful shuffle."),
  emit("His knees make a noise no knee should make."),
  emit("He drops onto the nearest stool and raises both hands."),
  emit('Bartender: "Fine. FINE. You win. On points and public humiliation."'),
  {"op": "first_match", "arms": [{"when": had_key, "effects": [
     emit('Bartender: "You already have my key. I have nothing left to surrender but dignity."')]}],
   "else": [setp(P, "has_key"), emit("The defeated bartender slides the old cellar key across the bar."),
            emit('Bartender: "Take it. Never tell anyone how you got it."')]},
  setp(B, "defeated"), setp(B, "hostile", False), setp(B, "key_given"), setp(B, "duel_won")]}}
STAKES_KEY = 'Bartender: "You already have my key. Win, and you take what is left of my dignity. Lose, and I tell everybody."'
STAKES_NONE = 'Bartender: "Win, and you get the cellar key. Lose, and I tell everybody."'
challenge = {"id": "challenge", "category": "dance", "label": "Challenge the bartender to a dance-off", "params": {},
 "allow_when": {"op": "true"}, "discover_when": {"op": "true"}, "rules": [
  {"when": NOT(tav), "effects": [emit("You challenge the bartender to a dance-off."), emit("He is not here. Your footwork fails to reach him.")]},
  {"when": flag(B, "duel_won"), "effects": [emit("You challenge the bartender to another dance-off."),
     emit('Bartender: "No. One public humiliation is quite enough."')]},
  {"when": flag(B, "defeated"), "effects": [emit('Bartender: "I already surrendered. My remaining dignity is not a wager."')]},
  {"when": flag(B, "duel_open"), "effects": [emit('Bartender: "We are already duelling. A dance, a jig, and a boogie."'),
     emit('Bartender: "Three different moves. Repetition is not a strategy."')]},
  {"effects": [setp(B, "duel_open"), emit("You challenge the bartender to a dance-off. He accepts with alarming solemnity."),
     emit("He draws a white glove and throws it onto the floor."),
     emit('Bartender: "Three different moves: dance, jig, and boogie. Any order."'),
     {"op": "first_match", "arms": [{"when": had_key, "effects": [emit(STAKES_KEY)]}], "else": [emit(STAKES_NONE)]}]}]}
# NON-ORACLE actions: the production sword/fight/commerce/movement prose is not in the bundle.
def act(i, label, rules, allow=None):
    return {"id": i, "category": "misc", "label": label, "params": {}, "allow_when": allow or {"op": "true"},
            "discover_when": {"op": "true"}, "rules": rules}
actions = [challenge] + [move_action(m) for m in ("dance", "jig", "boogie")] + [
 act("take_sword", "Take the sword", [{"effects": [setp(P, "sword"), emit("You take the sword.")]}]),
 act("fight", "Fight the bartender", [
   {"when": flag(P, "sword"), "effects": [setp(B, "defeated"), setp(B, "hostile", False), setp(B, "key_given"),
      setp(P, "has_key"), emit("The bartender surrenders to the sword and hands over the key.")]},
   {"when": AND(tav, flag(B, "duel_won")), "effects": [emit("Bartender: \"We settled this with dancing.\"")]},
   {"effects": [setp(P, "dead"), emit("The bartender swings a towel. You lose the fight.")]}]),
 act("buy_drink", "Buy a drink", [{"effects": [
   {"op": "adjust_int", "entity": P, "prop": "coins", "delta": -1}, {"op": "adjust_int", "entity": P, "prop": "drinks", "delta": 1},
   {"op": "first_match", "arms": [{"when": had_key, "effects": [emit('Bartender: "You already have my cellar key. Drink up."')]}],
    "else": [setp(P, "has_key"), setp(B, "key_given"), emit("The bartender slides the old cellar key across the bar with your drink.")]}]}],
   allow=AND(tav, {"op": "prop_cmp", "entity": P, "prop": "coins", "cmp": "gte", "value": 1})),
 act("go_north", "Go north", [{"effects": [{"op": "set_rel", "rel": "located_in", "from": P, "to": "root_cellar"}, emit("You climb the stairs north.")]}], allow=tav),
 act("go_south", "Go south", [{"effects": [{"op": "set_rel", "rel": "located_in", "from": P, "to": "tavern"}, emit("You climb the stairs south.")]}], allow=at("root_cellar")),
]
bools = ["has_key", "key_given", "duel_open", "duel_won", "defeated", "hostile", "seen_dance", "seen_jig", "seen_boogie", "sword", "dead"]
world = {"schema_version": "thinkbrain-core-exp-1", "world_id": "dance_fixture",
 "kinds": {"Actor": {"properties": {**{k: {"type": "bool", "default": False} for k in bools},
    "hostile": {"type": "bool", "default": True},
    "score": {"type": "int", "default": 0, "min": 0, "max": 3, "overflow_policy": "clamp", "underflow_policy": "clamp"},
    "coins": {"type": "int", "default": 1, "min": 0, "max": 99, "overflow_policy": "clamp", "underflow_policy": "clamp"},
    "drinks": {"type": "int", "default": 0, "min": 0, "max": 9, "overflow_policy": "clamp", "underflow_policy": "clamp"}}},
  "Room": {"properties": {}}},
 "relations": {"located_in": {"from_kinds": ["Actor"], "to_kinds": ["Room"], "cardinality": "many_to_one", "mutable": True}},
 "entities": [{"id": P, "kind": "Actor", "props": {}}, {"id": B, "kind": "Actor", "props": {}},
              {"id": "tavern", "kind": "Room", "props": {}}, {"id": "root_cellar", "kind": "Room", "props": {}}],
 "initial_relations": [{"rel": "located_in", "from": P, "to": "tavern"}, {"rel": "located_in", "from": B, "to": "tavern"}],
 "blocks": blocks, "actions": actions, "triggers": [], "views": [],
 "endings": [{"id": "dead", "when": flag(P, "dead"), "text": "You lose."},
             {"id": "two_drinks", "when": {"op": "prop_cmp", "entity": P, "prop": "drinks", "cmp": "gte", "value": 2}, "text": "You lose."}]}
json.dump(world, sys.stdout, indent=1, ensure_ascii=False)
