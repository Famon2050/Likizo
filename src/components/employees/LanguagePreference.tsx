import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Languages } from "lucide-react";
import { LoadError } from "../ui/States";

const LANGUAGES = [["en", "English"], ["sw", "Kiswahili"], ["fr", "Français"], ["es", "Español"], ["de", "Deutsch"]] as const;
interface Sample { subject: string; email: string; sms: string }

/** The language one person is written to in, with a look at what they will get. */
export function LanguagePreference({ id, value, onSaved }: { id: string; value: string; onSaved: () => Promise<void> | void }) {
  const [sample, setSample] = useState<Sample | null>(null);
  const [error, setError] = useState("");
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    let stale = false;
    setSample(null);
    invoke<Sample>("language_sample", { id }).then((s) => { if (!stale) setSample(s); }).catch((e) => setError(String(e)));
    return () => { stale = true; };
  }, [open, id, value]);

  const choose = async (language: string) => {
    if (language === value) return;
    setError(""); setBusy(true);
    try { await invoke("set_employee_language", { id, language }); await onSaved(); } catch (e) { setError(String(e)); }
    setBusy(false);
  };

  return (
    <section id="preferences" aria-label="Preferences" className="card p-4 space-y-3">
      <h2 className="text-h3 font-bold text-ink-900 flex items-center gap-2"><Languages className="w-4 h-4" aria-hidden /> Message language</h2>
      {error && <LoadError message={error} />}
      <div role="group" aria-label="Message language" className="flex flex-wrap gap-1.5">
        {LANGUAGES.map(([code, label]) => (
          <button key={code} type="button" lang={code} aria-pressed={value === code} disabled={busy} onClick={() => choose(code)}
            className={`px-3 py-1.5 rounded-lg border text-body-sm font-medium ${value === code ? "border-emerald-500 bg-emerald-50 text-ink-900 font-bold" : "border-ink-200 text-ink-700 hover:border-emerald-500"}`}>{label}</button>
        ))}
      </div>
      <p className="text-body-sm text-ink-500">Used for the leave emails and texts Likizo writes itself. What you type yourself is sent as written.</p>
      <button type="button" className="text-body-sm font-medium underline" aria-expanded={open} onClick={() => setOpen(!open)}>{open ? "Hide the example" : "See an example"}</button>
      {open && sample && (
        <div lang={value} className="rounded-lg border border-ink-200 p-3 space-y-2 text-body-sm">
          <p className="font-bold text-ink-900 break-words">{sample.subject}</p>
          <p className="whitespace-pre-line text-ink-700 max-h-48 overflow-y-auto" tabIndex={0}>{sample.email}</p>
          <p className="border-t border-ink-200 pt-2 text-ink-700"><span lang="en" className="font-medium">Text message: </span>{sample.sms}</p>
        </div>
      )}
    </section>
  );
}
