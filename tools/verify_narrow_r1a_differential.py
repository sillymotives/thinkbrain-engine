#!/usr/bin/env python3
"""Differential qualification runner: runs fixtures/narrow_r1a/beacon_tower.json in BOTH
the frozen Python reference engine (2a358130) AND the Rust `thinkbrain` CLI, asserting
turn-by-turn state, resource, flag, ending, RNG, and observation parity.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import subprocess
import sys

COMMANDS = [
    "look",
    "take bollard",
    "take crank",
    "north",
    "up",
    "wind hatch",
    "wind hatch",
    "up",
    "ignite",
    "down",
    "south",
    "east",
    "take can",
    "refill",
    "refill",
    "west",
    "north",
    "up",
    "ignite",
    "look",
]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Differential Python vs Rust check on beacon_tower.json.")
    parser.add_argument("--python-engine-repo", type=Path, required=True)
    parser.add_argument("--rust-bin", type=Path, required=True)
    parser.add_argument("--story", type=Path, default=Path("fixtures/narrow_r1a/beacon_tower.json"))
    parser.add_argument("--seed", type=int, default=18446744073709551615)
    args = parser.parse_args(argv)

    # 1. Run Rust CLI replay --json
    proc = subprocess.run(
        [
            str(args.rust_bin),
            "replay",
            str(args.story),
            "--seed",
            str(args.seed),
            "--commands",
            ";".join(COMMANDS),
            "--json",
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    rust_out = json.loads(proc.stdout)

    # 2. Run Python reference engine
    sys.path.insert(0, str(args.python_engine_repo / "src"))
    from thinkbrain import DeclarativeAdventureV2, Engine

    adv = DeclarativeAdventureV2.from_json_bytes(args.story.read_bytes())
    py_eng = Engine(adv, seed=args.seed)
    py_eng.start()

    assert len(rust_out["steps"]) == len(COMMANDS)
    for idx, cmd in enumerate(COMMANDS):
        py_res = py_eng.command(cmd)
        r_step = rust_out["steps"][idx]
        r_state = r_step["state"]

        assert r_state["current_room"] == py_eng.state.current_room, f"step {idx+1} ({cmd}) room mismatch"
        assert sorted(r_state["inventory"]) == sorted(py_eng.state.inventory), f"step {idx+1} ({cmd}) inventory mismatch"
        assert r_state["turn"] == py_eng.state.turn, f"step {idx+1} ({cmd}) turn mismatch"
        assert r_state["ended"] == py_eng.state.ended, f"step {idx+1} ({cmd}) ended mismatch"
        assert r_state["ending_id"] == py_eng.state.ending_id, f"step {idx+1} ({cmd}) ending_id mismatch"
        assert r_step["result"]["ended"] == py_res.ended, f"step {idx+1} ({cmd}) TurnResult.ended mismatch"
        assert r_state["resources"] == dict(py_eng.state.resources), f"step {idx+1} ({cmd}) resources mismatch"
        assert int(r_state["rng_seed"]) == py_eng.state.rng_seed, f"step {idx+1} ({cmd}) rng_seed mismatch"
        assert int(r_state["rng_state"]) == py_eng.state.rng_state, f"step {idx+1} ({cmd}) rng_state mismatch"

        py_author_flags = {k: v for k, v in py_eng.state.flags.items() if not k.startswith(("_", "$"))}
        assert r_state["flags"] == py_author_flags, f"step {idx+1} ({cmd}) flags mismatch: rust={r_state['flags']} py={py_author_flags}"

    py_obs = py_eng.observe().to_dict()
    r_obs = rust_out["final_observe"]
    assert r_obs["room_id"] == py_obs["room_id"]
    assert r_obs["ended"] == py_obs["ended"]
    assert r_obs["ending_id"] == py_obs["ending_id"]
    assert [e["id"] for e in r_obs["exits"]] == [e["id"] for e in py_obs["exits"]]
    assert [e["traversable"] for e in r_obs["exits"]] == [e["traversable"] for e in py_obs["exits"]]

    print(
        f"DIFFERENTIAL PASS: {len(COMMANDS)}/{len(COMMANDS)} steps matched 100% between Python reference and Rust R1a "
        f"(seed={args.seed}, final room={r_obs['room_id']}, ended={r_obs['ended']}, ending={r_obs['ending_id']})"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
