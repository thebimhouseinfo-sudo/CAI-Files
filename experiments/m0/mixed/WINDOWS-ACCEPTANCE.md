# CAI-Files: Windows desktop acceptance (M0 mixed viewer)

Status: **NOT RUN on interactive Windows**. Internal checklist, not a Phase 1 release or a request for the owner to install an interim build.

## Pin and evidence

- Binary baseline: `1831947bc91149bc10cf77ce8c01e7b2b21818ec`.
- [Windows mixed portable CI](https://github.com/thebimhouseinfo-sudo/CAI-Files/actions/runs/48734271323), job `149810743112`: 17 native tests passed; PDF, XLSX and IFC CLI witnesses passed. The IFC occurrence regression checked distinct source IDs, 4 m separation and independent visibility in CPU state. CI did **not** operate the desktop UI or validate GPU output.
- Internal artifact: `cai-m0-mixed-windows-portable` for that exact run. Record the executable SHA-256, Windows build, GPU/driver and display scale. Extract the whole archive into a disposable location; keep bundled runtime files beside the executable. No installer or file associations are needed for this check.

## Fixture setup

Use a throwaway folder outside any project/sync root. Use two copies of `experiments/m0/ifc/fixtures/shared-ducts.ifc` under different filenames, the two-page portrait/landscape PDF produced by the workflow, a PNG, UTF-8 TXT/MD, and a small XLSX with known first-sheet cell values. Record source hashes with PowerShell `Get-FileHash` before opening. Use a fresh disposable Windows profile for testing persisted preferences. No user project files.

| ID | Interaction | Evidence required |
| --- | --- | --- |
| WIN-UI-01 | Switch Dark to Light and back in View; select rows, hover icons and restart | Both modes remain legible, selection distinguishable, chosen mode restored. Capture both modes at normal and scaled DPI. |
| WIN-UI-02 | Browse to the fixture root in Explorer; right-click a real subfolder and select Add to Favorites; focus it from Favorites, restart, then remove it | Correct absolute path focused; Favorite survives restart, removal leaves source folder intact. |
| WIN-UI-03 | Open first IFC from Explorer. Hide #30 then show all, then hide #31 in Object Tree | Two separated ducts are rendered; only the chosen occurrence disappears each time. Record object IDs and screenshot each distinct state. |
| WIN-UI-04 | Hold right mouse and drag the IFC viewport, Shift-left-drag to orbit, use wheel to zoom. Open second IFC; Fit on second, switch back | Pan translates without orbiting or opening a context menu; orbit and zoom distinct; first tab retains its camera and visibility independently. |
| WIN-UI-05 | Open PNG, PDF, UTF-8 text and XLSX; go forward/back on PDF; return to IFC; try a deliberately malformed PDF | PDF switches portrait/landscape in the same tab; first sheet and text match known values; previous tabs still work; malformed file reports failure without replacing a good preview. |
| WIN-UI-06 | In scratch only: New Folder, copy its path, rename a closed Unicode-named text file into a free name, then attempt a name collision | Folder and clipboard path match; expected rename only; collision preserves both files. Recheck hashes of unchanged originals and renamed content. |

For each row record **PASS / FAIL / NOT RUN**, exact steps, expected/actual behavior, and screenshot or trace. Neither a CLI pass nor a screenshot of the bundled mock substitutes for selecting an actual IFC from Explorer. Single-machine GUI evidence does not establish real-project IFC fidelity or remaining Phase 1 scope (Office, markup, file operations, packaging/licensing).
