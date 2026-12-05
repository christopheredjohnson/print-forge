/** Turns the engine's verdict plus Studio-only checks into author-facing issues. */
import type { CheckResponse, Diagnostic } from "../api";
import { DEFAULT_FONT, fontFamily, fontStyle, hasStyle, styleName, textStyle } from "./fonts";
import { geometry } from "./geometry";
import { effectiveDpi, OFFICE_DPI, sizeAtDpi } from "./image";
import { describeElement, recordCount, recordName, usedFields } from "./project";
import { formatLength } from "./units";
import type { Fix, ImageElement, Issue, Project, StudioElement, TextElement } from "./types";

const EPS = 1e-6;

function indexAfter(path: string, marker: string): number | undefined {
  const start = path.indexOf(marker);
  if (start < 0) return undefined;
  const value = Number.parseInt(path.slice(start + marker.length), 10);
  return Number.isFinite(value) ? value : undefined;
}

/** Map an engine path back to the Studio element it came from. */
function elementForPath(project: Project, path: string | undefined): StudioElement | undefined {
  if (!path) return undefined;
  const index = project.kind === "card" ? indexAfter(path, "elements[") : indexAfter(path, "children[");
  return index === undefined ? undefined : project.elements[index];
}

/** The record and field a dataset path refers to: `rows[2].title` for cards,
 * `rows[0].labels[5].postal_code` for labels. */
function recordFieldForPath(project: Project, rowIndex: number, path: string | undefined): { record: number; field: string } | undefined {
  if (project.kind === "card") {
    const match = /^rows\[\d+\]\.(.+)$/.exec(path ?? "");
    return match ? { record: rowIndex, field: match[1] } : undefined;
  }
  const match = /^rows\[\d+\]\.labels\[(\d+)\]\.(.+)$/.exec(path ?? "");
  return match ? { record: Number(match[1]), field: match[2] } : undefined;
}

function sentence(text: string): string {
  const trimmed = text.trim();
  return trimmed.charAt(0).toUpperCase() + trimmed.slice(1) + (/[.!?]$/.test(trimmed) ? "" : ".");
}

function elementFixes(code: string, el: StudioElement | undefined): Fix[] {
  if (!el) return [];
  if (code === "element.outside_bleed") return [{ label: "Move inside", action: { kind: "moveInside", elementId: el.id } }];
  if (code === "qr_code.not_square") return [{ label: "Make square", action: { kind: "makeSquare", elementId: el.id } }];
  return [];
}

function emptyFieldIssue(project: Project, record: number, field: string, source: Issue["source"]): Issue {
  return {
    key: `empty:${record}:${field}`,
    severity: "error",
    code: "dataset.empty_required_field",
    message: `“${field}” is empty for ${recordName(project, record)}.`,
    source,
    record,
    fixes: [
      { label: "Edit record", action: { kind: "editRecord", record, field } },
      { label: "Allow empty", action: { kind: "allowEmpty", field } },
    ],
  };
}

function templateIssue(project: Project, d: Diagnostic, n: number): Issue {
  const el = elementForPath(project, d.path);
  const what = el ? describeElement(el) : "An element";
  const messages: Record<string, string> = {
    "element.outside_bleed": `${what} extends past the ${project.kind === "card" ? "bleed edge" : "label edge"} and will be cut off.`,
    "qr_code.not_square": "QR code must be square.",
    "qr_code.empty_value": "QR code has no content.",
  };
  return {
    key: `engine:t:${n}:${d.code}`,
    severity: d.severity,
    code: d.code,
    message: messages[d.code] ?? `${el ? `${what}: ` : ""}${sentence(d.message)}`,
    source: "engine",
    elementId: el?.id,
    fixes: elementFixes(d.code, el),
  };
}

/** Engine row messages repeat the row number Studio already shows; keep the cause. */
function rowMessage(d: Diagnostic): string {
  const cause = d.message.replace(/^failed to (render|lay out) dataset row \d+: /, "");
  return d.phase === "preflight" ? `Print-ready check: ${sentence(cause)}` : sentence(cause);
}

const size = (w: number, h: number) => `${formatLength(w, "in")} × ${formatLength(h, "in")} in (${formatLength(w, "mm")} × ${formatLength(h, "mm")} mm)`;

/** Engine problems with an image element: too low a resolution for
 * print-ready output, or a file that is missing or can't be read. The same
 * image is on every card or label, so one issue covers all records. */
function imageIssue(project: Project, d: Diagnostic): Issue | undefined {
  const el = elementForPath(project, d.element_path ?? d.path);
  if (el?.type !== "image") return undefined;
  const what = describeElement(el);
  const show: Fix = { label: "Show", action: { kind: "show", elementId: el.id } };
  const dpi = /resolves to ([\d.]+) DPI; minimum is ([\d.]+) DPI/.exec(d.message);
  if (dpi) {
    const [actual, minimum] = [Number(dpi[1]), Number(dpi[2])];
    const largest = sizeAtDpi(el, actual, minimum);
    return {
      key: `engine:image:${el.id}:dpi`,
      severity: d.severity,
      code: "image.low_resolution",
      message: `${what} is ${Math.round(actual)} DPI at this size; print-ready PDFs need ${Math.round(minimum)} DPI. `
        + `At ${Math.round(minimum)} DPI it can be at most ${size(largest.w, largest.h)}. Make it smaller, or replace it with a larger file.`,
      source: "engine",
      elementId: el.id,
      fixes: [{ label: `Resize for ${Math.round(minimum)} DPI`, action: { kind: "fitResolution", elementId: el.id, dpi: minimum } }, show],
    };
  }
  if (/failed to (read|decode|parse) (image|SVG)/.test(d.message)) {
    const missing = /No such file|not found|os error 2/i.test(d.message);
    return {
      key: `engine:image:${el.id}:unreadable`,
      severity: d.severity,
      code: missing ? "image.missing" : "image.invalid",
      message: missing
        ? `${what} is missing from the Studio server. Replace it with the original file.`
        : `${what} can't be read by the engine. Replace it with a PNG, JPEG or SVG file.`,
      source: "engine",
      elementId: el.id,
      fixes: [show],
    };
  }
  return undefined;
}

/** The engine's message when a template names an undeclared font or style. */
const FONT_LAYOUT_ERROR = /font family .* (does not declare its|is not declared)/;

export function engineIssues(project: Project, response: CheckResponse, hasUnknownFields: boolean, hasFontIssues = false): Issue[] {
  const issues = response.diagnostics.map((d, n) => templateIssue(project, d, n));
  for (const row of response.rows) {
    for (const d of row.diagnostics) {
      const image = imageIssue(project, d);
      if (image) {
        issues.push(image);
        continue;
      }
      const at = recordFieldForPath(project, row.row_index, d.path);
      const record = at?.record ?? (project.kind === "card" ? row.row_index : undefined);
      if (at && (d.code === "dataset.empty_required_field" || d.code === "dataset.missing_required_field")) {
        issues.push(emptyFieldIssue(project, at.record, at.field, "engine"));
      } else {
        issues.push({ key: `engine:r:${row.row_index}:${d.code}:${d.path ?? ""}`, severity: d.severity, code: d.code, message: rowMessage(d), source: "engine", record, fixes: [] });
      }
    }
    const layout = row.layout;
    if (!layout) continue;
    // An unknown field is already reported, with a clearer message, by Studio.
    if (hasUnknownFields && layout.message.startsWith("template variable is missing")) continue;
    // So is a font or style the catalog doesn't have.
    if (hasFontIssues && FONT_LAYOUT_ERROR.test(layout.message)) continue;
    const record = project.kind === "card" ? row.row_index : layout.item_index;
    const el = elementForPath(project, layout.element_path);
    const where = record !== undefined ? recordName(project, record) : "this job";
    const fixes: Fix[] = [{ label: "Show", action: { kind: "show", elementId: el?.id, record } }];
    if (layout.code === "text.overflow" && el?.type === "text" && el.overflow !== "shrink") {
      fixes.push({ label: "Shrink text to fit", action: { kind: "shrink", elementId: el.id } });
    }
    issues.push({
      key: `engine:l:${row.row_index}:${record ?? ""}:${layout.code}`,
      severity: "error",
      code: layout.code,
      message: layout.code === "text.overflow"
        ? `${el ? describeElement(el) : "Text"} doesn't fit on ${where}${el?.type === "text" && el.overflow === "shrink" ? ", even when shrunk" : ""}.`
        : `${where.charAt(0).toUpperCase() + where.slice(1)}: ${sentence(layout.message)}`,
      source: "engine",
      elementId: el?.id,
      record,
      fixes,
    });
  }
  return issues;
}

/** Labels print in the office without the engine's 300 DPI print-ready
 * check, so warn when an image would print visibly soft. */
function officeResolutionIssue(project: Project, el: ImageElement): Issue | undefined {
  const dpi = effectiveDpi(el);
  if (project.kind !== "label" || dpi === null || dpi >= OFFICE_DPI) return undefined;
  const largest = sizeAtDpi(el, dpi, OFFICE_DPI);
  return {
    key: `image:lowres:${el.id}`, severity: "warning", code: "image.low_resolution",
    message: `${describeElement(el)} is ${Math.round(dpi)} DPI at this size and may print blurry. For ${OFFICE_DPI} DPI keep it within ${size(largest.w, largest.h)}, or use a larger file.`,
    source: "studio", elementId: el.id,
    fixes: [{ label: `Resize for ${OFFICE_DPI} DPI`, action: { kind: "fitResolution", elementId: el.id, dpi: OFFICE_DPI } }],
  };
}

/** A font the catalog doesn't have, or a style its family lacks. Exporting
 * either would fail in the engine; Studio never substitutes another font,
 * since a built-in PDF font would also fail print-ready preflight. */
export function fontIssue(el: TextElement): Issue | undefined {
  const { family, style, available } = textStyle(el);
  if (available) return undefined;
  const what = describeElement(el);
  if (!family) {
    const fallback = fontFamily(DEFAULT_FONT)!;
    return {
      key: `font:unknown:${el.id}`, severity: "error", code: "font.unavailable",
      message: `${what} uses the font “${el.fontFamily}”, which this Studio doesn't have. Choose another font.`,
      source: "studio", elementId: el.id, fixes: [{ label: `Use ${fallback.name}`, action: { kind: "defaultFont", elementId: el.id } }],
    };
  }
  const options: Fix[] = ([[el.bold, false], [false, el.italic], [false, false]] as const)
    .filter(([bold, italic]) => (bold !== el.bold || italic !== el.italic) && hasStyle(family, fontStyle(bold, italic)))
    .map(([bold, italic]) => ({ label: `Use ${styleName(fontStyle(bold, italic))}`, action: { kind: "fontStyle", elementId: el.id, bold, italic } }));
  const unique = options.filter((fix, i) => options.findIndex((other) => other.label === fix.label) === i);
  return {
    key: `font:style:${el.id}`, severity: "error", code: "font.style_unavailable",
    message: `${what}: ${family.name} has no ${styleName(style)} style. Turn off ${el.italic ? "italic" : "bold"} or choose another font.`,
    source: "studio", elementId: el.id, fixes: unique,
  };
}

/** Checks the engine does not make: print-safety hints, empty content, and
 * fields used on the design that aren't in the data. */
export function studioIssues(project: Project): Issue[] {
  const g = geometry(project);
  const issues: Issue[] = [];
  const columns = project.data?.columns ?? [];
  const noun = project.kind === "card" ? "card" : "label";

  if (!project.elements.length) {
    issues.push({ key: "empty", severity: "error", code: "document.empty", message: `This ${noun} is empty. Add text or other elements.`, source: "studio", fixes: [] });
  }

  for (const el of project.elements) {
    const right = el.x + el.w;
    const bottom = el.y + el.h;
    const insideBleed = el.x >= -g.bleed - EPS && el.y >= -g.bleed - EPS && right <= g.w + g.bleed + EPS && bottom <= g.h + g.bleed + EPS;
    const insideSafe = el.x >= g.safe - EPS && el.y >= g.safe - EPS && right <= g.w - g.safe + EPS && bottom <= g.h - g.safe + EPS;
    // An image that reaches the bleed edge is meant to run off the edge (a
    // background); one that stops short of it, like a logo, should stay safe.
    const reachesBleed = g.bleed > 0 && (el.x <= -g.bleed + EPS || el.y <= -g.bleed + EPS || right >= g.w + g.bleed - EPS || bottom >= g.h + g.bleed - EPS);
    const keepSafe = el.type === "text" || el.type === "qr" || (el.type === "image" && !reachesBleed);
    if (keepSafe && insideBleed && !insideSafe) {
      issues.push({
        key: `safe:${el.id}`, severity: "warning", code: "element.outside_safe_area",
        message: `${describeElement(el)} is outside the safe area and may be trimmed off.`,
        source: "studio", elementId: el.id, fixes: [{ label: "Move into safe area", action: { kind: "moveIntoSafe", elementId: el.id } }],
      });
    }
    if (el.type === "text") {
      const font = fontIssue(el);
      if (font) issues.push(font);
    }
    if (el.type === "text" && !el.value.trim()) {
      issues.push({ key: `emptytext:${el.id}`, severity: "warning", code: "text.empty", message: "A text box has no content.", source: "studio", elementId: el.id, fixes: [{ label: "Delete it", action: { kind: "delete", elementId: el.id } }] });
    }
    if (el.type === "image") {
      const resolution = officeResolutionIssue(project, el);
      if (resolution) issues.push(resolution);
    }
    if (el.type === "qr" && el.w < 0.5) {
      issues.push({ key: `qrsmall:${el.id}`, severity: "warning", code: "qr_code.small", message: "QR code is smaller than ½ in and may not scan reliably.", source: "studio", elementId: el.id, fixes: [] });
    }
  }

  const used = usedFields(project);
  for (const field of used) {
    if (columns.includes(field)) continue;
    issues.push({
      key: `unknown:${field}`, severity: "error", code: "field.unknown",
      message: columns.length ? `“${field}” isn't a column in your data.` : `“${field}” needs data. Load a CSV in the Data tab.`,
      source: "studio", fixes: columns.length ? [] : [{ label: "Open Data tab", action: { kind: "openData" } }],
    });
  }
  if (!recordCount(project) && !used.size) {
    issues.push({ key: "nodata", severity: "warning", code: "data.none", message: `No data connected. Every ${noun} will be identical.`, source: "studio", fixes: [{ label: "Open Data tab", action: { kind: "openData" } }] });
  }
  return issues;
}

/** `checked` is the project the engine response describes. Element ids are
 * stable across edits, so mapping against it stays correct while a newer check
 * is still running. */
export function allIssues(project: Project, checked: Project | null, response: CheckResponse | null): Issue[] {
  const studio = studioIssues(project);
  const hasUnknown = studio.some((i) => i.code === "field.unknown");
  const hasFontIssues = studio.some((i) => i.code.startsWith("font."));
  const liveIds = new Set(project.elements.map((e) => e.id));
  const engine = response && checked
    ? engineIssues(checked, response, hasUnknown, hasFontIssues).filter((i) => !i.elementId || liveIds.has(i.elementId))
    : [];
  const seen = new Set<string>();
  return [...studio, ...engine]
    .filter((issue) => (seen.has(issue.key) ? false : (seen.add(issue.key), true)))
    .sort((a, b) => (a.severity === b.severity ? (a.record ?? -1) - (b.record ?? -1) : a.severity === "error" ? -1 : 1));
}
