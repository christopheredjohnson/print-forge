import { create } from "zustand";
import { DEFAULT_FONT } from "./model/fonts";
import { geometry } from "./model/geometry";
import { effectiveDpi, sizeAtDpi } from "./model/image";
import { recordCount } from "./model/project";
import type { FixAction, Project, StudioElement, Units } from "./model/types";
import { track } from "./session";

const HISTORY_LIMIT = 100;

function storedUnits(): Units {
  try {
    return localStorage.getItem("pf-studio-units") === "mm" ? "mm" : "in";
  } catch {
    return "in";
  }
}

export interface EditorState {
  project: Project | null;
  /** Increments on every change to the project; compared with savedRevision for "unsaved". */
  revision: number;
  savedRevision: number;
  savedAt: number | null;
  past: Project[];
  future: Project[];
  gestureStart: Project | null;

  selected: string | null;
  record: number;
  sheet: number;
  view: "design" | "sheet";
  show: "data" | "fields";
  guides: boolean;
  units: Units;
  leftTab: "elements" | "data";
  /** Field whose input should take focus in the Data tab. */
  focusField: string | null;

  open(project: Project, savedAt: number | null): void;
  close(): void;
  change(mutate: (project: Project) => void, event?: string, detail?: Record<string, unknown>): void;
  beginGesture(): void;
  live(mutate: (project: Project) => void): void;
  endGesture(event: string): void;
  undo(): void;
  redo(): void;
  markSaved(revision: number, at: number): void;
  select(id: string | null): void;
  setRecord(index: number): void;
  setSheet(index: number): void;
  setView(view: "design" | "sheet"): void;
  setShow(show: "data" | "fields"): void;
  setGuides(on: boolean): void;
  setUnits(units: Units): void;
  setLeftTab(tab: "elements" | "data"): void;
  applyFix(action: FixAction): void;
}

const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(value, max));

export const useEditor = create<EditorState>()((set, get) => ({
  project: null,
  revision: 0,
  savedRevision: 0,
  savedAt: null,
  past: [],
  future: [],
  gestureStart: null,
  selected: null,
  record: 0,
  sheet: 0,
  view: "design",
  show: "data",
  guides: true,
  units: storedUnits(),
  leftTab: "elements",
  focusField: null,

  open: (project, savedAt) =>
    set({ project, revision: 0, savedRevision: 0, savedAt, past: [], future: [], selected: null, record: 0, sheet: 0, view: "design", leftTab: project.data ? "elements" : "data", focusField: null }),
  close: () => set({ project: null, past: [], future: [], selected: null }),

  change: (mutate, event, detail) => {
    const { project, revision, gestureStart } = get();
    if (!project) return;
    // A change during an open gesture (e.g. inserting a field while typing)
    // first records the gesture so far, then restarts it from the new state.
    let past = get().past;
    if (gestureStart && gestureStart !== project) past = [...past, gestureStart];
    const next = structuredClone(project);
    mutate(next);
    const record = clamp(get().record, 0, Math.max(0, recordCount(next) - 1));
    set({ project: next, past: [...past, project].slice(-HISTORY_LIMIT), future: [], revision: revision + 1, record, gestureStart: gestureStart ? next : null });
    if (event) track(event, detail);
  },

  beginGesture: () => set({ gestureStart: get().project }),
  live: (mutate) => {
    const { project } = get();
    if (!project) return;
    const next = structuredClone(project);
    mutate(next);
    set({ project: next });
  },
  endGesture: (event) => {
    const { gestureStart, project, past, revision } = get();
    if (!gestureStart || !project) return;
    if (gestureStart === project) return set({ gestureStart: null });
    set({ gestureStart: null, past: [...past, gestureStart].slice(-HISTORY_LIMIT), future: [], revision: revision + 1 });
    track(event);
  },

  undo: () => {
    const { past, project, future, revision, selected } = get();
    if (!past.length || !project) return;
    const previous = past[past.length - 1];
    set({ project: previous, past: past.slice(0, -1), future: [project, ...future], revision: revision + 1, selected: previous.elements.some((e) => e.id === selected) ? selected : null });
    track("undo");
  },
  redo: () => {
    const { past, project, future, revision } = get();
    if (!future.length || !project) return;
    set({ project: future[0], past: [...past, project], future: future.slice(1), revision: revision + 1 });
    track("redo");
  },

  markSaved: (revision, at) => set({ savedRevision: revision, savedAt: at }),
  select: (selected) => set({ selected }),
  setRecord: (record) => {
    const project = get().project;
    if (!project) return;
    set({ record: clamp(record, 0, Math.max(0, recordCount(project) - 1)) });
  },
  setSheet: (sheet) => set({ sheet }),
  setView: (view) => {
    set({ view, sheet: 0 });
    track("view", { view });
  },
  setShow: (show) => {
    set({ show });
    track("show", { show });
  },
  setGuides: (guides) => set({ guides }),
  setUnits: (units) => {
    try {
      localStorage.setItem("pf-studio-units", units);
    } catch {
      /* per-browser preference only */
    }
    set({ units });
    track("units_changed", { units });
  },
  setLeftTab: (leftTab) => set({ leftTab, focusField: null }),

  applyFix: (action) => {
    const { change, project } = get();
    if (!project) return;
    const g = geometry(project);
    const withElement = (id: string, mutate: (el: StudioElement) => void) =>
      change((p) => {
        const el = p.elements.find((e) => e.id === id);
        if (el) mutate(el);
      }, "issue_fixed", { fix: action.kind });

    switch (action.kind) {
      case "show":
        set({ view: "design", selected: action.elementId ?? get().selected, record: action.record ?? get().record });
        track("issue_action", { fix: "show" });
        return;
      case "editRecord":
        set({ record: action.record, leftTab: "data", focusField: action.field, view: "design" });
        track("issue_action", { fix: "editRecord" });
        return;
      case "openData":
        set({ leftTab: "data" });
        track("issue_action", { fix: "openData" });
        return;
      case "allowEmpty":
        change((p) => void (p.optional.includes(action.field) || p.optional.push(action.field)), "issue_fixed", { fix: "allowEmpty" });
        return;
      case "shrink":
        withElement(action.elementId, (el) => {
          if (el.type === "text") el.overflow = "shrink";
        });
        return;
      case "makeSquare":
        withElement(action.elementId, (el) => void (el.h = el.w));
        return;
      case "fitResolution":
        withElement(action.elementId, (el) => {
          const dpi = el.type === "image" ? effectiveDpi(el) : null;
          if (el.type !== "image" || dpi === null || dpi >= action.dpi) return;
          Object.assign(el, sizeAtDpi(el, dpi, action.dpi));
        });
        return;
      case "fontStyle":
        withElement(action.elementId, (el) => {
          if (el.type !== "text") return;
          el.bold = action.bold;
          el.italic = action.italic;
        });
        return;
      case "defaultFont":
        withElement(action.elementId, (el) => {
          if (el.type === "text") el.fontFamily = DEFAULT_FONT;
        });
        return;
      case "moveInside":
        withElement(action.elementId, (el) => {
          el.w = Math.min(el.w, g.w + 2 * g.bleed);
          el.h = Math.min(el.h, g.h + 2 * g.bleed);
          el.x = clamp(el.x, -g.bleed, g.w + g.bleed - el.w);
          el.y = clamp(el.y, -g.bleed, g.h + g.bleed - el.h);
        });
        return;
      case "moveIntoSafe":
        withElement(action.elementId, (el) => {
          el.w = Math.min(el.w, g.w - 2 * g.safe);
          el.h = Math.min(el.h, g.h - 2 * g.safe);
          el.x = clamp(el.x, g.safe, g.w - g.safe - el.w);
          el.y = clamp(el.y, g.safe, g.h - g.safe - el.h);
        });
        return;
      case "delete":
        change((p) => void (p.elements = p.elements.filter((e) => e.id !== action.elementId)), "issue_fixed", { fix: "delete" });
        set({ selected: null });
        return;
    }
  },
}));

export const isDirty = (state: EditorState) => state.revision !== state.savedRevision;
