# CAI — Phase 1 Criteria

Status: DRAFT — pending Human approval.

## Goal

Develop CAI-Files first: a practical native Rust application offering everyday file management comparable to a file explorer, extended with integrated interactive file and model viewing, and designed to grow into the common CAI engineering framework.

## Criteria

| ID | Success criterion |
|---|---|
| K01 — Practical file management | A user can rely on CAI-Files for ordinary daily file browsing and management without having to return to another Explorer for the essential workflow. |
| K02 — Integrated viewing | Common engineering and office files can be opened and inspected interactively in CAI, including simultaneous viewing of multiple documents, without repeatedly launching separate applications. |
| K03 — Usability and efficiency | The application is straightforward, responsive and reliable for actual daily engineering work; interaction is consistent across file types, and resource use is appropriate for the target desktop. |
| K04 — Safe and trustworthy operation | Viewing and review do not mutate source files; deliberate file operations respect permissions and prevent unintended data loss. Errors and unsupported content are communicated honestly. |
| K05 — Future extensibility | Phase 1 establishes reusable CAI framework components that future CAD/DWG, IFC/BIM and other packages can extend without rebuilding the shell, duplicating viewers or making the shared framework depend on CAI-Files. |
| K06 — Efficient delivery and evidence | Prefer existing suitable libraries, engines and reusable modules; choose custom work only when justified by gaps. Demonstrate success with real native operation and reproducible evidence, not mockups alone. |

## Scope and minimum baseline

The detailed [minimum requirements C01–C14](MINIMUM-REQUIREMENTS.md) and [Product Spec](PRODUCT-SPEC.md) record the user's current minimum expectations and interaction decisions.
They are a floor, not a complete list or a ceiling: research, design, feasibility testing and actual use may identify omitted capabilities necessary to meet the Criteria.
The Planner must identify such gaps and propose the smallest effective additions with evidence, acceptance tests, impact on schedule and scope, and any decisions requiring Human approval.
Do not add unrelated features merely because an existing library supports them.
Phase 1 is not CAD/BIM authoring, project coordination or AI automation; those are future packages.
Native Rust shell remains a constraint; existing native engines may be integrated behind adapters.

## Planning and evaluation

- [Implementation Plan](PLAN.md) maps Criteria to workstreams and dependencies.
- [Milestones](MILESTONES.md) define usable increments, evidence and gates.
- [Technical Proposal](TECHNICAL-PROPOSAL.md) records reuse candidates and feasibility decisions.
- [Open Decisions](OPEN-DECISIONS.md) records unresolved choices, owners and decision gates.
- Success means satisfying all K01–K06 plus the applicable minimum requirements and any subsequently accepted necessary additions, not simply ticking the initial feature checklist.

Human approval: PENDING. No native test, implementation authorization or license choice is implied.
