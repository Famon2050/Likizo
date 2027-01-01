import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Download, Printer, Shuffle, Upload } from "lucide-react";
import { Button } from "../components/ui/Button";
import { Input } from "../components/ui/Input";
import { PageHeader } from "../components/ui/PageHeader";
import { LoadError, Notice } from "../components/ui/States";
import { ImportedPoster } from "../components/share/ImportedPoster";
import { FileViewer } from "../components/share/FileViewer";
import { draw, FONTS, LAYOUTS, OCCASIONS, openPoster, PALETTES, PAPERS, size, type Design, type Words } from "../lib/studio";
import type { GoogleStatus } from "../lib/google";

const KEEP = "likizo_poster";
const fresh: Design = { paper: "A4", orientation: "portrait", layout: "band", colours: PALETTES[0], font: "modern", align: "center", organisation: "", words: { ...OCCASIONS[0].words, link: "" } };

function saved(): Design | null {
  try {
    const d = JSON.parse(localStorage.getItem(KEEP) ?? "null");
    return d && d.paper in PAPERS && LAYOUTS.some((l) => l.id === d.layout) ? { ...fresh, ...d, words: { ...fresh.words, ...d.words } } : null;
  } catch { return null; }
}

function Choice<T extends string>({ label, value, options, onChange }: { label: string; value: T; options: readonly (readonly [T, string])[]; onChange: (v: T) => void }) {
  return (
    <fieldset>
      <legend className="text-label font-medium text-ink-700 mb-1.5">{label}</legend>
      <div className="flex flex-wrap gap-2">
        {options.map(([id, name]) => (
          <button key={id} type="button" aria-pressed={value === id} onClick={() => onChange(id)}
            className={`h-8 px-3 rounded-lg border text-body-sm font-medium ${value === id ? "bg-brand-primary text-white border-transparent" : "border-ink-200 text-ink-700 hover:bg-ink-100"}`}>{name}</button>
        ))}
      </div>
    </fieldset>
  );
}

export function Posters() {
  const [design, setDesign] = useState<Design>(() => saved() ?? fresh);
  const [logo, setLogo] = useState<string | null>(null);
  const [withLogo, setWithLogo] = useState(true);
  const [picture, setPicture] = useState("");
  const [printing, setPrinting] = useState(false);
  const [ready, setReady] = useState(false);
  const [error, setError] = useState("");
  const [done, setDone] = useState("");
  const [imported, setImported] = useState<{ src: string; wide: boolean; name: string; n: number } | null>(null);
  const [formLink, setFormLink] = useState("");

  const set = (change: Partial<Design>) => { setDone(""); setDesign((d) => ({ ...d, ...change })); };
  const say = (change: Partial<Words>) => { setDone(""); setDesign((d) => ({ ...d, words: { ...d.words, ...change } })); };

  useEffect(() => {
    (async () => {
      const rows = await invoke<{ key: string; value: string }[]>("get_settings").catch(() => []);
      const get = (k: string) => rows.find((r) => r.key === k)?.value ?? "";
      setLogo(get("org_logo") || null);
      const form = await invoke<GoogleStatus>("get_google_status").then((s) => s?.form?.link ?? "").catch(() => "");
      setFormLink(form);
      setDesign((d) => ({ ...d, organisation: d.organisation || get("org_name"), words: { ...d.words, link: d.words.link || form } }));
      setReady(true);
    })();
  }, []);

  useEffect(() => {
    if (!ready) return;
    try { localStorage.setItem(KEEP, JSON.stringify(design)); } catch { /* not remembered */ }
    let live = true;
    // waits for typing to pause before drawing
    const timer = setTimeout(() => {
      draw(design, withLogo ? logo : null)
        .then((url) => { if (live) { setPicture(url); setError(""); } })
        .catch((e) => live && setError(`The poster could not be drawn. ${e instanceof Error ? e.message : e}`));
    }, 200);
    return () => { live = false; clearTimeout(timer); };
  }, [design, logo, withLogo, ready]);

  const name = `poster-${design.words.headline.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "likizo"}.png`;
  const save = async () => {
    setError(""); setDone("");
    try { setDone(`Saved to ${await invoke<string>("save_picture", { name, data: picture.split(",")[1] })}`); } catch (e) { setError(String(e)); }
  };
  const shuffle = () => {
    const pick = <T,>(list: readonly T[]) => list[Math.floor(Math.random() * list.length)];
    set({ layout: pick(LAYOUTS).id, colours: pick(PALETTES), font: pick(FONTS).id });
  };
  const bringIn = async (file: File | undefined) => {
    if (!file) return;
    setError(""); setDone("");
    try { const open = await openPoster(file); setImported((p) => ({ ...open, name: file.name, n: (p?.n ?? 0) + 1 })); }
    catch (e) { setError(e instanceof Error ? e.message : String(e)); }
  };
  const importButton = (
    <label className="inline-flex items-center gap-2 h-9 px-4 rounded-lg border border-ink-200 text-body font-medium text-ink-900 cursor-pointer hover:bg-ink-100 focus-within:ring-2 focus-within:ring-emerald-500">
      <Upload className="w-4 h-4" /> Import a poster
      <input type="file" accept=".png,.jpg,.jpeg,.webp,.pdf" className="sr-only" onChange={(e) => { bringIn(e.target.files?.[0]); e.target.value = ""; }} />
    </label>
  );
  const [w, h] = size(design.paper, design.orientation);
  const colour = (key: "a" | "b" | "paper" | "ink", label: string) => (
    <label className="flex items-center gap-2 text-body-sm text-ink-700">
      <input type="color" className="w-9 h-8 rounded border border-ink-200 bg-transparent" value={design.colours[key]} onChange={(e) => set({ colours: { ...design.colours, [key]: e.target.value } })} />{label}
    </label>
  );
  const area = (key: "body", label: string) => (
    <label className="flex flex-col gap-1.5 text-label font-medium text-ink-700">{label}
      <textarea className="input min-h-24 py-2" value={design.words[key]} onChange={(e) => say({ [key]: e.target.value })} />
    </label>
  );

  return (
    <div className="pb-10">
      <PageHeader title="Poster studio" subtitle={imported ? "Check your poster, add a code if you like, then print." : "Pick a design or import a finished poster, then save or print."} />
      <div className="mb-4">{importButton}</div>
      {error && <div className="mb-4"><LoadError message={error} /></div>}
      {done && <div className="mb-4"><Notice kind="ok">{done}</Notice></div>}
      {imported && <ImportedPoster key={imported.n} source={imported.src} wide={imported.wide} fileName={imported.name} formLink={formLink} onClose={() => setImported(null)} />}
      <div className={imported ? "hidden" : "flex flex-col xl:flex-row gap-5 items-start"}>
        <div className="w-full xl:w-[380px] shrink-0 space-y-4">
          <section className="card p-4 space-y-3" aria-label="Words">
            <label className="flex flex-col gap-1.5 text-label font-medium text-ink-700">Occasion
              <select className="input" value="" onChange={(e) => { const o = OCCASIONS.find((x) => x.id === e.target.value); if (o) say(o.words); }}>
                <option value="">Fill in the words for…</option>
                {OCCASIONS.map((o) => <option key={o.id} value={o.id}>{o.name}</option>)}
              </select>
            </label>
            <Input label="Organisation" value={design.organisation} onChange={(e) => set({ organisation: e.target.value })} />
            <Input label="Headline" value={design.words.headline} onChange={(e) => say({ headline: e.target.value })} />
            <Input label="Second line" value={design.words.sub} onChange={(e) => say({ sub: e.target.value })} />
            {area("body", "Main words")}
            <Input label="Bottom line" value={design.words.footer} onChange={(e) => say({ footer: e.target.value })} />
            <Input label="QR code link" value={design.words.link} onChange={(e) => say({ link: e.target.value })} helperText="Leave empty for no code. Your Google form link goes here." />
            <Input label="Words under the code" value={design.words.caption} onChange={(e) => say({ caption: e.target.value })} />
          </section>

          <section className="card p-4 space-y-3" aria-label="Design">
            <Choice label="Paper" value={design.paper} options={[["A3", "A3"], ["A4", "A4"], ["A5", "A5"]]} onChange={(paper) => set({ paper })} />
            <Choice label="Way round" value={design.orientation} options={[["portrait", "Portrait"], ["landscape", "Landscape"]]} onChange={(orientation) => set({ orientation })} />
            <Choice label="Design" value={design.layout} options={LAYOUTS.map((l) => [l.id, l.name] as const)} onChange={(layout) => set({ layout })} />
            <fieldset>
              <legend className="text-label font-medium text-ink-700 mb-1.5">Colours</legend>
              <div className="flex flex-wrap gap-2 mb-2">
                {PALETTES.map((p) => (
                  <button key={p.id} type="button" title={p.name} aria-label={p.name} aria-pressed={design.colours.a === p.a && design.colours.b === p.b} onClick={() => set({ colours: p })}
                    className="w-8 h-8 rounded-full border-2 border-ink-200 aria-pressed:ring-2 aria-pressed:ring-offset-2 aria-pressed:ring-emerald-500"
                    style={{ background: `linear-gradient(135deg, ${p.a} 50%, ${p.b} 50%)` }} />
                ))}
              </div>
              <div className="flex flex-wrap gap-3">{colour("a", "Main")}{colour("b", "Second")}{colour("paper", "Page")}{colour("ink", "Text")}</div>
            </fieldset>
            <Choice label="Lettering" value={design.font} options={FONTS.map((f) => [f.id, f.name] as const)} onChange={(font) => set({ font })} />
            <Choice label="Text position" value={design.align} options={[["center", "Centred"], ["left", "Left"]]} onChange={(align) => set({ align })} />
            {logo && <label className="flex items-center gap-2 text-body-sm text-ink-700"><input type="checkbox" checked={withLogo} onChange={(e) => setWithLogo(e.target.checked)} />Show the company logo</label>}
          </section>
        </div>

        <section className="flex-1 w-full min-w-0 xl:sticky xl:top-0 space-y-3" aria-label="Preview">
          <div className="flex flex-wrap gap-2">
            <Button disabled={!picture} onClick={save}><Download className="w-4 h-4" /> Save picture</Button>
            <Button variant="secondary" disabled={!picture} onClick={() => setPrinting(true)}><Printer className="w-4 h-4" /> Print or save as PDF</Button>
            <Button variant="ghost" onClick={shuffle}><Shuffle className="w-4 h-4" /> Surprise me</Button>
          </div>
          <div className="card p-4 flex justify-center">
            {picture ? <img src={picture} alt={`Poster preview: ${design.words.headline}`} className="max-w-full max-h-[70vh] shadow-e2" style={{ aspectRatio: `${w} / ${h}` }} />
              : <p className="py-24 text-body-sm text-ink-500">Drawing your poster…</p>}
          </div>
          <p className="text-body-sm text-ink-500">{design.paper}, {design.orientation}. In the print window choose the same paper and way round.</p>
        </section>
      </div>

      {printing && (
        <>
          <style>{`@media print { @page { size: ${design.paper} ${design.orientation}; margin: 0; } }`}</style>
          <FileViewer title={name} onClose={() => setPrinting(false)} load={async () => ({ name, data: picture.split(",")[1] })} />
        </>
      )}
    </div>
  );
}
