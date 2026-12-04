const TOKEN = /\{\{\s*([^}]+?)\s*\}\}/g;

export function tokensIn(value: string): string[] {
  return Array.from(value.matchAll(TOKEN), (m) => m[1]);
}

export function resolveTokens(value: string, record: Record<string, string> | null): string {
  return value.replace(TOKEN, (_, key: string) => (record && key in record ? record[key] : `{{${key}}}`));
}

/** Split a value into literal text and field tokens, for rendering chips. */
export function splitTokens(value: string): Array<{ text: string; field?: string }> {
  const parts: Array<{ text: string; field?: string }> = [];
  let last = 0;
  for (const m of value.matchAll(TOKEN)) {
    if (m.index! > last) parts.push({ text: value.slice(last, m.index) });
    parts.push({ text: m[0], field: m[1] });
    last = m.index! + m[0].length;
  }
  if (last < value.length) parts.push({ text: value.slice(last) });
  return parts;
}

/** Insert `{{field}}` replacing [start, end), adding a space when appending to text. */
export function insertToken(value: string, field: string, start = value.length, end = start): string {
  const token = `{{${field}}}`;
  const appending = start === value.length && start === end;
  const separator = appending && value && !/\s$/.test(value) ? " " : "";
  return value.slice(0, start) + separator + token + value.slice(end);
}
