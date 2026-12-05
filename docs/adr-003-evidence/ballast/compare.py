#!/usr/bin/env python3
"""Compare two results.tsv files (before/after) row by row and print markdown.
Usage: compare.py before.tsv after.tsv
Columns are read by position (14 columns; the last is the profile)."""
import sys, collections
N = ['file','mode','rep','pmode','bytes','result','digest','peak','retained','ms','hwm','rss','sha','profile']
def load(p): return [dict(zip(N, l.rstrip('\n').split('\t'))) for i, l in enumerate(open(p)) if i]
b, a = load(sys.argv[1]), load(sys.argv[2])
assert len(a) == len(b), (len(a), len(b))
d = collections.Counter()
for x, y in zip(b, a):
    assert (x['file'], x['mode'], x['rep'], x['sha']) == (y['file'], y['mode'], y['rep'], y['sha']), "different fixtures"
    d['runs'] += 1
    d['result_differs'] += x['result'] != y['result']
    d['digest_differs'] += x['digest'] != y['digest']
    d['retained_differs'] += x['retained'] != y['retained']
    if x['peak'] == y['peak']: d['peak_same'] += 1
    elif int(y['peak']) < int(x['peak']): d['peak_lower'] += 1
    else: d['peak_higher'] += 1
print("| check | count |\n|---|---:|")
for k in ['runs','result_differs','digest_differs','retained_differs','peak_same','peak_lower','peak_higher']:
    print(f"| {k} | {d[k]} |")
MiB = 2**20
def med(rows, f, k):
    v = sorted(int(r[k]) for r in rows if r['file'] == f and r['mode'] == 'compile')
    return v[len(v)//2]
print("\n| world | nodes-ish file | before MiB | after MiB | change |\n|---|---|---:|---:|---:|")
files = sorted({r['file'] for r in b if r['mode'] == 'compile' and r['file'].startswith('s_') and r['result'].startswith('ok')})
for f in files:
    p0, p1 = med(b, f, 'peak'), med(a, f, 'peak')
    print(f"| {f.split('_')[1]} | {f} | {p0/MiB:.1f} | {p1/MiB:.1f} | {(p1/p0-1)*100:+.0f}% |")
