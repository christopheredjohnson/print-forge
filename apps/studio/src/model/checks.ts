/** Turns the engine's verdict plus Studio-only checks into author-facing issues. */
import type { CheckResponse, Diagnostic } from "../api";
import { geometry } from "./geometry";
import { describeElement, recordCount, recordName, recordObject, requiredFields, usedFields } from "./project";
import { fitText } from "./textFit";
import { resolveTokens } from "./tokens";
import type { Fix, Issue, Project, StudioElement } from "./types";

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

function fieldForPath(path: string | undefined): string | undefined {
  const match = /^rows\[\d+\]\.(.+)$/.exec(path ?? "");
  return match?.[1];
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

/** Which label element most likely overflowed, when the engine only names the label. */
function overflowingLabelElement(project: Project, record: number): StudioElement | undefined {
  const candidates = project.elements.filter((e) => e.type === "text" && e.overflow === "error");
  if (candidates.length <= 1) return candidates[0];
  const rec = recordObject(project, record);
  return candidates.find((e) => e.type === "text" && !fitText(e, resolveTokens(e.value, rec)).fits);
}

/** Engine row messages repeat the row number Studio already shows; keep the cause. */
function rowMessage(d: Diagnostic): string {
  const cause = d.message.replace(/^failed to (render|lay out) dataset row \d+: /, "");
  return d.phase === "preflight" ? `Print-ready check: ${sentence(cause)}` : sentence(cause);
}

export function engineIssues(project: Project, response: CheckResponse, hasUnknownFields: boolean): Issue[] {
  const issues = response.diagnostics.map((d, n) => templateIssue(project, d, n));
  for (const row of response.rows) {
    for (const d of row.diagnostics) {
      const field = fieldForPath(d.path);
      const record = project.kind === "card" ? row.row_index : undefined;
      if (field && record !== undefined && (d.code === "dataset.empty_required_field" || d.code === "dataset.missing_required_field")) {
        issues.push(emptyFieldIssue(project, record, field, "engine"));
      } else {
        issues.push({ key: `engine:r:${row.row_index}:${d.code}:${d.path ?? ""}`, severity: d.severity, code: d.code, message: rowMessage(d), source: "engine", record, fixes: [] });
      }
    }
    const layout = row.layout;
    if (!layout) continue;
    if (layout.code === "layout.missing_variable" && hasUnknownFields) continue;
    const record = project.kind === "card" ? row.row_index : layout.item_index;
    const el = project.kind === "card"
      ? layout.element_index !== undefined ? project.elements[layout.element_index] : undefined
      : record !== undefined && layout.code === "text.overflow" ? overflowingLabelElement(project, record) : undefined;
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

/** Checks the engine does not make: print-safety hints, unknown fields, and
 * required values inside label records (the engine does not see item fields). */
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
    if ((el.type === "text" || el.type === "qr") && insideBleed && !insideSafe) {
      issues.push({
        key: `safe:${el.id}`, severity: "warning", code: "element.outside_safe_area",
        message: `${describeElement(el)} is outside the safe area and may be trimmed off.`,
        source: "studio", elementId: el.id, fixes: [{ label: "Move into safe area", action: { kind: "moveIntoSafe", elementId: el.id } }],
      });
    }
    if (el.type === "text" && !el.value.trim()) {
      issues.push({ key: `emptytext:${el.id}`, severity: "warning", code: "text.empty", message: "A text box has no content.", source: "studio", elementId: el.id, fixes: [{ label: "Delete it", action: { kind: "delete", elementId: el.id } }] });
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

  if (project.kind === "label") {
    const required = requiredFields(project);
    for (let i = 0; i < recordCount(project); i++) {
      const rec = recordObject(project, i)!;
      for (const field of required) if (!rec[field]?.trim()) issues.push(emptyFieldIssue(project, i, field, "studio"));
    }
  }
  return issues;
}

/** `checked` is the project the engine response describes. Element ids are
 * stable across edits, so mapping against it stays correct while a newer check
 * is still running. */
export function allIssues(project: Project, checked: Project | null, response: CheckResponse | null): Issue[] {
  const studio = studioIssues(project);
  const hasUnknown = studio.some((i) => i.code === "field.unknown");
  const liveIds = new Set(project.elements.map((e) => e.id));
  const engine = response && checked
    ? engineIssues(checked, response, hasUnknown).filter((i) => !i.elementId || liveIds.has(i.elementId))
    : [];
  const seen = new Set<string>();
  return [...studio, ...engine]
    .filter((issue) => (seen.has(issue.key) ? false : (seen.add(issue.key), true)))
    .sort((a, b) => (a.severity === b.severity ? (a.record ?? -1) - (b.record ?? -1) : a.severity === "error" ? -1 : 1));
}
