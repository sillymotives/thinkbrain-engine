#!/usr/bin/env python3
"""Behavioural parity of the 28 pinned Athenaeum traces: pre-cutover build vs cutover build.

Usage: parity_traces.py <old-tree> <new-tree>
  Both trees must have `cargo build -p thinkbrain-core --example trace` built. <old-tree> is the
  parent of the cutover (fc2e7ab); <new-tree> is the cutover branch. The case list is read from
  crates/thinkbrain-core/tests/baseline_equivalence.rs in <new-tree>.

For every case the OLD build's full trace hash must equal the hash that test pinned before the
cutover (so the baseline is the real reference). Then every line of the two traces is compared
except those that legitimately change with the persistence format: `world <digest>` (the digest
re-pin, derived separately by derive_digests.py), the `"world_digest"` field inside DEBUG, and the
snapshot bytes (`SNAP` / `SNAP_FINAL`). Observations, events, step outcomes, restore results, the
restored-observation equality and the final debug inspection (all effective property values, RNG
state, step, ending) must be identical. Exit status 0 only when all cases are.
"""
import hashlib, re, subprocess, sys

CASE = re.compile(r'\(\s*"(fixtures/[^"]+)",\s*(\d+),\s*(\d+),\s*&\[(.*?)\],\s*"([0-9a-f]{64})",\s*\)', re.S)


def cases(tree, old_hashes_from=None):
    src = open(f"{tree}/crates/thinkbrain-core/tests/baseline_equivalence.rs").read()
    for m in CASE.finditer(src):
        ov = re.findall(r'\("(\w+)",\s*(\d+)\)', m.group(4))
        yield m.group(1), int(m.group(2)), int(m.group(3)), ov, m.group(5)


def run(tree, path, seed, steps, ov):
    args = [f"{tree}/target/debug/examples/trace", f"{tree}/{path}", str(seed), str(steps)]
    args += [f"{k}={v}" for k, v in ov]
    return subprocess.run(args, capture_output=True, text=True, cwd=tree, check=True).stdout


def behavioural(text):
    out, skip = [], False
    for line in text.split("\n"):
        if line.startswith("world "):
            continue
        if line.startswith("SNAP_FINAL "):
            break
        if line.startswith("SNAP "):
            skip = True
            continue
        if skip and line.startswith("RESTORE "):
            skip = False
        if not skip:
            out.append(re.sub(r'"world_digest":"[0-9a-f]{64}"', '"world_digest":"<masked>"', line))
    return out


def main(old, new, pinned_old):
    same = lines = snaps = steps = 0
    total = 0
    for (path, seed, n, ov, _), (_, _, _, _, pinned) in zip(cases(new), cases(pinned_old)):
        total += 1
        o, nw = run(old, path, seed, n, ov), run(new, path, seed, n, ov)
        assert hashlib.sha256(o.encode()).hexdigest() == pinned, f"old build does not reproduce pin: {path} {seed}"
        bo, bn = behavioural(o), behavioural(nw)
        lines += len(bn); snaps += nw.count("\nSNAP "); steps += n
        same += bo == bn
        if bo != bn:
            print("DIFF", path, seed)
    print(f"cases {total}; old build reproduces every pinned hash; behaviour identical {same}/{total}")
    print(f"{lines} lines compared; {steps} steps; {snaps} periodic snapshot/restore round trips (new)")
    sys.exit(0 if same == total else 1)


if __name__ == "__main__":
    # argv[3] (optional): tree whose baseline_equivalence.rs still holds the PRE-cutover pinned hashes.
    main(sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else sys.argv[1])
