//! HTTP API for Print Forge Studio.
//!
//! Studio's editor runs in the browser; every check that decides whether a job
//! is printable and every PDF it produces goes through
//! `print_forge_application::render`, the same orchestration as
//! `print-forge render`, so the editor can never disagree with the CLI.
//!
//! # Assets
//!
//! Template asset paths resolve in one of two places:
//!
//! - `uploads/<file>` names an image the author uploaded to the job's project
//!   (see [`uploads`]). Uploads live next to the project, in
//!   `<project-dir>/<id>.uploads/`, and are deleted with it.
//! - Every other relative path (fonts today) resolves against `--asset-dir`.
//!
//! A job that refers to uploads names its project. The server then collects
//! every asset the template refers to, from both places, into an
//! [`AssetBundle`] keyed by the template's own paths, so the engine sees one
//! asset base and `check_asset_paths` keeps rejecting anything that could
//! escape either directory. Jobs without uploads resolve against
//! `--asset-dir` directly, as before.

mod uploads;

use std::{
    collections::BTreeSet,
    io,
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path as UrlPath, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{any, get, post},
};
use print_forge_application::{
    self as application, AssetBundle, AssetSource, DatasetSource, DiagnosticPhase,
    DiagnosticSeverity, JobDiagnostic, JobError, MemoryOutputWriter, OutputMode, PdfRenderOptions,
    RenderOptions, RenderRequest, WarningPolicy,
};
use print_forge_dataset::{DataRow, Dataset};
use print_forge_engine::{BasicLayoutEngine, ElementLayoutError, LayoutError, LayoutOptions};
use print_forge_template::{Element, Template};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tower_http::services::{ServeDir, ServeFile};

/// Largest accepted request body (templates plus inline datasets).
pub const BODY_LIMIT: usize = 16 * 1024 * 1024;
/// Largest number of dataset rows accepted by one check or render request.
pub const MAX_ROWS: usize = 10_000;
pub use uploads::{MAX_UPLOAD_PIXELS, UPLOAD_LIMIT};

#[derive(Debug, Clone)]
pub struct StudioConfig {
    /// Directory that template asset paths (fonts, images, SVGs) resolve against.
    pub asset_dir: PathBuf,
    /// Directory where Studio projects are stored as JSON files.
    pub project_dir: PathBuf,
    /// Built editor to serve at `/`; `None` serves the API only.
    pub static_dir: Option<PathBuf>,
}

struct AppState {
    asset_dir: PathBuf,
    project_dir: PathBuf,
}

/// Build the Studio router: the JSON API under `/api`, plus the editor when
/// `static_dir` is configured.
pub fn router(config: StudioConfig) -> Router {
    let state = Arc::new(AppState {
        asset_dir: config.asset_dir,
        project_dir: config.project_dir,
    });
    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/check", post(check))
        .route("/api/render", post(render))
        .route("/api/projects", get(list_projects))
        .route(
            "/api/projects/{id}",
            get(get_project).put(put_project).delete(delete_project),
        )
        .route(
            "/api/projects/{id}/uploads",
            post(uploads::upload).layer(DefaultBodyLimit::max(UPLOAD_LIMIT)),
        )
        .route("/api/projects/{id}/uploads/{name}", get(uploads::serve))
        .route("/api/{*rest}", any(api_not_found))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .with_state(state);

    match config.static_dir {
        Some(dir) => {
            let index = dir.join("index.html");
            app.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)))
        }
        None => app,
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
    check: Option<CheckResponse>,
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    error: ErrorDetail<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    check: Option<&'a CheckResponse>,
}

#[derive(Serialize)]
struct ErrorDetail<'a> {
    code: &'a str,
    message: &'a str,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            check: None,
        }
    }

    fn bad_request(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, message)
    }

    fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", message)
    }
}

impl From<io::Error> for ApiError {
    fn from(error: io::Error) -> Self {
        Self::internal(format!("storage error: {error}"))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ErrorBody {
            error: ErrorDetail {
                code: self.code,
                message: &self.message,
            },
            check: self.check.as_ref(),
        };
        (self.status, Json(body)).into_response()
    }
}

async fn api_not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "not_found", "no such API endpoint")
}

async fn health() -> Json<Value> {
    Json(serde_json::json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION") }))
}

// ---------------------------------------------------------------------------
// Jobs: check and render
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct JobRequest {
    template: Template,
    #[serde(default)]
    rows: Vec<DataRow>,
    #[serde(default)]
    print_ready: bool,
    /// The Studio project whose uploads `uploads/<file>` paths name.
    #[serde(default)]
    project: Option<String>,
}

/// Engine verdict for a job, as produced by `print_forge_application::render`:
/// job-level diagnostics plus, for every row, its validation, preflight and
/// rendering diagnostics and any layout failure.
#[derive(Debug, Serialize)]
pub struct CheckResponse {
    pub ok: bool,
    /// Diagnostics that belong to the template or the whole job, not one row.
    pub diagnostics: Vec<JobDiagnostic>,
    pub rows: Vec<RowCheck>,
}

#[derive(Debug, Serialize)]
pub struct RowCheck {
    pub row_index: usize,
    /// Non-layout diagnostics for this row (validation, preflight, rendering).
    pub diagnostics: Vec<JobDiagnostic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<LayoutProblem>,
}

/// The innermost element that failed layout, located so the editor can point at it.
#[derive(Debug, Serialize)]
pub struct LayoutProblem {
    pub code: &'static str,
    pub message: String,
    pub element_path: String,
    /// Index of the top-level page element (`pages[n].elements[i]`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element_index: Option<usize>,
    /// Index of the repeater item (`items[i]`) when the failure is inside one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_index: Option<usize>,
}

fn parse_job(body: &[u8]) -> Result<JobRequest, ApiError> {
    let job: JobRequest = serde_json::from_slice(body).map_err(|error| {
        ApiError::bad_request(
            "request.invalid",
            format!("request is not a valid Print Forge job: {error}"),
        )
    })?;
    if job.rows.is_empty() {
        return Err(ApiError::bad_request(
            "request.no_rows",
            "a job needs at least one row; send `[{}]` for a template without data",
        ));
    }
    if job.rows.len() > MAX_ROWS {
        return Err(ApiError::bad_request(
            "request.too_many_rows",
            format!("a job may contain at most {MAX_ROWS} rows"),
        ));
    }
    check_asset_paths(&job.template)?;
    if let Some(project) = &job.project {
        validate_project_id(project)?;
    }
    Ok(job)
}

async fn check(
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Result<Json<CheckResponse>, ApiError> {
    let job = parse_job(&body)?;
    let (response, _) = tokio::task::spawn_blocking(move || run_job(&job, &state, true))
        .await
        .map_err(|error| ApiError::internal(error.to_string()))??;
    Ok(Json(response))
}

async fn render(State(state): State<Arc<AppState>>, body: Bytes) -> Result<Response, ApiError> {
    let job = parse_job(&body)?;
    let name = file_stem(&job.template.name);
    let (check, pdf) = tokio::task::spawn_blocking(move || run_job(&job, &state, false))
        .await
        .map_err(|error| ApiError::internal(error.to_string()))??;
    let Some(pdf) = pdf else {
        return Err(ApiError {
            check: Some(check),
            ..ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "job.invalid",
                "the job has problems that must be fixed before rendering",
            )
        });
    };
    let headers = [
        (header::CONTENT_TYPE, "application/pdf".to_owned()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}.pdf\""),
        ),
    ];
    Ok((headers, pdf).into_response())
}

/// Run the job through the same orchestration as `print-forge render`:
/// validate, lay out and render every row, then render the combined PDF.
/// A dry run (the check) does all of that but keeps no bytes. Returns the PDF
/// only when every row succeeded.
fn run_job(
    job: &JobRequest,
    state: &AppState,
    dry_run: bool,
) -> Result<(CheckResponse, Option<Vec<u8>>), ApiError> {
    let asset_dir = state.asset_dir.as_path();
    let dataset = Dataset {
        rows: job.rows.clone(),
    };
    let request = RenderRequest {
        template: &job.template,
        dataset: DatasetSource::InMemory(&dataset),
        assets: job_assets(job, state)?,
        options: RenderOptions {
            output_mode: OutputMode::Combined,
            continue_on_error: true,
            dry_run,
            pdf: if job.print_ready {
                PdfRenderOptions::print_ready()
            } else {
                PdfRenderOptions::default()
            },
            warnings: WarningPolicy::Allow,
            ..RenderOptions::default()
        },
    };
    let mut output = MemoryOutputWriter::default();
    let (diagnostics, succeeded) = match application::render(request, &mut output) {
        Ok(outcome) => {
            let succeeded = outcome.is_success();
            (outcome.diagnostics, succeeded)
        }
        Err(JobError::Validation { diagnostics, .. }) => (diagnostics, false),
        Err(JobError::InvalidRequest { message }) => {
            return Err(ApiError::bad_request("request.invalid", message));
        }
        Err(error) => return Err(ApiError::internal(error.to_string())),
    };

    let check = check_response(job, asset_dir, diagnostics, succeeded);
    let pdf = if check.ok && !dry_run {
        let pdf = output.into_artifacts().into_values().next();
        Some(pdf.ok_or_else(|| ApiError::internal("a successful job produced no PDF"))?)
    } else {
        None
    };
    Ok((check, pdf))
}

/// Group job diagnostics by row and locate layout failures precisely.
fn check_response(
    job: &JobRequest,
    asset_dir: &Path,
    diagnostics: Vec<JobDiagnostic>,
    succeeded: bool,
) -> CheckResponse {
    let mut rows: Vec<RowCheck> = (0..job.rows.len())
        .map(|row_index| RowCheck {
            row_index,
            diagnostics: Vec::new(),
            layout: None,
        })
        .collect();
    let mut job_diagnostics = Vec::new();
    let mut has_errors = false;
    for diagnostic in diagnostics {
        has_errors |= diagnostic.severity == DiagnosticSeverity::Error;
        let Some(row) = diagnostic.row_index.and_then(|index| rows.get_mut(index)) else {
            job_diagnostics.push(diagnostic);
            continue;
        };
        if diagnostic.phase == DiagnosticPhase::Layout {
            row.layout = Some(
                locate_layout_failure(job, asset_dir, row.row_index)
                    .unwrap_or_else(|| layout_problem_from(&diagnostic)),
            );
        } else {
            row.diagnostics.push(diagnostic);
        }
    }
    CheckResponse {
        ok: succeeded && !has_errors,
        diagnostics: job_diagnostics,
        rows,
    }
}

/// The application crate reports a layout failure as text. Lay the failed row
/// out again to recover the innermost element (for example the repeater item)
/// so the editor can point at the right label and element.
fn locate_layout_failure(
    job: &JobRequest,
    asset_dir: &Path,
    row_index: usize,
) -> Option<LayoutProblem> {
    let options = LayoutOptions {
        asset_base: asset_dir.to_owned(),
    };
    BasicLayoutEngine
        .layout_with_options(&job.template, &job.rows[row_index], &options)
        .err()
        .map(|error| layout_problem(&error))
}

fn layout_problem_from(diagnostic: &JobDiagnostic) -> LayoutProblem {
    let path = diagnostic.element_path.clone().unwrap_or_default();
    LayoutProblem {
        code: "layout.invalid",
        message: diagnostic.message.clone(),
        element_index: index_after(&path, "elements["),
        item_index: index_after(&path, "items["),
        element_path: path,
    }
}

fn layout_problem(error: &LayoutError) -> LayoutProblem {
    match error {
        LayoutError::Document { message } => LayoutProblem {
            code: "layout.document",
            message: message.clone(),
            element_path: String::new(),
            element_index: None,
            item_index: None,
        },
        LayoutError::Element {
            element_path,
            source,
            ..
        } => {
            let mut path = element_path.as_str();
            let mut cause = source;
            while let ElementLayoutError::Nested {
                element_path,
                source,
            } = cause
            {
                path = element_path;
                cause = source.as_ref();
            }
            LayoutProblem {
                code: layout_code(cause),
                message: cause.to_string(),
                element_path: path.to_owned(),
                element_index: index_after(path, "elements["),
                item_index: index_after(path, "items["),
            }
        }
    }
}

fn layout_code(error: &ElementLayoutError) -> &'static str {
    match error {
        ElementLayoutError::TextOverflow(_) => "text.overflow",
        ElementLayoutError::InvalidLayout(_) | ElementLayoutError::Nested { .. } => {
            "layout.invalid"
        }
        ElementLayoutError::MissingVariable(_) => "layout.missing_variable",
        ElementLayoutError::InvalidTemplate(_) => "layout.invalid_template",
        ElementLayoutError::UnsupportedElement(_) | ElementLayoutError::UnsupportedFeature(_) => {
            "layout.unsupported"
        }
    }
}

fn index_after(path: &str, marker: &str) -> Option<usize> {
    let start = path.find(marker)? + marker.len();
    let end = path[start..].find(']')? + start;
    path[start..end].parse().ok()
}

fn file_stem(name: &str) -> String {
    let mut stem = String::new();
    for character in name.chars() {
        if character.is_ascii_alphanumeric() {
            stem.push(character.to_ascii_lowercase());
        } else if !stem.ends_with('-') && !stem.is_empty() {
            stem.push('-');
        }
    }
    let stem = stem.trim_end_matches('-');
    if stem.is_empty() {
        "print-forge".to_owned()
    } else {
        stem.to_owned()
    }
}

/// Reject asset paths that could read outside the asset directory, and
/// `uploads/` paths that do not name a file the upload endpoint could create.
fn check_asset_paths(template: &Template) -> Result<(), ApiError> {
    for source in asset_sources(template) {
        if !is_contained(source) {
            return Err(ApiError::bad_request(
                "asset.outside_asset_dir",
                format!(
                    "asset path `{source}` must be a relative path inside the Studio asset directory"
                ),
            ));
        }
        if uploads::is_upload_path(source) && uploads::upload_name(source).is_none() {
            return Err(ApiError::bad_request(
                "asset.invalid_upload",
                format!("`{source}` is not a Studio upload; upload the image again"),
            ));
        }
    }
    Ok(())
}

/// Where the engine finds this job's assets. See the module docs.
fn job_assets(job: &JobRequest, state: &AppState) -> Result<AssetSource, ApiError> {
    let sources = asset_sources(&job.template);
    if !sources.iter().any(|source| uploads::is_upload_path(source)) {
        return Ok(AssetSource::Directory(state.asset_dir.clone()));
    }
    let Some(project) = &job.project else {
        return Err(ApiError::bad_request(
            "asset.no_project",
            "a job that uses uploaded images must name its Studio `project`",
        ));
    };
    let upload_dir = uploads::upload_dir(&state.project_dir, project);
    let mut bundle = AssetBundle::new();
    for source in sources.into_iter().collect::<BTreeSet<_>>() {
        let path = match uploads::upload_name(source) {
            Some(name) => upload_dir.join(name),
            None => state.asset_dir.join(source),
        };
        // A missing file stays out of the bundle; the engine then reports it
        // against the element that uses it, exactly as for a missing font.
        match std::fs::read(&path) {
            Ok(bytes) => bundle.insert(source, bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(AssetSource::Bundled(bundle))
}

/// Every asset path a template refers to: fonts, images and SVGs.
fn asset_sources(template: &Template) -> Vec<&str> {
    let mut sources: Vec<&str> = Vec::new();
    for font in &template.fonts {
        sources.push(&font.regular);
        sources.extend(
            [&font.bold, &font.italic, &font.bold_italic]
                .into_iter()
                .flatten()
                .map(String::as_str),
        );
    }
    for page in &template.pages {
        for element in page.header.iter().chain(&page.footer).chain(&page.elements) {
            collect_sources(element, &mut sources);
        }
    }
    sources
}

fn collect_sources<'a>(element: &'a Element, sources: &mut Vec<&'a str>) {
    match element {
        Element::Image(image) => sources.push(&image.source),
        Element::Svg(svg) => sources.push(&svg.source),
        Element::Group(group) => group
            .children
            .iter()
            .for_each(|child| collect_sources(child, sources)),
        Element::Stack(stack) => stack
            .children
            .iter()
            .for_each(|child| collect_sources(child, sources)),
        Element::Repeater(repeater) => collect_sources(&repeater.template, sources),
        Element::Text(_)
        | Element::Rectangle(_)
        | Element::Line(_)
        | Element::QrCode(_)
        | Element::Barcode(_)
        | Element::Table(_)
        | Element::PageBreak => {}
    }
}

fn is_contained(source: &str) -> bool {
    !source.is_empty()
        && Path::new(source)
            .components()
            .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
}

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

/// A Studio project as stored on disk. The project body is owned by the
/// editor; the server only requires it to be an object with a `name`.
#[derive(Debug, Serialize, Deserialize)]
struct StoredProject {
    id: String,
    updated_at: u64,
    project: Value,
}

#[derive(Debug, Serialize)]
struct ProjectSummary {
    id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    updated_at: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PutProject {
    project: Value,
}

fn validate_project_id(id: &str) -> Result<(), ApiError> {
    let valid = !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-');
    if valid {
        Ok(())
    } else {
        Err(ApiError::bad_request(
            "project.invalid_id",
            "project ids use 1-64 ASCII letters, digits, or hyphens",
        ))
    }
}

fn project_path(state: &AppState, id: &str) -> Result<PathBuf, ApiError> {
    validate_project_id(id)?;
    Ok(state.project_dir.join(format!("{id}.json")))
}

async fn list_projects(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<ProjectSummary>>, ApiError> {
    let mut entries = match tokio::fs::read_dir(&state.project_dir).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Json(Vec::new())),
        Err(error) => return Err(error.into()),
    };
    let mut projects = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        let Ok(bytes) = tokio::fs::read(&path).await else {
            continue;
        };
        let Ok(stored) = serde_json::from_slice::<StoredProject>(&bytes) else {
            continue;
        };
        let text = |key: &str| {
            stored
                .project
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        projects.push(ProjectSummary {
            name: text("name").unwrap_or_else(|| "Untitled".to_owned()),
            kind: text("kind"),
            id: stored.id,
            updated_at: stored.updated_at,
        });
    }
    projects.sort_by_key(|project| std::cmp::Reverse(project.updated_at));
    Ok(Json(projects))
}

async fn get_project(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
) -> Result<Response, ApiError> {
    let path = project_path(&state, &id)?;
    match tokio::fs::read(&path).await {
        Ok(bytes) => Ok(([(header::CONTENT_TYPE, "application/json")], bytes).into_response()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(project_not_found()),
        Err(error) => Err(error.into()),
    }
}

async fn put_project(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
    body: Bytes,
) -> Result<Json<StoredProject>, ApiError> {
    let path = project_path(&state, &id)?;
    let request: PutProject = serde_json::from_slice(&body).map_err(|error| {
        ApiError::bad_request("request.invalid", format!("invalid project body: {error}"))
    })?;
    if request
        .project
        .get("name")
        .and_then(Value::as_str)
        .is_none()
    {
        return Err(ApiError::bad_request(
            "project.invalid",
            "a project must be an object with a string `name`",
        ));
    }
    let stored = StoredProject {
        id,
        updated_at: now_millis(),
        project: request.project,
    };
    let bytes = serde_json::to_vec_pretty(&stored)
        .map_err(|error| ApiError::internal(error.to_string()))?;
    tokio::fs::create_dir_all(&state.project_dir).await?;
    // Write then rename so a crash never leaves a half-written project.
    let temporary = path.with_extension("json.tmp");
    tokio::fs::write(&temporary, bytes).await?;
    tokio::fs::rename(&temporary, &path).await?;
    Ok(Json(stored))
}

async fn delete_project(
    State(state): State<Arc<AppState>>,
    UrlPath(id): UrlPath<String>,
) -> Result<StatusCode, ApiError> {
    let path = project_path(&state, &id)?;
    match tokio::fs::remove_file(&path).await {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(project_not_found()),
        Err(error) => return Err(error.into()),
    }
    match tokio::fs::remove_dir_all(uploads::upload_dir(&state.project_dir, &id)).await {
        Ok(()) => Ok(StatusCode::NO_CONTENT),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(StatusCode::NO_CONTENT),
        Err(error) => Err(error.into()),
    }
}

fn project_not_found() -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        "project.not_found",
        "project not found",
    )
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::{file_stem, index_after, is_contained};

    #[test]
    fn locates_element_and_repeater_item_indices() {
        let path = "pages[0].elements[2].items[8].template";
        assert_eq!(index_after(path, "elements["), Some(2));
        assert_eq!(index_after(path, "items["), Some(8));
        assert_eq!(index_after("pages[0].header[1]", "elements["), None);
    }

    #[test]
    fn only_relative_paths_inside_the_asset_dir_are_allowed() {
        assert!(is_contained("assets/fonts/Helvetica.ttf"));
        assert!(is_contained("./logo.png"));
        assert!(!is_contained("../secrets.txt"));
        assert!(!is_contained("assets/../../etc/passwd"));
        assert!(!is_contained("/etc/passwd"));
        assert!(!is_contained(""));
    }

    #[test]
    fn derives_safe_download_names() {
        assert_eq!(file_stem("Team Business Cards!"), "team-business-cards");
        assert_eq!(file_stem("../.."), "print-forge");
    }
}
