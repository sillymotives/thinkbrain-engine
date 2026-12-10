# UNABRIDGED-001: exception triage and first restoration

Baseline static screen: [fidelity_register.json](../../fixtures/last_orders/fidelity_register.json). All 84 original partial/no-line rows retain their IDs in [fidelity_exceptions.json](../../fixtures/last_orders/fidelity_exceptions.json). This is an initial **source-handler triage**, not a completed reachability/differential audit.

| Cohort | Rows |
| --- | ---: |
| restored base | 13 |
| boot ignition override | 1 |
| treasure source terminal | 15 |
| pilot prose divergence | 7 |
| cask torch override | 2 |
| cold boot cask fallback | 2 |
| torch context | 12 |
| treasure target | 18 |
| sword biography | 6 |
| currency target | 2 |
| awake key override | 1 |
| cap context | 5 |

Total: 84. No permanent exceptions approved. See machine-readable cohort records for exact source handlers, next probes and required dispositions.

## Important corrections to the old assumptions

- Treat treasure-as-source and treasure-as-target separately. Python explicitly registers a forest treasure target, including ordinary commands before victory. Treasure source rows have special terminal/anomaly concerns; the original tests inject impossible custody and require the illegal-move joke **plus** bespoke response and one-time achievement. Investigate that contract; don't admit invalid snapshots or erase the joke.
- Torch/cask and torch/boot have earlier procedural handlers. Cold boot/cask can fall through, so cold and burning boots must not be conflated.
- Petted/thirsty old-key ranked text is a likely dispatch shadow: the awake key handler precedes ranked selection, whereas asleep is mutually exclusive with thirsty. Prove by runtime.
- Sword and mug are biographies, not just static scenery. Restore baseline prose without pretending history-specific overrides are done. Torch-after-taking is an environmental overlay; source applies it to more than inspect.
- Several missing pilot curiosity lines (chair, walls, stairs, mud, tree) need source-first differential probes rather than assuming either implementation is correct.

## Restored in UNABRIDGED-001

Thirteen rows (static 0–5, 485–490, 641), preserved directly from the pinned payload. Tavern stairs are separate room-local scenery from cellar stairs; mug base interactions are now routed. Existing exact sidecar remains the regression oracle. Original mug rejection assertion was moved to a truly remote context rather than silently deleted. Six guarded standalone actions and one map-use arm are reused, with no new grammar expansions. Optional accounting and mug biography overlays remain outstanding. The literal screen increases to 732 complete / 1 partial / 70 absent (803 rows). This is not a percentage of completed gameplay.

## Reproducibility

```sh
python3 tools/last-orders/audit_fidelity.py
python3 tools/last-orders/audit_fidelity.py --json
```

The script checks catalogue/payload ordinal identities and source commit, extracts literal emit/reject/fallback/variant lines from authored Core actions and blocks, and reports per-row candidate locations. It does not interpret effects, route input, expand presets, or prove reachability. Independent static calculation reproduced the 732/1/70 counts on the restored world. The Python script itself has not been executed against a local repository checkout in this environment.

Latest Python main compared to the pinned production commit: one later commit adds only `player-stories-raw-20261207T172739Z.tar.gz`; no intervening source code change observed. The archive is not evaluated here and the source oracle is not advanced.

Exact-head baseline 4902bc14 Rust CI passed (48476711208). Fresh restoration and audit head requires its own hosted CI and review; no runtime verification claim for restored rows. Continue source-driven tests; prioritise treasure target rows, cold boot/cask and remaining old pilot prose, then torch/sword histories and cap. Generic optional history and profile contracts remain blocking fidelity requirements. No Core, budget, production or release change.
