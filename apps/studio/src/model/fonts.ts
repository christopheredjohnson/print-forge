/** The fonts Studio offers. The catalog is `fonts.json`, shared with the
 * Studio server's API tests; the files live in examples/assets/fonts/ (see its
 * README for sources and licences). Template paths resolve against the
 * server's asset directory, and the browser loads the same files through
 * `/api/fonts/…`, so the canvas draws with the font the PDF embeds. */
import catalog from "./fonts.json";
import type { TextElement } from "./types";

/** Template `font_style` names, which are also the keys of a family's files. */
export type FontStyle = "regular" | "bold" | "italic" | "bold_italic";

export interface FontFamily {
  /** Stable id stored in projects. */
  id: string;
  /** Family name shown to authors and declared in templates. */
  name: string;
  /** CSS fallback while the file loads. */
  fallback: string;
  /** Template asset paths; `regular` is required, other styles are optional. */
  files: { regular: string } & Partial<Record<Exclude<FontStyle, "regular">, string>>;
}

export const FONTS: readonly FontFamily[] = catalog;

/** Every text element starts in, and older projects migrate to, Liberation
 * Sans: it has Helvetica's widths, which Studio used before fonts were choosable. */
export const DEFAULT_FONT = "liberation-sans";

const FONT_DIR = "assets/fonts/";

export const fontFamily = (id: string): FontFamily | undefined => FONTS.find((f) => f.id === id);

export function fontStyle(bold: boolean, italic: boolean): FontStyle {
  if (bold) return italic ? "bold_italic" : "bold";
  return italic ? "italic" : "regular";
}

export const styleName = (style: FontStyle): string => ({ regular: "Regular", bold: "Bold", italic: "Italic", bold_italic: "Bold Italic" })[style];

export const hasStyle = (family: FontFamily, style: FontStyle): boolean => Boolean(family.files[style]);

/** The style a text element asks for, and whether its family has it. */
export function textStyle(el: Pick<TextElement, "fontFamily" | "bold" | "italic">): { family: FontFamily | undefined; style: FontStyle; available: boolean } {
  const family = fontFamily(el.fontFamily);
  const style = fontStyle(el.bold, el.italic);
  return { family, style, available: !!family && hasStyle(family, style) };
}

/** CSS family name for a catalog font, namespaced so an installed copy of the
 * same family (possibly another version) never stands in for the served file. */
export const cssFamily = (id: string): string => `"pf-${id}", ${fontFamily(id)?.fallback ?? "sans-serif"}`;

/** Where the Studio server serves a catalog file to the browser. */
export const fontUrl = (path: string): string => `/api/fonts/${path.slice(FONT_DIR.length)}`;

/** `@font-face` rules for every catalog file. Browsers only download a face
 * when text uses it. */
export function fontFaceCss(): string {
  const faces = { regular: [400, "normal"], bold: [700, "normal"], italic: [400, "italic"], bold_italic: [700, "italic"] } as const;
  return FONTS.flatMap((family) =>
    (Object.keys(faces) as FontStyle[]).flatMap((style) => {
      const path = family.files[style];
      if (!path) return [];
      const [weight, slant] = faces[style];
      return [`@font-face { font-family: "pf-${family.id}"; src: url("${fontUrl(path)}") format("truetype"); font-weight: ${weight}; font-style: ${slant}; font-display: swap; }`];
    }),
  ).join("\n");
}
