import { useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import readXlsxFile from "read-excel-file/browser";
import Papa from "papaparse";
import { Upload, Download, Wand2, FileSpreadsheet, CheckCircle2, AlertCircle, AlertTriangle, RotateCcw } from "lucide-react";
import { Button } from "../components/ui/Button";
import { PageHeader } from "../components/ui/PageHeader";
import {
  FIELDS, buildRows, detectHeaderRow, matchColumns, objectsToTable,
  type FieldKey, type ImportRow, type Mapping,
} from "../lib/importParser";
import { cleanedSheet, repair } from "../lib/importRepair";

interface SheetState { name: string; table: unknown[][]; headerRow: number; mapping: Mapping; }
interface ImportSummary { imported: number; skipped: number; history_imported: number; updated: number; skipped_details: string[]; }

const REQUIRED: FieldKey[] = ["full_name"];
const STEPS = ["Upload", "Match columns", "Fix errors", "Confirm", "Summary"];
const EDITABLE = [["full_name", "Name"], ["employee_id", "Employee ID"], ["location", "Location"], ["phone", "Phone"], ["joining_date", "Joined (YYYY-MM-DD)"], ["opening_balance", "Balance"]] as const;
type Edit = Partial<Record<(typeof EDITABLE)[number][0], string>> & { removed?: boolean };

/** What would stop a row, or make it wrong, when it is saved. */
function problems(r: ImportRow, ids: Map<string, number>): string[] {
  const out: string[] = [];
  if (!r.full_name.trim()) out.push("Name is missing");
  if (r.employee_id && (ids.get(r.employee_id.toLowerCase()) ?? 0) > 1) out.push("Employee ID appears more than once");
  if (r.joining_date && !/^\d{4}-\d{2}-\d{2}$/.test(r.joining_date)) out.push("Date must be YYYY-MM-DD");
  if (!Number.isFinite(r.opening_balance)) out.push("Balance must be a number");
  return out;
}

export function Import() {
  const [sheets, setSheets] = useState<SheetState[]>([]);
  const [notes, setNotes] = useState<string[]>([]);
  const [fileName, setFileName] = useState("");
  const [isReading, setIsReading] = useState(false);
  const [isImporting, setIsImporting] = useState(false);
  const [summary, setSummary] = useState<ImportSummary | null>(null);
  const [error, setError] = useState("");
  const fileInputRef = useRef<HTMLInputElement>(null);
  const [step, setStep] = useState(0);
  const [edits, setEdits] = useState<Record<number, Edit>>({});
  const [showAll, setShowAll] = useState(false);
  const [autoFix, setAutoFix] = useState(true);
  const [savedPath, setSavedPath] = useState("");

  const reset = () => {
    setSheets([]); setNotes([]); setFileName(""); setSummary(null); setError(""); setStep(0); setEdits({}); setSavedPath("");
    if (fileInputRef.current) fileInputRef.current.value = "";
  };

  const toSheetState = (name: string, table: unknown[][]): SheetState | string => {
    const headerRow = detectHeaderRow(table);
    if (headerRow < 0) return `Sheet "${name}" skipped: could not find a header row with recognisable columns.`;
    const mapping = matchColumns(table[headerRow].map((c) => String(c ?? "")));
    if (mapping.full_name === null) return `Sheet "${name}" skipped: no employee name column found.`;
    return { name, table, headerRow, mapping };
  };

  const handleFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    e.target.value = "";
    setIsReading(true); setError(""); setSummary(null); setSheets([]); setNotes([]); setFileName(file.name); setSavedPath("");

    try {
      const ext = file.name.split(".").pop()?.toLowerCase();
      const tables: { name: string; table: unknown[][] }[] = [];

      if (ext === "json") {
        const parsed = JSON.parse(await file.text());
        if (!Array.isArray(parsed)) throw new Error("JSON must be an array of employee objects.");
        tables.push({ name: "JSON", table: objectsToTable(parsed as Record<string, unknown>[]) });
      } else if (ext === "csv" || ext === "tsv" || ext === "txt") {
        const res = Papa.parse<unknown[]>(await file.text(), { skipEmptyLines: false });
        tables.push({ name: "CSV", table: res.data });
      } else if (ext === "xlsx") {
        for (const { sheet, data } of await readXlsxFile(file)) {
          // spreadsheet dates arrive as midnight UTC: keep the calendar day, whatever this computer's time zone
          const table = data.map((row) => row.map((c: unknown) => (c instanceof Date ? c.toISOString().slice(0, 10) : c ?? "")));
          tables.push({ name: sheet, table });
        }
      } else if (ext === "xls") {
        throw new Error("Old .xls files are not supported. Open the file in Excel or LibreOffice, save it as .xlsx, and try again.");
      } else {
        throw new Error("Choose an .xlsx, .csv, .tsv or .json file.");
      }

      const good: SheetState[] = [];
      const skippedNotes: string[] = [];
      tables.forEach(({ name, table }) => {
        if (table.length === 0) return;
        const res = toSheetState(name, table);
        if (typeof res === "string") skippedNotes.push(res); else good.push(res);
      });

      if (good.length === 0) throw new Error(skippedNotes[0] ?? "No usable data found in this file.");
      setSheets(good); setNotes(skippedNotes); setEdits({}); setStep(1);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
    setIsReading(false);
  };

  const setColumn = (sheetIdx: number, field: FieldKey, value: string) => {
    setEdits({}); // row numbers change when the columns do
    setSheets((prev) => prev.map((s, i) => (i === sheetIdx ? { ...s, mapping: { ...s.mapping, [field]: value === "" ? null : Number(value) } } : s)));
  };

  const repaired = useMemo(
    () => sheets.map((s) => (autoFix ? repair(s.table, s.headerRow, s.mapping) : { table: s.table, changes: [] })),
    [sheets, autoFix],
  );
  const built = useMemo(
    () => sheets.map((s, i) => buildRows(repaired[i].table, s.headerRow, s.mapping, sheets.length > 1 ? s.name : "")),
    [sheets, repaired],
  );
  const changes = repaired.flatMap((r, i) => r.changes.map((c) => (sheets.length > 1 ? `${sheets[i].name}: ${c}` : c)));

  const saveCleaned = async (i: number) => {
    setError("");
    try {
      setSavedPath((await invoke<{ path: string }>("save_cleaned_sheet", cleanedSheet(repaired[i].table, sheets[i].headerRow))).path);
    } catch (err) { setError(String(err)); }
  };
  const allRows: ImportRow[] = useMemo(() => built.flatMap((b) => b.rows), [built]);
  const allSkipped = built.flatMap((b) => b.skipped);
  const allWarnings = built.flatMap((b) => b.warnings);

  // rows as the user has corrected them
  const fixed = allRows.map((r, i) => {
    const { removed, opening_balance, ...rest } = edits[i] ?? {};
    const row = { ...r, ...rest, ...(opening_balance === undefined ? {} : { opening_balance: opening_balance.trim() === "" ? 0 : Number(opening_balance) }) };
    return { row, removed: !!removed, index: i };
  });
  const kept = fixed.filter((f) => !f.removed);
  const ids = new Map<string, number>();
  kept.forEach(({ row }) => { if (row.employee_id) ids.set(row.employee_id.toLowerCase(), (ids.get(row.employee_id.toLowerCase()) ?? 0) + 1); });
  const bad = kept.filter(({ row }) => problems(row, ids).length > 0);
  // values the file reader could not use: worth a look, but they do not stop the import
  const notesFor = (name: string) => allWarnings.filter((w) => w.includes(`(${name})`)).map((w) => w.slice(w.indexOf("): ") + 3));
  const listed = showAll ? kept : kept.filter((k) => bad.includes(k) || notesFor(k.row.full_name).length > 0);
  const setCell = (i: number, patch: Edit) => setEdits((e) => ({ ...e, [i]: { ...e[i], ...patch } }));

  const runImport = async () => {
    setIsImporting(true); setError("");
    try {
      setSummary(await invoke<ImportSummary>("bulk_import_employees", { rows: kept.map((k) => k.row) }));
      setSheets([]); setStep(4);
    } catch (err) {
      setError(String(err));
    }
    setIsImporting(false);
  };

  const selectCls = "input h-9 text-body-sm";

  return (
    <div className="max-w-5xl space-y-3">
      <div className="flex items-start justify-between">
        <PageHeader title="Import employees" subtitle="Nothing is saved until you confirm." />
        {(sheets.length > 0 || summary) && (
          <Button variant="secondary" onClick={reset}><RotateCcw className="w-4 h-4" /> Start over</Button>
        )}
      </div>

      <ol className="flex gap-2" aria-label="Import steps">
        {STEPS.map((s, i) => (
          <li key={s} aria-current={step === i ? "step" : undefined} className={`flex-1 border-t-4 pt-1 text-body-sm ${i <= step ? "border-emerald-500 text-ink-900 font-medium" : "border-ink-200 text-ink-500"}`}>{i + 1}. {s}</li>
        ))}
      </ol>

      {error && (
        <div className="bg-danger-50 text-danger-500 border border-danger-200 p-4 rounded-lg flex items-start gap-2 text-body">
          <AlertCircle className="w-5 h-5 shrink-0 mt-0.5" /> <span>{error}</span>
        </div>
      )}

      {summary && (
        <div className="card space-y-3">
          <div className="flex items-center gap-2 text-success-500">
            <CheckCircle2 className="w-5 h-5" />
            <h2 className="text-h3 font-semibold text-ink-900 dark:text-dark-text">
              Imported {summary.imported} employee{summary.imported === 1 ? "" : "s"}
            </h2>
          </div>
          <p className="text-body text-ink-700 dark:text-dark-muted">
            {summary.updated > 0 && `${summary.updated} ${summary.updated === 1 ? "person" : "people"} already on file gained past leave. `}
            {summary.history_imported} leave record{summary.history_imported === 1 ? "" : "s"} added to histories · {summary.skipped} row{summary.skipped === 1 ? "" : "s"} skipped.
          </p>
          {summary.skipped_details.length > 0 && (
            <details className="text-body-sm text-ink-700 dark:text-dark-muted" open>
              <summary className="cursor-pointer font-medium text-ink-900 dark:text-dark-text">Skipped rows</summary>
              <ul className="list-disc pl-5 mt-2 space-y-1 max-h-48 overflow-auto">
                {summary.skipped_details.map((d, i) => <li key={i}>{d}</li>)}
              </ul>
            </details>
          )}
        </div>
      )}

      {sheets.length === 0 && !summary && (
        <div className="card border-dashed border-2 border-ink-300 dark:border-dark-border p-12 text-center flex flex-col items-center">
          <FileSpreadsheet className="w-12 h-12 text-ink-400 mb-4" />
          <h2 className="text-h2 font-bold text-ink-900 dark:text-dark-text mb-2">Upload data</h2>
          <p className="text-body text-ink-500 dark:text-dark-muted mb-6 max-w-lg">
            Headers can be in any order and don't need to be exact — "Employee Name", "Name", "Staff Name" all work.
            Title rows above the headers, totals and region headings are handled for you.
          </p>
          <input type="file" accept=".csv,.tsv,.txt,.xlsx,.json" className="hidden" ref={fileInputRef} onChange={handleFile} />
          <Button onClick={() => fileInputRef.current?.click()} isLoading={isReading}><Upload className="w-4 h-4 mr-2" /> Select file</Button>
        </div>
      )}

      {sheets.length > 0 && step === 1 && (
        <>
          <div className="grid grid-cols-3 gap-4">
            <div className="card p-4">
              <p className="text-label text-ink-500 dark:text-dark-muted">Ready to import</p>
              <p className="text-h2 font-bold text-ink-900 dark:text-dark-text tnum">{allRows.length}</p>
            </div>
            <div className="card p-4">
              <p className="text-label text-ink-500 dark:text-dark-muted">Rows skipped</p>
              <p className="text-h2 font-bold text-ink-900 dark:text-dark-text tnum">{allSkipped.length}</p>
            </div>
            <div className="card p-4">
              <p className="text-label text-ink-500 dark:text-dark-muted">Warnings</p>
              <p className="text-h2 font-bold text-warning-500 tnum">{allWarnings.length}</p>
            </div>
          </div>

          <p className="text-body-sm text-ink-500 dark:text-dark-muted">File: <span className="font-mono text-ink-900 dark:text-dark-text">{fileName}</span></p>

          <section aria-label="Auto-fix" className="card p-4 space-y-2">
            <div className="flex items-center justify-between gap-3">
              <h2 className="text-h3 font-semibold text-ink-900 flex items-center gap-2"><Wand2 className="w-4 h-4 text-emerald-500" /> Auto-fix</h2>
              <label className="flex items-center gap-2 text-body-sm text-ink-700">
                <input type="checkbox" checked={autoFix} onChange={(e) => { setAutoFix(e.target.checked); setEdits({}); }} /> Clean the file before importing
              </label>
            </div>
            {!autoFix ? <p className="text-body-sm text-ink-500">Off. The file is read exactly as it is.</p>
              : changes.length === 0 ? <p className="text-body-sm text-ink-500">The file is already clean.</p>
              : <ul className="list-disc pl-5 text-body-sm text-ink-900 space-y-1 max-h-40 overflow-auto">{changes.map((c, i) => <li key={i}>{c}</li>)}</ul>}
            {autoFix && (
              <div className="flex flex-wrap gap-2 pt-1">
                {sheets.map((s, i) => (
                  <Button key={s.name + i} variant="secondary" size="sm" onClick={() => saveCleaned(i)}>
                    <Download className="w-4 h-4 mr-2" /> Save cleaned copy{sheets.length > 1 ? ` of ${s.name}` : ""} (Excel)
                  </Button>
                ))}
              </div>
            )}
            {savedPath && <p role="status" className="text-body-sm text-success-500">Saved to <span className="font-mono break-all">{savedPath}</span></p>}
          </section>

          {sheets.map((s, si) => {
            const headers = s.table[s.headerRow].map((c) => String(c ?? "").trim());
            const preview = built[si]?.rows.slice(0, 5) ?? [];
            return (
              <div key={s.name + si} className="card p-0 overflow-hidden">
                <div className="p-4 border-b border-ink-200 dark:border-dark-border bg-ink-50/50 dark:bg-dark-bg flex justify-between items-center">
                  <h3 className="text-h3 font-semibold text-ink-900 dark:text-dark-text">{s.name}</h3>
                  <span className="text-body-sm text-ink-500 dark:text-dark-muted">header on row {s.headerRow + 1} · {built[si]?.rows.length ?? 0} employees</span>
                </div>

                <div className="p-4 grid grid-cols-1 md:grid-cols-3 gap-3">
                  {FIELDS.map((f) => {
                    const missing = REQUIRED.includes(f.key) && s.mapping[f.key] === null;
                    return (
                      <label key={f.key} className="flex flex-col gap-1">
                        <span className={`text-label font-medium ${missing ? "text-danger-500" : "text-ink-700 dark:text-dark-muted"}`}>
                          {f.label}{REQUIRED.includes(f.key) ? " *" : ""}
                        </span>
                        <select className={selectCls} value={s.mapping[f.key] ?? ""} onChange={(e) => setColumn(si, f.key, e.target.value)}>
                          <option value="">— not mapped —</option>
                          {headers.map((h, ci) => h ? <option key={ci} value={ci}>{h}</option> : null)}
                        </select>
                      </label>
                    );
                  })}
                </div>

                {preview.length > 0 && (
                  <div className="overflow-auto border-t border-ink-200 dark:border-dark-border">
                    <table className="w-full text-left border-collapse text-body-sm">
                      <thead className="bg-ink-50 dark:bg-dark-bg">
                        <tr>
                          {["Name", "ID", "Location", "Joined", "Balance", "Leaves"].map((h) => (
                            <th key={h} className="px-4 py-2 text-label font-medium text-ink-700 dark:text-dark-muted border-b border-ink-200 dark:border-dark-border">{h}</th>
                          ))}
                        </tr>
                      </thead>
                      <tbody>
                        {preview.map((r, i) => (
                          <tr key={i} className="border-b border-ink-100 dark:border-dark-border last:border-0">
                            <td className="px-4 py-2 text-ink-900 dark:text-dark-text font-medium">{r.full_name}</td>
                            <td className="px-4 py-2 font-mono text-ink-700 dark:text-dark-muted">{r.employee_id || "auto"}</td>
                            <td className="px-4 py-2 text-ink-700 dark:text-dark-muted">{r.location || "—"}</td>
                            <td className="px-4 py-2 text-ink-700 dark:text-dark-muted">{r.joining_date || "—"}</td>
                            <td className="px-4 py-2 text-ink-900 dark:text-dark-text tnum">{r.opening_balance}</td>
                            <td className="px-4 py-2 text-ink-700 dark:text-dark-muted tnum">{r.leave_history.length}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </div>
            );
          })}

          {(allWarnings.length > 0 || allSkipped.length > 0 || notes.length > 0) && (
            <div className="card space-y-3">
              {notes.length > 0 && (
                <ul className="text-body-sm text-warning-500 space-y-1">
                  {notes.map((n, i) => <li key={i} className="flex gap-2"><AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" /> {n}</li>)}
                </ul>
              )}
              {allWarnings.length > 0 && (
                <details className="text-body-sm text-ink-700 dark:text-dark-muted">
                  <summary className="cursor-pointer font-medium text-ink-900 dark:text-dark-text">{allWarnings.length} warning(s) — values replaced or ignored</summary>
                  <ul className="list-disc pl-5 mt-2 space-y-1 max-h-48 overflow-auto">{allWarnings.map((w, i) => <li key={i}>{w}</li>)}</ul>
                </details>
              )}
              {allSkipped.length > 0 && (
                <details className="text-body-sm text-ink-700 dark:text-dark-muted">
                  <summary className="cursor-pointer font-medium text-ink-900 dark:text-dark-text">{allSkipped.length} row(s) skipped</summary>
                  <ul className="list-disc pl-5 mt-2 space-y-1 max-h-48 overflow-auto">{allSkipped.map((w, i) => <li key={i}>{w}</li>)}</ul>
                </details>
              )}
            </div>
          )}

          <div className="flex justify-end">
            <Button onClick={() => setStep(2)} disabled={allRows.length === 0 || sheets.some((s) => s.mapping.full_name === null)}>Next: fix errors</Button>
          </div>
        </>
      )}

      {sheets.length > 0 && step === 2 && (
        <>
          <div className="card p-4 space-y-3">
            <div className="flex items-center justify-between gap-3">
              <p className="text-body text-ink-900" role="status">{bad.length === 0 ? (listed.length && !showAll ? "Nothing blocks the import. Check the notes below." : "No rows need fixing.") : `${bad.length} ${bad.length === 1 ? "row needs" : "rows need"} fixing.`}</p>
              <label className="flex items-center gap-2 text-body-sm text-ink-700"><input type="checkbox" checked={showAll} onChange={(e) => setShowAll(e.target.checked)} /> Show every row</label>
            </div>
            {listed.length > 0 && (
              <div className="overflow-auto max-h-80">
                <table className="w-full text-left">
                  <thead><tr>{EDITABLE.map(([, label]) => <th key={label} className="px-1 py-1 text-label text-ink-500 font-medium">{label}</th>)}<th /></tr></thead>
                  <tbody>
                    {listed.slice(0, 200).map(({ row, index }) => {
                      const found = problems(row, ids);
                      return (
                        <tr key={index} className="align-top border-b border-ink-100">
                          {EDITABLE.map(([key, label]) => (
                            <td key={key} className="px-1 py-1">
                              <input aria-label={`${label}, row ${index + 1}`} className="input h-8 text-body-sm" value={edits[index]?.[key] ?? String(row[key] ?? "")} onChange={(e) => setCell(index, { [key]: e.target.value })} />
                              {key === "full_name" && found.length > 0 && <p className="text-micro text-danger-500">{found.join(". ")}</p>}
                              {key === "full_name" && notesFor(row.full_name).map((n) => <p key={n} className="text-micro text-warning-500">{n}</p>)}
                            </td>
                          ))}
                          <td className="py-1"><Button variant="ghost" size="sm" onClick={() => setCell(index, { removed: true })}>Leave out</Button></td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
                {listed.length > 200 && <p className="text-body-sm text-ink-500 pt-2">Showing the first 200 of {listed.length} rows.</p>}
              </div>
            )}
          </div>
          <div className="flex justify-between">
            <Button variant="secondary" onClick={() => setStep(1)}>Back</Button>
            <Button onClick={() => setStep(3)} disabled={bad.length > 0 || kept.length === 0}>Next: confirm</Button>
          </div>
        </>
      )}

      {sheets.length > 0 && step === 3 && (
        <div className="card p-4 space-y-3">
          <h2 className="text-h3 font-semibold text-ink-900">Ready to import from {fileName}</h2>
          <ul className="text-body text-ink-900 list-disc pl-5">
            <li>{kept.length} {kept.length === 1 ? "person" : "people"} in the file</li>
            <li>Past leave records: {kept.reduce((n, k) => n + k.row.leave_history.length, 0)}</li>
            <li>Rows left out: {allSkipped.length + (allRows.length - kept.length)}</li>
          </ul>
          <p className="text-body-sm text-ink-500">Someone already on file is not added twice. Their past leave from this file is added to their history and their balance is left as it is. Other repeats are skipped and listed in the summary.</p>
          <div className="flex justify-between">
            <Button variant="secondary" onClick={() => setStep(2)}>Back</Button>
            <Button onClick={runImport} isLoading={isImporting}><Upload className="w-4 h-4 mr-2" /> Import {kept.length} {kept.length === 1 ? "row" : "rows"}</Button>
          </div>
        </div>
      )}
    </div>
  );
}
