/** Conversion from the Studio model to a Print Forge template and dataset. */
import { geometry } from "./geometry";
import { recordObject, usedFields } from "./project";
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
 * within a frame of height `frameH`. `dx`/`dy` offset the element inside that frame. */
export function exportElement(el: StudioElement, frameH: number, dx = 0, dy = 0): TemplateJson {
  const position = (h: number): Json => ({
    x: inches(el.x + dx),
    y: inches(frameH - (el.y + dy) - h),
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
      const y = frameH - (el.y + dy);
      return { type: "line", x1: inches(el.x + dx), y1: inches(y), x2: inches(el.x + dx + el.w), y2: inches(y), width: points(el.stroke), color: hex(el.color) };
    }
    case "qr":
      return { type: "qr_code", position: position(el.h), value: el.value, error_correction: "medium", color: hex(el.color), background: "#FFFFFF" };
  }
}

export function buildTemplate(project: Project): TemplateJson {
  const g = geometry(project);
  const font: TemplateJson = { name: FONT_FAMILY, regular: FONT_REGULAR };
  if (project.elements.some((e) => e.type === "text" && e.bold)) font.bold = FONT_BOLD;
  const metadata = { title: project.name, author: "Print Forge Studio" };

  if (project.kind === "card") {
    const used = usedFields(project);
    return {
      schema_version: 1,
      name: project.name,
      document: { width: inches(g.w), height: inches(g.h), bleed: inches(g.bleed), metadata },
      fields: (project.data?.columns ?? []).map((name) => ({
        name,
        field_type: "text",
        required: used.has(name) && !project.optional.includes(name),
      })),
      fonts: [font],
      pages: [{ elements: project.elements.map((e) => exportElement(e, g.h)) }],
    };
  }

  // Labels: a grid repeater over the `labels` collection. The repeater steps by
  // the template's own size and has no gutter, so each slot is label + gutter,
  // with half the horizontal gutter on each side so the last column fits.
  const s = g.stock!;
  const slotW = s.w + s.gapX;
  const slotH = s.h + s.gapY;
  const half = s.gapX / 2;
  return {
    schema_version: 1,
    name: project.name,
    document: { width: inches(s.pageW), height: inches(s.pageH), metadata },
    fields: [{ name: "labels", field_type: "collection", required: true }],
    fonts: [font],
    pages: [
      {
        elements: [
          {
            type: "repeater",
            source: "labels",
            layout: "grid",
            template: {
              type: "group",
              position: { x: inches(s.left - half), y: inches(s.pageH - s.top - slotH), width: inches(slotW), height: inches(slotH) },
              children: project.elements.map((e) => exportElement(e, slotH, half, s.gapY)),
            },
          },
        ],
      },
    ],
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
}

/** Cards go to commercial printers, so they default to print-ready (PDF/X-4); labels print in the office. */
export function defaultPrintReady(project: Project): boolean {
  return project.kind === "card";
}

export function buildJob(project: Project, options: { printReady?: boolean; records?: number[] } = {}): Job {
  return { template: buildTemplate(project), rows: buildRows(project, options.records), print_ready: options.printReady ?? false };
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
  return [
    "# Save both downloads into examples/ so font paths resolve.",
    `cargo run -- validate ${t} --dataset ${d}`,
    `cargo run -- render ${t} ${d} output/pdf/${slug(project.name)}.pdf${printReady ? " --print-ready" : ""}`,
  ].join("\n");
}
