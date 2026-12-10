# CAI-Files — Rust domain knowledge / candidate role skills
Status: DRAFT portable domain guidance; not verified capabilities or active GSA add-ins.
Load only the task-relevant section. [Criteria](CRITERIA.md) defines outcome gates K01–K06, [Minimum Requirements](MINIMUM-REQUIREMENTS.md) defines C01–C14 acceptance floor, and [Product Spec](PRODUCT-SPEC.md) is the canonical behavior contract; this file describes implementation and test techniques, not a second specification.
Resolve [Open Decisions](OPEN-DECISIONS.md) and [ADR-001](adr/0001-native-host.md) before adopting dependencies.
## Coder skill candidates
### rust-native-shell
Scope: Rust desktop GUI / event loop / layout / state.
Read approved Criteria, UX spec and framework decision.
Define independent ActivityModule, Viewer, contextual command registry, document/session state.
Implement shared layout against C14 and the Product Spec View ribbon section.
Separate document session identity from pane geometry and active pane; no duplicate viewer sessions or unnecessary reparse/reload on relayout.
Route contextual commands, inspector and input only to focused document.
Preserve per-document view/review state, handle zero/one/many tabs and viewport resize with bounded render scheduling.
Implement typed selection intents and native input routing against C13 and the Product Spec selection contract.
Reuse for Explorer, IFC and future CAD/BIM; separate file selection from active document.
Keep unmodified click/drag and navigation gestures context-specific.
Explorer is tree-first: direct expand/collapse and parent/child focus; do not build redundant folder-history Back/Forward/Up commands or Alt navigation shortcuts.
Implement the C13 Explorer range/focus rules from Product Spec.
Separate anchor, keyboard focus, selected set and active document; handle collapsed/filtered rows and list changes without stale range.
Generic APIs/crates use CAI or neutral identity; cai-files is Explorer-specific.
Test registration of independent viewer/activity packages without reverse dependency on Explorer, duplicated shell or shared API rename. UI events produce typed intents, async workers return generation-tagged events; discard stale render responses.
Keep IO off UI thread, virtualize tree/sheets, bound textures/cache; explicit cancellation; no global mutable camera.
Test tab replacement vs new tab, navigation toggles, F11 restore, keyboard focus, DPI/scale.
Do not use HTML for application shell.
Evaluate eframe/egui with a reusable GPU renderer against Bevy/bevy_egui as sole host (ADR-001).
Measure native menu, clipboard, drag/drop, accessibility, DPI, mixed tiles, build time, binary size, startup, RAM/VRAM, native Windows and later macOS.
Other hosts only if justified.
Do not lock framework from README alone.
### rust-filesystem-and-os
Scope: std::fs, path/OsStr, watcher, native shell adapter.
Check online-only placeholder status without content reads; implement hydration and offline fallback against C02.3/OD11, and OS-native drag modifier arbitration per C13.
Model path identity, avoid lossy UTF-8 for actual paths; treat junction/symlink traversal carefully, no recursive cycles; metadata errors are partial rather than zero values.
Enumerate accessible roots asynchronously, natural sort siblings and debounced change events. OS adapter should implement native associations/Open With, clipboard, drag/drop and Recycle Bin/Trash; on Windows evaluate windows crate + IFileOperation, ShellExecuteEx, shell data objects; native macOS adapter later.
Stage operation, preflight path conflict/self-descendant, explicit replace policy, cross-volume copy+verify before delete, progress/cancel, report partial completion.
Never bypass permissions or silently permanently delete.
### rust-new-file-capabilities
Scope: folder, shortcut, TXT/HTML and viable Office New providers only.
Read Windows ShellNew registration/ProgID and supported creation method; use safe native creation or verified templates, not arbitrary registry command execution.
Validate extension/name and collision; native shortcut must have valid target.
Never advertise unsupported capability; never zero-byte Office or create specialty products.
Test on system with/without registered Office templates; avoid writing registry.
### rust-document-viewer
Scope: render read-only PDF/image, page loading, typed viewer state.
Evaluate pdfium-render with matching PDFium runtime, image/resvg for raster/SVG; pin versions and verify packaging/license.
Prefer isolated decoder subprocess with bounded typed IPC and restart; follow C09/OD09.
Worker-owned renderer respecting its thread guarantees; cancellation and generation tokens; render visible region/tiles at suitable scale, bound cache.
Define invertible document-to-view transform including rotation, DPI and zoom anchor.
Store page/normalized geometry; transparent fill vs stroke-only markup; leader/text; snapshot export/clipboard and include-markup toggle.
Hash source before/after.
Reject oversized/malformed inputs safely; no write back to source.
### rust-office-html-viewers
Scope: read-first Office/TXT/HTML.
Evaluate calamine or alternative for workbook values/sheets; preserve cell coordinates across filter/hide/sort; distinguish cached formula values from recalculated; virtualize ranges and copy TSV. DOCX/PPTX fidelity must be probed using real samples and candidate local rendering adapters (native Office/PDF conversion or other legally distributable renderer); declare limitations, never fake fidelity. HTML Code/Render: sandbox or isolated child viewer, explicitly probe native child window airspace/overlay z-order, clipping and tiled focus per ADR-001; deny host bindings/network/local resources/script by default; text escape, resource bounds; external Open explicit.
Keep input read-only.
### rust-3d-quick-viewer
Scope: native read-only IFC and GLB adapters and reusable CAI scene/viewport.
Evaluate gltf crate for GLB, native rendering candidates (wgpu or GUI-compatible native GPU integration), and real IFC parser plus geometry/tessellation solution; parser alone does not prove renderable IFC geometry.
Probe supported IFC schemas/entities, nested placements, mapped items, units, large-coordinate precision and tessellation; do not claim universal support.
Evaluate IFC-Lite native crates first, IfcOpenShell fallback if justified; test separate worker process for native geometry, fault injection and IPC overhead per C09/OD09.
Normalize scene transforms without modifying original; preserve source entity IDs when feasible. GLB: validate buffers/accessors, node transforms, indices, materials/textures and resource limits.
Deny arbitrary external resources by default.
Fit/orbit/pan/zoom/snapshot, worker cancellation, bounded memory/texture upload, per-tab camera.
Implement shared CAI scene/render/IFC geometry, stable entity picking and visibility masks for quick viewer and future CAI for BIM; standalone read-only open without project Link/Import.
Hide Selected/Show All and proposed Isolate Selected operate on view-state only.
Match CAI Native Demo v0.10.2 flat dynamic 3×3 View Pad and camera gestures: cursor-anchored wheel zoom, middle-button pan, Shift+left drag orbit about selection or viewport pivot, no continuous-orbit auto-fit/zoom reset; orthographic faces/isometric targets and Top North Up where applicable.
Selection uses source identity and the canonical C12/C13 gesture contract.
Build IFC catalog from actual entity class/type and stable model-scoped IDs; object and category visibility controls share the same view visibility state, not source writes.
Sync tree and viewport selection and visibility; hidden objects remain in tree but are not canvas-pickable.
Right inspector defaults to Object Tree for IFC; Properties on explicit panel action or Explorer file context menu, never auto-switched on selection.
Distinguish file metadata target from selected entity; context-menu Properties must not replace canvas.
Keep shared inspector/scene contracts independent of Explorer.
Separate geometry adapters from Explorer and future authoring.
Review upstream license and native packaging, especially IFC geometry dependencies; don't adopt copyleft without approval.
### rust-release-security
Scope: reproducible cargo workspace, pinned toolchain/lockfile, license inventory/SBOM, native runtime dependencies, crash diagnostics, CI per target.
Prefer verified upstream APIs; smallest dependency surface; no AGPL/GPL dependency incorporation without license decision.
Use cargo fmt/check/clippy/test commands from actual repo; native smoke test package on clean target machine, no secrets or system settings modifications.
## Tester skill candidates
### rust-native-test-lab
Independent real application verification.
Bind exact revision/build hash/OS/architecture/toolchain; classify native versus mock/static.
Run real UI with keyboard/mouse and screen evidence, confirm focus/layout/ribbon/tab/active file states and full-screen restoration; verify all open mixed-format tabs visible in both tile layouts, active pane routing, single-view return preserving all sessions and per-document state, tab addition/removal while tiled, zero/one/many cases, independent camera/selection/markup, resize and no cascade option; verify active-tab replacement/close with dirty review, save failure and Cancel, and actual native child WebView airspace and focus; exercise 100%/150% DPI, narrow/wide windows, no stale preview after rapid switching.
Record timings and memory against declared hardware baseline.
Missing executable/host = ENVIRONMENT_FAILURE or UNVERIFIED; never PASS from HTML demo.
### rust-filesystem-fixtures
Use isolated temp folder and sentinel outside intended target.
Test create valid format, folder plus destination, context menu differences, source and destination paths, rename/move open-tab reconciliation, copy/cut/paste cross-app, deletion to Trash and cancel, duplicate names, permissions, symlink/junction cycles, Unicode, cross-volume moves, disconnected mount, watcher event bursts, multi-select.
Native Ctrl+left add, Ctrl+right remove, repeated clicks idempotent, empty hit no-op, other selection retained, no unintended active canvas change or context menu; ordinary right click still opens menu.
Test native Windows right-button release and menu suppression, proposed macOS Command mapping when target exists, Ctrl-drag-copy without selection fallthrough, cloud placeholder non-hydration and deliberate download/error.
Verify Shift+click both directions, Shift+Up/Down extend/shrink across visible sorted rows, stable anchor, collapsed/filtered exclusions, Ctrl+A/Esc focus scope, tree expand/collapse and parent/child focus, no preview switch on range selection, and no shortcut interception outside Explorer.
Verify hashes, counts, original retention on copy and failure, no outside modifications.
Confirm ShellNew detection on registered/unregistered environment and no execution of unexpected registry command.
Report exact failure case, not merely screenshot.
### rust-viewer-evidence
Real PDF/image fixtures including multi-page, portrait/landscape, rotated/scanned, malformed.
Probe zoom anchor, pan, rotate, transform round-trip and markup page coordinates; highlight alpha and no stroke, rectangle no fill, leader arrow and text, snapshot bounds/markups.
Compare source hashes.
Excel range selection/TSV, hide/filter and unhide, formula cached values, large workbook responsiveness; Word/PPT sample fidelity; HTML blocked network/script/file/bridge; viewer fallback for unsupported/locked/corrupt.
Inject malformed native decoder inputs and terminate worker; verify shell and unrelated views survive, preserve review data and report failure (C09).
No PASS on fake fixture alone.
### rust-3d-viewer-evidence
Use real IFC and GLB fixtures and reference views/known dimensions; verify nested placements, units/scale, model orientation, mesh geometry, fit/orbit/pan/zoom, snapshot and independent camera across tabs.
Verify standalone IFC open without Link/Import, stable object picking and source identity, default click and rectangle-drag selection with no unintended orbit/pan, shared Ctrl+left add/Ctrl+right remove on canvas and tree, repeated add/remove no-op, other IDs retained, no context menu on Ctrl+right and no unintended preview change, source-derived IFC catalog membership and category/object hide/show, mixed visibility synchronization, hidden objects not picked but retained in tree, independent per-view visibility, Object Tree default right dock, Properties on explicit panel or file context action without canvas change, read-only properties, actual geometry and unchanged source bytes.
Compare flat 3×3 dynamic View Pad and gesture behavior against CAI Native Demo v0.10.2: face/corner orientation mapping, Shift+left orbit pivot and constant framing/zoom, middle pan, anchored wheel, North Up.
Verify no separate IFC preview pipeline and shared scene/render contracts reusable for BIM.
Test worker termination, recovery and bounded IPC; test large models, unsupported IFC representations/schema, malformed GLB, external resource denial, load cancellation, GPU failures, before/after source hashes.
Record exact native build and hardware; mock mesh or parser-only success never counts as native IFC render PASS.
Test independent module registration and dependency direction; no cai-files naming leaks in shared API.
## Other positions
Planner: generic job-planning + critical-challenge; derive measurable Criteria-linked gates and ADRs, research missing necessary requirements, and maintain Plan/Milestones coverage.
Designer: [HTML references](reference/README.md), define real keyboard/selection/layout states and screen oracle.
Reviewer/CR: generic planning-review/review-evidence/critic-review, inspect exact scope/revision, especially file-destructive operations, native claims, license and source immutability.
Orchestrator: generic delegation and evidence boundaries, no source edits.
Advisor: technical tradeoffs at Human Criteria gate only.
## Sources for later task-time verification (not locked dependencies)
- Rust Book: https://doc.rust-lang.org/book/
- egui: https://github.com/emilk/egui ; GPUI: https://www.gpui.rs/ ; Slint: https://github.com/slint-ui/slint ; iced: https://github.com/iced-rs/iced
- Windows ShellNew: https://learn.microsoft.com/en-us/windows/win32/shell/context
- IFileOperation NewItem: https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileoperation-newitem
- PDFium Rust wrapper: https://docs.rs/pdfium-render/latest/pdfium_render/
- Workbook parser candidate: https://docs.rs/calamine/
- Watcher candidate: https://docs.rs/notify/
No native capability was verified on CAI-Files; the repository currently contains documentation and HTML interaction references only. Final skill selection, AGENTS.md references and functional evidence must follow the approved Plan/next Task.
