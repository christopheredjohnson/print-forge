use laravel::errors::Errors;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::jobs::CheckResponse;

/// An error the editor understands. Every `/api` error renders as
/// `{ "error": { "code", "message" } }`, plus the job's `check` when a render
/// is refused, so the editor can tell problems apart by `code`.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct ApiError {
    code: &'static str,
    message: String,
    check: Option<Box<CheckResponse>>,
}

impl ApiError {
    pub fn with_status(status: StatusCode, code: &'static str, message: impl Into<String>) -> laravel::Error {
        laravel::Error::new(
            status,
            Self {
                code,
                message: message.into(),
                check: None,
            },
        )
    }

    pub fn bad_request(code: &'static str, message: impl Into<String>) -> laravel::Error {
        Self::with_status(StatusCode::BAD_REQUEST, code, message)
    }

    pub fn internal(message: impl Into<String>) -> laravel::Error {
        Self::with_status(StatusCode::INTERNAL_SERVER_ERROR, "internal", message)
    }

    /// A render refused because the job's check found problems.
    pub fn job_invalid(check: CheckResponse) -> laravel::Error {
        laravel::Error::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            Self {
                code: "job.invalid",
                message: "the job has problems that must be fixed before rendering".to_owned(),
                check: Some(Box::new(check)),
            },
        )
    }

    fn body(&self) -> Value {
        let mut body = envelope(self.code, &self.message);
        if let Some(check) = &self.check {
            body["check"] = json!(check);
        }
        body
    }
}

pub fn register(errors: &mut Errors) {
    errors.render(|error: &ApiError, _request, status| Some((status, Json(error.body()))));

    // Errors raised by the framework itself under `/api` (an unknown endpoint,
    // a body over its limit) get the same envelope...
    errors.respond(|response, error, request| {
        if error.is::<ApiError>() || !request.path().starts_with("/api/") {
            return response;
        }

        let status = response.status();
        let code = match status {
            StatusCode::NOT_FOUND => "not_found",
            StatusCode::PAYLOAD_TOO_LARGE if request.path().ends_with("/uploads") => "upload.too_large",
            StatusCode::PAYLOAD_TOO_LARGE => "request.too_large",
            StatusCode::METHOD_NOT_ALLOWED => "method_not_allowed",
            status if status.is_server_error() => "internal",
            _ => "request.invalid",
        };
        let message = if status.is_server_error() {
            "Server Error".to_owned()
        } else {
            error.to_string()
        };

        (status, Json(envelope(code, &message))).into_response()
    });
}

fn envelope(code: &str, message: &str) -> Value {
    json!({ "error": { "code": code, "message": message } })
}
