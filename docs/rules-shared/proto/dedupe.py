#!/usr/bin/env python3
"""Evidence-only transformer: exp-0 world -> exp-1 world with shared zero-parameter blocks.
Every effect element that is parameter-free (no '$' reference), >= MIN bytes and occurs >= 2 times
anywhere in the world is replaced by a `call` to a block holding exactly that effect.
No semantic change is intended; the differential trace is the check."""
import json, sys, collections
MIN = int(sys.argv[3]) if len(sys.argv) > 3 else 200
w = json.load(open(sys.argv[1]))
key = lambda e: json.dumps(e, sort_keys=True, separators=(',', ':'))
cnt = collections.Counter()
def count(effs):
    for e in effs:
        k = key(e)
        if '$' not in k and len(k) >= MIN: cnt[k] += 1
        if e['op'] == 'choose_weighted':
            for o in e['options']: count(o['effects'])
for a in w['actions']:
    for r in a['rules']: count(r['effects'])
for t in w['triggers']: count(t['effects'])
shared = sorted(k for k, c in cnt.items() if c >= 2)
names = {k: f"shared_{i:03d}" for i, k in enumerate(shared)}
def rewrite(effs):
    out = []
    for e in effs:
        k = key(e)
        if k in names:
            out.append({"op": "call", "block": names[k], "args": {}})
            continue
        if e['op'] == 'choose_weighted':
            e = dict(e); e['options'] = [dict(o, effects=rewrite(o['effects'])) for o in e['options']]
        out.append(e)
    return out
for a in w['actions']:
    for r in a['rules']: r['effects'] = rewrite(r['effects'])
for t in w['triggers']: t['effects'] = rewrite(t['effects'])
w['blocks'] = {names[k]: {"params": {}, "effects": [json.loads(k)]} for k in shared}
w['schema_version'] = 'thinkbrain-core-exp-1'
json.dump(w, open(sys.argv[2], 'w'), separators=(',', ':'))
a = len(json.dumps(json.load(open(sys.argv[1])), separators=(',', ':')))
b = len(json.dumps(w, separators=(',', ':')))
print(f"blocks={len(shared)} author_bytes {a} -> {b} ({100*(a-b)/a:.1f}% smaller)")
