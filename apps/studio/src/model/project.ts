import { DEFAULT_FONT } from "./fonts";
import { geometry, type Geometry } from "./geometry";
import { tokensIn } from "./tokens";
import type { ElementType, Kind, Project, StudioElement, TextElement } from "./types";

export const newId = (): string =>
  typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : Math.random().toString(36).slice(2) + Date.now().toString(36);

export function newElement(type: ElementType, g: Geometry, extra: Partial<StudioElement> = {}): StudioElement {
  const base = { id: newId(), locked: false, x: g.safe, y: g.safe };
  const width = Math.min(2, g.w - 2 * g.safe);
  switch (type) {
    case "text":
      return { ...base, type, w: width, h: 0.25, value: "Your text", fontFamily: DEFAULT_FONT, fontSize: 10, bold: false, italic: false, align: "left", color: "#1d2330", overflow: "error", ...extra } as StudioElement;
    case "line":
      return { ...base, type, y: g.h / 2, w: width, h: 0, stroke: 0.75, color: "#2457c5", ...extra } as StudioElement;
    case "rect":
      return { ...base, type, w: Math.min(1, g.w / 3), h: Math.min(0.5, g.h / 3), fill: "#e6eef9", stroke: 0, color: "#2457c5", ...extra } as StudioElement;
    case "qr": {
      const size = Math.min(0.75, g.h - 2 * g.safe);
      return { ...base, type, x: g.w - g.safe - size, y: g.h - g.safe - size, w: size, h: size, value: "https://example.com", color: "#1d2330", ...extra } as StudioElement;
    }
    case "image":
      // The upload (src, format, name, natural size) always comes in `extra`.
      return { ...base, type, w: 1, h: 1, src: "", format: "png", name: "", naturalW: 1, naturalH: 1, fit: "contain", keepAspect: true, ...extra } as StudioElement;
  }
}

function starterElements(kind: Kind, g: Geometry): StudioElement[] {
  if (kind === "card") {
    return [
      newElement("rect", g, { x: -g.bleed, y: -g.bleed, w: 0.35 + g.bleed, h: g.h + 2 * g.bleed, fill: "#2457c5" }),
      newElement("text", g, { x: 0.6, y: 0.45, w: 2.6, h: 0.32, value: "{{first_name}} {{last_name}}", fontSize: 16, bold: true }),
      newElement("text", g, { x: 0.6, y: 0.8, w: 2.6, h: 0.2, value: "{{title}}", fontSize: 9, color: "#5d6677" }),
      newElement("line", g, { x: 0.6, y: 1.15, w: 2.6, stroke: 0.5 }),
      newElement("text", g, { x: 0.6, y: 1.3, w: 2.6, h: 0.18, value: "{{email}}", fontSize: 8 }),
    ];
  }
  return [
    newElement("text", g, { x: 0.12, y: 0.1, w: g.w - 0.24, h: 0.2, value: "{{name}}", fontSize: 10, bold: true }),
    newElement("text", g, { x: 0.12, y: 0.32, w: g.w - 0.24, h: 0.34, value: "{{address}}\n{{city}}, {{state}} {{postal_code}}", fontSize: 8 }),
  ];
}

export function createProject(kind: Kind, name: string, size: string, starter: boolean): Project {
  const project: Project = { version: 1, id: newId(), kind, name, size, elements: [], data: null, optional: [] };
  if (starter) project.elements = starterElements(kind, geometry(project));
  return project;
}

export const recordCount = (project: Project): number => project.data?.rows.length ?? 0;

export function recordObject(project: Project, index: number): Record<string, string> | null {
  const row = project.data?.rows[index];
  if (!project.data || !row) return null;
  return Object.fromEntries(project.data.columns.map((column, i) => [column, row[i] ?? ""]));
}

/** A short human name for a record: "record 2 (Grace Hopper)". */
export function recordName(project: Project, index: number): string {
  const r = recordObject(project, index);
  if (!r) return `record ${index + 1}`;
  const name = r.name || [r.first_name, r.last_name].filter(Boolean).join(" ") || Object.values(r)[0];
  return `record ${index + 1}${name ? ` (${name})` : ""}`;
}

export function usedFields(project: Project): Set<string> {
  const used = new Set<string>();
  for (const el of project.elements) if (el.type === "text" || el.type === "qr") tokensIn(el.value).forEach((t) => used.add(t));
  return used;
}

/** Fields that must be non-empty in every record: bound and not marked optional. */
export function requiredFields(project: Project): string[] {
  const used = usedFields(project);
  return (project.data?.columns ?? []).filter((c) => used.has(c) && !project.optional.includes(c));
}

export function describeElement(el: StudioElement): string {
  if (el.type === "text") {
    const text = el.value.replace(/\n/g, " ");
    return `Text “${text.slice(0, 28)}${text.length > 28 ? "…" : ""}”`;
  }
  if (el.type === "image") return `Image “${el.name.length > 28 ? `${el.name.slice(0, 28)}…` : el.name}”`;
  return { line: "Line", rect: "Box", qr: "QR code" }[el.type];
}

/** Validate a project loaded from storage enough to open it safely. */
export function isProject(value: unknown): value is Project {
  const p = value as Project;
  return !!p && p.version === 1 && typeof p.id === "string" && (p.kind === "card" || p.kind === "label") && Array.isArray(p.elements) && Array.isArray(p.optional);
}

/** Open a stored project, filling in settings added since it was saved:
 * text saved before fonts were choosable used Helvetica-width sans, regular
 * or bold. Returns null when the value isn't a Studio project. */
export function migrateProject(value: unknown): Project | null {
  if (!isProject(value)) return null;
  const elements = value.elements.map((el) => {
    if (el.type !== "text") return el;
    const saved = el as Partial<TextElement> & typeof el;
    return { ...saved, fontFamily: typeof saved.fontFamily === "string" ? saved.fontFamily : DEFAULT_FONT, italic: saved.italic === true };
  });
  return { ...value, elements };
}
