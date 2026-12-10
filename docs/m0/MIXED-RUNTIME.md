# Mixed viewer native runtime and shell feedback

GitHub [run 48583985937](https://github.com/thebimhouseinfo-sudo/CAI-Files/actions/runs/48583985937) at 449dbf923d3ae6f95b385163b6c875ec0d7f0b8b: all automated steps passed. C API and Rust PDF worker through teardown passed; 4 workbook rows, 2 GLB primitives, PDF 900x1071, original hashes unchanged. Release EXE 10,004,992 bytes; PDFium DLL 7,586,816 bytes; artifact 7,955,986 bytes. Older pair crash root cause not isolated; 0.9.5/8125 remains candidate, not production approval.

Human reported local portable extracted and working, but UI incorrect. This is human startup/working report only, not detailed visual, GPU or interaction acceptance. Address mismatch against [Product Spec](../PRODUCT-SPEC.md), [Explorer reference](../reference/CAI_Explorer_Concept_v0.6.html) (d44423589ff319acdaa548fc423ea725b71bb89d) and [Native reference](../reference/CAI_Native_Demo_v0.10.2.html) (bc2a8fdbfa50c5461cba27da3b925de3e3bc2b84). Phase one excludes CAD authoring, floor navigation and AI.

Next disposable shell: correct fixed regions, contextual ribbon + permanent View, document tabs and active-document inspector. Fixture-only tree; full OS tree, Favorites and file operations are later milestones. No native acceptance or M0 exit claimed. No install on target Windows. Preserve successful engine path.
