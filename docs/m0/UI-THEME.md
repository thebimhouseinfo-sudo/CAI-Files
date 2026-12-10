# M0 UI correction — Light / Dark

This is a reviewable milestone in the mixed viewer, not production M1 or Phase 1 acceptance.

- Evidence from baseline `de4ce35`: shell always paints custom dark surfaces, while startup only calls `set_visuals` on the currently active egui slot. egui has separate light/dark styles and follows the system unless a theme is explicit. This can make custom surfaces and native widgets disagree; even within the dark slot, baseline did not set widget colors. The exact Windows theme transition on the user's machine was not recorded.
- Centralize reference tokens, install both egui slots, choose app theme explicitly, and persist with eframe app-owned storage. Default to Dark; theme changes do not rebuild viewer state. Use vector strokes for shell icons, compact spacing, clear active tab and matching document/3D backgrounds. No changes to engine readers, geometry, inputs or workflow dependencies beyond eframe's existing persistence feature.
- CI checks palette contrast for normal/secondary enabled text, palette slot selection with opposite OS theme, and saved value handling; the existing bundle check still validates PDF, XLSX and GLB and protects fixture bytes. Any failure is reported, not bypassed.

## Windows validation (pending)
Download CI artifact. Compare with Explorer HTML at 1200×750 and check 100% and 150% DPI. Inspect tree, ribbon, toolbar, document tabs, inspector, status, popup, input focus, scrollbars and enabled/disabled controls in both themes. Open all fixture types, zoom/orbit and select a file: switch themes without losing the tab, zoom, orientation or selection; close and restart to confirm the chosen theme is restored. Compare the dark reference and native screenshots side by side; CI does not establish native visual acceptance.

## Additional smoke cases
- Middle-click is not required for this build: hold the right mouse button and drag in the GLB canvas; orbit angle and scale should remain unchanged. Fit resets the camera target. This is the M0 GLB viewer, not proof of IFC picking or final multi-view camera behavior.
- Enter an actual absolute folder path, right-click any shown subfolder or the current folder, then Add to Favorites. Open and remove it from Favorites and restart to verify persistence. Folder navigation is read-only; the PDF/XLSX/GLB preview paths are still the bundled fixtures. No filesystem operation is performed by adding or removing a favorite.
