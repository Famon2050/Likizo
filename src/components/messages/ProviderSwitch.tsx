import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { LoadError } from "../ui/States";
import { PROVIDER_NAME, type MessageSetup, type Provider } from "../../lib/messaging";

/** One press moves all new and waiting texts to the other provider. */
export function ProviderSwitch({ setup, onChanged }: { setup: MessageSetup; onChanged: () => void }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const on = setup.sms.provider;
  const ready = setup.sms[on].hasToken && setup.sms[on].sender;
  const choose = async (provider: Provider) => {
    if (provider === on) return;
    setBusy(true); setError("");
    try { await invoke("set_sms_provider", { provider }); onChanged(); } catch (e) { setError(String(e)); }
    setBusy(false);
  };
  return (
    <section className="card p-4 flex flex-wrap items-center gap-x-4 gap-y-2">
      <span id="provider-label" className="text-body font-semibold text-ink-900">Send texts through</span>
      <div role="radiogroup" aria-labelledby="provider-label" className="inline-flex rounded-lg border border-ink-200 p-1 gap-1">
        {(Object.keys(PROVIDER_NAME) as Provider[]).map((p) => (
          <button key={p} type="button" role="radio" aria-checked={on === p} disabled={busy} onClick={() => choose(p)}
            className={`btn h-8 px-4 text-body-sm ${on === p ? "btn-primary" : "btn-ghost"}`}>
            {PROVIDER_NAME[p]}
          </button>
        ))}
      </div>
      {!ready && <span className="text-body-sm text-warning-500">Add the {PROVIDER_NAME[on]} key and sender under Settings, or texts will wait.</span>}
      {error && <div className="w-full"><LoadError message={error} /></div>}
    </section>
  );
}
