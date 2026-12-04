import { useEffect, useMemo, useState } from "react";
import { removeElement, saveCurrent } from "../actions";
import { allIssues } from "../model/checks";
import { isDirty, useEditor } from "../store";
import { useEngineCheck } from "../useEngineCheck";
import { Canvas } from "./Canvas";
import { ChecksPanel } from "./ChecksPanel";
import { ExportDialog } from "./ExportDialog";
import { Inspector } from "./Inspector";
import { LeftPanel } from "./LeftPanel";
import { RecordBar } from "./RecordBar";
import { TopBar } from "./TopBar";

const NUDGE: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };

function useShortcuts(disabled: boolean) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const state = useEditor.getState();
      const mod = e.metaKey || e.ctrlKey;
      const key = e.key.toLowerCase();
      if (mod && key === "s") {
        e.preventDefault();
        void saveCurrent();
        return;
      }
      if (disabled) return;
      const typing = /^(INPUT|TEXTAREA|SELECT)$/.test((e.target as HTMLElement).tagName);
      if (mod && key === "z" && !typing) {
        e.preventDefault();
        if (e.shiftKey) state.redo();
        else state.undo();
        return;
      }
      if (typing || mod) return;
      const el = state.project?.elements.find((x) => x.id === state.selected);
      if (!el) return;
      if (e.key === "Escape") state.select(null);
      if ((e.key === "Delete" || e.key === "Backspace") && !el.locked) {
        e.preventDefault();
        removeElement(el.id);
      }
      const nudge = NUDGE[e.key];
      if (nudge && !el.locked) {
        e.preventDefault();
        const step = e.shiftKey ? 0.125 : 1 / 32;
        state.change((p) => {
          const target = p.elements.find((x) => x.id === el.id);
          if (!target) return;
          target.x += nudge[0] * step;
          target.y += nudge[1] * step;
        }, "element_nudged");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [disabled]);
}

export function Editor() {
  const project = useEditor((s) => s.project)!;
  const dirty = useEditor(isDirty);
  const engine = useEngineCheck(project);
  const issues = useMemo(() => allIssues(project, engine.checked, engine.response), [project, engine.checked, engine.response]);
  const [exporting, setExporting] = useState(false);
  useShortcuts(exporting);

  useEffect(() => {
    if (!dirty) return;
    const warn = (e: BeforeUnloadEvent) => {
      e.preventDefault();
      e.returnValue = "";
    };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [dirty]);

  return (
    <div className="editor">
      <TopBar issues={issues} onExport={() => setExporting(true)} />
      <div className="main">
        <LeftPanel />
        <div className="center">
          <Canvas issues={issues} />
          <RecordBar issues={issues} />
        </div>
        <Inspector />
      </div>
      <ChecksPanel issues={issues} engine={engine} />
      {exporting && <ExportDialog issues={issues} engine={engine} onClose={() => setExporting(false)} />}
    </div>
  );
}
