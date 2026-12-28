import { cn } from "../../lib/cn";

export type PillStatus = "success" | "warning" | "danger" | "info" | "primary" | "neutral" | "solid-danger";

export function StatusPill({ status, children, className }: { status: PillStatus; children: React.ReactNode; className?: string }) {
  return (
    <span className={cn("pill", `pill-${status}`, className)}>
      {children}
    </span>
  );
}
