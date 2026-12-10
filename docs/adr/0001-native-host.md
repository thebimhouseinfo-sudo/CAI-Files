# ADR-001 — Native application host and rendering integration

Status: PROPOSED, not accepted.
Decision owner: Technical Lead + Tester; Human confirms material tradeoffs.
Depends on OD01/OD02; see [Open Decisions](../OPEN-DECISIONS.md).

## Context

CAI needs a native Rust shell, integrated document viewers, tiled mixed-format panes and a shared 3D viewport.
Choosing the host event loop is an early architectural decision; do not combine two competing main loops.

## Options

A. eframe/egui host + a reusable 3D renderer integrated with the host GPU context.
B. Bevy host + bevy_egui, with a lean feature set and render-to-texture for independent 3D views.
C. Alternative host/renderer only if A/B fail the required gates; three-d or another maintained library may be evaluated.

Prefer the simpler/lighter viable host. Neither eframe nor Bevy is locked today.
Bevy's build time, binary size, startup, idle memory and dependency compatibility are risks; measure them, do not assume.

## Required evidence before acceptance

- Native mixed PDF, Excel and actual IFC/GLB panes; tile both ways, resize, active focus/command routing and per-view state.
- Compatible event loop, GPU backend, versions, picking, camera, text and 100/150% DPI; no duplicate host loop.
- Native window/menu, clipboard, drag/drop and Ctrl+right-release context suppression.
- Child HTML WebView clipping, z-order/airspace, popup menus over native children, focus, resize, fullscreen and tile. If not viable, use a safe static-render fallback or defer embedded HTML Render pending Human scope decision; no app-shell WebView.
- Native engine failure containment, cancellation and restart; compare startup/build/binary size/idle RAM/VRAM and representative 3D latency.
- Independent module registration without modifying shared shell APIs; dependency license and packaging audit.

Record exact versions, source revisions, native machine, commands, evidence, comparative results and accepted/rejected options here before selecting production host.
