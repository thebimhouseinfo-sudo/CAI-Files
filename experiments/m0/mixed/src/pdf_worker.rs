use std::path::Path;
use pdfium_render::prelude::*;

pub fn render(base: &Path) -> Result<(), Box<dyn std::error::Error>> {
    eprintln!("pdf: bind DLL");
    let bindings = Pdfium::bind_to_library(base.join("pdfium.dll"))?;
    eprintln!("pdf: initialize");
    let pdfium = Pdfium::new(bindings);
    // Owned buffer bypasses FPDF custom file-access callbacks. Bounded fixture only.
    eprintln!("pdf: read source bytes");
    let bytes = std::fs::read(base.join("fixtures/sample.pdf"))?;
    eprintln!("pdf: load owned buffer ({} bytes)", bytes.len());
    let doc = pdfium.load_pdf_from_byte_vec(bytes, None)?;
    eprintln!("pdf: get page");
    let page = doc.pages().get(0)?;
    eprintln!("pdf: rasterize");
    let bitmap = page.render_with_config(&PdfRenderConfig::new().set_target_width(900).set_maximum_height(1200))?;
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
