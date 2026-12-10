# CAI — Phase 1: CAI-Files

CAI is a native Rust engineering framework. CAI-Files is the first usable package/release: a tree-first advanced file explorer with integrated read-only document and 3D model viewers. Shared shell, layout, document/view, selection and rendering contracts belong to CAI and are intended for future CAD/DWG and IFC/BIM authoring packages.

## Project documents

| Document | Purpose |
|---|---|
| [Criteria](docs/CRITERIA.md) | Short goal and outcome criteria K01–K06 |
| [Minimum Requirements](docs/MINIMUM-REQUIREMENTS.md) | Functional/nonfunctional acceptance floor C01–C14 |
| [Plan](docs/PLAN.md) | Outcome-driven implementation workstreams, dependencies and gap discovery |
| [Milestones](docs/MILESTONES.md) | Usable increments M0–M6 and exit gates |
| [Product Spec](docs/PRODUCT-SPEC.md) | Detailed interaction and UX contracts |
| [Technical Proposal](docs/TECHNICAL-PROPOSAL.md) | Reuse-first library/engine candidates and M0 feasibility gates |
| [Rust Skills](docs/RUST-SKILLS.md) | Domain guidance for implementation, testing and review |
| [AGENTS.md](AGENTS.md) | Portable instructions for human and agent contributors |
| [Open Decisions](docs/OPEN-DECISIONS.md) | Owners, blockers and proposed measurable gates |
| [ADR-001](docs/adr/0001-native-host.md) | Native host comparison, not yet accepted |
| [Reference demos](docs/reference/README.md) | Original HTML interaction fixtures |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Development and review guidance |

## Status

Documentation bootstrap only. Product use class and distribution license remain open; no license grant is implied. The Criteria and Technical Proposal are drafts; Plan and Milestones are drafts; no production dependency lock, native build or test PASS is claimed. Windows-first is proposed, not an approved cross-platform commitment. Start with M0 feasibility after scope/plan authorization.

## Development principles

- Reuse existing libraries and eligible source modules before custom implementation.
- Native Rust UI shell; format-specific HTML rendering may use an isolated document WebView.
- CAI shared APIs must not depend on or be named after the Explorer-specific `cai-files` package.
- Source documents stay unchanged by viewing, selection, visibility and review overlays.
- Distinguish actual native tests, mocks and static inspection.

The product documents in this repository are the shared development reference for Codex, GSA, other agents and human contributors. GSA (GPT Super Agent) is an optional orchestration system; its operational Project Memory remains separate (P-40BE is its project handle); reconcile product document revisions with its approval records before GSA execution. No agent-specific runtime is required to read these documents.
