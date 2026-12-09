"""Response-table measurement on Secret's bartender surface (talk and lick).

    python3 -I tools/response_table/bartender_measure.py <secret-root> <thinkbrain-bin> <out-dir> [admission]

[admission] is the comparison envelope: `expanded` (provisional N, Secret's target; needs a CLI
from #61) packs counter bits 128 per kind; the default `workshop-experimental` uses 32.

<secret-root> must be sillymotives/The-Secret-That-Wasn-t at
5c4eec8021ef48ac87d4211b8cc194e8faba820a (the commit Kai's Last Orders notes pin).

It lowers the bartender's two dialogue surfaces into raw Core in two candidate shapes, compiles
both with the real Core, and replays random flag states and repeated talks through `thinkbrain run`
against Python's own functions (game/bartender_dialogue.py). Nothing here is a preset or a
public format; it measures what a shared response-table lowering would cost.

Surfaces:
- talk: ranked rules (largest required flag set wins; stable insertion order on ties), a
  per-rule rotating line, and a modifier (first state in MODIFIER_ORDER that is set and not
  consumed by the rule), rotated by the same counter.
- lick: ordered combination table, then an ordered single-flag priority list, then "normal";
  each key rotates its own pool.

Counters: Python keeps unbounded per-key integers (bartender_talk_counts, flavour_counts), but
they are read only as index % len(pool) and every pool here has two entries, so one phase bit
per key reproduces the observable behaviour exactly.
"""
from __future__ import annotations

import itertools
import json
import random
import subprocess
import sys
from pathlib import Path

PIN = "5c4eec8021ef48ac87d4211b8cc194e8faba820a"


# Phase bits live on counter entities (Core caps a kind at 32 properties); ENTITY maps a
# property name to the entity that holds it. Filled in by lower().
ENTITY: dict[str, str] = {}
# Properties per counter kind: 32 under conservative S, 128 under provisional N.
PER_KIND = 32


def flag(f, v=True):
    return {"op": "prop_eq", "entity": ENTITY.get(f, "bar"), "prop": f, "value": v}


def setp(f, v):
    return {"op": "set_prop", "entity": ENTITY.get(f, "bar"), "prop": f, "value": v}


def all_of(fs):
    return {"op": "and", "items": [flag(f) for f in sorted(fs)]} if len(fs) > 1 else flag(next(iter(fs)))


def lit(s):
    return s.replace("{", "{{").replace("}", "}}")


def rotate(key, lines):
    """Emit lines[phase] and flip the key's phase bit (two-line pools)."""
    assert len(lines) == 2
    p = f"ph_{key}"
    return {"op": "first_match", "arms": [
        {"when": flag(p, False), "effects": [{"op": "emit", "text": lit(lines[0])}, setp(p, True)]},
        {"when": {"op": "true"}, "effects": [{"op": "emit", "text": lit(lines[1])}, setp(p, False)]}]}


def lower(b, shape):
    rules = sorted(enumerate(b.BARTENDER_DIALOGUE_RULES), key=lambda ir: (-len(ir[1].required), ir[0]))
    talk_flags = sorted(set().union(*[r.required for r in b.BARTENDER_DIALOGUE_RULES]) | set(b.MODIFIER_ORDER))
    lick_flags = sorted(set(b.BARTENDER_LICK_PRIORITY) | set().union(*[s for _, s in b.BARTENDER_LICK_COMBINATIONS]))
    flags = sorted(set(talk_flags) | set(lick_flags))
    phases = [r.key for _, r in rules] + list(b.BARTENDER_LICK_POOLS)
    props = {f: {"type": "bool", "default": False} for f in flags}
    phase_props = [f"ph_{k}" for k in phases] + (["ph_scratch"] if shape != "inline" else [])
    if shape in ("scratch", "tight"):
        phase_props += [f"used_{m}" for m in b.MODIFIER_ORDER]
    if shape == "tight":
        phase_props.append("matched")
    ENTITY.clear()
    kinds = {}
    for i in range(0, len(phase_props), PER_KIND):
        chunk = phase_props[i:i + PER_KIND]
        kinds[f"Phases{i // PER_KIND}"] = {"properties": {p: {"type": "bool", "default": False} for p in chunk}}
        for p in chunk:
            ENTITY[p] = f"phases{i // PER_KIND}"
    blocks = {}

    def modifier_arms(consumed, phase_key):
        """Modifier: first state in MODIFIER_ORDER set and not consumed; same index as the rule."""
        arms = []
        for state in b.MODIFIER_ORDER:
            if state in consumed:
                continue
            lines = b.MODIFIER_LINES[state]
            # index % 2 is the rule's phase *before* it flips: read it first.
            arms.append({"when": flag(state), "effects": [{"op": "first_match", "arms": [
                {"when": flag(f"ph_{phase_key}", False), "effects": [{"op": "emit", "text": lit(lines[0])}]},
                {"when": {"op": "true"}, "effects": [{"op": "emit", "text": lit(lines[1])}]}]}]})
        return {"op": "first_match", "arms": arms}

    talk_arms = []
    for _, r in rules:
        line = r.lines
        if shape == "inline":
            mod = modifier_arms(r.required, r.key)
        elif shape == "tight":
            mod = None  # emitted by the shared chain after the table
        elif shape == "scratch":
            # Mark what the rule consumes and copy its phase; one shared chain runs after the table.
            mod = {"op": "first_match", "arms": [{"when": {"op": "true"}, "effects":
                [setp(f"used_{m}", True) for m in sorted(r.required) if m in b.MODIFIER_LINES] + [
                {"op": "first_match", "arms": [
                    {"when": flag(f"ph_{r.key}", False), "effects": [setp("ph_scratch", False)]},
                    {"when": {"op": "true"}, "effects": [setp("ph_scratch", True)]}]}]}]}
        else:
            # shared: one modifier block per distinct consumed set (rules share them).
            name = "mod_" + "_".join(sorted(r.required))
            if name not in blocks:
                # the phase bit is passed by reading a scratch copy the caller sets.
                arms = []
                for state in b.MODIFIER_ORDER:
                    if state in r.required:
                        continue
                    lines = b.MODIFIER_LINES[state]
                    arms.append({"when": flag(state), "effects": [{"op": "first_match", "arms": [
                        {"when": flag("ph_scratch", False), "effects": [{"op": "emit", "text": lit(lines[0])}]},
                        {"when": {"op": "true"}, "effects": [{"op": "emit", "text": lit(lines[1])}]}]}]})
                blocks[name] = {"params": {}, "effects": [{"op": "first_match", "arms": arms}]}
            mod = {"op": "first_match", "arms": [
                {"when": flag(f"ph_{r.key}", False), "effects": [setp("ph_scratch", False)]},
                {"when": {"op": "true"}, "effects": [setp("ph_scratch", True)]}]}
            mod = {"op": "first_match", "arms": [{"when": {"op": "true"}, "effects": [mod, {"op": "call", "block": name, "args": {}}]}]}
        if shape == "tight":
            p = f"ph_{r.key}"
            talk_arms.append({"when": all_of(r.required), "effects":
                [setp(f"used_{m}", True) for m in sorted(r.required) if m in b.MODIFIER_LINES]
                + [setp("matched", True), {"op": "first_match", "arms": [
                    {"when": flag(p, False), "effects": [{"op": "emit", "text": lit(line[0])}, setp("ph_scratch", False), setp(p, True)]},
                    {"when": {"op": "true"}, "effects": [{"op": "emit", "text": lit(line[1])}, setp("ph_scratch", True), setp(p, False)]}]}]})
            continue
        talk_arms.append({"when": all_of(r.required), "effects": [
            {"op": "first_match", "arms": [
                {"when": flag(f"ph_{r.key}", False), "effects": [{"op": "emit", "text": lit(line[0])}]},
                {"when": {"op": "true"}, "effects": [{"op": "emit", "text": lit(line[1])}]}]},
            mod,
            {"op": "first_match", "arms": [
                {"when": flag(f"ph_{r.key}", False), "effects": [setp(f"ph_{r.key}", True)]},
                {"when": {"op": "true"}, "effects": [setp(f"ph_{r.key}", False)]}]}]})
    talk_arms.append({"when": {"op": "true"}, "effects": [{"op": "emit", "text": "(fallback speech)"}]})
    talk_effects = [{"op": "first_match", "arms": talk_arms}]
    if shape in ("scratch", "tight"):
        chain = []
        for state in b.MODIFIER_ORDER:
            lines = b.MODIFIER_LINES[state]
            chain.append({"when": {"op": "and", "items": [flag(state), flag(f"used_{state}", False)]}, "effects": [
                {"op": "first_match", "arms": [
                    {"when": flag("ph_scratch", False), "effects": [{"op": "emit", "text": lit(lines[0])}]},
                    {"when": {"op": "true"}, "effects": [{"op": "emit", "text": lit(lines[1])}]}]}]})
        # Only a matched rule sets used_*/ph_scratch; the fallback must print no modifier.
        any_rule = flag("matched") if shape == "tight" else {"op": "or", "items": [all_of(r.required) for _, r in rules]}
        talk_effects.append({"op": "first_match", "arms": [{"when": any_rule, "effects": [{"op": "first_match", "arms": chain}]}]})
        talk_effects += [setp(f"used_{m}", False) for m in b.MODIFIER_ORDER]
        if shape == "tight":
            talk_effects.append(setp("matched", False))

    lick_arms = [{"when": all_of(req), "effects": [rotate(key, [" | ".join(x) for x in b.BARTENDER_LICK_POOLS[key]])]}
                 for key, req in b.BARTENDER_LICK_COMBINATIONS]
    lick_arms += [{"when": flag(key), "effects": [rotate(key, [" | ".join(x) for x in b.BARTENDER_LICK_POOLS[key]])]}
                  for key in b.BARTENDER_LICK_PRIORITY]
    lick_arms.append({"when": {"op": "true"}, "effects": [rotate("normal", [" | ".join(x) for x in b.BARTENDER_LICK_POOLS["normal"]])]})

    actions = [
        {"id": "talk", "label": "Talk", "params": {}, "allow_when": {"op": "true"}, "discover_when": {"op": "true"},
         "rules": [{"when": {"op": "true"}, "effects": talk_effects}]},
        {"id": "lick", "label": "Lick", "params": {}, "allow_when": {"op": "true"}, "discover_when": {"op": "true"},
         "rules": [{"when": {"op": "true"}, "effects": [{"op": "first_match", "arms": lick_arms}]}]},
    ]
    for f in flags:  # test harness only: toggles to reach any flag state
        actions.append({"id": f"set_{f}", "label": f"set {f}", "params": {}, "allow_when": {"op": "true"},
                        "discover_when": {"op": "false"}, "rules": [{"when": {"op": "true"}, "effects": [
                            setp(f, True)]}]})
    world = {"schema_version": "thinkbrain-core-exp-1", "world_id": f"bartender_{shape}",
             "kinds": {"Bartender": {"properties": props}, **kinds},
             "entities": [{"id": "bar", "kind": "Bartender", "props": {}}]
                         + [{"id": k.lower(), "kind": k, "props": {}} for k in kinds],
             "relations": {}, "initial_relations": [], "predicates": {}, "triggers": [], "endings": [],
             "views": [{"id": "v", "title": "Bar", "sections": [{"kind": "text", "text": "bar"}]}],
             "actions": actions}
    if blocks:
        world["blocks"] = blocks
    talk_only = json.dumps(actions[0], ensure_ascii=False, separators=(",", ":")).encode()
    lick_only = json.dumps(actions[1], ensure_ascii=False, separators=(",", ":")).encode()
    block_bytes = len(json.dumps(blocks, ensure_ascii=False, separators=(",", ":")).encode()) if blocks else 0
    return world, flags, {"talk_action_bytes": len(talk_only), "lick_action_bytes": len(lick_only),
                          "shared_blocks_bytes": block_bytes, "shared_blocks": len(blocks),
                          "phase_bits": len(phase_props), "counter_entities": len(kinds)}


def python_talk(b, flags, counts):
    rule = b.match_dialogue_rule(flags)
    if rule is None:
        return ["(fallback speech)"]
    index = counts.get(rule.key, 0)
    out = [rule.lines[index % len(rule.lines)]]
    mod = b.choose_modifier(flags, rule.required, index)
    if mod:
        out.append(mod)
    counts[rule.key] = index + 1
    return out


def python_lick(b, flags, counts):
    key, pool = b.bartender_lick_pool(flags)
    index = counts.get(key, 0)
    counts[key] = index + 1
    return [" | ".join(pool[index % len(pool)])]


def nodes(x):
    return 1 + (sum(nodes(v) for v in x.values()) if isinstance(x, dict) else sum(nodes(v) for v in x) if isinstance(x, list) else 0)


def main():
    global PER_KIND
    secret, binary, out = sys.argv[1:4]
    admission = sys.argv[4] if len(sys.argv) > 4 else "workshop-experimental"
    PER_KIND = 128 if admission == "expanded" else 32
    head = subprocess.run(["git", "-C", secret, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    assert head == PIN, head
    sys.path.insert(0, secret)
    from game import bartender_dialogue as b
    Path(out).mkdir(parents=True, exist_ok=True)
    report = {"secret_commit": PIN}

    # 1. Ranked selection == ordered first-match after a stable sort, over every flag subset.
    talk_flags = sorted(set().union(*[r.required for r in b.BARTENDER_DIALOGUE_RULES]))
    ordered = sorted(enumerate(b.BARTENDER_DIALOGUE_RULES), key=lambda ir: (-len(ir[1].required), ir[0]))
    for bits in range(1 << len(talk_flags)):
        fs = frozenset(f for i, f in enumerate(talk_flags) if bits >> i & 1)
        want = b.match_dialogue_rule(fs)
        got = next((r for _, r in ordered if r.required <= fs), None)
        assert want is got, fs
    report["ranked_equals_sorted_ordered"] = {"flag_subsets_checked": 1 << len(talk_flags), "rules": len(ordered)}

    src = Path(secret, "game/bartender_dialogue.py").read_bytes()
    report["python_source_bytes"] = {"bartender_dialogue.py": len(src)}

    rng = random.Random(7)
    for shape in ("inline", "shared", "scratch", "tight"):
        world, flags, sizes = lower(b, shape)
        path = Path(out, f"bartender_{shape}.json")
        raw = json.dumps(world, ensure_ascii=False, separators=(",", ":"))
        path.write_text(raw)
        v = subprocess.run([binary, "validate", str(path)], capture_output=True, text=True)
        vx = subprocess.run([binary, "validate", str(path), "--admission", admission],
                            capture_output=True, text=True)
        entry = dict(sizes, world_bytes=len(raw.encode()), world_nodes=nodes(world),
                     validate_conservative_S=(v.stdout + v.stderr).strip()[:200],
                     **{f"validate_{admission}": (vx.stdout + vx.stderr).strip()[:200]})
        # 2. Behaviour: random flag states, each talked to / licked several times.
        cases, mismatches = 0, 0
        for trial in range(120):
            fs = frozenset(f for f in flags if rng.random() < 0.3)
            ops = [rng.choice(["talk", "lick"]) for _ in range(6)]
            events = [{"kind": "player_action", "action_id": f"set_{f}", "bindings": {}} for f in sorted(fs)]
            events += [{"kind": "player_action", "action_id": o, "bindings": {}} for o in ops]
            ev = Path(out, "events.json")
            ev.write_text(json.dumps(events))
            # Behaviour only; the opt-in admission is used so an over-S shape can still run.
            res = json.loads(subprocess.run([binary, "run", str(path), "--events", str(ev), "--json",
                                             "--admission", admission],
                                            capture_output=True, text=True).stdout)
            narr = [s["outcome"].get("narrative", []) for s in res["steps"]][len(fs):]
            tc, lc = {}, {}
            for o, got in zip(ops, narr):
                want = python_talk(b, fs, tc) if o == "talk" else python_lick(b, fs, lc)
                cases += 1
                mismatches += want != got
        entry["behaviour"] = {"random_states": 120, "commands": cases, "mismatches": mismatches}
        report[shape] = entry
        print(shape, json.dumps(entry))
    json.dump(report, open(Path(out, "report.json"), "w"), indent=1)


if __name__ == "__main__":
    main()
