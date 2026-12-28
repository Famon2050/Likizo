import { ReactNode } from "react";

export function EmptyState({ icon, title, description, action }: { icon: ReactNode; title: string; description: string; action?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center p-12 text-center">
      <div className="text-ink-300 dark:text-ink-500 mb-4">{icon}</div>
      <h3 className="text-h3 text-ink-900 dark:text-dark-text mb-1">{title}</h3>
      <p className="text-body text-ink-500 dark:text-ink-300 max-w-md mb-6">{description}</p>
      {action}
    </div>
  );
}
