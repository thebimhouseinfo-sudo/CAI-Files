//! Local PNG preview, decoded off the UI thread from an explicit selection.
use std::{
    fs,
    io::{self, Cursor, Read},
    path::Path,
};

const MAX_INPUT_BYTES: u64 = 32 * 1024 * 1024;
const MAX_SIDE: u32 = 16384;
const MAX_PIXELS: u64 = 64_000_000;
const MAX_TEXTURE_SIDE: u32 = 4096;

fn format(path: &Path) -> Option<image::ImageFormat> {
    let extension = path.extension()?.to_str()?;
    if extension.eq_ignore_ascii_case("png") {
        Some(image::ImageFormat::Png)
    } else if extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg") {
        Some(image::ImageFormat::Jpeg)
    } else if extension.eq_ignore_ascii_case("bmp") {
        Some(image::ImageFormat::Bmp)
    } else if extension.eq_ignore_ascii_case("gif") {
        Some(image::ImageFormat::Gif)
    } else if extension.eq_ignore_ascii_case("tif") || extension.eq_ignore_ascii_case("tiff") {
        Some(image::ImageFormat::Tiff)
    } else if extension.eq_ignore_ascii_case("webp") {
        Some(image::ImageFormat::WebP)
    } else if extension.eq_ignore_ascii_case("ico") {
        Some(image::ImageFormat::Ico)
    } else if extension.eq_ignore_ascii_case("tga") {
        Some(image::ImageFormat::Tga)
    } else {
        None
    }
}

pub(super) fn accepts(path: &Path) -> bool {
    format(path).is_some()
}

pub(super) fn raster(path: &Path) -> Result<image::RgbaImage, String> {
    read(path).map_err(|err| err.to_string())
}

fn read(path: &Path) -> io::Result<image::RgbaImage> {
    let format = format(path).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Select a supported raster image",
        )
    })?;
    if !fs::symlink_metadata(path)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Select a regular image file",
        ));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err(io::Error::other("Image preview exceeds 32 MiB"));
    }
    decode(&bytes, format).map_err(io::Error::other)
}

fn decode(bytes: &[u8], format: image::ImageFormat) -> Result<image::RgbaImage, String> {
    use image::ImageReader;
    let guessed = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()
        .and_then(|r| r.format())
        .unwrap_or(format);
    let open = || ImageReader::with_format(Cursor::new(bytes), guessed);
    let (width, height) = open().into_dimensions().map_err(|e| e.to_string())?;
    if width == 0
        || height == 0
        || width > MAX_SIDE
        || height > MAX_SIDE
        || u64::from(width) * u64::from(height) > MAX_PIXELS
    {
        return Err("Image dimensions exceed preview limits".into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(256 * 1024 * 1024);
    let mut reader = open();
    reader.limits(limits);
    let dyn_img = reader.decode().map_err(|e| e.to_string())?;
    let mut rgba = dyn_img.to_rgba8();
    if width > MAX_TEXTURE_SIDE || height > MAX_TEXTURE_SIDE {
        let scale = (MAX_TEXTURE_SIDE as f32 / width as f32)
            .min(MAX_TEXTURE_SIDE as f32 / height as f32);
        let nw = ((width as f32 * scale).round() as u32).max(1);
        let nh = ((height as f32 * scale).round() as u32).max(1);
        rgba = image::imageops::resize(&rgba, nw, nh, image::imageops::FilterType::Triangle);
    }
    Ok(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decodes_supported_raster_formats_and_rejects_bad_or_overlimit_images() {
        let original = image::RgbaImage::from_pixel(2, 3, image::Rgba([40, 90, 130, 255]));
        for format in [
            image::ImageFormat::Png,
            image::ImageFormat::Jpeg,
            image::ImageFormat::Bmp,
            image::ImageFormat::Gif,
            image::ImageFormat::Tiff,
            image::ImageFormat::WebP,
        ] {
            let mut stream = Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(original.clone())
                .write_to(&mut stream, format)
                .unwrap();
            let decoded = decode(stream.get_ref(), format).unwrap();
            assert_eq!(
                decoded.dimensions(),
                original.dimensions(),
                "format {format:?}"
            );
            if format != image::ImageFormat::Jpeg {
                assert_eq!(decoded, original, "format {format:?}");
            }
        }
        assert!(decode(b"not an image", image::ImageFormat::Png).is_err());
        let too_wide = image::RgbaImage::new(MAX_SIDE + 1, 1);
        let mut stream = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(too_wide)
            .write_to(&mut stream, image::ImageFormat::Png)
            .unwrap();
        assert_eq!(
            decode(stream.get_ref(), image::ImageFormat::Png).unwrap_err(),
            "Image dimensions exceed preview limits"
        );
    }

    #[test]
    fn identifies_common_image_extensions_case_insensitively() {
        for (path, expected) in [
            ("image.png", image::ImageFormat::Png),
            ("image.JPG", image::ImageFormat::Jpeg),
            ("image.jpeg", image::ImageFormat::Jpeg),
            ("image.bmp", image::ImageFormat::Bmp),
            ("image.gif", image::ImageFormat::Gif),
            ("image.tif", image::ImageFormat::Tiff),
            ("image.webp", image::ImageFormat::WebP),
        ] {
            assert_eq!(format(Path::new(path)), Some(expected));
        }
        assert!(!accepts(Path::new("drawing.svg")));
    }
}
