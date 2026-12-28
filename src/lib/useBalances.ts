import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

/** One person's days left by leave type, or null while unknown. */
export function useBalances(employeeId: string): Record<string, number> | null {
  const [found, setFound] = useState<{ id: string; values: Record<string, number> } | null>(null);
  useEffect(() => {
    if (!employeeId) return;
    let live = true;
    // the form still works without this, so a failure only leaves the figures out
    invoke<{ balances?: { leave_type_id: string; balance: number }[] }>("get_employee_profile", { id: employeeId })
      .then((p) => { if (live && p?.balances) setFound({ id: employeeId, values: Object.fromEntries(p.balances.map((b) => [b.leave_type_id, b.balance])) }); })
      .catch(() => {});
    return () => { live = false; };
  }, [employeeId]);
  return found && found.id === employeeId ? found.values : null;
}
