/** Leave types as large choices, each showing what this person has left. */
export function LeaveTiles({ types, value, onChange, balances }: {
  types: { id: string; name: string }[]; value: string; onChange: (id: string) => void; balances: Record<string, number> | null;
}) {
  return (
    <fieldset>
      <legend className="text-label font-medium text-ink-700 mb-1.5">Leave type</legend>
      {types.length === 0 && <p className="text-body-sm text-ink-500">No leave types yet. Add them in Settings.</p>}
      <div className="grid grid-cols-3 gap-2">
        {types.map((t) => (
          <label key={t.id} className={`cursor-pointer rounded-xl border px-3 py-2 has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-emerald-500 ${value === t.id ? "border-emerald-500 bg-emerald-50" : "border-ink-200 hover:bg-ink-50"}`}>
            <input type="radio" name="leave-type" className="sr-only" checked={value === t.id} onChange={() => onChange(t.id)} />
            <span className="block truncate text-body font-semibold text-ink-900">{t.name}</span>
            <span className="block text-micro text-ink-500">{balances ? `${balances[t.id] ?? 0} days left` : "\u00a0"}</span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}
