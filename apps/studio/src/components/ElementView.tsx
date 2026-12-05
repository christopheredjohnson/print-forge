import { memo, useState, type CSSProperties, type ReactNode } from "react";
import { useFontsLoaded } from "../fontLoading";
import { cssFamily } from "../model/fonts";
import { imageUrl } from "../model/image";
import { fitText } from "../model/textFit";
import { resolveTokens, splitTokens } from "../model/tokens";
import type { ImageElement, StudioElement } from "../model/types";
import { useEditor } from "../store";

interface Props {
  el: StudioElement;
  /** Pixels per inch. */
  ppi: number;
  /** Offset of the trim/label origin inside the container, in inches. */
  ox: number;
  oy: number;
  record: Record<string, string> | null;
  showFields?: boolean;
  interactive?: boolean;
  selected?: boolean;
  problem?: boolean;
}

/** A deterministic placeholder pattern with finder squares. The PDF encodes the real value. */
function qrModules(seed: string, n = 21): boolean[] {
  let h = 2166136261;
  for (const c of seed) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
  const modules: boolean[] = [];
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      const fx = x < 7 ? 0 : x >= n - 7 ? n - 7 : -1;
      const fy = y < 7 ? 0 : y >= n - 7 ? n - 7 : -1;
      if (fx >= 0 && fy >= 0 && !(fx === n - 7 && fy === n - 7)) {
        const dx = x - fx;
        const dy = y - fy;
        modules.push(dx === 0 || dy === 0 || dx === 6 || dy === 6 || (dx >= 2 && dx <= 4 && dy >= 2 && dy <= 4));
      } else {
        h = Math.imul(h ^ (x * 31 + y), 2654435761);
        modules.push(((h >>> 15) & 1) === 1);
      }
    }
  }
  return modules;
}

const OBJECT_FIT = { contain: "contain", cover: "cover", stretch: "fill" } as const;

/** The uploaded file, fitted to the box the way the engine fits it. */
function ImageBody({ el }: { el: ImageElement }) {
  const projectId = useEditor((s) => s.project?.id);
  const url = projectId ? imageUrl(projectId, el.src) : "";
  const [failed, setFailed] = useState<string | null>(null);
  if (!url || failed === url) return <div className="image-missing">Image missing</div>;
  return <img src={url} alt={el.name} draggable={false} onError={() => setFailed(url)} style={{ objectFit: OBJECT_FIT[el.fit] }} />;
}

function textContent(value: string, record: Record<string, string> | null, showFields: boolean, interactive: boolean): ReactNode[] {
  return splitTokens(value).map((part, i) => {
    if (!part.field) return part.text;
    if (showFields || !record || !(part.field in record)) return <span key={i} className="token">{part.field}</span>;
    const resolved = record[part.field];
    if (resolved.trim()) return resolved;
    return interactive ? <span key={i} className="empty-token">{part.field} empty</span> : "";
  });
}

export const ElementView = memo(function ElementView({ el, ppi, ox, oy, record, showFields = false, interactive = false, selected = false, problem = false }: Props) {
  // Text is measured with the loaded font; draw again when fonts finish loading.
  useFontsLoaded();
  const left = (ox + el.x) * ppi;
  const top = (oy + el.y) * ppi;
  const classes = ["el", el.type];
  if (selected) classes.push("sel");
  if (problem) classes.push("problem");
  if (el.locked && interactive) classes.push("locked");
  const style: CSSProperties = { left, top, width: el.w * ppi, height: el.h * ppi };
  let body: ReactNode = null;

  switch (el.type) {
    case "text": {
      const size = showFields ? el.fontSize : fitText(el, resolveTokens(el.value, record)).size;
      Object.assign(style, { color: el.color, fontFamily: cssFamily(el.fontFamily), fontWeight: el.bold ? 700 : 400, fontStyle: el.italic ? "italic" : "normal", textAlign: el.align, fontSize: (size / 72) * ppi });
      if (el.overflow === "clip") style.overflow = "hidden";
      body = textContent(el.value, record, showFields, interactive);
      break;
    }
    case "line": {
      const thickness = Math.max(1, (el.stroke / 72) * ppi);
      const hit = interactive ? Math.max(thickness, 8) : thickness;
      Object.assign(style, { top: top - hit / 2, height: hit, display: "flex", alignItems: "center" });
      body = <div style={{ height: thickness, width: "100%", background: el.color }} />;
      break;
    }
    case "rect":
      style.background = el.fill ?? "transparent";
      if (el.stroke > 0) style.boxShadow = `inset 0 0 0 ${(el.stroke / 72) * ppi}px ${el.color}`;
      break;
    case "image":
      body = <ImageBody el={el} />;
      break;
    case "qr": {
      const n = 21;
      const quiet = 4 / (n + 8);
      const modules = qrModules(resolveTokens(el.value, record));
      style.background = "#fff";
      body = (
        <svg viewBox={`0 0 ${n} ${n}`} shapeRendering="crispEdges" style={{ position: "absolute", inset: `${quiet * 100}%`, width: `${(1 - 2 * quiet) * 100}%`, height: `${(1 - 2 * quiet) * 100}%` }} aria-hidden="true">
          {modules.map((on, i) => (on ? <rect key={i} x={i % n} y={Math.floor(i / n)} width="1" height="1" fill={el.color} /> : null))}
        </svg>
      );
      break;
    }
  }

  return (
    <div className={classes.join(" ")} style={style} data-id={el.id}>
      {body}
      {interactive && selected && !el.locked && <div className="handle" data-handle="resize" />}
    </div>
  );
});
