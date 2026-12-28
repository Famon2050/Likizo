import { useState } from "react";
import { Modal } from "./Modal";
import { Button } from "./Button";
import { TERMS, TERMS_VERSION } from "../../lib/terms";

/** Opens the terms and data protection rules from anywhere. */
export function TermsLink({ className = "" }: { className?: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)} className={`underline ${className}`}>Terms and data protection</button>
      {open && (
        <Modal label="Terms and data protection" onClose={() => setOpen(false)}>
          <div className="bg-white rounded-2xl shadow-e3 w-full max-w-2xl p-6 space-y-4 text-left">
            <div>
              <h2 className="text-h2 font-bold text-ink-900">Terms and data protection</h2>
              <p className="text-body-sm text-ink-500">Version {TERMS_VERSION}</p>
            </div>
            <div tabIndex={0} className="max-h-[55vh] overflow-y-auto space-y-3 pr-2">
              {TERMS.map((t) => <section key={t.heading}><h3 className="text-body font-semibold text-ink-900">{t.heading}</h3><p className="text-body-sm text-ink-700">{t.text}</p></section>)}
            </div>
            <div className="flex justify-end"><Button onClick={() => setOpen(false)}>Close</Button></div>
          </div>
        </Modal>
      )}
    </>
  );
}
