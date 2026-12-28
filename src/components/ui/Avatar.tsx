import { useRef } from "react";
import { Camera } from "lucide-react";
import { shrinkImage } from "../../lib/image";

export const initials = (name: string) => name.split(" ").map((n) => n[0]).join("").slice(0, 2).toUpperCase();

/** A round photo that opens the file picker when pressed. */
export function PhotoButton({ src, name, onPick, onError }: { src: string | null | undefined; name: string; onPick: (dataUrl: string) => void; onError: (message: string) => void }) {
  const input = useRef<HTMLInputElement>(null);
  return (
    <>
      <button type="button" aria-label={`Change photo of ${name}`} onClick={() => input.current?.click()}
        className="group relative w-20 h-20 shrink-0 rounded-full overflow-hidden bg-emerald-50 text-emerald-500 flex items-center justify-center text-h2 font-bold border border-ink-200">
        {src ? <img src={src} alt="" className="w-full h-full object-cover" /> : <span aria-hidden>{initials(name)}</span>}
        <span className="absolute inset-0 bg-black/55 text-white flex items-center justify-center opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100"><Camera className="w-5 h-5" /></span>
      </button>
      <input ref={input} type="file" accept="image/png,image/jpeg,image/webp" className="hidden"
        onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = "";
          if (file) shrinkImage(file, 256, "image/jpeg").then(onPick).catch((err) => onError(String(err)));
        }} />
    </>
  );
}
