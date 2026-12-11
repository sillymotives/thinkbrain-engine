"""PALIMPSEST-002 T1: Errata's revision history after every corpus step, from the frozen oracle.

    python3 -I tools/errata/history_oracle.py <oracle checkout> > fixtures/errata/history_oracle.json

Replays every walkthrough in conformance/corpus_v1/errata_walkthroughs.json with its seed and
records, after each command, the oracle's turn and total commits, plus each walk's ordered
commit log; the oracle's bounded history after a step is the last 64 entries of the first
total_commits log entries (checked against the oracle's own state while generating). Adds one long reachable session (history_wrap_lamplight) that
exceeds the cap. Refuses any oracle commit other than the frozen one.
"""
from __future__ import annotations

import json
import subprocess
import sys

ORACLE = "2a3581306b2c4bad1125395189d96da60248e233"


def main() -> None:
    root = sys.argv[1]
    head = subprocess.run(["git", "-C", root, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    if head != ORACLE:
        sys.exit(f"oracle checkout is at {head!r}, expected {ORACLE}")
    sys.path.insert(0, root + "/src")
    from thinkbrain import Engine
    from thinkbrain.declarative_v2 import DeclarativeAdventureV2

    story = json.load(open(root + "/examples/errata_clerk_v2/story.json"))
    corpus = json.load(open(root + "/conformance/corpus_v1/errata_walkthroughs.json"))["walkthroughs"]
    # One long, genuinely reachable session beyond the 64-entry cap: fetch the seal and ink,
    # then keep re-stamping the lamplight roll (70 commits, so Python evicts six entries).
    toggles = []
    for i in range(35):
        toggles += ["amend lamps to bright", "stamp lamps", "amend lamps to dim", "stamp lamps"]
        if i == 17:
            toggles += ["redact lamps", "stamp lamps", "restore lamps", "stamp lamps"]
    corpus = dict(corpus)
    corpus["history_wrap_lamplight"] = {
        "seed": 7,
        "steps": [{"command": c} for c in ["east", "take seal", "take verdigris", "west", "stamp lamps", *toggles]],
    }
    walks = []
    for name, walk in corpus.items():
        engine = Engine(DeclarativeAdventureV2.from_dict(story), seed=walk["seed"])
        engine.start()
        steps = []
        log: list[dict] = []
        for step in walk["steps"]:
            engine.command(step["command"])
            flags = engine.state.flags
            total = flags.get("_tb_records_total_commits", 0)
            history = [dict(h) for h in flags.get("_tb_records_history", [])]
            # Compact form: every commit is logged once per walk; the history after a step is
            # the last 64 entries of log[:total]. Verified here against the oracle's own state.
            for entry in history:
                if entry not in log and len(log) < total:
                    log.append(entry)
            if history != log[:total][-64:]:
                sys.exit(f"{name}: compact history does not reproduce the oracle at {step['command']!r}")
            steps.append({"command": step["command"], "turn": engine.state.turn, "total_commits": total})
        walks.append({"name": name, "seed": walk["seed"], "commits": log, "steps": steps})
    json.dump({"oracle": f"sillymotives/think-brain-engine@{ORACLE}", "max_record_history": 64,
               "generator": "tools/errata/history_oracle.py", "walkthroughs": walks},
              sys.stdout, separators=(",", ":"), ensure_ascii=False)
    sys.stdout.write("\n")


if __name__ == "__main__":
    main()
