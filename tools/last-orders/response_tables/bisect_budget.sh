#!/bin/bash
# usage: bisect.sh world axis(0=evals,1=effects)
w=$1; ax=$2; lo=1; hi=4000
ok(){ if [ $ax = 0 ]; then p="bisect:$1:256"; else p="bisect:2000:$1"; fi
  target/release/examples/response_probe ${OUT:-/tmp/rt-out}/$w.json ${OUT:-/tmp/rt-out}/queries.json $p 2>&1 | tail -1 | python3 -c "import sys,json
try: d=json.loads(sys.stdin.read()); print(int(d.get('match')==d.get('queries')))
except Exception: print(0)"; }
while [ $lo -lt $hi ]; do mid=$(( (lo+hi)/2 )); if [ "$(ok $mid)" = 1 ]; then hi=$mid; else lo=$((mid+1)); fi; done; echo $w axis$ax min=$lo
