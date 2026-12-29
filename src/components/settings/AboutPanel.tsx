import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Download, RefreshCw } from "lucide-react";
import { Button } from "../ui/Button";
import { LoadError, Notice } from "../ui/States";
import { TermsLink } from "../ui/TermsLink";
import changelog from "../../../CHANGELOG.md?raw";
import appIcon from "../../assets/app-icon.webp";

interface AppInfo { version: string; system: string; updatesReady: boolean }
interface NewVersion { version: string; notes: string }

/** The lines under this version's heading in CHANGELOG.md. */
const notesFor = (version: string) => (changelog.split(/^## /m).find((part) => part.split("\n")[0].trim() === version) ?? "").split("\n").slice(1).join("\n").trim();

export function AboutPanel() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [found, setFound] = useState<NewVersion | null>(null);
  const [current, setCurrent] = useState(false);
  const [busy, setBusy] = useState<"" | "check" | "install">("");
  const [error, setError] = useState("");

  useEffect(() => { invoke<AppInfo>("get_app_info").then(setInfo).catch((e) => setError(String(e))); }, []);

  const check = async () => {
    setBusy("check"); setError(""); setFound(null); setCurrent(false);
    try {
      const next = await invoke<NewVersion | null>("check_update");
      setFound(next); setCurrent(!next);
    } catch (e) { setError(String(e)); }
    setBusy("");
  };

  const install = async () => {
    setBusy("install"); setError("");
    try { await invoke("install_update"); } catch (e) { setError(String(e)); setBusy(""); }
  };

  const openPage = (page: "privacy" | "terms" | "github" | "email" | "whatsapp") => { setError(""); invoke("open_web_page", { page }).catch((e) => setError(String(e))); };

  return (
    <div className="space-y-4 max-w-xl">
      <div className="flex items-center gap-4">
        <img src={appIcon} alt="" className="w-14 h-14" />
        <div>
          <h2 className="text-h3 font-semibold text-ink-900">Likizo</h2>
          <p className="text-body-sm text-ink-500">Leave and absence management</p>
        </div>
      </div>

      <dl className="grid grid-cols-[140px_1fr] gap-y-2 text-body">
        <dt className="text-ink-500">Version</dt><dd className="text-ink-900 font-medium tnum">{info?.version ?? "…"}</dd>
        <dt className="text-ink-500">Computer</dt><dd className="text-ink-900">{info?.system ?? "…"}</dd>
        <dt className="text-ink-500">Your records</dt><dd className="text-ink-900">Encrypted, on this computer only</dd>
      </dl>

      {info && notesFor(info.version) && (
        <section aria-label="What's new">
          <p className="text-body font-semibold text-ink-900">What's new in this version</p>
          <p className="text-body-sm text-ink-700 whitespace-pre-line">{notesFor(info.version)}</p>
        </section>
      )}

      {error && <LoadError message={error} />}
      {current && <Notice kind="ok">You have the latest version.</Notice>}

      {found ? (
        <section aria-label="New version" className="rounded-xl border border-emerald-500 p-4 space-y-2">
          <p className="text-body font-semibold text-ink-900">Version {found.version} is ready</p>
          {found.notes && <p className="text-body-sm text-ink-700 whitespace-pre-line">{found.notes}</p>}
          <p className="text-body-sm text-ink-500">Likizo keeps a copy of your records, installs the update and opens again. Do not switch off the computer.</p>
          <Button onClick={install} isLoading={busy === "install"}><Download className="w-4 h-4" /> Update now</Button>
        </section>
      ) : (
        <Button onClick={check} isLoading={busy === "check"} disabled={!info?.updatesReady}><RefreshCw className="w-4 h-4" /> Check for updates</Button>
      )}
      {info && !info.updatesReady && <p className="text-body-sm text-ink-500">This is a test copy without an update key. Install an official release to update from here.</p>}

      <Button variant="secondary" onClick={() => { setError(""); invoke("report_problem").catch((e) => setError(String(e))); }}>Report a problem on WhatsApp</Button>

      <section aria-label="Developer" className="pt-3 border-t border-ink-200 space-y-1">
        <p className="text-body text-ink-900">Built and designed by <span className="font-semibold">Fakrudin Mohamed</span></p>
        <p className="text-body-sm text-ink-700 flex flex-wrap gap-x-4 gap-y-1">
          <button type="button" className="underline" onClick={() => openPage("whatsapp")}>WhatsApp 0694 067 277</button>
          <button type="button" className="underline" onClick={() => openPage("email")}>fnnetlabs@gmail.com</button>
          <button type="button" className="underline" onClick={() => openPage("github")}>github.com/Famon2050</button>
        </p>
      </section>

      <p className="text-body-sm text-ink-700 pt-3 border-t border-ink-200 flex flex-wrap gap-x-4 gap-y-1">
        <TermsLink />
        <button type="button" className="underline" onClick={() => openPage("privacy")}>Privacy policy (web)</button>
        <button type="button" className="underline" onClick={() => openPage("terms")}>Terms of service (web)</button>
      </p>
    </div>
  );
}
