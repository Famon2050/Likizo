import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Link, Outlet, useLocation } from "react-router-dom";
import { useAuthStore } from "../../lib/store";
import { useDriveSync } from "../../lib/useDriveSync";
import { useApprovalSync } from "../../lib/useApprovalSync";
import { usePhoneSync } from "../../lib/usePhoneSync";
import { useBackground } from "../../lib/useBackground";
import { useIdleSignOut } from "../../lib/useIdleSignOut";
import { LifeBuoy } from "lucide-react";
import { hasRecovery, type SetupState } from "../../lib/setup";
import { Sidebar } from "./Sidebar";
import { Topbar } from "./Topbar";
import { Footer } from "./Footer";
import { Daily } from "./Daily";
import { UpdateBanner } from "./UpdateBanner";
import { Tour } from "../Tour";
import { useTour } from "../../lib/tour";

/** Shown while the daily backup is switched on but not working. */
function BackupWarning() {
  const [problem, setProblem] = useState("");
  const { pathname } = useLocation();

  useEffect(() => {
    const load = () => { invoke<{ enabled: boolean; error: string }>("get_auto_backup").then((s) => setProblem(s.enabled ? s.error : "")).catch(console.error); };
    load();
    window.addEventListener("likizo:backup-checked", load);
    return () => window.removeEventListener("likizo:backup-checked", load);
  }, [pathname]);

  if (!problem) return null;
  return (
    <div role="alert" className="mb-5 bg-danger-50 text-danger-500 p-3 rounded-lg flex items-center gap-3 text-body-sm">
      <span className="flex-1">Today's backup was not made. {problem}</span>
      <Link to="/settings?tab=backup" className="font-semibold underline whitespace-nowrap">Fix backups</Link>
    </div>
  );
}

/** Shown until there is a way back into the account. */
function RecoveryReminder() {
  const [missing, setMissing] = useState(false);
  const { pathname } = useLocation();

  useEffect(() => {
    invoke<SetupState>("get_setup_state").then((s) => setMissing(!hasRecovery(s.recovery))).catch(console.error);
  }, [pathname]);

  if (!missing) return null;
  return (
    <div className="mb-5 bg-warning-50 text-warning-500 p-3 rounded-lg flex items-center gap-3 text-body-sm">
      <LifeBuoy className="w-4 h-4 shrink-0" />
      <span className="flex-1">If you forget your password now, there is no way back in.</span>
      <Link to="/profile?tab=recovery" className="font-semibold underline whitespace-nowrap">Set up account recovery</Link>
    </div>
  );
}

export function AppLayout() {
  const setUser = useAuthStore((s) => s.setUser);
  // leave room to scroll the page out from under the tour card
  const touring = useTour((s) => s.step !== null);
  useIdleSignOut(useCallback(() => {
    try { sessionStorage.setItem("likizo_idle", "1"); } catch { /* storage unavailable */ }
    setUser(null);
  }, [setUser]));

  useBackground();
  usePhoneSync();
  useApprovalSync();
  useDriveSync();

  return (
    <div className="flex h-screen w-full p-3 gap-3 overflow-hidden">
      <div className="app-backdrop" aria-hidden />
      <Daily />
      <Tour />
      <Sidebar />
      <div className="flex flex-col flex-1 gap-3 min-w-0">
        <Topbar />
        {/* the glass stays still; only the content inside it scrolls */}
        <main className="glass flex-1 min-h-0 flex flex-col rounded-2xl overflow-hidden">
          <div className={`flex-1 min-h-0 overflow-y-auto p-7 ${touring ? "pb-80" : ""}`}>
            <UpdateBanner />
            <BackupWarning />
            <RecoveryReminder />
            <Outlet />
          </div>
        </main>
        <Footer />
      </div>
    </div>
  );
}
