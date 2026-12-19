# CAI-Files M0: selected XLSX preview

Explorer opens a selected regular XLSX using the bundled Rust parser on a background thread. It shows the first sheet, with a visible notice if the projected cells exceed the top-left 200 rows by 40 columns or 512 characters per cell. This limit protects the display; it is not an Excel fidelity target. Compressed input and declared archive size are capped. The preflight is not an isolation guarantee for malformed content. There is no editing, formula recalculation, macro execution or Office installation requirement.

Windows CI creates an independent XLSX outside the bundle, asserts the exact sheet name and cell value at the supplied path, checks the clipping indicator, and compares source hashes. It does not prove GUI behavior. Other sheets/formats, workbook styles, large-file performance, process isolation and malicious-input hardening remain open.
