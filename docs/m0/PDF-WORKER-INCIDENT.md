# M0 PDF worker incident

Run [48578535726](https://github.com/thebimhouseinfo-sudo/CAI-Files/actions/runs/48578535726): fixture generation, optimized Rust compile (9m26s) and PDFium packaging passed. Combined self-test failed with PDF worker exit -1073741819 (0xC0000005), no stderr. Workbook and GLB preconditions reached before PDF launch; no GPU or full test pass. Exact fault location unknown.

Action: isolate the same PDF worker source in a small executable and execute against the same packaged DLL and authored PDF before the full release compile. Add stage diagnostics through teardown. Change only the PDF load path to an owned byte buffer to bypass custom file callbacks; hypothesis, not proven root cause. Preserve original fixture hash and original combined self-test. Upload diagnostic log even when the isolated gate fails. No fallback/mock pass and no library installation on user Windows.

Status: OPEN pending runner results.

Run [48581327354](https://github.com/thebimhouseinfo-sudo/CAI-Files/actions/runs/48581327354): owned-byte path successfully binds DLL, initializes and opens the 1663-byte PDF; still crashes during high-level doc.pages().get(0), before rasterization. Isolated compile took 48.62s; full release compile correctly skipped. Exact internal native call unknown. File-callback hypothesis did not resolve the fault.
Next bounded candidate: matched pdfium-render 0.9.5 / PDFium chromium 8125 (documented matching release: https://docs.rs/crate/pdfium-render/0.9.5). Add an independent ctypes C-API rendering control using the bundled DLL/fixture, then the unchanged shared Rust worker and full self-test. This changes the wrapper/DLL pair together, so even PASS would not isolate which component was at fault. Not a production downgrade or security approval. Keep both failed runs as evidence. No user-PC installation.
