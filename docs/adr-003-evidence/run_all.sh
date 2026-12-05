#!/bin/sh
# Usage: run_all.sh <probe-binary> <worlds_dir> <reps> <conservative|workshop-experimental> > results.tsv
# The profile is required (no default) and is recorded in the last column.
P=$1; D=$2; R=${3:?reps}; PROFILE=${4:?profile: conservative or workshop-experimental}
printf 'file\tmode\trep\tprobe_mode\tbytes_in\tresult\tworld_digest\tpeak_heap_delta_B\tretained_heap_B\tms\trss_hwm_KiB\trss_KiB\tfile_sha256\tprofile\n'
for f in "$D"/*.json; do
  b=$(basename "$f"); h=$(sha256sum "$f" | cut -d' ' -f1)
  for m in parse compile; do
    i=1; while [ $i -le $R ]; do
      printf '%s\t%s\t%s\t' "$b" "$m" "$i"; "$P" "$m" "$f" "$PROFILE" | tr -d '\n'; printf '\t%s\t%s\n' "$h" "$PROFILE"; i=$((i+1))
    done
  done
done
