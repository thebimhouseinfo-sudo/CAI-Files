use std::{io::Read, path::Path};

pub const INITIAL_RENDER_WIDTH: u32 = 900;
pub const MAX_RENDER_WIDTH: u32 = 4096;
pub const MAX_RENDER_HEIGHT: u32 = 4096;
const MAX_PDF_BYTES: u64 = 64 * 1024 * 1024;

pub fn accepts(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("pdf"))
}
use pdfium_render::prelude::*;

pub fn render(
    base: &Path,
    source: &Path,
    index: u32,
    target_width: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    if !source.is_absolute() || !accepts(source) || !std::fs::symlink_metadata(source)?.is_file() {
        return Err("PDF source must be an absolute path to a regular PDF file".into());
    }
    if !(INITIAL_RENDER_WIDTH..=MAX_RENDER_WIDTH).contains(&target_width) {
        return Err("PDF render width is outside the supported range".into());
    }
    // Read the selected immutable buffer for this render; never write the source.
    let mut bytes = Vec::new();
    std::fs::File::open(source)?
        .take(MAX_PDF_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_PDF_BYTES {
        return Err("PDF exceeds the 64 MiB preview limit".into());
    }
    eprintln!("pdf: bind DLL");
    let bindings = Pdfium::bind_to_library(base.join("pdfium.dll"))?;
    eprintln!("pdf: initialize");
    let pdfium = Pdfium::new(bindings);
    // Owned buffer bypasses FPDF custom file-access callbacks.
    eprintln!("pdf: load owned buffer ({} bytes)", bytes.len());
    let doc = pdfium.load_pdf_from_byte_vec(bytes, None)?;
    eprintln!("pdf: get page");
    let pages = doc.pages();
    let page = pages.get(i32::try_from(index)?)?;
    eprintln!("CAI_PDF_PAGE_COUNT={}", pages.len());
    eprintln!("pdf: rasterize");
    let bitmap = page.render_with_config(
        &PdfRenderConfig::new()
            .set_target_width(target_width as i32)
            .set_maximum_height(MAX_RENDER_HEIGHT as i32),
    )?;
    eprintln!("pdf: convert raster");
    let img = bitmap.as_image()?;
    let mut png = std::io::Cursor::new(Vec::new());
    eprintln!("pdf: encode PNG");
    img.write_to(&mut png, image::ImageFormat::Png)?;
    eprintln!("pdf: write PNG ({} bytes)", png.get_ref().len());
    use std::io::Write;
    std::io::stdout().lock().write_all(png.get_ref())?;
    eprintln!("pdf: release bitmap");
    drop(bitmap);
    eprintln!("pdf: release page");
    drop(page);
    eprintln!("pdf: release document");
    drop(doc);
    eprintln!("pdf: release PDFium");
    drop(pdfium);
    eprintln!("pdf: done");
    Ok(())
}
