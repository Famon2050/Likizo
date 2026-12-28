import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Link } from "react-router-dom";
import { Mail, MessageSquare, PenLine } from "lucide-react";
import { PageHeader } from "../components/ui/PageHeader";
import { LoadError, Skeleton } from "../components/ui/States";
import { type MessageSetup, type Suite, plural, shortDate, statusLabel } from "../lib/messaging";
import { StatusPill } from "../components/ui/StatusPill";

interface Channel {
  sent30: number; sentTotal: number; waiting: number; attention: number; templates: number; days: number[];
  recent: { to: string; text: string; status: string; at: string }[];
}

/** Sent per day for a fortnight. */
function Fortnight({ days }: { days: number[] }) {
  const top = Math.max(1, ...days);
  const total = days.reduce((a, b) => a + b, 0);
  return (
    <figure>
      <div className="flex items-end gap-1 h-14" role="img" aria-label={`${total} sent in the last 14 days, at most ${Math.max(...days)} in a day`}>
        {days.map((n, i) => <div key={i} className={`flex-1 rounded-t ${n ? "bg-brand-primary" : "bg-ink-200"}`} style={{ height: n ? `${Math.max(10, (n / top) * 100)}%` : "3px" }} />)}
      </div>
      <figcaption className="flex justify-between text-micro text-ink-500 pt-1"><span>14 days ago</span><span>Today</span></figcaption>
    </figure>
  );
}

function SuiteCard({ suite, data, ready }: { suite: Suite; data: Channel; ready: boolean }) {
  const email = suite === "email";
  const Icon = email ? Mail : MessageSquare;
  const name = email ? "Email" : "SMS";
  return (
    <section className="card p-0 overflow-hidden flex flex-col" aria-labelledby={`${suite}-suite`}>
      <div className="p-5 space-y-4">
        <div className="flex items-center justify-between gap-3">
          <h2 id={`${suite}-suite`} className="flex items-center gap-3 text-h2 font-bold text-ink-900">
            <span className="w-11 h-11 rounded-xl bg-brand-primary text-white flex items-center justify-center"><Icon className="w-5 h-5" /></span> {name}
          </h2>
          {!ready && <Link to={`/messages/${suite}?tab=settings`} className="text-body-sm font-medium underline text-warning-500">Finish setting up</Link>}
        </div>
        <div className="flex gap-2">
          <Link className="btn btn-primary flex-1" to={`/messages/${suite}`}>Open {name}</Link>
          <Link className="btn btn-secondary" to={`/messages/${suite}?tab=new`}><PenLine className="w-4 h-4" /> New {email ? "email" : "text"}</Link>
        </div>
        <p className="text-ink-900"><span className="text-display font-bold tnum">{data.sent30.toLocaleString()}</span> <span className="text-body text-ink-500">sent in 30 days, {data.sentTotal.toLocaleString()} in all</span></p>
        <Fortnight days={data.days} />
        <p className="flex flex-wrap gap-2">
          <StatusPill status={data.waiting ? "warning" : "neutral"}>{data.waiting} waiting</StatusPill>
          <StatusPill status={data.attention ? "danger" : "neutral"}>{data.attention} {data.attention === 1 ? "needs" : "need"} attention</StatusPill>
          <StatusPill status="neutral">{plural(data.templates, "template")}</StatusPill>
        </p>
      </div>

      <div className="border-t border-ink-200 p-5 flex-1">
        <h3 className="text-body font-semibold text-ink-900 mb-2">Latest</h3>
        {data.recent.length === 0 && <p className="text-body-sm text-ink-500">Nothing sent yet.</p>}
        <ul className={email ? "divide-y divide-ink-200" : "space-y-2"}>
          {data.recent.map((r, i) => {
            const [label, tone] = statusLabel(r.status);
            return email ? (
              <li key={i} className="py-2 flex items-center gap-3">
                <span className="min-w-0 flex-1"><span className="block truncate text-body text-ink-900">{r.text || "(no subject)"}</span><span className="block truncate text-body-sm text-ink-500">{r.to} · {shortDate(r.at)}</span></span>
                <StatusPill status={tone}>{label}</StatusPill>
              </li>
            ) : (
              // texts look like texts
              <li key={i} className="flex flex-col items-end">
                <p className="max-w-[90%] rounded-2xl rounded-br-sm bg-emerald-50 px-3 py-2 text-body-sm text-ink-900 line-clamp-2">{r.text}</p>
                <p className="text-micro text-ink-500 mt-0.5">{r.to} · {shortDate(r.at)} · {label}</p>
              </li>
            );
          })}
        </ul>
      </div>

    </section>
  );
}

export function Messages() {
  const [data, setData] = useState<{ email: Channel; sms: Channel; setup: MessageSetup } | null>(null);
  const [error, setError] = useState("");
  const load = useCallback(() => {
    setError("");
    Promise.all([invoke<{ email: Channel; sms: Channel }>("get_message_overview"), invoke<MessageSetup>("get_message_setup")])
      .then(([o, setup]) => setData({ ...o, setup })).catch((e) => setError(String(e)));
  }, []);
  useEffect(load, [load]);

  return (
    <div className="space-y-4">
      <PageHeader title="Messages" subtitle="Two suites, one for email and one for text messages." />
      {error && <LoadError message={error} onRetry={load} />}
      {!data && !error && <Skeleton label="Loading messages" />}
      {data && (
        <div className="grid grid-cols-2 gap-4 items-stretch">
          <SuiteCard suite="email" data={data.email} ready={data.setup.emailReady} />
          <SuiteCard suite="sms" data={data.sms} ready={data.setup.sms[data.setup.sms.provider].hasToken && data.setup.sms[data.setup.sms.provider].sender !== ""} />
        </div>
      )}
    </div>
  );
}
