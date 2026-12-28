import { CalendarDays, Church, Flag, Gift, Hammer, Moon, PartyPopper, Store, TreePine, UserRound, Wheat, type LucideIcon } from "lucide-react";

const ICONS: [RegExp, LucideIcon][] = [
  [/new year/i, PartyPopper],
  [/eid|maulid/i, Moon],
  [/good friday|easter/i, Church],
  [/christmas/i, TreePine],
  [/boxing/i, Gift],
  [/worker/i, Hammer],
  [/saba/i, Store],
  [/nane|farmer/i, Wheat],
  [/karume|nyerere/i, UserRound],
  [/revolution|union|independence/i, Flag],
];

export const holidayIcon = (name: string): LucideIcon => ICONS.find(([re]) => re.test(name))?.[1] ?? CalendarDays;
