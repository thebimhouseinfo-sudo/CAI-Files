"""Independent diagnostic for the exact bundled DLL and authored fixture; CI only."""
import ctypes as C
from pathlib import Path
import sys

dll = C.CDLL(str(Path(sys.argv[1]).resolve()))
pdf = Path(sys.argv[2]).read_bytes()
ptr = C.c_void_p
i32 = C.c_int
u32 = C.c_ulong
def api(name, restype, *args):
    fn = getattr(dll, name)
    fn.restype, fn.argtypes = restype, args
    return fn

init = api("FPDF_InitLibrary", None)
destroy = api("FPDF_DestroyLibrary", None)
load = api("FPDF_LoadMemDocument64", ptr, ptr, C.c_size_t, C.c_char_p)
count = api("FPDF_GetPageCount", i32, ptr)
load_page = api("FPDF_LoadPage", ptr, ptr, i32)
close_doc = api("FPDF_CloseDocument", None, ptr)
close_page = api("FPDF_ClosePage", None, ptr)
create = api("FPDFBitmap_Create", ptr, i32, i32, i32)
fill = api("FPDFBitmap_FillRect", None, ptr, i32, i32, i32, i32, u32)
render = api("FPDF_RenderPageBitmap", None, ptr, ptr, i32, i32, i32, i32, i32, i32)
buffer = api("FPDFBitmap_GetBuffer", ptr, ptr)
stride = api("FPDFBitmap_GetStride", i32, ptr)
free = api("FPDFBitmap_Destroy", None, ptr)
doc = page = bitmap = None
print("C control: initialize", flush=True)
init()
try:
    data = C.create_string_buffer(pdf)
    print("C control: load memory document", flush=True)
    doc = load(data, len(pdf), None)
    assert doc, "null document"
    print("C control: page count", flush=True)
    assert count(doc) == 1
    print("C control: load page", flush=True)
    page = load_page(doc, 0)
    assert page, "null page"
    print("C control: create bitmap", flush=True)
    bitmap = create(420, 500, 0)
    assert bitmap
    fill(bitmap, 0, 0, 420, 500, 0xFFFFFFFF)
    print("C control: render bitmap", flush=True)
    render(bitmap, page, 0, 0, 420, 500, 0, 0)
    raw = C.string_at(buffer(bitmap), stride(bitmap) * 500)
    assert any(raw[j] < 80 and raw[j+1] < 80 and raw[j+2] < 80 for j in range(0, len(raw), 4)), "no dark content"
finally:
    if bitmap: free(bitmap)
    if page: close_page(page)
    if doc: close_doc(doc)
    destroy()
print("PASS: native C API render and teardown", flush=True)
