#!/usr/bin/env python3
"""Independent computation of the Palimpsest (thinkbrain-snapshot-exp-2) execution-profile identity.

No Rust is run. Inputs are the documented conservative exp-0 budgets (the canonical text pinned in
tests/execution_profile.rs), the exp-1 default max_effect_depth (8), the domain prefixes, and the
canonical form (sorted keys, bare decimal integers, no whitespace). The script first reproduces the
already-pinned dense identities as a self-check, then prints the sparse exp-1 identity that
tests/palimpsest.rs pins as SPARSE_EXP1_GOLDEN_ID.
"""
import hashlib, json

EXP0 = ('{"max_affordances_total":64,"max_candidates_per_action":256,"max_effect_steps":256,'
        '"max_json_depth":32,"max_media_cues_step":16,"max_mutable_edges":2048,'
        '"max_narrative_bytes":16384,"max_observe_bytes":32768,"max_predicate_depth":32,'
        '"max_predicate_evals_observe":4000,"max_predicate_evals_step":2000,'
        '"max_rng_samples_step":64,"max_snapshot_bytes":2097152,"max_snapshot_nodes":131072}')

def ident(prefix, fields):
    canon = json.dumps(fields, sort_keys=True, separators=(",", ":"))
    return canon, hashlib.sha256((prefix + canon).encode()).hexdigest()

exp0 = json.loads(EXP0)
exp1 = dict(exp0, max_effect_depth=8)
sparse1 = dict(exp1, snapshot_format=2)

_, id0 = ident("thinkbrain/execution-profile/exp-0\n", exp0)
_, id1 = ident("thinkbrain/execution-profile/exp-1\n", exp1)
assert id0 == "43a380b8df062bf1d0c0e5b64279e64dcc2734bd70f35e785aa346583744e273", id0
assert id1 == "afef11d8c902fd8b8d4e458d5b71bca6f136b99471284ad1a7711d4ed9df6c36", id1
canon, ids = ident("thinkbrain/execution-profile/exp-2-sparse-persistence\n", sparse1)
print("self-check ok (exp-0 and exp-1 pinned ids reproduced)")
print(canon)
print(ids)
