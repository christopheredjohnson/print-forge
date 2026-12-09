mod common;

use common::fixture;
use laravel::storage;
use laravel::testing::prelude::*;

#[laravel::test]
async fn imports_projects_and_uploads_from_the_previous_server(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let directory = std::env::temp_dir().join(format!("print-forge-import-{}", std::process::id()));
    let uploads = directory.join("cards.uploads");
    std::fs::create_dir_all(&uploads)?;
    std::fs::write(
        directory.join("cards.json"),
        json!({ "id": "cards", "updated_at": 1_700_000_000_000_i64, "project": { "name": "Team cards", "kind": "card" } })
            .to_string(),
    )?;
    std::fs::write(
        uploads.join("0123456789abcdef.png"),
        fixture("assets/images/layout-fixture.png"),
    )?;
    std::fs::write(uploads.join(".0123456789abcdef.png.tmp"), b"partial")?;
    std::fs::write(directory.join("notes.txt"), b"not a project")?;
    let command = format!("studio:import {}", directory.display());

    app.command(&command)
        .await
        .assert_successful()
        .assert_error_output_contains("Imported 1 projects, skipped 0.");

    app.get("/api/projects").await.assert_exact_json(json!([{
        "id": "cards",
        "name": "Team cards",
        "kind": "card",
        "updated_at": 1_700_000_000_000_i64,
    }]));
    disk.assert_contents(
        "projects/cards/uploads/0123456789abcdef.png",
        fixture("assets/images/layout-fixture.png"),
    )
    .await;
    disk.assert_missing("projects/cards/uploads/.0123456789abcdef.png.tmp")
        .await;

    app.command(&command)
        .await
        .assert_successful()
        .assert_error_output_contains("Imported 0 projects, skipped 1.");

    std::fs::remove_dir_all(directory)?;
    Ok(())
}
