use laravel::model::create;
use laravel::prelude::*;
use laravel::storage;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::Project;
use crate::support::api_error::ApiError;
use crate::support::uploads;

#[derive(Debug, Serialize)]
pub struct ProjectSummary {
    id: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    updated_at: i64,
}

#[derive(Debug, Serialize)]
pub struct StoredProject {
    id: String,
    updated_at: i64,
    project: Value,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectBody {
    project: Value,
}

/// `GET /api/projects`: every project, most recently saved first.
pub async fn index() -> laravel::Result<Json<Vec<ProjectSummary>>> {
    let projects = Project::query()
        .order_by(Project::updated_at.desc())
        .order_by(Project::id)
        .get()
        .await?;

    Ok(Json(projects.into_iter().map(ProjectSummary::from).collect()))
}

/// `GET /api/projects/{id}`
pub async fn show(Params(id): Params<String>) -> laravel::Result<Json<StoredProject>> {
    let project = find(&id).await?;

    Ok(Json(StoredProject::from(project)))
}

/// `PUT /api/projects/{id}`: create or replace a project.
pub async fn update(Params(id): Params<String>, request: Request) -> laravel::Result<Json<StoredProject>> {
    validate_id(&id)?;
    let body: ProjectBody = serde_json::from_slice(request.content().map_or(&[][..], |body| body))
        .map_err(|error| ApiError::bad_request("request.invalid", format!("invalid project body: {error}")))?;
    let text = |key: &str| body.project.get(key).and_then(Value::as_str).map(str::to_owned);
    let Some(name) = text("name") else {
        return Err(ApiError::bad_request(
            "project.invalid",
            "a project must be an object with a string `name`",
        ));
    };
    let kind = text("kind");

    let project = Project::update_or_create(
        Project::id.eq(&id),
        create!(Project {
            name,
            kind,
            document: body.project,
            ..
        }),
    )
    .await?;

    Ok(Json(StoredProject::from(project)))
}

/// `DELETE /api/projects/{id}`: the project and every image uploaded to it.
pub async fn destroy(Params(id): Params<String>) -> laravel::Result<StatusCode> {
    let project = find(&id).await?;

    project.delete().await?;
    storage::delete_directory(&uploads::project_directory(&id)).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// The stored project with this id, or the editor's `project.not_found`.
pub async fn find(id: &str) -> laravel::Result<Project> {
    validate_id(id)?;

    Project::find(id.to_owned()).await?.ok_or_else(project_not_found)
}

pub fn validate_id(id: &str) -> laravel::Result<()> {
    if Project::is_valid_id(id) {
        return Ok(());
    }

    Err(ApiError::bad_request(
        "project.invalid_id",
        "project ids use 1-64 ASCII letters, digits, or hyphens",
    ))
}

fn project_not_found() -> laravel::Error {
    ApiError::with_status(StatusCode::NOT_FOUND, "project.not_found", "project not found")
}

impl From<Project> for ProjectSummary {
    fn from(project: Project) -> Self {
        Self {
            updated_at: project.updated_at_millis(),
            id: project.id,
            name: project.name,
            kind: project.kind,
        }
    }
}

impl From<Project> for StoredProject {
    fn from(project: Project) -> Self {
        Self {
            updated_at: project.updated_at_millis(),
            id: project.id,
            project: project.document,
        }
    }
}
