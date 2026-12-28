import type { ReactNode } from "react";
import { Area, AreaChart, ResponsiveContainer } from "recharts";

interface Props {
  icon: ReactNode;
  label: string;
  value: number | string;
  tone: string;
  /** One short line comparing with last month. */
  note?: string;
  /** Recent monthly values, oldest first, drawn as a small line. */
  trend?: number[];
  onClick?: () => void;
}

export function StatCard({ icon, label, value, tone, note, trend, onClick }: Props) {
  const Tag = onClick ? "button" : "div";
  return (
    <Tag onClick={onClick} className="card px-4 py-3 flex flex-col gap-1 text-left min-w-0">
      <div className="flex items-center gap-2 min-w-0">
        <div className={`p-1.5 rounded-full shrink-0 ${tone}`}>{icon}</div>
        <p className="text-label text-ink-500 font-medium truncate">{label}</p>
      </div>
      <div className="flex items-end justify-between gap-2">
        <p className="text-h1 font-bold text-ink-900 tnum">{value}</p>
        {trend && (
          <div className="w-20 h-8 shrink-0 text-emerald-500" aria-hidden>
            <ResponsiveContainer width="100%" height="100%">
              <AreaChart data={trend.map((v, i) => ({ i, v }))} margin={{ top: 2, right: 0, bottom: 2, left: 0 }}>
                <Area type="monotone" dataKey="v" stroke="currentColor" strokeWidth={2} fill="currentColor" fillOpacity={0.15} isAnimationActive={false} />
              </AreaChart>
            </ResponsiveContainer>
          </div>
        )}
      </div>
      {note && <p className="text-micro text-ink-500 truncate">{note}</p>}
    </Tag>
  );
}
