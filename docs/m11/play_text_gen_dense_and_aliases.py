import json, subprocess
B='/tmp/fin-m/target/release/thinkbrain'
def worldE(acts,p):
    term={"op":"prop_eq","entity":"e0","prop":"flag","value":True}
    items=[term]*p
    return {"schema_version":"thinkbrain-core-exp-1","world_id":"m11pt","kinds":{"N":{"properties":{"flag":{"type":"bool","default":False}}}},
      "relations":{},"entities":[{"id":"e0","kind":"N"}],"initial_relations":[],
      "actions":[{"id":f"a{i}","category":"t","label":"A","allow_when":{"op":"and","items":items},"discover_when":{"op":"true"},
        "rules":[{"effects":[{"op":"set_prop","entity":"e0","prop":"flag","value":True}]}]} for i in range(acts)],
      "triggers":[],"views":[],"endings":[]}
def ok(p,acts,adm):
    f='/home/claude/pt/_p.json'; open(f,'w').write(json.dumps(worldE(acts,p),separators=(',',':')))
    return subprocess.run([B,'validate',f,'--admission',adm],capture_output=True).returncode==0
for adm,acts in [("workshop-experimental",64)]:
    lo,hi=1,1
    while ok(hi*2,acts,adm) and hi<100000: hi*=2
    lo=hi; hi*=2
    while lo+1<hi:
        m=(lo+hi)//2
        if ok(m,acts,adm): lo=m
        else: hi=m
    open('/home/claude/pt/world_e_wexp.json','w').write(json.dumps(worldE(acts,lo),separators=(',',':')))
    print(adm,acts,lo,len(open('/home/claude/pt/world_e_wexp.json','rb').read()))
# errata with aliases padded toward the 512 KiB cap
a=json.load(open('/tmp/fin/fixtures/errata/aliases.json'))
base=len(json.dumps(a,separators=(',',':')))
extra=[]
i=0
while True:
    r={"phrase":f"zz phrase {i}","action_id":"move","bindings":{"exit":"rotunda_north"}}
    cand=a['routes']+extra+[r]
    a2=dict(a); a2['routes']=cand
    if len(json.dumps(a2,separators=(',',':')))>500*1024: break
    extra.append(r); i+=1
a['routes']+=extra
open('/home/claude/pt/aliases_errata_max.json','w').write(json.dumps(a,separators=(',',':')))
print("errata aliases",base,"->",len(open('/home/claude/pt/aliases_errata_max.json','rb').read()),"routes",len(a['routes']))
