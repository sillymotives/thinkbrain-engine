# KDD-18: The Vessel

**Date:** 14 December 2026  
**Status:** Proposed technology-selection strategy; candidate recommendation awaiting owner and independent review. No framework selected.  
**Depends on:** KDD-08 through KDD-17 (drafts #94–#103).  
**Scope:** Studio's GUI technology, host integration, target platforms, distribution and evidence required to select a maintainable implementation.  
**Delivery phase:** S1, after the S0 headless Workshop facade; see [KDD-08 delivery phasing](KDD-008-SOVEREIGN-CREATOR.md#delivery-phasing-and-v1-cutline).  
**Decision owner:** Duncan.

## Context

The preceding KDDs define a local-first, accessible visual authoring environment over a shared deterministic Rust Workshop. The framework must support complex structured editing, readable prose, optional graphs, integrated testing, recoverable projects and future scoped collaboration. It must not dictate the world format or introduce a separate runtime.

A framework choice made on the strength of screenshots, a trivial demo or claimed binary size would not establish suitability for this workload. The purpose of this KDD is to recommend a starting point and a bounded qualification process, not commit the project to a technology before evidence.

References: [KDD-08](KDD-008-SOVEREIGN-CREATOR.md), [KDD-10](KDD-010-ARCHITECT.md), [KDD-13](KDD-013-PATHFINDER.md), [KDD-15](KDD-015-LIFEBOAT.md), [KDD-16](KDD-016-OPEN-WORKSHOP.md), [KDD-17](KDD-017-OPEN-DOOR.md), [Roadmap](ROADMAP.md).

## Proposed decision

**The technology serves the workshop. The workshop does not serve the technology.**

Recommend Tauri 2 with a Rust backend and locally bundled TypeScript/HTML/CSS interface as the leading candidate for a future, separately authorized Studio feasibility slice. Do not commit to a particular frontend framework, graph library, block editor, state-management package or storage implementation yet.

The first experiment should test the leading candidate against the essential requirements. If it meets them with credible maintenance and resource costs, avoid building several competing prototypes merely for comparison. If it fails a material gate, diagnose the failure and evaluate a bounded alternative. Slint is the first proposed native-toolkit challenger; egui and Iced remain possible alternatives where evidence supports their use.

This is an engineering recommendation, not owner acceptance of the final framework.

### 1. Why investigate Tauri first?

Tauri's architecture supports a Rust application backend and a web-based presentation surface. This fits the separation between authoritative Workshop operations and editor presentation. A web UI offers established text, form, layout, keyboard and accessibility primitives, as well as an ecosystem of graphical editing libraries. These are promising starting points, not evidence of accessible or performant Studio implementation.

Tauri uses platform WebViews rather than a single bundled rendering engine: WebKitGTK on Linux, WebView2 on Windows, WKWebView on macOS. This reduces the need to bundle an independent browser engine but introduces host runtime dependencies, rendering differences, accessibility variation and security/update obligations. Installer size alone is not memory usage or installed footprint.

Tauri's code is offered under permissive MIT/Apache-2.0 terms where applicable. This is favourable for investigation, not a completed dependency, asset or distribution licence audit.

Upstream material consulted 14 December 2026:
- [Tauri architecture](https://v2.tauri.app/concept/architecture/)
- [WebView versions](https://v2.tauri.app/reference/webview-versions/)
- [Tauri capabilities](https://v2.tauri.app/security/capabilities/)
- [Tauri source and licensing](https://github.com/tauri-apps/tauri)
- [Slint licensing and FAQs](https://slint.dev/faqs)
- [Slint licence terms](https://slint.dev/legal/)
- [egui documentation](https://docs.rs/crate/egui/latest)
- [Iced project](https://github.com/iced-rs/iced)

Slint offers a native Rust-compatible declarative UI and is a plausible challenger for constrained hardware. Its applicable licence terms, actual accessibility support and advanced authoring widgets must be qualified; neither upstream footprint claims nor availability of a no-fee licence settle the Studio decision. egui's immediate-mode design and Iced's declarative architecture may suit particular editor workloads, but their suitability for complete accessible, long-form authoring must be demonstrated. Iced's project currently describes itself as experimental. These observations do not rule out any alternative or constitute benchmark results.

### 2. Maintain the architecture boundary

Keep Core independent of GUI and host I/O. Shared Workshop functionality owns authoring operations, validation, deterministic compilation, interpretation and execution. Project persistence and privileged host operations belong outside Core under the separately qualified KDD-15 and KDD-17 contracts.

The UI is an editing and presentation client. Use bounded, structured Rust-facing operations with explicit revision and session preconditions. No duplicated compiler, rules interpreter, grammar engine or authoritative second world model in TypeScript. Display state and draft buffers are not authority. Preserve the full typed integer domains across any serialization bridge; do not silently round 64-bit values through JavaScript Number. Carry them across the bridge as the existing canonical decimal strings (`DecimalI64`, `DecimalU64`). Qualify round-trips of `i64::MIN`, `i64::MAX`, `2^53+1` and `u64::MAX`, and reject malformed or out-of-range input.

Bundle required local UI resources. No mandatory external fonts, CDNs, analytics, network sign-in or model calls. Treat authored narrative, imports, media alternatives and other untrusted strings as data, not executable HTML, JavaScript, host commands or authorization. Qualify rendering sanitization, navigation restrictions, least-privilege command exposure and relevant content security policy. Tauri capability declarations alone do not validate application-specific authority or source revision checks.

Long-running compilation, automated exploration and I/O must not block ordinary interaction indefinitely. Define bounded worker/session isolation, cancellation, resource accounting and recoverable results through the shared tools. Do not assume all current Workshop commands already expose appropriate library interfaces.

### 3. Platform priorities

Recommend Linux as the first development and feasibility host, followed by Windows qualification before declaring a general desktop release for those platforms. macOS support is desirable but requires actual build, distribution, signing and accessibility evidence. Mobile authoring is a separate future decision, not a reason to compromise the desktop workflow or replace the current Reader architecture.

Include existing older Linux hardware in practical measurements, alongside a representative Windows host and any later supported target. Establish actual hardware, operating system, display environment, WebView/runtime versions and assistive-technology combinations before defining minimum support. Do not extrapolate from a powerful development machine, an emulator or a trivial demo.

Offline use and offline installation are distinct. Qualify the selected distribution artifacts and any platform runtime prerequisites, including installation on a clean supported offline host if claimed. Dependency availability, security servicing, signing, update integrity and reproducible builds require explicit evidence. A framework supporting a target does not automatically qualify Studio on that target.

### 4. Operation Sea Trials: bounded feasibility

Only after owner authorization, a concrete creator requirement and S0 qualification, prepare a small original synthetic editor workload. It is a disposable or independently reviewable feasibility artifact, not the beginning of an uncontrolled Studio implementation.

Use the same authored fixture and acceptance tasks for any candidate being compared:
- Open an editable world and preserve its source on no-op inspection.
- Edit an entity and relation through structured controls; display a focused relationship graph with a keyboard-accessible equivalent.
- Compose and reorder nested typed conditions and effects; show actual shared validation diagnostics.
- Edit long-form prose, Unicode and conditional variants without source loss.
- Invoke actual shared compilation, a seeded playtest and a representative bounded test operation.
- Exercise a save/recovery or revision-conflict flow within the available qualified persistence contract. Any mock is explicitly labelled and cannot satisfy the persistence gate.
- Demonstrate keyboard-only and actual assistive-technology operation of representative tasks. A visual graph cannot be the sole usable editing surface.
- Render adversarial authored strings without executing them or exposing privileged operations.

Hard gates for any candidate, applied with the same tasks on the first (Linux) host:
- 64-bit precision across the UI bridge, as in §2.
- Representative tasks completed with Orca over AT-SPI on the candidate's Linux rendering stack (WebKitGTK for Tauri). Measure against WCAG 2.2 AA, interpreted for a desktop application: the owner-selected accessibility target (14 December 2026). It is a target to qualify against, not a conformance claim.
- Peak and steady memory for the full process tree, including WebKitWebProcess and other helper processes, with measured memory reclaim after repeated project open/close on the older Linux hardware.

Record release-build cold/warm startup, process-tree peak and steady memory (including WebView processes where applicable), installed/download sizes and runtime dependencies, editing/search responsiveness, compile/test responsiveness, repeated project open/close behaviour and resource recovery. Record workload size, hardware, OS/runtime versions, toolchain, dependency lock and measurement method. Use a representative dense original world, not merely padded JSON or a blank screen. Compare actual creator tasks and development/maintenance effort, not just framework LOC.

Before a prototype begins, agree practical acceptance thresholds for the declared hosts and essential workflows. Establish baselines and constraints from measured evidence rather than fabricate numerical targets here. Retain separate results for unsupported or untested capabilities.

### 5. Selection gates

A candidate is disqualified from the declared initial release workflow if essential authoring operations cannot be made accessible, local/offline creation is compromised, source fidelity or deterministic shared execution fails, the trust boundary is unsound, or necessary distribution rights cannot be established. Performance and resource targets must be met on declared hosts or addressed by an explicitly approved scope change supported by evidence.

Review the exact candidate, dependency graph and known limitations. Prefer a maintainable, small dependency surface and stable documented interfaces. Pin exact dependency versions during qualification, review direct and transitive licences, and plan security maintenance and supported platform updates. Do not invent an obligation to use a particular framework merely because the experiment was implemented in it.

If the leading candidate meets the gates, the owner may ratify it in a separate recorded selection decision. If not, investigate the specific blocker and the most promising alternative; stop rather than conduct open-ended framework research. Any prototype or ratification remains separate from Reader implementation and launch gates.

## Proposed acceptance contract

1. **Shared semantics and fidelity:** representative edits produce intended authoritative source changes; shared compiler and seeded replay agree with headless tools. No-op inspection and presentation changes preserve source. Unsupported declarations remain preserved and visible.
2. **Accessible interaction:** keyboard-only and actual assistive-technology tests cover essential representative editing, block ordering, prose, diagnostics and playtest navigation. Record concrete host/tool combinations and gaps. Apply the KDD-16 release requirements, not merely an automated accessibility score.
3. **Offline and trust:** run creation, validation and tests with network disabled. Test malicious authored strings, forbidden native commands, path escapes, stale revisions and inappropriate author/debug exposure. No automatic external access or second interpreter.
4. **Performance:** measure the defined representative workloads on declared hardware with reproducible release-build methods and explicit thresholds; include full process memory, long-running work, responsiveness and repeated open/close. Distinguish framework overhead from Workshop work.
5. **Distribution and maintenance:** prove actual installation and operation on each claimed target, inventory runtime prerequisites, verify applicable licences, and document update/security responsibilities. Offline clean-host installation is a separate claim to test if offered.
6. **Decision evidence:** reviewers can reproduce the candidate comparison and see the remaining gaps, trade-offs and costs. Owner ratification records the exact qualified selection and scope; no framework adoption follows automatically from a successful demo.

## Open decisions

- Frontend framework and editor libraries, if any; actual accessibility architecture and standards/version to qualify.
- Minimum supported desktop hosts, distribution artifacts, installation prerequisites and signing/update choices.
- Shared library/operation boundaries, project persistence, IPC, cancellation and test interfaces.
- Numerical host budgets and acceptance thresholds grounded in measurements.
- Final framework selection and separate Studio implementation authorization.

## Non-authorisation

This KDD proposes the selection process and a leading candidate. It does not authorize building the prototype, creating a product repository, adding dependencies, selecting a final framework or frontend library, introducing a new Core feature, freezing source/project/package formats, changing budgets or bringing forward the roadmap's M7 start gates: for Studio, a concrete author or player requirement per capability; for Operation Open Door, owner approval, concrete independent-creator need and qualified shared contracts. No Reader, adventure or release milestone changes.

The complete KDD-08 through KDD-18 stack should receive an integrated independent review before implementation planning: check internal consistency, essential versus deferred capabilities, scope and dependencies, accessibility, source integrity, security and actual Workshop gaps.
