/**
 * "Auto-fix" for an import file: cleans the sheet before it is read, and says what it changed.
 * Rows are blanked rather than removed so that row numbers still match the person's file.
 */
import { normalizeHeader, parseDate, parseNumber, type FieldKey, type Mapping } from "./importParser";

export interface Repair { table: unknown[][]; changes: string[]; }

const DATE_FIELDS: FieldKey[] = ["joining_date", "leave_start", "leave_end", "reporting_date"];
const FOOTER = /^(page \d+( of \d+)?|printed( on| by)?\b.*|prepared by\b.*|generated( on| by)?\b.*|end of (report|list|file)|signature\b.*|confidential)$/i;

// zero-width marks and control characters that spreadsheets and copy-paste leave behind
// eslint-disable-next-line no-control-regex
const INVISIBLE = /[\u0000-\u0008\u000B-\u001F\u007F\u200B-\u200D\u2060\uFEFF]/g;

const tidy = (s: string) => s.replace(INVISIBLE, "").replace(/\s+/g, " ").trim();
const blank = (r: unknown[]) => r.every((c) => String(c ?? "") === "");

/** Only for names typed all in capitals or all in lower case; mixed case is left as written. */
export function fixNameCase(name: string): string {
  if (!/\p{L}/u.test(name) || (name !== name.toUpperCase() && name !== name.toLowerCase())) return name;
  return name.toLowerCase().replace(/(^|[\s\-'’.(])(\p{L})/gu, (_, before: string, letter: string) => before + letter.toUpperCase());
}

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
const some = (list: string[]) => list.slice(0, 3).join(", ") + (list.length > 3 ? ` and ${list.length - 3} more` : "");

export function repair(table: unknown[][], headerRow: number, mapping: Mapping): Repair {
  let spaced = 0, dates = 0, numbers = 0, emails = 0;
  const names: string[] = [];
  const junk: number[] = [];
  const headings: number[] = [];
  const repeats: number[] = [];

  const out = table.map((row) => row.map((c) => {
    if (typeof c !== "string") return c ?? "";
    const t = tidy(c);
    if (t !== c) spaced++;
    return t;
  }));

  const header = out[headerRow].map((c) => normalizeHeader(c)).join("|");
  const seen = new Set<string>();
  const nameCol = mapping.full_name;

  for (let i = headerRow + 1; i < out.length; i++) {
    const r = out[i];
    if (blank(r)) continue;
    const filled = r.map((c) => String(c ?? "")).filter(Boolean);
    const wipe = (list: number[]) => { list.push(i + 1); out[i] = r.map(() => ""); };

    if (r.map((c) => normalizeHeader(c)).join("|") === header) { wipe(headings); continue; }
    if (filled.every((c) => /^[-–—_=*.#~|:]+$/.test(c)) || (filled.length === 1 && FOOTER.test(filled[0]))) { wipe(junk); continue; }

    if (nameCol !== null && typeof r[nameCol] === "string") {
      const before = r[nameCol] as string;
      const after = fixNameCase(before);
      if (after !== before) { r[nameCol] = after; names.push(`${before} → ${after}`); }
    }
    for (const f of DATE_FIELDS) {
      const col = mapping[f];
      if (col === null) continue;
      const before = String(r[col] ?? "");
      const after = before && parseDate(r[col]);
      if (after && after !== before) { r[col] = after; dates++; }
    }
    if (mapping.opening_balance !== null) {
      const col = mapping.opening_balance;
      const before = r[col];
      const after = typeof before === "string" && before ? parseNumber(before) : null;
      if (after !== null && String(after) !== before) { r[col] = after; numbers++; }
    }
    if (mapping.email !== null) {
      const col = mapping.email;
      const before = String(r[col] ?? "");
      const after = before.toLowerCase().replace(/^mailto:/, "").replace(/\s+/g, "").replace(/[;,.]+$/, "");
      if (after !== before) { r[col] = after; emails++; }
    }

    const key = JSON.stringify(r.map((c) => String(c ?? "").toLowerCase()));
    // a lone repeated word is a section heading, which the reader needs; only full rows are duplicates
    if (filled.length > 1 && seen.has(key)) { wipe(repeats); continue; }
    seen.add(key);
  }

  const changes: string[] = [];
  const rows = (list: number[]) => `row ${some(list.map(String))}`;
  if (headings.length) changes.push(`Removed ${plural(headings.length, "repeated header row")} (${rows(headings)}).`);
  if (junk.length) changes.push(`Removed ${plural(junk.length, "separator or footer row")} (${rows(junk)}).`);
  if (repeats.length) changes.push(`Removed ${plural(repeats.length, "duplicate row")} (${rows(repeats)}).`);
  if (names.length) changes.push(`Fixed the capitals in ${plural(names.length, "name")}: ${some([...new Set(names)])}.`);
  if (spaced) changes.push(`Cleared extra spaces and hidden characters from ${plural(spaced, "cell")}.`);
  if (dates) changes.push(`Rewrote ${plural(dates, "date")} as YYYY-MM-DD.`);
  if (numbers) changes.push(`Cleaned ${plural(numbers, "leave balance")} to plain numbers.`);
  if (emails) changes.push(`Tidied ${plural(emails, "email address", "email addresses")}.`);

  return { table: out, changes };
}

/** The repaired sheet from its header down, without blank rows or empty unnamed columns. */
export function cleanedSheet(table: unknown[][], headerRow: number): { header: string[]; rows: string[][] } {
  const body = table.slice(headerRow + 1).filter((r) => !blank(r));
  const width = Math.max(table[headerRow].length, ...body.map((r) => r.length));
  const cols = Array.from({ length: width }, (_, i) => i).filter((i) => String(table[headerRow][i] ?? "") !== "" || body.some((r) => String(r[i] ?? "") !== ""));
  return {
    header: cols.map((i) => String(table[headerRow][i] ?? "") || `Column ${i + 1}`),
    rows: body.map((r) => cols.map((i) => String(r[i] ?? ""))),
  };
}
