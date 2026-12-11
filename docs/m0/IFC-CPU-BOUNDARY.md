# M0 IFC CPU geometry boundary

The existing IFC-Lite spike now exports a narrow reusable CPU extractor. It keeps EXPRESS ids, optional IFC GlobalId, triangle indices and positions, and groups all mesh parts by the originating IFC entity rather than assuming one mesh per occurrence. It rejects empty input, zero usable meshes, invalid mesh envelopes and oversized projected geometry. Input/output size checks are not an isolation or CPU bound on the underlying parser.

CI exercises the same public extractor on the authored duct IFC with actual triangle bounds, valid connectivity and matching source identity; this is deliberately not proof of arbitrary IFC coverage or GUI integration. First GUI acceptance should use two independent occurrences sharing one representation, verify pick/hide per occurrence and per tab, and compare source IFC bytes before/after inspection. Unit/placement accuracy for real projects, parser failure containment, native viewer integration and final host/license decisions remain open.

The mixed executable also links this **experimental** IFC crate and can convert a selected path into native CPU `three_d_asset::Model` using the same mesh type as GLB. The bridge retains occurrence-to-primitive mapping and GlobalId separately from geometry. The CI CLI proof checks the authored duct through the mixed executable and hashes the input. The CLI witness does not exercise Windows GPU rendering or real project coverage.

## Explorer integration spike

A regular IFC selected in Explorer now enters the same background load route as PDF and XLSX. CPU data goes to the UI thread for GPU upload; success creates the tab or replaces it according to the same commands. The current tab remains on parse or upload failure. Each open IFC owns its camera and visibility; the Object Tree toggles all rendered parts under the IFC EXPRESS id and shows GlobalId on hover when present. The selected file remains read-only. This is basic visibility by entity, not viewport picking, per-class filtering, federated model coordination, or editing.

Next native checks: open two files with overlapping EXPRESS ids, hide an occurrence in one, pan/fit then switch; confirm separate view states. Compare placement, units and visibility against an independent viewer before claiming support for actual project IFC. Windows CI still proves build and CPU witness, not live GUI/GPU input. Do not ship this as completed M5.

An authored two-occurrence fixture now shares one IFC product definition shape between differently placed duct instances. The Windows mixed suite loads it through the bridge, verifies distinct EXPRESS and GlobalId ownership, hides one occurrence in a view-local visibility model and checks the sibling/view/source remain unchanged. This checks rendering input state, not GPU or click delivery.
