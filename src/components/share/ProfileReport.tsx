import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Download, Mail } from "lucide-react";
import { Button } from "../ui/Button";
import { FileViewer } from "./FileViewer";
import { SendDialog } from "./SendDialog";
import { logoJpeg, type Letter, type Shown } from "../../lib/share";

/** One person's leave summary: look at it, then print, save or email it. */
export function ProfileReport({ person, onClose }: { person: { id: string; full_name: string; email: string | null }; onClose: () => void }) {
  const [sending, setSending] = useState(false);
  const [note, setNote] = useState("");
  const [name, setName] = useState("leave-summary.pdf");
  const logo = useRef<Promise<string | null> | null>(null);
  // the covering note is offered in the language this person is written to in
  const [cover, setCover] = useState<{ subject: string; message: string } | null>(null);
  useEffect(() => { invoke<{ subject: string; message: string }>("summary_cover", { id: person.id }).then(setCover).catch((e) => setNote(String(e))); }, [person.id]);
  const getLogo = () => (logo.current ??= logoJpeg());

  const load = async () => {
    const file = await invoke<Shown>("profile_report", { id: person.id, logo: await getLogo() });
    setName(file.name);
    return file;
  };
  const save = async () => {
    try { setNote(`Saved to ${await invoke<string>("save_profile_report", { id: person.id, logo: await getLogo() })}`); }
    catch (e) { setNote(String(e)); }
  };
  const send = async (letter: Letter) => invoke<number>("email_profile_report", { id: person.id, logo: await getLogo(), letter });

  return (
    <>
      <FileViewer title="Leave summary" load={load} onClose={onClose}
        actions={<>
          {note && <span role="status" className="basis-full order-last text-body-sm text-ink-700 break-all">{note}</span>}
          <Button size="sm" disabled={!cover} onClick={() => { setNote(""); setSending(true); }}><Mail className="w-4 h-4" /> Email</Button>
          <Button size="sm" variant="secondary" onClick={save}><Download className="w-4 h-4" /> Save PDF</Button>
        </>} />
      {sending && cover && (
        <SendDialog title="Email this summary" to={person.email ? [person.email] : []} subject={cover.subject} message={cover.message}
          attachment={name} send={send} onClose={() => setSending(false)} onSent={(text) => { setSending(false); setNote(text); }} />
      )}
    </>
  );
}
