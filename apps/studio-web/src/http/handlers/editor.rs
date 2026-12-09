use laravel::prelude::*;

/// The editor is a single-page app: every page it routes to is its `index.html`,
/// built into `public/` by `npm run build` in `apps/studio`.
pub async fn show() -> laravel::Result<Response> {
    let index = laravel::config().app.public_path("index.html");

    match tokio::fs::read(&index).await {
        Ok(html) => Ok(([("content-type", "text/html; charset=utf-8")], html).into_response()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok((
            StatusCode::NOT_FOUND,
            "The Studio editor isn't built yet: run `npm run build` in apps/studio.",
        )
            .into_response()),
        Err(error) => Err(error.into()),
    }
}
