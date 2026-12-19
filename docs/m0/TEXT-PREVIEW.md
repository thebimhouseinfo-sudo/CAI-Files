# CAI-Files M0: first non-fixture preview

TXT and Markdown open by the selected Explorer path as read-only UTF-8 source text. No editing, rendering Markdown HTML or file writes. Click follows replace/activate semantics; View in New Tab retains the prior tab. A failed read leaves the active document unchanged. Open tabs retain their loaded snapshot until closed and reopened. Properties show the source path; a filename by itself is not a tab key.

This prototype reads only after explicit open, on the UI thread. It limits text reads to 256 KiB and reports the limit rather than showing a silently partial file. This temporary scope does not establish large-file, slow/network, cloud hydration, file watching, other encodings or Windows GUI readiness. Arbitrary PDF, image, workbook and 3D preview are not implemented by this change.

CI checks distinct real paths, UTF-8 and oversize errors, preservation of source bytes, selection, tab replacement/addition and returning to an existing document. Manual Windows acceptance: open two same-name text files in different folders, compare tabs and Properties, select unsupported and invalid files, close/reopen after external edit.
