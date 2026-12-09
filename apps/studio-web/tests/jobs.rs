mod common;

use common::{business_card, labels_template, person};
use laravel::testing::prelude::*;

#[laravel::test]
async fn reports_health(app: Application) {
    app.get("/api/health")
        .await
        .assert_ok()
        .assert_json(json!({ "status": "ok" }));
}

#[laravel::test]
async fn check_reports_data_problems_and_engine_overflow_per_row(app: Application) {
    let job = json!({
        "template": business_card(),
        "rows": [
            person("Ada", "Engineer"),
            person("Grace", ""),
            person("Margaret", "Rear Admiral and Director of Programming Languages and Compilers"),
        ]
    });
    let response = app.post("/api/check").json(job).await;
    response.assert_ok();
    let check = response.json();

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
    assert_eq!(layout["element_index"], 1, "the title is the second element");
}

#[laravel::test]
async fn check_locates_overflow_inside_a_repeater_item(app: Application) {
    let long = "A name long enough to wrap onto a second line inside a narrow label";
    let job = json!({
        "template": labels_template(0.15),
        "rows": [{ "labels": [{ "name": "Ada" }, { "name": "Grace" }, { "name": long }] }]
    });
    let response = app.post("/api/check").json(job).await;
    let layout = &response.json()["rows"][0]["layout"];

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

#[laravel::test]
async fn renders_a_combined_print_ready_pdf(app: Application) {
    let job = json!({
        "template": business_card(),
        "rows": [person("Ada", "Engineer"), person("Grace", "Admiral")],
        "print_ready": true
    });
    let response = app.post("/api/render").json(job).await;

    response
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header(
            "content-disposition",
            "attachment; filename=\"employee-business-card.pdf\"",
        );
    assert!(response.text().starts_with("%PDF"));
}

#[laravel::test]
async fn refuses_to_render_a_job_that_fails_its_check(app: Application) {
    let job = json!({ "template": business_card(), "rows": [person("Ada", "")] });

    app.post("/api/render")
        .json(job)
        .await
        .assert_unprocessable()
        .assert_json(json!({ "error": { "code": "job.invalid" }, "check": { "ok": false } }));
}

#[laravel::test]
async fn rejects_asset_paths_outside_the_asset_directory(app: Application) {
    let mut template = business_card();
    template["fonts"][0]["regular"] = json!("../Cargo.toml");
    let job = json!({ "template": template, "rows": [person("Ada", "Engineer")] });

    app.post("/api/check")
        .json(job)
        .await
        .assert_bad_request()
        .assert_json(json!({ "error": { "code": "asset.outside_asset_dir" } }));
}

#[laravel::test]
async fn rejects_requests_that_are_not_jobs(app: Application) {
    app.post("/api/check")
        .json(json!({ "rows": [] }))
        .await
        .assert_bad_request()
        .assert_json(json!({ "error": { "code": "request.invalid" } }));

    app.get("/api/nope")
        .await
        .assert_not_found()
        .assert_json(json!({ "error": { "code": "not_found" } }));
}

#[laravel::test]
async fn rejects_jobs_without_rows(app: Application) {
    let job = json!({ "template": business_card(), "rows": [] });

    app.post("/api/check")
        .json(job)
        .await
        .assert_bad_request()
        .assert_json(json!({ "error": { "code": "request.no_rows" } }));
}

#[laravel::test]
async fn template_errors_are_reported_before_any_row_is_processed(app: Application) {
    let mut template = business_card();
    template["name"] = json!("");
    let job = json!({ "template": template, "rows": [person("Ada", "Engineer")] });

    app.post("/api/check").json(job).await.assert_ok().assert_json(json!({
        "ok": false,
        "diagnostics": [{ "code": "template.empty_name", "phase": "validation" }],
        "rows": [{ "diagnostics": [] }]
    }));
}

#[laravel::test]
async fn print_ready_checks_run_pdf_preflight(app: Application) {
    let text = business_card().to_string().replace("print-forge-sans", "Helvetica");
    let mut template: serde_json::Value = serde_json::from_str(&text).unwrap();
    template["fonts"] = json!([]);
    let job = |print_ready: bool| json!({ "template": template, "rows": [person("Ada", "Engineer")], "print_ready": print_ready });

    let screen = app.post("/api/check").json(job(false)).await;
    screen.assert_ok();
    assert_eq!(screen.json()["ok"], true, "built-in fonts are fine for screen PDFs");

    let print = app.post("/api/check").json(job(true)).await;
    print.assert_ok();
    let check = print.json();
    assert_eq!(check["ok"], false);
    let diagnostic = &check["rows"][0]["diagnostics"][0];
    assert_eq!(diagnostic["phase"], "preflight");
    assert!(
        diagnostic["message"].as_str().unwrap().contains("embedded"),
        "{diagnostic}"
    );

    app.post("/api/render").json(job(true)).await.assert_unprocessable();
}
