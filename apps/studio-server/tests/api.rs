use std::{
    collections::BTreeSet,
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
        "fonts": [{ "name": "sans", "regular": "assets/fonts/liberation-sans/LiberationSans-Regular.ttf" }],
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

// ---------------------------------------------------------------------------
// Uploaded images
// ---------------------------------------------------------------------------

fn fixture(path: &str) -> Vec<u8> {
    std::fs::read(examples().join(path)).unwrap()
}

async fn send_bytes(app: &Router, uri: &str, bytes: Vec<u8>) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(Method::POST)
        .uri(uri)
        // The server ignores this; the bytes decide the type.
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .body(Body::from(bytes))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

/// A project to upload into; uploads need the project to exist.
async fn project_with_uploads(app: &Router, id: &str) {
    let project = json!({ "project": { "name": "Logo cards", "kind": "card" } });
    let (status, _, _) = send(
        app,
        Method::PUT,
        &format!("/api/projects/{id}"),
        Some(project),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

fn inches(value: f64) -> Value {
    json!({ "value": value, "unit": "inches" })
}

/// The example business card with a logo in its top-left corner.
fn card_with_logo(kind: &str, source: &str, size: f64) -> Value {
    let mut template = business_card();
    template["pages"][0]["elements"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "type": kind,
            "position": { "x": inches(0.25), "y": inches(1.5), "width": inches(size), "height": inches(size) },
            "source": source,
            "fit": "contain"
        }));
    template
}

#[tokio::test]
async fn uploads_png_jpeg_and_svg_identified_by_their_bytes() {
    let (app, project_dir) = app();
    project_with_uploads(&app, "logos").await;

    let (status, png) = send_bytes(
        &app,
        "/api/projects/logos/uploads",
        fixture("assets/images/layout-fixture.png"),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{png}");
    assert_eq!(png["format"], "png");
    assert_eq!(
        (png["width"].as_f64(), png["height"].as_f64()),
        (Some(12.0), Some(8.0))
    );
    let path = png["path"].as_str().unwrap();
    assert!(
        path.starts_with("uploads/") && path.ends_with(".png"),
        "{path}"
    );
    let stored = project_dir
        .join("logos.uploads")
        .join(path.trim_start_matches("uploads/"));
    assert_eq!(
        std::fs::read(&stored).unwrap(),
        fixture("assets/images/layout-fixture.png")
    );

    let (status, again) = send_bytes(
        &app,
        "/api/projects/logos/uploads",
        fixture("assets/images/layout-fixture.png"),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(again["path"], png["path"], "the same bytes are stored once");

    let (status, jpeg) = send_bytes(
        &app,
        "/api/projects/logos/uploads",
        fixture("assets/images/layout-fixture.jpg"),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{jpeg}");
    assert_eq!(jpeg["format"], "jpeg");
    assert!(jpeg["path"].as_str().unwrap().ends_with(".jpg"));

    let (status, svg) = send_bytes(
        &app,
        "/api/projects/logos/uploads",
        fixture("assets/vectors/forge-mark.svg"),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{svg}");
    assert_eq!(svg["format"], "svg");
    assert_eq!(svg["width"], 160.0);

    // Served back for the canvas with its real type and no script execution.
    let request = Request::builder()
        .uri(svg["url"].as_str().unwrap())
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "image/svg+xml");
    assert!(
        response.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .contains("sandbox")
    );
    assert_eq!(
        response.headers()[header::X_CONTENT_TYPE_OPTIONS],
        "nosniff"
    );

    // Uploads are deleted with their project.
    let (status, _, _) = send(&app, Method::DELETE, "/api/projects/logos", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!project_dir.join("logos.uploads").exists());
    let (status, _, _) = send(&app, Method::GET, png["url"].as_str().unwrap(), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let _ = std::fs::remove_dir_all(project_dir);
}

#[tokio::test]
async fn rejects_uploads_that_are_not_usable_images() {
    let (app, project_dir) = app();
    project_with_uploads(&app, "logos").await;
    let upload = |bytes: Vec<u8>| send_bytes(&app, "/api/projects/logos/uploads", bytes);

    // A text file named and typed as an image is still a text file.
    let (status, body) = upload(b"not really a png".to_vec()).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(body["error"]["code"], "upload.unsupported_type");

    let (status, body) = upload(b"GIF89a\x01\x00\x01\x00".to_vec()).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{body}");

    let (status, body) = upload(Vec::new()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "upload.empty");

    // PNG signature, but truncated.
    let mut truncated = fixture("assets/images/layout-fixture.png");
    truncated.truncate(40);
    let (status, body) = upload(truncated).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "upload.invalid_image");

    // A header claiming a 100,000 × 100,000 canvas is refused before decoding.
    let mut huge = fixture("assets/images/layout-fixture.png");
    huge[16..20].copy_from_slice(&100_000u32.to_be_bytes());
    huge[20..24].copy_from_slice(&100_000u32.to_be_bytes());
    let (status, body) = upload(huge).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(body["error"]["code"], "upload.too_many_pixels");

    // Looks like an SVG but the renderer cannot parse it.
    let (status, body) = upload(
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10"</svg>"#
            .to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "upload.invalid_svg");

    // SVGs may not pull in other files.
    let (status, body) = upload(br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="/etc/hosts" width="10" height="10"/></svg>"#.to_vec()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "upload.invalid_svg");

    // Over the size limit, even when the bytes start like a PNG.
    let mut large = fixture("assets/images/layout-fixture.png");
    large.resize(print_forge_studio_server::UPLOAD_LIMIT + 1, 0);
    let (status, body) = upload(large).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(body["error"]["code"], "upload.too_large");

    // Uploads belong to a stored project.
    let (status, body) = send_bytes(
        &app,
        "/api/projects/missing/uploads",
        fixture("assets/images/layout-fixture.png"),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "project.not_found");

    assert_eq!(
        std::fs::read_dir(project_dir.join("logos.uploads")).map_or(0, Iterator::count),
        0,
        "nothing rejected was stored"
    );
    let _ = std::fs::remove_dir_all(project_dir);
}

#[tokio::test]
async fn upload_paths_cannot_escape_the_project() {
    let (app, project_dir) = app();
    project_with_uploads(&app, "logos").await;
    project_with_uploads(&app, "other").await;
    let (_, png) = send_bytes(
        &app,
        "/api/projects/other/uploads",
        fixture("assets/images/layout-fixture.png"),
    )
    .await;
    let path = png["path"].as_str().unwrap();

    for bad in [
        "uploads/../logos.json",
        "uploads/../../Cargo.toml",
        "uploads/sub/0123456789abcdef.png",
        "uploads/logo.png",
    ] {
        let job = json!({ "template": card_with_logo("image", bad, 0.5), "rows": [person("Ada", "Engineer")], "project": "logos" });
        let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
        let code = json_body(&body)["error"]["code"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            code == "asset.outside_asset_dir" || code == "asset.invalid_upload",
            "{bad}: {code}"
        );
    }

    // A project id is a name, never a path.
    let job = json!({ "template": card_with_logo("image", path, 0.5), "rows": [person("Ada", "Engineer")], "project": "../other" });
    let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json_body(&body)["error"]["code"], "project.invalid_id");

    // An upload path needs the job to say whose uploads it means.
    let job = json!({ "template": card_with_logo("image", path, 0.5), "rows": [person("Ada", "Engineer")] });
    let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json_body(&body)["error"]["code"], "asset.no_project");

    // Another project's upload is not visible: the engine reports it missing.
    let job = json!({ "template": card_with_logo("image", path, 0.5), "rows": [person("Ada", "Engineer")], "project": "logos" });
    let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job)).await;
    assert_eq!(status, StatusCode::OK);
    let check = json_body(&body);
    assert_eq!(check["ok"], false, "{check}");

    for bad in [
        "../logos.json",
        "..%2Flogos.json",
        "logos.json",
        "0123456789abcdef.exe",
    ] {
        let (status, _, _) = send(
            &app,
            Method::GET,
            &format!("/api/projects/logos/uploads/{bad}"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{bad}");
    }
    let _ = std::fs::remove_dir_all(project_dir);
}

#[tokio::test]
async fn checks_and_renders_cards_with_uploaded_png_and_svg() {
    let (app, project_dir) = app();
    project_with_uploads(&app, "logos").await;
    let (_, png) = send_bytes(
        &app,
        "/api/projects/logos/uploads",
        fixture("assets/images/layout-fixture.png"),
    )
    .await;
    let (_, svg) = send_bytes(
        &app,
        "/api/projects/logos/uploads",
        fixture("assets/vectors/forge-mark.svg"),
    )
    .await;

    // 12 × 8 px at 0.04 in wide is 300 DPI; the SVG is vector.
    for (kind, source, size) in [("image", &png["path"], 0.04), ("svg", &svg["path"], 0.5)] {
        let template = card_with_logo(kind, source.as_str().unwrap(), size);
        let job = json!({ "template": template, "rows": [person("Ada", "Engineer")], "print_ready": true, "project": "logos" });
        let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job.clone())).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            json_body(&body)["ok"],
            true,
            "{kind}: {}",
            String::from_utf8_lossy(&body)
        );

        let (status, pdf, content_type) = send(&app, Method::POST, "/api/render", Some(job)).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "{kind}: {}",
            String::from_utf8_lossy(&pdf)
        );
        assert_eq!(content_type, "application/pdf");
        let marker: &[u8] = if kind == "image" {
            b"/Subtype /Image"
        } else {
            b"/Subtype /Form"
        };
        assert!(
            pdf.windows(marker.len()).any(|window| window == marker)
                || pdf.windows(marker.len() - 1).any(|window| window
                    == &marker
                        .iter()
                        .copied()
                        .filter(|&b| b != b' ')
                        .collect::<Vec<_>>()[..]),
            "{kind}: the PDF contains the logo"
        );
    }

    // Labels: the same upload inside the repeated label group.
    let mut labels = labels_template();
    labels["pages"][0]["elements"][0]["template"]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "type": "svg",
            "position": { "x": inches(2.2), "y": inches(0.5), "width": inches(0.4), "height": inches(0.4) },
            "source": svg["path"]
        }));
    let job = json!({ "template": labels, "rows": [{ "labels": [{ "name": "Ada" }, { "name": "Grace" }] }], "project": "logos" });
    let (status, pdf, _) = send(&app, Method::POST, "/api/render", Some(job)).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&pdf));

    let _ = std::fs::remove_dir_all(project_dir);
}

#[tokio::test]
async fn print_ready_rejects_a_low_resolution_upload() {
    let (app, project_dir) = app();
    project_with_uploads(&app, "logos").await;
    let (_, png) = send_bytes(
        &app,
        "/api/projects/logos/uploads",
        fixture("assets/images/layout-fixture.png"),
    )
    .await;
    let template = card_with_logo("image", png["path"].as_str().unwrap(), 1.0);
    let job = |print_ready: bool| json!({ "template": template, "rows": [person("Ada", "Engineer")], "print_ready": print_ready, "project": "logos" });

    let (_, body, _) = send(&app, Method::POST, "/api/check", Some(job(false))).await;
    assert_eq!(
        json_body(&body)["ok"],
        true,
        "screen PDFs have no DPI minimum"
    );

    let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job(true))).await;
    assert_eq!(status, StatusCode::OK);
    let check = json_body(&body);
    assert_eq!(check["ok"], false);
    let diagnostic = &check["rows"][0]["diagnostics"][0];
    assert_eq!(diagnostic["phase"], "preflight", "{diagnostic}");
    assert_eq!(
        diagnostic["element_path"], "rows[0].pages[0].elements[3]",
        "{diagnostic}"
    );
    let message = diagnostic["message"].as_str().unwrap();
    // 12 px across 1 in (contain keeps the 3:2 shape, so width is the limit).
    assert!(
        message.contains("12.0 DPI") && message.contains("300.0 DPI"),
        "{message}"
    );
    assert!(
        message.contains(&format!("image {} resolves", png["path"].as_str().unwrap())),
        "the message names the template path, not the server's scratch copy: {message}"
    );

    let (status, _, _) = send(&app, Method::POST, "/api/render", Some(job(true))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let _ = std::fs::remove_dir_all(project_dir);
}

fn labels_template() -> Value {
    json!({
        "schema_version": 1,
        "name": "Labels",
        "document": { "width": inches(8.5), "height": inches(11.0) },
        "fields": [{ "name": "labels", "field_type": "collection", "required": true }],
        "fonts": [{ "name": "sans", "regular": "assets/fonts/liberation-sans/LiberationSans-Regular.ttf" }],
        "pages": [{ "elements": [{
            "type": "repeater", "source": "labels", "layout": "grid",
            "template": {
                "type": "group",
                "position": { "x": inches(0.5), "y": inches(9.5), "width": inches(2.75), "height": inches(1.0) },
                "children": [{
                    "type": "text",
                    "position": { "x": inches(0.1), "y": inches(0.5), "width": inches(2.0), "height": inches(0.3) },
                    "value": "{{name}}", "font": "sans", "font_size": { "value": 8, "unit": "points" }
                }]
            }
        }]}]
    })
}

// ---------------------------------------------------------------------------
// Fonts
// ---------------------------------------------------------------------------

/// Studio's font catalog, exactly as the editor imports it.
fn font_catalog() -> Vec<Value> {
    let text = include_str!("../../studio/src/model/fonts.json");
    serde_json::from_str::<Value>(text)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

const STYLES: [&str; 4] = ["regular", "bold", "italic", "bold_italic"];

/// A template `fonts` entry declaring every file of a catalog family.
fn declared(family: &Value) -> Value {
    let mut font = family["files"].clone();
    font["name"] = family["name"].clone();
    font
}

fn styled_text(font: &Value, style: &str, y: f64) -> Value {
    json!({
        "type": "text",
        "position": { "x": inches(0.25), "y": inches(y), "width": inches(3.0), "height": inches(0.18) },
        "value": "{{first_name}} Quick 0123",
        "font": font,
        "font_style": style,
        "font_size": { "value": 8, "unit": "points" }
    })
}

/// A business card with one line per catalog family and style.
fn catalog_card() -> Value {
    let catalog = font_catalog();
    let mut elements = Vec::new();
    let mut y = 1.75;
    for family in &catalog {
        for style in STYLES {
            elements.push(styled_text(&family["name"], style, y));
            y -= 0.07;
        }
    }
    json!({
        "schema_version": 1,
        "name": "Fonts",
        "document": { "width": inches(3.5), "height": inches(2.0), "bleed": inches(0.125) },
        "fields": [{ "name": "first_name", "field_type": "text", "required": true }],
        "fonts": catalog.iter().map(declared).collect::<Vec<_>>(),
        "pages": [{ "elements": elements }]
    })
}

/// Fonts embedded in a PDF, by their `/BaseFont` without the subset prefix
/// (`font-0+PTSerif-BoldItalic` is `PTSerif-BoldItalic`).
fn embedded_fonts(pdf: &[u8]) -> BTreeSet<String> {
    let text = String::from_utf8_lossy(pdf);
    text.match_indices("/BaseFont")
        .filter_map(|(at, _)| {
            let name = text[at + "/BaseFont".len()..]
                .trim_start()
                .strip_prefix('/')?;
            let name: String = name
                .chars()
                .take_while(|c| !c.is_whitespace() && !"/<>[]()".contains(*c))
                .collect();
            Some(
                name.split_once('+')
                    .map_or(name.clone(), |(_, base)| base.to_owned()),
            )
        })
        .collect()
}

#[test]
fn every_catalog_file_exists_with_its_licence() {
    let catalog = font_catalog();
    assert!(catalog.len() >= 5, "a curated set of families");
    for family in &catalog {
        let files = family["files"].as_object().unwrap();
        assert!(files.contains_key("regular"), "{family}");
        let mut folders = BTreeSet::new();
        for (style, path) in files {
            assert!(STYLES.contains(&style.as_str()), "{style}");
            let path = path.as_str().unwrap();
            assert!(path.starts_with("assets/fonts/"), "{path}");
            assert!(examples().join(path).is_file(), "{path} is missing");
            folders.insert(std::path::Path::new(path).parent().unwrap().to_owned());
        }
        for folder in folders {
            assert!(
                examples().join(&folder).join("OFL.txt").is_file(),
                "{} has no licence",
                folder.display()
            );
        }
    }
}

#[tokio::test]
async fn checks_and_renders_every_catalog_family_and_style_print_ready() {
    let (app, _) = app();
    let job = json!({ "template": catalog_card(), "rows": [{ "first_name": "Ada" }], "print_ready": true });
    let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job.clone())).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        json_body(&body)["ok"],
        true,
        "{}",
        String::from_utf8_lossy(&body)
    );

    let (status, pdf, content_type) = send(&app, Method::POST, "/api/render", Some(job)).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&pdf));
    assert_eq!(content_type, "application/pdf");
    let fonts = embedded_fonts(&pdf);
    assert_eq!(
        fonts.len(),
        font_catalog().len() * STYLES.len(),
        "one embedded font per family and style: {fonts:?}"
    );
}

#[tokio::test]
async fn renders_labels_in_several_families_and_styles() {
    let (app, _) = app();
    let catalog = font_catalog();
    let serif = catalog.iter().find(|f| f["id"] == "pt-serif").unwrap();
    let condensed = catalog
        .iter()
        .find(|f| f["id"] == "barlow-condensed")
        .unwrap();
    let mut template = labels_template();
    template["fonts"] = json!([declared(serif), declared(condensed)]);
    let children = &mut template["pages"][0]["elements"][0]["template"]["children"];
    children[0]["font"] = serif["name"].clone();
    children[0]["font_style"] = json!("bold_italic");
    children.as_array_mut().unwrap().push(json!({
        "type": "text",
        "position": { "x": inches(0.1), "y": inches(0.1), "width": inches(2.0), "height": inches(0.3) },
        "value": "{{name}}", "font": condensed["name"], "font_style": "italic",
        "font_size": { "value": 8, "unit": "points" }
    }));
    let job = json!({ "template": template, "rows": [{ "labels": [{ "name": "Ada" }, { "name": "Grace" }] }] });
    let (status, pdf, _) = send(&app, Method::POST, "/api/render", Some(job)).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&pdf));
    assert_eq!(embedded_fonts(&pdf).len(), 2, "{:?}", embedded_fonts(&pdf));
}

#[tokio::test]
async fn a_style_the_template_does_not_declare_is_an_error_not_a_fallback() {
    let (app, _) = app();
    let mut template = catalog_card();
    // Declare PT Serif without its italic, as Studio does for a family that lacks one.
    let serif = template["fonts"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|f| f["name"] == "PT Serif")
        .unwrap();
    serif.as_object_mut().unwrap().remove("italic");
    for print_ready in [false, true] {
        let job = json!({ "template": template, "rows": [{ "first_name": "Ada" }], "print_ready": print_ready });
        let (status, body, _) = send(&app, Method::POST, "/api/check", Some(job.clone())).await;
        assert_eq!(status, StatusCode::OK);
        let check = json_body(&body);
        assert_eq!(check["ok"], false);
        let message = check["rows"][0]["layout"]["message"].as_str().unwrap();
        assert!(
            message.contains("\"PT Serif\" does not declare its Italic variant"),
            "{message}"
        );
        let (status, _, _) = send(&app, Method::POST, "/api/render", Some(job)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }
}

#[tokio::test]
async fn serves_catalog_fonts_to_the_editor() {
    let (app, _) = app();
    for family in font_catalog() {
        for path in family["files"].as_object().unwrap().values() {
            let path = path.as_str().unwrap();
            let uri = format!("/api/fonts/{}", path.strip_prefix("assets/fonts/").unwrap());
            let (status, body, content_type) = send(&app, Method::GET, &uri, None).await;
            assert_eq!(status, StatusCode::OK, "{uri}");
            assert_eq!(content_type, "font/ttf");
            assert_eq!(body, fixture(path), "{uri} serves the file the PDF embeds");
        }
    }
    for uri in [
        "/api/fonts/pt-sans/OFL.txt",
        "/api/fonts/pt-sans/Missing.ttf",
        "/api/fonts/pt-sans/..%2F..%2FCargo.toml",
        "/api/fonts/%2E%2E/business-card.json",
        "/api/fonts/.hidden/x.ttf",
    ] {
        let (status, body, _) = send(&app, Method::GET, uri, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
        if !body.is_empty() {
            assert_eq!(json_body(&body)["error"]["code"], "font.not_found", "{uri}");
        }
    }
}
