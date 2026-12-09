mod common;

use common::{card_with_logo, fixture, labels_template, person, project, upload};
use laravel::storage;
use laravel::stream::TryStreamExt;
use laravel::testing::prelude::*;

const PNG: &str = "assets/images/layout-fixture.png";
const JPEG: &str = "assets/images/layout-fixture.jpg";
const SVG: &str = "assets/vectors/forge-mark.svg";

#[laravel::test]
async fn uploads_png_jpeg_and_svg_identified_by_their_bytes(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    project(&app, "logos").await;

    let png = upload(&app, "logos", fixture(PNG)).await;
    png.assert_created()
        .assert_json(json!({ "format": "png", "width": 12.0, "height": 8.0 }));
    let png = png.json();
    let path = png["path"].as_str().unwrap();
    assert!(path.starts_with("uploads/") && path.ends_with(".png"), "{path}");
    let name = path.trim_start_matches("uploads/");
    disk.assert_contents(&format!("projects/logos/uploads/{name}"), fixture(PNG))
        .await;

    let again = upload(&app, "logos", fixture(PNG)).await;
    again.assert_created();
    assert_eq!(again.json()["path"], png["path"], "the same bytes are stored once");

    let jpeg = upload(&app, "logos", fixture(JPEG)).await;
    jpeg.assert_created().assert_json(json!({ "format": "jpeg" }));
    assert!(jpeg.json()["path"].as_str().unwrap().ends_with(".jpg"));

    let svg = upload(&app, "logos", fixture(SVG)).await;
    svg.assert_created()
        .assert_json(json!({ "format": "svg", "width": 160.0 }));

    // Served back for the canvas with its real type and no script execution.
    app.get(svg.json()["url"].as_str().unwrap())
        .await
        .assert_ok()
        .assert_header("content-type", "image/svg+xml")
        .assert_header_contains("content-security-policy", "sandbox")
        .assert_header("x-content-type-options", "nosniff");

    // Uploads are deleted with their project.
    app.delete("/api/projects/logos").await.assert_no_content();
    disk.assert_missing(&format!("projects/logos/uploads/{name}")).await;
    assert!(!disk.directory_exists("projects/logos").await?);
    app.get(png["url"].as_str().unwrap()).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn rejects_uploads_that_are_not_usable_images(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    project(&app, "logos").await;
    let rejected = async |bytes: Vec<u8>, status: u16, code: &str| {
        upload(&app, "logos", bytes)
            .await
            .assert_status(status)
            .assert_json(json!({ "error": { "code": code } }));
    };

    // A text file named and typed as an image is still a text file.
    rejected(b"not really a png".to_vec(), 415, "upload.unsupported_type").await;
    rejected(b"GIF89a\x01\x00\x01\x00".to_vec(), 415, "upload.unsupported_type").await;
    rejected(Vec::new(), 400, "upload.empty").await;

    // PNG signature, but truncated.
    let mut truncated = fixture(PNG);
    truncated.truncate(40);
    rejected(truncated, 400, "upload.invalid_image").await;

    // A header claiming a 100,000 × 100,000 canvas is refused before decoding.
    let mut huge = fixture(PNG);
    huge[16..20].copy_from_slice(&100_000u32.to_be_bytes());
    huge[20..24].copy_from_slice(&100_000u32.to_be_bytes());
    rejected(huge, 413, "upload.too_many_pixels").await;

    // Looks like an SVG but the renderer cannot parse it.
    let broken = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10"</svg>"#;
    rejected(broken.to_vec(), 400, "upload.invalid_svg").await;

    // SVGs may not pull in other files.
    let linked = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><image href="/etc/hosts" width="10" height="10"/></svg>"#;
    rejected(linked.to_vec(), 400, "upload.invalid_svg").await;

    // Over the size limit, even when the bytes start like a PNG, and far over it.
    let mut large = fixture(PNG);
    large.resize(app::support::uploads::UPLOAD_LIMIT + 1, 0);
    rejected(large, 413, "upload.too_large").await;
    let mut larger = fixture(PNG);
    larger.resize(app::routes::api::BODY_LIMIT + 1, 0);
    rejected(larger, 413, "upload.too_large").await;

    // Uploads belong to a stored project.
    upload(&app, "missing", fixture(PNG))
        .await
        .assert_not_found()
        .assert_json(json!({ "error": { "code": "project.not_found" } }));

    let stored: Vec<String> = disk.all_files("projects").try_collect().await?;
    assert!(stored.is_empty(), "nothing rejected was stored: {stored:?}");

    Ok(())
}

#[laravel::test]
async fn upload_paths_cannot_escape_the_project(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    project(&app, "logos").await;
    project(&app, "other").await;
    let png = upload(&app, "other", fixture(PNG)).await.json();
    let path = png["path"].as_str().unwrap();

    for bad in [
        "uploads/../logos.json",
        "uploads/../../Cargo.toml",
        "uploads/sub/0123456789abcdef.png",
        "uploads/logo.png",
    ] {
        let job = json!({ "template": card_with_logo("image", bad, 0.5), "rows": [person("Ada", "Engineer")], "project": "logos" });
        let response = app.post("/api/check").json(job).await;
        response.assert_bad_request();
        let code = response.json()["error"]["code"].as_str().unwrap().to_owned();
        assert!(
            code == "asset.outside_asset_dir" || code == "asset.invalid_upload",
            "{bad}: {code}"
        );
    }

    // A project id is a name, never a path.
    let job = json!({ "template": card_with_logo("image", path, 0.5), "rows": [person("Ada", "Engineer")], "project": "../other" });
    app.post("/api/check")
        .json(job)
        .await
        .assert_bad_request()
        .assert_json(json!({ "error": { "code": "project.invalid_id" } }));

    // An upload path needs the job to say whose uploads it means.
    let job = json!({ "template": card_with_logo("image", path, 0.5), "rows": [person("Ada", "Engineer")] });
    app.post("/api/check")
        .json(job)
        .await
        .assert_bad_request()
        .assert_json(json!({ "error": { "code": "asset.no_project" } }));

    // Another project's upload is not visible: the engine reports it missing.
    let job = json!({ "template": card_with_logo("image", path, 0.5), "rows": [person("Ada", "Engineer")], "project": "logos" });
    app.post("/api/check")
        .json(job)
        .await
        .assert_ok()
        .assert_json(json!({ "ok": false }));

    for bad in ["../logos.json", "..%2Flogos.json", "logos.json", "0123456789abcdef.exe"] {
        app.get(format!("/api/projects/logos/uploads/{bad}"))
            .await
            .assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn checks_and_renders_cards_with_uploaded_png_and_svg(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    project(&app, "logos").await;
    let png = upload(&app, "logos", fixture(PNG)).await.json();
    let svg = upload(&app, "logos", fixture(SVG)).await.json();

    // 12 × 8 px at 0.04 in wide is 300 DPI; the SVG is vector.
    for (kind, source, size, marker) in [
        ("image", &png["path"], 0.04, "/Subtype /Image"),
        ("svg", &svg["path"], 0.5, "/Subtype /Form"),
    ] {
        let template = card_with_logo(kind, source.as_str().unwrap(), size);
        let job = json!({ "template": template, "rows": [person("Ada", "Engineer")], "print_ready": true, "project": "logos" });

        let check = app.post("/api/check").json(job.clone()).await;
        check.assert_ok();
        assert_eq!(check.json()["ok"], true, "{kind}: {}", check.text());

        let pdf = app.post("/api/render").json(job).await;
        pdf.assert_ok().assert_header("content-type", "application/pdf");
        let text = pdf.text();
        assert!(
            text.contains(marker) || text.contains(&marker.replace(' ', "")),
            "{kind}: the PDF contains the logo"
        );
    }

    // Labels: the same upload inside the repeated label group.
    let mut labels = labels_template(0.3);
    labels["pages"][0]["elements"][0]["template"]["children"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "type": "svg",
            "position": { "x": common::inches(2.2), "y": common::inches(0.5), "width": common::inches(0.4), "height": common::inches(0.4) },
            "source": svg["path"]
        }));
    let job = json!({ "template": labels, "rows": [{ "labels": [{ "name": "Ada" }, { "name": "Grace" }] }], "project": "logos" });
    app.post("/api/render").json(job).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn print_ready_rejects_a_low_resolution_upload(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("local")?;
    project(&app, "logos").await;
    let png = upload(&app, "logos", fixture(PNG)).await.json();
    let path = png["path"].as_str().unwrap();
    let template = card_with_logo("image", path, 1.0);
    let job = |print_ready: bool| json!({ "template": template, "rows": [person("Ada", "Engineer")], "print_ready": print_ready, "project": "logos" });

    let screen = app.post("/api/check").json(job(false)).await;
    assert_eq!(screen.json()["ok"], true, "screen PDFs have no DPI minimum");

    let print = app.post("/api/check").json(job(true)).await;
    print.assert_ok();
    let check = print.json();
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
        message.contains(&format!("image {path} resolves")),
        "the message names the template path, not the server's scratch copy: {message}"
    );

    app.post("/api/render").json(job(true)).await.assert_unprocessable();

    Ok(())
}
