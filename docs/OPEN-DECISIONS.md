# Open Decisions — CAI Phase 1

Status: DRAFT decision register. Recommendations are not approvals.
Owner means the role responsible for preparing or confirming a decision; a contributor may perform several roles.
Resolve blocking decisions before the affected work; record evidence and revision in the linked ADR. Do not delay unrelated work.

| ID | Decision / recommendation | Owner | Gate / status |
|---|---|---|---|
| OD01 | Use class and license: recommend designing for potential commercial redistribution, private repo and no new license grant until Human decides. | Human + license review | Before dependency adoption/distribution; OPEN |
| OD02 | Windows x64 first; macOS portability, not necessarily same release. | Human + Planner | Before Plan approval / host selection; OPEN |
| OD03 | macOS modifier mapping: Command+left adds, Command+right removes; native Ctrl+click remains context menu. | Designer + Tester | Native target feasibility; PROPOSED |
| OD04 | Exact Office extensions/fidelity, IFC schema/geometry coverage and IFC/GLB properties; no universal IFC claim. | Technical Lead + Tester | M0 real fixtures; OPEN |
| OD05 | 3D rectangle Window/Crossing and occluded-object inclusion, Isolate Selected and restore semantics, mixed visibility indicator, Ctrl+drag in 3D. | Designer + Human | Before relevant implementation; OPEN |
| OD06 | Native performance thresholds and sample corpus. | Planner + Tester | M0 measurements; PROVISIONAL |
| OD07 | App event-loop host, renderer/GUI integration and child-WebView airspace. | Technical Lead + Tester | M0; [ADR-001](adr/0001-native-host.md) PROPOSED |
| OD08 | Review Redo, exact persistence/autosave policy and failed-save UX. | Designer + Human | Before review workflow; PROPOSED |
| OD09 | Native engine worker boundary, packaging and crash recovery. | Technical Lead + Tester | M0 fault injection; PROPOSED |
| OD10 | Many-pane minimum size, equal sizing and splitter/overflow behavior. | Designer + Tester | Before layout implementation; PROPOSED |
| OD11 | Cloud placeholder detection/hydration consent and offline fallback per OS. | Designer + Tester | M0 platform spike; PROPOSED |
| OD12 | Exact reference fixture provenance, supported fonts, licensing notices and distributable packaging. | Technical Lead + Tester | M0/release gate; OPEN |
| OD13 | Context-menu targeting in multi-select and modified selection in an inactive tiled model pane; preserve Explorer's active document for selection-only gestures. | Designer + Tester | Before interaction implementation; OPEN |

## OD01 — Use class and license

Plan for possible commercial distribution but do not assume a license choice or open-source grant.
Repo is private; no LICENSE file until the owner explicitly chooses.
Inventory actual dependency versions and licenses, notice/source obligations, linking/distribution model and transitive dependencies.
The Keel, IFC-Lite, IfcOpenShell and LibreOffice candidates need that review; personal use is not proof that redistribution is permitted.
Research spikes may be evaluated separately from adoption.

## OD06 — Provisional performance acceptance

Numbers are proposed starting targets, not measured facts.
Use documented target hardware, release build, local SSD and reproducible fixture hashes; record cold and warm runs (at least five each), peak RAM/VRAM, errors and UI input latency.
Record actual p95 or worst case when sample count is insufficient.

| Scenario | Initial target |
|---|---|
| Local directory with 10,000 entries | First useful visible rows ≤ 0.5 s; fully sorted results ≤ 2 s |
| Switch to cached PDF/image/Excel/3D document | Active UI feedback ≤ 0.1 s; first useful view ≤ 0.5 s |
| Real local 50 MB IFC MEP fixture | First usable geometry ≤ 10 s; progress visible within 0.25 s |
| Interaction during background load | No main-thread I/O stalls; p95 interaction response ≤ 100 ms |
| Cancel superseded load | Ignore stale results immediately; bounded resources released after worker cancellation/termination |

IFC byte size alone is not complexity: document entity/mesh/triangle counts and representation types.
Select fixtures and revise limits based on actual hardware baseline, preserving the goal of responsive everyday use.
Report slow or failed cases rather than declaring PASS from a mock.
