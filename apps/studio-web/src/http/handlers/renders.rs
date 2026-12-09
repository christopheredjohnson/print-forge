use laravel::config::Section;
use laravel::prelude::*;

use crate::actions::jobs::{self, Mode};
use crate::config::studio::Studio;
use crate::support::api_error::ApiError;

/// `POST /api/render`: the job's combined PDF, or its check when it isn't printable.
pub async fn store(studio: Section<Studio>, request: Request) -> laravel::Result<Response> {
    let job = jobs::parse(request.content().map_or(&[][..], |body| body))?;
    let name = jobs::file_stem(&job.template.name);
    let (check, pdf) = jobs::run(job, &studio, Mode::Render).await?;

    let Some(pdf) = pdf else {
        return Err(ApiError::job_invalid(check));
    };

    let disposition = format!("attachment; filename=\"{name}.pdf\"");
    Ok((
        [
            ("content-type", "application/pdf".to_owned()),
            ("content-disposition", disposition),
        ],
        pdf,
    )
        .into_response())
}
