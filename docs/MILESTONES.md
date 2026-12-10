# CAI — Phase 1 Milestones

Status: DRAFT gate definitions; M0 research is authorized and in progress, not passed.
See [Criteria](CRITERIA.md), [Minimum Requirements](MINIMUM-REQUIREMENTS.md), [Plan](PLAN.md), [Technical Proposal](TECHNICAL-PROPOSAL.md) and [Open Decisions](OPEN-DECISIONS.md).

Milestones are checkpoints with independently reviewable deliverables, not fixed calendar dates.
A milestone exit needs actual evidence against the applicable K/C identifiers plus accepted research-driven additions.
Partial usable builds may be delivered earlier with clear limitations.

| Milestone | Deliverable / usable increment | Dependencies | Exit gate |
|---|---|---|---|
| M0 — Research & feasibility | Requirement gap report, validated technical choices/ADRs, native library spikes, fixture set, performance baseline and estimated work breakdown | Criteria/Plan review; relevant Human decisions | Native host + mixed panes; real file operations; actual IFC/GLB geometry, PDF/Office/HTML viability; dependency/license and fault isolation evidence; no unsupported capability claimed |
| M1 — CAI shared framework & shell | Native application skeleton with independent module registration, shared document/view/pane state, layout, contextual commands, inspector and event/async boundaries | M0 accepted host/contracts | A separate feature module integrates without shell rewrite; native input and layout/state tests; no dependency on cai-files |
| M2 — CAI-Files Explorer | First practical file-manager increment: tree roots, Pin/Favorites, selection, file actions, New, watches and external open | M1 and platform decisions | Daily file operations with real disposable fixtures, cloud placeholder behavior, native clipboard/drag/drop/recycle and source safety; K01 workflow gap review |
| M3 — PDF & image | Everyday engineering document review: shared 2D viewport, read-only navigation/markup/snapshot | M1, PDF/image gate; M2 for integrated workflow | Real PDF/image tests, transforms, review persistence and source hashes, failure recovery, integrated open/tab/layout |
| M4 — Office, TXT & HTML | Office/text document viewing, Excel grid interaction and isolated HTML rendering | M1; M3 reusable PDF renderer where needed | Supported real document corpus, fidelity and security/focus/tile tests; documented format limitations and no silent fallback |
| M5 — IFC & GLB | Shared 3D quick inspection, Object Tree, selection/visibility, View Pad and native geometry | M1 and M0 IFC/host gates | Actual geometry, placements/units, source identity, camera and hide/show; performance and crash isolation; reusable BIM scene/view boundary |
| M6 — Integrated Phase 1 release | Packaged native CAI-Files with mixed-format workflows, acceptance report and user trial | M2–M5 | K01–K06 and all applicable minimum/accepted additional requirements satisfied; independent native review, reproducible build, packaging/license clearance, resolved critical defects, explicit Human acceptance |

## Milestone closeout record

For each milestone record:
- Exact commit/build, fixture hashes, hardware/OS and test evidence.
- Applicable Criteria and requirement IDs, result and evidence links.
- Research findings, new requirements, decisions and unresolved defects.
- Usable features and known limitations; any exception requires explicit review/approval.
- Updated dependency and effort forecast; next milestone readiness.

## Current status

M0 is IN PROGRESS — see [kickoff evidence](m0/REPORT.md). M1–M6 remain PLANNED / NOT STARTED.
The existing repository contains documentation and HTML interaction references, not production Rust.
No dates, technical acceptance, license clearance or native PASS are asserted.
