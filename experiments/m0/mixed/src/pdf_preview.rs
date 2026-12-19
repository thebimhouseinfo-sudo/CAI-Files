//! Parent-side process isolation for PDFium preview. No GUI dependencies.
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub(super) struct PdfRaster {
    pub image: image::RgbaImage,
    pub pages: u32,
}

pub(super) const INITIAL_RENDER_WIDTH: u32 = super::pdf_worker::INITIAL_RENDER_WIDTH;
pub(super) const MAX_RENDER_WIDTH: u32 = super::pdf_worker::MAX_RENDER_WIDTH;
pub(super) const MAX_RENDER_HEIGHT: u32 = super::pdf_worker::MAX_RENDER_HEIGHT;
const MAX_RENDER_PIXELS: u64 = 16 * 1024 * 1024;
const MAX_PNG_BYTES: u64 = 32 * 1024 * 1024;

pub(super) fn raster(path: &Path, page: u32) -> Result<image::RgbaImage, String> {
    render(path, page, INITIAL_RENDER_WIDTH).map(|result| result.image)
}

pub(super) fn render_width_for(required: u32) -> u32 {
    if required <= INITIAL_RENDER_WIDTH {
        return INITIAL_RENDER_WIDTH;
    }
    let rounded = required.saturating_add(255) / 256 * 256;
    rounded.min(MAX_RENDER_WIDTH)
}

pub(super) fn render(path: &Path, page: u32, target_width: u32) -> Result<PdfRaster, String> {
    const DEADLINE: Duration = Duration::from_secs(20);
    const MAX_DIAGNOSTIC: u64 = 16 * 1024;

    if !(INITIAL_RENDER_WIDTH..=MAX_RENDER_WIDTH).contains(&target_width) {
        return Err("PDF render width is outside the supported range".into());
    }
    let mut command = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    command
        .arg("--pdf-worker")
        .arg(path)
        .arg(page.to_string())
        .arg(target_width.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let out = child.stdout.take().expect("configured pipe");
    let err = child.stderr.take().expect("configured pipe");
    let raster = thread::spawn(move || {
        let mut bytes = Vec::new();
        out.take(MAX_PNG_BYTES + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let diagnostic = thread::spawn(move || {
        let mut bytes = Vec::new();
        err.take(MAX_DIAGNOSTIC + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < DEADLINE => thread::sleep(Duration::from_millis(20)),
            checked => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = raster.join();
                let _ = diagnostic.join();
                return Err(match checked {
                    Err(e) => format!("Cannot check PDF worker: {e}"),
                    _ => "PDF preview timed out after 20 seconds".into(),
                });
            }
        }
    };
    let bytes = raster
        .join()
        .map_err(|_| "Cannot collect PDF raster")?
        .map_err(|e| e.to_string())?;
    let error = diagnostic
        .join()
        .map_err(|_| "Cannot collect PDF worker diagnostics")?
        .map_err(|e| e.to_string())?;
    if !status.success() {
        let detail = String::from_utf8_lossy(&error);
        let detail = if detail.trim().is_empty() {
            "no error detail"
        } else {
            detail.trim()
        };
        return Err(format!("PDF worker exited with {status}: {detail}"));
    }
    if bytes.len() as u64 > MAX_PNG_BYTES {
        return Err("PDF raster is too large".into());
    }
    let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?
        .to_rgba8();
    if img.width() == 0
        || img.height() == 0
        || img.width() > target_width
        || img.height() > MAX_RENDER_HEIGHT
        || u64::from(img.width()) * u64::from(img.height()) > MAX_RENDER_PIXELS
    {
        return Err("PDF raster dimensions are outside the expected envelope".into());
    }
    let pages = String::from_utf8_lossy(&error)
        .lines()
        .find_map(|line| line.strip_prefix("CAI_PDF_PAGE_COUNT="))
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|&count| page < count)
        .ok_or("Missing or invalid PDF page count")?;
    Ok(PdfRaster { image: img, pages })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_width_is_rounded_and_bounded() {
        assert_eq!(render_width_for(0), INITIAL_RENDER_WIDTH);
        assert_eq!(render_width_for(900), INITIAL_RENDER_WIDTH);
        assert_eq!(render_width_for(901), 1024);
        assert_eq!(render_width_for(4096), MAX_RENDER_WIDTH);
        assert_eq!(render_width_for(u32::MAX), MAX_RENDER_WIDTH);
    }
}
