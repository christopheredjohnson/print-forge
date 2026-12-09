use std::path::{Path, PathBuf};

use laravel::console::{Console, command};
use laravel::model::create;
use laravel::storage;
use laravel::time::Timestamp;
use serde::Deserialize;
use serde_json::Value;

use crate::models::Project;
use crate::support::uploads;

/// A project as the previous Studio server stored it: `<dir>/<id>.json`, with
/// its uploads in `<dir>/<id>.uploads/`.
#[derive(Deserialize)]
struct StoredProject {
    id: String,
    updated_at: i64,
    project: Value,
}

/// Import projects and their uploaded images saved by the previous Studio server.
#[command("studio:import")]
pub async fn import(
    /// The old server's project directory (its `--project-dir`).
    #[arg(default_value = "../../output/studio-projects")]
    directory: PathBuf,
    console: &mut Console,
) -> laravel::Result<u8> {
    let mut entries = match tokio::fs::read_dir(&directory).await {
        Ok(entries) => entries,
        Err(error) => {
            console.error(format!("Can't read {}: {error}", directory.display()));
            return Ok(1);
        }
    };

    let (mut imported, mut skipped) = (0, 0);
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        let Ok(stored) = serde_json::from_slice::<StoredProject>(&tokio::fs::read(&path).await?) else {
            console.warn(format!("Skipped {}: not a Studio project.", path.display()));
            skipped += 1;
            continue;
        };
        if !Project::is_valid_id(&stored.id) || Project::find(stored.id.clone()).await?.is_some() {
            console.warn(format!("Skipped `{}`: invalid id, or already imported.", stored.id));
            skipped += 1;
            continue;
        }

        let images = import_uploads(&directory.join(format!("{}.uploads", stored.id)), &stored.id).await?;
        let text = |key: &str| stored.project.get(key).and_then(Value::as_str).map(str::to_owned);
        let name = text("name").unwrap_or_else(|| "Untitled".to_owned());
        let kind = text("kind");
        let saved_at = Timestamp::from_millisecond(stored.updated_at)?;
        create!(Project {
            id: &stored.id,
            name,
            kind,
            document: stored.project,
            created_at: saved_at,
            updated_at: saved_at,
        })
        .await?;

        console.info(format!("Imported `{}` with {images} uploaded images.", stored.id));
        imported += 1;
    }

    console.success(format!("Imported {imported} projects, skipped {skipped}."));
    Ok(0)
}

async fn import_uploads(directory: &Path, project: &str) -> laravel::Result<usize> {
    let mut entries = match tokio::fs::read_dir(directory).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error.into()),
    };

    let mut count = 0;
    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if uploads::format_of(&name).is_none() {
            continue;
        }
        storage::put(
            &uploads::stored_path(project, &name),
            tokio::fs::read(entry.path()).await?,
        )
        .await?;
        count += 1;
    }
    Ok(count)
}
