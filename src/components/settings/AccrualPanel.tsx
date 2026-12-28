import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { AlertCircle, CheckCircle2, Eye, Play, Power } from "lucide-react";
import { Button } from "../ui/Button";

interface AccrualType { name: string; accrual: string; entitlement: number; carry_forward: boolean; carry_cap: number | null; carry_expiry_months: number | null; }
interface AccrualStatus { enabled: boolean; start_month: string | null; last_run: string | null; types: AccrualType[]; }
interface Summary { entries: number; employees: number; days_added: number; days_removed: number; details: string[]; }

const describe = (t: AccrualType) => {
  const rule = t.accrual === "monthly" ? `${(t.entitlement / 12).toFixed(2)} days a month` : `${t.entitlement} days each January`;
  const carry = !t.carry_forward ? "unused days expire at year end"
    : `carry ${t.carry_cap === null ? "all unused days" : `up to ${t.carry_cap} days`}${t.carry_expiry_months ? `, expiring after ${t.carry_expiry_months} month${t.carry_expiry_months === 1 ? "" : "s"}` : ""}`;
  return `${rule}; ${carry}`;
};

export function AccrualPanel({ reloadKey }: { reloadKey: number }) {
  const [status, setStatus] = useState<AccrualStatus | null>(null);
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  const [result, setResult] = useState<{ summary: Summary; dry: boolean } | null>(null);

  const load = useCallback(() => {
    invoke<AccrualStatus>("get_accrual_status").then(setStatus).catch((e) => setError(String(e)));
  }, []);
  useEffect(() => { load(); }, [load, reloadKey]);

  const guard = async (key: string, fn: () => Promise<void>) => {
    setBusy(key); setError("");
    try { await fn(); } catch (err) { setError(String(err)); }
    setBusy("");
  };

  const toggle = (enabled: boolean) => guard("toggle", async () => { setResult(null); await invoke("set_accrual_enabled", { enabled }); load(); });
  const run = (dry: boolean) => guard(dry ? "preview" : "run", async () => {
    const summary = await invoke<Summary>("run_accrual", { dryRun: dry });
    setResult({ summary, dry });
    load();
  });

  if (!status) return <p className="text-body-sm text-ink-500 dark:text-dark-muted">Loading…</p>;
  const nothingConfigured = status.types.length === 0;

  return (
    <div className="space-y-4">
      <div className="flex items-start justify-between gap-4">
        <div>
          <h2 className="text-h3 font-semibold text-ink-900 dark:text-dark-text">Automatic Accrual</h2>
          <p className="text-body-sm text-ink-500 dark:text-dark-muted mt-1">
            Adds leave days to balances on schedule, expires unused days at year end and applies carry-forward limits. Choose the rule for each leave type below.
          </p>
        </div>
        <span className={`pill ${status.enabled ? "pill-success" : "pill-neutral"}`}>{status.enabled ? "On" : "Off"}</span>
      </div>

      {error && <div className="bg-danger-50 text-danger-500 border border-danger-200 p-3 rounded-lg flex items-start gap-2 text-body-sm"><AlertCircle className="w-4 h-4 shrink-0 mt-0.5" /> <span className="break-words min-w-0">{error}</span></div>}

      {nothingConfigured ? (
        <p className="text-body-sm text-warning-500 bg-warning-50 p-3 rounded-lg">No leave type has an accrual rule yet. Edit a leave type below (for example Annual leave: monthly) to use this.</p>
      ) : (
        <ul className="space-y-1.5">
          {status.types.map((t) => (
            <li key={t.name} className="text-body-sm text-ink-700 dark:text-dark-muted"><strong className="text-ink-900 dark:text-dark-text">{t.name}</strong>: {describe(t)}</li>
          ))}
        </ul>
      )}

      {status.enabled ? (
        <p className="text-body-sm text-ink-500 dark:text-dark-muted">
          Accruing from <strong>{status.start_month}</strong>. Earlier months are never added, because current balances already include them.
          {status.last_run ? ` Last posted ${new Date(status.last_run).toLocaleString()}.` : " Nothing posted yet."} Likizo catches up automatically when it opens.
        </p>
      ) : (
        <p className="text-body-sm text-ink-500 dark:text-dark-muted">Turning it on starts accruing from <strong>next month</strong>; your current balances are left exactly as they are.</p>
      )}

      <div className="flex flex-wrap gap-3">
        {status.enabled ? (
          <>
            <Button variant="secondary" onClick={() => run(true)} isLoading={busy === "preview"} disabled={busy !== "" || nothingConfigured}><Eye className="w-4 h-4" /> Preview</Button>
            <Button onClick={() => run(false)} isLoading={busy === "run"} disabled={busy !== "" || nothingConfigured}><Play className="w-4 h-4" /> Run now</Button>
            <Button variant="ghost" onClick={() => toggle(false)} disabled={busy !== ""}><Power className="w-4 h-4" /> Turn off</Button>
          </>
        ) : (
          <Button onClick={() => toggle(true)} isLoading={busy === "toggle"} disabled={busy !== "" || nothingConfigured}><Power className="w-4 h-4" /> Turn on accrual</Button>
        )}
      </div>

      {result && (
        <div className={`p-3 rounded-lg text-body-sm space-y-2 ${result.dry ? "bg-info-50 text-info-500" : "bg-success-50 text-success-500"}`}>
          <p className="flex items-center gap-2 font-medium"><CheckCircle2 className="w-4 h-4" />
            {result.summary.entries === 0
              ? (result.dry ? "Preview: nothing is due right now." : "Nothing was due: balances are already up to date.")
              : `${result.dry ? "Preview: would post" : "Posted"} ${result.summary.entries} entr${result.summary.entries === 1 ? "y" : "ies"} for ${result.summary.employees} employee${result.summary.employees === 1 ? "" : "s"} (+${result.summary.days_added.toFixed(2)} / −${result.summary.days_removed.toFixed(2)} days).`}
          </p>
          {result.summary.details.length > 0 && (
            <ul className="list-disc pl-6 space-y-0.5 text-ink-700 dark:text-dark-muted max-h-40 overflow-auto">
              {result.summary.details.map((d, i) => <li key={i}>{d}</li>)}
              {result.summary.entries > result.summary.details.length && <li>…and {result.summary.entries - result.summary.details.length} more</li>}
            </ul>
          )}
        </div>
      )}
    </div>
  );
}
