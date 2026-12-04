//! Images uploaded to a Studio project (logos and photos).
//!
//! Storage: `<project-dir>/<id>.uploads/<hash>.<ext>`, beside the project's
//! `<id>.json` and deleted with it. A file is named after a hash of its bytes,
//! so uploading the same logo twice stores it once and a stored name never
//! changes meaning. Templates refer to an upload as `uploads/<hash>.<ext>`;
//! the job's `project` says whose uploads those are.
//!
//! An upload is accepted only when its bytes are a PNG, JPEG or SVG (the
//! extension and `Content-Type` are ignored) and the PDF renderer can decode
//! it, so an accepted image never fails to load at render time.

use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use axum::{
    Json,
    body::Bytes,
    extract::{Path as UrlPath, State, rejection::BytesRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::{ApiError, AppState, project_not_found, project_path, validate_project_id};

/// Largest accepted upload.
pub const UPLOAD_LIMIT: usize = 10 * 1024 * 1024;
/// Largest accepted raster image, in pixels, checked from the file header
/// before decoding so a small file cannot claim a huge canvas.
pub const MAX_UPLOAD_PIXELS: u64 = 40_000_000;

const UPLOADS_PREFIX: &str = "uploads/";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Format {
    Png,
    Jpeg,
    Svg,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Svg => "svg",
        }
    }

    fn content_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Svg => "image/svg+xml",
        }
    }

    fn from_extension(extension: &str) -> Option<Self> {
        match extension {
            "png" => Some(Self::Png),
            "jpg" => Some(Self::Jpeg),
            "svg" => Some(Self::Svg),
            _ => None,
        }
    }
}

/// The upload endpoint's response.
#[derive(Debug, Serialize)]
pub(crate) struct UploadedAsset {
    /// Asset path for templates, e.g. `uploads/0123456789abcdef.png`.
    path: String,
    /// Where the editor can fetch the file.
    url: String,
    format: Format,
    /// Pixels for PNG and JPEG, points for SVG.
    width: f32,
    height: f32,
    bytes: usize,
}

pub(crate) fn upload_dir(project_dir: &Path, id: &str) -> PathBuf {
    project_dir.join(format!("{id}.uploads"))
}

/// Whether a template asset path is in the reserved `uploads/` namespace.
pub(crate) fn is_upload_path(source: &str) -> bool {
    source.starts_with(UPLOADS_PREFIX)
}

/// The stored file name an `uploads/` path refers to, when it is one the
/// upload endpoint could have created.
pub(crate) fn upload_name(source: &str) -> Option<&str> {
    source
        .strip_prefix(UPLOADS_PREFIX)
        .filter(|name| is_upload_name(name))
}

/// `<16 hex digits>[-<n>].<png|jpg|svg>`, the only names [`store`] creates.
fn is_upload_name(name: &str) -> bool {
    let Some((stem, extension)) = name.split_once('.') else {
        return false;
    };
    let (hash, suffix) = stem.split_once('-').unwrap_or((stem, ""));
    Format::from_extension(extension).is_some()
        && hash.len() == 16
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        && (stem == hash
            || (!suffix.is_empty()
                && suffix.len() <= 3
                && suffix.bytes().all(|byte| byte.is_ascii_digit())))
}

/// `POST /api/projects/{id}/uploads`: the request body is the file itself.
pub(crate) async fn upload(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
    body: Result<Bytes, BytesRejection>,
) -> Result<(StatusCode, Json<UploadedAsset>), ApiError> {
    let project = project_path(&state, &id)?;
    if !tokio::fs::try_exists(&project).await? {
        return Err(project_not_found());
    }
    let body = body.map_err(|rejection| {
        if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
            too_large()
        } else {
            ApiError::bad_request("upload.unreadable", rejection.body_text())
        }
    })?;
    if body.is_empty() {
        return Err(ApiError::bad_request("upload.empty", "the upload is empty"));
    }
    if body.len() > UPLOAD_LIMIT {
        return Err(too_large());
    }

    let size = body.len();
    let directory = upload_dir(&state.project_dir, &id);
    let (format, width, height, name) = tokio::task::spawn_blocking(move || {
        let (format, width, height) = inspect(&body)?;
        let name = store(&directory, &body, format)?;
        Ok::<_, ApiError>((format, width, height, name))
    })
    .await
    .map_err(|error| ApiError::internal(error.to_string()))??;

    Ok((
        StatusCode::CREATED,
        Json(UploadedAsset {
            url: format!("/api/projects/{id}/uploads/{name}"),
            path: format!("{UPLOADS_PREFIX}{name}"),
            format,
            width,
            height,
            bytes: size,
        }),
    ))
}

/// `GET /api/projects/{id}/uploads/{name}`: an uploaded file, for the canvas.
pub(crate) async fn serve(
    State(state): State<Arc<AppState>>,
    UrlPath((id, name)): UrlPath<(String, String)>,
) -> Result<Response, ApiError> {
    validate_project_id(&id)?;
    let format = name
        .rsplit_once('.')
        .and_then(|(_, extension)| Format::from_extension(extension))
        .filter(|_| is_upload_name(&name))
        .ok_or_else(upload_not_found)?;
    let bytes = match tokio::fs::read(upload_dir(&state.project_dir, &id).join(&name)).await {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(upload_not_found()),
        Err(error) => return Err(error.into()),
    };
    let headers = [
        (header::CONTENT_TYPE, format.content_type()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        // An SVG opened directly must not run script or load anything.
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; style-src 'unsafe-inline'; sandbox",
        ),
        // Names are content hashes, so a stored file never changes.
        (
            header::CACHE_CONTROL,
            "private, max-age=31536000, immutable",
        ),
    ];
    Ok((headers, bytes).into_response())
}

fn too_large() -> ApiError {
    ApiError::new(
        StatusCode::PAYLOAD_TOO_LARGE,
        "upload.too_large",
        format!("images may be at most {} MB", UPLOAD_LIMIT / (1024 * 1024)),
    )
}

fn upload_not_found() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        "upload.not_found",
        "upload not found",
    )
}

fn unsupported() -> ApiError {
    ApiError::new(
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "upload.unsupported_type",
        "upload a PNG, JPEG or SVG file",
    )
}

/// Identify the file from its bytes and decode it the way the renderer will.
fn inspect(bytes: &[u8]) -> Result<(Format, f32, f32), ApiError> {
    let format = sniff(bytes).ok_or_else(unsupported)?;
    let size = match format {
        Format::Png | Format::Jpeg => {
            let (width, height) = raster_dimensions(format, bytes).ok_or_else(|| {
                ApiError::bad_request("upload.invalid_image", "the image is damaged or incomplete")
            })?;
            if u64::from(width) * u64::from(height) > MAX_UPLOAD_PIXELS {
                return Err(ApiError::new(
                    StatusCode::PAYLOAD_TOO_LARGE,
                    "upload.too_many_pixels",
                    format!(
                        "the image is {width} × {height} pixels; images may have at most {} megapixels",
                        MAX_UPLOAD_PIXELS / 1_000_000
                    ),
                ));
            }
            print_forge_pdf::inspect_raster_image(bytes).map_err(|error| {
                ApiError::bad_request("upload.invalid_image", invalid_message(&error))
            })?
        }
        Format::Svg => {
            let text = std::str::from_utf8(bytes).map_err(|_| unsupported())?;
            check_svg_content(text)?;
            print_forge_pdf::inspect_svg(text).map_err(|error| {
                ApiError::bad_request("upload.invalid_svg", invalid_message(&error))
            })?
        }
    };
    Ok((format, size.width, size.height))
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
        after.starts_with(|character: char| {
            character.is_whitespace() || matches!(character, '>' | '/')
        })
    })
}

/// Refuse SVG features that reach outside the file: entity declarations, and
/// `href`s (on `<image>`, `<feImage>`, `<use>`, …) that name another file
/// rather than a fragment of this one or an embedded `data:` URI. The SVG
/// parser would otherwise read local files at render time.
fn check_svg_content(text: &str) -> Result<(), ApiError> {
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

/// Write the file under a name derived from its bytes and return that name.
/// Identical bytes reuse the stored file; a hash collision gets a suffix.
fn store(directory: &Path, bytes: &[u8], format: Format) -> Result<String, ApiError> {
    std::fs::create_dir_all(directory)?;
    let hash = fnv1a64(bytes);
    for attempt in 0..1000 {
        let name = if attempt == 0 {
            format!("{hash:016x}.{}", format.extension())
        } else {
            format!("{hash:016x}-{attempt}.{}", format.extension())
        };
        let path = directory.join(&name);
        match std::fs::read(&path) {
            Ok(existing) if existing == bytes => return Ok(name),
            Ok(_) => continue,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                // Write then rename so a crash never leaves a half-written image.
                let temporary = directory.join(format!(".{name}.tmp"));
                std::fs::write(&temporary, bytes)?;
                std::fs::rename(&temporary, &path)?;
                return Ok(name);
            }
            Err(error) => return Err(error.into()),
        }
    }
    Err(ApiError::internal("could not name the upload"))
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::{
        Format, check_svg_content, is_upload_name, jpeg_dimensions, sniff, starts_with_svg_root,
        upload_name,
    };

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
        assert!(!starts_with_svg_root(
            "<!DOCTYPE svg [<!ENTITY a \"b\">]><svg>"
        ));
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
        assert!(
            check_svg_content("<svg><use href = '#mark'/><a href=\"https://x.test\"/></svg>")
                .is_ok()
        );
        assert!(check_svg_content("<svg><feImage href=\"secret.png\"/></svg>").is_err());
        assert!(
            check_svg_content("<svg><image href=\"data:x\" xlink:href=\"/etc/x.png\"/></svg>")
                .is_err()
        );
        assert!(check_svg_content("<!ENTITY x \"y\"><svg/>").is_err());
    }

    #[test]
    fn reads_jpeg_dimensions_from_the_frame_header() {
        let fixture = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/assets/images/layout-fixture.jpg"),
        )
        .unwrap();
        assert_eq!(jpeg_dimensions(&fixture), Some((12, 8)));
        assert_eq!(jpeg_dimensions(&[0xFF, 0xD8, 0xFF]), None);
    }

    #[test]
    fn only_names_the_server_creates_are_upload_paths() {
        assert_eq!(
            upload_name("uploads/0123456789abcdef.png"),
            Some("0123456789abcdef.png")
        );
        assert!(is_upload_name("0123456789abcdef-2.svg"));
        assert!(is_upload_name("0123456789abcdef.jpg"));
        assert!(!is_upload_name("0123456789abcdef.jpeg"));
        assert!(!is_upload_name("0123456789ABCDEF.png"));
        assert!(!is_upload_name("0123456789abcdef-.png"));
        assert!(!is_upload_name("../0123456789abcde.png"));
        assert!(!is_upload_name("0123456789abcdef.png.exe"));
        assert_eq!(upload_name("uploads/sub/0123456789abcdef.png"), None);
        assert_eq!(upload_name("assets/0123456789abcdef.png"), None);
    }
}
