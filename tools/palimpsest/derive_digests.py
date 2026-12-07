#!/usr/bin/env python3
"""Derive the cutover world digests from the pre-cutover pinned canonical documents.

Usage: derive_digests.py <dir-with-old-*.canon.json> <dir-with-new-*.canon.json>

The canonical document is `serde_json::to_vec` of the compiled world; its SHA-256 is the digest.
This script proves the digest re-pin is explained by exactly three rules and nothing else:

  1. `schema_version` becomes `thinkbrain-core-exp-1` (the retired exp-0 string is gone);
  2. an empty `blocks` map is always serialized (it used to be skipped when empty);
  3. each entity stores `prop_overrides` instead of a full `initial_props`: only the values that
     differ from the kind default (an explicit default and an omitted one are one world).

For each scenario it (a) checks the OLD document hashes to the old pinned digest, then
(b) rebuilds the NEW document from the OLD one using only rules 1-3 and checks the SHA-256
equals the new digest. No Rust is involved in the derivation.
"""
import hashlib, json, sys

OLD_PINNED = {
    "locked_door": "e4171188dbd1b61b45b00a45134fb05af2f1b9bc7b351d9eab742a0d2bc2011a",
    "the_witness": "4b3d8e368db8299db56e13af5e9f97ab84169dc71608ad158d11827ac29ddd00",
    "merchants_stall": "7c0c9e53971bcf3967e7c5183459f084485b917647bca6d9e01301501cfe220e",
    "the_relay_tape": "dcd97c12d7a3d1d13a168be350a7ae1498a0a81ef49666e301a74a20307b66ad",
    "errant_record": "431a3f66e8fe276fed265bac053b22cf73fcc77921b2339663c73de1537b84ba",
}


def kind_default(kinds, kind, prop):
    (tag, body), = kinds[kind]["properties"][prop].items()
    value = str(body["default"]) if tag == "Int" else body["default"]  # entity ints are strings
    return {"type": "text" if tag == "Enum" else tag.lower(), "value": value}  # enums travel as text


def derive(old, new):
    out = {}
    for key in new:  # new key order (struct field order)
        if key == "schema_version":
            out[key] = "thinkbrain-core-exp-1"
        elif key == "blocks":
            out[key] = {}
        elif key == "entities":
            out[key] = {
                eid: {
                    ek: (
                        {p: v for p, v in e["initial_props"].items()
                         if v != kind_default(old["kinds"], e["kind"], p)}
                        if ek == "prop_overrides" else e[ek]
                    )
                    for ek in new["entities"][eid]
                }
                for eid, e in old["entities"].items()
            }
        else:
            out[key] = old[key]
    return json.dumps(out, separators=(",", ":"), ensure_ascii=False)


def main(old_dir, new_dir):
    ok = True
    for name, pinned in OLD_PINNED.items():
        old_raw = open(f"{old_dir}/{name}.canon.json").read()
        new_raw = open(f"{new_dir}/{name}.canon.json").read()
        assert hashlib.sha256(old_raw.encode()).hexdigest() == pinned, f"{name}: old bytes != pinned"
        derived = hashlib.sha256(derive(json.loads(old_raw), json.loads(new_raw)).encode()).hexdigest()
        new_digest = hashlib.sha256(new_raw.encode()).hexdigest()
        print(f"{name:16} new digest {new_digest}  derived-from-old-by-rules-1-3: {derived == new_digest}")
        ok &= derived == new_digest
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
