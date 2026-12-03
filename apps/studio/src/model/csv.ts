import type { DataTable } from "./types";

/** Parse RFC 4180-style CSV. The first non-empty row is the header. */
export function parseCsv(text: string, source: string): DataTable {
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let quoted = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') {
        cell += '"';
        i++;
      } else if (c === '"') quoted = false;
      else cell += c;
    } else if (c === '"') quoted = true;
    else if (c === ",") {
      row.push(cell);
      cell = "";
    } else if (c === "\n" || c === "\r") {
      if (c === "\r" && text[i + 1] === "\n") i++;
      row.push(cell);
      cell = "";
      rows.push(row);
      row = [];
    } else cell += c;
  }
  if (cell !== "" || row.length) {
    row.push(cell);
    rows.push(row);
  }
  const nonEmpty = rows.filter((r) => r.some((c) => c.trim() !== ""));
  if (!nonEmpty.length) return { source, columns: [], rows: [] };
  const columns = nonEmpty[0].map((c) => c.trim().replace(/^﻿/, ""));
  return {
    source,
    columns,
    rows: nonEmpty.slice(1).map((r) => columns.map((_, i) => (r[i] ?? "").trim())),
  };
}

export function toCsv(data: DataTable): string {
  const cell = (value: string) => (/[",\n\r]/.test(value) ? `"${value.replace(/"/g, '""')}"` : value);
  return [data.columns, ...data.rows].map((r) => r.map(cell).join(",")).join("\n") + "\n";
}

/** Problems that stop a table from being used as data, or null. */
export function csvProblem(data: DataTable): string | null {
  if (!data.columns.length) return "That file has no rows we could read.";
  if (data.columns.some((c) => !c)) return "Every column needs a heading in the first row.";
  const seen = new Set<string>();
  for (const c of data.columns) {
    if (seen.has(c)) return `The heading “${c}” appears twice. Headings must be unique.`;
    seen.add(c);
  }
  if (!data.rows.length) return "That file has headings but no rows.";
  return null;
}
