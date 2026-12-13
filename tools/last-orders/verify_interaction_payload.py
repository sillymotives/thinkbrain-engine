#!/usr/bin/env python3
"""Verify the literal response payload against the pinned production source.

No game import, game execution, dependencies or runtime table format.
Usage: python3 tools/last-orders/verify_interaction_payload.py /path/to/production-checkout
"""
import argparse
import ast
import hashlib
import json
from pathlib import Path
import subprocess


def key_value(node):
    if not isinstance(node, ast.Tuple):
        raise ValueError("expected literal tuple key")
    values = []
    for part in node.elts:
        if (
            isinstance(part, ast.Call)
            and isinstance(part.func, ast.Name)
            and part.func.id == "frozenset"
            and not part.keywords
            and len(part.args) <= 1
        ):
            values.append(sorted(ast.literal_eval(part.args[0])) if part.args else [])
        else:
            values.append(ast.literal_eval(part))
    return values


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("production", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    register = json.loads((root / "docs/last-orders/interaction-catalogue.json").read_text())
    payload = json.loads((root / "fixtures/last_orders/interaction_payload.json").read_text())
    commit = subprocess.check_output(
        ["git", "-C", str(args.production), "rev-parse", "HEAD"], text=True
    ).strip()
    assert commit == register["source_commit"] == payload["source_commit"]
    assert payload["source_repository"] == register["source_repository"]
    tables = {}
    for module, source in register["sources"].items():
        data = (args.production / source["path"]).read_bytes()
        blob = hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest()
        assert blob == source["blob"], f"source changed: {source['path']}"
        for statement in ast.parse(data, filename=source["path"]).body:
            if isinstance(statement, ast.Assign) and isinstance(statement.value, ast.Dict):
                for target in statement.targets:
                    if isinstance(target, ast.Name):
                        tables[(module, target.id)] = statement.value
    checked = {}
    for kind, expected_count in (("static", 654), ("ranked", 149)):
        assert len(register[kind]) == len(payload[kind]) == expected_count
        seen = set()
        for ordinal, (row, response) in enumerate(zip(register[kind], payload[kind])):
            assert row["ordinal"] == response["ordinal"] == ordinal
            signature = [row["verb"], row["item"], row["target"]]
            key = signature + [row["room"]] if kind == "static" else [row["required"]] + signature
            table = tables[(row["source"], row["table"])]
            matching = [
                value
                for node, value in zip(table.keys, table.values)
                if node is not None and node.lineno == row["line"] and key_value(node) == key
            ]
            assert len(matching) == 1, (kind, ordinal, key)
            lines = ast.literal_eval(matching[0])
            assert isinstance(lines, tuple) and all(isinstance(line, str) for line in lines)
            assert list(lines) == response["lines"], (kind, ordinal, key)
            identity = json.dumps([row["room"], key], ensure_ascii=False)
            assert identity not in seen, (kind, identity)
            seen.add(identity)
        checked[kind] = len(seen)
    print(json.dumps({"source_commit": commit, "verified": checked}, indent=2))


if __name__ == "__main__":
    main()
