import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Paperclip, Send, X } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { Modal } from "../ui/Modal";
import { LoadError } from "../ui/States";
import type { Letter } from "../../lib/share";

interface Contact { name: string; email: string; detail: string; }

/** Who to send a file to, and the words that go with it. */
export function SendDialog({ title, attachment, to, subject, message, send, onClose, onSent }: {
  title: string; attachment: string; to: string[]; subject: string; message: string;
  send: (letter: Letter) => Promise<number>; onClose: () => void; onSent: (note: string) => void;
}) {
  const [list, setList] = useState(to);
  const [typed, setTyped] = useState("");
  const [head, setHead] = useState(subject);
  const [body, setBody] = useState(message);
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => { invoke<Contact[]>("get_report_contacts").then(setContacts).catch((e) => setError(String(e))); }, []);

  const add = (value: string) => {
    const found = value.split(/[,;\s]+/).map((a) => a.trim()).filter(Boolean);
    setList((old) => [...old, ...found.filter((a) => !old.includes(a))]);
    setTyped("");
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    const all = [...list, ...(typed.trim() ? [typed.trim()] : [])];
    setBusy(true); setError("");
    try {
      const n = await send({ to: all, subject: head, message: body });
      onSent(`Sent to ${n} ${n === 1 ? "person" : "people"}.`);
    } catch (err) { setError(String(err)); setBusy(false); }
  };

  return (
    <Modal label={title} onClose={onClose}>
      <form onSubmit={submit} className="card bg-white w-full max-w-xl p-6 space-y-4">
        <div className="flex items-start justify-between gap-3">
          <h2 className="text-h2 font-bold text-ink-900">{title}</h2>
          <button type="button" onClick={onClose} aria-label="Close" className="text-ink-500 hover:text-ink-900"><X className="w-5 h-5" /></button>
        </div>
        {error && <LoadError message={error} />}

        <div className="space-y-2">
          <label htmlFor="send-to" className="text-label font-medium text-ink-700">To</label>
          {list.length > 0 && (
            <ul className="flex flex-wrap gap-2" aria-label="Recipients">
              {list.map((a) => (
                <li key={a} className="flex items-center gap-1 rounded-full bg-emerald-50 px-3 py-1 text-body-sm text-ink-900">
                  {a}<button type="button" aria-label={`Remove ${a}`} onClick={() => setList(list.filter((x) => x !== a))}><X className="w-3 h-3" /></button>
                </li>
              ))}
            </ul>
          )}
          <input id="send-to" className="input" list="send-contacts" placeholder="Type a name or address, then press Enter" value={typed}
            onChange={(e) => { const v = e.target.value; if (contacts.some((c) => c.email === v)) add(v); else setTyped(v); }}
            onKeyDown={(e) => { if (e.key === "Enter" && typed.trim()) { e.preventDefault(); add(typed); } }} />
          <datalist id="send-contacts">{contacts.map((c) => <option key={c.email} value={c.email}>{[c.name, c.detail].filter(Boolean).join(", ")}</option>)}</datalist>
          <p className="text-micro text-ink-500">Each person gets their own copy and does not see the others.</p>
        </div>

        <Input label="Subject" value={head} onChange={(e) => setHead(e.target.value)} required />
        <label className="flex flex-col gap-1.5 text-label font-medium text-ink-700">Message
          <textarea className="input !h-32 py-2" value={body} onChange={(e) => setBody(e.target.value)} />
        </label>
        <p className="flex items-center gap-2 rounded-lg bg-ink-50 p-3 text-body-sm text-ink-900"><Paperclip className="w-4 h-4 shrink-0" aria-hidden /> <span className="break-all">{attachment}</span></p>

        <div className="flex justify-end gap-3 border-t border-ink-200 pt-4">
          <Button type="button" variant="ghost" onClick={onClose}>Cancel</Button>
          <Button type="submit" isLoading={busy} disabled={list.length === 0 && !typed.trim()}><Send className="w-4 h-4" /> Send</Button>
        </div>
      </form>
    </Modal>
  );
}
