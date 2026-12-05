/** Browser-side text measurement, used only to draw the preview (shrunk font
 * sizes, wrapping). Whether text fits is decided by the engine check. */
import { cssFamily } from "./fonts";
import type { TextElement } from "./types";

const LINE_HEIGHT = 1.2;

/** A CSS `font` shorthand for the element's family and style. */
export function cssFont(el: Pick<TextElement, "fontFamily" | "bold" | "italic">, size: number): string {
  return `${el.italic ? "italic " : ""}${el.bold ? "bold " : ""}${size}px ${cssFamily(el.fontFamily)}`;
}

let context: CanvasRenderingContext2D | null | undefined;
function measure(): CanvasRenderingContext2D | null {
  if (context === undefined) context = typeof document === "undefined" ? null : document.createElement("canvas").getContext("2d");
  return context;
}

function lineCount(ctx: CanvasRenderingContext2D, el: TextElement, text: string, size: number, width: number): number {
  ctx.font = cssFont(el, size); // units cancel out: px here stand for pt
  let lines = 0;
  for (const paragraph of text.split("\n")) {
    let line = "";
    for (const word of paragraph.split(/(\s+)/)) {
      const trial = line + word;
      if (ctx.measureText(trial.trimEnd()).width <= width || line.trim() === "") {
        line = trial;
        while (ctx.measureText(line.trimEnd()).width > width && line.trim().length > 1) {
          let cut = line.length - 1;
          while (cut > 1 && ctx.measureText(line.slice(0, cut)).width > width) cut--;
          lines++;
          line = line.slice(cut);
        }
      } else {
        lines++;
        line = word.trimStart();
      }
    }
    lines++;
  }
  return lines;
}

/** The font size to draw `text` at, and whether it appears to fit. */
export function fitText(el: TextElement, text: string): { size: number; fits: boolean } {
  const ctx = measure();
  if (!ctx) return { size: el.fontSize, fits: true };
  const widthPt = el.w * 72;
  const heightPt = el.h * 72;
  const fits = (size: number) => lineCount(ctx, el, text, size, widthPt) * size * LINE_HEIGHT <= heightPt + 0.5;
  if (fits(el.fontSize)) return { size: el.fontSize, fits: true };
  if (el.overflow === "shrink") {
    for (let size = el.fontSize - 0.25; size >= 4; size -= 0.25) if (fits(size)) return { size, fits: true };
    return { size: 4, fits: false };
  }
  return { size: el.fontSize, fits: false };
}
