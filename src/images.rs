//! Frame images: stored as JPEG thumbnails inside the project file (data URLs),
//! exactly like the original app, so projects stay one portable file.

use base64::{engine::general_purpose::STANDARD, Engine};
use std::io::Cursor;
use std::path::Path;

const THUMB_W: u32 = 640;

pub fn bytes_to_thumb_data_url(bytes: &[u8]) -> Result<String, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("could not read image: {e}"))?;
    let img = if img.width() > THUMB_W { img.resize(THUMB_W, u32::MAX, image::imageops::FilterType::Lanczos3) } else { img };
    let mut buf = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img.to_rgb8())
        .write_to(&mut buf, image::ImageFormat::Jpeg)
        .map_err(|e| e.to_string())?;
    Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(buf.into_inner())))
}

pub fn file_to_thumb_data_url(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    bytes_to_thumb_data_url(&bytes)
}

pub fn data_url_to_bytes(url: &str) -> Option<Vec<u8>> {
    let (_, b64) = url.split_once(";base64,")?;
    STANDARD.decode(b64).ok()
}
