/**
 * Pure helpers for the bulk-import screen: header detection, fuzzy column
 * matching, forgiving date/number parsing and row building.
 * No React / Tauri imports so it can be unit-tested on its own.
 */

export type FieldKey =
  | "full_name" | "employee_id" | "email" | "phone" | "department" | "designation" | "location" | "gender"
  | "terms_of_employment" | "joining_date" | "opening_balance"
  | "leave_start" | "leave_end" | "reporting_date" | "leave_type";

export interface FieldDef { key: FieldKey; label: string; synonyms: string[]; }

export const FIELDS: FieldDef[] = [
  { key: "full_name", label: "Full name", synonyms: ["employee name", "full name", "name", "staff name", "names of employee", "employee", "fullname"] },
  { key: "employee_id", label: "Employee ID", synonyms: ["employee id", "employee no", "employee number", "emp id", "emp no", "staff id", "staff no", "payroll no", "id number", "id", "code"] },
  { key: "email", label: "Email", synonyms: ["email", "email address", "e mail", "work email", "email id", "mail"] },
  { key: "phone", label: "Phone", synonyms: ["phone", "phone number", "mobile", "mobile number", "mobile no", "phone no", "telephone", "contact number", "simu"] },
  { key: "department", label: "Department", synonyms: ["department", "dept", "division", "unit", "section"] },
  { key: "designation", label: "Designation", synonyms: ["designation", "job title", "position", "title", "role", "post", "job position"] },
  { key: "location", label: "Location", synonyms: ["location", "city", "branch", "station", "office", "region", "duty station", "job location"] },
  { key: "gender", label: "Gender", synonyms: ["gender", "sex"] },
  { key: "terms_of_employment", label: "Terms of employment", synonyms: ["terms of employment", "terms", "employment type", "employment terms", "contract type", "employment status", "type of employment"] },
  { key: "joining_date", label: "Joining date", synonyms: ["joining date", "date of joining", "date joined", "hire date", "date hired", "employment date", "doj", "joined", "date of employment", "commencement date"] },
  { key: "opening_balance", label: "Leave balance", synonyms: ["current leave balance", "opening balance", "leave balance", "annual leave balance", "balance", "days balance", "remaining leave", "leave days remaining", "leave remaining", "balance days"] },
  { key: "leave_start", label: "Leave start", synonyms: ["leave start", "leave start date", "leave from", "start date", "start", "from", "date from", "start of leave", "leave began"] },
  { key: "leave_end", label: "Leave end", synonyms: ["leave end", "leave end date", "leave to", "end date", "end", "to", "date to", "end of leave", "leave until"] },
  { key: "reporting_date", label: "Reporting date", synonyms: ["reporting date", "return date", "date of return", "report back", "resume date", "date reported"] },
  { key: "leave_type", label: "Leave type", synonyms: ["leave type", "type of leave", "leave category"] },
];

export type Mapping = Record<FieldKey, number | null>;

export interface ImportRow {
  full_name: string; employee_id: string; email: string; department: string; designation: string; location: string;
  gender: string; terms_of_employment: string; joining_date: string; opening_balance: number;
  leave_history: { start_date: string; end_date: string; reporting_date: string; leave_type: string }[];
  phone: string;
  /** Columns with no matching field, kept as written. */
  extra: Record<string, string>;
}

export interface BuildResult { rows: ImportRow[]; skipped: string[]; warnings: string[]; }

// ---------------------------------------------------------------- headers
export function normalizeHeader(s: unknown): string {
  return String(s ?? "").toLowerCase().replace(/[^a-z0-9]+/g, " ").trim().replace(/\s+/g, " ");
}

function levenshtein(a: string, b: string): number {
  if (a === b) return 0;
  const dp = Array.from({ length: a.length + 1 }, (_, i) => [i, ...new Array<number>(b.length).fill(0)]);
  for (let j = 1; j <= b.length; j++) dp[0][j] = j;
  for (let i = 1; i <= a.length; i++) {
    for (let j = 1; j <= b.length; j++) {
      dp[i][j] = Math.min(dp[i - 1][j] + 1, dp[i][j - 1] + 1, dp[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
    }
  }
  return dp[a.length][b.length];
}

/** 0..1 similarity between a spreadsheet header and one synonym. */
export function headerScore(header: string, synonym: string): number {
  const h = normalizeHeader(header);
  const s = normalizeHeader(synonym);
  if (!h || !s) return 0;
  if (h === s) return 1;
  if (h.replace(/ /g, "") === s.replace(/ /g, "")) return 0.98;
  // whole-word containment, only for synonyms long enough to be meaningful
  if (s.length >= 4) {
    const hw = ` ${h} `;
    const sw = ` ${s} `;
    if (hw.includes(sw)) return Math.max(0.7, 0.9 - 0.04 * (h.split(" ").length - s.split(" ").length));
    if (sw.includes(hw) && h.length >= 4) return 0.75;
  }
  if (s.length >= 5 && h.length >= 5) {
    const dist = levenshtein(h, s);
    const ratio = 1 - dist / Math.max(h.length, s.length);
    if (ratio >= 0.74) return Math.max(0.7, ratio * 0.9);
  }
  return 0;
}

/** Best-first global assignment so one column can never be claimed twice. */
export function matchColumns(headers: string[]): Mapping {
  const mapping = Object.fromEntries(FIELDS.map((f) => [f.key, null])) as Mapping;
  const triples: { field: FieldKey; col: number; score: number }[] = [];
  headers.forEach((h, col) => {
    if (!normalizeHeader(h)) return;
    for (const f of FIELDS) {
      const score = Math.max(...f.synonyms.map((syn) => headerScore(h, syn)));
      if (score >= 0.7) triples.push({ field: f.key, col, score });
    }
  });
  triples.sort((a, b) => b.score - a.score);
  const usedCols = new Set<number>();
  for (const t of triples) {
    if (mapping[t.field] !== null || usedCols.has(t.col)) continue;
    mapping[t.field] = t.col;
    usedCols.add(t.col);
  }
  return mapping;
}

/** Finds the header row within the first rows (titles/blank lines above it are common). */
export function detectHeaderRow(table: unknown[][]): number {
  let best = -1;
  let bestScore = 0;
  for (let r = 0; r < Math.min(table.length, 25); r++) {
    const m = matchColumns(table[r].map((c) => String(c ?? "")));
    const score = Object.values(m).filter((v) => v !== null).length + (m.full_name !== null ? 2 : 0);
    if (score > bestScore) { bestScore = score; best = r; }
  }
  return bestScore >= 3 ? best : -1;
}

// ------------------------------------------------------------- date / num
const MONTHS: Record<string, number> = {
  jan: 1, january: 1, feb: 2, february: 2, mar: 3, march: 3, apr: 4, april: 4, may: 5, jun: 6, june: 6,
  jul: 7, july: 7, aug: 8, august: 8, sep: 9, sept: 9, september: 9, oct: 10, october: 10,
  nov: 11, november: 11, dec: 12, december: 12,
};

function iso(y: number, m: number, d: number): string | null {
  if (y < 1950 || y > 2100) return null;
  const dt = new Date(Date.UTC(y, m - 1, d));
  if (dt.getUTCFullYear() !== y || dt.getUTCMonth() !== m - 1 || dt.getUTCDate() !== d) return null;
  return `${String(y).padStart(4, "0")}-${String(m).padStart(2, "0")}-${String(d).padStart(2, "0")}`;
}

function fromSerial(n: number): string | null {
  if (!(n > 20000 && n < 80000)) return null;
  const dt = new Date(Math.round((Math.floor(n) - 25569) * 86400000));
  return iso(dt.getUTCFullYear(), dt.getUTCMonth() + 1, dt.getUTCDate());
}

/** Returns YYYY-MM-DD or null. Never invents a date. Day-first unless unambiguous otherwise. */
export function parseDate(v: unknown): string | null {
  if (v === null || v === undefined || v === "") return null;
  if (v instanceof Date) return Number.isNaN(v.getTime()) ? null : iso(v.getFullYear(), v.getMonth() + 1, v.getDate());
  if (typeof v === "number") return fromSerial(v);

  let s = String(v).trim();
  if (!s) return null;
  s = s.replace(/[T\s]\d{1,2}:\d{2}(:\d{2})?(\.\d+)?\s*(am|pm)?z?$/i, "").trim();
  if (/^\d{5}(\.\d+)?$/.test(s)) return fromSerial(Number(s));

  let m = s.match(/^(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})$/);
  if (m) return iso(+m[1], +m[2], +m[3]);

  m = s.match(/^(\d{1,2})[-/.](\d{1,2})[-/.](\d{2,4})$/);
  if (m) {
    let a = +m[1]; let b = +m[2]; let y = +m[3];
    if (y < 100) y += y < 70 ? 2000 : 1900;
    if (b > 12 && a <= 12) [a, b] = [b, a]; // clearly month-first
    return iso(y, b, a);
  }

  m = s.match(/^(\d{1,2})(?:st|nd|rd|th)?[\s.-]+([A-Za-z]{3,9})\.?,?[\s.-]+(\d{2,4})$/);
  if (m && MONTHS[m[2].toLowerCase()]) {
    let y = +m[3]; if (y < 100) y += y < 70 ? 2000 : 1900;
    return iso(y, MONTHS[m[2].toLowerCase()], +m[1]);
  }

  m = s.match(/^([A-Za-z]{3,9})\.?\s+(\d{1,2})(?:st|nd|rd|th)?,?\s+(\d{4})$/);
  if (m && MONTHS[m[1].toLowerCase()]) return iso(+m[3], MONTHS[m[1].toLowerCase()], +m[2]);

  return null;
}

/** "12", "12.5", "12,5", "1,234.5", " 7 days " -> number; "N/A", "-", "" -> null. */
export function parseNumber(v: unknown): number | null {
  if (typeof v === "number") return Number.isFinite(v) ? v : null;
  let s = String(v ?? "").trim().toLowerCase().replace(/days?|d\b/g, "").replace(/\s+/g, "");
  if (!s || /^[-–—]+$/.test(s) || s === "n/a" || s === "na") return null;
  if (/^-?\d{1,3}(,\d{3})+(\.\d+)?$/.test(s)) s = s.replace(/,/g, "");
  else if (/^-?\d+,\d+$/.test(s)) s = s.replace(",", ".");
  const n = Number(s);
  return Number.isFinite(n) ? n : null;
}

export function normalizeGender(v: unknown): string {
  const s = String(v ?? "").trim().toLowerCase();
  if (["m", "male", "mwanaume", "me"].includes(s)) return "Male";
  if (["f", "female", "mwanamke", "ke"].includes(s)) return "Female";
  return "";
}

export function normalizeTerms(v: unknown): string {
  const s = String(v ?? "").trim();
  const known = ["permanent", "contract", "probation", "internship"];
  const hit = known.find((k) => s.toLowerCase().startsWith(k));
  return hit ? hit[0].toUpperCase() + hit.slice(1) : s;
}

// ------------------------------------------------------------ row builder
/** Columns that only number or describe the file itself. */
const NOT_DATA = /^(s ?n|sno|sn|no|serial( no| number)?|reference|source|total days)$/;

const TOTAL_ROW = /^(grand\s+)?(total|sub-?total|average|summary)\b/i;

export function buildRows(table: unknown[][], headerRow: number, mapping: Mapping, sheetName = ""): BuildResult {
  const skipped: string[] = [];
  const warnings: string[] = [];
  const byKey = new Map<string, ImportRow>();
  const order: ImportRow[] = [];
  const prefix = sheetName ? `${sheetName} · ` : "";
  const cell = (r: unknown[], f: FieldKey) => (mapping[f] === null ? "" : r[mapping[f] as number]);
  const text = (r: unknown[], f: FieldKey) => String(cell(r, f) ?? "").replace(/\s+/g, " ").trim();
  let section = "";
  const headers = (table[headerRow] ?? []).map((c) => String(c ?? "").trim());
  const used = new Set(Object.values(mapping).filter((v) => v !== null));
  const extraCols = headers.map((h, i) => ({ h, i })).filter(({ h, i }) => h && !used.has(i) && !NOT_DATA.test(normalizeHeader(h)));
  const extras = (r: unknown[]) => Object.fromEntries(extraCols.map(({ h, i }) => [h, String(r[i] ?? "").trim()]).filter(([, v]) => v !== ""));

  if (mapping.full_name === null) {
    return { rows: [], skipped, warnings: [`${prefix}No name column found`] };
  }

  for (let i = headerRow + 1; i < table.length; i++) {
    const r = table[i] ?? [];
    const label = `${prefix}row ${i + 1}`;
    const name = text(r, "full_name");
    const hasOther = (Object.keys(mapping) as FieldKey[]).some((f) => f !== "full_name" && text(r, f) !== "");

    if (!name) { if (hasOther) skipped.push(`${label}: no name`); continue; }
    if (TOTAL_ROW.test(name)) { skipped.push(`${label}: "${name}" looks like a total row`); continue; }

    const id = text(r, "employee_id");
    let key = (id || name).toLowerCase();
    // one ID under two names is two people with a typo, not one person's history: keep both so it gets fixed
    const sameId = byKey.get(key);
    if (id && sameId && sameId.full_name.toLowerCase() !== name.toLowerCase()) key = `${key}|${name.toLowerCase()}`;

    if (!hasOther) {
      if (!byKey.has(key)) { section = name; skipped.push(`${label}: "${name}" treated as a section heading (used as location for the rows below)`); }
      continue;
    }

    const startRaw = cell(r, "leave_start");
    const endRaw = cell(r, "leave_end");
    let historyItem: ImportRow["leave_history"][number] | null = null;
    if (String(startRaw ?? "").trim() !== "" || String(endRaw ?? "").trim() !== "") {
      const s = parseDate(startRaw); const e = parseDate(endRaw) ?? (s && String(endRaw ?? "").trim() === "" ? s : null);
      if (s && e && e >= s) {
        historyItem = { start_date: s, end_date: e, reporting_date: parseDate(cell(r, "reporting_date")) ?? "", leave_type: text(r, "leave_type") };
      } else {
        warnings.push(`${label} (${name}): leave dates not understood, history entry ignored`);
      }
    }

    const existing = byKey.get(key);
    if (existing) {
      if (historyItem) existing.leave_history.push(historyItem);
      // fill gaps from later rows of the same person
      existing.department ||= text(r, "department");
      if (!existing.email) existing.email = text(r, "email").toLowerCase();
      existing.designation ||= text(r, "designation");
      existing.location ||= text(r, "location") || section;
      existing.phone ||= text(r, "phone");
      existing.extra = { ...extras(r), ...existing.extra };
      continue;
    }

    const email = text(r, "email").toLowerCase();
    if (email && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) warnings.push(`${label} (${name}): email "${email}" is not valid, left blank`);

    const balanceRaw = cell(r, "opening_balance");
    const balance = parseNumber(balanceRaw);
    if (String(balanceRaw ?? "").trim() !== "" && balance === null) warnings.push(`${label} (${name}): balance "${balanceRaw}" is not a number, using 0`);

    const joiningRaw = cell(r, "joining_date");
    const joining = parseDate(joiningRaw);
    if (String(joiningRaw ?? "").trim() !== "" && !joining) warnings.push(`${label} (${name}): joining date "${joiningRaw}" not understood, left blank`);

    const row: ImportRow = {
      full_name: name, employee_id: id, email: /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email) ? email : "", department: text(r, "department"), designation: text(r, "designation"),
      location: text(r, "location") || section, gender: normalizeGender(cell(r, "gender")),
      terms_of_employment: normalizeTerms(cell(r, "terms_of_employment")), joining_date: joining ?? "",
      opening_balance: balance ?? 0, leave_history: historyItem ? [historyItem] : [],
      phone: text(r, "phone"), extra: extras(r),
    };
    byKey.set(key, row);
    order.push(row);
  }
  return { rows: order, skipped, warnings };
}

// ----------------------------------------------------------- input shapes
/** Array of objects (JSON) -> table with a header row. */
export function objectsToTable(objs: Record<string, unknown>[]): unknown[][] {
  const headers: string[] = [];
  objs.forEach((o) => Object.keys(o).forEach((k) => { if (!headers.includes(k)) headers.push(k); }));
  return [headers, ...objs.map((o) => headers.map((h) => o[h] ?? ""))];
}
