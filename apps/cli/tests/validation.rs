use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::Value;

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("print-forge-{name}-{}-{nonce}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.path().join(name);
        fs::write(&path, contents).unwrap();
        path
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_print-forge"))
        .args(arguments)
        .output()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn valid_document(elements: &str) -> String {
    format!(
        r##"{{
          "name": "Validation fixture",
          "document": {{
            "width": {{ "value": 100, "unit": "points" }},
            "height": {{ "value": 100, "unit": "points" }}
          }},
          "pages": [{{ "elements": [{elements}] }}]
        }}"##
    )
}

#[test]
fn malformed_templates_fail_before_validation() {
    let directory = TestDir::new("malformed");
    let template = directory.write("template.json", "{");
    let output = run(&["validate", template.to_str().unwrap()]);

    assert!(!output.status.success());
    assert!(stderr(&output).contains("failed to parse template"));
}

#[test]
fn malformed_template_precedes_a_conflicting_summary_path() {
    let directory = TestDir::new("malformed-summary-conflict");
    let template = directory.write("template.json", "{");
    let dataset = directory.write("dataset.json", "[]");
    let output_path = directory.path().join("output.pdf");
    let output = run(&[
        "render",
        template.to_str().unwrap(),
        dataset.to_str().unwrap(),
        output_path.to_str().unwrap(),
        "--summary",
        output_path.to_str().unwrap(),
    ]);

    assert!(!output.status.success());
    assert!(stderr(&output).contains("failed to parse template"));
    assert!(!stderr(&output).contains("summary path must be different"));
}

#[test]
fn json_output_is_machine_readable_and_input_failures_use_exit_code_three() {
    let directory = TestDir::new("json-output");
    let dataset = directory.write("dataset.JSON", r#"[{"name":"Ada"}]"#);
    let valid = run(&["--json", "inspect-data", dataset.to_str().unwrap()]);
    let payload: Value = serde_json::from_slice(&valid.stdout).unwrap();

    assert!(valid.status.success());
    assert_eq!(payload["status"], "valid");
    assert_eq!(payload["rows"], 1);
    assert!(valid.stderr.is_empty());

    let malformed = directory.write("template.json", "{");
    let failed = run(&["--json", "validate", malformed.to_str().unwrap()]);
    let payload: Value = serde_json::from_slice(&failed.stdout).unwrap();
    assert_eq!(failed.status.code(), Some(3));
    assert_eq!(payload["status"], "error");
    assert_eq!(payload["exit_code"], 3);
}

#[test]
fn warning_policies_can_deny_or_hide_warnings() {
    let directory = TestDir::new("warning-policy");
    let template = directory.write(
        "template.json",
        &valid_document(
            r##"{
              "type": "rectangle",
              "position": {
                "x": { "value": 90, "unit": "points" },
                "y": { "value": 90, "unit": "points" },
                "width": { "value": 20, "unit": "points" },
                "height": { "value": 20, "unit": "points" }
              },
              "fill": "#000000"
            }"##,
        ),
    );

    let denied = run(&["--warnings", "deny", "validate", template.to_str().unwrap()]);
    assert_eq!(denied.status.code(), Some(3));
    assert!(stderr(&denied).contains("--warnings deny"));

    let ignored = run(&[
        "--warnings",
        "ignore",
        "validate",
        template.to_str().unwrap(),
    ]);
    assert!(ignored.status.success());
    assert!(!stderr(&ignored).contains("warning["));
}

#[test]
fn verbose_failures_include_the_structured_exit_code() {
    let directory = TestDir::new("verbose-exit");
    let output = run(&["-v", "inspect-data", directory.path().to_str().unwrap()]);

    assert_eq!(output.status.code(), Some(3));
    assert!(stderr(&output).contains("exit code: 3"));
}

#[test]
fn empty_datasets_fail_before_creating_output() {
    let directory = TestDir::new("empty-dataset");
    let template = directory.write("template.json", &valid_document(""));
    let dataset = directory.write("dataset.json", "[]");
    let pdf = directory.path().join("output.pdf");
    let output = run(&[
        "render",
        template.to_str().unwrap(),
        dataset.to_str().unwrap(),
        pdf.to_str().unwrap(),
    ]);
    let errors = stderr(&output);

    assert!(!output.status.success());
    assert!(errors.contains("error[dataset.empty] rows"));
    assert!(errors.contains("validation failed with 1 error(s)"));
    assert!(!pdf.exists());
}

#[test]
fn validate_with_dataset_reports_required_field_paths() {
    let directory = TestDir::new("required-field");
    let template = directory.write(
        "template.json",
        r#"{
          "name": "Required field",
          "document": {
            "width": { "value": 100, "unit": "points" },
            "height": { "value": 100, "unit": "points" }
          },
          "fields": [
            { "name": "customer.name", "field_type": "text", "required": true }
          ],
          "pages": [{ "elements": [] }]
        }"#,
    );
    let dataset = directory.write("dataset.json", r#"[{"customer":{}}]"#);
    let output = run(&[
        "validate",
        template.to_str().unwrap(),
        "--dataset",
        dataset.to_str().unwrap(),
    ]);
    let errors = stderr(&output);

    assert!(!output.status.success());
    assert!(errors.contains("rows[0].customer.name"));
    assert!(errors.contains("required field 'customer.name' is missing"));
}

#[test]
fn missing_variables_report_row_page_and_element() {
    let directory = TestDir::new("missing-variable");
    let template = directory.write(
        "template.json",
        &valid_document(
            r##"{
              "type": "text",
              "position": {
                "x": { "value": 10, "unit": "points" },
                "y": { "value": 50, "unit": "points" },
                "width": { "value": 80, "unit": "points" },
                "height": { "value": 20, "unit": "points" }
              },
              "value": "{{missing}}",
              "font_size": { "value": 12, "unit": "points" }
            }"##,
        ),
    );
    let dataset = directory.write("dataset.json", "[{}]");
    let pdf = directory.path().join("output.pdf");
    let output = run(&[
        "render",
        template.to_str().unwrap(),
        dataset.to_str().unwrap(),
        pdf.to_str().unwrap(),
    ]);
    let errors = stderr(&output);

    assert!(!output.status.success());
    assert!(errors.contains("dataset row 0"));
    assert!(errors.contains("page 0, element pages[0].elements[0]"));
    assert!(errors.contains("template variable is missing: missing"));
    assert!(!pdf.exists());
}

#[test]
fn specialty_preflight_errors_report_row_page_and_element() {
    let directory = TestDir::new("specialty-preflight");
    let template = directory.write(
        "template.json",
        &valid_document(
            r##"{
              "type": "qr_code",
              "position": {
                "x": { "value": 10, "unit": "points" },
                "y": { "value": 10, "unit": "points" },
                "width": { "value": 10, "unit": "points" },
                "height": { "value": 10, "unit": "points" }
              },
              "value": "https://example.com"
            }"##,
        ),
    );
    let dataset = directory.write("dataset.json", "[{}]");
    let pdf = directory.path().join("output.pdf");
    let output = run(&[
        "render",
        template.to_str().unwrap(),
        dataset.to_str().unwrap(),
        pdf.to_str().unwrap(),
    ]);
    let errors = stderr(&output);

    assert!(!output.status.success());
    assert!(errors.contains("dataset row 0"));
    assert!(errors.contains("page 0, element pages[0].elements[0]"));
    assert!(errors.contains("QR code module size"));
    assert!(!pdf.exists());
}

#[test]
fn validate_with_dataset_reports_collection_item_field_paths() {
    let directory = TestDir::new("collection-item-field");
    let template = directory.write(
        "template.json",
        r#"{
          "name": "Labels",
          "document": {
            "width": { "value": 100, "unit": "points" },
            "height": { "value": 100, "unit": "points" }
          },
          "fields": [{
            "name": "labels",
            "field_type": "collection",
            "required": true,
            "fields": [{ "name": "postal_code", "field_type": "text", "required": true }]
          }],
          "pages": [{ "elements": [] }]
        }"#,
    );
    let dataset = directory.write(
        "dataset.json",
        r#"[{"labels":[{"postal_code":"10001"},{"postal_code":""}]}]"#,
    );
    let output = run(&[
        "--json",
        "validate",
        template.to_str().unwrap(),
        "--dataset",
        dataset.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(3));

    let output = run(&[
        "validate",
        template.to_str().unwrap(),
        "--dataset",
        dataset.to_str().unwrap(),
    ]);
    let errors = stderr(&output);
    assert!(!output.status.success());
    assert!(errors.contains(
        "error[dataset.empty_required_field] rows[0].labels[1].postal_code: \
         required field 'postal_code' cannot be empty"
    ));
}
