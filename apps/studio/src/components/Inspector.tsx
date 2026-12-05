import { useEffect, useRef, useState } from "react";
import { contentSelection, duplicateElement, IMAGE_ACCEPT, insertField, removeElement, replaceImage } from "../actions";
import { fontFamily, fontStyle, hasStyle, styleName } from "../model/fonts";
import { sizeLabel } from "../model/geometry";
import { effectiveDpi, imageUrl, PRINT_DPI } from "../model/image";
import { describeElement } from "../model/project";
import { formatLength, parseLength, SNAP } from "../model/units";
import type { ImageElement, ImageFit, StudioElement, TextElement, TextOverflow } from "../model/types";
import { useEditor } from "../store";
import { FontPicker } from "./FontPicker";

/** A text input that commits on blur or Enter, so typing doesn't flood undo history. */
function CommitInput({ id, value, onCommit, type = "number", step, min }: { id: string; value: string; onCommit: (text: string) => void; type?: string; step?: number; min?: number }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  return (
    <input
      id={id}
      type={type}
      value={text}
      step={step}
      min={min}
      onChange={(e) => setText(e.target.value)}
      onBlur={() => text !== value && onCommit(text)}
      onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
    />
  );
}

/** Color pickers preview live while dragging and record one undo step when they lose focus. */
function ColorInput({ id, elementId, value, apply }: { id: string; elementId: string; value: string; apply: (target: StudioElement, value: string) => void }) {
  const { beginGesture, live, endGesture } = useEditor();
  return (
    <input
      id={id}
      type="color"
      value={value}
      onFocus={beginGesture}
      onChange={(e) => {
        const color = e.target.value;
        live((p) => {
          const target = p.elements.find((x) => x.id === elementId);
          if (target) apply(target, color);
        });
      }}
      onBlur={() => endGesture("style_changed")}
    />
  );
}

function ContentEditor({ el }: { el: StudioElement & { value: string } }) {
  const { beginGesture, live, endGesture, project } = useEditor();
  const columns = project?.data?.columns ?? [];
  const remember = (target: HTMLTextAreaElement) => {
    contentSelection.elementId = el.id;
    contentSelection.start = target.selectionStart;
    contentSelection.end = target.selectionEnd;
  };
  return (
    <>
      <label className="field" htmlFor="i-value">{el.type === "qr" ? "QR content" : "Text"}</label>
      <textarea
        id="i-value"
        value={el.value}
        disabled={el.locked}
        onFocus={beginGesture}
        onChange={(e) => {
          const value = e.target.value;
          live((p) => {
            const target = p.elements.find((x) => x.id === el.id);
            if (target && "value" in target) target.value = value;
          });
          remember(e.target);
        }}
        onSelect={(e) => remember(e.currentTarget)}
        onBlur={(e) => {
          remember(e.currentTarget);
          endGesture("content_edited");
        }}
      />
      <select
        aria-label="Insert field"
        value=""
        disabled={!columns.length || el.locked}
        onChange={(e) => e.target.value && insertField(e.target.value)}
        style={{ marginTop: 6 }}
      >
        <option value="">{columns.length ? "Insert field…" : "Load data to insert fields"}</option>
        {columns.map((c) => <option key={c} value={c}>{c}</option>)}
      </select>
    </>
  );
}

/** Font, bold and italic. A toggle that would ask for a style the family
 * doesn't have is disabled; one already on stays switchable off. */
function FontSettings({ el, update }: { el: TextElement; update: (prop: string, mutate: (target: StudioElement) => void) => void }) {
  const family = fontFamily(el.fontFamily);
  const toggle = (prop: "bold" | "italic", label: string) => {
    const next = { bold: el.bold, italic: el.italic, [prop]: !el[prop] };
    const style = fontStyle(next.bold, next.italic);
    const unavailable = !el[prop] && (!family || !hasStyle(family, style));
    return (
      <label style={{ fontSize: 13, fontWeight: prop === "bold" ? 700 : undefined, fontStyle: prop === "italic" ? "italic" : undefined }} title={unavailable ? `${family?.name ?? "This font"} has no ${styleName(style)} style` : undefined} className={unavailable ? "muted" : undefined}>
        <input type="checkbox" checked={el[prop]} disabled={unavailable} onChange={(e) => update(prop, (t) => t.type === "text" && (t[prop] = e.target.checked))} /> {label}
      </label>
    );
  };
  return (
    <>
      <label className="field" htmlFor="i-font">Font</label>
      <FontPicker id="i-font" value={el.fontFamily} onChange={(id) => update("fontFamily", (t) => t.type === "text" && (t.fontFamily = id))} />
      <div className="row" style={{ marginTop: 8, gap: 16 }}>
        {toggle("bold", "Bold")}
        {toggle("italic", "Italic")}
      </div>
    </>
  );
}

const FIT_LABELS: Record<ImageFit, { label: string; title: string }> = {
  contain: { label: "Fit", title: "Show the whole image inside the box" },
  cover: { label: "Fill", title: "Fill the box and crop what doesn't fit" },
  stretch: { label: "Stretch", title: "Stretch the image to the box's shape" },
};

function ImageSettings({ el, projectId, update }: { el: ImageElement; projectId: string; update: (prop: string, mutate: (target: StudioElement) => void) => void }) {
  const fileInput = useRef<HTMLInputElement>(null);
  const dpi = effectiveDpi(el);
  const natural = el.format === "svg" ? "Vector (SVG) · sharp at any size" : `${el.naturalW} × ${el.naturalH} px · ${Math.round(dpi ?? 0)} DPI at this size`;
  return (
    <>
      <div className="image-thumb">
        <img src={imageUrl(projectId, el.src)} alt="" />
        <div className="meta">
          <strong title={el.name}>{el.name}</strong>
          <span className={dpi !== null && dpi < PRINT_DPI ? "warn-text" : "muted"}>{natural}</span>
        </div>
      </div>
      <button className="small" disabled={el.locked} onClick={() => fileInput.current?.click()}>Replace image…</button>
      <input
        ref={fileInput}
        type="file"
        accept={IMAGE_ACCEPT}
        hidden
        aria-label="Replacement image file"
        onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = "";
          if (file) void replaceImage(el.id, file);
        }}
      />
      <label className="field">Fit in box</label>
      <div className="seg" role="group" aria-label="Fit">
        {(Object.keys(FIT_LABELS) as ImageFit[]).map((fit) => (
          <button key={fit} className={el.fit === fit ? "on" : ""} title={FIT_LABELS[fit].title} onClick={() => update("fit", (t) => t.type === "image" && (t.fit = fit))}>
            {FIT_LABELS[fit].label}
          </button>
        ))}
      </div>
      <label style={{ display: "block", marginTop: 10, fontSize: 13 }}>
        <input
          type="checkbox"
          checked={el.keepAspect}
          onChange={(e) => update("keepAspect", (t) => {
            if (t.type !== "image") return;
            t.keepAspect = e.target.checked;
            // Re-locking snaps the box back to the image's own shape.
            if (t.keepAspect) t.h = (t.w * t.naturalH) / t.naturalW;
          })}
        /> Keep proportions <span className="muted small-text">(⇧ while resizing switches)</span>
      </label>
    </>
  );
}

export function Inspector() {
  const project = useEditor((s) => s.project)!;
  const { selected, units, change } = useEditor();
  const el = project.elements.find((e) => e.id === selected);

  if (!el) {
    return (
      <aside className="right">
        <h2>{project.kind === "card" ? "Card" : "Label"}</h2>
        <p className="muted" style={{ fontSize: 13 }}>{sizeLabel(project)}</p>
        <div className="empty-insp">
          Select something on the {project.kind} to edit it.
          <br />
          <br />
          Drag to move · drag the corner to resize · arrow keys nudge (⇧ for ⅛ in) · ⌥ disables snapping · Delete removes.
        </div>
      </aside>
    );
  }

  const update = (prop: string, mutate: (target: StudioElement) => void) =>
    change((p) => {
      const target = p.elements.find((x) => x.id === el.id);
      if (target) mutate(target);
    }, "style_changed", { prop });

  const length = (key: "x" | "y" | "w" | "h", label: string) => (
    <div>
      <label className="field" htmlFor={`i-${key}`}>{label}</label>
      <div className="unit-suffix">
        <CommitInput
          id={`i-${key}`}
          value={formatLength(el[key], units)}
          step={units === "mm" ? 0.5 : SNAP}
          onCommit={(text) => {
            const inches = parseLength(text, units);
            if (inches === null) return;
            change((p) => {
              const target = p.elements.find((x) => x.id === el.id);
              if (!target) return;
              const ratio = target.h / target.w;
              target[key] = key === "w" || key === "h" ? Math.max(SNAP, inches) : inches;
              if (target.type === "qr" && key === "w") target.h = target.w;
              if (target.type === "image" && target.keepAspect && ratio > 0) {
                if (key === "w") target.h = target.w * ratio;
                if (key === "h") target.w = target.h / ratio;
              }
            }, "geometry_typed", { prop: key });
          }}
        />
        <span>{units}</span>
      </div>
    </div>
  );

  const points = (id: string, label: string, value: number, min: number, apply: (target: StudioElement, v: number) => void) => (
    <div>
      <label className="field" htmlFor={id}>{label}</label>
      <CommitInput id={id} value={String(value)} step={0.25} min={min} onCommit={(text) => {
        const v = Number.parseFloat(text);
        if (Number.isFinite(v) && v >= min) update(id, (t) => apply(t, v));
      }} />
    </div>
  );

  return (
    <aside className="right">
      <div className="row" style={{ justifyContent: "space-between" }}>
        <h2>{describeElement(el).split(" “")[0]}</h2>
        <div className="row">
          <button className="small" onClick={() => duplicateElement(el.id)}>Duplicate</button>
          <button className="small danger" onClick={() => removeElement(el.id)}>Delete</button>
        </div>
      </div>

      {(el.type === "text" || el.type === "qr") && <ContentEditor el={el} />}

      {el.type === "text" && (
        <>
          <FontSettings el={el} update={update} />
          <div className="grid2">
            {points("i-size", "Size (pt)", el.fontSize, 4, (t, v) => t.type === "text" && (t.fontSize = v))}
            <div>
              <label className="field" htmlFor="i-color">Color</label>
              <ColorInput id="i-color" value={el.color} elementId={el.id} apply={(t, v) => t.type === "text" && (t.color = v)} />
            </div>
          </div>
          <div className="row" style={{ marginTop: 10 }}>
            <div className="seg" role="group" aria-label="Alignment">
              {(["left", "center", "right"] as const).map((a) => (
                <button key={a} className={el.align === a ? "on" : ""} onClick={() => update("align", (t) => t.type === "text" && (t.align = a))}>
                  {{ left: "⇤ Left", center: "↔ Center", right: "Right ⇥" }[a]}
                </button>
              ))}
            </div>
          </div>
          <label className="field" htmlFor="i-overflow">When text doesn't fit</label>
          <select id="i-overflow" value={el.overflow} onChange={(e) => update("overflow", (t) => t.type === "text" && (t.overflow = e.target.value as TextOverflow))}>
            <option value="error">Stop and tell me</option>
            <option value="shrink">Shrink text to fit</option>
            <option value="clip">Cut it off</option>
          </select>
        </>
      )}

      {el.type === "rect" && (
        <div className="grid2">
          <div>
            <label className="field" htmlFor="i-fill">Fill</label>
            <ColorInput id="i-fill" value={el.fill ?? "#ffffff"} elementId={el.id} apply={(t, v) => t.type === "rect" && (t.fill = v)} />
          </div>
          {points("i-stroke", "Border (pt)", el.stroke, 0, (t, v) => t.type === "rect" && (t.stroke = v))}
          {el.stroke > 0 && (
            <div>
              <label className="field" htmlFor="i-color">Border color</label>
              <ColorInput id="i-color" value={el.color} elementId={el.id} apply={(t, v) => t.type === "rect" && (t.color = v)} />
            </div>
          )}
        </div>
      )}

      {el.type === "line" && (
        <div className="grid2">
          {points("i-stroke", "Thickness (pt)", el.stroke, 0.25, (t, v) => t.type === "line" && (t.stroke = v))}
          <div>
            <label className="field" htmlFor="i-color">Color</label>
            <ColorInput id="i-color" value={el.color} elementId={el.id} apply={(t, v) => t.type === "line" && (t.color = v)} />
          </div>
        </div>
      )}

      {el.type === "image" && <ImageSettings el={el} projectId={project.id} update={update} />}

      {el.type === "qr" && (
        <>
          <label className="field" htmlFor="i-color">Color</label>
          <ColorInput id="i-color" value={el.color} elementId={el.id} apply={(t, v) => t.type === "qr" && (t.color = v)} />
          <p className="muted small-text">The canvas shows a placeholder pattern; the PDF encodes the real content.</p>
        </>
      )}

      <h3>Position <span className="note">(from top-left of {project.kind === "card" ? "trimmed card" : "label"})</span></h3>
      <div className="grid2">
        {length("x", "Left")}
        {length("y", "Top")}
        {length("w", el.type === "line" ? "Length" : el.type === "qr" ? "Size" : "Width")}
        {el.type !== "line" && el.type !== "qr" && length("h", "Height")}
      </div>
      <label style={{ display: "block", marginTop: 12, fontSize: 13 }}>
        <input type="checkbox" checked={el.locked} onChange={(e) => change((p) => {
          const t = p.elements.find((x) => x.id === el.id);
          if (t) t.locked = e.target.checked;
        }, "lock_changed")} /> Lock position
      </label>
    </aside>
  );
}
