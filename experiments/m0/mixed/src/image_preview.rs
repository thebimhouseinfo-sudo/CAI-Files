//! Local PNG preview, decoded off the UI thread from an explicit selection.
use std::{fs, io::{self, Cursor, Read}, path::Path};

const MAX_INPUT_BYTES: u64 = 32 * 1024 * 1024;
const MAX_SIDE: u32 = 4096;
const MAX_PIXELS: u64 = 12_000_000;

pub(super) fn accepts(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("png"))
}

pub(super) fn raster(path: &Path) -> Result<image::RgbaImage, String> {
    read(path).map_err(|err| err.to_string())
}

fn read(path: &Path) -> io::Result<image::RgbaImage> {
    if !accepts(path) || !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Select a regular PNG file"));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(MAX_INPUT_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_INPUT_BYTES { return Err(io::Error::other("PNG preview exceeds 32 MiB")); }
    decode(&bytes).map_err(io::Error::other)
}

fn decode(bytes: &[u8]) -> Result<image::RgbaImage, String> {
    use image::{ImageFormat, ImageReader};
    let open = || ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    let (width, height) = open().into_dimensions().map_err(|e| e.to_string())?;
    if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE ||
        u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("PNG dimensions exceed preview limits".into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(128 * 1024 * 1024);
    let mut reader = open();
    reader.limits(limits);
    reader.decode().map(|img| img.to_rgba8()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decodes_known_pixels_and_rejects_bad_or_overlimit_png() {
        let mut stream = Cursor::new(Vec::new());
        let original = image::RgbaImage::from_pixel(2, 3, image::Rgba([40, 90, 130, 255]));
        image::DynamicImage::ImageRgba8(original.clone()).write_to(&mut stream, image::ImageFormat::Png).unwrap();
        assert_eq!(decode(stream.get_ref()).unwrap(), original);
        assert!(decode(b"not an image").is_err());
        let too_wide = image::RgbaImage::new(MAX_SIDE + 1, 1);
        let mut stream = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(too_wide).write_to(&mut stream, image::ImageFormat::Png).unwrap();
        assert_eq!(decode(stream.get_ref()).unwrap_err(), "PNG dimensions exceed preview limits");
    }
}
