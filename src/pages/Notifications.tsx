import { useState } from "react";
import { Bell } from "lucide-react";
import { PageHeader } from "../components/ui/PageHeader";
import { Button } from "../components/ui/Button";
import { EmptyState } from "../components/ui/EmptyState";
import { NoteRow } from "../components/notifications/NoteRow";
import { useNotifications, type Note } from "../lib/notifications";
import { cn } from "../lib/cn";

const FILTERS: { id: string; label: string; has: (n: Note) => boolean }[] = [
  { id: "all", label: "All", has: () => true },
  { id: "approval", label: "Needs action", has: (n) => n.kind === "approval" },
  { id: "problem", label: "Problems", has: (n) => n.kind === "problem" },
  { id: "reminder", label: "Reminders", has: (n) => n.kind === "reminder" },
  { id: "activity", label: "Activity", has: (n) => n.kind === "activity" },
];

export function Notifications() {
  const { notes, error, mark, restore } = useNotifications();
  const [filter, setFilter] = useState(FILTERS[0]);
  const shown = notes.filter(filter.has);

  return (
    <div className="space-y-5 max-w-3xl">
      <div className="flex justify-between items-center gap-4 flex-wrap">
        <PageHeader title="Notifications" subtitle="Updates as things change. Clearing tidies this list only; your records stay." />
        <div className="flex gap-2">
          <Button variant="secondary" size="sm" disabled={!shown.some((n) => !n.read)} onClick={() => mark(shown.filter((n) => !n.read).map((n) => n.id), "read")}>Mark as read</Button>
          <Button variant="secondary" size="sm" disabled={!shown.length} onClick={() => mark(shown.map((n) => n.id), "clear")}>{filter.id === "all" ? "Clear all" : "Clear these"}</Button>
          <Button variant="secondary" size="sm" onClick={restore}>Restore cleared</Button>
        </div>
      </div>
      {error && <p role="alert" className="text-body-sm text-danger-500">{error}</p>}
      <div className="flex gap-2 flex-wrap" role="group" aria-label="Show">
        {FILTERS.map((f) => (
          <button key={f.id} type="button" aria-pressed={filter.id === f.id} onClick={() => setFilter(f)} className={cn("h-9 px-3 rounded-full border text-body-sm font-medium", filter.id === f.id ? "bg-brand-primary text-white border-transparent" : "border-ink-200 text-ink-700 hover:bg-ink-100")}>
            {f.label} {notes.filter(f.has).length}
          </button>
        ))}
      </div>
      <div className="card p-0 overflow-hidden">
        {shown.length === 0
          ? <EmptyState icon={<Bell className="w-12 h-12" />} title="Nothing here" description="New items appear on their own." />
          : <ul>{shown.map((n) => <NoteRow key={n.id} note={n} />)}</ul>}
      </div>
    </div>
  );
}
