# Native Explorer tree increment (M0)

The native Rust shell now lists immediate files and folders from a user-selected absolute root. Expanding a folder reads its immediate entries, not their contents. Refresh explicitly reloads the root and invalidates cached child listings. The file name filter applies to visible lists; it is not recursive search. Right-click a folder to add it to Favorites. Click a Favorite to focus its tree. No Back/Forward/Up control.

The three bundled fixtures resolve by full path. UTF-8 TXT/MD have a [read-only preview](TEXT-PREVIEW.md) PDF can open a [first-page preview](PDF-PREVIEW-PROCESS.md), and PNG has a [native image preview](PNG-PREVIEW.md). Other files are listed but not previewed. There are no file mutations, no hydration guarantees, no folder picker or drive discovery, and no claim of C02/C03/C04 completion. Prefetch, natural sorting, watch, hidden-file behavior, placeholders, network latency, OS operations and other real-file formats remain open.

Windows CI runs deterministic tests for one-level discovery and invalid relative roots. Manual GUI acceptance for this increment: expand nested folders; refresh after adding an external test file; add/open/remove a Favorite; verify a different file named sample.pdf is not routed to the bundled fixture. Also verify selection/change of tabs is independent of folder navigation.
