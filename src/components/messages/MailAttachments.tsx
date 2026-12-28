import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Eye, Paperclip, Save } from "lucide-react";
import { Button } from "../ui/Button";
import { LoadError, Notice } from "../ui/States";
import { DOCUMENT_KINDS } from "../employees/Documents";
import { FileViewer } from "../share/FileViewer";
import type { Shown } from "../../lib/share";

interface Person { id: string; employee_id: string; full_name: string; }
interface Props { mail: { uid: number; messageKey: string; employeeId: string | null; attachments: string[] } }

/** The files on a message, each of which can be kept on an employee's record. */
export function MailAttachments({ mail }: Props) {
  const [people, setPeople] = useState<Person[]>([]);
  const [who, setWho] = useState(mail.employeeId ?? "");
  const [kind, setKind] = useState(DOCUMENT_KINDS[0]);
  const [busy, setBusy] = useState(-1);
  const [viewing, setViewing] = useState(-1);
  const [done, setDone] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    invoke<Person[]>("get_employees").then(setPeople).catch((e) => setError(String(e)));
  }, []);

  const save = async (index: number) => {
    setBusy(index); setError(""); setDone("");
    try {
      const name = await invoke<string>("save_mail_attachment", { uid: mail.uid, index, messageKey: mail.messageKey, employeeId: who, applicationId: null, kind });
      setDone(`${name} is now on ${people.find((p) => p.id === who)?.full_name ?? "their"}’s record, under Documents.`);
    } catch (e) { setError(String(e)); }
    setBusy(-1);
  };

  return (
    <div className="rounded-lg border border-ink-200 p-3 space-y-2" aria-label="Attachments">
      <div className="flex flex-wrap gap-2">
        <select className="input !w-auto" aria-label="Save to whose record" value={who} onChange={(e) => setWho(e.target.value)}>
          <option value="" disabled>Whose record?</option>
          {people.map((p) => <option key={p.id} value={p.id}>{p.full_name}</option>)}
        </select>
        <select className="input !w-auto" aria-label="Kind of document" value={kind} onChange={(e) => setKind(e.target.value)}>{DOCUMENT_KINDS.map((k) => <option key={k}>{k}</option>)}</select>
      </div>
      <ul className="space-y-1">
        {mail.attachments.map((name, i) => (
          <li key={i} className="flex items-center gap-2 text-body-sm text-ink-900">
            <Paperclip className="w-4 h-4 shrink-0" aria-hidden /> <span className="flex-1 min-w-0 truncate">{name}</span>
            <Button size="sm" onClick={() => setViewing(i)} aria-label={`View: ${name}`}><Eye className="w-3 h-3" /> View</Button>
            <Button size="sm" variant="secondary" disabled={!who || busy >= 0} isLoading={busy === i} onClick={() => save(i)} aria-label={`Save to record: ${name}`}><Save className="w-3 h-3" /> Save to record</Button>
          </li>
        ))}
      </ul>
      {error && <LoadError message={error} />}
      {done && <Notice kind="ok">{done}</Notice>}
      {viewing >= 0 && (
        <FileViewer title={mail.attachments[viewing]} onClose={() => setViewing(-1)}
          load={() => invoke<Shown>("mail_attachment_content", { uid: mail.uid, index: viewing, messageKey: mail.messageKey })}
          actions={<Button size="sm" disabled={!who || busy >= 0} onClick={() => { const i = viewing; setViewing(-1); save(i); }}><Save className="w-4 h-4" /> Save to record</Button>} />
      )}
    </div>
  );
}
