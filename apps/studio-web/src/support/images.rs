//! Checks that an uploaded file is an image the PDF renderer can use.

use laravel::prelude::*;
use serde::Serialize;

use crate::support::api_error::ApiError;

/// Largest accepted raster image, in pixels, checked from the file header
/// before decoding so a small file cannot claim a huge canvas.
pub const MAX_UPLOAD_PIXELS: u64 = 40_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Png,
    Jpeg,
    Svg,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Svg => "svg",
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Svg => "image/svg+xml",
        }
    }

    pub fn from_extension(extension: &str) -> Option<Self> {
        match extension {
            "png" => Some(Self::Png),
            "jpg" => Some(Self::Jpeg),
            "svg" => Some(Self::Svg),
            _ => None,
        }
    }
}

/// An image identified from its bytes. Pixels for PNG and JPEG, points for SVG.
#[derive(Debug, Clone, Copy)]
pub struct Image {
    pub format: Format,
    pub width: f32,
    pub height: f32,
}

/// Identify the file from its bytes and decode it the way the renderer will.
pub fn inspect(bytes: &[u8]) -> laravel::Result<Image> {
    let format = sniff(bytes).ok_or_else(unsupported)?;
    let size = match format {
        Format::Png | Format::Jpeg => {
            let (width, height) = raster_dimensions(format, bytes)
                .ok_or_else(|| ApiError::bad_request("upload.invalid_image", "the image is damaged or incomplete"))?;
            if u64::from(width) * u64::from(height) > MAX_UPLOAD_PIXELS {
                return Err(ApiError::with_status(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "upload.too_many_pixels",
                    format!(
                        "the image is {width} × {height} pixels; images may have at most {} megapixels",
                        MAX_UPLOAD_PIXELS / 1_000_000
                    ),
                ));
            }
            print_forge_pdf::inspect_raster_image(bytes)
                .map_err(|error| ApiError::bad_request("upload.invalid_image", invalid_message(&error)))?
        }
        Format::Svg => {
            let text = std::str::from_utf8(bytes).map_err(|_| unsupported())?;
            check_svg_content(text)?;
            print_forge_pdf::inspect_svg(text)
                .map_err(|error| ApiError::bad_request("upload.invalid_svg", invalid_message(&error)))?
        }
    };

    Ok(Image {
        format,
        width: size.width,
        height: size.height,
    })
}

fn unsupported() -> laravel::Error {
    ApiError::with_status(
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "upload.unsupported_type",
        "upload a PNG, JPEG or SVG file",
    )
}

fn invalid_message(error: &print_forge_pdf::PdfError) -> String {
    let message = error.to_string();
    message
        .strip_prefix("PDF rendering failed: ")
        .unwrap_or(&message)
        .replace("SVG upload ", "the SVG ")
}

fn sniff(bytes: &[u8]) -> Option<Format> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(Format::Png);
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(Format::Jpeg);
    }
    let text = std::str::from_utf8(bytes.get(..bytes.len().min(4096))?)
        .or_else(|error| std::str::from_utf8(&bytes[..error.valid_up_to()]))
        .ok()?;
    starts_with_svg_root(text).then_some(Format::Svg)
}

/// Whether the document's root element is `<svg>`, after an optional BOM,
/// XML declaration, comments and a doctype without an internal subset.
fn starts_with_svg_root(text: &str) -> bool {
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    loop {
        let skipped = if rest.starts_with("<?") {
            rest.split_once("?>").map(|(_, after)| after)
        } else if rest.starts_with("<!--") {
            rest.split_once("-->").map(|(_, after)| after)
        } else if rest.starts_with("<!DOCTYPE") {
            rest.split_once('>')
                .filter(|(doctype, _)| !doctype.contains('['))
                .map(|(_, after)| after)
        } else {
            break;
        };
        let Some(after) = skipped else {
            return false;
        };
        rest = after.trim_start();
    }
    rest.strip_prefix("<svg").is_some_and(|after| {
        after.starts_with(|character: char| character.is_whitespace() || matches!(character, '>' | '/'))
    })
}

/// Refuse SVG features that reach outside the file: entity declarations, and
/// `href`s (on `<image>`, `<feImage>`, `<use>`, …) that name another file
/// rather than a fragment of this one or an embedded `data:` URI. The SVG
/// parser would otherwise read local files at render time.
fn check_svg_content(text: &str) -> laravel::Result<()> {
    if text.contains("<!ENTITY") {
        return Err(ApiError::bad_request(
            "upload.invalid_svg",
            "SVG files with entity declarations are not supported",
        ));
    }
    let lower = text.to_ascii_lowercase();
    let mut rest = lower.as_str();
    while let Some(start) = rest.find("href") {
        rest = &rest[start + "href".len()..];
        let Some(value) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let value = value.trim_start();
        let value = value
            .strip_prefix('"')
            .or_else(|| value.strip_prefix('\''))
            .unwrap_or(value)
            .trim_start();
        let inside = ["#", "data:", "http://", "https://"]
            .iter()
            .any(|prefix| value.starts_with(prefix));
        if !inside {
            return Err(ApiError::bad_request(
                "upload.invalid_svg",
                "the SVG links to another file; export it with images embedded",
            ));
        }
    }
    Ok(())
}

/// Pixel dimensions from a PNG or JPEG header, without decoding pixels.
fn raster_dimensions(format: Format, bytes: &[u8]) -> Option<(u32, u32)> {
    match format {
        Format::Png => {
            // The IHDR chunk always comes first: length, "IHDR", width, height.
            if bytes.get(12..16)? != b"IHDR" {
                return None;
            }
            let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
            let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
            Some((width, height))
        }
        Format::Jpeg => jpeg_dimensions(bytes),
        Format::Svg => None,
    }
}

fn jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut at = 2;
    loop {
        // Markers start with 0xFF, optionally padded with more 0xFF bytes.
        if *bytes.get(at)? != 0xFF {
            return None;
        }
        while *bytes.get(at)? == 0xFF {
            at += 1;
        }
        let marker = *bytes.get(at)?;
        at += 1;
        if marker == 0x01 || (0xD0..=0xD9).contains(&marker) {
            continue;
        }
        let length = usize::from(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
        let is_frame = (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if is_frame {
            let height = u16::from_be_bytes(bytes.get(at + 3..at + 5)?.try_into().ok()?);
            let width = u16::from_be_bytes(bytes.get(at + 5..at + 7)?.try_into().ok()?);
            return Some((u32::from(width), u32::from(height)));
        }
        if length < 2 {
            return None;
        }
        at += length;
    }
}

#[cfg(test)]
mod tests {
    use super::{Format, check_svg_content, jpeg_dimensions, sniff, starts_with_svg_root};

    #[test]
    fn identifies_files_from_their_bytes() {
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n...."), Some(Format::Png));
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(Format::Jpeg));
        assert_eq!(
            sniff(b"<?xml version=\"1.0\"?>\n<!-- logo -->\n<svg width=\"1\"/>"),
            Some(Format::Svg)
        );
        assert_eq!(sniff(b"GIF89a"), None);
        assert_eq!(sniff(b"<html><svg></svg></html>"), None);
        assert_eq!(sniff(b"%PDF-1.7"), None);
    }

    #[test]
    fn svg_root_must_come_first() {
        assert!(starts_with_svg_root("\u{feff}  <svg>"));
        assert!(starts_with_svg_root(
            "<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"x.dtd\"><svg\n>"
        ));
        assert!(!starts_with_svg_root("<!DOCTYPE svg [<!ENTITY a \"b\">]><svg>"));
        assert!(!starts_with_svg_root("<svgx>"));
        assert!(!starts_with_svg_root("<!-- unterminated <svg>"));
    }

    #[test]
    fn svg_images_must_be_embedded() {
        assert!(check_svg_content("<svg><image href=\"data:image/png;base64,AA\"/></svg>").is_ok());
        assert!(check_svg_content("<svg><svg:image xlink:href='data:x'/></svg>").is_ok());
        assert!(check_svg_content("<svg><image href=\"/etc/passwd.png\"/></svg>").is_err());
        assert!(check_svg_content("<svg><IMAGE xlink:href=\"logo.png\"></IMAGE></svg>").is_err());
        assert!(check_svg_content("<svg><title>image of a logo</title></svg>").is_ok());
        assert!(check_svg_content("<svg><use href = '#mark'/><a href=\"https://x.test\"/></svg>").is_ok());
        assert!(check_svg_content("<svg><feImage href=\"secret.png\"/></svg>").is_err());
        assert!(check_svg_content("<svg><image href=\"data:x\" xlink:href=\"/etc/x.png\"/></svg>").is_err());
        assert!(check_svg_content("<!ENTITY x \"y\"><svg/>").is_err());
    }

    #[test]
    fn reads_jpeg_dimensions_from_the_frame_header() {
        let fixture = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/assets/images/layout-fixture.jpg"),
        )
        .unwrap();
        assert_eq!(jpeg_dimensions(&fixture), Some((12, 8)));
        assert_eq!(jpeg_dimensions(&[0xFF, 0xD8, 0xFF]), None);
    }
}
