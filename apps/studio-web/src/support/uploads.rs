//! Where uploaded images (logos and photos) live and how they are named.
//!
//! Storage: `projects/<id>/uploads/<hash>.<ext>` on the default disk, deleted
//! with the project. A file is named after a hash of its bytes, so uploading
//! the same logo twice stores it once and a stored name never changes
//! meaning. Templates refer to an upload as `uploads/<hash>.<ext>`; the job's
//! `project` says whose uploads those are.

use laravel::prelude::*;
use laravel::storage::{self, NotFound};

use crate::support::api_error::ApiError;
use crate::support::images::Format;

/// Largest accepted upload.
pub const UPLOAD_LIMIT: usize = 10 * 1024 * 1024;

const UPLOADS_PREFIX: &str = "uploads/";

/// Everything stored for a project on the disk; deleted with the project.
pub fn project_directory(project: &str) -> String {
    format!("projects/{project}")
}

/// Where an upload named `name` is stored on the disk.
pub fn stored_path(project: &str, name: &str) -> String {
    format!("{}/uploads/{name}", project_directory(project))
}

/// How templates refer to an upload named `name`.
pub fn template_path(name: &str) -> String {
    format!("{UPLOADS_PREFIX}{name}")
}

/// Whether a template asset path is in the reserved `uploads/` namespace.
pub fn is_upload_path(source: &str) -> bool {
    source.starts_with(UPLOADS_PREFIX)
}

/// The stored file name an `uploads/` path refers to, when it is one the
/// upload endpoint could have created.
pub fn upload_name(source: &str) -> Option<&str> {
    source.strip_prefix(UPLOADS_PREFIX).filter(|name| is_upload_name(name))
}

/// The format of a stored upload's name, when it is one [`store`] creates.
pub fn format_of(name: &str) -> Option<Format> {
    let (_, extension) = name.rsplit_once('.')?;
    Format::from_extension(extension).filter(|_| is_upload_name(name))
}

/// Store the image under a name derived from its bytes and return that name.
/// Identical bytes reuse the stored file; a hash collision gets a suffix.
pub async fn store(project: &str, bytes: &[u8], format: Format) -> laravel::Result<String> {
    let hash = fnv1a64(bytes);

    for attempt in 0..1000 {
        let name = if attempt == 0 {
            format!("{hash:016x}.{}", format.extension())
        } else {
            format!("{hash:016x}-{attempt}.{}", format.extension())
        };
        let path = stored_path(project, &name);

        match storage::get_with_limit(&path, UPLOAD_LIMIT as u64).await {
            Ok(existing) if existing == bytes => return Ok(name),
            Ok(_) => continue,
            Err(error) if error.is::<NotFound>() => {
                storage::put(&path, bytes.to_vec()).await?;
                return Ok(name);
            }
            Err(error) => return Err(error),
        }
    }

    Err(ApiError::internal("could not name the upload"))
}

pub fn too_large() -> laravel::Error {
    ApiError::with_status(
        StatusCode::PAYLOAD_TOO_LARGE,
        "upload.too_large",
        format!("images may be at most {} MB", UPLOAD_LIMIT / (1024 * 1024)),
    )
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
            || (!suffix.is_empty() && suffix.len() <= 3 && suffix.bytes().all(|byte| byte.is_ascii_digit())))
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::{format_of, is_upload_name, upload_name};
    use crate::support::images::Format;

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

    #[test]
    fn stored_names_carry_their_format() {
        assert_eq!(format_of("0123456789abcdef.svg"), Some(Format::Svg));
        assert_eq!(format_of("0123456789abcdef-3.jpg"), Some(Format::Jpeg));
        assert_eq!(format_of("logos.json"), None);
        assert_eq!(format_of("0123456789abcdef.exe"), None);
    }
}
