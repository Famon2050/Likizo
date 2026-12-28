import QRCode from "qrcode";

const INK = "#1d3e8f";

function canvas(width: number, height: number) {
  const c = document.createElement("canvas");
  c.width = width; c.height = height;
  const ctx = c.getContext("2d")!;
  ctx.textAlign = "center";
  return { c, ctx };
}

/** Shrinks the type until the words fit. */
function fitted(ctx: CanvasRenderingContext2D, text: string, x: number, y: number, max: number, size: number, weight = 700) {
  let s = size;
  do { ctx.font = `${weight} ${s}px system-ui, sans-serif`; s -= 2; } while (ctx.measureText(text).width > max && s > 14);
  ctx.fillText(text, x, y);
}

function backdrop(ctx: CanvasRenderingContext2D, w: number, h: number) {
  const g = ctx.createLinearGradient(0, 0, w, h);
  g.addColorStop(0, INK);
  g.addColorStop(1, "#0f8a7a");
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, w, h);
  ctx.fillStyle = "rgba(255,255,255,0.08)";
  for (const [x, y, r] of [[w * 0.9, h * 0.15, h * 0.55], [w * 0.08, h * 0.95, h * 0.45]]) {
    ctx.beginPath(); ctx.arc(x, y, r, 0, Math.PI * 2); ctx.fill();
  }
}

/** The banner to set as the form's header picture (Google asks for 1600 by 400). */
export function headerPicture(organisation: string): string {
  const { c, ctx } = canvas(1600, 400);
  backdrop(ctx, 1600, 400);
  ctx.fillStyle = "#fff";
  fitted(ctx, organisation || "Our organisation", 800, 185, 1400, 84);
  fitted(ctx, "Leave request  •  Ombi la likizo", 800, 275, 1400, 48, 400);
  return c.toDataURL("image/png");
}

/** An A4 poster for the office wall: scan to ask for leave. */
export async function poster(organisation: string, link: string): Promise<string> {
  const { c, ctx } = canvas(1240, 1754);
  ctx.fillStyle = "#fff";
  ctx.fillRect(0, 0, 1240, 1754);
  ctx.save(); backdrop(ctx, 1240, 520); ctx.restore();
  ctx.fillStyle = "#fff";
  fitted(ctx, organisation || "Our organisation", 620, 210, 1080, 68);
  fitted(ctx, "Need leave?", 620, 360, 1080, 128);
  fitted(ctx, "Scan the code and ask from your phone", 620, 450, 1080, 44, 400);
  const code = document.createElement("canvas");
  await QRCode.toCanvas(code, link, { width: 720, margin: 1, color: { dark: "#0d1b3d", light: "#ffffff" } });
  ctx.drawImage(code, 260, 640, 720, 720);
  ctx.fillStyle = "#0d1b3d";
  fitted(ctx, "1. Open your camera   2. Point it at the code   3. Fill in and send", 620, 1470, 1120, 38, 600);
  fitted(ctx, link, 620, 1570, 1120, 30, 400);
  fitted(ctx, "Leave is not approved until HR confirms it.", 620, 1660, 1120, 30, 400);
  return c.toDataURL("image/png");
}
