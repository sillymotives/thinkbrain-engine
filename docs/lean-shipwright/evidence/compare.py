import csv,sys,statistics as st
def load(f): return {(r['file'],r['mode']):r for r in csv.DictReader(open(f),delimiter='\t')}
a,b=load(sys.argv[1]),load(sys.argv[2])
mism=[k for k in a if a[k]['world_digest']!=b[k]['world_digest'] or a[k]['result']!=b[k]['result']]
print('worlds x modes',len(a),'digest/result mismatches',len(mism),mism[:3])
rows=[]
for k in a:
    if k[1]!='compile' or not a[k]['result'].startswith('ok'): continue
    pa,pb=int(a[k]['peak_heap_delta_B']),int(b[k]['peak_heap_delta_B']); ra,rb=int(a[k]['retained_heap_B']),int(b[k]['retained_heap_B'])
    rows.append((k[0],int(a[k]['bytes_in']),pa,pb,ra,rb))
rows.sort(key=lambda r:-r[1])
print('%-34s %10s %10s %10s %7s  retained(base->new)'%('world','bytes','peak base','peak new','delta'))
for f,by,pa,pb,ra,rb in rows[:8]: print('%-34s %10d %10d %10d %6.1f%%  %d->%d'%(f,by,pa,pb,(pb-pa)/pa*100,ra,rb))
d=[(pb-pa)/pa*100 for _,_,pa,pb,_,_ in rows]; print('compile-ok worlds',len(rows),'peak change median %.1f%% min %.1f%% max %.1f%%'%(st.median(d),min(d),max(d)))
rej=[(k[0],int(a[k]['peak_heap_delta_B']),int(b[k]['peak_heap_delta_B'])) for k in a if k[1]=='compile' and a[k]['result'].startswith('rejected')]
print('rejected-path worlds',len(rej),'peak identical',sum(x==y for _,x,y in rej))
