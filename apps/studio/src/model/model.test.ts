import { describe, expect, it } from "vitest";
import type { CheckResponse } from "../api";
import { summarize } from "../session";
import { allIssues } from "./checks";
import { parseCsv, toCsv } from "./csv";
import { createProject } from "./project";
import { buildJob, buildTemplate } from "./template";
import { insertToken, tokensIn } from "./tokens";
import type { Project, TextElement } from "./types";
import { formatLength, parseLength } from "./units";

const text = (over: Partial<TextElement>): TextElement => ({
  id: "t1", type: "text", x: 0.5, y: 0.25, w: 2, h: 0.3, locked: false,
  value: "{{name}}", fontFamily: "liberation-sans", fontSize: 12, bold: false, italic: false, align: "left", color: "#000000", overflow: "error", ...over,
});

function cardProject(): Project {
  const p = createProject("card", "Cards", "us", false);
  p.elements = [text({ id: "name" }), text({ id: "title", y: 0.7, value: "{{title}}" })];
  p.data = parseCsv("name,title\nAda,Engineer\nGrace,\n", "people.csv");
  return p;
}

const num = (value: unknown) => (value as { value: number }).value;

describe("csv", () => {
  it("parses quoted cells, CRLF, and BOMs and round-trips", () => {
    const table = parseCsv('﻿name,address\r\n"Lovelace, Ada","12 ""Engine"" Way"\r\n\r\n', "x.csv");
    expect(table.columns).toEqual(["name", "address"]);
    expect(table.rows).toEqual([["Lovelace, Ada", '12 "Engine" Way']]);
    expect(parseCsv(toCsv(table), "x.csv").rows).toEqual(table.rows);
  });
});

describe("tokens", () => {
  it("finds and inserts field tokens", () => {
    expect(tokensIn("{{ first }} {{last}}")).toEqual(["first", "last"]);
    expect(insertToken("Hello", "name")).toBe("Hello {{name}}");
    expect(insertToken("Hi !", "name", 3)).toBe("Hi {{name}}!");
  });
});

describe("units", () => {
  it("formats and parses millimetres", () => {
    expect(formatLength(1, "mm")).toBe("25.4");
    expect(parseLength("25.4", "mm")).toBeCloseTo(1);
    expect(parseLength("abc", "in")).toBeNull();
  });
});

describe("template export", () => {
  it("flips top-left Studio coordinates to the engine's lower-left origin", () => {
    const template = buildTemplate(cardProject());
    const [first] = (template.pages as { elements: Record<string, unknown>[] }[])[0].elements;
    const position = first.position as Record<string, unknown>;
    expect(num(position.x)).toBe(0.5);
    // 2 in card height − 0.25 in top − 0.3 in height
    expect(num(position.y)).toBeCloseTo(1.45);
    expect(template.fields).toEqual([
      { name: "name", field_type: "text", required: true },
      { name: "title", field_type: "text", required: true },
    ]);
  });

  it("marks optional fields as not required", () => {
    const p = cardProject();
    p.optional = ["title"];
    expect((buildTemplate(p).fields as { required: boolean }[])[1].required).toBe(false);
  });

  it("lays labels out as a grid repeater with the stock's gutters as gaps", () => {
    const p = createProject("label", "Labels", "ship10", false);
    p.elements = [text({ x: 0.1, y: 0.1, w: 3.8, h: 0.3 })];
    p.data = parseCsv("name\nAda\nGrace\n", "l.csv");
    const job = buildJob(p);
    expect(job.rows).toEqual([{ labels: [{ name: "Ada" }, { name: "Grace" }] }]);
    const repeater = (job.template.pages as { elements: Record<string, Record<string, unknown>>[] }[])[0].elements[0];
    const group = repeater.template as Record<string, Record<string, unknown>>;
    // The group is one 4 in label at the stock margin; the 3/16 in gutter is the repeater's gap.
    expect(num(group.position.width)).toBeCloseTo(4);
    expect(num(group.position.x)).toBeCloseTo(0.15625);
    expect(num(repeater.gap_x)).toBeCloseTo(0.1875);
    expect(repeater.gap_y).toBeUndefined();
    // Children are placed relative to the label itself.
    const child = (group.children as unknown as Record<string, Record<string, unknown>>[])[0];
    expect(num(child.position.x)).toBeCloseTo(0.1);
    // Two labels and one gap fit across the 8.5 in page.
    expect(num(group.position.x) + 2 * num(group.position.width) + num(repeater.gap_x)).toBeLessThanOrEqual(8.5);
  });

  it("renders only the selected records", () => {
    expect(buildJob(cardProject(), { records: [1] }).rows).toEqual([{ name: "Grace", title: "" }]);
  });
});

describe("checks", () => {
  it("maps engine diagnostics and layout failures back to records and elements", () => {
    const p = cardProject();
    const response: CheckResponse = {
      ok: false,
      diagnostics: [],
      rows: [
        { row_index: 0, diagnostics: [], layout: { code: "text.overflow", message: "layout failed", element_path: "pages[0].elements[1]", element_index: 1 } },
        { row_index: 1, diagnostics: [{ severity: "error", phase: "validation", code: "dataset.empty_required_field", path: "rows[1].title", row_index: 1, message: "required field 'title' cannot be empty" }] },
      ],
    };
    const issues = allIssues(p, p, response);
    const overflow = issues.find((i) => i.code === "text.overflow")!;
    expect(overflow).toMatchObject({ record: 0, elementId: "title", source: "engine" });
    expect(overflow.fixes.map((f) => f.action.kind)).toContain("shrink");
    const empty = issues.find((i) => i.code === "dataset.empty_required_field")!;
    expect(empty).toMatchObject({ record: 1, message: "“title” is empty for record 2 (Grace)." });
  });

  it("words PDF preflight failures for authors", () => {
    const p = cardProject();
    const response: CheckResponse = {
      ok: false,
      diagnostics: [],
      rows: [{ row_index: 0, diagnostics: [{ severity: "error", phase: "preflight", code: "pdf.failed", row_index: 0, message: "failed to render dataset row 0: image is below 300 DPI" }] }],
    };
    const issue = allIssues(p, p, response).find((i) => i.code === "pdf.failed")!;
    expect(issue).toMatchObject({ record: 0, message: "Print-ready check: Image is below 300 DPI." });
  });

  it("declares label item fields so the engine checks each label's required values", () => {
    const p = createProject("label", "Labels", "addr30", false);
    p.elements = [text({ x: 0.1, y: 0.1, w: 2.4, h: 0.3, value: "{{name}} {{zip}}" })];
    p.data = parseCsv("name,zip,notes\nAda,123,\nGrace,,\n", "l.csv");
    p.optional = ["name"];
    const fields = buildTemplate(p).fields as { name: string; fields: { name: string; required: boolean }[] }[];
    expect(fields[0].name).toBe("labels");
    expect(fields[0].fields).toEqual([
      { name: "name", field_type: "text", required: false },
      { name: "zip", field_type: "text", required: true },
      { name: "notes", field_type: "text", required: false },
    ]);

    const response: CheckResponse = {
      ok: false,
      diagnostics: [],
      rows: [{ row_index: 0, diagnostics: [{ severity: "error", phase: "validation", code: "dataset.empty_required_field", path: "rows[0].labels[1].zip", row_index: 0, message: "required field 'zip' cannot be empty" }] }],
    };
    const empty = allIssues(p, p, response).find((i) => i.code === "dataset.empty_required_field")!;
    expect(empty).toMatchObject({ record: 1, message: "“zip” is empty for record 2 (Grace)." });
    expect(empty.fixes.map((f) => f.action.kind)).toEqual(["editRecord", "allowEmpty"]);
  });

  it("points label overflow at the element the engine names", () => {
    const p = createProject("label", "Labels", "addr30", false);
    p.elements = [text({ id: "name" }), text({ id: "address", y: 0.5, value: "{{address}}" })];
    p.data = parseCsv("name,address\nAda,1 Short St\nGrace,A very long address\n", "l.csv");
    const response: CheckResponse = {
      ok: false,
      diagnostics: [],
      rows: [{ row_index: 0, diagnostics: [], layout: { code: "text.overflow", message: "layout failed: text exceeds its absolute bounds", element_path: "pages[0].elements[0].items[1].template.children[1]", element_index: 0, item_index: 1 } }],
    };
    const overflow = allIssues(p, p, response).find((i) => i.code === "text.overflow")!;
    expect(overflow).toMatchObject({ record: 1, elementId: "address" });
    expect(overflow.fixes.map((f) => f.action.kind)).toContain("shrink");
  });

  it("flags fields that are not in the data and text outside the safe area", () => {
    const p = cardProject();
    p.elements.push(text({ id: "edge", x: 0, y: 0, value: "{{phone}}" }));
    const codes = allIssues(p, null, null).map((i) => i.code);
    expect(codes).toContain("field.unknown");
    expect(codes).toContain("element.outside_safe_area");
  });

  it("drops engine issues for elements that have since been deleted", () => {
    const p = cardProject();
    const response: CheckResponse = { ok: false, diagnostics: [], rows: [{ row_index: 0, diagnostics: [], layout: { code: "text.overflow", message: "", element_path: "pages[0].elements[1]", element_index: 1 } }] };
    const current = { ...p, elements: p.elements.slice(0, 1) };
    expect(allIssues(current, p, response).some((i) => i.code === "text.overflow")).toBe(false);
  });
});

describe("session metrics", () => {
  it("measures time to the PDF the moderator marked correct", () => {
    const at = (s: number) => new Date(Date.UTC(2026, 0, 1, 0, 0, s)).toISOString();
    const summary = summarize([
      { t: at(0), type: "task_start", task: "T1" },
      { t: at(30), type: "export_blocked", task: "T1" },
      { t: at(90), type: "pdf_created", task: "T1" },
      { t: at(95), type: "task_outcome", task: "T1", outcome: "incorrect" },
      { t: at(150), type: "pdf_created", task: "T1" },
      { t: at(160), type: "task_outcome", task: "T1", outcome: "correct" },
    ]);
    expect(summary.T1).toMatchObject({ seconds_to_first_pdf: 90, seconds_to_first_correct_pdf: 150, pdfs_created: 2, exports_blocked_by_errors: 1, outcome: "correct" });
  });

  it("does not record a correct time when no PDF was produced", () => {
    const summary = summarize([
      { t: "2026-01-01T00:00:00.000Z", type: "task_start", task: "T2" },
      { t: "2026-01-01T00:01:00.000Z", type: "task_outcome", task: "T2", outcome: "correct" },
    ]);
    expect(summary.T2.seconds_to_first_correct_pdf).toBeNull();
  });
});
