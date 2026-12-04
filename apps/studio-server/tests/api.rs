use std::{
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use print_forge_studio_server::{StudioConfig, router};
use serde_json::{Value, json};
use tower::ServiceExt;

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn app() -> (Router, PathBuf) {
    let project_dir = std::env::temp_dir().join(format!(
        "print-forge-studio-test-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&project_dir);
    let app = router(StudioConfig {
        asset_dir: examples(),
        project_dir: project_dir.clone(),
        static_dir: None,
    });
    (app, project_dir)
}

async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Vec<u8>, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|value| value.to_str().unwrap().to_owned())
        .unwrap_or_default();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap()
        .to_vec();
    (status, bytes, content_type)
}

fn json_body(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

fn business_card() -> Value {
    let text = std::fs::read_to_string(examples().join("business-card.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn person(first: &str, title: &str) -> Value {
    json!({ "first_name": first, "last_name": "Example", "title": title })
}

#[tokio::test]
async fn reports_health() {
    let (app, _) = app();
    let (status, body, _) = send(&app, Method::GET, "/api/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json_body(&body)["status"], "ok");
}

#[tokio::test]
async fn check_reports_data_problems_and_engine_overflow_per_row() {
    let (app, _) = app();
    let job = json!({
        "template": business_card(),
        "rows": [
            person("Ada", "Engineer"),
            person("Grace", ""),
            person("Margaret", "Rear Admiral and Director of Programming Languages and Compilers"),
        ]
    });
    let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job)).await;
    assert_eq!(status, StatusCode::OK);
    let check = json_body(&body);

    assert_eq!(check["ok"], false);
    assert_eq!(check["rows"].as_array().unwrap().len(), 3);
    assert_eq!(check["rows"][0]["diagnostics"], json!([]));
    assert!(check["rows"][0].get("layout").is_none());

    let codes: Vec<&str> = check["rows"][1]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|diagnostic| diagnostic["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"dataset.empty_required_field"), "{codes:?}");
    assert_eq!(check["rows"][1]["diagnostics"][0]["phase"], "validation");
    assert_eq!(check["rows"][1]["diagnostics"][0]["row_index"], 1);

    let layout = &check["rows"][2]["layout"];
    assert_eq!(layout["code"], "text.overflow");
    assert_eq!(
        layout["element_index"], 1,
        "the title is the second element"
    );
}

#[tokio::test]
async fn check_locates_overflow_inside_a_repeater_item() {
    let (app, _) = app();
    let template = json!({
        "schema_version": 1,
        "name": "Labels",
        "document": { "width": { "value": 8.5, "unit": "inches" }, "height": { "value": 11, "unit": "inches" } },
        "fields": [{ "name": "labels", "field_type": "collection", "required": true }],
        "fonts": [{ "name": "sans", "regular": "assets/fonts/Helvetica.ttf" }],
        "pages": [{ "elements": [{
            "type": "repeater", "source": "labels", "layout": "grid",
            "template": {
                "type": "group",
                "position": { "x": { "value": 0.5, "unit": "inches" }, "y": { "value": 9.5, "unit": "inches" },
                              "width": { "value": 2.75, "unit": "inches" }, "height": { "value": 1, "unit": "inches" } },
                "children": [{
                    "type": "text",
                    "position": { "x": { "value": 0.1, "unit": "inches" }, "y": { "value": 0.5, "unit": "inches" },
                                  "width": { "value": 2.4, "unit": "inches" }, "height": { "value": 0.15, "unit": "inches" } },
                    "value": "{{name}}", "font": "sans", "font_size": { "value": 8, "unit": "points" }
                }]
            }
        }]}]
    });
    let long = "A name long enough to wrap onto a second line inside a narrow label";
    let job = json!({
        "template": template,
        "rows": [{ "labels": [{ "name": "Ada" }, { "name": "Grace" }, { "name": long }] }]
    });
    let (_, body, _) = send(&app, Method::POST, "/api/check", Some(job)).await;
    let layout = &json_body(&body)["rows"][0]["layout"];
    assert_eq!(layout["code"], "text.overflow");
    assert_eq!(layout["item_index"], 2);
    assert_eq!(layout["element_index"], 0);
    assert_eq!(
        layout["element_path"], "pages[0].elements[0].items[2].template.children[0]",
        "the engine names the text element inside the label"
    );
    let message = layout["message"].as_str().unwrap();
    assert!(
        message.starts_with("layout failed: text exceeds"),
        "only the root cause is kept: {message}"
    );
}

#[tokio::test]
async fn renders_a_combined_print_ready_pdf() {
    let (app, _) = app();
    let job = json!({
        "template": business_card(),
        "rows": [person("Ada", "Engineer"), person("Grace", "Admiral")],
        "print_ready": true
    });
    let (status, body, content_type) = send(&app, Method::POST, "/api/render", Some(job)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(content_type, "application/pdf");
    assert!(body.starts_with(b"%PDF"));
}

#[tokio::test]
async fn refuses_to_render_a_job_that_fails_its_check() {
    let (app, _) = app();
    let job = json!({ "template": business_card(), "rows": [person("Ada", "")] });
    let (status, body, _) = send(&app, Method::POST, "/api/render", Some(job)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let body = json_body(&body);
    assert_eq!(body["error"]["code"], "job.invalid");
    assert_eq!(body["check"]["ok"], false);
}

#[tokio::test]
async fn rejects_asset_paths_outside_the_asset_directory() {
    let (app, _) = app();
    let mut template = business_card();
    template["fonts"][0]["regular"] = json!("../Cargo.toml");
    let job = json!({ "template": template, "rows": [person("Ada", "Engineer")] });
    let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json_body(&body)["error"]["code"], "asset.outside_asset_dir");
}

#[tokio::test]
async fn rejects_requests_that_are_not_jobs() {
    let (app, _) = app();
    let (status, body, _) = send(
        &app,
        Method::POST,
        "/api/check",
        Some(json!({ "rows": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json_body(&body)["error"]["code"], "request.invalid");

    let (status, _, _) = send(&app, Method::GET, "/api/nope", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn stores_lists_reads_and_deletes_projects() {
    let (app, project_dir) = app();
    let (status, body, _) = send(&app, Method::GET, "/api/projects", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json_body(&body), json!([]));

    let project = json!({ "project": { "name": "Team cards", "kind": "card", "elements": [] } });
    let (status, body, _) = send(&app, Method::PUT, "/api/projects/abc-123", Some(project)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(json_body(&body)["updated_at"].as_u64().unwrap() > 0);

    let (_, body, _) = send(&app, Method::GET, "/api/projects", None).await;
    let list = json_body(&body);
    assert_eq!(list[0]["id"], "abc-123");
    assert_eq!(list[0]["name"], "Team cards");
    assert_eq!(list[0]["kind"], "card");

    let (status, body, _) = send(&app, Method::GET, "/api/projects/abc-123", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json_body(&body)["project"]["name"], "Team cards");

    let (status, _, _) = send(&app, Method::DELETE, "/api/projects/abc-123", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = send(&app, Method::GET, "/api/projects/abc-123", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _, _) = send(
        &app,
        Method::PUT,
        "/api/projects/..%2Fescape",
        Some(json!({ "project": { "name": "x" } })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _, _) = send(
        &app,
        Method::PUT,
        "/api/projects/nameless",
        Some(json!({ "project": {} })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let _ = std::fs::remove_dir_all(project_dir);
}

#[tokio::test]
async fn template_errors_are_reported_before_any_row_is_processed() {
    let (app, _) = app();
    let mut template = business_card();
    template["name"] = json!("");
    let job = json!({ "template": template, "rows": [person("Ada", "Engineer")] });
    let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job)).await;
    assert_eq!(status, StatusCode::OK);
    let check = json_body(&body);
    assert_eq!(check["ok"], false);
    assert_eq!(check["diagnostics"][0]["code"], "template.empty_name");
    assert_eq!(check["diagnostics"][0]["phase"], "validation");
    assert_eq!(check["rows"][0]["diagnostics"], json!([]));
}

#[tokio::test]
async fn print_ready_checks_run_pdf_preflight() {
    let (app, _) = app();
    let mut template = business_card();
    let text = template
        .to_string()
        .replace("print-forge-sans", "Helvetica");
    template = serde_json::from_str(&text).unwrap();
    template["fonts"] = json!([]);
    let job = |print_ready: bool| json!({ "template": template, "rows": [person("Ada", "Engineer")], "print_ready": print_ready });

    let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job(false))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json_body(&body)["ok"],
        true,
        "built-in fonts are fine for screen PDFs"
    );

    let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job(true))).await;
    assert_eq!(status, StatusCode::OK);
    let check = json_body(&body);
    assert_eq!(check["ok"], false);
    let diagnostic = &check["rows"][0]["diagnostics"][0];
    assert_eq!(diagnostic["phase"], "preflight");
    assert!(
        diagnostic["message"].as_str().unwrap().contains("embedded"),
        "{diagnostic}"
    );

    let (status, _, _) = send(&app, Method::POST, "/api/render", Some(job(true))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn rejects_jobs_without_rows() {
    let (app, _) = app();
    let job = json!({ "template": business_card(), "rows": [] });
    let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json_body(&body)["error"]["code"], "request.no_rows");
}
