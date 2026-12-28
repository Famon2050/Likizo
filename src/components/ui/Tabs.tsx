import * as RTabs from "@radix-ui/react-tabs";
import type { ReactNode } from "react";

/** Arrow keys move between tabs. */
export function Tabs({ tabs, value, onChange }: { tabs: { id: string; label: string; content: ReactNode }[]; value?: string; onChange?: (id: string) => void }) {
  return (
    <RTabs.Root value={value} onValueChange={onChange} defaultValue={value === undefined ? tabs[0]?.id : undefined}>
      <RTabs.List className="flex gap-1 border-b border-ink-200">
        {tabs.map((t) => (
          <RTabs.Trigger key={t.id} value={t.id} className="px-4 py-2 text-body font-medium text-ink-500 border-b-2 border-transparent data-[state=active]:border-emerald-500 data-[state=active]:text-emerald-500">
            {t.label}
          </RTabs.Trigger>
        ))}
      </RTabs.List>
      {tabs.map((t) => <RTabs.Content key={t.id} value={t.id} className="pt-4">{t.content}</RTabs.Content>)}
    </RTabs.Root>
  );
}
