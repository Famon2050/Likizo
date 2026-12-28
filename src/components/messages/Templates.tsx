import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Plus, Upload } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { Modal } from "../ui/Modal";
import { Empty, LoadError, Notice, Skeleton } from "../ui/States";
import { plural, type Suite } from "../../lib/messaging";

interface Template { id: string; name: string; subject: string; body_text: string }
const SMS = "SMS: ";
const PLACEHOLDERS = [
  "employee_name", "approver_name", "reference", "leave_type", "start_date", "end_date", "reporting_date", "days",
  "decision_reason", "info_needed", "days_pending", "adjustment_days", "adjustment_reason", "expiring_days",
  "expiry_date", "report_period", "granted_count", "rejected_count", "import_summary", "company", "system_name",
];
const SMS_PLACEHOLDERS = ["employee_name", "reference", "start_date", "end_date", "reporting_date", "company"];

interface Incoming { name: string; subject: string; body: string; replaces: boolean; problem: string | null }

export function Templates({ suite }: { suite: Suite }) {
  const sms = suite === "sms";
  const file = useRef<HTMLInputElement>(null);
  const [incoming, setIncoming] = useState<Incoming[] | null>(null);
  const [fresh, setFresh] = useState<Incoming | null>(null);
  const [done, setDone] = useState("");

  const [list, setList] = useState<Template[] | null>(null);
  const [error, setError] = useState("");
  const [editing, setEditing] = useState<Template | null>(null);
  const [preview, setPreview] = useState<{ subject: string; html: string } | null>(null);
  const [saveError, setSaveError] = useState("");
  const [busy, setBusy] = useState(false);
  const body = useRef<HTMLTextAreaElement>(null);
  const isSms = editing?.name.startsWith(SMS) ?? false;

  const load = useCallback(() => {
    invoke<Template[]>("get_email_templates").then(setList).catch((e) => { setError(String(e)); setList([]); });
  }, []);
  useEffect(load, [load]);

  // the preview follows the typing
  useEffect(() => {
    if (!editing) return;
    let stale = false;
    invoke<{ subject: string; html: string }>("preview_template", { tpl: editing }).then((p) => { if (!stale) setPreview(p); }).catch((e) => setSaveError(String(e)));
    return () => { stale = true; };
  }, [editing]);

  const seed = async () => {
    setBusy(true);
    try { await invoke("seed_email_templates"); load(); } catch (e) { setError(String(e)); }
    setBusy(false);
  };
  const save = async () => {
    setSaveError("");
    try { await invoke("update_email_template", { tpl: editing }); setEditing(null); load(); } catch (e) { setSaveError(String(e)); }
  };
  const choose = async (f: File) => {
    setError(""); setDone(""); setSaveError("");
    try {
      if (f.size > 200_000) throw "The file is too large to be a template file.";
      setIncoming(await invoke<Incoming[]>("read_template_file", { text: await f.text(), fileName: f.name, sms }));
    } catch (e) { setError(String(e)); }
  };
  const store = async (items: Incoming[], close: () => void) => {
    setSaveError(""); setBusy(true);
    try {
      const n = await invoke<number>("save_templates", { templates: items, sms });
      close(); setDone(`${plural(n, "template")} saved.`); load();
    } catch (e) { setSaveError(String(e)); }
    setBusy(false);
  };
  const remove = async () => {
    if (!editing) return;
    setSaveError("");
    try { await invoke("delete_template", { id: editing.id }); setEditing(null); setDone("Template removed."); load(); } catch (e) { setSaveError(String(e)); }
  };
  const insert = (name: string) => {
    if (!editing) return;
    const token = `{{${name}}}`;
    const start = body.current?.selectionStart ?? editing.body_text.length;
    const end = body.current?.selectionEnd ?? start;
    setEditing({ ...editing, body_text: editing.body_text.slice(0, start) + token + editing.body_text.slice(end) });
    requestAnimationFrame(() => { body.current?.focus(); body.current?.setSelectionRange(start + token.length, start + token.length); });
  };

  if (!list) return <Skeleton label="Loading templates" />;
  const mine = list.filter((t) => t.name.startsWith(SMS) === sms);
  const good = incoming?.filter((t) => !t.problem) ?? [];

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-body-sm text-ink-500">Import a .txt or .json file, or write one here. You see what will happen before anything is saved.</p>
        <div className="flex gap-2">
          <Button variant="secondary" onClick={() => file.current?.click()}><Upload className="w-4 h-4" /> Import file</Button>
          <Button onClick={() => { setSaveError(""); setDone(""); setFresh({ name: "", subject: "", body: "", replaces: false, problem: null }); }}><Plus className="w-4 h-4" /> New template</Button>
          <input ref={file} type="file" accept=".txt,.json,text/plain,application/json" className="hidden" aria-label="Template file"
            onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) choose(f); }} />
        </div>
      </div>
      {error && <LoadError message={error} />}
      {done && <Notice kind="ok">{done}</Notice>}
      {mine.length === 0 ? (
        <div className="card"><Empty>{sms ? "No SMS templates yet." : "Leave emails use built-in wording until you load the standard templates."}</Empty><div className="flex justify-center pb-4"><Button onClick={seed} isLoading={busy}>Load standard templates</Button></div></div>
      ) : (
        <ul className="grid grid-cols-3 gap-3">
          {mine.map((t) => (
            <li key={t.id}>
              <button onClick={() => { setSaveError(""); setDone(""); setPreview(null); setEditing(t); }} className="card w-full h-full text-left p-4 hover:border-emerald-500">
                <span className="block text-body font-semibold text-ink-900">{t.name.replace(SMS, "")}</span>
                <span className="mt-1 block text-body-sm text-ink-500 line-clamp-2">{sms ? t.body_text : t.subject}</span>
              </button>
            </li>
          ))}
        </ul>
      )}

      {incoming && (
        <Modal label="Import templates" onClose={() => setIncoming(null)}>
          <div className="bg-white rounded-2xl shadow-e3 w-full max-w-2xl p-6 space-y-4">
            <h2 className="text-h2 font-bold text-ink-900">Import {plural(good.length, "template")}?</h2>
            {saveError && <LoadError message={saveError} />}
            <ul className="max-h-80 overflow-y-auto space-y-2">
              {incoming.map((t, i) => (
                <li key={i} className="border border-ink-200 rounded-lg p-3">
                  <p className="text-body font-medium text-ink-900">{t.name || "(no name)"}{t.subject && !sms ? `: ${t.subject}` : ""}</p>
                  <p className="text-body-sm text-ink-500 line-clamp-2 whitespace-pre-wrap">{t.body}</p>
                  {t.problem ? <p className="text-body-sm text-danger-500">Left out. {t.problem}</p> : t.replaces && <p className="text-body-sm text-warning-500">Replaces the template with this name.</p>}
                </li>
              ))}
            </ul>
            <div className="flex justify-end gap-3">
              <Button variant="ghost" onClick={() => setIncoming(null)}>Cancel</Button>
              <Button onClick={() => store(good, () => setIncoming(null))} isLoading={busy} disabled={good.length === 0}>Import</Button>
            </div>
          </div>
        </Modal>
      )}

      {fresh && (
        <Modal label="New template" onClose={() => setFresh(null)}>
          <form className="bg-white rounded-2xl shadow-e3 w-full max-w-xl p-6 space-y-4" onSubmit={(e) => { e.preventDefault(); if (mine.some((t) => t.name.replace(SMS, "").toLowerCase() === fresh.name.trim().toLowerCase())) { setSaveError("There is already a template with this name."); return; } store([fresh], () => setFresh(null)); }}>
            <h2 className="text-h2 font-bold text-ink-900">New {sms ? "SMS" : "email"} template</h2>
            {saveError && <LoadError message={saveError} />}
            <Input label="Name" value={fresh.name} onChange={(e) => setFresh({ ...fresh, name: e.target.value })} required />
            {!sms && <Input label="Subject" value={fresh.subject} onChange={(e) => setFresh({ ...fresh, subject: e.target.value })} required />}
            <div className="flex flex-col gap-1.5">
              <label htmlFor="fresh-body" className="text-label font-medium text-ink-700">{sms ? "SMS text" : "Message"}</label>
              <textarea id="fresh-body" className="input h-40 py-2" value={fresh.body} onChange={(e) => setFresh({ ...fresh, body: e.target.value })} required />
              <p className="text-body-sm text-ink-500">Type {"{{employee_name}}"} to put each person’s name in.</p>
            </div>
            <div className="flex justify-end gap-3">
              <Button type="button" variant="ghost" onClick={() => setFresh(null)}>Cancel</Button>
              <Button type="submit" isLoading={busy}>Save template</Button>
            </div>
          </form>
        </Modal>
      )}

      {editing && (
        <Modal label="Edit template" onClose={() => setEditing(null)}>
          <div className="bg-white rounded-2xl shadow-e3 w-full max-w-4xl p-6 space-y-4">
            <h2 className="text-h2 font-bold text-ink-900">{editing.name}</h2>
            {saveError && <LoadError message={saveError} />}
            <div className="grid grid-cols-2 gap-5">
              <div className="space-y-3">
                {!isSms && <Input label="Subject" value={editing.subject} onChange={(e) => setEditing({ ...editing, subject: e.target.value })} />}
                <div className="flex flex-col gap-1.5">
                  <label htmlFor="template-body" className="text-label font-medium text-ink-700">{isSms ? "SMS text" : "Message (plain text or HTML)"}</label>
                  <textarea id="template-body" ref={body} className="input h-48 py-2" value={editing.body_text} onChange={(e) => setEditing({ ...editing, body_text: e.target.value })} />
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {(isSms ? SMS_PLACEHOLDERS : PLACEHOLDERS).map((p) => (
                    <button key={p} type="button" onClick={() => insert(p)} className="px-2 py-1 rounded-md bg-ink-100 text-micro font-mono text-ink-700 hover:bg-emerald-50">{`{{${p}}}`}</button>
                  ))}
                </div>
              </div>
              <div className="space-y-2">
                <p className="text-label font-medium text-ink-700">Preview with made-up details</p>
                {preview && !isSms && <p className="text-body font-medium text-ink-900">{preview.subject}</p>}
                {preview && <iframe title="Template preview" sandbox="" srcDoc={preview.html} className={`w-full bg-white rounded-lg border border-ink-200 ${isSms ? "h-40" : "h-72"}`} />}
              </div>
            </div>
            <div className="flex justify-end gap-3">
              <Button variant="danger" className="mr-auto" onClick={remove}>Remove</Button>
              <Button variant="ghost" onClick={() => setEditing(null)}>Cancel</Button>
              <Button onClick={save}>Save template</Button>
            </div>
          </div>
        </Modal>
      )}
    </div>
  );
}
