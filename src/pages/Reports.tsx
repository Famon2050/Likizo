import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { format } from "date-fns";
import { CalendarDays, FileSpreadsheet, FileText, History, Mail, Printer, Scale, Shield, Wallet } from "lucide-react";
import { Button } from "../components/ui/Button";
import { PageHeader } from "../components/ui/PageHeader";
import { LoadError, Notice, Skeleton } from "../components/ui/States";
import { FileViewer } from "../components/share/FileViewer";
import { SendDialog } from "../components/share/SendDialog";
import type { Letter, Shown } from "../lib/share";

interface ExportResult { path: string; file_name: string; rows: number; }
interface Preview { title: string; header: string[]; rows: string[][]; total: number; }

const REPORTS = [
  { id: "liability", name: "Leave liability", desc: "Days currently owed, per person and leave type.", icon: Wallet, filters: true },
  { id: "monthly", name: "Monthly absence", desc: "Who was on approved leave in a month.", icon: CalendarDays, filters: true },
  { id: "balances", name: "Employee balances", desc: "Everyone, with one column per leave type.", icon: Scale, filters: true },
  { id: "history", name: "Leave history", desc: "Every leave on file, including imported records.", icon: History, filters: true },
  { id: "audit", name: "Audit trail", desc: "Every recorded action, newest first.", icon: Shield, filters: false },
] as const;

/** PDF files can carry a JPEG, so the logo is redrawn on white. */
function toJpeg(src: string): Promise<string | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.onerror = () => resolve(null);
    img.onload = () => {
      const canvas = document.createElement("canvas");
      canvas.width = img.width; canvas.height = img.height;
      const ctx = canvas.getContext("2d");
      if (!ctx) return resolve(null);
      ctx.fillStyle = "#fff";
      ctx.fillRect(0, 0, img.width, img.height);
      ctx.drawImage(img, 0, 0);
      resolve(canvas.toDataURL("image/jpeg", 0.9));
    };
    img.src = src;
  });
}

export function Reports() {
  const [report, setReport] = useState<(typeof REPORTS)[number]>(REPORTS[0]);
  const [month, setMonth] = useState(format(new Date(), "yyyy-MM"));
  const [location, setLocation] = useState("");
  const [department, setDepartment] = useState("");
  const [cities, setCities] = useState<string[]>([]);
  const [departments, setDepartments] = useState<string[]>([]);
  const [org, setOrg] = useState({ name: "", logo: "" });
  const [preview, setPreview] = useState<Preview | null>(null);
  const [busy, setBusy] = useState("");
  const [result, setResult] = useState<ExportResult | null>(null);
  const [error, setError] = useState("");
  const [viewing, setViewing] = useState(false);
  const [sending, setSending] = useState<"pdf" | "xlsx" | null>(null);
  const [sent, setSent] = useState("");

  useEffect(() => {
    invoke<{ name: string }[]>("get_locations").then((l) => setCities(l.map((x) => x.name))).catch(console.error);
    invoke<{ department: string | null }[]>("get_employees")
      .then((e) => setDepartments([...new Set(e.map((x) => x.department).filter((d): d is string => !!d))].sort()))
      .catch(console.error);
    invoke<{ key: string; value: string }[]>("get_settings").then((s) => {
      const get = (k: string) => s.find((x) => x.key === k)?.value ?? "";
      setOrg({ name: get("org_name"), logo: get("org_logo") });
    }).catch(console.error);
  }, []);

  const request = useCallback(() => ({
    report: report.id,
    month: report.id === "monthly" ? month : null,
    filter: report.filters ? { location, department } : null,
  }), [report, month, location, department]);

  const load = useCallback(() => {
    setPreview(null); setError(""); setResult(null); setSent("");
    if (report.id === "monthly" && !month) return;
    invoke<Preview>("preview_report", request()).then(setPreview).catch((e) => setError(String(e)));
  }, [report, month, request]);
  useEffect(load, [load]);

  const save = async (kind: "pdf" | "xlsx") => {
    setBusy(kind); setResult(null); setError("");
    try {
      const logo = kind === "pdf" && org.logo ? await toJpeg(org.logo) : null;
      setResult(await invoke<ExportResult>("export_report", { ...request(), format: kind, logo }));
    } catch (err) { setError(String(err)); }
    setBusy("");
  };

  const logoFor = async (kind: "pdf" | "xlsx") => (kind === "pdf" && org.logo ? await toJpeg(org.logo) : null);
  const mail = async (letter: Letter) => invoke<number>("email_report", { ...request(), format: sending, logo: await logoFor(sending!), letter });

  const select = (label: string, value: string, set: (v: string) => void, options: string[]) => (
    <label className="flex flex-col gap-1 text-label text-ink-700 font-medium">{label}
      <select className="input w-full" value={value} onChange={(e) => set(e.target.value)}>
        <option value="">All</option>
        {options.map((o) => <option key={o} value={o}>{o}</option>)}
      </select>
    </label>
  );

  // the same columns the saved files total: every column counted in days
  const sums = preview?.header.map((h, i) => (/days/i.test(h) ? preview.rows.reduce((n, r) => n + (Number(r[i]) || 0), 0) : null));
  const whole = preview ? preview.rows.length === preview.total : false;
  const numeric = preview?.header.map((h) => /days/i.test(h)) ?? [];

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap justify-between items-end gap-x-4 gap-y-2">
        <PageHeader title="Reports" subtitle="Choose a report, check the page, then save it to your Downloads folder." />
        <div className="flex flex-wrap justify-end gap-2 ml-auto">
          <Button variant="secondary" disabled={!preview} onClick={() => setViewing(true)}><Printer className="w-4 h-4 mr-2" /> Print</Button>
          <Button variant="secondary" disabled={!preview} onClick={() => { setSent(""); setSending("pdf"); }}><Mail className="w-4 h-4 mr-2" /> Email to managers</Button>
          <Button onClick={() => save("pdf")} isLoading={busy === "pdf"} disabled={!!busy || !preview}><FileText className="w-4 h-4 mr-2" /> Save PDF</Button>
          <Button variant="secondary" onClick={() => save("xlsx")} isLoading={busy === "xlsx"} disabled={!!busy || !preview}><FileSpreadsheet className="w-4 h-4 mr-2" /> Save Excel</Button>
        </div>
      </div>
      <div className="grid grid-cols-[17rem_1fr] gap-4 items-start">
        <div className="space-y-3">
          <nav aria-label="Reports" className="card p-2 space-y-1">
            {REPORTS.map((r) => (
              <button key={r.id} onClick={() => setReport(r)} aria-pressed={report.id === r.id}
                className={`w-full text-left rounded-lg px-3 py-2 flex gap-3 items-start border ${report.id === r.id ? "border-emerald-500 bg-emerald-50" : "border-transparent hover:bg-ink-100"}`}>
                <r.icon className="w-4 h-4 mt-1 shrink-0 text-emerald-500" />
                <span>
                  <span className="block text-body font-semibold text-ink-900">{r.name}</span>
                  <span className="block text-micro text-ink-700">{r.desc}</span>
                </span>
              </button>
            ))}
          </nav>

          {report.filters && <div className="card p-3 space-y-3">
            {report.id === "monthly" && (
              <label className="flex flex-col gap-1 text-label text-ink-700 font-medium">Month
                <input type="month" className="input w-full" value={month} max="2100-12" onChange={(e) => setMonth(e.target.value)} />
              </label>
            )}
            {report.filters && select("City", location, setLocation, cities)}
            {(report.id === "liability" || report.id === "balances" || report.id === "history") && select("Department", department, setDepartment, departments)}
          </div>}
        </div>

        <div className="space-y-3 min-w-0">
          {result && <Notice kind="ok">Saved {result.rows} {result.rows === 1 ? "row" : "rows"} to <span className="font-mono break-all">{result.path}</span></Notice>}
          {error && <LoadError message={error} onRetry={load} />}
          {sent && <Notice kind="ok">{sent}</Notice>}
          {!preview ? (!error && <Skeleton label="Preparing preview" blocks={["h-96"]} />) : (
            /* a sheet of paper: stays white in every theme, like the file it previews */
            <section aria-label="Preview" className="rounded-lg shadow-e3 overflow-hidden" style={{ background: "#ffffff", color: "#16202a" }}>
              <div className="px-6 py-4 flex items-center justify-between gap-4" style={{ background: "#12355b", color: "#ffffff" }}>
                <div className="flex items-center gap-3 min-w-0">
                  {org.logo && <img src={org.logo} alt="" className="w-10 h-10 object-contain rounded p-0.5" style={{ background: "#ffffff" }} />}
                  <p className="text-body-lg font-semibold truncate">{org.name || "Your organisation"}</p>
                </div>
                <p className="text-body-sm shrink-0">{format(new Date(), "d MMMM yyyy")}</p>
              </div>
              <div className="px-6 pt-4 pb-6">
                <h2 className="text-h2 font-bold">{preview.title}</h2>
                <dl className="flex flex-wrap gap-3 mt-3">
                  {[["Rows", preview.total] as const, ...(whole && sums ? sums.flatMap((v, i) => (v === null ? [] : [[preview.header[i], Math.round(v * 100) / 100] as const])) : [])].slice(0, 4).map(([k, v]) => (
                    <div key={k} className="rounded-md px-4 py-2" style={{ background: "#eef3f9" }}>
                      <dt className="text-micro" style={{ color: "#45566b" }}>{k}</dt>
                      <dd className="text-h3 font-bold tnum">{v}</dd>
                    </div>
                  ))}
                </dl>
                {preview.rows.length === 0 ? <p className="py-10 text-center text-body" style={{ color: "#45566b" }}>There is nothing to report for this selection.</p> : (
                  <div className="overflow-auto max-h-96 mt-4" tabIndex={0} role="region" aria-label="Report rows">
                    <table className="w-full text-left">
                      <thead><tr>{preview.header.map((h, i) => <th key={h} className={`px-3 py-2 text-label font-semibold whitespace-nowrap sticky top-0 ${numeric[i] ? "text-right" : ""}`} style={{ background: "#dbe6f3" }}>{h}</th>)}</tr></thead>
                      <tbody>{preview.rows.map((r, i) => (
                        <tr key={i} style={{ background: i % 2 ? "#f5f7fa" : "#ffffff" }}>{r.map((c, j) => <td key={j} className={`px-3 py-1.5 text-body-sm whitespace-nowrap ${numeric[j] ? "text-right tnum" : ""}`}>{c}</td>)}</tr>
                      ))}</tbody>
                    </table>
                  </div>
                )}
                {!whole && <p className="text-body-sm mt-2" style={{ color: "#45566b" }}>Showing the first {preview.rows.length} of {preview.total} rows. The saved file has them all.</p>}
              </div>
            </section>
          )}
        </div>
      </div>

      {viewing && preview && <FileViewer title={preview.title} onClose={() => setViewing(false)} load={async () => invoke<Shown>("report_document", { ...request(), logo: await logoFor("pdf") })} />}
      {sending && preview && (
        <SendDialog title="Email this report" to={[]} subject={`${preview.title}${org.name ? `, ${org.name}` : ""}`}
          message={`Dear colleague,\n\nAttached is the ${preview.title.toLowerCase()} report as of ${format(new Date(), "d MMMM yyyy")}.\n\nKind regards,\nHR`}
          attachment={`${preview.title} (${sending === "pdf" ? "PDF" : "Excel"}, ${preview.total} rows)`}
          send={mail} onClose={() => setSending(null)} onSent={(note) => { setSending(null); setSent(note); }} />
      )}
    </div>
  );
}
