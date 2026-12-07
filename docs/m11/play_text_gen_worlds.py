import json, subprocess, sys
B='/tmp/fin-m/target/release/thinkbrain'
def world(n,k):
    props={"v":{"type":"int","default":0,"min":0,"max":99,"overflow_policy":"clamp","underflow_policy":"clamp"},
           "w":{"type":"int","default":0,"min":0,"max":99,"overflow_policy":"clamp","underflow_policy":"clamp"}}
    for i in range(k): props[f"t{i}"]={"type":"text","max_bytes":16,"default":"d"}
    ents=[{"id":f"e{i}","kind":"N","props":{f"t{j}":f"{j}x{i}" for j in range(k)}} for i in range(n)]
    return {"schema_version":"thinkbrain-core-exp-1","world_id":"m11pt","kinds":{"N":{"properties":props}},
      "relations":{},"entities":ents,"initial_relations":[],
      "actions":[{"id":"go","category":"t","label":"Go","params":{"e":{"kind":"N"}},"allow_when":{"op":"true"},"discover_when":{"op":"true"},
        "rules":[{"effects":[{"op":"adjust_int","entity":"$e","prop":"v","delta":1}]}]}],
      "triggers":[],"views":[],"endings":[]}
def ok(n,k,adm):
    p='/home/claude/pt/_probe.json'; open(p,'w').write(json.dumps(world(n,k),separators=(',',':')))
    a=[B,'validate',p]+(['--admission',adm] if adm else [])
    return subprocess.run(a,capture_output=True).returncode==0
def largest(k,adm,hi):
    if ok(hi,k,adm): return hi
    lo=1
    while lo+1<hi:
        m=(lo+hi)//2
        if ok(m,k,adm): lo=m
        else: hi=m
    return lo
for name,k,adm,hi in [("cons",30,None,4096),("wexp",30,"workshop-experimental",40000)]:
    n=largest(k,adm,hi)
    p=f'/home/claude/pt/world_{name}.json'
    open(p,'w').write(json.dumps(world(n,k),separators=(',',':')))
    print(name,n,k,len(open(p,'rb').read()))
mini={"schema_version":"thinkbrain-text-exp-0","world_id":"m11pt","routes":[]}
open('/home/claude/pt/aliases_min.json','w').write(json.dumps(mini))
