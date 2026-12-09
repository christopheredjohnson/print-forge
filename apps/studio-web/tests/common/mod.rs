#![allow(dead_code)]

use std::path::PathBuf;

use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;

pub fn examples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

pub fn fixture(path: &str) -> Vec<u8> {
    std::fs::read(examples().join(path)).unwrap()
}

pub fn business_card() -> Value {
    serde_json::from_slice(&fixture("business-card.json")).unwrap()
}

pub fn person(first: &str, title: &str) -> Value {
    json!({ "first_name": first, "last_name": "Example", "title": title })
}

pub fn inches(value: f64) -> Value {
    json!({ "value": value, "unit": "inches" })
}

/// The example business card with an image or SVG in its top-left corner.
pub fn card_with_logo(kind: &str, source: &str, size: f64) -> Value {
    let mut template = business_card();
    template["pages"][0]["elements"].as_array_mut().unwrap().push(json!({
        "type": kind,
        "position": { "x": inches(0.25), "y": inches(1.5), "width": inches(size), "height": inches(size) },
        "source": source,
        "fit": "contain"
    }));
    template
}

pub fn labels_template(text_height: f64) -> Value {
    json!({
        "schema_version": 1,
        "name": "Labels",
        "document": { "width": inches(8.5), "height": inches(11.0) },
        "fields": [{ "name": "labels", "field_type": "collection", "required": true }],
        "fonts": [{ "name": "sans", "regular": "assets/fonts/Helvetica.ttf" }],
        "pages": [{ "elements": [{
            "type": "repeater", "source": "labels", "layout": "grid",
            "template": {
                "type": "group",
                "position": { "x": inches(0.5), "y": inches(9.5), "width": inches(2.75), "height": inches(1.0) },
                "children": [{
                    "type": "text",
                    "position": { "x": inches(0.1), "y": inches(0.5), "width": inches(2.4), "height": inches(text_height) },
                    "value": "{{name}}", "font": "sans", "font_size": { "value": 8, "unit": "points" }
                }]
            }
        }]}]
    })
}

/// Store a project to upload into; uploads need the project to exist.
pub async fn project(app: &Application, id: &str) {
    app.put(format!("/api/projects/{id}"))
        .json(json!({ "project": { "name": "Logo cards", "kind": "card" } }))
        .await
        .assert_ok();
}

/// Upload raw bytes. The `Content-Type` is ignored: the bytes decide the type.
pub async fn upload(app: &Application, project: &str, bytes: Vec<u8>) -> TestResponse {
    app.post(format!("/api/projects/{project}/uploads"))
        .header("content-type", "application/octet-stream")
        .body(bytes)
        .await
}
