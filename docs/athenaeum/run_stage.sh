#!/bin/sh
# Usage: run_stage.sh <athenaeum-binary> <worlds_dir> <profile> <max_entities> <N...> > stage.tsv
# Generates direct/scoped/scan worlds for each N and measures them. The profile and entity cap are explicit.
B=$1; D=$2; PROFILE=$3; ME=$4; shift 4
HERE=$(dirname "$0"); mkdir -p "$D"
printf 'world\tbytes_in\tresult\tobs_ok\tobs_bytes\tobs_min_evals\tstep_min_evals\tcommitted\tobs_us\tstep_us\tsnap_bytes\tsnap_us\trestore_us\trestored\tobs_hash\tcompile_peak_B\tworld_heap_B\tsession_heap_B\tprofile\tmax_entities\n'
for n in "$@"; do for v in direct scoped scan; do
  python3 "$HERE/gen_athenaeum.py" $v $n > "$D/$v-$n.json"
  "$B" "$D/$v-$n.json" "$PROFILE" "max_entities=$ME" | tr -d '\n'; printf '\t%s\t%s\n' "$PROFILE" "$ME"
done; done
