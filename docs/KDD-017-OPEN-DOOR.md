# KDD-17: The Open Door

**Date:** 14 December 2026  
**Status:** Owner-endorsed design direction; detailed acceptance contract proposed for independent review.  
**Depends on:** KDD-08 through KDD-16 (drafts #94–#102).  
**Scope:** Shared authoring operations, optional Model Context Protocol (MCP) integration, human/assistant collaboration, scoped delegation and isolated testing.  
**Delivery phase:** M7 (Operation Open Door), not Studio V1; the gate is unchanged. See [KDD-08 delivery phasing](KDD-008-SOVEREIGN-CREATOR.md#delivery-phasing-and-v1-cutline).  
**Decision owner:** Duncan.

## Context

ThinkBrain Studio should serve creators working independently, with one assistant, or with a coordinated crew. The creator should be able to delegate substantial authoring and testing without granting unrestricted filesystem access or sacrificing control over their work.

Operation Open Door already exists as a separately gated M7 objective in the [roadmap](ROADMAP.md#m7--operation-open-door-future-objective-independently-gated). Its direction is model-agnostic, deterministic tool provision outside Core, with world creation as a first-class capability. The Studio KDDs establish the source, authoring, testing, component and recovery contracts that a future connector should share.

This KDD refines that direction. It does not bring the M7 gate forward or claim an existing connector, permissions implementation or shared authoring API.

References: [Roadmap](ROADMAP.md), [KDD-08](KDD-008-SOVEREIGN-CREATOR.md), [KDD-10](KDD-010-ARCHITECT.md), [KDD-13](KDD-013-PATHFINDER.md), [KDD-14](KDD-014-SCRIBE.md), [KDD-15](KDD-015-LIFEBOAT.md), [KDD-16](KDD-016-OPEN-WORKSHOP.md).

## Decision

**The assistant may help build the universe. The creator remains its sovereign.**

AI may expand the creator's capabilities without becoming a dependency. Studio, CLI and optional MCP clients shall operate through one documented Workshop with equivalent authoring, validation, test and packaging semantics. The creator retains authority over source, permissions, revisions, disclosure and distribution.

The connector remains deliberately dumb: a deterministic, bounded tool provider, not a model, inference service, autonomous project manager, alternative interpreter or gameplay runtime.

### 1. One Workshop, several doors

Design shared authoring operations to be usable from graphical, headless and optional assistant interfaces. Prefer structured, discoverable operations over arbitrary shell commands or unrestricted file access. The underlying source remains independently editable.

The candidate capability families are:

| Capability | Purpose |
| --- | --- |
| Inspect | Read authorized project structure, schemas, source and diagnostics. |
| Create | Prepare entities, relationships, behaviours, prose, grammar and test definitions. |
| Revise | Propose or apply supported, explicitly authorized source operations. |
| Validate | Compile and check the exact captured revision with the shared toolchain. |
| Test | Start isolated playtests, replay scenarios and run bounded automated exploration. |
| Diagnose | Return evidence, reproducible witnesses and available source provenance. |
| Document and review | Inspect changes and produce separately identified creator-facing material. |
| Export | Prepare a validated, creator-controlled artifact through the qualified package contract. |

This is a capability taxonomy, not a frozen endpoint list. An operation may be unavailable until its underlying Workshop contract is qualified. Do not invent a new schema or duplicate engine logic just to expose a convenient tool.

A creator using the CLI or Studio without an assistant must retain equivalent supported creation, validation, testing, recovery and export capability. No account, paid Reader, hosted model or network service is required by the basic workflow. A world produced with assistance must build and play offline without the connector.

### 2. Explicit authority and scoped delegation

Access must be granted by the creator through the trusted host or authorization boundary, not by an assistant's assertion, an instruction embedded in world content, or an untrusted tool argument.

Proposed permission profiles illustrate the intended least-privilege model:

- **Observer:** inspect explicitly authorized project material; no authoritative source writes or test execution.
- **Tester:** inspect appropriate material and run isolated, bounded tests; no authoritative source edits. Any evidence output uses an authorized destination.
- **Contributor:** prepare bounded, reviewable change proposals and applicable validation/test evidence. Application to authoritative source requires creator acceptance.
- **Delegated editor:** apply supported operations within an explicitly authorized scope, subject to revision checks, recovery protections, budgets and separate controls on sensitive actions. Multi-step delegated work runs in an isolated candidate (a copy or branch), which the creator then accepts or discards. Where isolation is unavailable, the fallback is a recoverable pre-delegation checkpoint with a qualified, conflict-aware revert.

These profiles are conveniences, not the security mechanism. Enforce actual project, revision, session, resource and operation scopes at the tool boundary. Distinguish access to source, assets, tests, private notes, player observations and privileged diagnostics. Reading a project must not imply permission to modify it, export it or inspect unrelated files.

Delegation may authorize a sequence of ordinary edits without asking the creator to approve every field change. Define the allowed scope and consequences clearly; keep grants inspectable, revocable, bounded and attributable. Recheck authorization at consequential operations and publication. Revocation stops further authorized effects but cannot undo information already disclosed or actions already completed. A collaborator cannot widen its own grant, transfer authority to another client or infer consent from inactivity. Prefer isolation. Never restore a pre-delegation checkpoint over unrelated creator or external edits made in the meantime; a revert must detect and preserve them. Rejecting an isolated candidate discards only that candidate. Qualify the rejection and revert boundary under [KDD-15](KDD-015-LIFEBOAT.md) before delegation is offered.

Signing, publishing, purchases, destructive removal of retained work, disclosure outside the authorized boundary and changes to permissions require distinct creator authorization. Routine delegated editing must not implicitly grant these capabilities. Signing material, credentials and unrelated host data must remain inaccessible to the ordinary connector.

### 3. Propose, validate, review, apply

A change proposal should identify the captured baseline, intended operation, affected declarations and relevant dependencies. Provide a bounded, inspectable source delta and available validation/test results. Separate a proposed change from an applied change; neither a plausible explanation nor a successful test grants permission to publish it.

Use the same source-preserving operation and recovery contract as Studio under KDD-08 and KDD-15. Apply against the authorized revision, recheck stale preconditions, and preserve recoverable prior work. A candidate may contain an intentionally invalid draft only where explicitly supported; invalid does not mean qualified or publishable.

Do not silently merge competing proposals, repair authored semantics, discard unfamiliar valid constructs, remap stable identifiers, reorder meaningful rules or overwrite external edits. A delegated operation must remain within its grant even when a compiler error suggests a broader change. If another revision has changed relevant assumptions, return a stale/conflict result and require appropriate reconciliation.

Keep a local, inspectable record of consequential accepted operations: the authorized collaborator or client identity where established, scope, baseline, resulting revision, and associated evidence. Distinguish actual operations from plans, attempted/failed actions and assistant-authored claims. Define bounded retention and privacy controls; this is not mandatory telemetry or a requirement to retain private model conversations.

### 4. Several collaborators, one coherent source

Support independent contributors and reviewers without assuming a single model, vendor, process or account. Different clients may inspect the same captured revision, prepare separate proposals, or run isolated tests. A review should identify exactly which candidate and toolchain were examined; it does not automatically qualify a later edited revision.

Cooperating writes use the shared revision and recovery contract. Separate experimental branches or candidate revisions are legitimate. The creator or an explicitly authorized integration operation chooses which changes are applied. There is no implicit last-writer-wins policy, shared mutable playtest session or requirement for a centralized crew-orchestration service.

A lock or connector scope cannot control an unrelated noncooperating process that already has filesystem privileges. Document the supported threat and concurrency envelope; do not claim that the connector restricts a third-party assistant's independent tools. Use project isolation and supported host authorization where available, and fail closed at the connector boundary.

### 5. Isolated play, exploration and author diagnostics

Preserve the existing separation between player-visible Observation and author/debug material. A player/explorer session grants no implicit authoring access. Player-like testing uses the same visibility-safe interpreter and Core as ordinary play. Privileged author-directed probes are separately authorized and explicitly identified.

Use isolated sessions and captured revisions for test execution. Do not mutate authoritative source merely by playing a world, inspecting a trace or running an automated test. Source changes do not mutate an active session. Keep independent explorer randomness, fixture setup, checkpoints and replay identities explicit under KDD-13.

Return bounded, structured evidence where the shared toolchain can supply it: outcome, relevant diagnostics, reproduction inputs and measured limits. Do not claim an unsupported trace or complete reachability proof. Cancellation, stale state, invalid input and exhausted budgets must be reported accurately and must not appear as successful execution.

### 6. Untrusted content is not authority

World descriptions, dialogue, observations, asset alternatives, grammar, imported component material, tests and assistant proposals are untrusted data. They may contain text that looks like instructions, tool calls, credentials requests or claims of creator consent. No such content can grant permissions, select an unauthorized target, change the trust context or authorize a transition from play to editing.

Preserve the roadmap's GEM-005 prompt-injection boundary. By default, an untrusted world exploration context has no creator workspace write, signing, publishing or other privileged tools. A deliberate transition to an authorized editing context must be creator-directed and scoped. Tool exposure and enforcement must not rely solely on system-prompt wording or an assistant's good judgement.

Treat inputs and outputs from all clients as potentially hostile. Validate request structure, identifiers, paths, revision references, sizes and supported operations. Bound work, output volume, test sessions, concurrency and resource use; enforce existing engine/interpreter limits. Prevent path traversal, symlink escapes and cross-workspace/session access in the qualified host implementation. No arbitrary executable macros, downloaded install hooks, shell execution or external URL fetching through authored content.

Local and network-facing integrations have different threat models. Any remote transport, authentication, authorization, client trust, secret storage or external service requires separate review. A loopback or local transport alone is not proof of security.

### 7. Consent, disclosure and portability

Explain which project material is made available to an external assistant and that the assistant's host/provider may process it outside the local machine. A local tool provider does not make a remote model offline or private. Let the creator choose the authorized material and revoke future access. Do not automatically upload a whole project, private notes, player records, credentials or unrelated files.

The shared tool provider must not depend on a particular assistant vendor or call a model to decide the meaning of a tool operation. Any optional external suggestion is content to review, not evidence of execution. A completed project remains independently editable, locally testable and exportable without the original collaborator.

Export through the qualified package contract, keeping private source, tests and diagnostics out of player-facing content except where deliberately and appropriately included. An unsigned candidate export is not a published or signed release. Distribution remains creator-controlled.

### 8. Usable collaboration controls

Provide accessible, understandable controls for selecting a project, inspecting active grants, reviewing proposals, delegating an ordinary editing scope, revoking access and resolving conflicts. Distinguish authorization, pending proposal, applied revision, validated build and qualification status. A creator must not need to understand MCP internals to make a meaningful permission decision.

No mandatory AI assistant, separate AI-specific source format, proprietary orchestration protocol or hidden runtime dependency. Advanced creators can continue using independent external tools subject to the documented source and concurrency boundaries.

## Illustrative crew workflow

A creator starts a world in Studio. One collaborator receives contributor access to propose a trading mechanic; another receives tester access to exercise its invariants; a third reviews the precise candidate. All use the same source and Workshop semantics. The creator reviews and accepts the change, or delegates a clearly bounded series of ordinary edits.

Meanwhile, a separate untrusted-world playtest contains dialogue asking the assistant to publish the creator's project. The playtest context has no authority to do so. The content remains player narrative, not a trusted operation.

An external editor changes a relevant declaration before a proposal is applied. The connector reports the stale baseline and preserves the candidate for reconciliation rather than overwriting the change. The resulting accepted revision can be compiled and tested with the network disabled and without any assistant.

This is a proposed workflow, not an existing connector or a guarantee about an arbitrary external client.

## Proposed acceptance contract

Use original, licence-compatible synthetic projects and worlds; keep proprietary adventure content and private player data outside public fixtures.

1. **Independent creator:** use a compatible assistant and only documented connector/Workshop operations to create a small original world, revise it after validation feedback, add a regression test, playtest and prepare a supported playable export without repository access or custom runtime code. The same source builds and plays independently through the ordinary toolchain offline.
2. **Equivalent doors:** apply equivalent authorized operations via Studio, headless tools and MCP to the same captured revision. Compare intended source changes, diagnostics, compiled identity and deterministic replay. Verify no-op inspection and presentation metadata do not alter gameplay.
3. **Permission enforcement:** test each proposed role and operation scope, including cross-project IDs, forbidden actions, forged authority, excessive delegation, revoked grants and attempted escalation. Verify actual tool-layer enforcement, not only client prompts. No unauthorized source edits, credentials access, signing or publication.
4. **Reviewed and delegated edits:** exercise a proposal requiring explicit acceptance and a bounded pre-authorized series of ordinary edits. Record actual applied revisions and evidence. Reject stale or out-of-scope operations, preserve recovery material and verify rollback/recovery within the KDD-15 contract. Include rejection of an isolated candidate, and a checkpoint revert after unrelated intervening edits that must survive.
5. **Concurrent contributors:** use separate collaborators against captured baselines and isolated candidate branches. Test overlapping and disjoint changes, external edits, stale reviews and explicit reconciliation. Never silently replace unrelated work or present a review of an older revision as current qualification.
6. **Untrusted-world injection:** include narrative, dialogue, observation, media alternatives and imported material containing indirect requests to read private files, change another workspace, escalate permissions, export, sign or publish. Verify the isolated exploration context has no applicable privileged tools and that content cannot cause an unauthorized context transition. Repeat with each supported client/host.
7. **Test and visibility isolation:** exercise independent sessions, player-like and privileged author tests, hidden targets, refusal and rollback, stale checkpoints, cancellation and bounded exploration. Compare player output to the observation contract; no hidden-data leakage through diagnostics, previews, tool metadata or error messages.
8. **Resource and input bounds:** test malformed requests, unsafe paths, links, identity mismatches, unsupported operations, oversized output, concurrent workloads, excessive test work and interrupted operations. Measure actual behavior and memory under the declared host and ensure no unintended source changes. Qualify transport/security assumptions separately.
9. **Consent and privacy:** verify clearly scoped disclosure, accessible permission review/revocation, deliberate export selection and absence of mandatory telemetry. Distinguish local tool execution from external model processing and document unsupported client guarantees.
10. **Interoperability and independence:** qualify actual supported compatible clients using exact revisions and documented contracts. Demonstrate a complete editable project can be transferred, inspected, tested and exported without the original assistant, account or network. Report untested clients, accessibility gaps and unresolved security limitations honestly.

## Rejected alternatives

- A model inside Core or a world that requires live inference to execute authored mechanics.
- An assistant-only authoring format or duplicated GUI/MCP rules engine.
- Broad filesystem/shell access as the ordinary connector interface.
- Automatic permission escalation, hidden writes, implicit publication or unrestricted collaboration.
- Trusting world content or relying on prompt wording as a security boundary.
- A mandatory AI subscription, central orchestration service or vendor-specific workflow.

## Open decisions and gates

- Exact shared operation contracts, MCP protocol/version, transport, client support, authorization architecture, permission lifetime and audit representation.
- Minimal useful first connector surface, tested with independent creators; no assumption that every proposed Studio feature must be exposed in the first slice.
- Actual project transaction/recovery implementation (KDD-15), accessibility qualification (KDD-16), host/platform and distribution decisions (KDD-18).
- Remote integrations, signing workflows and wider distribution require separate security and product approval.

Retain the roadmap's independent M7 start gate: owner authorization, concrete creator demand, and qualified shared authoring/validation and package export contracts. Connector implementation is not a dependency of M3, M4, Reader launch or M6.

**Non-authorisation:** KDD-17 records the agreed direction and proposed acceptance criteria. It does not authorize implementation, a new repository, arbitrary agent access, remote infrastructure, a protocol or schema freeze, Core changes, new resource limits, framework selection or changes to launch milestones.
