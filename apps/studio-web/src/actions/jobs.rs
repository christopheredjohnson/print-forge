//! Checking and rendering jobs: a template plus dataset rows, run through
//! `print_forge_application::render` exactly as `print-forge render` would.
//!
//! Template asset paths resolve in one of two places:
//!
//! - `uploads/<file>` names an image uploaded to the job's project (see
//!   [`uploads`]).
//! - Every other relative path (fonts today) resolves against the Studio
//!   asset directory.
//!
//! A job that refers to uploads names its project. Its assets are then
//! collected, from both places, into an [`AssetBundle`] keyed by the
//! template's own paths, so the engine sees one asset base. Jobs without
//! uploads resolve against the asset directory directly.

use std::collections::BTreeSet;
use std::io;
use std::path::{Component, Path};

use laravel::storage::{self, NotFound};
use print_forge_application::{
    self as application, AssetBundle, AssetSource, DatasetSource, DiagnosticPhase, DiagnosticSeverity, JobDiagnostic,
    JobError, MemoryOutputWriter, OutputMode, PdfRenderOptions, RenderOptions, RenderRequest, WarningPolicy,
};
use print_forge_dataset::{DataRow, Dataset};
use print_forge_template::{Element, Template};
use serde::{Deserialize, Serialize};

use crate::config::studio::Studio;
use crate::http::handlers::projects;
use crate::support::api_error::ApiError;
use crate::support::uploads::{self, UPLOAD_LIMIT};

/// Largest number of dataset rows accepted by one check or render request.
pub const MAX_ROWS: usize = 10_000;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub template: Template,
    #[serde(default)]
    rows: Vec<DataRow>,
    #[serde(default)]
    print_ready: bool,
    /// The Studio project whose uploads `uploads/<file>` paths name.
    #[serde(default)]
    project: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Validate, lay out and render every row, but keep no PDF.
    Check,
    /// Produce the combined PDF when every row succeeds.
    Render,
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
    /// `text.overflow` when text doesn't fit its box, otherwise `layout.failed`.
    pub code: String,
    /// The root cause, without the chain of element paths.
    pub message: String,
    /// Innermost failing element, e.g. `pages[0].elements[0].items[8].template.children[1]`.
    pub element_path: String,
    /// Index of the top-level page element (`pages[n].elements[i]`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub element_index: Option<usize>,
    /// Index of the repeater item (`items[i]`) when the failure is inside one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_index: Option<usize>,
}

pub fn parse(body: &[u8]) -> laravel::Result<Job> {
    let job: Job = serde_json::from_slice(body).map_err(|error| {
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
        projects::validate_id(project)?;
    }
    Ok(job)
}

/// Run the job through the same orchestration as `print-forge render`:
/// validate, lay out and render every row, then render the combined PDF.
/// Returns the PDF only when rendering and every row succeeded.
pub async fn run(job: Job, studio: &Studio, mode: Mode) -> laravel::Result<(CheckResponse, Option<Vec<u8>>)> {
    let assets = job_assets(&job, studio).await?;

    tokio::task::spawn_blocking(move || render(&job, assets, mode)).await?
}

fn render(job: &Job, assets: AssetSource, mode: Mode) -> laravel::Result<(CheckResponse, Option<Vec<u8>>)> {
    let dry_run = mode == Mode::Check;
    let dataset = Dataset { rows: job.rows.clone() };
    let bundled = matches!(assets, AssetSource::Bundled(_));
    let request = RenderRequest {
        template: &job.template,
        dataset: DatasetSource::InMemory(&dataset),
        assets,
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
    let (mut diagnostics, succeeded) = match application::render(request, &mut output) {
        Ok(outcome) => {
            let succeeded = outcome.is_success();
            (outcome.diagnostics, succeeded)
        }
        Err(JobError::Validation { diagnostics, .. }) => (diagnostics, false),
        Err(JobError::InvalidRequest { message }) => return Err(ApiError::bad_request("request.invalid", message)),
        Err(error) => return Err(ApiError::internal(error.to_string())),
    };

    if bundled {
        let sources = asset_sources(&job.template);
        for diagnostic in &mut diagnostics {
            diagnostic.message = without_scratch_paths(&diagnostic.message, &sources);
        }
    }
    let check = check_response(job, diagnostics, succeeded);
    let pdf = if check.ok && !dry_run {
        let pdf = output.into_artifacts().into_values().next();
        Some(pdf.ok_or_else(|| ApiError::internal("a successful job produced no PDF"))?)
    } else {
        None
    };
    Ok((check, pdf))
}

/// Group job diagnostics by row and locate layout failures precisely.
fn check_response(job: &Job, diagnostics: Vec<JobDiagnostic>, succeeded: bool) -> CheckResponse {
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
            row.layout = Some(layout_problem(diagnostic));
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

/// Locate a layout failure for the editor from the engine's diagnostic: the
/// innermost failing element (for example one element of one label), the
/// top-level element it belongs to, and the repeater item.
fn layout_problem(diagnostic: JobDiagnostic) -> LayoutProblem {
    let outer = diagnostic.element_path.unwrap_or_default();
    let inner = diagnostic.innermost_element_path.unwrap_or_else(|| outer.clone());
    LayoutProblem {
        message: root_message(&diagnostic.message, &inner),
        element_index: index_after(&outer, "elements["),
        item_index: index_after(&inner, "items["),
        code: diagnostic.code,
        element_path: inner,
    }
}

/// The engine's layout message names every element from the page down to the
/// one that failed (`... element <innermost path>: <cause>`); keep the cause.
fn root_message(message: &str, innermost_path: &str) -> String {
    if innermost_path.is_empty() {
        return message.to_owned();
    }
    message
        .rsplit_once(&format!("{innermost_path}: "))
        .map_or(message, |(_, cause)| cause)
        .to_owned()
}

fn index_after(path: &str, marker: &str) -> Option<usize> {
    let start = path.find(marker)? + marker.len();
    let end = path[start..].find(']')? + start;
    path[start..end].parse().ok()
}

pub fn file_stem(name: &str) -> String {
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
fn check_asset_paths(template: &Template) -> laravel::Result<()> {
    for source in asset_sources(template) {
        if !is_contained(source) {
            return Err(ApiError::bad_request(
                "asset.outside_asset_dir",
                format!("asset path `{source}` must be a relative path inside the Studio asset directory"),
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
async fn job_assets(job: &Job, studio: &Studio) -> laravel::Result<AssetSource> {
    let asset_dir = studio.asset_dir();
    let sources = asset_sources(&job.template);
    if !sources.iter().any(|source| uploads::is_upload_path(source)) {
        return Ok(AssetSource::Directory(asset_dir));
    }
    let Some(project) = &job.project else {
        return Err(ApiError::bad_request(
            "asset.no_project",
            "a job that uses uploaded images must name its Studio `project`",
        ));
    };

    let mut bundle = AssetBundle::new();
    for source in sources.into_iter().collect::<BTreeSet<_>>() {
        // A missing file stays out of the bundle; the engine then reports it
        // against the element that uses it, exactly as for a missing font...
        let bytes = match uploads::upload_name(source) {
            Some(name) => {
                match storage::get_with_limit(&uploads::stored_path(project, name), UPLOAD_LIMIT as u64).await {
                    Ok(bytes) => Some(bytes.to_vec()),
                    Err(error) if error.is::<NotFound>() => None,
                    Err(error) => return Err(error),
                }
            }
            None => match tokio::fs::read(asset_dir.join(source)).await {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.into()),
            },
        };
        if let Some(bytes) = bytes {
            bundle.insert(source, bytes);
        }
    }
    Ok(AssetSource::Bundled(bundle))
}

/// A bundled job's assets live in a temporary directory, and engine messages
/// name files by absolute path. Name them by the template's own path instead,
/// so `/tmp/print-forge-assets-…/uploads/ab.png` reads `uploads/ab.png`.
fn without_scratch_paths(message: &str, sources: &[&str]) -> String {
    let mut message = message.to_owned();
    for source in sources {
        let suffix = format!("/{source}");
        while let Some(end) = message.find(&suffix) {
            let start = message[..end].rfind(char::is_whitespace).map_or(0, |space| space + 1);
            if start == end {
                break;
            }
            message.replace_range(start..=end, "");
        }
    }
    message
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
        Element::Group(group) => group.children.iter().for_each(|child| collect_sources(child, sources)),
        Element::Stack(stack) => stack.children.iter().for_each(|child| collect_sources(child, sources)),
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

#[cfg(test)]
mod tests {
    use super::{file_stem, index_after, is_contained, root_message, without_scratch_paths};

    #[test]
    fn names_bundled_assets_by_their_template_path() {
        let message = "page 0: image /tmp/print-forge-assets-1-2-3/uploads/ab.png resolves to 12.0 DPI";
        assert_eq!(
            without_scratch_paths(message, &["uploads/ab.png", "assets/fonts/x.ttf"]),
            "page 0: image uploads/ab.png resolves to 12.0 DPI"
        );
        assert_eq!(
            without_scratch_paths("uploads/ab.png is fine", &["uploads/ab.png"]),
            "uploads/ab.png is fine"
        );
    }

    #[test]
    fn keeps_only_the_root_cause_of_a_layout_message() {
        let inner = "pages[0].elements[0].items[8].template.children[1]";
        let message = format!(
            "failed to lay out dataset row 0: page 0, element pages[0].elements[0]: element {inner}: layout failed: text exceeds its absolute bounds"
        );
        assert_eq!(
            root_message(&message, inner),
            "layout failed: text exceeds its absolute bounds"
        );
        assert_eq!(root_message("document: no pages", ""), "document: no pages");
    }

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
