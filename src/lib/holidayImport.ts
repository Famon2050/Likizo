/** Parsers for holiday sources: calendar files (.ics), CSV lists and the Nager.Date online list. */
import Papa from "papaparse";
import { parseDate } from "./importParser";

export interface ParsedHoliday { name: string; date: string; provisional: boolean; }
export interface HolidayParseResult { rows: ParsedHoliday[]; warnings: string[]; }

const ISLAMIC = /\b(eid|idd|id al|maulid|mawlid|milad)\b/i;
/** Moon-dependent holidays are announced late, so anything imported for them stays provisional. */
export const looksIslamic = (name: string) => ISLAMIC.test(name);

function addDays(iso: string, days: number): string {
  const [y, m, d] = iso.split("-").map(Number);
  const dt = new Date(Date.UTC(y, m - 1, d + days));
  return `${dt.getUTCFullYear()}-${String(dt.getUTCMonth() + 1).padStart(2, "0")}-${String(dt.getUTCDate()).padStart(2, "0")}`;
}

function diffDays(a: string, b: string): number {
  const t = (s: string) => { const [y, m, d] = s.split("-").map(Number); return Date.UTC(y, m - 1, d); };
  return Math.round((t(b) - t(a)) / 86400000);
}

/** 20261209 or 20261209T000000Z -> 2026-12-09 */
function icsDate(v: string): string | null {
  const m = v.trim().match(/^(\d{4})(\d{2})(\d{2})/);
  return m ? `${m[1]}-${m[2]}-${m[3]}` : null;
}

function unescapeIcs(s: string): string {
  return s.replace(/\\n/gi, " ").replace(/\\([,;\\])/g, "$1").replace(/\s+/g, " ").trim();
}

export function parseIcs(text: string): HolidayParseResult {
  const rows: ParsedHoliday[] = [];
  const warnings: string[] = [];
  const seen = new Set<string>();
  // RFC 5545 line folding: a line starting with space/tab continues the previous one
  const lines = text.replace(/\r\n?/g, "\n").replace(/\n[ \t]/g, "").split("\n");

  let ev: { summary?: string; start?: string; end?: string; endIsDate?: boolean; cancelled?: boolean } | null = null;
  for (const line of lines) {
    if (line.startsWith("BEGIN:VEVENT")) { ev = {}; continue; }
    if (line.startsWith("END:VEVENT")) {
      if (ev) {
        if (ev.cancelled) { /* ignore cancelled events */ }
        else if (!ev.summary || !ev.start) warnings.push("An event without a name or date was skipped.");
        else {
          let days = 1;
          if (ev.end && ev.endIsDate) days = Math.min(7, Math.max(1, diffDays(ev.start, ev.end))); // all-day DTEND is exclusive
          for (let i = 0; i < days; i++) {
            const date = addDays(ev.start, i);
            const name = i === 0 ? ev.summary : `${ev.summary} (day ${i + 1})`;
            const key = `${date}|${name.toLowerCase()}`;
            if (seen.has(key)) continue;
            seen.add(key);
            rows.push({ name, date, provisional: looksIslamic(name) });
          }
        }
      }
      ev = null;
      continue;
    }
    if (!ev) continue;
    const idx = line.indexOf(":");
    if (idx < 0) continue;
    const left = line.slice(0, idx);
    const value = line.slice(idx + 1);
    const key = left.split(";")[0].toUpperCase();
    if (key === "SUMMARY") ev.summary = unescapeIcs(value);
    else if (key === "DTSTART") ev.start = icsDate(value) ?? undefined;
    else if (key === "DTEND") { ev.end = icsDate(value) ?? undefined; ev.endIsDate = /VALUE=DATE(?!-)/i.test(left) || /^\d{8}$/.test(value.trim()); }
    else if (key === "STATUS" && value.trim().toUpperCase() === "CANCELLED") ev.cancelled = true;
  }
  if (rows.length === 0 && warnings.length === 0) warnings.push("No events were found. Is this a calendar (.ics) file?");
  return { rows, warnings };
}

/** CSV / text list with a date and a name column (header optional, either order). */
export function parseHolidayCsv(text: string): HolidayParseResult {
  const parsed = Papa.parse<string[]>(text.trim(), { skipEmptyLines: true });
  const table = parsed.data.filter((r) => r.some((c) => String(c).trim() !== ""));
  const rows: ParsedHoliday[] = [];
  const warnings: string[] = [];
  if (table.length === 0) return { rows, warnings: ["The file is empty."] };

  const head = table[0].map((c) => String(c).trim().toLowerCase());
  let dateCol = head.findIndex((h) => /^(date|day|when)$/.test(h));
  let nameCol = head.findIndex((h) => /^(name|holiday|title|description|event|summary)$/.test(h));
  let start = 1;
  if (dateCol < 0 || nameCol < 0) {
    // no header: work out the order from the first row
    start = 0;
    const firstIsDate = parseDate(table[0][0]) !== null;
    dateCol = firstIsDate ? 0 : 1;
    nameCol = firstIsDate ? 1 : 0;
  }
  for (let i = start; i < table.length; i++) {
    const r = table[i];
    const name = String(r[nameCol] ?? "").trim();
    const date = parseDate(r[dateCol]);
    if (!name || !date) { warnings.push(`Row ${i + 1}: could not read a name and a date, skipped.`); continue; }
    rows.push({ name, date, provisional: looksIslamic(name) });
  }
  return { rows, warnings };
}

/** Response of https://date.nager.at/api/v3/PublicHolidays/{year}/{country}. Only public holidays are kept. */
export function parseNager(json: unknown): HolidayParseResult {
  const warnings: string[] = [];
  if (!Array.isArray(json)) return { rows: [], warnings: ["Unexpected answer from the holiday service."] };
  const rows: ParsedHoliday[] = [];
  for (const item of json as Record<string, unknown>[]) {
    const date = typeof item.date === "string" ? item.date.slice(0, 10) : "";
    const name = String(item.name ?? item.localName ?? "").trim();
    const types = Array.isArray(item.types) ? (item.types as string[]) : ["Public"];
    if (!/^\d{4}-\d{2}-\d{2}$/.test(date) || !name) { warnings.push("An entry without a date or name was skipped."); continue; }
    if (!types.includes("Public")) continue;
    rows.push({ name, date, provisional: looksIslamic(name) });
  }
  return { rows, warnings };
}
