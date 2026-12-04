/** Editor commands shared by panels, the canvas, and keyboard shortcuts. */
import { saveProject } from "./api";
import { csvProblem } from "./model/csv";
import { geometry } from "./model/geometry";
import { newElement } from "./model/project";
import { insertToken } from "./model/tokens";
import type { DataTable, ElementType, StudioElement } from "./model/types";
import { track } from "./session";
import { useEditor } from "./store";
import { toast } from "./toast";

/** Last caret/selection in the content textarea, so a field chip clicked after
 * the textarea loses focus still inserts where the author was typing. */
export const contentSelection: { elementId: string | null; start: number; end: number } = { elementId: null, start: 0, end: 0 };

export function addElement(type: ElementType, extra: Partial<StudioElement> = {}) {
  const { project, change, select } = useEditor.getState();
  if (!project) return;
  const el = newElement(type, geometry(project), extra);
  change((p) => void p.elements.push(el), "element_added", { element: type });
  select(el.id);
}

export function removeElement(id: string) {
  const { change, select } = useEditor.getState();
  change((p) => void (p.elements = p.elements.filter((e) => e.id !== id)), "element_deleted");
  select(null);
}

export function duplicateElement(id: string) {
  const { project, change, select } = useEditor.getState();
  const el = project?.elements.find((e) => e.id === id);
  if (!el) return;
  const copy = { ...structuredClone(el), id: crypto.randomUUID(), x: el.x + 0.125, y: el.y + 0.125, locked: false };
  change((p) => void p.elements.push(copy), "element_duplicated");
  select(copy.id);
}

export function insertField(field: string) {
  const { project, selected, change } = useEditor.getState();
  if (!project) return;
  const el = project.elements.find((e) => e.id === selected);
  if (el && (el.type === "text" || el.type === "qr") && !el.locked) {
    const remembered = contentSelection.elementId === el.id;
    let start = remembered ? contentSelection.start : el.value.length;
    let end = remembered ? contentSelection.end : start;
    if (!remembered && el.type === "text" && el.value === "Your text") {
      start = 0;
      end = el.value.length;
    }
    const value = insertToken(el.value, field, start, end);
    contentSelection.elementId = null;
    change((p) => {
      const target = p.elements.find((e) => e.id === el.id);
      if (target && (target.type === "text" || target.type === "qr")) target.value = value;
    }, "field_inserted", { field, into: "selected" });
    return;
  }
  const g = geometry(project);
  const texts = project.elements.filter((e) => e.type === "text").length;
  addElement("text", { value: `{{${field}}}`, y: Math.min(g.h - g.safe - 0.25, g.safe + 0.3 * texts) });
  track("field_inserted", { field, into: "new_text" });
}

export function loadData(table: DataTable): boolean {
  const problem = csvProblem(table);
  if (problem) {
    toast(problem);
    track("data_rejected", { problem });
    return false;
  }
  useEditor.getState().change((p) => {
    p.data = table;
    p.optional = p.optional.filter((f) => table.columns.includes(f));
  }, "data_loaded", { source: table.source, records: table.rows.length, fields: table.columns.length });
  useEditor.getState().setRecord(0);
  return true;
}

export async function saveCurrent() {
  const { project, revision, markSaved } = useEditor.getState();
  if (!project) return;
  try {
    const stored = await saveProject(project);
    markSaved(revision, stored.updated_at);
    track("saved");
    toast("Project saved");
  } catch (error) {
    track("save_failed");
    toast(`Couldn't save: ${(error as Error).message}`);
  }
}
