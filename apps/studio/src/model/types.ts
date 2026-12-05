/** Studio's editing model. Lengths are inches, measured from the top-left of
 * the trimmed card or of one label. Conversion to the Print Forge template
 * format (points or inches, lower-left origin) happens only on export. */

export type Kind = "card" | "label";
export type Units = "in" | "mm";
export type ElementType = "text" | "line" | "rect" | "qr" | "image";
export type TextAlign = "left" | "center" | "right";
export type TextOverflow = "error" | "shrink" | "clip";

interface BaseElement {
  id: string;
  type: ElementType;
  x: number;
  y: number;
  w: number;
  h: number;
  locked: boolean;
}

export interface TextElement extends BaseElement {
  type: "text";
  value: string;
  /** Id of a family in the font catalog (model/fonts.json). */
  fontFamily: string;
  fontSize: number;
  bold: boolean;
  italic: boolean;
  align: TextAlign;
  color: string;
  overflow: TextOverflow;
}

/** A horizontal rule; `h` is always 0. */
export interface LineElement extends BaseElement {
  type: "line";
  stroke: number;
  color: string;
}

export interface RectElement extends BaseElement {
  type: "rect";
  fill: string | null;
  stroke: number;
  color: string;
}

export interface QrElement extends BaseElement {
  type: "qr";
  value: string;
  color: string;
}

/** How an image fills its box, as in the engine: `contain` shows all of it,
 * `cover` fills the box and crops the overflow, `stretch` distorts to fit. */
export type ImageFit = "contain" | "cover" | "stretch";
export type ImageFormat = "png" | "jpeg" | "svg";

/** A logo or photo uploaded to the Studio server (see apps/studio-server/src/uploads.rs). */
export interface ImageElement extends BaseElement {
  type: "image";
  /** Template asset path of the upload, `uploads/<hash>.<ext>`. */
  src: string;
  format: ImageFormat;
  /** The file name the author uploaded, for display only. */
  name: string;
  /** Intrinsic size: pixels for PNG and JPEG, points for SVG. */
  naturalW: number;
  naturalH: number;
  fit: ImageFit;
  /** Resizing keeps the box's proportions. */
  keepAspect: boolean;
}

export type StudioElement = TextElement | LineElement | RectElement | QrElement | ImageElement;

export interface DataTable {
  source: string;
  columns: string[];
  rows: string[][];
}

export interface Project {
  version: 1;
  id: string;
  kind: Kind;
  name: string;
  /** Key into CARD_SIZES or LABEL_STOCKS. */
  size: string;
  elements: StudioElement[];
  data: DataTable | null;
  /** Bound fields the author allowed to be empty. */
  optional: string[];
}

export type Severity = "error" | "warning";

export type FixAction =
  | { kind: "shrink"; elementId: string }
  | { kind: "show"; elementId?: string; record?: number }
  | { kind: "editRecord"; record: number; field: string }
  | { kind: "allowEmpty"; field: string }
  | { kind: "moveInside"; elementId: string }
  | { kind: "moveIntoSafe"; elementId: string }
  | { kind: "makeSquare"; elementId: string }
  | { kind: "fitResolution"; elementId: string; dpi: number }
  | { kind: "fontStyle"; elementId: string; bold: boolean; italic: boolean }
  | { kind: "defaultFont"; elementId: string }
  | { kind: "delete"; elementId: string }
  | { kind: "openData" };

export interface Fix {
  label: string;
  action: FixAction;
}

export interface Issue {
  key: string;
  severity: Severity;
  code: string;
  message: string;
  /** "engine" when the Print Forge engine reported it, "studio" for editor-only checks. */
  source: "engine" | "studio";
  elementId?: string;
  record?: number;
  fixes: Fix[];
}
