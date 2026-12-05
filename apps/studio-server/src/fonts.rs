//! Font files for the editor's `@font-face` rules.
//!
//! `GET /api/fonts/{family}/{file}` serves `<asset-dir>/assets/fonts/{family}/{file}`,
//! the same file a template's `assets/fonts/{family}/{file}` path embeds in the
//! PDF, so the canvas measures and draws text with the font the engine uses.
//! Only TrueType and OpenType files with plain names are served.

use std::{io, sync::Arc};

use axum::{
    extract::{Path as UrlPath, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};

use crate::{ApiError, AppState};

/// Where catalog fonts live, relative to the asset directory.
pub(crate) const FONT_DIR: &str = "assets/fonts";

pub(crate) async fn serve(
    State(state): State<Arc<AppState>>,
    UrlPath((family, file)): UrlPath<(String, String)>,
) -> Result<Response, ApiError> {
    let content_type = font_content_type(&file)
        .filter(|_| is_plain_name(&family) && is_plain_name(&file))
        .ok_or_else(font_not_found)?;
    let path = state.asset_dir.join(FONT_DIR).join(&family).join(&file);
    let bytes = match tokio::fs::read(path).await {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(font_not_found()),
        Err(error) => return Err(error.into()),
    };
    let headers = [
        (header::CONTENT_TYPE, content_type),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        // Paths are not content-addressed; a replaced font shows up within the hour.
        (header::CACHE_CONTROL, "private, max-age=3600"),
    ];
    Ok((headers, bytes).into_response())
}

fn font_content_type(file: &str) -> Option<&'static str> {
    match file.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "ttf" => Some("font/ttf"),
        "otf" => Some("font/otf"),
        _ => None,
    }
}

/// ASCII letters, digits, `-`, `_` and `.`, not starting with a dot: no
/// separators, no `..`, no hidden files.
fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn font_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "font.not_found", "font not found")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_only_plain_font_file_names() {
        assert_eq!(
            font_content_type("PT_Sans-Web-Regular.ttf"),
            Some("font/ttf")
        );
        assert_eq!(font_content_type("Face.OTF"), Some("font/otf"));
        assert_eq!(font_content_type("OFL.txt"), None);
        assert!(is_plain_name("pt-sans"));
        assert!(!is_plain_name(".."));
        assert!(!is_plain_name(".hidden.ttf"));
        assert!(!is_plain_name("a/b.ttf"));
        assert!(!is_plain_name("a\\b.ttf"));
        assert!(!is_plain_name(""));
    }
}
