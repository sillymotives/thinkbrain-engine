# KDD-15: The Lifeboat

**Date:** 14 December 2026  
**Status:** Owner-endorsed design direction; technical acceptance contract proposed for independent review.  
**Depends on:** KDD-08 through KDD-14 (drafts #94–#100).  
**Scope:** Studio and shared Creator Workshop project persistence, undo/redo, crash recovery, local revisions, experimentation, backups and external-edit reconciliation.  
**Delivery phase:** V1 includes undo/redo, crash recovery, baseline conflict detection, named local copies and manual whole-folder backup with verified restore. Branch history, merge, and archive or automatic backup are deferred; see [KDD-08 delivery phasing](KDD-008-SOVEREIGN-CREATOR.md#delivery-phasing-and-v1-cutline).  
**Decision owner:** Duncan.

## Context

Creators should be able to experiment without fearing that one mistake, interrupted save, faulty component import or external edit will destroy their work. They should not need to learn Git, subscribe to a service or understand filesystem internals to protect a world.

KDD-08 establishes source sovereignty, lossless coexistence and explicit external-edit reconciliation. KDD-13 adds creator-owned tests and reproducible playtest history; KDD-14 introduces staged component imports and updates. These require a coherent source persistence boundary.

Existing Core snapshots and the creator checkpoint command protect and reproduce *session state* under explicit compatibility rules. They are not a source-project revision system. The checkpoint command's current no-clobber publication method does not itself establish multi-file atomicity or power-loss durability for Studio. A project persistence design needs separate evidence.

References: [KDD-08](KDD-008-SOVEREIGN-CREATOR.md), [KDD-13](KDD-013-PATHFINDER.md), [KDD-14](KDD-014-SCRIBE.md), [Creator checkpoints](CREATOR-CHECKPOINTS.md), [Core architecture](ADR-002-WORLD-CORE-ARCHITECTURE.md).

## Decision

**A mistake should cost a creator a lesson, not their world.**

Studio shall provide a dependable, local-first editing and recovery workflow with understandable undo/redo, automatic recovery, named revisions, experimentation through branches or independent copies, and deliberate backup/restore. These are distinct protections, not interchangeable promises. The basic workflow must be free, offline and independent of Git, a paid Reader, AI, accounts or cloud storage.

### 1. Keep source authoritative

The creator's editable source and selected assets remain authoritative under KDD-08. Project history and recovery data must not become an alternative gameplay model or a mandatory proprietary database through which source can only be accessed.

A complete editable revision must retain the relevant source, grammar, pinned component material, project/test definitions and required assets. Record the applicable toolchain and profile information needed to reproduce a build or test. Keep editor-only preferences, generated outputs, private diagnostic data and live sessions distinguishable. Do not implicitly include every file in a surrounding folder or every playtest transcript.

Distinguish the working source revision, last persisted source, last validated revision, last successful compiled build, and last qualified/exported package. A successful save is not proof that a world compiles, passes tests or meets release requirements. An invalid authored draft may be saved and recovered, but must not silently replace a good build or become a validated export.

Opening or inspecting a project does not implicitly save, normalize, migrate or alter source. Preserve unsupported valid declarations and original bytes on no-op edits; unsupported versions and malformed input remain recoverable through an appropriate raw/read-only workflow.

### 2. Four distinct protections

| Protection | Purpose | Boundary |
| --- | --- | --- |
| Undo and redo | Reverse ordinary editing operations. | Editor/source operations, not arbitrary reversal of committed gameplay effects. |
| Crash recovery | Recover unsaved or partially saved author work after interruption. | Local recovery; explicitly qualified failure and durability guarantees. |
| Revision history | Inspect, compare, name and restore earlier project states. | Creator-controlled retained history, not a substitute for an independent backup. |
| Backup and restore | Recover from corruption, accidental deletion or loss of the working project/storage. | A deliberately selected independent destination and verified recovery. |

Expose these differences in plain language. A local recovery record on the same failing drive is not a sufficient independent backup. A history entry that references missing or unretained assets is not a complete restorable revision.

Use separate visual states for unsaved work, recovered drafts, persisted revisions, validation status and backup status. Never report "saved" or "backed up" merely because an operation was queued or a UI buffer changed.

### 3. Undo, redo and understandable changes

Represent supported authoring edits as coherent operations with meaningful descriptions and reviewable affected source. A multi-declaration operation (such as an explicitly planned component import, reference repair or stable-ID rename) should be undoable as one logical operation when supported, without leaving half-applied references or silently undoing unrelated work.

Support ordinary text-edit undo and redo as well as structural operations. Define and expose the undo boundary across save, reopen, external edits and complex operations. Where undo history cannot be preserved or replayed safely, retain the relevant recovery/revision data and explain the boundary rather than inventing an inverse.

Undo and redo must not silently override external revisions, mutate a running playtest Session or undo an already distributed package. A new edit following an undo may create a divergent history; do not silently destroy a named checkpoint or branch. Retain recoverable divergent work according to the documented history policy.

Provide plain-language and structured diffs, with a direct source comparison for advanced users. Semantic comparisons are aids, not permission to discard unrecognized fields, ordered declarations, Unicode text or differences in literal bytes.

### 4. Safe saves, recovery and publication

Stage a candidate source operation against an identified baseline. Preserve existing authoritative bytes and recoverable local work before any destructive replacement. Validate source/operation structure as appropriate, distinguish explicitly saved invalid drafts from qualified builds, and publish success only when the persistence contract has actually been met.

Choose and qualify a recoverable project transaction protocol for multi-file operations. The intended property is that after a process interruption, partial write or failed recovery step, the user can recover a coherent prior or new revision, or an explicitly identified incomplete candidate; a torn combination must not be misrepresented as a complete saved project. Project-level coherent reads through cooperating tools must not depend on observing a sequence of partially published edits.

A rename, temporary file or successful file write alone does not establish multi-file atomicity, crash consistency or power-loss durability. Evaluate staging, manifests, journaling, immutable revision storage or other minimal mechanisms against real supported filesystems and operating systems. The exact storage design and durability envelope are deferred. Document unsupported filesystems and failure behaviour; fail safely rather than advertise an unqualified guarantee.

A candidate V1 approach starts with a per-file content-hash baseline check at the write boundary. Write to a temporary file in the same directory, flush it, then replace the original atomically for the platform. POSIX needs a rename after fsync, including the directory. Windows replacement semantics differ and need their own qualification. Before any multi-file operation, keep a pinned local copy of the prior revision. This protects individual files and keeps a recoverable prior copy. It does not by itself provide project-wide atomicity, a coherent multi-file read, race-free external writes or power-loss durability. V1 must either qualify coherent captured revisions and recoverable multi-file changes on this basis, or restrict the multi-file operations it cannot support. A custom transactional revision store is not assumed.

Automatic recovery should capture unsaved work at a practical bounded cadence and before risky operations where feasible, using measured storage and I/O costs. Explain the last recoverable point and any possible loss window. On restart, show the last persisted revision and candidate recovery data, let the creator inspect and choose, and preserve the original until a deliberate resolution. Never silently replace a valid project with an unvalidated autosave. Do not repeatedly overwrite the only recoverable copy.

Test and handle interrupted writes, process termination, permission failures, disk exhaustion, stale locks, path changes, missing files and corrupt recovery records. Where safe persistence is unavailable, report the condition immediately and offer a supported save-as/export path if possible. Do not claim recovery from catastrophic storage loss without an independent recoverable copy.

Source, package outputs and player saves have separate publication boundaries. A failed build or test must not destroy source or replace the last good build; failed export must not masquerade as a successful package. Build/test operations should use a coherent captured revision, not whichever files happen to be present during an external write.

### 5. Local revisions and creative branches

Allow creators to name a project checkpoint, inspect its contents and differences, revisit it, restore it as a new deliberate working revision, or create an independent experimental branch/copy. A restore should preserve the previously current work in a recoverable revision where safe; do not equate restore with destructive history deletion.

A creator can try a new economic system, alternate ending or dramatic rewrite while preserving the original. Branches must have explicit source identity and appropriate asset/component/test closure. Changes must not leak between branches through shared mutable files. Storage deduplication may share immutable content only if its identity, integrity and retention are qualified; do not promise copy-on-write or a particular storage implementation.

Keep revision history bounded and inspectable. Define which revisions are retained, named/pinned protection, automatic retention, storage accounting, and explicit removal controls. Do not silently prune a sole recoverable revision, a still-referenced dependency or a creator-pinned checkpoint. If storage limits prevent another safe save or retention, communicate and offer a deliberate choice. Avoid infinite histories or expensive full copies without measurement.

Merging or selectively adopting changes from another branch is an explicit source operation with a reviewable diff and conflict handling. A beginner should not need to learn rebasing or a particular VCS. Git support may be optional; do not create a separate Git history by default, require Git, rewrite external repository history, or automatically stage/push credentials and unrelated files.

### 6. External editing and conflicts

Treat external authoring by humans, CLI, optional assistants or other supported tools as normal. Distinguish the common baseline, local working changes and new external source. A file watcher is a notification mechanism, not an integrity guarantee. Recheck the relevant content identities and revision assumptions at the write boundary, including rename, deletion, replacement and missed notifications.

Serialize cooperating writes through an appropriate shared operation/revision contract. A Studio lock cannot force an arbitrary text editor or other noncooperating process to respect it. Do not claim unrestricted simultaneous external editing is race-free. Qualify the supported concurrency envelope and preserve recoverable candidates; refuse or report conflicts where safe coordination cannot be established. No silent last-writer-wins behaviour.

Disjoint changes may be combined only when the merge operation is demonstrably source-preserving and presented for review. A structural merge that compiles is not necessarily semantically correct: order-sensitive rules, triggers, endings, grammar precedence, stable IDs, asset references and component ownership can interact. Preserve local and external variants on overlapping changes; require explicit selection or manual reconciliation. Recheck the resulting candidate with the shared compiler and appropriate regression tests. Do not auto-repair source, resurrect intentionally deleted declarations or normalize unfamiliar valid constructs.

External proposals from optional AI/MCP tools must be explicit and reviewable under KDD-17, with the same revision preconditions and recovery protections as ordinary editing. No implicit external disclosure, uncontrolled file access or write bypass.

### 7. Independent backup and verified restore

Provide a straightforward way to create a complete, portable, creator-controlled backup of a selected editable revision, with deliberately selected history, tests and assets where appropriate. Distinguish complete source backup from compiled play package and from a player save. The backup must not require a live remote dependency, the original computer or a proprietary account to recover.

Let the creator choose a destination, including another device or a user-managed storage location. Explain whether the selected destination appears to share the same underlying storage or failure domain when this can be determined; otherwise do not infer independence. Provide a verifiable inventory/integrity mechanism and a restore-to-new-location workflow. Test actual restoration, not merely copying bytes. Warn about unavailable or missing dependencies, incomplete backups and incompatibilities.

Backup/import data may be malformed, untrusted or private. Enforce bounded parsing, path and asset validation, safe extraction if an archive is chosen, and explicit destination collision handling. Preserve original files until verified. Do not automatically include unrelated files, credentials, personal paths, unpublished work outside the selected revision or raw player records. Any optional encryption or cloud synchronization needs a separately qualified contract; do not imply plaintext backups are encrypted or cloud-synced folders are independently recoverable.

Automatic backup scheduling, retention, encryption and remote integration are optional future design choices. Basic local manual backup and verified restoration do not depend on them.

### 8. Keep playtests and player saves separate

Source revision history, undo/redo and backup are not Core snapshot migration. Pin tests and results to the appropriate project source, grammar, engine identity, execution profile and starting seed or compatible checkpoint under KDD-13. A restored source revision may permit restoration of its matching checkpoints; an incompatible snapshot must remain rejected.

A source edit or branch does not mutate a live session, retroactively modify recorded test evidence or silently change an installed Reader world. Label stale builds and tests. Rebuild and run qualification explicitly. A recovered invalid draft can be repaired without falsely claiming a passing test. Never silently reinterpret or migrate retired snapshot formats.

### 9. Shared operations and accessibility

Use documented shared project operations so Studio, supported headless tools and future MCP cooperate rather than maintain incompatible revision systems. Raw source remains independently accessible. Do not make a GUI-only database, cloud service or proprietary version-control mechanism a prerequisite for creating or rebuilding a world.

Provide accessible recovery and history controls: named revisions, textual changes, keyboard-operable conflict choices, explicit confirmation for destructive operations and readable storage/error status. Do not require interpretation of a branching diagram, colour or dragging. Keep the common save/undo/restore path simple; expose advanced diagnostics without making the novice administer a database.

## Illustrative workflow

A creator has a complete small archive world. They name a revision "Before the new economy", create an experimental branch, import a trading component and begin editing its dialogue. The editor records recoverable work. An external author changes the same action, and Studio discovers a baseline mismatch before applying its own write. Both variants remain available, with an explicit review of the conflicting condition and affected tests.

A process interruption occurs during a later multi-file change. On reopening, the creator can inspect the coherent last persisted revision and the recoverable candidate, rather than receive a falsely successful mixed revision. They choose the desired version, rebuild, and rerun the relevant tests. The original branch still works.

They export a complete source backup to an independent destination and verify restoration into a fresh location. They do not need Git or an AI service to perform any of these actions.

This is a proposed workflow, not a claim that Studio or its project transaction/backup implementation already exists.

## Proposed acceptance contract

Use original, licence-compatible synthetic projects; keep commercial adventures and raw player data private.

1. **Independent creator:** create, save, undo, redo, name a revision, experiment on a branch/copy, restore and make a verified backup using local tools without conventional code, Git or AI. Record actual friction and recovery.
2. **Source fidelity:** round-trip raw and preset-based projects including unsupported valid structures, Unicode narrative, ordered rules, grammar, pinned components, tests and assets. No-op inspection preserves bytes. Undo/redo and explicit restore preserve intended semantics and leave unrelated files unchanged. Retain invalid drafts separately from the last validated build.
3. **Fault-injected persistence:** interrupt a candidate multi-file write at every meaningful publication/recovery boundary, including before/after metadata and asset operations. Reopen through the supported recovery path and verify coherent old/new revisions or an explicitly recoverable incomplete candidate. Include interruption during recovery itself, permission/disk-full failures and stale locks. Measure actual loss windows; do not equate process-kill tests with physical power-loss qualification.
4. **External conflicts:** use two cooperating writers and a noncooperating external editor; change files during open, review, save and recovery, including missed watcher events, rename and deletion. Verify documented concurrency limits, baseline checks, preservation of divergent candidates, explicit conflict resolution and no silent overwrite within the qualified contract. Include ordered rules and semantic interactions not detected by simple path disjointness.
5. **Branches and imports:** create independent branches, import a pinned component, test conflicting edits, undo a logical import where supported, restore a named revision and explicitly adopt selected changes. Verify complete reference/asset closure, no shared mutable-state leakage, and deterministic validation/replay of the intended revision.
6. **Retention and storage:** exercise many revisions, large assets, corrupt/missing history, pinned revisions, storage pressure and interrupted cleanup. Measure bounded disk/memory/I/O use and preserve referenced/pinned and necessary recovery material. No silent destructive pruning; clear user choices when retention cannot continue.
7. **Backup and disaster recovery:** restore a complete selected source revision into a fresh location with the network disabled and original project unavailable. Verify integrity, assets/components/tests, shared compilation and deterministic replay. Exercise incomplete, corrupt, oversized or path-unsafe backup input and destination conflicts. Distinguish same-volume history from independent backup.
8. **Build and session boundaries:** save an invalid draft, fail a compile/export, edit while a test is running, restore an old revision, and attempt incompatible snapshot restore. Preserve the last good build, coherent test evidence and existing source/player-save boundaries. Do not mutate the active session or distribute an unqualified build.
9. **Accessibility and privacy:** complete essential recovery, diff, branch, backup and conflict operations without a mouse-only canvas or colour-only cues. Confirm exported backups and diagnostics contain only selected material; no unexpected telemetry, credentials or player records.
10. **Shared offline workflow:** demonstrate compatible documented Studio/headless operations with exact source identities, independent raw editing, bounded input handling and offline restore. Report supported filesystem/platform assumptions and real crash/durability evidence before claiming guarantees.

## Rejected alternatives

- Relying solely on the undo buffer or autosave: insufficient for revision recovery and independent backup.
- Requiring Git or a cloud account for ordinary creators: violates the local-first workflow.
- Silent last-writer-wins, automatic semantic merge or destructive recovery: risks losing creative intent and source.
- Treating a successful individual file rename as proof of project-wide atomicity or power-loss safety: unsupported without a qualified protocol.
- Unbounded history, implicit remote synchronization or automatic destructive cleanup: threatens resources, privacy and retained work.
- A proprietary editor-only authoritative project store, or treating player snapshots as source history: violates source sovereignty and runtime boundaries.

## Open decisions

- Exact project layout, revision identity, transaction/recovery protocol, storage backend and safe concurrency envelope.
- Undo operation granularity, history retention and autosave cadence, backup representation and optional Git integration.
- Supported filesystems, platforms and measured durability guarantees, including which failures cannot be recovered.
- Accessibility and workflow (KDD-16), external authoring operations and permissions (KDD-17), and GUI platform/framework (KDD-18).
- Encryption, synchronization, automatic backup scheduling, migration and public project/backup formats require separate design and evidence.

**Non-authorisation:** KDD-15 records the agreed design direction and proposed acceptance criteria. It does not authorize Studio implementation, a storage backend or VCS selection, Core/snapshot changes, a project/backup format freeze, new resource limits, hosted infrastructure, or changes to Reader and launch milestones.
