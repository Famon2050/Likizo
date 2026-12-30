import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import { useLocation } from "react-router-dom";

export interface Note { id: string; kind: "approval" | "problem" | "reminder" | "activity"; title: string; detail: string; link: string; at: string; read: boolean; }

interface State {
  notes: Note[];
  /** Notices that appeared while Likizo was open, shown briefly in the corner. */
  arrived: Note[];
  error: string;
  refresh: () => Promise<void>;
  mark: (ids: string[], action: "read" | "clear") => Promise<void>;
  restore: () => Promise<void>;
  dismissArrived: () => void;
}

let seen: Set<string> | null = null;

export const useNotifications = create<State>((set, get) => ({
  notes: [], arrived: [], error: "",
  refresh: async () => {
    try {
      const found = await invoke<Note[]>("get_notifications");
      const notes = Array.isArray(found) ? found : [];
      const fresh = seen ? notes.filter((n) => !seen!.has(n.id) && !n.read && (n.kind === "approval" || n.kind === "problem")) : [];
      seen = new Set([...(seen ?? []), ...notes.map((n) => n.id)]);
      set(fresh.length ? { notes, arrived: fresh, error: "" } : { notes, error: "" });
    } catch (e) { set({ error: String(e) }); }
  },
  mark: async (ids, action) => {
    if (!ids.length) return;
    try { await invoke("mark_notifications", { ids, action }); } catch (e) { set({ error: String(e) }); }
    set((s) => ({ arrived: s.arrived.filter((n) => !ids.includes(n.id)) }));
    await get().refresh();
  },
  restore: async () => {
    try { await invoke("restore_notifications"); } catch (e) { set({ error: String(e) }); }
    await get().refresh();
  },
  dismissArrived: () => set({ arrived: [] }),
}));

const EVERY = 5_000;

/** Keeps the list current: every few seconds, on moving to another page and on returning to the window. */
export function useLiveNotifications() {
  const refresh = useNotifications((s) => s.refresh);
  const { pathname } = useLocation();
  useEffect(() => { refresh(); }, [refresh, pathname]);
  useEffect(() => {
    const timer = setInterval(refresh, EVERY);
    window.addEventListener("focus", refresh);
    return () => { clearInterval(timer); window.removeEventListener("focus", refresh); };
  }, [refresh]);
}
