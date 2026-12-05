#!/bin/sh
# Usage: run_all.sh <probe-binary> <worlds_dir> <reps> > results.tsv
P=$1; D=$2; R=${3:-3}
printf 'file\tmode\trep\tprobe_mode\tbytes_in\tresult\tworld_digest\tpeak_heap_delta_B\tretained_heap_B\tms\trss_hwm_KiB\trss_KiB\tfile_sha256\n'
for f in "$D"/*.json; do
  b=$(basename "$f"); h=$(sha256sum "$f" | cut -d' ' -f1)
  for m in parse compile; do
    i=1; while [ $i -le $R ]; do
      printf '%s\t%s\t%s\t' "$b" "$m" "$i"; "$P" "$m" "$f" | tr -d '\n'; printf '\t%s\n' "$h"; i=$((i+1))
    done
  done
done
