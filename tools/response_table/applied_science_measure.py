"""Distinct-signature accounting measured on Secret's "Applied Science" milestone.

    python3 -I tools/response_table/applied_science_measure.py <secret-root> <thinkbrain-N-bin> <out-dir>

<secret-root>: sillymotives/The-Secret-That-Wasn-t at 5c4eec80 (Kai's pinned commit).
<thinkbrain-N-bin>: a CLI that offers `--admission expanded` (provisional N, #61).

Python semantics (game/transactional_interactions.py `_record_optional`), confirmed by
driving the real game:
- every recorded optional interaction whose item is the bartender's left boot adds its
  normalised *target string* to `boot_targets_seen` (deduplicated, any verb);
- at five distinct targets, `applied_science` is noted once (achievement + Kairos check);
- the generic fallback records *any* typed target, known to the world or not
  ("use boot on nonsense words" counts).

This tool:
1. drives the real Python game with random boot-use sequences and records, per command,
   whether it was recorded, its target string, and when the milestone fired;
2. lowers the accounting into raw Core in two representations and validates them under
   provisional N (`--admission expanded`) and, for comparison, conservative S:
   - bits: one seen-bit per known target on accounting entities (N: 128 props per kind);
   - entity_prop: a `boot_seen` property on the target kind plus one parameterised block
     `account(target)` shared by every boot interaction;
3. replays every Python sequence through `thinkbrain run` in both representations and
   compares the milestone step. Known-target sequences must match exactly. Free-text
   targets have no Core entity (events carry entity bindings, not text): they are mapped to
   an `unknown` bucket so the divergence can be counted, not hidden.
"""
from __future__ import annotations

import contextlib
import io
import json
import random
import subprocess
import sys
from pathlib import Path

PIN = "5c4eec8021ef48ac87d4211b8cc194e8faba820a"
BOOT = "bartender's left boot"


def python_sequences(secret, n_seq, length, unknown_rate, seed):
    sys.path.insert(0, secret)
    import game.interactions as I
    from game.game import Game
    from game.items import Item

    known = set()
    for name, table in vars(I).items():
        if name.isupper() and isinstance(table, dict):
            for k in table:
                if isinstance(k, tuple) and len(k) >= 3 and isinstance(k[2], str):
                    known.add(k[2])
    known |= set(getattr(I, "TARGET_ALIASES", {}).values())
    known = sorted(known)
    nonsense = [f"thing number {i}" for i in range(12)]
    rng = random.Random(seed)
    out = []
    for s in range(n_seq):
        g = Game(seed=s)
        g.player.add_item(Item(BOOT, "Evidence."))
        g.bartender_boot_stolen = True
        rows = []
        for i in range(length):
            free = rng.random() < unknown_rate
            target = rng.choice(nonsense) if free else rng.choice(known)
            verb = rng.choice(["use", "rub"])
            before = set(g.boot_targets_seen)
            count_before = g.optional_interaction_count
            with contextlib.redirect_stdout(io.StringIO()):
                g.handle_command(f"{verb} boot on {target}")
            added = sorted(set(g.boot_targets_seen) - before)
            rows.append({
                "cmd": f"{verb} boot on {target}", "target": target, "free_text": free,
                "recorded": g.optional_interaction_count > count_before,
                "added": added, "seen": len(g.boot_targets_seen),
                "milestone": "applied_science" in g.run_ledger.notable_events,
            })
        out.append(rows)
    return known, out


def lower(known, shape):
    ids = {t: "t_" + "".join(c if c.isalnum() else "_" for c in t) for t in known}
    ids["<unknown>"] = "t_unknown"
    kinds = {"Target": {"properties": {"name": {"type": "text", "default": "", "max_bytes": 64}}}}
    acct = {"count": {"type": "int", "default": 0, "min": 0, "max": 5, "overflow_policy": "clamp", "underflow_policy": "clamp"},
            "applied_science": {"type": "bool", "default": False}}
    entities = [{"id": ids[t], "kind": "Target", "props": {"name": t}} for t in ids]
    note = {"op": "first_match", "arms": [{"when": {"op": "and", "items": [
        {"op": "prop_cmp", "entity": "acct", "prop": "count", "cmp": "gte", "value": 5},
        {"op": "prop_eq", "entity": "acct", "prop": "applied_science", "value": False}]},
        "effects": [{"op": "set_prop", "entity": "acct", "prop": "applied_science", "value": True},
                    {"op": "emit", "text": "Achievement: Applied Science"}]}]}
    blocks = {}
    if shape == "bits":
        # One seen-bit per known target, spread over accounting kinds of at most 128 props (N).
        names = [f"seen_{ids[t]}" for t in ids]
        holder = {}
        per = 126
        for i in range(0, len(names), per):
            kname = f"Acct{i // per}"
            props = {p: {"type": "bool", "default": False} for p in names[i:i + per]}
            if i == 0:
                props.update(acct)
            kinds[kname] = {"properties": props}
            entities.append({"id": "acct" if i == 0 else f"acct{i // per}", "kind": kname, "props": {}})
            for p in names[i:i + per]:
                holder[p] = "acct" if i == 0 else f"acct{i // per}"
        arms = []
        for t, eid in ids.items():
            p = f"seen_{eid}"
            arms.append({"when": {"op": "not", "item": {"op": "entity_neq", "a": "$target", "b": eid}}, "effects": [
                {"op": "first_match", "arms": [{"when": {"op": "prop_eq", "entity": holder[p], "prop": p, "value": False}, "effects": [
                    {"op": "set_prop", "entity": holder[p], "prop": p, "value": True},
                    {"op": "adjust_int", "entity": "acct", "prop": "count", "delta": 1}]}]}]})
        account = [{"op": "first_match", "arms": arms}, note]
    else:
        kinds["Target"]["properties"]["boot_seen"] = {"type": "bool", "default": False}
        kinds["Acct0"] = {"properties": acct}
        entities.append({"id": "acct", "kind": "Acct0", "props": {}})
        blocks["account_boot_target"] = {"params": {"target": "Target"}, "effects": [
            {"op": "first_match", "arms": [{"when": {"op": "prop_eq", "entity": "$target", "prop": "boot_seen", "value": False}, "effects": [
                {"op": "set_prop", "entity": "$target", "prop": "boot_seen", "value": True},
                {"op": "adjust_int", "entity": "acct", "prop": "count", "delta": 1}]}]}, note]}
        account = [{"op": "call", "block": "account_boot_target", "args": {"target": "$target"}}]
    world = {"schema_version": "thinkbrain-core-exp-1", "world_id": f"applied_science_{shape}",
             "kinds": kinds, "entities": entities, "relations": {}, "initial_relations": [],
             "predicates": {}, "triggers": [], "endings": [],
             "views": [{"id": "v", "title": "Tavern", "sections": [{"kind": "text", "text": "tavern"}]}],
             "actions": [{"id": "boot_use", "label": "Use boot on {$target.name}", "params": {"target": "Target"},
                          "allow_when": {"op": "true"}, "discover_when": {"op": "false"},
                          "rules": [{"when": {"op": "true"}, "effects": account}]}]}
    if blocks:
        world["blocks"] = blocks
    return world, ids


def size(obj):
    return len(json.dumps(obj, ensure_ascii=False, separators=(",", ":")).encode())


def main():
    secret, binary, out = sys.argv[1:4]
    head = subprocess.run(["git", "-C", secret, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    assert head == PIN, head
    outd = Path(out)
    outd.mkdir(parents=True, exist_ok=True)
    known, seqs_exact = python_sequences(secret, 60, 14, 0.0, 11)
    _, seqs_mixed = python_sequences(secret, 60, 14, 0.25, 12)
    report = {"secret_commit": PIN, "known_targets": len(known),
              "python_free_text_counts": any(r["free_text"] and r["added"] for s in seqs_mixed for r in s)}
    for shape in ("bits", "entity_prop"):
        world, ids = lower(known, shape)
        path = outd / f"applied_science_{shape}.json"
        path.write_text(json.dumps(world, ensure_ascii=False, separators=(",", ":")))
        val = {}
        for adm in ("conservative", "expanded"):
            v = subprocess.run([binary, "validate", str(path), "--admission", adm], capture_output=True, text=True)
            val[adm] = (v.stdout + v.stderr).strip()[:200]
        action, blocks = world["actions"][0], world.get("blocks", {})
        acct_props = sum(len(k["properties"]) for n, k in world["kinds"].items() if n.startswith("Acct"))
        entry = {"world_bytes": size(world), "accounting_action_bytes": size(action["rules"]),
                 "accounting_block_bytes": size(blocks), "accounting_props": acct_props,
                 "target_kind_props": len(world["kinds"]["Target"]["properties"]),
                 "accounting_entities": sum(1 for e in world["entities"] if e["id"].startswith("acct")),
                 "validate": val}
        for label, seqs in (("known_targets_only", seqs_exact), ("with_free_text", seqs_mixed)):
            same = diverged = 0
            for s, rows in enumerate(seqs):
                events = [{"kind": "player_action", "action_id": "boot_use",
                           "bindings": {"target": ids[r["target"]] if r["target"] in ids else ids["<unknown>"]}}
                          for r in rows if r["recorded"]]
                ev = outd / "events.json"
                ev.write_text(json.dumps(events))
                res = json.loads(subprocess.run([binary, "run", str(path), "--events", str(ev), "--json",
                                                 "--admission", "expanded"], capture_output=True, text=True).stdout)
                core_fire = next((i for i, st in enumerate(res["steps"]) if "Achievement: Applied Science" in st["outcome"].get("narrative", [])), None)
                rec = [r for r in rows if r["recorded"]]
                py_fire = next((i for i, r in enumerate(rec) if r["milestone"]), None)
                if core_fire == py_fire:
                    same += 1
                else:
                    diverged += 1
            entry[label] = {"sequences": len(seqs), "milestone_step_identical": same, "diverged": diverged}
        report[shape] = entry
        print(shape, json.dumps(entry))
    json.dump(report, open(outd / "report.json", "w"), indent=1)
    print(json.dumps({k: report[k] for k in ("known_targets", "python_free_text_counts")}))


if __name__ == "__main__":
    main()
