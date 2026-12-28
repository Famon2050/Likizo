/** The guided tour: which step is showing, remembered so that signing out does not lose the place. */
import { create } from "zustand";
import type { ReadyId } from "./readiness";

export interface TourStep { title: string; body: string; path: string; check?: ReadyId; }

export const STEPS: TourStep[] = [
  { title: "Welcome to Likizo", path: "/", body: "This short tour gets your workspace ready. Each step opens the right page, and you can work on it while the tour stays open. The menu on the left is how you move around." },
  { title: "Your organisation", path: "/settings?tab=general", check: "organisation", body: "Check the name, add your logo and contact details, then press Save. They appear on emails and reports." },
  { title: "Leave rules", path: "/settings?tab=leave", check: "leave", body: "Set how many days each leave type gives and how it builds up. If the list is empty, add the standard types from Starter data." },
  { title: "Public holidays", path: "/holidays", check: "holidays", body: "Holidays are not counted as leave days. Check this year's list, especially dates that depend on the moon." },
  { title: "Add your people", path: "/import", check: "people", body: "Choose your Excel or CSV staff list. Likizo cleans it, shows what it will add, and saves nothing until you confirm." },
  { title: "Notifications", path: "/messages", check: "messages", body: "Optional: connect your email (and SMS if you use it) so people hear about their leave." },
  { title: "Protect your records", path: "/settings?tab=backup", check: "backup", body: "Make a backup now and keep a copy off this computer. Remember its passphrase: nobody can recover it for you." },
  { title: "Daily work", path: "/applications", body: "Register a request under Applications, decide it, and confirm returns under Absence. Reports and Analytics give you the numbers." },
];

const KEY = "likizo_tour";
const remember = (v: string) => { try { localStorage.setItem(KEY, v); } catch { /* storage unavailable */ } };

function read(): number | null {
  try {
    const v = localStorage.getItem(KEY);
    if (v === null || v === "done") return null;
    const n = Number(v);
    return Number.isInteger(n) && n >= 0 && n < STEPS.length ? n : 0;
  } catch {
    return null;
  }
}

export const useTour = create<{ step: number | null; go: (step: number) => void; close: () => void }>((set) => ({
  step: read(),
  go: (step) => { remember(String(step)); set({ step }); },
  close: () => { remember("done"); set({ step: null }); },
}));
