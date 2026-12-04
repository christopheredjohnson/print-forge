import { useEffect, useLayoutEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { geometry, labelSlot, labelsPerSheet } from "../model/geometry";
import { recordCount, recordName, recordObject } from "../model/project";
import { SNAP, formatLength, snap } from "../model/units";
import type { Issue } from "../model/types";
import { useEditor } from "../store";
import { ElementView } from "./ElementView";

function useWidth(ref: React.RefObject<HTMLElement>): number {
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    const node = ref.current;
    if (!node) return;
    const observer = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width));
    observer.observe(node);
    setWidth(node.clientWidth);
    return () => observer.disconnect();
  }, [ref]);
  return width;
}

interface Drag {
  id: string;
  mode: "move" | "resize";
  startX: number;
  startY: number;
  orig: { x: number; y: number; w: number; h: number };
}

function DesignStage({ issues, available }: { issues: Issue[]; available: number }) {
  const project = useEditor((s) => s.project)!;
  const { selected, record, show, guides, units } = useEditor();
  const g = geometry(project);
  const ppi = Math.max(40, Math.min(220, (available - 80) / (g.w + 2 * g.bleed)));
  const drag = useRef<Drag | null>(null);

  const problemIds = new Set(issues.filter((i) => i.severity === "error" && i.elementId && (i.record === undefined || i.record === record)).map((i) => i.elementId!));
  const rec = show === "data" ? recordObject(project, record) : null;

  useEffect(() => {
    const move = (e: PointerEvent) => {
      const d = drag.current;
      if (!d) return;
      const dx = (e.clientX - d.startX) / ppi;
      const dy = (e.clientY - d.startY) / ppi;
      const s = e.altKey ? (v: number) => v : snap;
      useEditor.getState().live((p) => {
        const el = p.elements.find((x) => x.id === d.id);
        if (!el) return;
        if (d.mode === "move") {
          el.x = s(d.orig.x + dx);
          el.y = s(d.orig.y + dy);
        } else {
          el.w = Math.max(SNAP, s(d.orig.w + dx));
          if (el.type === "qr") el.h = el.w;
          // Images keep their proportions unless unlocked in the inspector or ⇧ is held.
          else if (el.type === "image" && el.keepAspect !== e.shiftKey) {
            const ratio = d.orig.h / d.orig.w;
            const w = Math.max(SNAP, Math.abs(dx) >= Math.abs(dy) ? s(d.orig.w + dx) : s(d.orig.h + dy) / ratio);
            el.w = w;
            el.h = w * ratio;
          } else if (el.type !== "line") el.h = Math.max(SNAP, s(d.orig.h + dy));
        }
      });
    };
    const up = () => {
      const d = drag.current;
      if (!d) return;
      drag.current = null;
      useEditor.getState().endGesture(d.mode === "move" ? "element_moved" : "element_resized");
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
  }, [ppi]);

  const onPointerDown = (e: ReactPointerEvent) => {
    const target = e.target as HTMLElement;
    const node = target.closest<HTMLElement>(".el");
    const state = useEditor.getState();
    if (!node) return state.select(null);
    const el = project.elements.find((x) => x.id === node.dataset.id);
    if (!el) return;
    state.select(el.id);
    if (el.locked) return;
    e.preventDefault();
    state.beginGesture();
    drag.current = { id: el.id, mode: target.dataset.handle === "resize" ? "resize" : "move", startX: e.clientX, startY: e.clientY, orig: { x: el.x, y: el.y, w: el.w, h: el.h } };
  };

  return (
    <div
      className="stage interactive"
      style={{ width: (g.w + 2 * g.bleed) * ppi, height: (g.h + 2 * g.bleed) * ppi, background: g.bleed ? "var(--bleed)" : "var(--paper)", borderRadius: g.bleed ? 0 : 6 }}
      onPointerDown={onPointerDown}
      aria-label={`${project.kind === "card" ? "Card" : "Label"} design canvas`}
    >
      <div className="trim" style={{ left: g.bleed * ppi, top: g.bleed * ppi, width: g.w * ppi, height: g.h * ppi, borderRadius: g.bleed ? 0 : 6 }} />
      {project.elements.map((el) => (
        <ElementView key={el.id} el={el} ppi={ppi} ox={g.bleed} oy={g.bleed} record={rec} showFields={show === "fields"} interactive selected={el.id === selected} problem={problemIds.has(el.id)} />
      ))}
      {guides && (
        <>
          <div className="safe" style={{ left: (g.bleed + g.safe) * ppi, top: (g.bleed + g.safe) * ppi, width: (g.w - 2 * g.safe) * ppi, height: (g.h - 2 * g.safe) * ppi }} />
          <div className="guide-label">
            {formatLength(g.w, units)} × {formatLength(g.h, units)} {units}
            {g.bleed ? ` · bleed ${formatLength(g.bleed, units)} ${units}` : ""}
          </div>
        </>
      )}
    </div>
  );
}

function SheetStage({ issues, available }: { issues: Issue[]; available: number }) {
  const project = useEditor((s) => s.project)!;
  const sheet = useEditor((s) => s.sheet);
  const stock = geometry(project).stock!;
  const ppi = Math.max(30, Math.min(110, (available - 80) / stock.pageW));
  const perSheet = labelsPerSheet(stock);
  const total = recordCount(project);
  const bad = new Set(issues.filter((i) => i.severity === "error" && i.record !== undefined).map((i) => i.record!));

  return (
    <div className="stage" style={{ width: stock.pageW * ppi, height: stock.pageH * ppi, background: "#fff", overflow: "hidden" }} aria-label="Sheet preview">
      {Array.from({ length: perSheet }, (_, k) => {
        const index = sheet * perSheet + k;
        const slot = labelSlot(stock, k);
        const style = { left: slot.x * ppi, top: slot.y * ppi, width: stock.w * ppi, height: stock.h * ppi };
        if (index >= total) return <div key={k} className="sheet-cell empty" style={style} />;
        const rec = recordObject(project, index);
        return (
          <button
            key={k}
            className={`sheet-cell ${bad.has(index) ? "bad" : ""}`}
            style={style}
            title={`Edit ${recordName(project, index)}`}
            onClick={() => {
              const s = useEditor.getState();
              s.setRecord(index);
              s.setView("design");
            }}
          >
            {project.elements.map((el) => (
              <ElementView key={el.id} el={el} ppi={ppi} ox={0} oy={0} record={rec} />
            ))}
          </button>
        );
      })}
    </div>
  );
}

export function Canvas({ issues }: { issues: Issue[] }) {
  const project = useEditor((s) => s.project)!;
  const { view, show, guides, setView, setShow, setGuides } = useEditor();
  const wrap = useRef<HTMLDivElement>(null);
  const width = useWidth(wrap);
  const sheet = project.kind === "label" && view === "sheet";
  const g = geometry(project);

  return (
    <>
      <div className="canvas-tools">
        {project.kind === "label" && (
          <div className="seg" role="group" aria-label="View">
            <button className={!sheet ? "on" : ""} onClick={() => setView("design")}>Design</button>
            <button className={sheet ? "on" : ""} onClick={() => setView("sheet")}>Sheet</button>
          </div>
        )}
        {!sheet && (
          <div className="seg" role="group" aria-label="Preview content">
            <button className={show === "data" ? "on" : ""} onClick={() => setShow("data")}>Show data</button>
            <button className={show === "fields" ? "on" : ""} onClick={() => setShow("fields")}>Show field names</button>
          </div>
        )}
        {!sheet && (
          <label className="muted small-text">
            <input type="checkbox" checked={guides} onChange={(e) => setGuides(e.target.checked)} /> Guides
          </label>
        )}
        <div className="spacer" />
        <span className="muted small-text">
          {sheet ? "Every record placed on the stock · click a label to edit it" : g.bleed ? <><span style={{ color: "#c22f2f" }}>■</span> bleed · <span style={{ color: "#6ea0ff" }}>┅</span> safe area · white = trimmed card</> : <><span style={{ color: "#6ea0ff" }}>┅</span> safe area</>}
        </span>
      </div>
      <div className="stage-wrap" ref={wrap}>
        {width > 0 && (sheet ? <SheetStage issues={issues} available={width} /> : <DesignStage issues={issues} available={width} />)}
      </div>
    </>
  );
}
