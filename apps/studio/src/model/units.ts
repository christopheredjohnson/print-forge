import { MM_PER_INCH } from "./geometry";
import type { Units } from "./types";

export function round(value: number, digits = 4): number {
  const factor = 10 ** digits;
  return Math.round(value * factor) / factor;
}

/** Display an inch length in the author's units. */
export function formatLength(inches: number, units: Units): string {
  return units === "mm" ? String(round(inches * MM_PER_INCH, 1)) : String(round(inches, 3));
}

/** Parse a length typed in the author's units back to inches. */
export function parseLength(text: string, units: Units): number | null {
  const value = Number.parseFloat(text);
  if (!Number.isFinite(value)) return null;
  return units === "mm" ? value / MM_PER_INCH : value;
}

export const SNAP = 1 / 32;
export const snap = (value: number) => Math.round(value / SNAP) * SNAP;
