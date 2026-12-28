/** Labelled horizontal bars in the theme's accent colour. The value is always written out. */
export function BarList({ items, unit, empty = "Nothing to show yet." }: { items: { label: string; value: number }[]; unit: string; empty?: string }) {
  const max = Math.max(0, ...items.map((i) => i.value));
  if (max === 0) return <p className="py-4 text-center text-body-sm text-ink-500">{empty}</p>;
  return (
    <ul className="space-y-2">
      {items.map((i) => (
        <li key={i.label} className="grid grid-cols-[8rem_1fr_4.5rem] items-center gap-3 text-body-sm">
          <span className="truncate text-ink-700" title={i.label}>{i.label}</span>
          <span aria-hidden className="h-2 rounded-full bg-ink-100 overflow-hidden"><span className="block h-full rounded-full bg-emerald-500" style={{ width: `${(i.value / max) * 100}%` }} /></span>
          <span className="text-right tnum text-ink-900">{Math.round(i.value * 10) / 10} <span className="text-ink-500">{i.value === 1 ? unit.replace(/s$/, "") : unit}</span></span>
        </li>
      ))}
    </ul>
  );
}
