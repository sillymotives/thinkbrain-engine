# Operation Unabridged: Secret fidelity register

**Status: owner-authorised fidelity audit, not a release or completed audit.** No loss of original player-facing behaviour is approved by this register. A capacity ceiling is a requirement to investigate, not permission to discard content. Preserve the original Python edition.

- Python reference: [`5c4eec8021ef48ac87d4211b8cc194e8faba820a`](https://github.com/sillymotives/The-Secret-That-Wasn-t/tree/5c4eec8021ef48ac87d4211b8cc194e8faba820a) (Last Orders' frozen production baseline). Reconcile later Python changes explicitly before declaring full fidelity; do not silently move the oracle.
- Rust reference: [`290fc8cfcd80b5320c8c7da8c4fc8821154cfd991b47ae08bc0ce0d631400484`](https://github.com/sillymotives/thinkbrain-rust/commit/290fc8cfcd80b5320c8c7da8c4fc8821154cfd991b47ae08bc0ce0d631400484), PR #82, with the exact hosted rustfmt correction applied to LO-006b.
- Machine-readable initial audit: [fidelity_register.json](../../fixtures/last_orders/fidelity_register.json). Source catalogue, payload, case-register and authoring blob IDs are recorded there.
- No engine, authored story, aliases or grammar modification in this audit commit.

## 1. Standing fidelity contract

Every reachable original behaviour remains a requirement: commands and meaningful aliases, prose, precedence, first/repeat behaviour, optional interactions and ridiculous fallbacks, inventory and world consequences, discoveries, endings, histories, profiles and accessibility. Equivalent compact representation is encouraged; loss of semantics is not. No permanent exception without a named behaviour, source evidence, player impact, options, explicit Duncan decision and regression test. Prior proposals to count only declared boot targets or accept cosmetic drift are not approvals. Security and transactional invariants remain mandatory; intentionally injected invalid states must be assessed separately from legitimate gameplay, not admitted to reproduce a joke.

Use five review dispositions: VERIFIED (exact-head differential or independently audited equivalent behaviour), PRESENT_UNVERIFIED (implementation candidate exists), DIFFERENT (observed divergence with a concrete reproducer), PENDING (not yet mapped/implemented), BLOCKED (specific generic capability or host contract required). Mark accepted differences only with explicit owner decision. No verified disposition on literal-presence evidence alone. All initial catalogue entries in the machine-readable audit are unverified; its literal status is a separate screening axis.

## 2. First-pass evidence

| Source inventory | All lines found in raw action/block output | Some lines | No lines |
| --- | ---: | ---: | ---: |
| Static catalogue (654) | 581 | 1 | 72 |
| Ranked catalogue (149) | 138 | 0 | 11 |
| Total (803) | 719 | 1 | 83 |

Each row is traced to its original file, table, line and ordinal; candidate action/block locations and missing line indices are recorded. 442 distinct rows have explicit case-register mappings, and all 442 have every literal line somewhere in the authored action/block output. **719/803 is not a parity percentage.** This exact-line scan cannot prove routing, precedence, reachability, repeat ordering, side effects or full transcripts. It can overcount common prose in unrelated branches and undercount text emitted by views, endings, interpolation or source-specific procedural overrides. The 84 partial/no-line rows are investigation priorities, not automatically 84 missing interactions. For example tavern stairs, environmental/curiosity overrides and terminal treasure require source dispatch and reachability checks. The 149 ranked rows are distinct from static rows; compare the actual winning branch rather than assuming all authored rows are reachable.

The Python question catalogue defines 147 group/speaker topic cells plus 87 persona cells for Mags, Colin and Terry (234 addressable cells). The register maps 17 to existing candidate actions (11 new bartender topics, six bartender/beast combinations for beasts, beast drink and basin); all 234 need semantic verification. 217 lack a mapped candidate in this initial register. Topic listing, possession requests, free-text questions, aliases and preambles are separately required. Additional source surfaces: 6 base, 6 cap, 24 context and 20 item/self entries, 36 bartender, 36 Kai and 33 Kairos signature markers, and four anomalous-state rules. These overlap and must not be summed into unique reachable commands.

The pinned item/character inventory confirms two absent authored entities: raider_ledger and Kairos. Presence of all other IDs does not establish their full mechanics.

## 3. Known gaps and owners

| Surface | Initial disposition | Required examination |
| --- | --- | --- |
| World and movement | PRESENT_UNVERIFIED | Complete room overlays, scene transitions, witness order, wandering scores, all arrival/return paths; compare source and Rust with actual reachable states. |
| Commerce, dance, thirst, boots, cask, beasts, raiders, treasure | PRESENT_UNVERIFIED | Original happy, refusal, alternate, repeat, ordering, save/restore and terminal outcomes including earned names and resource custody. |
| Literal and ranked interactions | PRESENT_UNVERIFIED | Review all 803 row IDs, resolve 84 screening gaps, test reachable precedence and correct alias/target dispatch; prove unreachable/shadowed rows or retain them. |
| Generic fallback, self, face and absent-target humour | DIFFERENT/PENDING | Restore contextual fallback and exact rotation semantics; distinguish unknown text, absent named characters and visible objects. Preserve invalid-state comedy only through valid mechanisms. |
| Questions, speaker/persona and repeat history | PRESENT_UNVERIFIED/PENDING | Qualify all 234 cells, context, repeat counts, visible topics, natural preambles, punctuation, absent replies, requests and optional accounting. |
| Ledger, raider receipts and object biographies | PENDING | Port ledger item and its full acquisition/use, witness/inspection/speech echoes, provenance, receipts and consequence chains. |
| Cap, Kai, Kairos, ambiguity, companion interactions and endings | PENDING/PRESENT_UNVERIFIED | Full independent readiness, reveal/arrival, authored signatures, appraisal/folder, cap, dual-Kai disambiguation and original endings; verify existing pilot separately. |
| Optional signatures, counters and achievements | PENDING/BLOCKED | Preserve all thresholds, deduplication, tags, event order, readiness and deferred awards; do not count aliases as distinct. |
| Free-text identity and Applied Science | BLOCKED | #80 measured 23/60 mixed-sequence divergences with an unknown bucket. Require bounded normalized input identity, deterministic restore, privacy and rollback; exact original semantics first. Do not collapse unknown strings or count only known targets by default. Review general solution across all affected counters/rotations, not just five-target milestone. |
| Cross-run memory, death, biography and host | BLOCKED/PENDING | Design reviewed deterministic profile input/output boundary, post-commit idempotent effects, restart/save/restore and character-memory parity. |
| Parser/presentation and post-ending paths | DIFFERENT/PENDING | Compare all known alias generalisations, contextual refusals, help, affordances, read purity, transcript/ASCII/ending order and accessibility. Do not assume generic Unknown is equivalent to a humorous authored reply. |
| Reader and web replacement | PENDING | Complete adventure, profile/host parity, actual minimum device workload, native/WASM, portable saves and explicit release approval. Original site remains until qualified. |

## 4. Engineering requirements, not budget waivers

Current provisional N world source is 620,031 B of 1 MiB; LO-006b's factored sidecar has 3,374 statically counted expansions of 4,096. Exact route count is only 199. These are raw/static figures, not device measurements. The ordinary compiled-pattern ceiling is tier-independent (including the larger experimental Open Horizon envelope). Move to compact action-grammar matching with measured effective expansion/index fan-out/work limits, or an explicitly reviewed admission change. Define L only if complete Secret justifies it. Keep M3 Homecoming independent; no default, execution/persistence budget, profile or Core format change here. Preserve boundedness, visibility, refusal atomicity, deterministic replay, and actual device qualification.

## 5. Execution and exit gates

- Kai: keep this register versioned, enumerate procedural paths, build the Python-vs-Rust semantic trace oracle from pinned source, and resolve all catalogue row/ask mapping candidates. Do not mark verified from a static string scan or from prior heads' CI. Stop adding content if a fidelity blocker would force a cut.
- Umbral: independent inventory and gap audit, prioritise the 84 literal-screen exceptions and full procedural/companion/profile surface. Extend actual oracle-driven probes to every reachable source family. After Homecoming obligations, reconcile candidate state and prose against exact source; identify deliberate differences, not hypothetical removals.
- Anti: after M3 closure work, measure compact ordinary grammar and bounded generic input identity against real Secret workloads; present alternatives and exact costs. Existing diagnostic captures are response-only, not stateful Core text arguments. Any interface change is a separate ADR/review.
- Gem: audit inventory completeness, source identity, precedence/negative paths, candidate evidence and every proposed difference. Independent verification must distinguish static, reported execution and hosted evidence.
- Duncan: sole authority for permanent deviations, admission/profile changes and release.

Exit: complete source inventory including procedural paths and any post-pin changes; every original reachable behaviour verified or explicitly owner-approved with documented regression, no unresolved fidelity blocker, real replay/restore/profile tests and device qualification. No denominator tricks: list unreachable cases and evidence, missing paths and every remaining discrepancy. A percentage of matching prose is never a release gate.

## 6. Current CI and limitations

LO-006b run [48475913587](https://github.com/sillymotives/thinkbrain-rust/actions/runs/48475913587) stopped at formatting before Clippy or gameplay tests. Applied the single exact rustfmt correction at `290fc8cfcd80b5320c8c7da8c4fc8821154cfd991b47ae08bc0ce0d631400484`. M2a succeeded on the earlier head; that does not establish Rust gameplay or combined current-head qualification. New exact-head workflows required. This audit uses connector reads and deterministic static analysis; no local Python/Rust execution, full dynamic oracle or device benchmark. Original Python repo untouched. The current audit is a first complete pass over the existing literal catalogue, not a complete behavioural inventory of the game.

## Follow-up: UNABRIDGED-001

See [EXCEPTION-TRIAGE.md](EXCEPTION-TRIAGE.md), the row-level [exception register](../../fixtures/last_orders/fidelity_exceptions.json) and `tools/last-orders/audit_fidelity.py`. All 84 original screen exceptions have source-oriented cohort dispositions, none approved for removal. Thirteen base rows have been restored; runtime parity remains to be verified. The initial register remains frozen historical evidence.
