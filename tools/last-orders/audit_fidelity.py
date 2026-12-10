#!/usr/bin/env python3
"""Screen literal catalogue prose against raw authored actions and blocks.

This is not a command resolver or parity oracle. No row is marked verified by
this script. It intentionally preserves the original screening denominator.
Run from any directory: python3 tools/last-orders/audit_fidelity.py
"""
from __future__ import annotations

import argparse
import json
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def load(path: str):
    return json.loads((ROOT / path).read_text(encoding="utf-8"))


def output_lines(value):
    if isinstance(value, dict):
        if value.get("op") in {"emit", "reject"}:
            candidates = [value.get("text"), value.get("fallback")]
            candidates.extend(v.get("text") for v in value.get("variants", []))
            for candidate in candidates:
                if isinstance(candidate, str):
                    for line in candidate.split("\n"):
                        if line.strip():
                            yield line.strip()
        for child in value.values():
            yield from output_lines(child)
    elif isinstance(value, list):
        for child in value:
            yield from output_lines(child)


def screen(catalogue, payload, world):
    if catalogue["source_commit"] != payload["source_commit"]:
        raise ValueError("catalogue and payload source commits disagree")
    core = world["core"]
    locations = defaultdict(set)
    for action in core["actions"]:
        for line in output_lines(action):
            locations[line].add("action:" + action["id"])
    for block_id, block in core["blocks"].items():
        for line in output_lines(block):
            locations[line].add("block:" + block_id)
    rows = []
    for family in ("static", "ranked"):
        by_ordinal = {row["ordinal"]: row["lines"] for row in payload[family]}
        source_ordinals = [row["ordinal"] for row in catalogue[family]]
        if (
            len(by_ordinal) != len(payload[family])
            or len(set(source_ordinals)) != len(source_ordinals)
            or set(source_ordinals) != set(by_ordinal)
        ):
            raise ValueError(f"{family} ordinal mismatch")
        for row in catalogue[family]:
            lines = by_ordinal[row["ordinal"]]
            if not lines:
                raise ValueError("empty source payload")
            matches = [locations[line.strip()] for line in lines]
            missing = [index for index, locs in enumerate(matches) if not locs]
            status = "all" if not missing else (
                "none" if len(missing) == len(lines) else "partial"
            )
            rows.append({
                "id": f"{family}:{row['ordinal']}",
                "literal_status": status,
                "missing_line_indices": missing,
                "candidate_locations": sorted(set().union(*matches)),
            })
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json", action="store_true", help="emit per-row screening")
    args = parser.parse_args()
    catalogue = load("docs/last-orders/interaction-catalogue.json")
    payload = load("fixtures/last_orders/interaction_payload.json")
    world = load("fixtures/second_pint/secret.json")
    rows = screen(catalogue, payload, world)
    counts = dict(Counter(row["literal_status"] for row in rows))
    summary = {
        "python_commit": catalogue["source_commit"],
        "source_rows": len(rows),
        "counts": counts,
        "scope": "static literal presence only; no runtime parity claim",
    }
    if args.json:
        print(json.dumps({"summary": summary, "rows": rows}, indent=2))
    else:
        print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
