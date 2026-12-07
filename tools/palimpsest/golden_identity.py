#!/usr/bin/env python3
"""Independent computation of the one execution-profile identity (sparse thinkbrain-snapshot-exp-2).

No Rust is run. Inputs are the conservative budgets (the numbers pinned in
crates/thinkbrain-core/tests/execution_profile.rs), the default max_effect_depth (8), the single
domain prefix, the snapshot wire-format number (2) and the canonical form (sorted keys, bare
decimal integers, no whitespace). max_json_depth is deliberately absent: snapshot parsing uses the
fixed bound 8, and a world's own JSON depth is an admission limit, not part of save identity.

The retired exp-0 and exp-1 identities are no longer reproduced here: no code path produces them.
"""
import hashlib, json, sys

FIELDS = {
    "max_affordances_total": 64, "max_candidates_per_action": 256, "max_effect_depth": 8,
    "max_effect_steps": 256, "max_media_cues_step": 16, "max_mutable_edges": 2048,
    "max_narrative_bytes": 16384, "max_observe_bytes": 32768, "max_predicate_depth": 32,
    "max_predicate_evals_observe": 4000, "max_predicate_evals_step": 2000,
    "max_rng_samples_step": 64, "max_snapshot_bytes": 2097152, "max_snapshot_nodes": 131072,
    "snapshot_format": 2,
}
PREFIX = "thinkbrain/execution-profile/exp-2-sparse-persistence\n"

def ident(fields):
    canon = json.dumps(fields, sort_keys=True, separators=(",", ":"))
    return canon, hashlib.sha256((PREFIX + canon).encode()).hexdigest()

if __name__ == "__main__":
    canon, id_ = ident(FIELDS)
    assert "max_json_depth" not in canon
    print(canon)
    print(id_)
    # The identity changes with every covered field, and only those.
    for k in FIELDS:
        assert ident(dict(FIELDS, **{k: FIELDS[k] + 1}))[1] != id_, k
    sys.exit(0)
