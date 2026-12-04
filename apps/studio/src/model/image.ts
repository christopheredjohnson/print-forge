/** Uploaded images: where the canvas fetches them, and how sharp they print. */
import type { Geometry } from "./geometry";
import type { ImageElement, ImageFormat, Project } from "./types";

/** Print-ready output requires this (`PdfRenderOptions::print_ready`). */
export const PRINT_DPI = 300;
/** Below this an office print looks visibly soft. */
export const OFFICE_DPI = 150;

/** What the server returns for an upload. Sizes are pixels, or points for SVG. */
export interface UploadedImage {
  path: string;
  url: string;
  format: ImageFormat;
  width: number;
  height: number;
  bytes: number;
}

export const UPLOAD_PREFIX = "uploads/";

/** The URL the server serves an upload at, derived from the saved project so reopened projects show their images. */
export function imageUrl(projectId: string, src: string): string {
  return `/api/projects/${encodeURIComponent(projectId)}/uploads/${encodeURIComponent(src.slice(UPLOAD_PREFIX.length))}`;
}

export const usesUploads = (project: Project): boolean => project.elements.some((e) => e.type === "image");

/** Effective resolution of a raster image as placed, computed as the engine's
 * print-ready preflight does; `null` for vector SVGs, which have none. */
export function effectiveDpi(el: ImageElement): number | null {
  if (el.format === "svg" || el.w <= 0 || el.h <= 0) return null;
  const horizontal = el.naturalW / el.w;
  const vertical = el.naturalH / el.h;
  // `contain` scales the image down to fit inside the box, so the tighter axis
  // sets the scale; `cover` and `stretch` spread it across the whole box.
  return el.fit === "contain" ? Math.max(horizontal, vertical) : Math.min(horizontal, vertical);
}

/** The largest box, in the same proportions, at which the image still prints at `dpi`. */
export function sizeAtDpi(el: Pick<ImageElement, "w" | "h">, currentDpi: number, dpi: number): { w: number; h: number } {
  const scale = currentDpi / dpi;
  return { w: el.w * scale, h: el.h * scale };
}

/** Starting size for a new image: its own proportions, as large as prints at
 * 300 DPI up to 1¼ in on the long side, but at least ½ in, inside the safe area. */
export function initialImageSize(upload: Pick<UploadedImage, "format" | "width" | "height">, g: Geometry): { w: number; h: number } {
  const ratio = upload.height / upload.width;
  let long = 1.25;
  if (upload.format !== "svg") long = Math.max(0.5, Math.min(long, Math.max(upload.width, upload.height) / PRINT_DPI));
  let w = ratio <= 1 ? long : long / ratio;
  let h = w * ratio;
  const fit = Math.min(1, (g.w - 2 * g.safe) / w, (g.h - 2 * g.safe) / h);
  w *= fit;
  h *= fit;
  return { w, h };
}
