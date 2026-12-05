#!/usr/bin/env python3
"""Summarise results.tsv + worlds.manifest.tsv into markdown tables (median of reps; min-max for peak)."""
import csv, statistics as st, sys, collections
man = {r[0]: (int(r[1]), int(r[2])) for r in csv.reader(open(sys.argv[2]), delimiter="\t")}
rows = list(csv.reader(open(sys.argv[1]), delimiter="\t"))[1:]
R = collections.defaultdict(list)
for r in rows:
    f, mode, rep, _m, nb, result, dig, peak, ret, ms, hwm, rss, sha = r[:13]  # 14th column (profile) is informational
    R[(f, mode)].append(dict(result=result, dig=dig, peak=int(peak), ret=int(ret), ms=float(ms), hwm=int(hwm), sha=sha))
def med(f, mode, k): return st.median(x[k] for x in R[(f, mode)])
def rng(f, mode, k): v = [x[k] for x in R[(f, mode)]]; return min(v), max(v)
MiB = 1024 * 1024
def fam_table(fam):
    print(f"\n#### {fam}\n")
    print("| nodes | bytes | parse peak MiB | tree retained MiB | compile peak MiB (min–max) | world retained MiB | peak B/node | compile ms | compile result |")
    print("|---:|---:|---:|---:|---|---:|---:|---:|---|")
    for f in sorted((k[0] for k in R if k[1] == "compile" and k[0].startswith(f"s_{fam}_")), key=lambda n: man[n][1]):
        b, n = man[f]; lo, hi = rng(f, "compile", "peak")
        res = R[(f, "compile")][0]["result"]; res = "ok" if res.startswith("ok") else res.split(":")[1] if ":" in res else res
        print(f"| {n:,} | {b:,} | {med(f,'parse','peak')/MiB:.1f} | {med(f,'parse','ret')/MiB:.1f} | {med(f,'compile','peak')/MiB:.1f} ({lo/MiB:.1f}–{hi/MiB:.1f}) | {med(f,'compile','ret')/MiB:.1f} | {med(f,'compile','peak')/n:,.0f} | {med(f,'compile','ms'):.0f} | {res} |")
fams = sys.argv[3:] or ["A_pred_and","B_named_preds","D_text_variants","E_adv_ints","F_adv_1key_objs","G_adv_wide_obj","H_adv_empty_objs"]
for fam in fams: fam_table(fam)
print("\n#### Named and rejected cases\n")
print("| file | bytes | nodes | mode | result | peak heap MiB | retained MiB | RSS HWM MiB | ms |")
print("|---|---:|---:|---|---|---:|---:|---:|---:|")
for f in sorted({k[0] for k in R if not k[0].startswith("s_")}):
    for mode in ("parse", "compile"):
        if (f, mode) not in R: continue
        b, n = man[f]; res = R[(f, mode)][0]["result"]
        print(f"| {f} | {b:,} | {n if n>=0 else 'n/a'} | {mode} | {res[:70]} | {med(f,mode,'peak')/MiB:.1f} | {med(f,mode,'ret')/MiB:.1f} | {med(f,mode,'hwm')/1024:.1f} | {med(f,mode,'ms'):.0f} |")
