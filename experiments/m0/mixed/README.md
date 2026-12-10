# M0 mixed native viewer — candidate, not product

Windows CI builds a portable private research bundle using eframe/Glow and three-d (both use glow 0.17), three-d-asset, Calamine and PDFium.
The bundle contains the executable, PDFium DLL, its archive notices, synthetic PDF/XLSX/GLB fixtures, and the resolved lockfile.
No Rust, Python, LibreOffice or crate installation on the user's Windows PC. Extract the bundle together. Do not redistribute pending OD01/OD12.

The PDF worker is the same executable in a separate process, limited to the bundled fixture; this is not a production IPC/security/timeout implementation. The GUI uses actual PDF pixels, workbook cells and GPU meshes. Single/vertical/horizontal layouts, active pane, zoom/orbit and visibility controls are experimental.
No arbitrary file import, advanced picking, correct CAD selection semantics, live IFC rendering, production fault containment or native interactive pass is claimed.
CI --self-test checks the file-engine path, not an actual GPU window. Windows desktop interaction and rendering must be observed separately.
The OpenGL route is a new candidate, not directly comparable to the earlier eframe wgpu placeholder benchmark.

PDF candidate under test is pdfium-render 0.9.5 with Chromium 8125 DLL, after two runtime crashes with 0.9.7/8179. Native C API control and shared Rust worker must pass before full build; production compatibility and security review remain open.

## Reference-aligned UI iteration

Human runtime feedback: portable executable works, UI does not match agreed concept. The new disposable shell follows Explorer v0.6 dark palette and fixed activity/navigation/workspace/inspector regions, compact menu, contextual ribbon with separate View tab, tab strip and status. Uses real bundled files only; file click replaces active sample tab, context View in New Tab adds it, close removes tab. Actual PDF/Excel/GLB engine paths unchanged. Favorites shows an explicit unavailable state. Not an OS Explorer, production framework, complete file actions, IFC inspection, complete camera/selection gestures or exact visual reproduction. No empty fake file operation controls. Native visual review required. M0 remains open.
