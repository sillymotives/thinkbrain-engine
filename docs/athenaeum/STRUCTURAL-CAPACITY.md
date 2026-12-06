# Structural capacity: first boundary experiment

Baseline: `166fc20e63e7571c2882d251fff2330cc72337afacc604778d721b57ddbdfd2a` (merged Grand Consolidation). GEM-013 and owner direction: development ceilings are not product maxima. Test/evidence-only branch; no production Core, default, format, persistence or execution-budget changes.

## Boundary probes

`crates/thinkbrain-core/tests/structural_capacity.rs` generates nine independently controlled exp-1 world shapes, covering kinds, properties per kind, entities, relations, actions, triggers, views, endings and shared blocks. For each axis it compares the at-old-cap world under Conservative and an explicit higher admission; at old+1 and twice the old cap it checks the specific refusal at n-1, acceptance at n and n+1, digest/profile identity, observation, committed and refused steps, and snapshot restore parity. Hidden actions isolate declaration count from the affordance cap. Inactive triggers/endings, unused kinds/relations and compact views isolate declaration count; this is not proof that arbitrary active rule populations are affordable. The property/entity probes write the last declaration, and block/action probes execute the highest-index declaration.

A separate test regenerates the Athenaeum cast shape and graph, with its existing schema, consult action and view, and brackets dense snapshot closure with only max_entities overridden. The current compiler's conservative closure calculation predicts 2,095,532 bytes for 549 concepts plus Reader, and 2,099,123 for 550 plus Reader, against the unchanged 2,097,152-byte persistence limit. The same modeled bounds are 3,801,257 bytes at 1,024 concepts and 14,832,809 at 4,096. These are analytic worst-case bounds, not measured heap or actual exported snapshot sizes. Dense restore permits schema-valid property edits even to fields never written by authored effects; they are not yet immutable in the save contract.

## Reproduction

```sh
cargo test -p thinkbrain-core --locked --test structural_capacity
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
```

For separate-process measurements using the existing counting-allocator example:

```sh
cargo build -p thinkbrain-core --release --locked --example athenaeum
for n in 255 256 512 549 550 1024 4096; do
  python3 docs/athenaeum/gen_athenaeum.py cast "$n" > "/tmp/tb-cast-$n.json"
  target/release/examples/athenaeum "/tmp/tb-cast-$n.json" workshop-experimental "max_entities=$((n+1))"
done
```

The existing probe reports allocator compile peak above loaded input, retained world heap, step/observe, snapshot/restore and session heap. It stops at rejected compiles and does not report rejection heap or compile time. Extend the separate measurement harness with the ADR-003 instrumentation for rejected worlds and all structural axes; record repeated runs, environment and host high-water metrics. No target-device capacity conclusion yet.

## Next gates

Use real narrative and knowledge worlds to measure where active behavior, not merely declaration counts, reaches resource limits. Separately design sparse snapshots: world-bound defaults, canonical deviations, closure over all valid reachable and restored states, bounded restore, checked sizes, immutable relation validation, unknown/duplicate slot rejection, exact RNG/step/ended and profile identity, portable roundtrip/replay. Consider whether write-set-derived immutability is justified and how experimental saves are treated. Do not silently change persistence semantics or the snapshot contract. Work-based observation charging is a distinct outcome-affecting decision. No new public tier or numeric default follows solely from declaration tests.

Status: source and analytic boundary authored; exact-head execution/CI required. No local Rust execution or runtime measurements claimed.
