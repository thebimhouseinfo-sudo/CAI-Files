# AGENTS.md — CAI contributor guidance

This repository is shared by human contributors and development agents (including Codex and GSA). No particular agent framework is required.

## Read before working

- [Criteria](docs/CRITERIA.md): product goal and outcome gates K01–K06.
- [Minimum Requirements](docs/MINIMUM-REQUIREMENTS.md): acceptance floor C01–C14, not exhaustive.
- [Plan](docs/PLAN.md) and [Milestones](docs/MILESTONES.md): workstreams, dependencies and exit gates.
- [Product Spec](docs/PRODUCT-SPEC.md): detailed UX and behavior.
- [Technical Proposal](docs/TECHNICAL-PROPOSAL.md): proposed dependencies, alternatives and M0 evidence gates.
- [Rust Skills](docs/RUST-SKILLS.md): task-specific implementation and testing guidance; load relevant sections only.
- [Open Decisions](docs/OPEN-DECISIONS.md): unresolved decisions, owners and gates.
- [ADR-001](docs/adr/0001-native-host.md): first proposed architecture decision.
- [Reference demos](docs/reference/README.md): UX fixtures; current Product Spec takes precedence.

These documents are currently drafts. Do not interpret a proposed dependency as a locked choice, or a draft as authorization to implement or release. Preserve explicit human decisions and resolve conflicting document revisions before affected work.

## Architectural constraints

- CAI is the shared native Rust engineering framework; CAI-Files is the first feature package. Use `cai-files` only for Explorer-specific functionality, not generic shell, document/view, renderer, selection, or platform contracts.
- Reuse existing libraries/engines and eligible upstream modules first. Verify API compatibility, licensing, packaging and native behavior before committing to a dependency. Prefer thin adapters over rewriting mature engines.
- Keep document data, per-view state and pane layout separate. Share IFC geometry/rendering, camera, picking and visibility between quick view and future BIM.
- Use native Rust GUI for application chrome. HTML rendering is a separate isolated document capability, not the shell.
- Preserve source bytes in all viewing/review operations. File mutations require deliberate filesystem commands; never silently overwrite or permanently delete.
- Follow the product's tree, selection, ribbon, inspector and view layout contracts. Do not implement future CAD/BIM editing in Phase 1.

## Work and evidence

- Work against an agreed scope and plan; record dependency decisions and limitations.
- Use real target-platform tests for native claims. Label mock, static inspection and unverified behavior separately.
- Keep changes bounded, review diffs, preserve unrelated files, and report failures or blockers explicitly.
- Treat existing source and tests as the implementation truth once they exist. Do not claim a passing build from documents or mockups.

## Coordination

Product specifications belong in this repository for all contributors. External orchestrators may maintain their own task, approval, milestone and verification records. GSA (GPT Super Agent) is an optional orchestrator; P-40BE is its project handle, not a product dependency. It maintains operational records separately; synchronize exact product document revisions before relying on an approval. Do not duplicate or silently diverge product requirements across systems. Criteria owns outcome gates, Minimum Requirements owns requirement IDs, Product Spec owns detailed behavior, Plan/Milestones own delivery sequencing, and Rust Skills references these rather than defining separate behavior. Research necessary additions to the minimum baseline when evidence shows they are needed to meet Criteria; propose scope and acceptance changes for review. License/use class is unresolved; no new distribution license is implied.
