import { initials } from "./Avatar";

/** A small round photo, or initials. Decoration only: the name is always written beside it. */
export function Face({ name, photo, className = "w-9 h-9 text-body-sm" }: { name: string; photo?: string | null; className?: string }) {
  return (
    <span aria-hidden className={`${className} shrink-0 rounded-full overflow-hidden bg-emerald-50 text-emerald-500 font-bold flex items-center justify-center`}>
      {photo ? <img src={photo} alt="" className="w-full h-full object-cover" /> : initials(name)}
    </span>
  );
}
