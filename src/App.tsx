import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { createBrowserRouter, RouterProvider, Outlet, Navigate } from "react-router-dom";
import { useAuthStore } from "./lib/store";
import { AppLayout } from "./components/layout/AppLayout";
import { Dashboard } from "./pages/Dashboard";
import { Posters } from "./pages/Posters";
import { Gallery } from "./pages/Gallery";
import { SetupWizard } from "./pages/SetupWizard";
import { ForgotPassword } from "./pages/ForgotPassword";
import type { SetupState } from "./lib/setup";
import { Login } from "./pages/Login";
import { Employees } from "./pages/Employees";
import { EmployeeProfile } from "./pages/EmployeeProfile";
import { Intake } from "./pages/Intake";
import { Applications } from "./pages/Applications";
import { ApplicationDetail } from "./pages/ApplicationDetail";
import { RegisterApplication } from "./pages/RegisterApplication";
import { Calendar } from "./pages/Calendar";
import { Holidays } from "./pages/Holidays";
import { Absence } from "./pages/Absence";
import { Balances } from "./pages/Balances";
import { Settings } from "./pages/Settings";
import { Audit } from "./pages/Audit";
import { Notifications } from "./pages/Notifications";
import { Profile } from "./pages/Profile";
import { Import } from "./pages/Import";
import { Reports } from "./pages/Reports";
import { Analytics } from "./pages/Analytics";
import { Messages } from "./pages/Messages";
import { MessageSuite } from "./pages/MessageSuite";
import { RestoreAtStart } from "./components/RestoreAtStart";
import { applyTheme } from "./lib/themes";
import "./lib/prefs";
import appIcon from "./assets/app-icon.webp";
import splashArt from "./assets/bg/dark.webp";

/** Long enough to be seen, short enough not to be in the way. */
const SPLASH_MS = 1200;

/** Asks the backend once whether a workspace already exists. */
function useSetupStatus() {
  const isSetup = useAuthStore((s) => s.isSetup);
  const setIsSetup = useAuthStore((s) => s.setIsSetup);
  const [error, setError] = useState("");

  useEffect(() => {
    if (isSetup !== null) return;
    let cancelled = false;
    invoke<boolean>("is_setup_complete")
      .then((res) => { if (!cancelled) setIsSetup(res); })
      .catch((err) => { console.error(err); if (!cancelled) setError(String(err)); });
    return () => { cancelled = true; };
  }, [isSetup, setIsSetup]);

  return { isSetup, error };
}

function Splash() {
  return (
    <div role="status" className="fixed inset-0 z-[100] flex flex-col items-center justify-center text-white" style={{ background: `linear-gradient(rgb(5 9 28 / 0.55), rgb(5 9 28 / 0.75)), url(${splashArt}) center / cover` }}>
      <img src={appIcon} alt="" className="w-36 h-36" />
      <p className="mt-5 text-display font-extrabold tracking-tight">Likizo</p>
      <p className="text-body-lg text-white/80">Leave and absence, on your own computer</p>
      <div className="mt-8 h-1 w-56 rounded-full bg-white/20 overflow-hidden">
        <div className="h-full origin-left bg-white" style={{ animation: `splash-progress ${SPLASH_MS}ms ease-out both` }} />
      </div>
      <p className="mt-3 text-body-sm text-white/70">Opening your encrypted records</p>
    </div>
  );
}

function DbError({ message }: { message: string }) {
  const [restoring, setRestoring] = useState(false);
  const [unopened, setUnopened] = useState(false);
  // offer a restore only when it is the database itself that will not open
  useEffect(() => { invoke<string | null>("get_startup_state").then((r) => setUnopened(Boolean(r))).catch(console.error); }, []);
  return (
    <div className="min-h-screen bg-ink-50 dark:bg-dark-bg flex flex-col items-center justify-center p-8">
      <div className="bg-danger-50 border border-danger-200 p-6 rounded-2xl max-w-md text-center">
        <h2 className="text-h2 font-bold text-danger-500 mb-2">Database Error</h2>
        <p className="text-body-sm text-ink-700 dark:text-dark-text break-words">{message}</p>
        <button
          onClick={() => window.location.reload()}
          className="mt-4 h-9 px-4 rounded-md border border-danger-500 text-danger-500 text-body-sm font-medium hover:bg-danger-100"
        >
          Retry
        </button>
        {unopened && (
          <p className="mt-4 text-body-sm text-ink-700 dark:text-dark-text">
            Have a backup?{" "}
            <button onClick={() => setRestoring(true)} className="font-semibold underline">Restore it</button>. The database that will not open is kept, not deleted.
          </p>
        )}
      </div>
      {restoring && <RestoreAtStart onClose={() => setRestoring(false)} />}
    </div>
  );
}

/** Asks once per sign-in whether all setup steps are done. */
function useSetupDone() {
  const user = useAuthStore((s) => s.user);
  const setupDone = useAuthStore((s) => s.setupDone);
  const setSetupDone = useAuthStore((s) => s.setSetupDone);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!user || setupDone !== null) return;
    invoke<SetupState>("get_setup_state")
      .then((s) => setSetupDone(s.complete))
      .catch((err) => setError(String(err)));
  }, [user, setupDone, setSetupDone]);

  return { setupDone, error };
}

/** Protects the app: an account exists, is signed in and has finished setup. */
function AuthGuard() {
  const user = useAuthStore((s) => s.user);
  const { isSetup, error } = useSetupStatus();
  const done = useSetupDone();

  if (error || done.error) return <DbError message={error || done.error} />;
  if (isSetup === null) return <Splash />;
  if (!user) return <Navigate to={isSetup ? "/login" : "/setup"} replace />;
  if (done.setupDone === null) return <Splash />;
  return done.setupDone ? <Outlet /> : <Navigate to="/setup" replace />;
}

/** Sign-in and forgot-password, for an existing account that is signed out. */
function PublicOnly({ children }: { children: ReactNode }) {
  const user = useAuthStore((s) => s.user);
  const { isSetup, error } = useSetupStatus();

  if (error) return <DbError message={error} />;
  if (isSetup === null) return <Splash />;
  if (user) return <Navigate to="/" replace />;
  if (!isSetup) return <Navigate to="/setup" replace />;
  return <>{children}</>;
}

/** The wizard runs before the account exists and, signed in, until the last step. */
function SetupRoute() {
  const user = useAuthStore((s) => s.user);
  const setupDone = useAuthStore((s) => s.setupDone);
  const { isSetup, error } = useSetupStatus();

  if (error) return <DbError message={error} />;
  if (isSetup === null) return <Splash />;
  if (isSetup && !user) return <Navigate to="/login" replace />;
  if (setupDone) return <Navigate to="/" replace />;
  return <SetupWizard />;
}

const router = createBrowserRouter([
  { path: "/login", element: <PublicOnly><Login /></PublicOnly> },
  { path: "/forgot", element: <PublicOnly><ForgotPassword /></PublicOnly> },
  { path: "/setup", element: <SetupRoute /> },
  {
    element: <AuthGuard />,
    children: [
      {
        path: "/",
        element: <AppLayout />,
        children: [
          { index: true, element: <Dashboard /> },
          { path: "employees", element: <Employees /> },
          { path: "employees/:id", element: <EmployeeProfile /> },
          { path: "intake", element: <Intake /> },
          { path: "applications", element: <Applications /> },
          { path: "applications/register", element: <RegisterApplication /> },
          { path: "applications/:id", element: <ApplicationDetail /> },
          { path: "calendar", element: <Calendar /> },
          { path: "holidays", element: <Holidays /> },
          { path: "absence", element: <Absence /> },
          { path: "balances", element: <Balances /> },
          { path: "messages", element: <Messages /> },
          { path: "messages/:suite", element: <MessageSuite /> },
          { path: "emails", element: <Navigate to="/messages" replace /> },
          { path: "reports", element: <Reports /> },
          { path: "posters", element: <Posters /> },
          { path: "analytics", element: <Analytics /> },
          { path: "import", element: <Import /> },
          { path: "audit", element: <Audit /> },
          { path: "notifications", element: <Notifications /> },
          { path: "profile", element: <Profile /> },
          { path: "settings", element: <Settings /> },
          ...(import.meta.env.DEV ? [{ path: "gallery", element: <Gallery /> }] : []),
        ],
      },
    ],
  },
  { path: "*", element: <Navigate to="/" replace /> },
]);

export default function App() {
  const theme = useAuthStore((s) => s.theme);
  useEffect(() => {
    applyTheme(theme);
  }, [theme]);

  const [starting, setStarting] = useState(true);
  useEffect(() => {
    const timer = setTimeout(() => setStarting(false), SPLASH_MS);
    return () => clearTimeout(timer);
  }, []);

  return (
    <>
      <RouterProvider router={router} />
      {starting && <Splash />}
    </>
  );
}
