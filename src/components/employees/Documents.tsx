import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Download, Eye, FileText, Image as ImageIcon, Trash2, Upload } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { Empty, LoadError, Notice } from "../ui/States";
import { formatDay } from "../../lib/dates";
import { FileViewer } from "../share/FileViewer";
import type { Shown } from "../../lib/share";

export const DOCUMENT_KINDS = ["Doctor's note", "Receipt", "Application letter", "Other"];
export const ACCEPT = ".pdf,.png,.jpg,.jpeg,.webp,.heic,.doc,.docx,.xls,.xlsx,.txt";
const MAX = 10 * 1024 * 1024;

interface Doc { id: string; name: string; kind: string; note: string; source: string; size: number; created_at: string; reference: string | null; }
interface LeaveRecord { id: string; reference: string; leave_type: string; start_date: string; }

const size = (n: number) => (n < 1024 * 1024 ? `${Math.max(1, Math.round(n / 1024))} KB` : `${(n / 1024 / 1024).toFixed(1)} MB`);

const base64 = (file: File) => new Promise<string>((done, fail) => {
  const reader = new FileReader();
  reader.onload = () => done(String(reader.result).split(",")[1] ?? "");
  reader.onerror = () => fail(new Error("The file could not be read."));
  reader.readAsDataURL(file);
});

export function Documents({ employeeId, records, onChanged }: { employeeId: string; records: LeaveRecord[]; onChanged?: () => void }) {
  const [docs, setDocs] = useState<Doc[] | null>(null);
  const [kind, setKind] = useState(DOCUMENT_KINDS[0]);
  const [leave, setLeave] = useState("");
  const [note, setNote] = useState("");
  const [over, setOver] = useState(false);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState("");
  const [error, setError] = useState("");
  const [viewing, setViewing] = useState<Doc | null>(null);
  const input = useRef<HTMLInputElement>(null);

  const load = useCallback(() => {
    invoke<Doc[]>("get_documents", { employeeId }).then(setDocs).catch((e) => { setDocs([]); setError(String(e)); });
  }, [employeeId]);
  useEffect(load, [load]);

  const act = async (work: () => Promise<string>) => {
    setError(""); setDone("");
    try { setDone(await work()); load(); onChanged?.(); } catch (e) { setError(e instanceof Error ? e.message : String(e)); load(); }
  };

  const upload = async (files: FileList | null) => {
    if (!files?.length) return;
    const chosen = Array.from(files);
    setBusy(true);
    await act(async () => {
      for (const file of chosen) {
        if (file.size > MAX) throw new Error(`${file.name} is over 10 MB.`);
        await invoke("add_document", { employeeId, applicationId: leave || null, name: file.name, kind, note, data: await base64(file) });
      }
      setNote("");
      return chosen.length === 1 ? `${chosen[0].name} added.` : `${chosen.length} files added.`;
    });
    setBusy(false);
  };

  const remove = (d: Doc) => {
    if (!window.confirm(`Delete ${d.name} from this record? This cannot be undone.`)) return;
    act(async () => { await invoke("delete_document", { id: d.id }); return "Deleted."; });
  };

  return (
    <div className="grid grid-cols-[1fr_20rem] gap-4 items-start">
      <section className="card p-0" aria-label="Documents on file">
        {docs && docs.length === 0 ? <Empty>No documents yet. Add a doctor's note or receipt here, or save one from a leave email.</Empty> : (
          <ul className="divide-y divide-ink-200">
            {docs?.map((d) => (
              <li key={d.id} className="flex items-center gap-3 px-4 py-3">
                <span className="rounded-lg bg-emerald-50 text-emerald-500 p-2.5">
                  {/\.(png|jpe?g|webp|heic)$/i.test(d.name) ? <ImageIcon className="w-5 h-5" aria-hidden /> : <FileText className="w-5 h-5" aria-hidden />}
                </span>
                <div className="min-w-0 flex-1">
                  <p className="text-body font-medium text-ink-900 truncate" title={d.name}>{d.name}</p>
                  <p className="text-body-sm text-ink-500">
                    {d.kind}, {formatDay(d.created_at)}, {size(d.size)}{d.reference ? `, for ${d.reference}` : ""}{d.source === "Email" ? ", from email" : ""}
                  </p>
                  {d.note && <p className="text-body-sm text-ink-700">{d.note}</p>}
                </div>
                <Button size="sm" aria-label={`View ${d.name}`} onClick={() => setViewing(d)}><Eye className="w-4 h-4" /> View</Button>
                <Button variant="secondary" size="sm" aria-label={`Save a copy of ${d.name}`} onClick={() => act(async () => `Saved to ${await invoke<string>("save_document_copy", { id: d.id })}`)}><Download className="w-4 h-4" /> Save copy</Button>
                <Button variant="ghost" size="sm" aria-label={`Delete ${d.name}`} onClick={() => remove(d)}><Trash2 className="w-4 h-4" /></Button>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section className="card p-4 space-y-3" aria-label="Add a document">
        <h2 className="text-h3 font-bold text-ink-900">Add a document</h2>
        <label className="flex flex-col gap-1.5 text-label font-medium text-ink-700">Kind
          <select className="input" value={kind} onChange={(e) => setKind(e.target.value)}>{DOCUMENT_KINDS.map((k) => <option key={k}>{k}</option>)}</select>
        </label>
        <label className="flex flex-col gap-1.5 text-label font-medium text-ink-700">For which leave
          <select className="input" value={leave} onChange={(e) => setLeave(e.target.value)}>
            <option value="">Not tied to one</option>
            {records.map((r) => <option key={r.id} value={r.id}>{r.leave_type}, {formatDay(r.start_date)}</option>)}
          </select>
        </label>
        <Input label="Note (optional)" value={note} onChange={(e) => setNote(e.target.value)} />
        <div
          onDragOver={(e) => { e.preventDefault(); setOver(true); }}
          onDragLeave={() => setOver(false)}
          onDrop={(e) => { e.preventDefault(); setOver(false); upload(e.dataTransfer.files); }}
          className={`rounded-xl border-2 border-dashed p-4 text-center space-y-2 ${over ? "border-emerald-500 bg-emerald-50" : "border-ink-200"}`}
        >
          <p className="text-body-sm text-ink-500">Drop files here, or</p>
          <Button onClick={() => input.current?.click()} isLoading={busy}><Upload className="w-4 h-4" /> Choose files</Button>
          <input ref={input} type="file" multiple accept={ACCEPT} className="hidden" onChange={(e) => { const files = e.target.files; upload(files).finally(() => { e.target.value = ""; }); }} />
          <p className="text-micro text-ink-500">PDF, picture, Word, Excel or text, up to 10 MB each.</p>
        </div>
        {error && <LoadError message={error} />}
        {done && <Notice kind="ok">{done}</Notice>}
      </section>

      {viewing && <FileViewer title={viewing.name} load={() => invoke<Shown>("document_content", { id: viewing.id })} onClose={() => setViewing(null)} />}
    </div>
  );
}
