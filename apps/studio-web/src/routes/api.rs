use laravel::http::middleware::LimitBody;
use laravel::prelude::*;

use crate::http::handlers::{checks, health, project_uploads, projects, renders};
use crate::support::uploads::UPLOAD_LIMIT;

/// Largest accepted job or project body (templates plus inline datasets).
pub const BODY_LIMIT: usize = 16 * 1024 * 1024;

/// Room above [`UPLOAD_LIMIT`] so an oversized image reaches the handler and
/// gets the editor's `upload.too_large` error rather than a bare `413`.
const UPLOAD_BODY_LIMIT: usize = UPLOAD_LIMIT + 1024 * 1024;

pub fn routes(route: &mut Router) {
    route.middleware(LimitBody::bytes(BODY_LIMIT)).group(|route| {
        route.get("/health", health::show);

        route.post("/check", checks::store);
        route.post("/render", renders::store);

        route.get("/projects", projects::index);
        route.get("/projects/{id}", projects::show);
        route.put("/projects/{id}", projects::update);
        route.delete("/projects/{id}", projects::destroy);

        route
            .post("/projects/{id}/uploads", project_uploads::store)
            .middleware(LimitBody::bytes(UPLOAD_BODY_LIMIT));
        route.get("/projects/{id}/uploads/{name}", project_uploads::show);
    });
}
