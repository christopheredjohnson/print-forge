/** Conversion from the Studio model to a Print Forge template and dataset. */
import { geometry } from "./geometry";
import { UPLOAD_PREFIX, usesUploads } from "./image";
import { recordObject, requiredFields } from "./project";
import { toCsv } from "./csv";
import { round } from "./units";
import type { Project, StudioElement } from "./types";

export const FONT_FAMILY = "studio-sans";
/** Paths resolve against the Studio server's asset directory (examples/ by default). */
export const FONT_REGULAR = "assets/fonts/Helvetica.ttf";
export const FONT_BOLD = "assets/fonts/Helvetica-Bold.ttf";

type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
export type TemplateJson = { [key: string]: Json };
export type Row = { [key: string]: Json };

const inches = (value: number): Json => ({ value: round(value), unit: "inches" });
const points = (value: number): Json => ({ value: round(value, 3), unit: "points" });
const hex = (color: string) => color.toUpperCase();

/** Convert one element. Studio is top-left/y-down; Print Forge is lower-left/y-up
 * within a frame (the card, or one label) of height `frameH`. */
export function exportElement(el: StudioElement, frameH: number): TemplateJson {
  const position = (h: number): Json => ({
    x: inches(el.x),
    y: inches(frameH - el.y - h),
    width: inches(el.w),
    height: inches(h),
  });
  switch (el.type) {
    case "text": {
      const out: TemplateJson = {
        type: "text",
        position: position(el.h),
        value: el.value,
        font_size: points(el.fontSize),
        font: FONT_FAMILY,
        color: hex(el.color),
      };
      if (el.bold) out.font_style = "bold";
      if (el.align !== "left") out.align = el.align;
      if (el.overflow !== "error") out.overflow = el.overflow;
      return out;
    }
    case "rect": {
      const out: TemplateJson = { type: "rectangle", position: position(el.h) };
      if (el.fill) out.fill = hex(el.fill);
      if (el.stroke > 0) out.stroke = { width: points(el.stroke), color: hex(el.color) };
      return out;
    }
    case "line": {
      const y = frameH - el.y;
      return { type: "line", x1: inches(el.x), y1: inches(y), x2: inches(el.x + el.w), y2: inches(y), width: points(el.stroke), color: hex(el.color) };
    }
    case "qr":
      return { type: "qr_code", position: position(el.h), value: el.value, error_correction: "medium", color: hex(el.color), background: "#FFFFFF" };
    case "image": {
      // PNG and JPEG are `image` elements; SVGs stay vector as `svg` elements.
      const out: TemplateJson = { type: el.format === "svg" ? "svg" : "image", position: position(el.h), source: el.src };
      if (el.fit !== "contain") out.fit = el.fit;
      return out;
    }
  }
}

export function buildTemplate(project: Project): TemplateJson {
  const g = geometry(project);
  const font: TemplateJson = { name: FONT_FAMILY, regular: FONT_REGULAR };
  if (project.elements.some((e) => e.type === "text" && e.bold)) font.bold = FONT_BOLD;
  const metadata = { title: project.name, author: "Print Forge Studio" };

  const required = new Set(requiredFields(project));
  const fields = (project.data?.columns ?? []).map((name) => ({ name, field_type: "text", required: required.has(name) }));
  if (project.kind === "card") {
    return {
      schema_version: 1,
      name: project.name,
      document: { width: inches(g.w), height: inches(g.h), bleed: inches(g.bleed), metadata },
      fields,
      fonts: [font],
      pages: [{ elements: project.elements.map((e) => exportElement(e, g.h)) }],
    };
  }

  // Labels: a grid repeater over the `labels` collection. Each item declares the
  // data columns as fields, so the engine checks required values per label, and
  // the stock's gutters become the repeater's gap_x / gap_y.
  const s = g.stock!;
  const labels: TemplateJson = { name: "labels", field_type: "collection", required: true };
  if (fields.length) labels.fields = fields;
  const repeater: TemplateJson = {
    type: "repeater",
    source: "labels",
    layout: "grid",
    template: {
      type: "group",
      position: { x: inches(s.left), y: inches(s.pageH - s.top - s.h), width: inches(s.w), height: inches(s.h) },
      children: project.elements.map((e) => exportElement(e, s.h)),
    },
  };
  if (s.gapX > 0) repeater.gap_x = inches(s.gapX);
  if (s.gapY > 0) repeater.gap_y = inches(s.gapY);
  return {
    schema_version: 1,
    name: project.name,
    document: { width: inches(s.pageW), height: inches(s.pageH), metadata },
    fields: [labels],
    fonts: [font],
    pages: [{ elements: [repeater] }],
  };
}

function records(project: Project, selection?: number[]): Row[] {
  const count = project.data?.rows.length ?? 0;
  const indices = selection ?? Array.from({ length: count }, (_, i) => i);
  return indices.map((i) => recordObject(project, i)).filter((r): r is Record<string, string> => r !== null);
}

/** Dataset rows for the engine: one row per card, or one row holding all labels. */
export function buildRows(project: Project, selection?: number[]): Row[] {
  const items = records(project, selection);
  if (project.kind === "card") return items.length ? items : [{}];
  return [{ labels: items }];
}

export interface Job {
  template: TemplateJson;
  rows: Row[];
  print_ready: boolean;
  /** Whose uploads `uploads/…` image paths name; sent only when the design has images. */
  project?: string;
}

/** Cards go to commercial printers, so they default to print-ready (PDF/X-4); labels print in the office. */
export function defaultPrintReady(project: Project): boolean {
  return project.kind === "card";
}

export function buildJob(project: Project, options: { printReady?: boolean; records?: number[] } = {}): Job {
  const job: Job = { template: buildTemplate(project), rows: buildRows(project, options.records), print_ready: options.printReady ?? false };
  if (usesUploads(project)) job.project = project.id;
  return job;
}

export function slug(text: string): string {
  return text.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "project";
}

export function datasetFile(project: Project): { name: string; text: string; type: string } {
  if (project.kind === "card" && project.data) return { name: `${slug(project.name)}.csv`, text: toCsv(project.data), type: "text/csv" };
  return { name: `${slug(project.name)}-data.json`, text: JSON.stringify(buildRows(project), null, 2) + "\n", type: "application/json" };
}

export function cliCommand(project: Project, printReady: boolean): string {
  const t = `examples/${slug(project.name)}.json`;
  const d = `examples/${datasetFile(project).name}`;
  const images = [...new Set(project.elements.flatMap((e) => (e.type === "image" ? [e.src.slice(UPLOAD_PREFIX.length)] : [])))];
  return [
    "# Save both downloads into examples/ so font paths resolve.",
    ...(images.length ? [`# Save the images (${images.join(", ")}) into examples/uploads/.`] : []),
    `cargo run -- validate ${t} --dataset ${d}`,
    `cargo run -- render ${t} ${d} output/pdf/${slug(project.name)}.pdf${printReady ? " --print-ready" : ""}`,
  ].join("\n");
}
