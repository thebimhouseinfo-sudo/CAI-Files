# Isolated PDF preview: exact input and page (M0)

The mixed viewer's executable can render one page of a selected regular PDF from an absolute path through its existing isolated PDFium worker. The worker uses an owned buffer; stdout carries the raster and stderr carries diagnostics. The parent drains both with bounded capture, checks output dimensions, and stops an unresponsive child after 20 seconds. Input cap is 64 MiB for this experiment. It never saves to the source. A process boundary is crash containment, not a sandbox or a guarantee about all hostile documents.

The bundled PDF now goes through the same parent/worker route. Windows CI checks an independent portrait/landscape two-page PDF outside the package, page-out-of-range rejection, and unchanged SHA256. This is not a GUI verification or a timeout fault-injection. The Explorer does not yet call this path for arbitrary PDF; asynchronous document loading, navigation and markup remain UI work.

Internal check: `cai-m0-mixed.exe --pdf-preview-check "C:\\absolute\\drawing.pdf" 0` (zero-based page index).
