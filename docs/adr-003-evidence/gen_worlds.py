#!/usr/bin/env python3
"""ADR-003 stress-world generator. Deterministic; every output file is hashed by run_all.sh.

Usage: gen_worlds.py <fixtures/scenarios/locked_door.json> <out_dir>

All worlds are locked_door.json plus synthetic bulk. They are STRESS CASES, not representative
authored worlds. 'valid' families compile; 'adv' families are rejected by the schema *after*
the whole document has been parsed, which is the point (cost of rejecting a hostile document).
"""
import copy, json, os, sys

base = json.load(open(sys.argv[1])); out = sys.argv[2]; os.makedirs(out, exist_ok=True)
CAP_NODES = 700_000
SERIES = [10_000, 25_000, 50_000, 100_000, 200_000, 400_000, 698_000]
PROSE = ("The corridor smells of lamp oil and old paper while the clerks murmur over ledgers "
         "nobody has opened in years. " * 40)[:2000]

def nodes(v):
    if isinstance(v, dict): return 1 + sum(nodes(x) for x in v.values())
    if isinstance(v, list): return 1 + sum(nodes(x) for x in v)
    return 1

def emit(name, w, raw=None):
    s = raw if raw is not None else json.dumps(w, separators=(",", ":"))
    b = s if isinstance(s, bytes) else s.encode()
    open(os.path.join(out, name), "wb").write(b)
    n = nodes(w) if w is not None else -1
    print(f"{name}\t{len(b)}\t{n}")

def world(**kw):
    w = copy.deepcopy(base); w.update(kw); return w

# ---- original named cases (kept for continuity with the first ADR-003 draft) ----
def text_world(world_id, views, variants, quiet):
    w = world(world_id=world_id)
    for i in range(views):
        cond = ({"op": "prop_eq", "entity": "iron_door", "prop": "hidden", "value": True} if quiet else None)
        vs = [{"when": cond or {"op": "prop_eq", "entity": "iron_door", "prop": "locked", "value": (j % 2 == 0)},
               "text": PROSE} for j in range(variants)]
        w["views"].append({"id": f"lore_{i:02d}", "title": f"Lore {i}",
                           "sections": [{"kind": "text", "variants": vs, "fallback": "Nothing of note."}]})
    return w
def and_world(items):
    w = world(world_id="stress_nodes"); w["predicates"] = {"big": {"expr": {"op": "and", "items": [{"op": "true"}] * items}}}; return w
emit("w0_locked_door.json", base)
emit("w1b_text1mib.json", text_world("stress_text", 30, 15, False))
emit("w1_text10mib.json", text_world("stress_text", 30, 162, False))
emit("w1q_text10mib_quiet.json", text_world("stress_text_quiet", 30, 162, True))
for items, name in [(40_000, "w2b_nodes_40k.json"), (330_000, "w2_nodes_near_cap.json"),
                    (349_000, "w2c_nodes_at_cap.json"), (351_000, "w2d_nodes_over_cap.json")]:
    emit(name, and_world(items))

# ---- structure families at increasing node counts ----
def fam_A(n):  # valid: one predicate, flat 'and' of {"op":"true"} (2 nodes / item)
    return and_world(n)
def fam_B(n):  # valid: n small named predicates (8 nodes each)
    w = world(world_id="stress_nodes")
    w["predicates"] = {f"p{i}": {"expr": {"op": "or", "items": [{"op": "true"}, {"op": "false"}]}} for i in range(n)}; return w
def fam_D(n):  # valid: text variants (4 nodes / ~45 B => ~11 B/node, close to authored-world density)
    w = world(world_id="stress_nodes")
    w["views"].append({"id": "lore", "title": "Lore", "sections": [{"kind": "text",
        "variants": [{"when": {"op": "true"}, "text": "A short line of prose."} for _ in range(n)], "fallback": "x"}]}); return w
def adv(value):  # adversarial: unknown top-level key; parsed in full, then rejected by schema
    w = world(world_id="stress_adv"); w["zz"] = value; return w
fams = {
  "A_pred_and":    (fam_A, 2),
  "B_named_preds": (fam_B, 8),
  "D_text_variants": (fam_D, 4),
  "E_adv_ints":    (lambda n: adv([1] * n), 1),
  "F_adv_1key_objs": (lambda n: adv([{"a": 1}] * n), 2),
  "G_adv_wide_obj": (lambda n: adv({f"k{i}": 1 for i in range(n)}), 1),
  "H_adv_empty_objs": (lambda n: adv([{}] * n), 1),
}
for fam, (mk, per) in fams.items():
    for target in SERIES:
        k = max(1, (target - 330) // per)
        w = mk(k)
        while nodes(w) > CAP_NODES - 1: k -= 1; w = mk(k)
        emit(f"s_{fam}_{target // 1000}k.json", w)

# ---- rejected / hostile documents ----
emit("r_bytes_over_cap.json", None, raw=b" " * (10 * 1024 * 1024 + 1))
big = json.dumps(and_world(340_000), separators=(",", ":"))
emit("r_dup_key_late.json", None, raw=(big[:-1] + ',"world_id":"dup"}').encode())          # dup detected last
emit("r_syntax_late.json", None, raw=big[:-1].encode())                                    # truncated at the end
emit("r_utf8_late.json", None, raw=big.encode() + b"\xff")                                # bad UTF-8 at the very end
emit("r_depth_over.json", None, raw=b"[" * 33 + b"]" * 33)
