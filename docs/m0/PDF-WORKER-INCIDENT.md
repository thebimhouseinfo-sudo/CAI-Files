# M0 PDF worker incident

Run [48578535726](https://github.com/thebimhouseinfo-sudo/CAI-Files/actions/runs/48578535726): fixture generation, optimized Rust compile (9m26s) and PDFium packaging passed. Combined self-test failed with PDF worker exit -1073741819 (0xC0000005), no stderr. Workbook and GLB preconditions reached before PDF launch; no GPU or full test pass. Exact fault location unknown.

Action: isolate the same PDF worker source in a small executable and execute against the same packaged DLL and authored PDF before the full release compile. Add stage diagnostics through teardown. Change only the PDF load path to an owned byte buffer to bypass custom file callbacks; hypothesis, not proven root cause. Preserve original fixture hash and original combined self-test. Upload diagnostic log even when the isolated gate fails. No fallback/mock pass and no library installation on user Windows.

Status: OPEN pending runner results.
