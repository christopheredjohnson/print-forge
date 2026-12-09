use laravel::prelude::*;
use laravel::storage::{self, NotFound};
use serde::Serialize;

use crate::http::handlers::projects;
use crate::support::api_error::ApiError;
use crate::support::images::{self, Format};
use crate::support::uploads::{self, UPLOAD_LIMIT};

/// The upload endpoint's response.
#[derive(Debug, Serialize)]
pub struct UploadedAsset {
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

/// `POST /api/projects/{id}/uploads`: the request body is the image itself.
///
/// The bytes decide what the file is (the extension and `Content-Type` are
/// ignored), and the PDF renderer must be able to decode it, so an accepted
/// image never fails to load at render time.
pub async fn store(Params(id): Params<String>, request: Request) -> laravel::Result<(StatusCode, Json<UploadedAsset>)> {
    projects::find(&id).await?;
    let body = request.content().cloned().unwrap_or_default();
    if body.is_empty() {
        return Err(ApiError::bad_request("upload.empty", "the upload is empty"));
    }
    if body.len() > UPLOAD_LIMIT {
        return Err(uploads::too_large());
    }

    let inspected = body.clone();
    let image = tokio::task::spawn_blocking(move || images::inspect(&inspected)).await??;
    let name = uploads::store(&id, &body, image.format).await?;

    let asset = UploadedAsset {
        url: format!("/api/projects/{id}/uploads/{name}"),
        path: uploads::template_path(&name),
        format: image.format,
        width: image.width,
        height: image.height,
        bytes: body.len(),
    };
    Ok((StatusCode::CREATED, Json(asset)))
}

/// `GET /api/projects/{id}/uploads/{name}`: an uploaded image, for the canvas.
pub async fn show(Params((id, name)): Params<(String, String)>) -> laravel::Result<Response> {
    projects::validate_id(&id)?;
    let format = uploads::format_of(&name).ok_or_else(upload_not_found)?;
    let bytes = match storage::get_with_limit(&uploads::stored_path(&id, &name), UPLOAD_LIMIT as u64).await {
        Err(error) if error.is::<NotFound>() => return Err(upload_not_found()),
        bytes => bytes?,
    };

    let headers = [
        ("content-type", format.content_type()),
        ("x-content-type-options", "nosniff"),
        // An SVG opened directly must not run script or load anything...
        (
            "content-security-policy",
            "default-src 'none'; style-src 'unsafe-inline'; sandbox",
        ),
        // Names are content hashes, so a stored file never changes...
        ("cache-control", "private, max-age=31536000, immutable"),
    ];
    Ok((headers, bytes).into_response())
}

fn upload_not_found() -> laravel::Error {
    ApiError::with_status(StatusCode::NOT_FOUND, "upload.not_found", "upload not found")
}
