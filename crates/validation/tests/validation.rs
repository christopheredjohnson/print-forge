use print_forge_dataset::Dataset;
use print_forge_template::Template;
use print_forge_validation::{Severity, validate_job, validate_template};

fn template(json: &str) -> Template {
    serde_json::from_str(json).unwrap()
}

#[test]
fn accepts_the_business_card_fixture() {
    let template: Template =
        serde_json::from_str(include_str!("../../../examples/business-card.json")).unwrap();
    let dataset =
        Dataset::from_csv_reader(include_bytes!("../../../examples/people.csv").as_slice())
            .unwrap();

    let report = validate_job(&template, &dataset);

    assert!(report.is_valid(), "{:#?}", report.diagnostics());
    assert_eq!(report.warning_count(), 0);
}

#[test]
fn rejects_the_invalid_csv_fixture_with_exact_row_paths() {
    let template: Template =
        serde_json::from_str(include_str!("../../../examples/business-card.json")).unwrap();
    let dataset =
        Dataset::from_csv_reader(include_bytes!("../../../examples/invalid-people.csv").as_slice())
            .unwrap();

    let report = validate_job(&template, &dataset);
    let paths: Vec<_> = report
        .errors()
        .map(|diagnostic| diagnostic.path.as_str())
        .collect();

    assert_eq!(report.error_count(), 3);
    assert!(paths.contains(&"rows[0].title"));
    assert!(paths.contains(&"rows[1].last_name"));
    assert!(paths.contains(&"rows[1].title"));
}

#[test]
fn rejects_incompatible_schema_and_invalid_document() {
    let template = template(
        r#"{
          "schema_version": 2,
          "name": "Broken",
          "document": {
            "width": { "value": 0, "unit": "points" },
            "height": { "value": 100, "unit": "points" }
          },
          "pages": []
        }"#,
    );

    let report = validate_template(&template);
    let codes: Vec<_> = report.errors().map(|diagnostic| diagnostic.code).collect();

    assert!(codes.contains(&"schema.unsupported_version"));
    assert!(codes.contains(&"value.not_positive"));
    assert!(codes.contains(&"document.no_pages"));
    assert!(
        report
            .errors()
            .find(|diagnostic| diagnostic.code == "schema.unsupported_version")
            .unwrap()
            .message
            .contains("Migrate the template")
    );
}

#[test]
fn rejects_invalid_element_dimensions_and_table_widths() {
    let template = template(
        r##"{
          "name": "Invalid elements",
          "document": {
            "width": { "value": 100, "unit": "points" },
            "height": { "value": 100, "unit": "points" }
          },
          "pages": [{
            "elements": [
              {
                "type": "text",
                "position": {
                  "x": { "value": 10, "unit": "points" },
                  "y": { "value": 10, "unit": "points" },
                  "width": { "value": 0, "unit": "points" },
                  "height": { "value": 20, "unit": "points" }
                },
                "value": "invalid",
                "font_size": { "value": 0, "unit": "points" }
              },
              {
                "type": "rectangle",
                "position": {
                  "x": { "value": 10, "unit": "points" },
                  "y": { "value": 10, "unit": "points" },
                  "width": { "value": 20, "unit": "points" },
                  "height": { "value": 20, "unit": "points" }
                },
                "stroke": {
                  "width": { "value": -1, "unit": "points" }
                }
              },
              {
                "type": "table",
                "position": {
                  "x": { "value": 10, "unit": "points" },
                  "y": { "value": 10, "unit": "points" },
                  "width": { "value": 80, "unit": "points" },
                  "height": { "value": 80, "unit": "points" }
                },
                "source": "items",
                "columns": [
                  { "field": "name", "header": "Name", "width": { "type": "percent", "value": 40 } },
                  { "field": "price", "header": "Price", "width": { "type": "percent", "value": 40 } }
                ]
              }
            ]
          }]
        }"##,
    );

    let report = validate_template(&template);
    let paths: Vec<_> = report
        .errors()
        .map(|diagnostic| diagnostic.path.as_str())
        .collect();

    assert!(paths.contains(&"pages[0].elements[0].position.width"));
    assert!(paths.contains(&"pages[0].elements[0].font_size"));
    assert!(paths.contains(&"pages[0].elements[1].stroke.width"));
    assert!(paths.contains(&"pages[0].elements[2].columns"));
}

#[test]
fn reports_empty_datasets_and_missing_required_fields_with_row_paths() {
    let template = template(
        r#"{
          "name": "Required fields",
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

    let empty_report = validate_job(&template, &Dataset::default());
    assert!(
        empty_report
            .errors()
            .any(|diagnostic| diagnostic.code == "dataset.empty")
    );

    let dataset = Dataset::from_json_reader(r#"[{"customer":{}}]"#.as_bytes()).unwrap();
    let report = validate_job(&template, &dataset);
    let diagnostic = report
        .errors()
        .find(|diagnostic| diagnostic.code == "dataset.missing_required_field")
        .unwrap();

    assert_eq!(diagnostic.path, "rows[0].customer.name");
}

#[test]
fn warns_when_an_element_exceeds_the_page_and_bleed() {
    let template = template(
        r##"{
          "name": "Clipped",
          "document": {
            "width": { "value": 100, "unit": "points" },
            "height": { "value": 100, "unit": "points" },
            "bleed": { "value": 5, "unit": "points" }
          },
          "pages": [{
            "elements": [{
              "type": "text",
              "position": {
                "x": { "value": 90, "unit": "points" },
                "y": { "value": 90, "unit": "points" },
                "width": { "value": 20, "unit": "points" },
                "height": { "value": 20, "unit": "points" }
              },
              "value": "clipped",
              "font_size": { "value": 10, "unit": "points" }
            }]
          }]
        }"##,
    );

    let report = validate_template(&template);
    let diagnostic = report
        .diagnostics()
        .iter()
        .find(|diagnostic| diagnostic.code == "element.outside_bleed")
        .unwrap();

    assert_eq!(diagnostic.severity, Severity::Warning);
    assert_eq!(diagnostic.path, "pages[0].elements[0].position");
}

#[test]
fn rejects_invalid_font_and_text_layout_settings() {
    let template = template(
        r#"{
          "name": "Invalid typography",
          "document": {
            "width": { "value": 100, "unit": "points" },
            "height": { "value": 100, "unit": "points" }
          },
          "fonts": [
            { "name": "Fixture", "regular": "" },
            { "name": "Fixture", "regular": "font.ttf" }
          ],
          "pages": [{
            "elements": [{
              "type": "text",
              "position": {
                "x": { "value": 10, "unit": "points" },
                "y": { "value": 10, "unit": "points" },
                "width": { "value": 80, "unit": "points" },
                "height": { "value": 20, "unit": "points" }
              },
              "value": "text",
              "font_size": { "value": 10, "unit": "points" },
              "line_height": { "value": 0, "unit": "points" },
              "min_font_size": { "value": 12, "unit": "points" }
            }]
          }]
        }"#,
    );

    let report = validate_template(&template);
    let codes: Vec<_> = report.errors().map(|diagnostic| diagnostic.code).collect();

    assert!(codes.contains(&"font.empty_source"));
    assert!(codes.contains(&"font.duplicate_name"));
    assert!(codes.contains(&"value.not_positive"));
    assert!(codes.contains(&"text.invalid_min_font_size"));
}

#[test]
fn rejects_invalid_print_colors_and_empty_metadata() {
    let template = template(
        r##"{
          "name": "Invalid print settings",
          "document": {
            "width": { "value": 100, "unit": "points" },
            "height": { "value": 100, "unit": "points" },
            "metadata": { "author": "", "keywords": [""] }
          },
          "pages": [{
            "elements": [{
              "type": "rectangle",
              "position": {
                "x": { "value": 10, "unit": "points" },
                "y": { "value": 10, "unit": "points" },
                "width": { "value": 20, "unit": "points" },
                "height": { "value": 20, "unit": "points" }
              },
              "fill": "cmyk(0, 0%, 0%, 0%)",
              "stroke": {
                "width": { "value": 1, "unit": "points" },
                "color": "rgb(300, 0, 0)"
              }
            }]
          }]
        }"##,
    );

    let report = validate_template(&template);
    let paths: Vec<_> = report
        .errors()
        .map(|diagnostic| diagnostic.path.as_str())
        .collect();

    assert!(paths.contains(&"document.metadata.author"));
    assert!(paths.contains(&"document.metadata.keywords[0]"));
    assert!(paths.contains(&"pages[0].elements[0].fill"));
    assert!(paths.contains(&"pages[0].elements[0].stroke.color"));
}

#[test]
fn rejects_invalid_flow_layout_contracts() {
    let template = template(
        r##"{
          "name": "Invalid flow",
          "document": {
            "width": { "value": 100, "unit": "points" },
            "height": { "value": 100, "unit": "points" }
          },
          "pages": [{
            "header": [{ "type": "page_break" }],
            "elements": [{
              "type": "stack",
              "direction": "horizontal",
              "position": {
                "x": { "value": 10, "unit": "points" },
                "y": { "value": 10, "unit": "points" },
                "width": { "value": 80, "unit": "points" },
                "height": { "value": 40, "unit": "points" }
              },
              "padding": { "value": 20, "unit": "points" },
              "orphans": 0,
              "keep_together": true,
              "children": [
                {
                  "type": "text",
                  "value": "missing horizontal size",
                  "font_size": { "value": 10, "unit": "points" }
                },
                { "type": "page_break" }
              ]
            }]
          }]
        }"##,
    );

    let report = validate_template(&template);
    let codes = report
        .errors()
        .map(|diagnostic| diagnostic.code)
        .collect::<Vec<_>>();

    assert!(codes.contains(&"flow.page_break_in_repeating_content"));
    assert!(codes.contains(&"flow.padding_exceeds_bounds"));
    assert!(codes.contains(&"flow.invalid_orphans"));
    assert!(codes.contains(&"flow.keep_together_page_break"));
    assert!(codes.contains(&"flow.missing_size_hint"));
    assert!(codes.contains(&"flow.page_break_in_horizontal_stack"));

    let context = |code: &str| {
        let diagnostic = report
            .errors()
            .find(|diagnostic| diagnostic.code == code)
            .unwrap();
        (
            diagnostic.row_index,
            diagnostic.page_index,
            diagnostic.element_path.as_deref(),
        )
    };
    assert_eq!(
        context("flow.page_break_in_repeating_content"),
        (None, Some(0), Some("pages[0].header[0]"))
    );
    assert_eq!(
        context("flow.invalid_orphans"),
        (None, Some(0), Some("pages[0].elements[0]"))
    );
    assert_eq!(
        context("flow.missing_size_hint"),
        (None, Some(0), Some("pages[0].elements[0].children[0]"))
    );
}

#[test]
fn template_level_diagnostics_have_no_page_or_element_context() {
    let template = template(
        r#"{
          "name": " ",
          "document": {
            "width": { "value": 100, "unit": "points" },
            "height": { "value": 100, "unit": "points" }
          },
          "pages": [{ "elements": [] }]
        }"#,
    );

    let report = validate_template(&template);
    let diagnostic = report
        .errors()
        .find(|diagnostic| diagnostic.code == "template.empty_name")
        .unwrap();

    assert_eq!(diagnostic.row_index, None);
    assert_eq!(diagnostic.page_index, None);
    assert_eq!(diagnostic.element_path, None);
}

#[test]
fn row_diagnostics_carry_typed_row_page_and_element_context() {
    let template = template(
        r##"{
          "name": "Row context",
          "document": {
            "width": { "value": 100, "unit": "points" },
            "height": { "value": 100, "unit": "points" }
          },
          "fields": [
            { "name": "title", "field_type": "text", "required": true }
          ],
          "pages": [
            { "elements": [] },
            {
              "header": [{
                "type": "table",
                "position": {
                  "x": { "value": 10, "unit": "points" },
                  "y": { "value": 10, "unit": "points" },
                  "width": { "value": 80, "unit": "points" },
                  "height": { "value": 80, "unit": "points" }
                },
                "source": "items",
                "columns": [
                  { "field": "name", "header": "Name", "width": { "type": "percent", "value": 100 } }
                ]
              }],
              "elements": []
            }
          ]
        }"##,
    );
    let dataset =
        Dataset::from_json_reader(r#"[{"title":"ok","items":[]},{"title":"ok"}]"#.as_bytes())
            .unwrap();

    let report = validate_job(&template, &dataset);
    let table = report
        .errors()
        .find(|diagnostic| diagnostic.code == "table.missing_source")
        .unwrap();
    assert_eq!(table.path, "rows[1].items");
    assert_eq!(table.row_index, Some(1));
    assert_eq!(table.page_index, Some(1));
    assert_eq!(table.element_path.as_deref(), Some("pages[1].header[0]"));

    let dataset = Dataset::from_json_reader(r#"[{"items":[]}]"#.as_bytes()).unwrap();
    let report = validate_job(&template, &dataset);
    let field = report
        .errors()
        .find(|diagnostic| diagnostic.code == "dataset.missing_required_field")
        .unwrap();
    assert_eq!(field.row_index, Some(0));
    assert_eq!(field.page_index, None);
    assert_eq!(field.element_path, None);
}

#[test]
fn validates_specialty_element_scan_constraints() {
    let valid_template: Template =
        serde_json::from_str(include_str!("../../../examples/specialty-elements.json")).unwrap();
    let dataset = Dataset::from_json_reader(
        include_bytes!("../../../examples/specialty-elements-data.json").as_slice(),
    )
    .unwrap();
    assert!(validate_job(&valid_template, &dataset).is_valid());

    let invalid = template(
        r##"{
          "name": "Unsafe codes",
          "document": {
            "width": { "value": 200, "unit": "points" },
            "height": { "value": 200, "unit": "points" }
          },
          "pages": [{ "elements": [
            {
              "type": "qr_code",
              "position": {
                "x": { "value": 10, "unit": "points" },
                "y": { "value": 100, "unit": "points" },
                "width": { "value": 80, "unit": "points" },
                "height": { "value": 70, "unit": "points" }
              },
              "value": "value",
              "quiet_zone": 2,
              "color": "red"
            },
            {
              "type": "barcode",
              "position": {
                "x": { "value": 10, "unit": "points" },
                "y": { "value": 20, "unit": "points" },
                "width": { "value": 180, "unit": "points" },
                "height": { "value": 10, "unit": "points" }
              },
              "value": "PF-1",
              "quiet_zone": 4
            }
          ] }]
        }"##,
    );
    let report = validate_template(&invalid);
    let codes = report
        .errors()
        .map(|diagnostic| diagnostic.code)
        .collect::<Vec<_>>();

    assert!(codes.contains(&"qr_code.quiet_zone"));
    assert!(codes.contains(&"qr_code.not_square"));
    assert!(codes.contains(&"color.invalid"));
    assert!(codes.contains(&"barcode.quiet_zone"));
    assert!(codes.contains(&"barcode.too_short"));
}

#[test]
fn validates_repeater_sources_and_nested_item_table_data() {
    let template = template(
        r##"{
          "name": "Repeated items",
          "document": {
            "width": { "value": 200, "unit": "points" },
            "height": { "value": 200, "unit": "points" }
          },
          "pages": [{ "elements": [{
            "type": "repeater",
            "source": "catalog.sections",
            "layout": "vertical",
            "template": {
              "type": "group",
              "position": {
                "x": { "value": 10, "unit": "points" },
                "y": { "value": 110, "unit": "points" },
                "width": { "value": 180, "unit": "points" },
                "height": { "value": 80, "unit": "points" }
              },
              "children": [{
                "type": "text",
                "position": {
                  "x": { "value": 5, "unit": "points" },
                  "y": { "value": 5, "unit": "points" },
                  "width": { "value": 170, "unit": "points" },
                  "height": { "value": 20, "unit": "points" }
                },
                "value": "{{name}} / {{root.company}} / {{index}}",
                "font_size": { "value": 10, "unit": "points" }
              }]
            }
          }] }]
        }"##,
    );
    let valid = Dataset::from_json_reader(
        r#"[{"company":"Forge","catalog":{"sections":[{"name":"One"}]}}]"#.as_bytes(),
    )
    .unwrap();
    assert!(validate_job(&template, &valid).is_valid());

    let invalid = Dataset::from_json_reader(
        r#"[{"company":"Forge","catalog":{"sections":{"name":"One"}}}]"#.as_bytes(),
    )
    .unwrap();
    let report = validate_job(&template, &invalid);
    let diagnostic = report
        .errors()
        .find(|diagnostic| diagnostic.code == "repeater.invalid_source")
        .unwrap();
    assert_eq!(diagnostic.path, "rows[0].catalog.sections");
}

#[test]
fn accepts_mixed_width_tables_and_scalar_formatted_cells() {
    let template = template(
        r##"{
          "name": "Valid table",
          "document": {
            "width": { "value": 120, "unit": "points" },
            "height": { "value": 160, "unit": "points" }
          },
          "fields": [
            { "name": "items", "field_type": "collection", "required": true }
          ],
          "pages": [{ "elements": [{
            "type": "table",
            "position": {
              "x": { "value": 10, "unit": "points" },
              "y": { "value": 10, "unit": "points" },
              "width": { "value": 100, "unit": "points" },
              "height": { "value": 140, "unit": "points" }
            },
            "source": "items",
            "header": true,
            "header_background": "#EEEEEE",
            "alternate_row_background": "rgb(248, 248, 248)",
            "border": {
              "width": { "value": 0.5, "unit": "points" },
              "color": "#333333"
            },
            "columns": [
              {
                "field": "description",
                "header": "Description",
                "width": {
                  "type": "fixed",
                  "value": { "value": 40, "unit": "points" }
                }
              },
              {
                "field": "amount",
                "header": "Amount",
                "width": { "type": "percent", "value": 60 },
                "align": "right",
                "format": { "type": "currency", "symbol": "$", "decimals": 2 }
              }
            ]
          }] }]
        }"##,
    );
    let dataset = Dataset::from_json_reader(
        r#"[{"items":[{"description":"Paper","amount":1234.5}]}]"#.as_bytes(),
    )
    .unwrap();

    let report = validate_job(&template, &dataset);
    assert!(report.is_valid(), "{:#?}", report.diagnostics());
}

#[test]
fn rejects_invalid_table_formats_and_nested_cell_content() {
    let template = template(
        r##"{
          "name": "Invalid table data",
          "document": {
            "width": { "value": 120, "unit": "points" },
            "height": { "value": 160, "unit": "points" }
          },
          "pages": [{ "elements": [{
            "type": "table",
            "position": {
              "x": { "value": 10, "unit": "points" },
              "y": { "value": 10, "unit": "points" },
              "width": { "value": 100, "unit": "points" },
              "height": { "value": 140, "unit": "points" }
            },
            "source": "items",
            "columns": [
              {
                "field": "amount",
                "header": "Amount",
                "width": { "type": "percent", "value": 30 },
                "format": { "type": "currency", "symbol": "", "decimals": 13 }
              },
              {
                "field": "date",
                "header": "Date",
                "width": { "type": "percent", "value": 30 },
                "format": { "type": "date", "style": "us" }
              },
              {
                "field": "details",
                "header": "Details",
                "width": { "type": "percent", "value": 40 }
              }
            ]
          }] }]
        }"##,
    );
    let dataset = Dataset::from_json_reader(
        r#"[{"items":[{"amount":"not-a-number","date":"2026-02-30","details":{"nested":true}}]}]"#
            .as_bytes(),
    )
    .unwrap();

    let report = validate_job(&template, &dataset);
    let codes = report
        .errors()
        .map(|diagnostic| diagnostic.code)
        .collect::<Vec<_>>();
    assert!(codes.contains(&"table.invalid_format"));
    assert!(codes.contains(&"table.invalid_number"));
    assert!(codes.contains(&"table.invalid_date"));
    assert!(codes.contains(&"table.nested_cell"));
}

#[test]
fn rejects_negative_repeater_gaps() {
    let template = template(
        r##"{
          "name": "Gapped labels",
          "document": {
            "width": { "value": 200, "unit": "points" },
            "height": { "value": 200, "unit": "points" }
          },
          "pages": [{ "elements": [{
            "type": "repeater",
            "source": "labels",
            "layout": "grid",
            "gap_x": { "value": 2, "unit": "millimeters" },
            "gap_y": { "value": -1, "unit": "points" },
            "template": {
              "type": "rectangle",
              "position": {
                "x": { "value": 10, "unit": "points" },
                "y": { "value": 110, "unit": "points" },
                "width": { "value": 50, "unit": "points" },
                "height": { "value": 50, "unit": "points" }
              }
            }
          }] }]
        }"##,
    );
    let report = validate_template(&template);
    let errors = report
        .errors()
        .map(|diagnostic| (diagnostic.code, diagnostic.path.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(errors, [("value.negative", "pages[0].elements[0].gap_y")]);
}

fn collection_template(item_fields: &str) -> Template {
    template(&format!(
        r#"{{
          "name": "Labels",
          "document": {{
            "width": {{ "value": 100, "unit": "points" }},
            "height": {{ "value": 100, "unit": "points" }}
          }},
          "fields": [{{
            "name": "labels",
            "field_type": "collection",
            "required": true,
            "fields": {item_fields}
          }}],
          "pages": [{{ "elements": [] }}]
        }}"#
    ))
}

#[test]
fn validates_required_item_fields_in_collections() {
    let template = collection_template(
        r#"[
          { "name": "name", "field_type": "text", "required": true },
          { "name": "address.postal_code", "field_type": "text", "required": true },
          { "name": "copies", "field_type": "number" }
        ]"#,
    );
    assert!(validate_template(&template).is_valid());

    let valid = Dataset::from_json_reader(
        r#"[{"labels":[
          {"name":"Ada","address":{"postal_code":"10001"},"copies":2},
          {"name":"Grace","address":{"postal_code":"20002"}}
        ]}]"#
            .as_bytes(),
    )
    .unwrap();
    assert!(validate_job(&template, &valid).is_valid());

    let invalid = Dataset::from_json_reader(
        r#"[
          {"labels":[{"name":"Ada","address":{"postal_code":"10001"}}]},
          {"labels":[
            {"name":"Ada","address":{"postal_code":"10001"}},
            {"name":" ","address":{}},
            "not an object",
            {"name":"Linus","address":{"postal_code":null},"copies":"many"}
          ]}
        ]"#
        .as_bytes(),
    )
    .unwrap();
    let report = validate_job(&template, &invalid);
    let errors = report
        .errors()
        .map(|diagnostic| {
            (
                diagnostic.code,
                diagnostic.path.as_str(),
                diagnostic.row_index,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        errors,
        [
            (
                "dataset.empty_required_field",
                "rows[1].labels[1].name",
                Some(1)
            ),
            (
                "dataset.missing_required_field",
                "rows[1].labels[1].address.postal_code",
                Some(1)
            ),
            (
                "dataset.invalid_collection_item",
                "rows[1].labels[2]",
                Some(1)
            ),
            (
                "dataset.empty_required_field",
                "rows[1].labels[3].address.postal_code",
                Some(1)
            ),
            (
                "dataset.invalid_field_type",
                "rows[1].labels[3].copies",
                Some(1)
            ),
        ]
    );
    assert!(
        report
            .errors()
            .any(|diagnostic| diagnostic.message
                == "required field 'address.postal_code' is missing")
    );
}

#[test]
fn collections_without_item_fields_keep_their_existing_behavior() {
    let template = template(
        r#"{
          "name": "Labels",
          "document": {
            "width": { "value": 100, "unit": "points" },
            "height": { "value": 100, "unit": "points" }
          },
          "fields": [{ "name": "labels", "field_type": "collection", "required": true }],
          "pages": [{ "elements": [] }]
        }"#,
    );
    assert!(template.fields[0].fields.is_empty());
    let dataset =
        Dataset::from_json_reader(r#"[{"labels":[{"postal_code":""}, 3]}]"#.as_bytes()).unwrap();
    assert!(validate_job(&template, &dataset).is_valid());
}

#[test]
fn rejects_item_fields_on_non_collections_and_duplicate_item_names() {
    let template = template(
        r#"{
          "name": "Labels",
          "document": {
            "width": { "value": 100, "unit": "points" },
            "height": { "value": 100, "unit": "points" }
          },
          "fields": [
            {
              "name": "title",
              "field_type": "text",
              "fields": [{ "name": "x", "field_type": "text" }]
            },
            {
              "name": "labels",
              "field_type": "collection",
              "fields": [
                { "name": "postal_code", "field_type": "text" },
                { "name": "postal_code", "field_type": "text" },
                { "name": "", "field_type": "text" }
              ]
            }
          ],
          "pages": [{ "elements": [] }]
        }"#,
    );
    let report = validate_template(&template);
    let errors = report
        .errors()
        .map(|diagnostic| (diagnostic.code, diagnostic.path.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        errors,
        [
            ("field.item_fields_not_collection", "fields[0].fields"),
            ("field.duplicate_name", "fields[1].fields[1].name"),
            ("field.empty_name", "fields[1].fields[2].name"),
        ]
    );
}
