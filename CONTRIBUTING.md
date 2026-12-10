# Contributing to CAI

Read [AGENTS.md](AGENTS.md), the [Criteria](docs/CRITERIA.md), [Product Spec](docs/PRODUCT-SPEC.md) and task-relevant [Rust Skills](docs/RUST-SKILLS.md).
The repository is shared across developer tools and agent workflows; no orchestrator is mandatory.

- Propose bounded changes in a branch and PR with Criteria K IDs and minimum requirement C sub-IDs, changed behavior, test evidence and limitations.
- Keep outcome Criteria separate from minimum requirements and detailed UX; update the Plan/Milestones and Technical Proposal revision references when needed. Propose evidence-based additions to satisfy Criteria, not unrelated scope expansion.
- Record architecture and dependency choices in ADRs; do not treat open proposals as approvals.
- Reuse existing libraries or eligible modules before writing a generic engine; review licensing, dependencies and packaging.
- After Rust source exists, use the repository's documented cargo format/check/clippy/test commands and real native target tests. Do not label mock/static evidence as native PASS.
- Do not include secrets, local proprietary project documents, build artifacts or private paths. Use approved disposable fixtures.
- Use class and license remain unresolved (OD01); contribution and redistribution terms require owner decision. No open-source grant is made by this file.

## Documentation traceability

Before a documentation PR is ready, run `python scripts/check_doc_revisions.py` from the repository root (Python 3 and Git required).
The script fails if Plan or Technical Proposal has missing, duplicate or stale baseline hash references, if a reference fixture no longer matches its hash in `docs/reference/README.md`, or if a relative Markdown link is broken. CI runs the same check on every pull request.
If a baseline changes, review affected downstream documents before updating their hashes; a hash match proves revision consistency, not semantic approval.
