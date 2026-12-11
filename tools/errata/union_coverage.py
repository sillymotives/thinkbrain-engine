"""HOMECOMING-001: union story-branch coverage across the Errata harnesses.

    python3 -I tools/errata/union_coverage.py <oracle-root> <branchcov.json> <explore.json> \
        <t5.json> <out.json>

A branch (branchcov.universe) counts as covered when an exactly matching response in any
harness contains its signature. Every branch left uncovered must be proven dead in Python, or
the tool fails. It also fails if branchcov.py or explore.py classified any mismatching row as
unexplained (residuals.py). Today the only accepted reason for an uncovered branch is a room target whose `target_blocks` entry
ends in an unconditional `replace` block (living_prose.compose_prose_blocks discards the base
`targets` text whenever such a block applies, so the plain description can never print).
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from branchcov import universe  # noqa: E402


def dead_reason(story: dict, branch: str) -> str | None:
    if not branch.startswith("rooms[") or "].targets." not in branch:
        return None
    room_id = branch[len("rooms["):branch.index("]")]
    target = branch.split("].targets.", 1)[1]
    room = next(r for r in story["rooms"] if r["id"] == room_id)
    blocks = (room.get("target_blocks") or {}).get(target) or []
    tail = blocks[-1] if blocks else None
    if tail and tail.get("mode") == "replace" and "when" not in tail:
        return f"target_blocks[{target!r}] ends in an unconditional replace block"
    return None


def main() -> None:
    root, bc_path, ex_path, t5_path, out = sys.argv[1:6]
    story = json.load(open(root + "/examples/errata_clerk_v2/story.json"))
    sigs = universe(story)
    bc, ex, t5 = (json.load(open(p)) for p in (bc_path, ex_path, t5_path))
    from_bc = set(sigs) - set(bc["uncovered"])
    sources = {"branchcov": from_bc, "explore": set(ex["covered_ids"]), "t5": set(t5["covered_ids"])}
    union = set().union(*sources.values())
    uncovered = sorted(set(sigs) - union)
    dead = {b: dead_reason(story, b) for b in uncovered}
    report = {"branches": len(sigs), "covered": len(union),
              "by_source": {k: len(v) for k, v in sources.items()},
              "uncovered_dead_in_python": {b: r for b, r in dead.items() if r},
              "uncovered_unexplained": [b for b, r in dead.items() if not r],
              "seen_but_mismatched_branchcov": bc["seen_but_mismatched"],
              "unexplained_rows": {"branchcov": bc.get("mismatch_classes", {}).get("unexplained", 0),
                                   "explore": ex.get("mismatch_classes", {}).get("unexplained", 0)}}
    json.dump(report, open(out, "w"), ensure_ascii=False, indent=1)
    print(json.dumps(report, indent=1))
    if (report["uncovered_unexplained"] or report["seen_but_mismatched_branchcov"]
            or any(report["unexplained_rows"].values())):
        sys.exit(1)


if __name__ == "__main__":
    main()
