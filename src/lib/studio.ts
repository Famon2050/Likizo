// The poster engine. Every design is a layout painted in a set of colours; the words are then
// measured and shrunk until they fit, so nothing overlaps on any paper or way round.
import QRCode from "qrcode";

export const PAPERS = { A3: [1754, 2480], A4: [1240, 1754], A5: [874, 1240] } as const;
export type Paper = keyof typeof PAPERS;
export type Orientation = "portrait" | "landscape";

export const LAYOUTS = [
  { id: "band", name: "Top band" },
  { id: "side", name: "Side panel" },
  { id: "frame", name: "Framed" },
  { id: "full", name: "Full colour" },
  { id: "card", name: "Card" },
  { id: "waves", name: "Waves" },
  { id: "corners", name: "Corners" },
  { id: "stripes", name: "Ribbon" },
] as const;
export type Layout = (typeof LAYOUTS)[number]["id"];

/** `a` and `b` are the two strong colours, `paper` the page and `ink` the words on it. */
export const PALETTES = [
  { id: "ocean", name: "Ocean", a: "#1d3e8f", b: "#0f8a7a", paper: "#ffffff", ink: "#0d1b3d" },
  { id: "navy", name: "Navy and gold", a: "#0b1f44", b: "#23407a", paper: "#fbf7ec", ink: "#0b1f44" },
  { id: "forest", name: "Forest", a: "#14532d", b: "#2f855a", paper: "#f6faf6", ink: "#122b1c" },
  { id: "burgundy", name: "Burgundy", a: "#6d1831", b: "#a8324f", paper: "#fdf7f5", ink: "#3a0d1a" },
  { id: "sunset", name: "Sunset", a: "#b83a14", b: "#c96a0a", paper: "#fff9f2", ink: "#3b1a0b" },
  { id: "violet", name: "Violet", a: "#44277a", b: "#8a3f9e", paper: "#faf7ff", ink: "#22103f" },
  { id: "cyan", name: "Cyan", a: "#0b6e85", b: "#0e95a8", paper: "#f4fcfd", ink: "#073642" },
  { id: "slate", name: "Grey", a: "#2f3a45", b: "#5b6875", paper: "#ffffff", ink: "#1b232b" },
] as const;
export type Palette = { a: string; b: string; paper: string; ink: string };

export const FONTS = [
  { id: "modern", name: "Modern", family: "'Plus Jakarta Sans Variable', system-ui, sans-serif" },
  { id: "friendly", name: "Friendly", family: "'Nunito Variable', system-ui, sans-serif" },
  { id: "classic", name: "Classic", family: "'Source Serif 4 Variable', Georgia, serif" },
] as const;

export interface Words { headline: string; sub: string; body: string; footer: string; link: string; caption: string }

export const OCCASIONS: { id: string; name: string; words: Omit<Words, "link"> }[] = [
  { id: "leave", name: "Ask for leave", words: { headline: "Need leave?", sub: "Scan the code and ask from your phone", body: "1. Open your camera\n2. Point it at the code\n3. Fill in and send", footer: "Leave is not approved until HR confirms it.", caption: "Scan to apply" } },
  { id: "omba", name: "Omba likizo (Kiswahili)", words: { headline: "Unahitaji likizo?", sub: "Changanua msimbo uombe kwa simu yako", body: "1. Fungua kamera\n2. Ielekeze kwenye msimbo\n3. Jaza na utume", footer: "Likizo haijaidhinishwa hadi HR ithibitishe.", caption: "Changanua kuomba" } },
  { id: "plan", name: "Plan annual leave", words: { headline: "Plan your leave", sub: "Send your annual leave dates early", body: "Early dates help your team cover for you.\nSpeak to your supervisor first.", footer: "Human Resources", caption: "Send your dates" } },
  { id: "holiday", name: "Public holiday", words: { headline: "Happy holiday", sub: "The office is closed on the public holiday", body: "Date:\nWe open again on:", footer: "Enjoy your day.", caption: "" } },
  { id: "closed", name: "Office closed", words: { headline: "Office closed", sub: "We are away for a short while", body: "From:\nUntil:\nFor urgent matters call:", footer: "Thank you for your patience.", caption: "" } },
  { id: "meeting", name: "Staff meeting", words: { headline: "Staff meeting", sub: "Everyone is invited", body: "Date:\nTime:\nPlace:", footer: "Please arrive on time.", caption: "" } },
  { id: "welcome", name: "Welcome a colleague", words: { headline: "Welcome!", sub: "Please greet our new colleague", body: "Name:\nRole:\nStarting:", footer: "We are glad you are here.", caption: "" } },
  { id: "birthday", name: "Birthday", words: { headline: "Happy birthday!", sub: "From all of us", body: "Name:\nDate:", footer: "Have a wonderful year.", caption: "" } },
  { id: "safety", name: "Safety notice", words: { headline: "Stay safe", sub: "Please read before you start work", body: "Know your nearest exit.\nReport hazards straight away.\nHelp each other.", footer: "Safety is everyone's job.", caption: "" } },
];

export interface Design {
  paper: Paper;
  orientation: Orientation;
  layout: Layout;
  colours: Palette;
  font: (typeof FONTS)[number]["id"];
  align: "center" | "left";
  organisation: string;
  words: Words;
}

export interface Box { x: number; y: number; w: number; h: number }
interface Scene { head: Box; main: Box; headInk: string; mainInk: string }

export function size(paper: Paper, orientation: Orientation): [number, number] {
  const [short, long] = PAPERS[paper];
  return orientation === "portrait" ? [short, long] : [long, short];
}

function blend(ctx: CanvasRenderingContext2D, box: Box, a: string, b: string) {
  const g = ctx.createLinearGradient(box.x, box.y, box.x + box.w, box.y + box.h);
  g.addColorStop(0, a); g.addColorStop(1, b);
  return g;
}
const fill = (ctx: CanvasRenderingContext2D, b: Box, style: string | CanvasGradient) => { ctx.fillStyle = style; ctx.fillRect(b.x, b.y, b.w, b.h); };
function bubbles(ctx: CanvasRenderingContext2D, b: Box) {
  ctx.save(); ctx.beginPath(); ctx.rect(b.x, b.y, b.w, b.h); ctx.clip();
  ctx.fillStyle = "rgba(255,255,255,0.09)";
  for (const [x, y, r] of [[0.9, 0.1, 0.6], [0.06, 1, 0.5]]) { ctx.beginPath(); ctx.arc(b.x + b.w * x, b.y + b.h * y, Math.min(b.w, b.h) * r, 0, Math.PI * 2); ctx.fill(); }
  ctx.restore();
}

/** Paints the background and says where the words go. */
function scene(ctx: CanvasRenderingContext2D, layout: Layout, c: Palette, W: number, H: number): Scene {
  const u = Math.min(W, H) / 1240, m = 80 * u, wide = W > H;
  const page: Box = { x: 0, y: 0, w: W, h: H };
  const inside = (x: number, y: number, w: number, h: number): Box => ({ x, y, w, h });
  fill(ctx, page, c.paper);
  const white = "#ffffff";
  switch (layout) {
    case "band": {
      const top = H * (wide ? 0.38 : 0.32), band = inside(0, 0, W, top);
      fill(ctx, band, blend(ctx, band, c.a, c.b)); bubbles(ctx, band);
      return { head: inside(m, m * 0.6, W - 2 * m, top - m * 1.2), main: inside(m, top + m * 0.6, W - 2 * m, H - top - m * 1.2), headInk: white, mainInk: c.ink };
    }
    case "side": {
      if (wide) {
        const pw = W * 0.4, panel = inside(0, 0, pw, H);
        fill(ctx, panel, blend(ctx, panel, c.a, c.b)); bubbles(ctx, panel);
        return { head: inside(m * 0.7, m, pw - m * 1.4, H - 2 * m), main: inside(pw + m, m, W - pw - 2 * m, H - 2 * m), headInk: white, mainInk: c.ink };
      }
      const bar = inside(0, 0, W * 0.09, H);
      fill(ctx, bar, blend(ctx, bar, c.a, c.b));
      const x = bar.w + m;
      return { head: inside(x, m, W - x - m, H * 0.3), main: inside(x, H * 0.34, W - x - m, H * 0.66 - m), headInk: c.a, mainInk: c.ink };
    }
    case "frame": {
      ctx.strokeStyle = c.a; ctx.lineWidth = 18 * u; ctx.strokeRect(36 * u, 36 * u, W - 72 * u, H - 72 * u);
      ctx.strokeStyle = c.b; ctx.lineWidth = 4 * u; ctx.strokeRect(68 * u, 68 * u, W - 136 * u, H - 136 * u);
      const x = m * 1.5, h = H - 3 * m;
      return { head: inside(x, m * 1.5, W - 2 * x, h * (wide ? 0.4 : 0.3)), main: inside(x, m * 1.5 + h * (wide ? 0.43 : 0.33), W - 2 * x, h * (wide ? 0.57 : 0.67)), headInk: c.a, mainInk: c.ink };
    }
    case "full": {
      fill(ctx, page, blend(ctx, page, c.a, c.b)); bubbles(ctx, page);
      const h = H - 2 * m;
      return { head: inside(m, m, W - 2 * m, h * (wide ? 0.43 : 0.34)), main: inside(m, m + h * (wide ? 0.46 : 0.37), W - 2 * m, h * (wide ? 0.54 : 0.63)), headInk: white, mainInk: white };
    }
    case "card": {
      fill(ctx, page, blend(ctx, page, c.a, c.b)); bubbles(ctx, page);
      const top = H * (wide ? 0.38 : 0.27), card = inside(m * 0.8, top, W - m * 1.6, H - top - m * 0.8);
      ctx.fillStyle = c.paper; ctx.beginPath(); ctx.roundRect(card.x, card.y, card.w, card.h, 40 * u); ctx.fill();
      return { head: inside(m, m * 0.5, W - 2 * m, top - m), main: inside(card.x + m * 0.6, card.y + m * 0.6, card.w - m * 1.2, card.h - m * 1.2), headInk: white, mainInk: c.ink };
    }
    case "waves": {
      const top = H * (wide ? 0.41 : 0.34);
      for (const [colour, extra] of [[c.b, 70 * u], [c.a, 0]] as const) {
        ctx.fillStyle = colour; ctx.beginPath(); ctx.moveTo(0, 0); ctx.lineTo(W, 0); ctx.lineTo(W, top + extra - 50 * u);
        ctx.bezierCurveTo(W * 0.7, top + extra + 70 * u, W * 0.35, top + extra - 110 * u, 0, top + extra);
        ctx.closePath(); ctx.fill();
      }
      return { head: inside(m, m * 0.6, W - 2 * m, top - m * 2), main: inside(m, top + 120 * u, W - 2 * m, H - top - 120 * u - m * 0.7), headInk: white, mainInk: c.ink };
    }
    case "corners": {
      const s = Math.min(W, H) * 0.3;
      for (const [x, y, dx, dy, colour] of [[0, 0, 1, 1, c.a], [W, H, -1, -1, c.a], [W, 0, -1, 1, c.b], [0, H, 1, -1, c.b]] as const) {
        ctx.fillStyle = colour; ctx.beginPath(); ctx.moveTo(x, y); ctx.lineTo(x + dx * s * 0.6, y); ctx.lineTo(x, y + dy * s * 0.6); ctx.closePath(); ctx.fill();
      }
      const x = m * 1.7, h = H - 3 * m;
      return { head: inside(x, m * 1.5, W - 2 * x, h * (wide ? 0.4 : 0.3)), main: inside(x, m * 1.5 + h * (wide ? 0.43 : 0.33), W - 2 * x, h * (wide ? 0.57 : 0.67)), headInk: c.a, mainInk: c.ink };
    }
    case "stripes": {
      const y = H * 0.07, ribbon = inside(0, y, W, H * (wide ? 0.34 : 0.25));
      fill(ctx, inside(0, y - 26 * u, W, 14 * u), c.b);
      fill(ctx, ribbon, c.a);
      fill(ctx, inside(0, y + ribbon.h + 12 * u, W, 14 * u), c.b);
      return { head: inside(m, y + 20 * u, W - 2 * m, ribbon.h - 40 * u), main: inside(m, y + ribbon.h + m, W - 2 * m, H - y - ribbon.h - m * 1.7), headInk: white, mainInk: c.ink };
    }
  }
}

export interface Block { text: string; size: number; weight: number; gap: number }
export interface Line { text: string; size: number; weight: number; y: number }
export type Measure = (text: string, size: number, weight: number) => number;

function wrap(text: string, width: number, size: number, weight: number, measure: Measure): string[] {
  return text.split("\n").flatMap((paragraph) => {
    const lines: string[] = [];
    let line = "";
    for (const word of paragraph.split(/\s+/).filter(Boolean)) {
      const tried = line ? `${line} ${word}` : word;
      if (line && measure(tried, size, weight) > width) { lines.push(line); line = word; } else line = tried;
    }
    return [...lines, line];
  });
}

/** Shrinks all the type together until every line is inside the box. */
export function setType(blocks: Block[], width: number, height: number, measure: Measure): { lines: Line[]; height: number } {
  const used = blocks.filter((b) => b.text.trim());
  for (let scale = 1; ; scale *= 0.94) {
    const lines: Line[] = [];
    let y = 0, widest = 0;
    used.forEach((b, i) => {
      const size = b.size * scale;
      if (i) y += b.gap * scale;
      for (const text of wrap(b.text.trim(), width, size, b.weight, measure)) {
        lines.push({ text, size, weight: b.weight, y });
        widest = Math.max(widest, measure(text, size, b.weight));
        y += size * 1.25;
      }
    });
    if ((y <= height && widest <= width) || scale < 0.08) return { lines, height: y };
  }
}

function write(ctx: CanvasRenderingContext2D, blocks: Block[], box: Box, ink: string, family: string, align: "center" | "left") {
  const measure: Measure = (text, s, weight) => { ctx.font = `${weight} ${s}px ${family}`; return ctx.measureText(text).width; };
  const set = setType(blocks, box.w, box.h, measure);
  ctx.fillStyle = ink; ctx.textBaseline = "top"; ctx.textAlign = align;
  const top = box.y + Math.max(0, (box.h - set.height) / 2), x = align === "center" ? box.x + box.w / 2 : box.x;
  for (const line of set.lines) { ctx.font = `${line.weight} ${line.size}px ${family}`; ctx.fillText(line.text, x, top + line.y); }
}

async function picture(src: string): Promise<HTMLImageElement | null> {
  const img = new Image();
  img.src = src;
  try { await img.decode(); return img; } catch { return null; }
}

/** Draws the whole poster and hands back a PNG data address. */
export async function draw(d: Design, logo: string | null): Promise<string> {
  const family = FONTS.find((f) => f.id === d.font)!.family;
  await Promise.all([400, 800].map((w) => document.fonts.load(`${w} 40px ${family}`).catch(() => [])));
  const [W, H] = size(d.paper, d.orientation);
  const canvas = document.createElement("canvas");
  canvas.width = W; canvas.height = H;
  const ctx = canvas.getContext("2d")!;
  const u = Math.min(W, H) / 1240;
  const s = scene(ctx, d.layout, d.colours, W, H);
  const w = d.words;

  const head = { ...s.head };
  const mark = logo ? await picture(logo) : null;
  if (mark && mark.width && mark.height) {
    const h = Math.min(head.h * 0.24, 150 * u), mw = Math.min(head.w * 0.6, mark.width * (h / mark.height)), mh = mark.height * (mw / mark.width);
    const x = d.align === "center" ? head.x + (head.w - mw) / 2 : head.x, pad = 14 * u;
    // a light plate keeps any logo readable on a dark colour
    ctx.fillStyle = "#ffffff"; ctx.beginPath(); ctx.roundRect(x - pad, head.y - pad, mw + 2 * pad, mh + 2 * pad, 18 * u); ctx.fill();
    ctx.drawImage(mark, x, head.y, mw, mh);
    head.y += mh + 36 * u; head.h -= mh + 36 * u;
  }
  write(ctx, [
    { text: d.organisation, size: 46 * u, weight: 600, gap: 0 },
    { text: w.headline, size: 150 * u, weight: 800, gap: 24 * u },
    { text: w.sub, size: 50 * u, weight: 400, gap: 20 * u },
  ], head, s.headInk, family, d.align);

  const body: Block[] = [{ text: w.body, size: 52 * u, weight: 600, gap: 0 }, { text: w.footer, size: 34 * u, weight: 400, gap: 56 * u }];
  const link = w.link.trim();
  let main = { ...s.main };
  if (link) {
    // the code sits beside the words on a wide page, under them on a tall one
    const beside = main.w > main.h * 1.15;
    const captionH = w.caption.trim() ? 70 * u : 0;
    const side = beside ? Math.min(main.h - captionH, main.w * 0.44) : Math.min(main.w * 0.7, (main.h - captionH) * 0.62);
    const x = beside ? main.x + main.w - side : main.x + (d.align === "center" ? (main.w - side) / 2 : 0);
    const y = beside ? main.y + (main.h - side - captionH) / 2 : main.y + main.h - side - captionH;
    const code = document.createElement("canvas");
    await QRCode.toCanvas(code, link, { width: Math.round(side), margin: 2, color: { dark: "#0d1b3d", light: "#ffffff" } });
    ctx.drawImage(code, x, y, side, side);
    if (captionH) write(ctx, [{ text: w.caption, size: 38 * u, weight: 700, gap: 0 }], { x, y: y + side + 14 * u, w: side, h: captionH - 14 * u }, s.mainInk, family, "center");
    main = beside ? { ...main, w: main.w - side - 60 * u } : { ...main, h: main.h - side - captionH - 40 * u };
  }
  write(ctx, body, main, s.mainInk, family, d.align);
  return canvas.toDataURL("image/png");
}

/* ---- ready-made posters ---- */

export const CORNERS = [
  { id: "br", name: "Bottom right" },
  { id: "bl", name: "Bottom left" },
  { id: "bc", name: "Bottom centre" },
  { id: "tr", name: "Top right" },
  { id: "tl", name: "Top left" },
] as const;

export interface Imported {
  paper: Paper;
  orientation: Orientation;
  /** "whole" keeps every part of the picture with white margins; "fill" covers the page and trims. */
  fit: "whole" | "fill";
  /** Empty link means the poster is printed as it is. */
  link: string;
  caption: string;
  corner: (typeof CORNERS)[number]["id"];
  /** Code width as a share of the short side of the page. */
  code: number;
}

/** Where the picture lands on the page. */
export function place(iw: number, ih: number, W: number, H: number, fit: Imported["fit"]): Box {
  const scale = (fit === "fill" ? Math.max : Math.min)(W / iw, H / ih);
  return { x: (W - iw * scale) / 2, y: (H - ih * scale) / 2, w: iw * scale, h: ih * scale };
}

/** The white plate that holds the code, always fully on the page. */
export function plate(W: number, H: number, share: number, corner: Imported["corner"], captioned: boolean): Box & { code: number; margin: number } {
  const short = Math.min(W, H), code = short * Math.min(0.45, Math.max(0.1, share)), pad = code * 0.07;
  const w = code + 2 * pad, h = w + (captioned ? code * 0.17 : 0), margin = short * 0.035;
  const x = corner.endsWith("l") ? margin : corner.endsWith("c") ? (W - w) / 2 : W - w - margin;
  return { x, y: corner.startsWith("t") ? margin : H - h - margin, w, h, code, margin };
}

export async function drawImported(src: string, o: Imported): Promise<string> {
  const img = await picture(src);
  if (!img?.width) throw new Error("That picture could not be opened.");
  const family = FONTS[0].family;
  await document.fonts.load(`800 40px ${family}`).catch(() => []);
  const [W, H] = size(o.paper, o.orientation);
  const canvas = document.createElement("canvas");
  canvas.width = W; canvas.height = H;
  const ctx = canvas.getContext("2d")!;
  fill(ctx, { x: 0, y: 0, w: W, h: H }, "#ffffff");
  ctx.imageSmoothingQuality = "high";
  const at = place(img.width, img.height, W, H, o.fit);
  ctx.drawImage(img, at.x, at.y, at.w, at.h);
  const link = o.link.trim();
  if (link) {
    const p = plate(W, H, o.code, o.corner, !!o.caption.trim()), pad = (p.w - p.code) / 2;
    ctx.save();
    ctx.shadowColor = "rgba(0,0,0,0.3)"; ctx.shadowBlur = p.code * 0.08;
    ctx.fillStyle = "#ffffff"; ctx.beginPath(); ctx.roundRect(p.x, p.y, p.w, p.h, p.code * 0.06); ctx.fill();
    ctx.restore();
    const code = document.createElement("canvas");
    await QRCode.toCanvas(code, link, { width: Math.round(p.code), margin: 2, color: { dark: "#0d1b3d", light: "#ffffff" } });
    ctx.drawImage(code, p.x + pad, p.y + pad, p.code, p.code);
    if (o.caption.trim()) write(ctx, [{ text: o.caption, size: p.code * 0.1, weight: 800, gap: 0 }], { x: p.x + pad, y: p.y + pad + p.code, w: p.code, h: p.h - p.code - pad * 1.5 }, "#0d1b3d", family, "center");
  }
  return canvas.toDataURL("image/png");
}

/** Reads a chosen file (picture, or the first page of a PDF) as a picture. */
export async function openPoster(file: File): Promise<{ src: string; wide: boolean }> {
  if (file.size > 20 * 1024 * 1024) throw new Error("Choose a file under 20 MB.");
  const name = file.name.toLowerCase();
  let src: string;
  if (name.endsWith(".pdf")) {
    const pdf = await import("pdfjs-dist/legacy/build/pdf.mjs");
    pdf.GlobalWorkerOptions.workerSrc = (await import("pdfjs-dist/legacy/build/pdf.worker.min.mjs?url")).default;
    const doc = await pdf.getDocument({ data: new Uint8Array(await file.arrayBuffer()), isEvalSupported: false }).promise;
    const page = await doc.getPage(1);
    const one = page.getViewport({ scale: 1 });
    const viewport = page.getViewport({ scale: Math.min(6, 2480 / Math.max(one.width, one.height)) });
    const canvas = document.createElement("canvas");
    canvas.width = viewport.width; canvas.height = viewport.height;
    await page.render({ canvasContext: canvas.getContext("2d")!, viewport }).promise;
    src = canvas.toDataURL("image/png");
    await doc.destroy();
  } else if (/\.(png|jpe?g|webp)$/.test(name)) {
    src = await new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result));
      reader.onerror = () => reject(new Error("That file could not be read."));
      reader.readAsDataURL(file);
    });
  } else throw new Error("Choose a PNG, JPG, WEBP or PDF poster.");
  const img = await picture(src);
  if (!img?.width) throw new Error("That picture is damaged or is not really a picture.");
  return { src, wide: img.width > img.height };
}
