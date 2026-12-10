//! Parent-side process isolation for PDFium preview. No GUI dependencies.
use std::{io::Read, path::Path, process::{Command, Stdio}, thread, time::{Duration, Instant}};

pub(super) fn raster(path: &Path, page: u16) -> Result<image::RgbaImage, String> {
    const DEADLINE: Duration = Duration::from_secs(20);
    const MAX_PNG: u64 = 8 * 1024 * 1024;
    const MAX_DIAGNOSTIC: u64 = 16 * 1024;

    let mut command = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    command.arg("--pdf-worker").arg(path).arg(page.to_string())
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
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
        out.take(MAX_PNG + 1).read_to_end(&mut bytes).map(|_| bytes)
    });
    let diagnostic = thread::spawn(move || {
        let mut bytes = Vec::new();
        err.take(MAX_DIAGNOSTIC + 1).read_to_end(&mut bytes).map(|_| bytes)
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
    let bytes = raster.join().map_err(|_| "Cannot collect PDF raster")?.map_err(|e| e.to_string())?;
    let error = diagnostic.join().map_err(|_| "Cannot collect PDF worker diagnostics")?.map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("PDF worker exited with {status}: {}", String::from_utf8_lossy(&error).lines().last().unwrap_or("no error detail")));
    }
    if bytes.len() as u64 > MAX_PNG { return Err("PDF raster is too large".into()); }
    let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).map_err(|e| e.to_string())?.to_rgba8();
    if img.width() == 0 || img.height() == 0 || img.width() > 900 || img.height() > 1200 { 
        return Err("PDF raster dimensions are outside the expected envelope".into());
    }
    Ok(img)
}
