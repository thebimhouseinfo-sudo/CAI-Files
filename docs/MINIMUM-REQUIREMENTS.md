# CAI — Phase 1 minimum requirements

Status: DRAFT minimum acceptance baseline, subordinate to [Criteria](CRITERIA.md).
The C01–C14 identifiers are retained as requirement IDs for traceability, not as the complete product Criteria.
Research may identify additional requirements necessary to satisfy the Criteria; propose them with evidence and scope impact.
GSA project ID: 01a25e2a-c6f0-7a7f-8247-1d0dca8940be (optional orchestration record, not a product dependency).

## Goal / why

CAI is the final product and common native Rust engineering framework.
CAI-Files is its first practical delivery package: daily file management and integrated read-only engineering document/model viewing.
Reuse shared components for future DWG creation, IFC editing and AI modules without implementing those features now.
Prioritize existing libraries, engines and reusable source modules over new generic implementations.
The product is a single-user local desktop application supporting accessible local disks, network and mounted cloud drives.

Use class and distribution license are unresolved; see [OD01](OPEN-DECISIONS.md#od01--use-class-and-license).
Detailed UX is canonical in [Product Spec](PRODUCT-SPEC.md); this document lists the minimum functional and nonfunctional requirements, not a ceiling on necessary work.
Open decisions are centralized in [Open Decisions](OPEN-DECISIONS.md).

## Minimum requirements

### C01 — Native shell
- C01.1 Native Rust desktop shell; no HTML/Electron application frontend.
- C01.2 Extensible Activity Bar/module registry, navigation left, contextual inspector right, document tabs and one active document.
- C01.3 Panels resize, collapse and hide; ribbon independently hideable; fullscreen reading restores prior state.
- C01.4 View layout follows C14; fixed shared shell regions are sufficient in Phase 1, without free-form docking.

### C02 — Tree-first filesystem
- C02.1 Browse OS-accessible local, network and mounted roots through an expandable tree; no separate Back/Forward/Up history or shortcuts.
- C02.2 Refresh/watch, search, hidden-file visibility and sibling natural sorting by name, created/modified date, type and size, ascending/descending, folders-first.
- C02.3 Cloud placeholders follow the explicit hydration/preview policy in Product Spec; metadata listing must avoid unintended download where OS capabilities permit.

### C03 — Focus and Favorites
- C03.1 Pin focuses the selected root without permission changes; Unpin restores prior tree/selection state.
- C03.2 Favorites are persistent and explicitly added/removed; choosing one focuses its tree. Pin never implicitly adds a Favorite.

### C04 — File interaction and operations
- C04.1 Ordinary file click replaces the active document view or activates an already-open tab; explicit View in New Tab adds a tab.
- C04.2 Selection-only gestures and ordinary right-click do not change the canvas; review data cannot be silently lost on replacement or close (C08).
- C04.3 Open/Open With delegate to OS associations where available. Folder context omits Open and View in New Tab.
- C04.4 Rename, copy, cut, paste, move, delete, copy path, properties, multi-select (C13), OS clipboard and drag/drop.
- C04.5 Trash/Recycle Bin by default; show collisions/errors and never silently overwrite or permanently delete. Ordinary filesystem permission boundaries apply.

### C05 — New
- C05.1 Folder-row + and folder context New share destination and actions.
- C05.2 Only Folder, Shortcut, TXT, HTML, and viable OS-registered Word/Excel/PowerPoint creation capabilities.
- C05.3 Valid actual formats only; no fabricated Office files or specialist DWG/IFC/PDF creation.

### C06 — PDF and image
- C06.1 Contextual ribbon: cursor-anchored zoom, pan, rotate view, fit, PDF page selection.
- C06.2 Highlight transparent fill/no border; rectangle border/no fill; leader arrow/text and standalone text.
- C06.3 Undo review action, region snapshot to clipboard/export; review geometry in document coordinates, not changes to source.
- C06.4 Redo scope is an explicit open decision (OD08).

### C07 — Office, TXT, HTML
- C07.1 Excel: sheets, cell/range selection and copy, zoom, hide/unhide rows and columns, filter/clear, search, highlight; no cell edits or recalculation.
- C07.2 Word/PowerPoint: page/slide navigation, zoom, search/copy where renderer supports, snapshot; fidelity and supported extensions are evaluated at M0 (OD04).
- C07.3 TXT/HTML read-only; HTML Code and Render with isolated rendering; no arbitrary scripts/network/local access by default.

### C08 — Source safety and document lifecycle
- C08.1 Viewers and review overlays never change original bytes; explicit file-management actions are separate.
- C08.2 Document, view, pane and review identities remain distinct; preserve page/sheet/camera/selection/visibility and review data across switching/layout.
- C08.3 Replacement or close must preserve unsaved review state or require an explicit save/discard/cancel decision; no silent loss.
- C08.4 Unsupported/locked/corrupt sources show useful failure and explicit Open externally. Track known rename/move/source changes without applying stale review geometry to a different version.

### C09 — Responsiveness and fault containment
- C09.1 Avoid blocking UI for enumeration, decoding or rendering; cancel obsolete jobs and bound caches.
- C09.2 Recover from routine I/O failure; malformed/oversized documents and native engine failure must not silently lose review or bring down the entire UI where isolation is feasible.
- C09.3 M0 must test risky native decoder/geometry/conversion process isolation or justify alternative with fault-injection evidence.
- C09.4 Provisional measurable performance budgets and target fixtures are in OD06; final values require native baseline and review.

### C10 — Evidence
- C10.1 Real disposable files and native Windows runtime for Windows claims; macOS separately verified if included.
- C10.2 Label mock/static/native evidence accurately; HTML references are UX fixtures, not production evidence.
- C10.3 Record actual hardware/build/runtime, supported formats, limitations, resource measurements and source hash checks.

### C11 — Framework identity and extensibility
- C11.1 Shared shell, document/view/session, layout, command/ribbon, rendering/viewport, selection, properties and platform services use CAI or neutral names.
- C11.2 Reserve cai-files names for Explorer-specific UX. No shared service or future editor depends on Explorer.
- C11.3 Register an independent viewer/activity/commands/inspector module without shell rewrite; budget future integration seams, not speculative CAD/BIM editor implementations.
- C11.4 Reuse existing libraries, eligible upstream modules and thin adapters first; document and test any custom-engine exception.

### C12 — Shared lightweight native 3D quick view
- C12.1 IFC and GLB actual supported geometry, correct units/placements/scale; standalone view without Link or Import; no authoring or coordination.
- C12.2 Reuse the IFC geometry adapter, scene, renderer, camera, picking and visibility interfaces planned for CAI for BIM.
- C12.3 Flat dynamic 3×3 View Pad, orthographic/isometric directions, Top North Up where applicable, orbit/pan/zoom/fit/snapshot per reference and Product Spec.
- C12.4 Ordinary left click and drag select; navigation and modified-selection gestures per C13 and Product Spec.
- C12.5 IFC Object Tree by default in right inspector, actual source entity classes/types and stable object identity, object/category hide/show and Show All, synchronized with viewport.
- C12.6 File Properties explicitly via right-panel action or file context menu; selected object properties available on demand; selection does not auto-switch panel.
- C12.7 Camera, selection and visibility per view; source remains immutable. Async bounded loading, explicit unsupported representation/failure reporting.
- C12.8 Additional formats, geometry/schema coverage, property depth and Isolate details remain in OD04/OD05.

### C13 — Shared selection interaction
- C13.1 On Windows, Ctrl+left click adds one item; Ctrl+right click removes one item. Idempotent, no toggle. macOS mapping proposed in OD03.
- C13.2 Apply to Explorer, IFC/GLB selectable objects, Object Tree and future CAD/BIM; common intents with domain-scoped selection and distinct active document.
- C13.3 Modified selection does not open/replace documents, invoke context menu or modify source; ordinary right click keeps context menu.
- C13.4 Explorer Shift+click and Shift+Up/Down select contiguous visible sorted rows from a stable anchor; Ctrl+A/Esc are focus-scoped.
- C13.5 Plain click/drag and navigation remain context-specific; 3D Shift+left drag orbits. Gesture disambiguation and native drag-copy behavior in Product Spec.

### C14 — Shared View ribbon and layout
- C14.1 Permanent View tab with exactly Single View, Tile Vertical (columns), Tile Horizontal (rows).
- C14.2 All open tabs in order; no Cascade or arbitrary document docking/grid editor.
- C14.3 Exactly one active pane for contextual commands, inspector and keyboard routing; changing layout preserves every session and view state.
- C14.4 Single View shows active view while retaining other tabs; handle resize, zero/one/many tabs; avoid blocking UI.
- C14.5 Shared layout manager reusable for future CAD/BIM views.

## Environment and boundaries

Windows x64 first, macOS portability secondary are proposed (OD02).
No administrator escalation, OS settings/disk management/drivers, system-shell replacement.
No CAD/BIM authoring, floor navigation, AI/chat, job monitor or specialist New in Phase 1.
HTML document rendering is the only isolated WebView exception to native shell.

## Approval

Human decision: PENDING.
Technical Advisor consultation for first Criteria approval: PENDING.
No implicit approval, implementation authorization or verified native capability.
