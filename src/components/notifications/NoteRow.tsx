import { AlertTriangle, BellRing, Clock, History, X } from "lucide-react";
import { useNavigate } from "react-router-dom";
import { useNotifications, type Note } from "../../lib/notifications";
import { cn } from "../../lib/cn";

const LOOK = {
  approval: { icon: Clock, tone: "text-warning-500 bg-warning-50" },
  problem: { icon: AlertTriangle, tone: "text-danger-500 bg-danger-50" },
  reminder: { icon: BellRing, tone: "text-emerald-600 bg-emerald-50" },
  activity: { icon: History, tone: "text-ink-500 bg-ink-100" },
};

/** One notice: press it to go there, or the cross to clear it. */
export function NoteRow({ note, onOpen }: { note: Note; onOpen?: () => void }) {
  const navigate = useNavigate();
  const mark = useNotifications((s) => s.mark);
  const { icon: Icon, tone } = LOOK[note.kind];
  const open = () => { mark([note.id], "read"); onOpen?.(); navigate(note.link); };

  return (
    <li className={cn("flex items-start gap-1 border-b border-ink-100 last:border-0 hover:bg-ink-50", !note.read && "bg-emerald-50/40")}>
      <button type="button" onClick={open} className="flex-1 min-w-0 flex gap-3 p-3 text-left">
        <span className={cn("w-9 h-9 rounded-full flex items-center justify-center shrink-0", tone)}><Icon className="w-4 h-4" /></span>
        <span className="min-w-0 flex-1">
          <span className={cn("block text-body-sm text-ink-900", note.read ? "font-medium" : "font-bold")}>{note.title}{!note.read && <span className="ml-2 inline-block w-2 h-2 rounded-full bg-danger-500" aria-label="unread" />}</span>
          <span className="block text-body-sm text-ink-700 break-words">{note.detail}</span>
          {note.at && !Number.isNaN(Date.parse(note.at)) && <span className="block text-micro text-ink-500 mt-0.5">{new Date(note.at).toLocaleString()}</span>}
        </span>
      </button>
      <button type="button" onClick={() => mark([note.id], "clear")} aria-label={`Clear: ${note.title}`} className="p-2 mt-2 mr-2 rounded-md text-ink-500 hover:bg-ink-100"><X className="w-4 h-4" /></button>
    </li>
  );
}
