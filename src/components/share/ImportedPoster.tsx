import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Download, Printer, X } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { LoadError, Notice } from "../ui/States";
import { FileViewer } from "./FileViewer";
import { CORNERS, drawImported, type Imported } from "../../lib/studio";

/** A poster made elsewhere: look at it, add a code if wanted, then save or print. */
export function ImportedPoster({ source, wide, fileName, formLink, onClose }: { source: string; wide: boolean; fileName: string; formLink: string; onClose: () => void }) {
  const [o, setO] = useState<Imported>({ paper: "A4", orientation: wide ? "landscape" : "portrait", fit: "whole", link: "", caption: "Scan me", corner: "br", code: 0.22 });
  const [withCode, setWithCode] = useState(false);
  const [result, setResult] = useState("");
  const [printing, setPrinting] = useState(false);
  const [error, setError] = useState("");
  const [done, setDone] = useState("");
  const set = (change: Partial<Imported>) => { setDone(""); setO((x) => ({ ...x, ...change })); };

  useEffect(() => {
    let live = true;
    const timer = setTimeout(() => {
      drawImported(source, { ...o, link: withCode ? o.link : "" })
        .then((url) => { if (live) { setResult(url); setError(""); } })
        .catch((e) => live && setError(e instanceof Error ? e.message : String(e)));
    }, 200);
    return () => { live = false; clearTimeout(timer); };
  }, [source, o, withCode]);

  const name = `poster-${fileName.replace(/\.[^.]+$/, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "imported"}.png`;
  const save = async () => {
    setError(""); setDone("");
    try { setDone(`Saved to ${await invoke<string>("save_picture", { name, data: result.split(",")[1] })}`); } catch (e) { setError(String(e)); }
  };
  const pick = <K extends keyof Imported>(label: string, key: K, options: [Imported[K], string][]) => (
    <label className="flex flex-col gap-1.5 text-label font-medium text-ink-700">{label}
      <select className="input" value={String(o[key])} onChange={(e) => set({ [key]: e.target.value })}>
        {options.map(([value, text]) => <option key={String(value)} value={String(value)}>{text}</option>)}
      </select>
    </label>
  );

  return (
    <div className="space-y-4">
      {error && <LoadError message={error} />}
      {done && <Notice kind="ok">{done}</Notice>}
      <div className="flex flex-col xl:flex-row gap-5 items-start">
        <div className="w-full xl:w-[380px] shrink-0 card p-4 space-y-3">
          <div className="flex items-center gap-2">
            <p className="flex-1 min-w-0 truncate text-body font-semibold text-ink-900" title={fileName}>{fileName}</p>
            <Button variant="ghost" size="sm" onClick={onClose}><X className="w-4 h-4" /> Close</Button>
          </div>
          {pick("Paper", "paper", [["A3", "A3"], ["A4", "A4"], ["A5", "A5"]])}
          {pick("Way round", "orientation", [["portrait", "Portrait"], ["landscape", "Landscape"]])}
          {pick("On the page", "fit", [["whole", "Show the whole poster"], ["fill", "Fill the page (may trim the edges)"]])}
          <label className="flex items-center gap-2 text-body font-medium text-ink-900 pt-1">
            <input type="checkbox" checked={withCode} onChange={(e) => { setWithCode(e.target.checked); if (e.target.checked && !o.link) set({ link: formLink }); }} />
            Add a QR code
          </label>
          {withCode && <>
            <Input label="QR code link" value={o.link} onChange={(e) => set({ link: e.target.value })} helperText="Your Google form link, or any web address." />
            <Input label="Words under the code" value={o.caption} onChange={(e) => set({ caption: e.target.value })} />
            {pick("Where", "corner", CORNERS.map((c) => [c.id, c.name]))}
            <label className="flex flex-col gap-1.5 text-label font-medium text-ink-700">Size
              <input type="range" min={0.14} max={0.4} step={0.02} value={o.code} onChange={(e) => set({ code: Number(e.target.value) })} />
            </label>
          </>}
        </div>
        <div className="flex-1 w-full min-w-0 space-y-3">
          <div className="flex flex-wrap gap-2">
            <Button disabled={!result} onClick={() => setPrinting(true)}><Printer className="w-4 h-4" /> Print or save as PDF</Button>
            <Button variant="secondary" disabled={!result} onClick={save}><Download className="w-4 h-4" /> Save picture</Button>
          </div>
          <div className="card p-4 flex justify-center">
            {result ? <img src={result} alt={`Imported poster preview: ${fileName}`} className="max-w-full max-h-[70vh] shadow-e2" /> : <p className="py-24 text-body-sm text-ink-500">Preparing the preview…</p>}
          </div>
          <p className="text-body-sm text-ink-500">{o.paper}, {o.orientation}. Check the preview, then choose the same paper and way round in the print window.</p>
        </div>
      </div>
      {printing && (
        <>
          <style>{`@media print { @page { size: ${o.paper} ${o.orientation}; margin: 0; } }`}</style>
          <FileViewer title={name} onClose={() => setPrinting(false)} load={async () => ({ name, data: result.split(",")[1] })} />
        </>
      )}
    </div>
  );
}
