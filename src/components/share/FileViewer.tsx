import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Printer, X, ZoomIn, ZoomOut } from "lucide-react";
import { Button } from "../ui/Button";
import { Modal } from "../ui/Modal";
import { LoadError, Skeleton } from "../ui/States";
import { bytes, type Shown } from "../../lib/share";

type Content =
  | { kind: "pages"; pages: string[] }
  | { kind: "image"; src: string }
  | { kind: "text"; text: string }
  | { kind: "table"; rows: string[][] }
  | { kind: "none"; why: string };

const IMAGE: Record<string, string> = { png: "image/png", jpg: "image/jpeg", jpeg: "image/jpeg", webp: "image/webp" };
const PAGE_LIMIT = 30;

/** Turns a file into something that can be drawn here. Nothing in the file is run or opened elsewhere. */
async function open(file: Shown): Promise<Content> {
  const ext = file.name.split(".").pop()?.toLowerCase() ?? "";
  if (IMAGE[ext]) return { kind: "image", src: `data:${IMAGE[ext]};base64,${file.data}` };
  if (ext === "txt") return { kind: "text", text: new TextDecoder().decode(bytes(file.data)) };
  if (ext === "pdf") {
    const pdf = await import("pdfjs-dist/legacy/build/pdf.mjs");
    pdf.GlobalWorkerOptions.workerSrc = (await import("pdfjs-dist/legacy/build/pdf.worker.min.mjs?url")).default;
    const doc = await pdf.getDocument({ data: bytes(file.data), isEvalSupported: false }).promise;
    const pages: string[] = [];
    for (let n = 1; n <= Math.min(doc.numPages, PAGE_LIMIT); n++) {
      const page = await doc.getPage(n);
      const viewport = page.getViewport({ scale: 2 });
      const canvas = document.createElement("canvas");
      canvas.width = viewport.width; canvas.height = viewport.height;
      await page.render({ canvasContext: canvas.getContext("2d")!, viewport }).promise;
      pages.push(canvas.toDataURL("image/png"));
    }
    await doc.destroy();
    return { kind: "pages", pages };
  }
  if (ext === "docx") {
    const mammoth = (await import("mammoth")).default;
    const { value } = await mammoth.extractRawText({ arrayBuffer: bytes(file.data).buffer });
    return { kind: "text", text: value };
  }
  if (ext === "xlsx") {
    const read = (await import("read-excel-file/browser")).default;
    const rows = (await read(new Blob([bytes(file.data)]))) as unknown as unknown[];
    const first = Array.isArray(rows[0]) ? (rows as unknown[][]) : ((rows[0] as { data: unknown[][] })?.data ?? []);
    return { kind: "table", rows: first.slice(0, 200).map((r) => r.map((c) => (c == null ? "" : c instanceof Date ? c.toLocaleDateString() : String(c)))) };
  }
  return { kind: "none", why: `A .${ext} file cannot be shown here. Save a copy to open it.` };
}

export function FileViewer({ title, load, onClose, actions }: { title: string; load: () => Promise<Shown>; onClose: () => void; actions?: ReactNode }) {
  const [content, setContent] = useState<Content | null>(null);
  const [name, setName] = useState(title);
  const [error, setError] = useState("");
  const [zoom, setZoom] = useState(1);

  useEffect(() => {
    let live = true;
    load().then(async (file) => {
      if (live) setName(file.name);
      const shown = await open(file);
      if (live) setContent(shown);
    }).catch((e) => live && setError(e instanceof Error ? e.message : String(e)));
    return () => { live = false; };
    // the file is read once, when the viewer opens
  }, []);

  const printable = content && content.kind !== "none";
  const print = () => invoke("print_page").catch((e) => setError(String(e)));

  return (
    <Modal label={`Preview of ${name}`} onClose={onClose}>
      <div className="card bg-white w-full max-w-4xl self-stretch flex flex-col p-0 overflow-hidden print-sheet">
        <div className="no-print flex flex-wrap items-center gap-2 border-b border-ink-200 p-3">
          <h2 className="flex-1 min-w-40 truncate text-h3 font-bold text-ink-900" title={name}>{name}</h2>
          {content && (content.kind === "pages" || content.kind === "image") && <>
            <Button variant="ghost" size="sm" aria-label="Zoom out" disabled={zoom <= 0.5} onClick={() => setZoom(zoom - 0.25)}><ZoomOut className="w-4 h-4" /></Button>
            <Button variant="ghost" size="sm" aria-label="Zoom in" disabled={zoom >= 2} onClick={() => setZoom(zoom + 0.25)}><ZoomIn className="w-4 h-4" /></Button>
          </>}
          {actions}
          <Button variant="secondary" size="sm" disabled={!printable} onClick={print}><Printer className="w-4 h-4" /> Print</Button>
          <Button variant="ghost" size="sm" aria-label="Close preview" onClick={onClose}><X className="w-4 h-4" /></Button>
        </div>
        <div className="flex-1 min-h-96 overflow-auto bg-ink-100 p-4 print-area" tabIndex={0} role="region" aria-label="File contents">
          {error && <LoadError message={`This file could not be shown. ${error}`} />}
          {!content && !error && <Skeleton label="Opening the file" blocks={["h-96"]} />}
          {content?.kind === "pages" && content.pages.map((src, i) => <img key={i} src={src} alt={`Page ${i + 1}`} className="print-page mx-auto mb-4 shadow-e2" style={{ width: `${zoom * 100}%`, maxWidth: "none", background: "#fff" }} />)}
          {content?.kind === "image" && <img src={content.src} alt={name} className="print-page mx-auto" style={{ width: `${zoom * 100}%`, maxWidth: "none" }} onError={() => setContent({ kind: "none", why: "This picture is damaged or is not really a picture." })} />}
          {content?.kind === "text" && <pre className="whitespace-pre-wrap break-words rounded-lg p-6 text-body font-sans" style={{ background: "#fff", color: "#16202a" }}>{content.text || "The file is empty."}</pre>}
          {content?.kind === "table" && (
            <table className="text-body-sm" style={{ background: "#fff", color: "#16202a" }}>
              <tbody>{content.rows.map((r, i) => <tr key={i}>{r.map((c, j) => <td key={j} className="border px-2 py-1 whitespace-nowrap" style={{ borderColor: "#d4dbe3" }}>{c}</td>)}</tr>)}</tbody>
            </table>
          )}
          {content?.kind === "none" && <p className="py-20 text-center text-body text-ink-700">{content.why}</p>}
        </div>
      </div>
    </Modal>
  );
}
