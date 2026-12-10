# M0 — Research and feasibility: kickoff evidence

Date: 2026-12-10
Status: IN PROGRESS. This is actual first-pass evidence, not M0 exit or production dependency selection.
Baseline: f88530803892d8a00815f1faf374c1422e1d4765 (PR #1 already merged before kickoff).
Human instruction: final check and start; authorize research and disposable feasibility probes. Do not infer release-license or production-host approval.
Criteria: a0fb656448cc9c1e28b987855e7a78c1363b55ff; minimum requirements: 303b58f6ba030c2ee17a70fbb7a12f7f7d9040ad.
Plan: [PLAN.md](../PLAN.md); gate definitions: [MILESTONES.md](../MILESTONES.md), [TECHNICAL-PROPOSAL.md](../TECHNICAL-PROPOSAL.md), [OD register](../OPEN-DECISIONS.md).

## Baseline verification

- Main tree contains 18 files: product documents, reference demos, docs checker and workflow; no production Rust.
- PR #1 Docs check run 48488458775 completed success; main push Docs check run 48491715736 completed success.
- Criteria/minimum hashes, Plan/Technical Proposal references and reference fixture SHA match. These are documentation checks only.

## M0.1 — Keel source-level extraction audit (static evidence)

Upstream: [Keel exact revision](https://github.com/Runitupshawty/keel/tree/fc866a731521fed7bfc5f7b6999cb968886a1d80), workspace version 0.23.0, MIT OR Apache-2.0 as declared in root Cargo.toml; both license files are present. No full transitive license audit or build has been done.

| Upstream path | Finding / reuse disposition |
|---|---|
| crates/keel-vfs/src/lib.rs | Public local, entry, provider, router, ops, fsattr, volume, clipboard, drag_out and shell modules; inspect their exact local-only dependency boundary next. |
| crates/keel-vfs/src/clipboard.rs | Windows CF_HDROP and Preferred DropEffect implementation; candidate for bounded reuse of read/write file clipboard. Validate interop with Windows Explorer, cut/copy and errors. |
| crates/keel-vfs/src/drag_out/ | Platform-specific Windows/macOS/X11 implementations; audit Windows COM drop source/data object first. Do not adopt UI-specific gesture semantics. |
| crates/keel-vfs/src/ops | Candidate file operation implementation; audit conflicts, cancellation, cross-volume moves, recycle, symlink/reparse behavior, source retention on error. |
| crates/keel-vfs/src/shell.rs | Native Windows properties/context menu adapter; CAI retains its own context-menu actions and selection contract. |
| crates/keel-vfs/src/trashbin.rs | Existing Trash virtual browsing/restoration implementation includes permanent removal. Do not expose that behavior in Phase 1. Use safe OS recycle operations only. |
| crates/keel-vfs/Cargo.toml | publish=false; default archive/cloud features. Even with defaults disabled, SSH/SFTP, FTP, TLS, keyring, async and other nonessential dependencies are unconditional. Avoid whole-crate adoption until dependency graph is audited. |
| crates/keel-core/src/lib.rs | SQLite-oriented library/indexing/jobs with blocking calls and network-related workflows; not equivalent to a minimal filesystem core. No wholesale reuse. |
| crates/keel-preview/Cargo.toml | publish=false; uses image/resvg/calamine/pdfium-render and depends on keel-core and keel-vfs. Prefer underlying engines and bounded source extraction if justified. |

Recommendation: compare small licensed module extraction versus thin windows-rs/standard library adapters. Do not fork Keel GUI, cloud/SSH/archive/daemon or credentials functionality. Record exact source/license notices if extraction is approved. Native correctness, full dependencies and extraction cost remain UNVERIFIED.

## M0.2 — IFC-Lite source-level audit (static evidence)

Upstream: [IFC-Lite exact revision](https://github.com/LTplus-AG/ifc-lite/tree/4aa4e120bb6d93bf2d39f940f22612159dd78387), workspace version 33.0.0, MPL-2.0 as declared in Cargo.toml. This is observed upstream main, not a selected release or locked dependency.

- rust/core/Cargo.toml: parser/data crate, default features empty.
- rust/geometry/Cargo.toml: actual meshing/CSG, default features empty; upstream describes an in-tree Rust CSG kernel. Geometry-quality comments acknowledge some non-watertight output/fallback tradeoffs; real MEP evidence is essential.
- rust/processing/Cargo.toml and src/lib.rs: shared processing pipeline for HTTP server/native FFI, mesh/instance/types, georeferencing and diagnostics exports. Prefer evaluating the existing processing pipeline rather than reconstructing geometry orchestration from parser + geometry alone. Evaluate default-features=false for IFC-only spike; ifcZIP/cache optional.
- Workspace default release profile uses panic=abort; an isolated geometry worker is prudent. Audit selected dependency license/packaging obligations before adoption.

Recommendation: evaluate native ifc-lite-processing behind a shared CAI geometry-worker boundary, with retained source entity IDs, units, coordinate frames, meshes and diagnostics. IfcOpenShell remains fallback. No actual IFC mesh build, native Rust compilation, schema coverage or fidelity test has run.

## M0.3 — Office conversion smoke (executed, Linux engine only)

Environment: Linux x86_64 container, LibreOffice 25.2.3.2 (Build 2), Python, python-docx/python-pptx, PyMuPDF. cargo/rustc were not available on PATH; this is not a Windows/macOS native CAI test.
Inputs: generated disposable one-page DOCX containing heading, equipment text and 2x2 table; one-slide PPTX with equipment text. Separate temporary profiles and output directory. Source SHA256 before/after checked.
Command for each: soffice -env:UserInstallation=file:///temporary/profile --headless --convert-to pdf --outdir temporary/output input.
Output verified with PyMuPDF: page count, text marker, rasterization, source hash unchanged.

| Fixture | Exit | Elapsed single run | PDF bytes | Pages | Raster | Text/source |
|---|---|---:|---:|---:|---|---|
| word.docx | 0 | 1.515 s | 20748 | 1 | 612x792 | expected marker present / unchanged |
| slides.pptx | 0 | 1.228 s | 11752 | 1 | 720x540 | expected marker present / unchanged |

Input hashes (generated for this run, fixtures temporary):
- word.docx: 046e68b1e329327ce091b9311d0b41aba925dee759a63ac226532452dc94ecfd
- slides.pptx: d1b1610ce49062f717ff126c8b4488395fa037d054595730e139b544bbb70849

PASS only for basic DOCX/PPTX-to-PDF external engine smoke on Linux; not native CAI, visual fidelity, legacy formats, PDFium, security isolation, time budget or a production dependency decision. These single measurements are not OD06 benchmarks. Fixtures did not include macros, external links or malformed files. Need reproducible real document corpus and process fault tests on target OS.

## First-pass workflow gap hypotheses

- Essential Explorer workflow includes reopening a frequently used working folder, sorting and comparing files, selection/copy/move with clear destination, and handling unavailable network or cloud sources. Existing C02–C05 cover much of it; validate against actual daily use, including clipboard collisions, batch operations and active document reconciliation.
- Consider explicit path navigation/paste or address entry for direct arrival at a known local/network project path without repeated tree expansion. This could close K01/K03 gap; not an accepted requirement or folder-history UI.
- Confirm default external open fallback and user-visible format support, so K02 does not equate to merely a recognized extension.
- Prioritize a thin shell + Explorer vertical slice after the host/platform gates; do not implement every future viewer before delivering the first useful Explorer build. Change the formal milestone dependency only through reviewed Plan update.

## Next bounded experiments (not yet executed)

| ID | Output / gate | State |
|---|---|---|
| M0-A | Audit Keel local-only extraction graph, compare native file operations, clipboard and drag/drop against Windows shell adapters with disposable fixtures. | STATIC STARTED; native UNVERIFIED |
| M0-B | Two small host spikes per ADR-001, one event loop each; native window, tree, mock-independent document panes, real GPU geometry and focus. Compare build/start/RAM and extension seam; choose simpler viable path. | BLOCKED here by missing Rust and target desktop; no host selected |
| M0-C | IFC-Lite processing native worker with a permitted real MEP IFC fixture; mesh/source ID, units, placement, warnings, cancellation; compare reference engine. GLB actual geometry. | STATIC STARTED; native UNVERIFIED |
| M0-D | PDFium rendering and Office pipeline, Calamine, HTML isolation/airspace; real corpus, failure injection, immutable originals. | Linux Office engine smoke PASS; rest UNVERIFIED |
| M0-E | Confirm platform, license and representative hardware; set M0 effort/timebox before expanding research; estimate smallest M1/M2 slice. | OPEN (OD01/OD02/OD06/OD07/OD09) |

No production dependency lock, license grant, platform decision, Rust source or independent native acceptance in this kickoff. Record further test results on this branch and close M0 only when gate evidence and decisions permit.
