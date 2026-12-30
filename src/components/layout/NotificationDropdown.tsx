import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Bell, X } from "lucide-react";
import { useNavigate } from "react-router-dom";
import { useLiveNotifications, useNotifications } from "../../lib/notifications";
import { NoteRow } from "../notifications/NoteRow";

const SHOWN = 6;
const TOAST_MS = 7_000;

export function NotificationDropdown() {
  const [isOpen, setIsOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const navigate = useNavigate();
  useLiveNotifications();
  const { notes, arrived, mark, dismissArrived } = useNotifications();
  const unread = notes.filter((n) => !n.read && n.kind !== "activity").length;

  useEffect(() => {
    const outside = (e: MouseEvent) => { if (box.current && !box.current.contains(e.target as Node)) setIsOpen(false); };
    const escape = (e: KeyboardEvent) => { if (e.key === "Escape") setIsOpen(false); };
    document.addEventListener("mousedown", outside);
    document.addEventListener("keydown", escape);
    return () => { document.removeEventListener("mousedown", outside); document.removeEventListener("keydown", escape); };
  }, []);

  useEffect(() => {
    if (!arrived.length) return;
    const timer = setTimeout(dismissArrived, TOAST_MS);
    return () => clearTimeout(timer);
  }, [arrived, dismissArrived]);

  const all = () => { setIsOpen(false); navigate("/notifications"); };

  return (
    <div className="relative" ref={box}>
      <button onClick={() => setIsOpen(!isOpen)} aria-label={unread ? `Notifications, ${unread} unread` : "Notifications"} aria-expanded={isOpen} className="relative p-2 text-ink-500 hover:bg-ink-50 rounded-full transition-colors">
        <Bell className="w-5 h-5" />
        {unread > 0 && <span className="absolute -top-0.5 -right-0.5 min-w-[18px] h-[18px] px-1 bg-danger-500 text-white text-[10px] font-bold rounded-full flex items-center justify-center border-2 border-white">{unread > 99 ? "99+" : unread}</span>}
      </button>

      {isOpen && (
        <div className="absolute right-0 mt-2 w-96 bg-white border border-ink-200 rounded-xl shadow-e3 z-50 overflow-hidden">
          <div className="p-3 border-b border-ink-200 bg-ink-50 flex justify-between items-center gap-3">
            <span className="text-label font-semibold text-ink-900">Notifications</span>
            <span className="flex gap-3">
              <button type="button" onClick={() => mark(notes.filter((n) => !n.read).map((n) => n.id), "read")} className="text-micro underline text-ink-700">Mark all read</button>
              <button type="button" onClick={() => mark(notes.map((n) => n.id), "clear")} className="text-micro underline text-ink-700">Clear all</button>
            </span>
          </div>
          {notes.length === 0
            ? <p className="p-6 text-center text-body-sm text-ink-500">You're all caught up.</p>
            : <ul className="max-h-96 overflow-y-auto">{notes.slice(0, SHOWN).map((n) => <NoteRow key={n.id} note={n} onOpen={() => setIsOpen(false)} />)}</ul>}
          <button type="button" onClick={all} className="w-full p-3 border-t border-ink-200 text-body-sm font-semibold text-ink-900 hover:bg-ink-50">See all notifications</button>
        </div>
      )}

      {/* outside the top bar, whose glass would otherwise hold a fixed box inside itself */}
      {!isOpen && arrived.length > 0 && createPortal(
        <div role="status" className="fixed right-6 bottom-16 z-[60] w-80 bg-white border border-ink-200 rounded-xl shadow-e3 p-3 flex gap-2 items-start">
          <button type="button" onClick={() => { dismissArrived(); all(); }} className="flex-1 text-left">
            <span className="block text-body-sm font-bold text-ink-900">{arrived.length === 1 ? arrived[0].title : `${arrived.length} new notifications`}</span>
            <span className="block text-body-sm text-ink-700">{arrived.length === 1 ? arrived[0].detail : "Press to see them."}</span>
          </button>
          <button type="button" onClick={dismissArrived} aria-label="Close" className="p-1 text-ink-500"><X className="w-4 h-4" /></button>
        </div>, document.body
      )}
    </div>
  );
}
