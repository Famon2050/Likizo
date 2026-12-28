import { useCallback, useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Bar, BarChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";
import { ArrowDownRight, ArrowRight, ArrowUpRight, ChevronLeft, ChevronRight, FileSpreadsheet, FileText } from "lucide-react";
import { Button } from "../components/ui/Button";
import { PageHeader } from "../components/ui/PageHeader";
import { Tabs } from "../components/ui/Tabs";
import { BarList } from "../components/ui/BarList";
import { Empty, LoadError, Notice, Skeleton } from "../components/ui/States";

interface Item { label: string; value: number; }
interface Data {
  totalDays: number; leaves: number; people: number; lateReturns: number; absent: number;
  byType: Item[]; byMonth: Item[]; byDepartment: Item[]; byCity: Item[]; owed: Item[]; startDays: Item[]; topPeople: Item[];
}

const tidy = (n: number) => Math.round(n * 10) / 10;

function Panel({ title, note, children, className = "" }: { title: string; note?: string; children: ReactNode; className?: string }) {
  return (
    <section aria-label={title} className={`card p-4 ${className}`}>
      <h2 className="text-body-lg font-semibold text-ink-900">{title}</h2>
      {note && <p className="text-micro text-ink-500">{note}</p>}
      <div className="mt-3">{children}</div>
    </section>
  );
}

/** More leave is neither good nor bad, so the change is stated without a status colour. */
function Change({ now, before, year }: { now: number; before: number | undefined; year: number }) {
  if (before === undefined) return null;
  const by = tidy(now - before);
  const Icon = by > 0 ? ArrowUpRight : by < 0 ? ArrowDownRight : ArrowRight;
  return (
    <span className="flex items-center gap-1 text-micro text-ink-500">
      <Icon className="w-3 h-3" aria-hidden /> {by === 0 ? `Same as ${year}` : `${Math.abs(by)} ${by > 0 ? "more" : "fewer"} than ${year}`}
    </span>
  );
}

function Months({ now, before, year }: { now: Item[]; before: Item[] | undefined; year: number }) {
  const [table, setTable] = useState(false);
  const data = now.map((m, i) => ({ label: m.label, now: m.value, before: before?.[i]?.value ?? 0 }));
  const axis = { fill: "var(--color-ink-500)", fontSize: 12 };
  const series = [{ key: "before", name: String(year - 1), color: "var(--color-ink-300)" }, { key: "now", name: String(year), color: "var(--color-emerald-500)" }];
  return (
    <Panel title="Days of leave, month by month">
      <div className="flex justify-between items-center gap-3 mb-2">
        <ul className="flex gap-4" aria-label="Legend">
          {series.map((s) => <li key={s.key} className="flex items-center gap-2 text-body-sm text-ink-700"><span aria-hidden className="w-3 h-3 rounded-sm" style={{ background: s.color }} />{s.name}</li>)}
        </ul>
        <Button variant="ghost" size="sm" onClick={() => setTable(!table)}>{table ? "Show chart" : "Show as table"}</Button>
      </div>
      {table ? (
        <table className="w-full text-body-sm">
          <thead><tr className="text-ink-500"><th className="text-left font-medium py-1">Month</th><th className="text-right font-medium">{year - 1}</th><th className="text-right font-medium">{year}</th></tr></thead>
          <tbody>{data.map((d) => <tr key={d.label} className="border-t border-ink-100"><td className="py-1 text-ink-700">{d.label}</td><td className="text-right tnum text-ink-700">{tidy(d.before)}</td><td className="text-right tnum font-semibold text-ink-900">{tidy(d.now)}</td></tr>)}</tbody>
        </table>
      ) : (
        <div role="img" aria-label={`Days of leave by month. ${data.map((d) => `${d.label}: ${d.now} in ${year}, ${d.before} in ${year - 1}`).join("; ")}`} style={{ height: 230 }}>
          <ResponsiveContainer width="100%" height="100%">
            <BarChart data={data} margin={{ top: 8, right: 8, bottom: 0, left: -24 }} barGap={2}>
              <CartesianGrid vertical={false} stroke="var(--color-ink-200)" />
              <XAxis dataKey="label" tickLine={false} axisLine={false} tick={axis} />
              <YAxis allowDecimals={false} tickLine={false} axisLine={false} tick={axis} />
              <Tooltip cursor={{ fill: "var(--color-ink-100)" }} contentStyle={{ background: "var(--glass-solid)", border: "1px solid var(--color-ink-200)", borderRadius: 8, color: "var(--color-ink-900)" }} />
              {series.map((s) => <Bar key={s.key} dataKey={s.key} name={s.name} fill={s.color} radius={[4, 4, 0, 0]} isAnimationActive={false} />)}
            </BarChart>
          </ResponsiveContainer>
        </div>
      )}
    </Panel>
  );
}

/** Share of the year's days, one row per leave type. */
function Shares({ items, total }: { items: Item[]; total: number }) {
  if (total <= 0) return <Empty>No approved leave.</Empty>;
  return (
    <ul className="space-y-3">
      {items.filter((i) => i.value > 0).map((i) => (
        <li key={i.label}>
          <div className="flex justify-between gap-3 text-body-sm">
            <span className="text-ink-900 truncate">{i.label}</span>
            <span className="tnum text-ink-700 shrink-0">{tidy(i.value)} days, {Math.round((i.value / total) * 100)}%</span>
          </div>
          <div aria-hidden className="h-2 rounded-full bg-ink-100 overflow-hidden mt-1"><div className="h-full rounded-full bg-emerald-500" style={{ width: `${(i.value / total) * 100}%` }} /></div>
        </li>
      ))}
    </ul>
  );
}

function Weekdays({ items }: { items: Item[] }) {
  const max = Math.max(0, ...items.map((i) => i.value));
  if (max === 0) return <Empty>No approved leave.</Empty>;
  return (
    <ul className="grid grid-cols-5 gap-3 items-end">
      {items.map((i) => (
        <li key={i.label} className="flex flex-col items-center gap-1">
          <span className="text-body-sm font-semibold tnum text-ink-900">{i.value}</span>
          <span aria-hidden className="w-full max-w-12 h-32 flex items-end"><span className="block w-full rounded-t bg-emerald-500" style={{ height: `${(i.value / max) * 100}%` }} /></span>
          <span className="text-micro text-ink-500">{i.label}</span>
        </li>
      ))}
    </ul>
  );
}

/** A browser cannot put an SVG or PNG logo straight into a PDF, so it is redrawn as JPEG. */
function logo(): Promise<string | null> {
  return invoke<{ key: string; value: string }[]>("get_settings").then((settings) => {
    const src = settings.find((s) => s.key === "org_logo")?.value;
    if (!src) return null;
    return new Promise<string | null>((resolve) => {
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
  });
}

export function Analytics() {
  const [year, setYear] = useState(new Date().getFullYear());
  const [data, setData] = useState<Data | null>(null);
  const [before, setBefore] = useState<Data | undefined>();
  const [error, setError] = useState("");
  const [saved, setSaved] = useState("");
  const [busy, setBusy] = useState("");
  const [tab, setTab] = useState("overview");

  const load = useCallback(() => {
    let stale = false;
    setData(null); setBefore(undefined); setError(""); setSaved("");
    invoke<Data>("get_analytics", { year }).then((d) => { if (!stale) setData(d); }).catch((e) => { if (!stale) setError(String(e)); });
    // the comparison is extra: the page works without it
    invoke<Data>("get_analytics", { year: year - 1 }).then((d) => { if (!stale) setBefore(d); }).catch(() => {});
    return () => { stale = true; };
  }, [year]);
  useEffect(load, [load]);

  const save = async (format: "pdf" | "xlsx") => {
    setBusy(format); setSaved(""); setError("");
    try {
      setSaved((await invoke<{ path: string }>("export_analytics", { year, format, logo: format === "pdf" ? await logo() : null })).path);
    } catch (e) { setError(String(e)); }
    setBusy("");
  };

  const busiest = data && data.byMonth.reduce((a, b) => (b.value > a.value ? b : a));

  return (
    <div className="space-y-3">
      <div className="flex justify-between items-end gap-4">
        <PageHeader title="Analytics" subtitle="Approved leave, counted in the year it starts." />
        <div className="flex items-center gap-2">
          <Button variant="secondary" size="sm" aria-label="Previous year" onClick={() => setYear(year - 1)}><ChevronLeft className="w-4 h-4" /></Button>
          <span className="text-h3 font-bold tnum text-ink-900">{year}</span>
          <Button variant="secondary" size="sm" aria-label="Next year" onClick={() => setYear(year + 1)}><ChevronRight className="w-4 h-4" /></Button>
          <Button size="sm" onClick={() => save("pdf")} isLoading={busy === "pdf"} disabled={!data || !!busy}><FileText className="w-4 h-4 mr-2" /> Save PDF</Button>
          <Button size="sm" variant="secondary" onClick={() => save("xlsx")} isLoading={busy === "xlsx"} disabled={!data || !!busy}><FileSpreadsheet className="w-4 h-4 mr-2" /> Save Excel</Button>
        </div>
      </div>
      {saved && <Notice kind="ok">Saved to <span className="font-mono break-all">{saved}</span></Notice>}
      {error && <LoadError message={error} onRetry={load} />}
      {!data ? (!error && <Skeleton label="Loading analytics" blocks={["h-32", "h-64"]} />) : (
        <>
          <dl className="grid grid-cols-[1.6fr_1fr_1fr_1fr_1fr] gap-3">
            <div className="card px-5 py-4 flex flex-col justify-center">
              <dt className="text-label text-ink-500">Days taken in {year}</dt>
              <dd className="text-[3rem] leading-none font-bold tnum text-emerald-500 my-1">{tidy(data.totalDays)}</dd>
              <dd><Change now={data.totalDays} before={before?.totalDays} year={year - 1} /></dd>
            </div>
            {([["Leaves", data.leaves, before?.leaves], ["People", data.people, before?.people], ["Late returns", data.lateReturns, before?.lateReturns], ["Absent", data.absent, before?.absent]] as const).map(([k, v, was]) => (
              <div key={k} className="card px-4 py-3 flex flex-col justify-center">
                <dt className="text-label text-ink-500">{k}</dt>
                <dd className="text-h1 font-bold text-ink-900 tnum">{v}</dd>
                <dd><Change now={v} before={was} year={year - 1} /></dd>
              </div>
            ))}
          </dl>

          <Tabs value={tab} onChange={setTab} tabs={[
            { id: "overview", label: "Overview", content: (
              <div className="grid grid-cols-[1fr_20rem] gap-3 items-start">
                <Months now={data.byMonth} before={before?.byMonth} year={year} />
                <div className="space-y-3">
                  <Panel title="Where the days went"><Shares items={data.byType} total={data.totalDays} /></Panel>
                  {busiest && busiest.value > 0 && <Panel title="Busiest month"><p className="text-h2 font-bold text-ink-900">{busiest.label}</p><p className="text-body-sm text-ink-500">{tidy(busiest.value)} days of leave started in it.</p></Panel>}
                </div>
              </div>
            ) },
            { id: "patterns", label: "Patterns", content: (
              <div className="grid grid-cols-2 gap-3 items-start">
                <Panel title="Day leave starts" note="A cluster on Monday or Friday can be worth a look."><Weekdays items={data.startDays} /></Panel>
                <Panel title="Balances owed" note="Unused days owed today, whatever the year shown."><BarList items={data.owed} unit="days" empty="No days are owed." /></Panel>
              </div>
            ) },
            { id: "people", label: "People and places", content: (
              <div className="grid grid-cols-2 gap-3 items-start">
                <Panel title="By department"><BarList items={data.byDepartment} unit="days" /></Panel>
                <Panel title="By city"><BarList items={data.byCity} unit="days" /></Panel>
                <Panel title="Most days taken" className="col-span-2"><BarList items={data.topPeople} unit="days" /></Panel>
              </div>
            ) },
          ]} />
        </>
      )}
    </div>
  );
}
