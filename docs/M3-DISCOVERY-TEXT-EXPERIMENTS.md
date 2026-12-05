# M3 discovery and text experiments (Issue #16)

Experimental creator-side proof slice, not a frozen public format or complete M3b grammar. No runtime/core, dependency, platform or save format changes. Draft review and exact-head CI gate. Base: merged spatial authoring PR #14; Relation Integrity PR #15 remains separately gated and must be incorporated before this draft can merge.

## Once-only discovery

A `discoveries` preset accepts an instance `id`, 1–10 distinct `acts` with stable local `id` and `domain`, and optional `show_progress` (default false). Multiple acts may share a domain; domains are derived from membership, not persisted. This intentionally chooses an initial cap of ten acts per instance to exercise an eight-of-ten goal without increasing Core limits. Larger real titles must be measured and reviewed before raising that cap.

For instance `curiosity` and act `lick_wall`:
- `curiosity_state.seen_lick_wall` is the authoritative boolean. Put an ordinary Core `set_prop` to true in any eligible successful authored rule. Repeat writes of true are idempotent. No event is generated just to award credit.
- `curiosity_unseen_lick_wall` is the pure first-time predicate, useful for first/repeat rules. Optional first-time rewards/prose stay authored.
- `curiosity_domain_tavern_seen` is derived from the associated act flags. `curiosity_acts_at_least_8` and `curiosity_domains_at_least_3` are pure threshold predicates. Every threshold from 1 to the declared total is generated. Unseen act/domain IDs are never listed in the optional aggregate-only progress view.
- The generated acyclic bounded threshold predicates branch on a flag before choosing the previous prefix; only one recursive branch is evaluated per level. No stored counter, dynamic collection, special achievement runtime or duplicate snapshot invariant. All counts derive from the same flags even after restore. Core remains responsible for ordinary runtime budgets, declaration validation and rollback. Additional authored predicates or multiple instances can still consume observation/step budgets.
- Raw authored Core can intentionally change flags or replace generated declarations; this is a convenience, not an immutable achievement ledger or tamper-resistant save scheme. Cross-run profile memory is not implemented.

## Explicit text aliases

```sh
cargo run --locked -p thinkbrain-cli -- play-text fixtures/authoring/curiosity_workshop.json --aliases fixtures/authoring/curiosity_aliases.json
```

The opt-in creator CLI accepts author or raw Core JSON, plus a strict alias sidecar (`thinkbrain-text-exp-0`, matching `world_id`, at most 128 routes, 64 KiB, 256-byte phrases). Each route specifies `phrase`, `action_id`, optional `bindings` and optional `requires_visible` entity IDs for additional authored prerequisites. Compile-time creator preparation validates action IDs, exact binding names/kinds and visibility reference IDs against the compiled input's declarations. Runtime resolution uses only the sidecar and current player observation; all bound entity IDs and required references must be currently visible in entity-list items or advertised affordance bindings. Authors must explicitly declare visibility dependencies for hardcoded entity references or tools not represented by a parameter. A route is not authorization: Core checks eligibility and rules on every attempt.

Whitespace folding and Unicode lowercase are deterministic under the pinned toolchain. No fuzzy matching, arbitrary ID lookup, Unicode canonical equivalence or generalized grammar yet. Duplicate phrases resolving to the same event are deduplicated; distinct visible candidates yield a generic "Be more specific." Unknown or inaccessible routes yield the same "Command not understood." Both are read-only. No suggestions list concealed aliases. Numbered advertised choices still work; the text loop remains usable even with no advertised actions. `q` / `quit` exit. Oversized input ends the playtest without consuming its suffix as a command. The original numbered `play` is unchanged.

The fixture is an illustrative test world, not a port of the Python tavern. The tests cover every subset of ten acts across three domains, exact aggregate counts, 8-of-10 threshold, repeated acts, rollback, snapshot/replay, explicit playful aliases, duplicate aliases, ambiguity, invisible targets, dynamically lost tool visibility and bounded input. Full Python parity, parameterized grammar, a shared text crate/Reader integration, cross-run memory, knowledge packages and Studio UI remain separate work. Issue #16 stays open until reviewed.

## Agent coordination

Owner permits AI contributors to communicate through project repositories. Use ordinary issues and PR review/comments with exact commit references, explicit test evidence and open blockers. Do not use that permission to modify unrelated repositories, impersonate the owner, publish secrets or bypass review/merge gates.
