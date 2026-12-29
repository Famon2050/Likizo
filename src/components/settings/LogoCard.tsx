import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "../ui/Button";
import { shrinkLogo } from "../../lib/image";

export const LOGO_CHANGED = "likizo:logo-changed";

/** Changes the company logo at once, so moving to a new logo needs no second step. */
export function LogoCard({ logo, onSaved, onNotice }: { logo: string; onSaved: (logo: string) => void; onNotice: (n: { kind: "ok" | "error"; text: string }) => void }) {
  const [busy, setBusy] = useState(false);

  const save = async (make: () => Promise<string>, done: string) => {
    setBusy(true);
    try {
      const value = await make();
      await invoke("save_settings", { settings: [{ key: "org_logo", value }], password: null });
      onSaved(value);
      window.dispatchEvent(new Event(LOGO_CHANGED));
      onNotice({ kind: "ok", text: done });
    } catch (e) { onNotice({ kind: "error", text: String(e) }); }
    setBusy(false);
  };

  return (
    <div className="flex items-center gap-4">
      <div className="w-20 h-20 rounded-lg border border-ink-200 bg-white flex items-center justify-center overflow-hidden">
        {logo ? <img src={logo} alt="Organisation logo" className="max-w-full max-h-full" /> : <span className="text-micro text-ink-500">No logo</span>}
      </div>
      <div className="space-y-2">
        <label className="block text-body-sm text-ink-700">
          <span className="block font-medium mb-1">{logo ? "Replace the logo" : "Add a logo"} (PNG or JPEG)</span>
          <input type="file" accept="image/png,image/jpeg" disabled={busy} onChange={(e) => {
            const file = e.target.files?.[0];
            e.target.value = "";
            if (file) save(() => shrinkLogo(file), "New logo saved. Emails and reports use it from now on.");
          }} />
        </label>
        {logo && <Button variant="secondary" disabled={busy} onClick={() => save(async () => "", "Logo removed.")}>Remove logo</Button>}
      </div>
    </div>
  );
}
