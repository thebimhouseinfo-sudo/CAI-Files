# CAI-Files — Product & UX specification
Status: DRAFT supporting [Criteria](CRITERIA.md). This is the canonical detailed UX contract for the [minimum requirements](MINIMUM-REQUIREMENTS.md), not an exhaustive scope ceiling; [Open Decisions](OPEN-DECISIONS.md) tracks unresolved proposals. This is not an approved implementation plan.
## GOAL
CAI is the common native Rust framework and final product. CAI-Files is phase one and the Explorer-specific feature package, useful immediately with integrated read-first document and 3D model viewing. Shared shell and services belong to CAI, not CAI-Files; future DWG creation, IFC authoring and AI packages integrate separately.
## UX contract
- Native dark shell based on [CAI Native GUI v0.10.2](reference/CAI_Native_Demo_v0.10.2.html) and [Explorer concept v0.6](reference/CAI_Explorer_Concept_v0.6.html).
  Activity Bar at far left; Navigation module panel; center document tabs/canvas; right contextual inspector (Properties or Object Tree); compact menu/status and active-file contextual ribbon plus a common View ribbon tab.
  No floor navigation, chat or command line, job monitor or generic CAD ribbon.
- Explorer tree covers ordinary accessible OS roots (not only opened project), local/network/mounted cloud volumes.
  A small Home control returns to a virtual This PC root whose tree lists mounted drives; choosing a drive opens that drive in the tree.
  Expanding a folder does not open a document.
  Pin selected folder temporarily makes it visible root; hide unrelated ancestors and siblings, never modify filesystem or security scope.
  Unpin restores former tree expansion and selection.
  Favorites independent persistent path list, add/remove explicit; choosing favorite opens focused tree without implicitly favoriting any other folder.
- Navigation controls: refresh, collapse all, search, sort menu and Pin/Unpin.
  Both ordinary filesystem browsing and focused browsing use a tree.
  No Back/Forward/Up toolbar controls, separate folder-history stack or Alt+Left/Right/Up shortcuts are required for this phase; parent/child navigation uses the tree directly.
  Sort siblings by natural name, date modified/created, type, size; direction, folders-first, show hidden options; unknown timestamps/sizes handled consistently, no recursive size scan on UI thread.
- Left-click file views it in active canvas, not new tab; if already open select its existing tab.
  Right-click changes selection/menu only.
  View in New Tab explicitly opens another document without losing current tab.
  Open and Open With delegate to OS for files, not internal tree folders.
  Tabs keep independent page/sheet/camera/markup state.
  Closing a tab does not delete the file.
  Replacing an active tab and closing it follow the same review lifecycle gate (C08.3): persist the review separately before releasing the old session, or explicitly offer Save / Discard / Cancel; Cancel retains the existing tab and preview.
  Proposed default autosave to app-owned storage with explicit recovery on save failure (OD08).
- File menu: View in New Tab first, then Open/Open With, Rename, Cut, Copy, Paste into containing directory when valid, Move, Copy Path, Delete, and Properties last.
  Folder menu: New submenu, Pin/Unpin, Add/Remove Favorites, Rename/Cut/Copy/Paste/Move/Copy Path/Delete/Properties; NO Open or View in New Tab.
  Folder row trailing + (hover/selection, keyboard accessible) opens same New submenu targeted to that folder.
- New: Folder, Shortcut, Text (.txt), HTML (.html); Word, Excel, PowerPoint only when OS discovery confirms viable creation method.
  No Markdown/CSV/PDF/DWG/IFC/specialist creation in Explorer New.
  Inline name entry; duplicate names and invalid paths never silently overwrite.
  Shortcut target chosen by user; actual native link/shortcut not arbitrary placeholder.
  Office creation via valid OS-registered template/handler; report unavailable; never generate zero-byte Office files.
  Specialized editor creates its own products through File/New then Save/Save As later.
- Common FS: OS clipboard interop, shared CAI Ctrl+left add / Ctrl+right remove selection; standard Shift range selection in Explorer, native drag/drop, copy/move/rename/delete with collision/error/progress/cancel where supported.
  Trash by default, permanent deletion separate explicit action if ever introduced; no escalation.
  Update open docs and Favorites for known renames/moves; show missing paths instead of inventing recovery.
  Watch changes with debounce, handle removal/disconnect.
  When an open source changes externally, mark the view stale and offer controlled reload; never silently attach review marks to a different source revision.
  Reconcile known renames/moves by identity; do not silently reopen a different file at the same path.
- PDF/Image viewer: zoom anchored at pointer, pan middle-button, fit page/width, rotate view in 90° steps, PDF page selection.
  PDF pages rerender asynchronously at a bounded resolution matched to the zoom level; keep the current raster visible until the higher-resolution page is ready.
  Highlight = shape transparent fill, zero stroke; Rectangle = stroke only, zero fill; Leader = arrow + text; Text = standalone.
  Colors, opacity/line width in Properties.
  Region snapshot copies or exports image at defined resolution, with explicit include-markup option.
  Undo review actions.
  Redo is a proposed companion behavior (OD08), limited to review overlays; neither action edits source bytes.
  Store geometry in unrotated document coordinates with page identity; view transforms never modify source.
- Excel viewer: sheet tabs, virtualized rows/cols, range selection/copy, zoom, find, hide/unhide rows and cols, filter/clear, selected range highlight.
  Use underlying sheet coordinates, not current visible row indexes.
  No editing cells/formulas or recalculation.
  Word/PPT: page/slide navigation, zoom, search/copy where fidelity and adapter allow, snapshot; no document editing. TXT/HTML: read-only, HTML Code and Render tabs. HTML untrusted rendering isolated, no script/network/local file access by default; no browser UI shell.
  Unsupported format gives metadata and external open fallback; never present raw text as fidelity-perfect Office preview.
- Quick 3D view: phase one supports IFC and GLB, in the same document tabs/active canvas, not an external app.
  Contextual 3D ribbon proposed: orbit, pan, zoom, fit, orientation/reset, snapshot.
  Render actual supported geometry with correct transforms and units; expose useful warnings for unsupported geometry or malformed files. IFC quick inspection requires click picking of actual source objects, left-button drag rectangle selection, multi-selection, basic Hide Selected and Show All; Isolate Selected is a proposed convenience.
  Read-only object properties use stable IFC GlobalId/entity identity; full property-set coverage is to be evaluated, not a full BIM editor or coordination engine.
  Open IFC directly from Explorer without link/import into a CAI project; the document session is standalone and read-only.
  Use the identical shared IFC geometry adapter, scene/renderer, camera and visibility contracts intended for later CAI for BIM.
  Do not create a throwaway preview-specific IFC renderer.
  Keep model source immutable; camera/view state per tab.
  Load asynchronously, bound GPU/RAM cache, discard stale load results, use lightweight shaded/wireframe representation as appropriate.
  No specialist New menu item.
- Contextual Ribbon updates on active tab.
  Hide independently; full-screen mode keeps the ribbon available and omits the extra application-title header.
  Entering/exiting full screen restores the prior workspace and camera state.
  Panels resize, collapse and hide in fixed shared shell regions; no free-form panel or document docking in Phase 1 (C01/C14).
  Right inspector is contextual: IFC opens Object Tree by default, not Properties. A Properties button on the panel and the Explorer file context-menu Properties command open file properties on demand; selected-object/markup properties remain explicitly available where meaningful.
  Switching back to Object Tree retains its state; selection alone does not switch panel mode.
  Use OS standard key bindings; avoid stealing clipboard/delete shortcuts from document selections.
## Cloud placeholders and preview (C02.3, OD11)

- Proposed safe default: listing a directory, reading safe metadata and generating preview thumbnails must not deliberately hydrate online-only placeholders.
- Detect placeholder availability through documented OS/provider metadata where feasible; do not read content solely to determine status.
- Single-click on an online-only file shows metadata and an unavailable/online-only state instead of silently reading it; offer explicit Download / Open Preview to authorize hydration.
- Unknown availability is not proof of a local file; show uncertainty and use the same consent path when a read could hydrate a placeholder.
- Report offline/unavailable/cancelled/failed hydration without switching to misleading rendered content.
  Cache only after a deliberate read, respect OS access, and never bypass provider controls.
- Explicit native Open remains an OS association operation; provider may hydrate as part of that action.
  Validate with real placeholder files and measure unintended content reads.

## Common View ribbon — document layout (C14)
- View is a permanent shared ribbon tab, alongside active-file contextual tool tabs.
  In Phase 1 it contains only Single View, Tile Vertical and Tile Horizontal.
  No Cascade, arbitrary pane grid, separate windows or CAD/BIM view creation.
- Single View shows only the currently active document in the central workspace, with all open document tabs still available.
  Tile Vertical displays all open documents side by side in columns (vertical dividers); Tile Horizontal stacks all open documents in rows (horizontal dividers).
  Use existing tab order and initially equal shares.
  With many tabs, keep a usable minimum pane size and allow workspace overflow/scroll as needed; do not silently omit documents.
  Exact sizing is a proposal for native UX validation.
- Each visible pane displays its own document title and viewer, with an active-pane indication.
  Clicking/focusing a pane activates that document; the contextual ribbon, inspector and document commands follow that active pane.
  Keep the common View ribbon accessible regardless of viewer type.
  Switching layout or focus does not close, duplicate, reparse or reload documents unnecessarily.
  Preserve all per-document state (page/sheet, camera, zoom, pan, rotation, selection, visibility, review marks).
  File click replaces the active document as already specified; explicit View in New Tab adds a new tab and pane if tiled; closing a tab removes only that pane. 
- Zero tabs: normal empty workspace; one tab: one full workspace in any layout.
  Preserve sidebar/ribbon visibility settings; entering/exiting full screen restores layout and focus.
  Shared layout manager owns document pane arrangement, independent of file type and Explorer; future CAD/BIM can reuse it.
- Acceptance: open mixed PDF, Excel, IFC documents; tile in both directions, operate each pane, verify only its state changes, switch focus and Single View, verify all tabs and original state retained, open/close while tiled, resize, fullscreen restore, no stale asynchronous rendering or wrong-document command routing.
## Shared 3D navigation — CAI Native Demo v0.10.2 reference
- Flat View Pad (3×3) at upper right, aligned with the v0.10.2 reference: center displays current orientation; Top, Front and Right occupy the reference cardinal slots; four corners provide isometric directions and unused slots remain blank.
  Top-view North Up is a reference control.
  This is the v0.10.2 flat pad, not a photorealistic cube.
  Use a shared camera basis and orthographic projection for both orientation pad and rendering.
- Unmodified left click selects a visible object; unmodified left-button drag draws a rectangular selection region, never pans or orbits.
  Exact window/crossing inclusion policy is a pending UX decision; distinguish click from drag via movement threshold and do not include hidden objects.
  Wheel zoom at pointer; middle-mouse drag pans; Shift+left-button drag orbits around selected objects' center when selected, otherwise a viewport-centered pivot at scene depth.
  Do not auto-fit or change zoom during continuous orbit.
  Use C13 Ctrl+left click to add and Ctrl+right click to remove individual objects; distinguish drag threshold from click.
  Previous demo Shift+click additive shortcut is superseded as the standard mechanism; Shift+left drag remains orbit.
  Explicit Fit resets framing; orientation snap behavior follows demo (snap may fit); full-screen and tab changes preserve independent camera.
- Visibility is a view/session overlay keyed by stable object identity: Hide Selected excludes only those selected from drawing/picking; Show All restores; proposed Isolate Selected temporarily hides others; never delete/rewrite IFC entities.
  Visibility commands exposed through contextual ribbon, selected-object menu and Object Tree.
  Selection synchronizes tree and canvas without auto-opening Properties.
  Separate view-state from shared scene so future linked model and authoring views reuse same component.
  Do not require project creation, link or import for quick inspection. 
- Reference: [CAI Native Demo v0.10.2](reference/CAI_Native_Demo_v0.10.2.html), original final View Pad/camera and navigation gestures sections (approx. lines 1190–1488). [Reference index](reference/README.md) records provenance and precedence; the HTML prototype is interaction evidence only, not native renderer proof.
## Shared selection interaction contract (C13)
- Applies to Explorer files/folders, IFC canvas and Object Tree, GLB selectable objects where available, and future CAD/BIM objects.
  Use common semantic selection intents (e.g. Replace, Add, Remove, Clear) with typed domain IDs; selection sets remain scoped to their own document/view/Explorer context rather than mixing filesystem and model IDs.
- On Windows, Ctrl+left click adds exactly one hit item; Ctrl+right click removes exactly one hit item.
  Proposed on macOS: Command+left/right maps to these same intents; native Control+click remains context menu (OD03).
  Add an already selected item or remove an unselected item = no-op; neither toggles.
  Other selected items remain untouched.
  Modified click on empty space does not clear the set.
  Neither modified click opens a file, changes active tab/canvas, opens a context menu, executes a file operation, nor modifies model data.
  Consume the corresponding context-menu event for modified right click, including menu events generated at button release; not for unmodified right click.
  Track press modifiers and movement threshold before dispatch; a native Windows and macOS feasibility test is required.
  Respect native OS event routing; do not let a single pointer gesture fall through to two actions.
- Unmodified left click retains file preview/replacement or single-object selection; unmodified left drag in technical viewport remains rectangular selection; ordinary Explorer drag retains file drag/drop.
  Proposed disambiguation: Ctrl+press followed by actual Explorer drag beyond threshold is OS-native drag-copy, not a selection-only click.
  Do not dispatch Add at press or after drag; release without drag dispatches the selection intent.
  Ctrl+right drag has no selection-region meaning in Explorer.
  Test actual OS drag-copy/move modifiers and source integrity.
  Shift+left drag in 3D remains Orbit; middle drag remains Pan.
  Plain right click remains context menu.
  Conventional Shift range selection in Explorer is required; Ctrl+drag rectangle add/remove and rectangle crossing rules are not decided.
- Synchronize selection indicators, count and relevant commands.
  Explorer selection and active document are separate state: modified clicks must not disturb preview.
  Object Tree and canvas share the same document-view object selection.
  Test all actions against real native input events, including suppression of context menu and unintended file preview.
## Explorer contiguous selection and keyboard
- Shift+left click selects the contiguous range from the selection anchor to the clicked row; Shift+Up/Down extends or shrinks that range one visible row at a time, with stable anchor and movable focus endpoint.
  Up/Down without Shift moves keyboard focus/single selection; Enter activates focused file/folder as appropriate; Left/Right collapse/expand tree or move focus to its parent/child when appropriate, without a separate folder navigation history.
  Ctrl+A selects visible selectable rows within the focused list/tree scope; Esc clears selection.
  Home/End and Shift+Home/End are optional conventional extensions, not release gates. 
- Range order is the rendered, sorted visible tree order, not filesystem enumeration order.
  Collapsed descendants and filtered-out rows do not enter a range implicitly.
  For a missing anchor, fall back to the currently focused row or clicked row; reset/reconcile anchor on root or material list changes.
  Keep selection-only gestures separate from active canvas: Shift range, Ctrl add/remove and Ctrl+A do not open documents or switch tabs.
  Plain single click keeps existing preview behavior.
- Use normal clipboard and file-management shortcuts within Explorer focus (Ctrl+C/X/V, F2, Delete); never intercept them globally when another viewer/control has focus.
  Existing CAI Ctrl+left adds and Ctrl+right removes one item, not toggle.
  Ordinary right click still opens the context menu.
  If the target is already selected, preserve the multi-selection for applicable commands; if not selected, target it explicitly before acting (proposed, OD13).
  Before a multi-item action, show/resolve the actual selection and prevent redundant recursive operations for selected parent + descendant.
## IFC Object Tree and inspector
- Reuse the existing right dock; do not add a permanent third side panel.
  Default for IFC is Object Tree, with a Properties action and a way to return to Object Tree.
  File context-menu Properties targets the right-clicked file even if it is not the active document; it must not replace the active canvas.
  File metadata (path, type, size, dates and available model metadata) is distinct from read-only selected-object IFC properties.
  Properties activation is explicit.
- Build the catalog from the actual IFC source entity classes/types (e.g. IfcWall, IfcDuctSegment, IfcFlowTerminal), with individual object leaves keyed by stable model/document-scoped identity.
  Optional type or spatial hierarchy may be proposed later using IFC relations; do not infer categories from filenames or impose Revit categories.
  Handle unknown/unclassified entities and large trees. 
- Each category and object has a visibility control; toggling a category affects its members in the active view, never source geometry or IFC bytes.
  Show partial visibility for mixed categories (tri-state proposed), synchronize with Hide Selected, Isolate and Show All, and keep selection synchronized across tree and canvas.
  Hidden objects cannot be picked in canvas; they remain discoverable in tree for restoration.
  View state stays independent across tabs.
  Use shared object catalog/visibility API independent of Explorer and suitable for later BIM views.
- GLB uses the same generic inspector/scene contracts; a GLB node hierarchy may be exposed if useful, but do not invent IFC classification for GLB.
## Framework/package boundary
CAI-Files is the delivery label, not the generic namespace. Keep CAI or neutral identifiers for shell, document/session contracts, activity/command/viewer registries, viewport, rendering, properties, common OS services and storage. Keep cai-files identifiers for Explorer-specific feature package, tree navigation, focus/favorites UX and file-management presentation. Suggested crate names (proposal only): cai-core, cai-shell, cai-platform, cai-viewport, cai-viewers, cai-files, cai-app; later cai-dwg and cai-ifc-authoring. Shared 3D scene and IFC/GLB read adapters may be separate crates as justified. Dependency direction: composition root registers independent packages against shared interfaces; neither shared services nor future editors depend on cai-files. Do not bake file-type switches, Explorer state or package branding into shared UI. No speculative plugin ABI or generalized engine beyond tested extension seams. Estimate cost of current seams and future integration; demonstrate an independent dummy viewer/activity/command module with no shell rewrite.
## Data and boundaries
Source document bytes read-only for viewers. ViewState separate from ReviewData; neither writes original. Favorites and review persistence via app-owned storage; record file identity/version and detect stale review geometry if source changes. File operations are explicitly invoked and separate from viewer. No administrator features, system settings, disk formatting, driver management, cloud credentials or direct provider integrations required. Respect OS permissions. No network by default for viewing local files.
## Native engine failure containment (C09, OD09)

- Treat untrusted PDF, IFC, GLB and Office decoding as fallible work; prefer subprocess workers for risky native engines where feasible, including PDFium, IFC native geometry and document conversion.
- Workers use bounded inputs, timeouts, cancellation, resource limits and narrow typed IPC; give only required source read access and app-owned cache outputs where supported by the platform.
- LibreOffice already uses an external process; use isolated profiles and prevent macros, network and external links by default.
- If an in-process engine is proposed, demonstrate failure containment and document the residual process-crash risk; Rust panic recovery alone does not contain native crashes.
- On worker failure, report the affected viewer error, preserve other documents, view/review state and shell responsiveness, and allow restart or explicit external Open. M0 includes malformed file tests and deliberate worker termination.
- Native HTML child view must pass clipping, z-order/airspace, overlays, focus and tiled layout tests in [ADR-001](adr/0001-native-host.md).

## Native evidence required
Disposable real filesystem fixtures (Unicode, long path, symlink/junction, collisions, readonly, permission errors, large directory, cross-volume move, cloud placeholder, network removal). Actual Windows native application for Windows claims; macOS separate if adopted. Real PDF multi-page/rotated, images, Excel with hidden rows/filter/formulas and large ranges, Word/PPT sample fidelity, HTML script/network denial; real IFC fixtures with units, nested placements, mapped geometry and unsupported entities; GLB fixtures with indexed mesh, transforms, multiple nodes and malformed/oversized content; check camera isolation, native rendering and cancellation; before/after file hashes for viewers. UI screenshots and timings with hardware/build context. HTML demo is UX-only, not production evidence.
## Delivery and further research
See [Plan](PLAN.md) and [Milestones](MILESTONES.md) for workstreams, dependencies and exit gates.
Research missing capabilities needed to satisfy the outcome Criteria and propose necessary additions to the minimum requirements with evidence; do not add unrelated features.

## PDF and image Compare (Windows package 1)

Open a second supported PDF/PNG in a new tab, then select it in the primary document's **Compare** control. The current rendered page of each PDF is used; switches of page are explicit. File names/paths in the selector identify candidates. Compare does not change or export either source.

- Draw both on one canvas at a common zoom with no forced stretch, starting at a common top-left origin. This is visual alignment of rendered content, not measurement calibration across different source resolutions.
- Drag only moves the upper layer; the lower layer remains fixed. Store the offset in unzoomed canvas units. Zoom and Fit change the common scale, not the relative registration.
- Top opacity ranges from 0% (only bottom) to 100% (normal drawing of the top layer on the bottom, honoring native transparent pixels). Swap changes z-order and the draggable layer, not either layer's registration. Reset alignment clears offsets explicitly. When either compared tab closes or is replaced, end the comparison.
- Desktop acceptance: use asymmetric PDF/image fixtures with shared landmarks. Align the top by dragging; confirm a fixed bottom landmark during drag, then zoom in/out and check the overlay still aligns. Test both opacity endpoints, swap without motion, drag the new top, reset alignment, and confirm source hashes remain identical. Mixed PDF/PNG must work. No pixel-difference or automatic registration is implied.
