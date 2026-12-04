import type { Kind, Project } from "./types";

export const MM_PER_INCH = 25.4;
const mm = (value: number) => value / MM_PER_INCH;

export interface CardSize {
  label: string;
  w: number;
  h: number;
  bleed: number;
  safe: number;
}

/** Die-cut sheet stock. All lengths in inches. */
export interface LabelStock {
  label: string;
  pageW: number;
  pageH: number;
  cols: number;
  rows: number;
  w: number;
  h: number;
  left: number;
  top: number;
  gapX: number;
  gapY: number;
}

export const CARD_SIZES: Record<string, CardSize> = {
  us: { label: "US business card — 3.5 × 2 in", w: 3.5, h: 2, bleed: 0.125, safe: 0.125 },
  eu: { label: "EU business card — 85 × 55 mm", w: mm(85), h: mm(55), bleed: mm(3), safe: mm(3) },
};

export const LABEL_STOCKS: Record<string, LabelStock> = {
  addr30: {
    label: "Address labels — 1 × 2⅝ in, 30 per Letter sheet",
    pageW: 8.5, pageH: 11, cols: 3, rows: 10, w: 2.625, h: 1, left: 0.1875, top: 0.5, gapX: 0.125, gapY: 0,
  },
  ship10: {
    label: "Shipping labels — 2 × 4 in, 10 per Letter sheet",
    pageW: 8.5, pageH: 11, cols: 2, rows: 5, w: 4, h: 2, left: 0.15625, top: 0.5, gapX: 0.1875, gapY: 0,
  },
  a4_21: {
    label: "A4 labels — 38.1 × 63.5 mm, 21 per sheet",
    pageW: mm(210), pageH: mm(297), cols: 3, rows: 7, w: mm(63.5), h: mm(38.1), left: mm(7.2), top: mm(15.3), gapX: mm(2.5), gapY: 0,
  },
};

export const LABEL_SAFE = 0.0625;

export interface Geometry {
  /** Trimmed card or single label size. */
  w: number;
  h: number;
  bleed: number;
  safe: number;
  stock?: LabelStock;
}

export function sizeOptions(kind: Kind): Record<string, { label: string }> {
  return kind === "card" ? CARD_SIZES : LABEL_STOCKS;
}

export function sizeLabel(project: Pick<Project, "kind" | "size">): string {
  return sizeOptions(project.kind)[project.size]?.label ?? project.size;
}

export function geometry(project: Pick<Project, "kind" | "size">): Geometry {
  if (project.kind === "card") {
    const size = CARD_SIZES[project.size] ?? CARD_SIZES.us;
    return { w: size.w, h: size.h, bleed: size.bleed, safe: size.safe };
  }
  const stock = LABEL_STOCKS[project.size] ?? LABEL_STOCKS.addr30;
  return { w: stock.w, h: stock.h, bleed: 0, safe: LABEL_SAFE, stock };
}

export const labelsPerSheet = (stock: LabelStock) => stock.cols * stock.rows;

/** Top-left of label `index` on its sheet, in inches from the page's top-left. */
export function labelSlot(stock: LabelStock, index: number): { x: number; y: number } {
  const onSheet = index % labelsPerSheet(stock);
  const row = Math.floor(onSheet / stock.cols);
  const col = onSheet % stock.cols;
  return { x: stock.left + col * (stock.w + stock.gapX), y: stock.top + row * (stock.h + stock.gapY) };
}
