import { useEffect, useRef, useState } from "react";
import { useLocation, useNavigate } from "react-router-dom";
import { CheckCircle2, Circle, ChevronDown, Compass, X } from "lucide-react";
import { Button } from "./ui/Button";
import { STEPS, useTour } from "../lib/tour";
import { readiness, type ReadyId } from "../lib/readiness";

/** A card in the corner, not a dialog that blocks: the page behind stays usable. */
export function Tour() {
  const { step, go, close } = useTour();
  const navigate = useNavigate();
  const { pathname, search } = useLocation();
  const [done, setDone] = useState<Partial<Record<ReadyId, boolean>>>({});
  const [folded, setFolded] = useState(false);
  const heading = useRef<HTMLHeadingElement>(null);
  const opened = useRef<number | null>(null);

  // open the step's page when the step changes, not every time the person wanders off it
  useEffect(() => {
    if (step === null || opened.current === step) return;
    opened.current = step;
    navigate(STEPS[step].path);
    setFolded(false);
    heading.current?.focus();
  }, [step, navigate]);

  // re-check after moving around, and now and then while the person works on a step
  useEffect(() => {
    if (step === null) return;
    const check = () => { readiness().then(setDone); };
    check();
    const timer = setInterval(check, 4000);
    return () => clearInterval(timer);
  }, [step, pathname, search]);

  if (step === null) return null;
  const s = STEPS[step];
  const finished = s.check ? done[s.check] : undefined;
  const last = step === STEPS.length - 1;
  const end = () => { opened.current = null; close(); };

  if (folded) {
    return (
      <button onClick={() => setFolded(false)} className="fixed bottom-16 right-6 z-50 btn btn-primary shadow-e4">
        <Compass className="w-4 h-4" /> Tour, step {step + 1} of {STEPS.length}
      </button>
    );
  }

  return (
    <section role="dialog" aria-label="Getting started tour" onKeyDown={(e) => { if (e.key === "Escape") setFolded(true); }}
      className="fixed bottom-16 right-6 z-50 w-[23rem] rounded-2xl border border-emerald-500 shadow-e4 p-4 space-y-3 text-ink-900" style={{ background: "var(--glass-solid)" }}>
      <div className="flex items-center justify-between gap-2">
        <p className="flex items-center gap-2 text-body-sm font-semibold text-emerald-500"><Compass className="w-4 h-4" /> Step {step + 1} of {STEPS.length}</p>
        <div className="flex gap-1">
          <button onClick={() => setFolded(true)} aria-label="Hide the tour for now" className="p-1 rounded-md hover:bg-ink-100"><ChevronDown className="w-4 h-4" /></button>
          <button onClick={end} aria-label="End the tour" className="p-1 rounded-md hover:bg-ink-100"><X className="w-4 h-4" /></button>
        </div>
      </div>
      <div aria-hidden className="flex gap-1">
        {STEPS.map((x, i) => <span key={x.title} className={`h-1 flex-1 rounded-full ${i <= step ? "bg-emerald-500" : "bg-ink-200"}`} />)}
      </div>
      <h2 ref={heading} tabIndex={-1} className="text-h3 font-bold">{s.title}</h2>
      <p className="text-body-sm text-ink-700">{s.body}</p>
      {finished !== undefined && (
        <p role="status" className={`flex items-center gap-2 text-body-sm font-medium ${finished ? "text-success-500" : "text-ink-500"}`}>
          {finished ? <CheckCircle2 className="w-4 h-4" /> : <Circle className="w-4 h-4" />} {finished ? "Done" : "Not done yet. You can come back to it."}
        </p>
      )}
      <div className="flex items-center justify-between gap-2">
        <Button variant="ghost" size="sm" onClick={end}>Skip tour</Button>
        <div className="flex gap-2">
          {step > 0 && <Button variant="secondary" size="sm" onClick={() => go(step - 1)}>Back</Button>}
          <Button size="sm" onClick={() => (last ? end() : go(step + 1))}>{last ? "Finish" : "Next"}</Button>
        </div>
      </div>
    </section>
  );
}
