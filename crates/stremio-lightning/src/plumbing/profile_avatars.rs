//! Local profile avatar image import, resizing, loading, and cleanup under `<data_dir>/avatars/`.

use std::path::{Path, PathBuf};

use image::imageops::FilterType;

pub const MAX_LOCAL_AVATAR_BYTES: u64 = 10 * 1024 * 1024;
pub const MAX_AVATAR_DIMENSION: u32 = 256;

pub fn avatars_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("avatars")
}

fn safe_filename(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Validates, center-crops to square, resizes to at most 256x256 PNG, and writes under
/// `<data_dir>/avatars/<stem>.png`. Returns the stored filename.
pub fn import_local_avatar(data_dir: &Path, source: &Path, stem: &str) -> Result<String, String> {
    if !safe_filename(stem) {
        return Err("Invalid avatar identifier".to_owned());
    }
    let meta = std::fs::metadata(source).map_err(|_| "Could not read selected image".to_owned())?;
    if meta.len() == 0 || meta.len() > MAX_LOCAL_AVATAR_BYTES {
        return Err("Avatar image must be smaller than 10 MB".to_owned());
    }
    let mut reader = image::ImageReader::open(source)
        .map_err(|_| "Could not read selected image".to_owned())?
        .with_guessed_format()
        .map_err(|_| "Unsupported or corrupt image (use PNG, JPEG, or WebP)".to_owned())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|_| "Unsupported or corrupt image (use PNG, JPEG, or WebP)".to_owned())?;
    let rgba = decoded.to_rgba8();
    let (w, h) = rgba.dimensions();
    if w == 0 || h == 0 {
        return Err("Image has zero dimensions".to_owned());
    }
    let side = w.min(h);
    let x = (w - side) / 2;
    let y = (h - side) / 2;
    let cropped = image::imageops::crop_imm(&rgba, x, y, side, side).to_image();
    let final_img = if side > MAX_AVATAR_DIMENSION {
        image::imageops::resize(
            &cropped,
            MAX_AVATAR_DIMENSION,
            MAX_AVATAR_DIMENSION,
            FilterType::Triangle,
        )
    } else {
        cropped
    };

    let dir = avatars_dir(data_dir);
    std::fs::create_dir_all(&dir).map_err(|_| "Could not create avatars folder".to_owned())?;
    let filename = format!("{stem}.png");
    let dst = dir.join(&filename);
    final_img
        .save_with_format(&dst, image::ImageFormat::Png)
        .map_err(|_| "Could not save local avatar image".to_owned())?;
    Ok(filename)
}

/// Loads a managed local avatar PNG into RGBA8 bytes `(width, height, pixels)`.
pub fn load_local_avatar(data_dir: &Path, filename: &str) -> Option<(u32, u32, Vec<u8>)> {
    if !safe_filename(filename) {
        return None;
    }
    let path = avatars_dir(data_dir).join(filename);
    let img = image::open(path).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((w, h, img.into_raw()))
}

pub fn remove_local_avatar(data_dir: &Path, filename: &str) {
    if !safe_filename(filename) {
        return;
    }
    let _ = std::fs::remove_file(avatars_dir(data_dir).join(filename));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_crops_resizes_loads_and_removes_local_avatar() {
        let dir = std::env::temp_dir().join(format!("stremio-avatar-io-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let src = dir.join("wide.png");
        let img = image::RgbaImage::from_pixel(400, 300, image::Rgba([20, 120, 220, 255]));
        img.save(&src).unwrap();

        let name = import_local_avatar(&dir, &src, "test-av").unwrap();
        assert_eq!(name, "test-av.png");
        let (w, h, pixels) = load_local_avatar(&dir, &name).unwrap();
        assert_eq!((w, h), (MAX_AVATAR_DIMENSION, MAX_AVATAR_DIMENSION));
        assert_eq!(pixels.len(), (w * h * 4) as usize);

        assert!(load_local_avatar(&dir, "../escape.png").is_none());
        assert!(load_local_avatar(&dir, ".").is_none());
        assert!(load_local_avatar(&dir, ".hidden.png").is_none());
        remove_local_avatar(&dir, &name);
        assert!(load_local_avatar(&dir, &name).is_none());

        let corrupt = dir.join("bad.png");
        std::fs::write(&corrupt, b"not an image").unwrap();
        assert!(import_local_avatar(&dir, &corrupt, "bad").is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
