import type { ReactNode } from "react";
import { AlertCircle, CheckCircle2 } from "lucide-react";
import { Button } from "./Button";

export function LoadError({ message, onRetry }: { message: string; onRetry?: () => void }) {
  return (
    <div role="alert" className="bg-danger-50 text-danger-500 p-3 rounded-lg flex items-center gap-3 text-body-sm">
      <AlertCircle className="w-4 h-4 shrink-0" />
      <span className="flex-1 break-words min-w-0">{message}</span>
      {onRetry && <Button variant="secondary" size="sm" onClick={onRetry}>Try again</Button>}
    </div>
  );
}

export function Notice({ kind, children }: { kind: "ok" | "error"; children: ReactNode }) {
  if (kind === "error") return <LoadError message={String(children)} />;
  return (
    <div role="status" className="bg-success-50 text-success-500 p-3 rounded-lg flex items-start gap-2 text-body-sm">
      <CheckCircle2 className="w-4 h-4 shrink-0 mt-0.5" /> <span className="break-words min-w-0">{children}</span>
    </div>
  );
}

export function Skeleton({ label, blocks = ["h-24", "h-64"] }: { label: string; blocks?: string[] }) {
  return (
    <div role="status" aria-label={label} className="space-y-3">
      {blocks.map((h, i) => <div key={i} className={`card animate-pulse ${h}`} />)}
    </div>
  );
}

export const Empty = ({ children }: { children: ReactNode }) => <p className="p-6 text-center text-body text-ink-500">{children}</p>;
