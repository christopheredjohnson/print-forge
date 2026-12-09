use laravel::config::Section;
use laravel::prelude::*;

use crate::actions::jobs::{self, CheckResponse};
use crate::config::studio::Studio;

/// `POST /api/check`: the engine's verdict on a job, row by row, without a PDF.
pub async fn store(studio: Section<Studio>, request: Request) -> laravel::Result<Json<CheckResponse>> {
    let job = jobs::parse(request.content().map_or(&[][..], |body| body))?;
    let (check, _) = jobs::run(job, &studio, jobs::Mode::Check).await?;

    Ok(Json(check))
}
