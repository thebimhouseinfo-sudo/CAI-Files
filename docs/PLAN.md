# CAI — Phase 1 Implementation Plan

Status: DRAFT, ready for planning review; not approved for production implementation.
Criteria revision: a0fb656448cc9c1e28b987855e7a78c1363b55ff
Minimum requirements revision: 303b58f6ba030c2ee17a70fbb7a12f7f7d9040ad


## Three staged Windows deliveries — 2026-12-11

The owner set the following priority for ongoing CAI-Files development. This changes sequencing, not Phase 1 acceptance criteria or open technical decisions.

1. **Explorer, PDF, images (W2/W3):** prioritize real file-management workflows and safe file operations, then document viewing and review. Reuse the current Windows spike; advance shared shell work only where these workflows need it. Verify view-state continuity and unchanged sources on disposable fixtures.
2. **Excel, Word, TXT, Markdown (W4):** extend the existing XLSX and text previews and qualify Word against real documents. Record supported formats and fidelity; do not substitute a mock or silent fallback.
3. **Other file types and remaining 3D work (W4/W5):** continue once the earlier priorities are sufficiently complete. Preserve the existing IFC path and regression coverage; do not remove it or expand 3D ahead of the new priorities.

Deliver exactly these three functional packages, in sequence, as cumulative Windows builds. Each package keeps the previously delivered functionality. A package ships only after its own scope has been checked and limitations documented; later groups do not block delivery of a ready earlier package. Label internal CI artifacts as test-only; do not send interim builds between packages. Keep the draft branch unmerged. This does not authorize making the repository or artifacts public.

## 1. Objective and approach

Deliver CAI-Files as a daily-use advanced file explorer with integrated interactive document/model viewing.
The [Criteria K01–K06](CRITERIA.md) are the outcome gates.
The [minimum requirements C01–C14](MINIMUM-REQUIREMENTS.md) and [Product Spec](PRODUCT-SPEC.md) are the initial acceptance floor.
Use research and real workflow tests to discover missing requirements and improve the plan; do not mistake the floor for the full solution.
The [Technical Proposal](TECHNICAL-PROPOSAL.md) supplies candidates, not locked dependencies.
The [Milestones](MILESTONES.md) specify deliverable checkpoints.

## 2. Planning workflow

1. Validate the goal, the minimum baseline and outstanding [Open Decisions](OPEN-DECISIONS.md) with the Human.
2. Research existing libraries/modules and representative daily file-management and viewing workflows. Identify gaps against K01–K06.
3. For each necessary additional requirement, record the user problem, criterion, evidence, minimum solution, test and cost/schedule impact. Update the minimum baseline/Product Spec after review; changes to the goal, scope, safety or commitments require Human approval.
4. Run M0 technical feasibility on disposable fixtures before locking architecture/dependencies. Separate static research, mock and native evidence.
5. Deliver small usable increments; run independent review and native acceptance at each milestone. Record failures and scope deviations, do not waive requirements silently.
6. Reassess practical use with the Human before release. Iterate where a real workflow is blocked even if initial checklist passed.

## 3. Workstreams and dependencies

| Workstream | Work and output | Depends on | Criteria / baseline |
|---|---|---|---|
| W0 Product discovery and feasibility | Daily-use workflow study; requirement gap register; platform/license/host ADRs; library and native spikes; benchmark baseline; packaging/security strategy | Human goal and research access | K01–K06; C09–C11 |
| W1 Shared CAI foundation | Cargo workspace, app composition, module/command registry, shared document/view/pane lifecycle, input/selection, contextual inspector, async jobs, rendering and storage boundaries, View layouts; independent extension smoke test | Accepted M0 host/platform choices | K03–K06; C01,C08–C11,C13–C14 |
| W2 Explorer package | Tree, drives/mounts, Pin/Favorites, selection, file operations and native OS integration, new-file capabilities, cloud consent, watches/search/sort; real file fixtures | W1 contracts, W0 OS spike | K01,K03,K04,K06; C02–C05,C08,C13 |
| W3 Shared 2D and PDF/image | Reuse PDF/image decoding, viewport transforms, review overlay/persistence, snapshots, navigation, source safety and failure recovery | W1 contracts, W0 decoder spike | K02–K06; C06,C08–C09,C14 |
| W4 Office/text/HTML | Reuse Office parsers/conversion and isolated HTML renderer; interactive workbook grid and other document viewing; actual format/fidelity evidence | W1, reusable W3 PDF viewer for conversion path; W0 format/airspace checks | K02–K04,K06; C07–C09,C14 |
| W5 Shared 3D | Reuse IFC geometry/GLB parser/renderer, native view controls, picking, source catalog, visibility, inspector; BIM-ready shared APIs and format fixtures | W1, W0 host/IFC engine gate | K02–K06; C08–C09,C11–C14 |
| W6 Integration and release | Mixed-format layouts, end-to-end workflows, lifecycle/cancellation, multi-model memory, crash recovery, regression, packaging and user acceptance | W2–W5; unresolved release gates closed | All K/C |

W2, W3 and W5 can run in parallel once W1 contracts and their relevant M0 decisions are stable.
W4 can research in parallel, but conversion integration uses the established PDF viewer.
No workstream may change shared contracts without coordinating impacted consumers and recording the decision.

## 4. Technical constraints and responsibilities

- Reuse suitable libraries first; no new general-purpose parser, geometry engine, GUI engine or Office renderer without a measured reason.
- Rust is the application framework, not a requirement for every native dependency. Isolate risky native decoders where feasible; record failure containment.
- Keep CAI core neutral. Explorer-specific features belong to cai-files only. Document data, independent view state and layout panes have separate identities.
- Use actual supported file formats, local permissions, immutable source viewing, protected review persistence and honest unsupported-format fallback.
- Planner owns scope/gap analysis and dependencies; Designer owns interaction decisions; Technical Lead owns ADRs and library integration proposals; Coder implements bounded tasks; Tester verifies real native evidence; Reviewer challenges criteria coverage, correctness, license and scope. Roles may be filled by humans or any agent tool; no GSA dependency.
- Do not activate future CAD/BIM authoring, AI or project coordination in Phase 1.

## 5. Evidence, deliverables and change control

Each implementation task references K IDs and relevant C sub-IDs, input fixtures, exact source revision, intended output, test commands, native hardware/runtime and acceptance.
Use the release evidence categories: PASS, FAIL, BLOCKED, UNVERIFIED, or NOT APPLICABLE with reason; report mock/static separately.
Maintain a criteria coverage matrix at milestone closeout, including any additional accepted requirements.
Use git branches/PRs as appropriate; keep app-owned review data and test outputs out of source fixtures.
Report remaining gaps, risk, licensing, resource budget and user workflow limitations.

## 6. Scheduling and decisions

No calendar date or effort estimate is committed before M0 produces measured evidence and a breakdown.
Estimate reuse/integration effort, native testing, packaging and contingency per workstream at M0; update estimates when a fallback changes.
Resolve use class/license before dependency adoption/distribution; resolve target platform and host before W1; resolve relevant open UX/format/performance decisions before each affected workstream.
The next actionable planning gate is Human review of Criteria and Plan, followed by the approved M0 research/spikes. The draft itself is not implementation authorization.
