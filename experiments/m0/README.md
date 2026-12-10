# Disposable M0 experiments

These packages are research spikes only, not production CAI crates or locked production dependencies. Do not use their names or internal contracts as the framework architecture.

- `probe.py` exercises PDFium via Python, GLB mesh loading via trimesh, name enumeration and generic worker termination/restart. It is an engine/OS oracle, not CAI native acceptance. Tested on Linux with Python 3.13.5, pypdfium2 5.8.0, reportlab 4.4.9, trimesh 4.11.1, numpy 2.3.5 and Pillow 12.3.0. Run in an isolated virtual environment with those packages.
- `eframe/` and `bevy/` are deliberately independent app-loop probes. Both display actual directory names plus visibly labeled dummy document panes to exercise native GUI build and basic layout. Neither displays real engineering documents yet. Build each on the same target using `cargo +stable build --manifest-path experiments/m0/<host>/Cargo.toml`; record actual run and memory separately. Exact top-level candidate versions are pinned for the probe; a resolved Cargo.lock and complete license inventory are still needed before adoption.
- `ifc/` tests real IFC-Lite geometry generation of one authored synthetic IFC4 duct with indexed triangles, source identity and dimensions. Run `cargo +stable test --manifest-path experiments/m0/ifc/Cargo.toml -- --nocapture`. This is not a real MEP corpus, placement/fidelity certification, GPU render, or fault-isolation gate.

The Windows CI workflow compiles both independent host executables and runs the IFC test. Native interactive GUI, actual mixed-format rendering, input, clipboard, cloud, security, memory and target hardware tests remain separate gates. The hosted Windows environment is not the user's machine. No production dependency selection is inferred from CI.
