mod common;

use app::models::Project;
use laravel::testing::prelude::*;

#[laravel::test]
async fn stores_lists_reads_and_deletes_projects(app: Application) {
    app.get("/api/projects").await.assert_ok().assert_exact_json(json!([]));

    let project = json!({ "project": { "name": "Team cards", "kind": "card", "elements": [] } });
    let saved = app.put("/api/projects/abc-123").json(project).await;
    saved
        .assert_ok()
        .assert_json(json!({ "id": "abc-123", "project": { "name": "Team cards" } }));
    assert!(saved.json()["updated_at"].as_i64().unwrap() > 0);

    app.get("/api/projects").await.assert_exact_json(json!([{
        "id": "abc-123",
        "name": "Team cards",
        "kind": "card",
        "updated_at": saved.json()["updated_at"],
    }]));

    app.get("/api/projects/abc-123")
        .await
        .assert_ok()
        .assert_json(json!({ "project": { "name": "Team cards", "elements": [] } }));

    app.delete("/api/projects/abc-123").await.assert_no_content();
    app.get("/api/projects/abc-123")
        .await
        .assert_not_found()
        .assert_json(json!({ "error": { "code": "project.not_found" } }));
}

#[laravel::test]
async fn saving_again_replaces_the_project(app: Application) {
    app.put("/api/projects/cards")
        .json(json!({ "project": { "name": "Draft" } }))
        .await
        .assert_ok();
    app.put("/api/projects/cards")
        .json(json!({ "project": { "name": "Final", "kind": "label" } }))
        .await
        .assert_ok();

    let list = app.get("/api/projects").await;
    list.assert_json_count(1)
        .assert_json(json!([{ "id": "cards", "name": "Final", "kind": "label" }]));
    assert_eq!(Project::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn lists_the_most_recently_saved_project_first(app: Application) {
    app.put("/api/projects/older")
        .json(json!({ "project": { "name": "Older" } }))
        .await
        .assert_ok();
    app.travel(5.minutes());
    app.put("/api/projects/newer")
        .json(json!({ "project": { "name": "Newer" } }))
        .await
        .assert_ok();

    app.get("/api/projects")
        .await
        .assert_json(json!([{ "id": "newer" }, { "id": "older" }]));
}

#[laravel::test]
async fn rejects_bad_project_ids_and_bodies(app: Application) {
    app.put("/api/projects/..%2Fescape")
        .json(json!({ "project": { "name": "x" } }))
        .await
        .assert_bad_request()
        .assert_json(json!({ "error": { "code": "project.invalid_id" } }));

    app.put("/api/projects/nameless")
        .json(json!({ "project": {} }))
        .await
        .assert_bad_request()
        .assert_json(json!({ "error": { "code": "project.invalid" } }));

    app.put("/api/projects/extra")
        .json(json!({ "project": { "name": "x" }, "owner": "someone" }))
        .await
        .assert_bad_request()
        .assert_json(json!({ "error": { "code": "request.invalid" } }));
}
