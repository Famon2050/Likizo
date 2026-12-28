import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Shield } from "lucide-react";
import { EmptyState } from "../components/ui/EmptyState";
import { PageHeader } from "../components/ui/PageHeader";
import { Button } from "../components/ui/Button";

interface AuditLog { id: string; action: string; entity: string; details: string; created_at: string; }

export function Audit() {
  const [logs, setLogs] = useState<AuditLog[]>([]);
  const [isLoading, setIsLoading] = useState(true);

  const [everything, setEverything] = useState(false);
  const [error, setError] = useState("");

  const load = useCallback(() => {
    invoke<AuditLog[]>("get_audit_logs", { all: everything }).then(setLogs).catch((e) => setError(String(e))).finally(() => setIsLoading(false));
  }, [everything]);
  useEffect(load, [load]);
  const clear = () => invoke("clear_list", { list: "audit" }).then(load).catch((e) => setError(String(e)));

  return (
    <div className="h-full flex flex-col space-y-6">
      <div className="flex justify-between items-center gap-4 flex-wrap">
        <PageHeader title="Audit Trail" subtitle={everything ? "Every action ever recorded. Entries cannot be changed or deleted." : "The last 7 days. Clearing only tidies this view; nothing is deleted."} />
        <div className="flex gap-2">
          <Button variant="secondary" size="sm" aria-pressed={everything} onClick={() => setEverything(!everything)}>{everything ? "Show recent only" : "View all entries"}</Button>
          {!everything && <Button variant="secondary" size="sm" disabled={logs.length === 0} onClick={clear}>Clear list</Button>}
        </div>
      </div>
      {error && <p role="alert" className="text-body-sm text-danger-500">{error}</p>}

      <div className="flex-1 card p-0 overflow-hidden flex flex-col">
        <div className="flex-1 overflow-auto">
          {isLoading ? (
            <div className="p-12 text-center text-ink-500">Loading logs...</div>
          ) : logs.length === 0 ? (
            <EmptyState icon={<Shield className="w-12 h-12" />} title={everything ? "No audit entries" : "Nothing recent"} description={everything ? "Actions performed in the system will appear here." : "Older entries are under View all entries."} />
          ) : (
            <table className="w-full text-left border-collapse">
              <thead className="bg-ink-50 dark:bg-dark-canvas sticky top-0 z-10">
                <tr>
                  <th className="px-6 py-3 text-label font-medium text-ink-700 dark:text-ink-300 border-b border-ink-200 dark:border-dark-line">Timestamp</th>
                  <th className="px-6 py-3 text-label font-medium text-ink-700 dark:text-ink-300 border-b border-ink-200 dark:border-dark-line">Action</th>
                  <th className="px-6 py-3 text-label font-medium text-ink-700 dark:text-ink-300 border-b border-ink-200 dark:border-dark-line">Details</th>
                </tr>
              </thead>
              <tbody>
                {logs.map(log => (
                  <tr key={log.id} className="border-b border-ink-100 dark:border-dark-line last:border-0 hover:bg-ink-50/50 dark:hover:bg-dark-canvas transition-colors">
                    <td className="px-6 py-3 text-body font-mono text-ink-500">{new Date(log.created_at).toLocaleString()}</td>
                    <td className="px-6 py-3 text-body font-medium text-ink-900 dark:text-dark-text">{log.action}</td>
                    <td className="px-6 py-3 text-body text-ink-700 dark:text-ink-300">{log.details}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>
    </div>
  );
}
