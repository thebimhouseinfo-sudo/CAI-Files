# M0 viewport checks: raster zoom and 3D pan

PDF/PNG share Fit, Zoom + and Zoom − when active, with scrollbars larger than the viewport. Zoom is scoped to the open document; switching tabs preserves it, closing/replacing a tab clears it. Current PDF first-page and PNG limits still apply.

The existing 3D right drag still translates the orbit target in the camera plane without changing orientation or distance. A deterministic math test now checks signs, a rotated view and the reverse-drag identity. This is not a mouse event or GPU test. Try on a Windows desktop: hold right mouse and drag a visible node by a known direction; verify that its image follows the drag and its size remains constant, then Shift-left orbit and wheel zoom separately.
