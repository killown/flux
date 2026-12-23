use gtk::prelude::*;
use gtk::{gdk, glib};
use image::ImageDecoder;
use std::path::Path;

use super::png::store_thumbnail;

/// Upper bound for SVG sources we are willing to rasterize for a thumbnail.
const MAX_SVG_BYTES: u64 = 16 * 1024 * 1024;

#[inline]
fn is_svg(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("svgz"))
}

/// Rasterizes an SVG at `target_size` via gdk-pixbuf's SVG loader (librsvg).
///
/// The `image` crate has no SVG decoder, so without this branch every `.svg`
/// fails to decode and the grid falls back to the generic theme icon.
/// Size is capped and aspect ratio preserved, vectors scale up cleanly.
fn decode_svg_pixbuf(path: &Path, target_size: i32) -> Option<gdk_pixbuf::Pixbuf> {
    crate::hit!("decode_svg_pixbuf");
    let len = std::fs::metadata(path).ok()?.len();
    if len == 0 || len > MAX_SVG_BYTES {
        return None;
    }
    gdk_pixbuf::Pixbuf::from_file_at_scale(path, target_size, target_size, true).ok()
}

/// Decodes any supported image into an RGBA pixbuf scaled to fit `target_size`.
pub(crate) fn decode_to_pixbuf(path: &Path, target_size: i32) -> Option<gdk_pixbuf::Pixbuf> {
    crate::hit!("decode_to_pixbuf");
    if is_svg(path) {
        return decode_svg_pixbuf(path, target_size);
    }

    let img = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;

    let thumb = img.thumbnail(target_size as u32, target_size as u32);
    let rgba = thumb.to_rgba8();
    let (width, height) = rgba.dimensions();

    Some(gdk_pixbuf::Pixbuf::from_mut_slice(
        rgba.into_raw(),
        gdk_pixbuf::Colorspace::Rgb,
        true,
        8,
        width as i32,
        height as i32,
        (width * 4) as i32,
    ))
}

/// Decodes an image into a scaled thumbnail texture without triggering Glycin
/// for raster formats.
///
/// NOTE: Raster formats use the pure Rust `image` crate instead of
/// `gdk_pixbuf::Pixbuf::from_file_at_scale`. GdkPixbuf delegates to Glycin, which
/// spins up a `bubblewrap` sandbox that frequently fails on some systems (causing
/// timeouts and GVFS warnings). The `image` crate is memory-safe, avoids external
/// processes, and guarantees we don't accidentally `realloc` gigabytes on a
/// malformed header. SVG is the exception because `image` cannot decode it.
pub(crate) fn decode_image_thumbnail(
    path: &Path,
    cache_path: &Path,
    target_size: i32,
) -> Option<gdk::Texture> {
    crate::hit!("decode_image_thumbnail");
    let pixbuf = decode_to_pixbuf(path, target_size)?;

    if let Ok(buf) = pixbuf.save_to_bufferv("png", &[("compression", "1")]) {
        store_thumbnail(&buf, path, cache_path);
    }

    Some(gdk::Texture::for_pixbuf(&pixbuf))
}

pub(crate) fn decode_image_thumbnail_ephemeral(
    path: &Path,
    target_size: i32,
) -> Option<gdk::Texture> {
    let pixbuf = decode_to_pixbuf(path, target_size)?;
    Some(gdk::Texture::for_pixbuf(&pixbuf))
}

#[inline]
fn expected_magic(ext: &str) -> Option<&'static [u8]> {
    match ext {
        "png" => Some(b"\x89PNG\r\n\x1a\n"),
        "jpg" | "jpeg" | "jpe" => Some(b"\xff\xd8\xff"),
        "gif" => Some(b"GIF8"),
        "bmp" => Some(b"BM"),
        "webp" => Some(b"RIFF"),
        "tiff" | "tif" => Some(b"II*\x00"),
        "heic" | "heif" | "avif" => Some(b"\x00\x00\x00"),
        "jxl" => Some(b"\xff\x0a"),
        "ico" | "cur" => Some(b"\x00\x00\x01\x00"),
        "psd" => Some(b"8BPS"),
        _ => None,
    }
}

fn magic_matches(ext: &str, magic: &[u8; 16], len: usize) -> bool {
    let Some(expected) = expected_magic(ext) else {
        return true;
    };
    if len < expected.len() || &magic[..expected.len()] != expected {
        if matches!(ext, "tiff" | "tif") {
            return len >= 4 && &magic[..4] == b"MM\x00*";
        }
        return false;
    }
    if ext == "webp" {
        return len >= 12 && &magic[8..12] == b"WEBP";
    }
    true
}

/// Probes an image file for its pixel dimensions.
///
/// Prefers `imagesize` (pure Rust, header-only, no content-driven allocation).
/// Falls back to `gdk_pixbuf::Pixbuf::file_info` for SVG/XPM/PNM/TGA/ICNS
/// behind a magic-byte check, since glycin can `realloc` gigabytes on a
/// malformed header before the RSS watchdog notices.
///
/// # Arguments
///
/// * `path` - Absolute path to the image file to inspect.
///
/// # Returns
///
/// `Some((width, height))` in pixels on success, `None` otherwise.
#[allow(dead_code)]
pub fn probe_image_dimensions(path: &Path) -> Option<(u32, u32)> {
    crate::hit!("probe_image_dimensions");
    let ext_owned = path
        .extension()
        .and_then(|e| e.to_str())?
        .to_ascii_lowercase();
    let ext = ext_owned.as_str();

    let is_img_ext = matches!(
        ext,
        "png"
            | "jpg"
            | "jpeg"
            | "jpe"
            | "webp"
            | "gif"
            | "bmp"
            | "tiff"
            | "tif"
            | "avif"
            | "ico"
            | "cur"
            | "heic"
            | "heif"
            | "jxl"
            | "psd"
            | "svg"
            | "svgz"
            | "icns"
            | "tga"
            | "xpm"
            | "xbm"
            | "pnm"
            | "pbm"
            | "pgm"
            | "ppm"
    );
    if !is_img_ext {
        return None;
    }

    let size = std::fs::metadata(path).ok()?.len();
    if size == 0 || size > 512 * 1024 * 1024 {
        return None;
    }

    if let Ok(dim) = imagesize::size(path) {
        let w = u32::try_from(dim.width).ok()?;
        let h = u32::try_from(dim.height).ok()?;
        if w > 0 && h > 0 && w <= 65_536 && h <= 65_536 {
            return Some((w, h));
        }
        return None;
    }

    use std::io::Read;
    let mut magic = [0u8; 16];
    let mut f = std::fs::File::open(path).ok()?;
    let n = f.read(&mut magic).ok()?;
    if n == 0 || !magic_matches(ext, &magic, n) {
        return None;
    }

    let path_str = path.to_str()?;
    let (_, w, h) = gdk_pixbuf::Pixbuf::file_info(path_str)?;
    let w = u32::try_from(w).ok()?;
    let h = u32::try_from(h).ok()?;

    if w == 0 || h == 0 || w > 65_536 || h > 65_536 {
        return None;
    }

    Some((w, h))
}

/// Size of the image the way a viewer shows it, with the camera rotation applied.
pub(crate) fn displayed_size(path: &Path) -> Option<(u32, u32)> {
    crate::hit!("displayed_size");
    let (w, h) = probe_image_dimensions(path)?;
    let turned = open_decoder(path).is_some_and(|mut decoder| {
        use image::metadata::Orientation::{Rotate270, Rotate270FlipH, Rotate90, Rotate90FlipH};
        matches!(
            decoder.orientation(),
            Ok(Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH)
        )
    });
    Some(if turned { (h, w) } else { (w, h) })
}

/// Decodes an image for a large preview, no bigger than `max` pixels on its long side.
pub(crate) fn decode_preview(path: &Path, max: u32) -> Option<gdk::Texture> {
    crate::hit!("decode_preview");
    if is_svg(path) {
        let pixbuf = decode_svg_pixbuf(path, max as i32)?;
        return Some(gdk::Texture::for_pixbuf(&pixbuf));
    }
    let mut decoder = open_decoder(path)?;
    let orientation = decoder.orientation().ok()?;
    let mut img = image::DynamicImage::from_decoder(decoder).ok()?;
    if img.width().max(img.height()) > max {
        img = img.thumbnail(max, max);
    }
    img.apply_orientation(orientation);
    let rgba = img.into_rgba8();
    let (w, h) = rgba.dimensions();
    Some(
        gdk::MemoryTexture::new(
            w as i32,
            h as i32,
            gdk::MemoryFormat::R8g8b8a8,
            &glib::Bytes::from_owned(rgba.into_raw()),
            w as usize * 4,
        )
        .upcast(),
    )
}

fn open_decoder(path: &Path) -> Option<impl ImageDecoder> {
    image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()
}
