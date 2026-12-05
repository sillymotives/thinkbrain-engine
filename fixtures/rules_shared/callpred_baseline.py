#!/usr/bin/env python3
"""Authoring-only baseline (no engine change): replace repeated parameter-free predicate subtrees
with `call_pred` over new zero-parameter predicates. Usage: callpred_baseline.py in.json out.json [MIN]"""
import json, sys, collections
MIN = int(sys.argv[3]) if len(sys.argv) > 3 else 60
w = json.load(open(sys.argv[1]))
key = lambda e: json.dumps(e, sort_keys=True, separators=(',', ':'))
cnt = collections.Counter()
def subtrees(x):
    if isinstance(x, dict):
        if 'op' in x and x.get('op') not in ('call_pred',):
            yield x
        for v in x.values(): yield from subtrees(v)
    elif isinstance(x, list):
        for v in x: yield from subtrees(v)
roots = [(a, 'allow_when') for a in w['actions']] + [(a, 'discover_when') for a in w['actions']]
preds_roots = []
for a in w['actions']:
    for r in a['rules']:
        if 'when' in r: preds_roots.append(r['when'])
    preds_roots += [a['allow_when'], a['discover_when']]
for t in w['triggers']: preds_roots.append(t['when'])
for e in w['endings']: preds_roots.append(e['when'])
for p in w['predicates'].values(): preds_roots.append(p['expr'])
for r in preds_roots:
    for s in subtrees(r):
        k = key(s)
        if '$' not in k and len(k) >= MIN: cnt[k] += 1
chosen = {k for k, c in cnt.items() if c >= 2}
# keep only maximal: drop a chosen subtree whose every occurrence sits inside a larger chosen one
names = {}
def rewrite(x):
    if isinstance(x, dict):
        if 'op' in x:
            k = key(x)
            if k in chosen:
                names.setdefault(k, f"shared_pred_{len(names):03d}")
                return {"op": "call_pred", "name": names[k], "args": {}}
        return {kk: rewrite(v) for kk, v in x.items()}
    if isinstance(x, list): return [rewrite(v) for v in x]
    return x
for a in w['actions']:
    for r in a['rules']:
        if 'when' in r: r['when'] = rewrite(r['when'])
    a['allow_when'] = rewrite(a['allow_when']); a['discover_when'] = rewrite(a['discover_when'])
for t in w['triggers']: t['when'] = rewrite(t['when'])
for e in w['endings']: e['when'] = rewrite(e['when'])
for k, n in list(names.items()):
    w['predicates'][n] = {"params": {}, "expr": json.loads(k)}
json.dump(w, open(sys.argv[2], 'w'), separators=(',', ':'))
a = len(json.dumps(json.load(open(sys.argv[1])), separators=(',', ':')))
b = len(json.dumps(w, separators=(',', ':')))
print(f"predicates added={len(names)} bytes {a} -> {b} ({100*(a-b)/a:.1f}% smaller)")
