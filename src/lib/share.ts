import { invoke } from "@tauri-apps/api/core";

export interface Shown { name: string; data: string; }
export interface Letter { to: string[]; subject: string; message: string; }

export const bytes = (base64: string) => Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));

/** PDF files can carry a JPEG, so the organisation logo is redrawn on white. */
export async function logoJpeg(): Promise<string | null> {
  const rows = await invoke<{ key: string; value: string }[]>("get_settings").catch(() => []);
  const src = rows.find((r) => r.key === "org_logo")?.value;
  if (!src) return null;
  return new Promise((resolve) => {
    const img = new Image();
    img.onerror = () => resolve(null);
    img.onload = () => {
      const canvas = document.createElement("canvas");
      canvas.width = img.width; canvas.height = img.height;
      const ctx = canvas.getContext("2d");
      if (!ctx) return resolve(null);
      ctx.fillStyle = "#fff";
      ctx.fillRect(0, 0, img.width, img.height);
      ctx.drawImage(img, 0, 0);
      resolve(canvas.toDataURL("image/jpeg", 0.9));
    };
    img.src = src;
  });
}
