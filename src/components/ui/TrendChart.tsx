import { Area, AreaChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from "recharts";

export interface TrendPoint { label: string; value: number; }

/** Single-series area chart in the theme's accent colour. */
export function TrendChart({ data, name, height = 220 }: { data: TrendPoint[]; name: string; height?: number }) {
  const axis = { fill: "var(--color-ink-500)", fontSize: 12 };
  return (
    <div role="img" aria-label={`${name}: ${data.map((d) => `${d.label} ${d.value}`).join(", ")}`} style={{ height }}>
      <ResponsiveContainer width="100%" height="100%">
        <AreaChart data={data} margin={{ top: 8, right: 8, bottom: 0, left: -24 }}>
          <CartesianGrid vertical={false} stroke="var(--color-ink-200)" />
          <XAxis dataKey="label" tickLine={false} axisLine={false} tick={axis} />
          <YAxis allowDecimals={false} tickLine={false} axisLine={false} tick={axis} />
          <Tooltip contentStyle={{ background: "var(--glass-solid)", border: "1px solid var(--color-ink-200)", borderRadius: 8 }} />
          <Area type="monotone" dataKey="value" name={name} stroke="var(--color-emerald-500)" strokeWidth={2} fill="var(--color-emerald-500)" fillOpacity={0.18} isAnimationActive={false} />
        </AreaChart>
      </ResponsiveContainer>
    </div>
  );
}
