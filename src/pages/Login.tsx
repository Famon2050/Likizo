import { TermsLink } from "../components/ui/TermsLink";
import googleIcon from "../assets/google.svg";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Link, useLocation } from "react-router-dom";
import { Mail, Lock, Eye, EyeOff, Rocket } from "lucide-react";
import { useAuthStore } from "../lib/store";
import { greeting } from "../lib/greeting";
import { IDLE_MINUTES } from "../lib/useIdleSignOut";
import { AuthLayout } from "../components/layout/AuthLayout";

const REMEMBER_KEY = "likizo_remembered_email";
const NAME_KEY = "likizo_remembered_name";

function readRemembered(): string {
  try { return localStorage.getItem(REMEMBER_KEY) ?? ""; } catch { return ""; }
}

function readName(): string {
  try { return localStorage.getItem(NAME_KEY) ?? ""; } catch { return ""; }
}

export function Login() {
  const setUser = useAuthStore((state) => state.setUser);
  const location = useLocation();
  const [wasIdle] = useState(() => {
    try { return sessionStorage.getItem("likizo_idle") === "1"; } catch { return false; }
  });
  useEffect(() => { try { sessionStorage.removeItem("likizo_idle"); } catch { /* storage unavailable */ } }, []);
  const notice = (location.state as { notice?: string } | null)?.notice
    ?? (wasIdle ? `Signed out after ${IDLE_MINUTES} minutes without activity.` : "");

  const [email, setEmail] = useState(readRemembered);
  const [password, setPassword] = useState("");
  const [remember, setRemember] = useState(() => readRemembered() !== "");
  const [showPassword, setShowPassword] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState("");
  const [google, setGoogle] = useState(false);
  const [waiting, setWaiting] = useState(false);

  const [hello] = useState(() => greeting(new Date(), readRemembered() ? readName() : "", Math.random()));

  useEffect(() => { Promise.resolve(invoke<boolean>("google_available")).then((yes) => setGoogle(yes === true)).catch(() => {}); }, []);

  const googleLogin = async () => {
    setError(""); setWaiting(true);
    try { setUser(await invoke("google_sign_in")); }
    catch (err) { setError(String(err)); setWaiting(false); }
  };

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    setIsLoading(true);
    setError("");

    try {
      const user = await invoke<{ user_id: string; full_name: string; role: string; avatar: string | null }>("login", {
        email: email.trim(),
        password,
      });
      try {
        if (remember) {
          localStorage.setItem(REMEMBER_KEY, email.trim());
          localStorage.setItem(NAME_KEY, user.full_name);
        } else {
          localStorage.removeItem(REMEMBER_KEY);
          localStorage.removeItem(NAME_KEY);
        }
      } catch { /* storage unavailable */ }
      // The PublicOnly guard in App.tsx redirects to "/" as soon as the user is set.
      setUser(user);
    } catch (err) {
      setError(String(err));
      setIsLoading(false);
    }
  };

  return (
    <AuthLayout title={hello.title} subtitle={hello.note}>
      <p className="-mt-4 mb-6 text-center text-body-sm text-dark-muted" lang="sw">{hello.swahili}</p>
      {notice && (
        <div className="bg-neon-cyan/10 text-neon-cyan border border-neon-cyan/30 p-3 rounded-lg mb-6 text-body-sm text-center">{notice}</div>
      )}
      {error && (
        <div className="bg-danger-500/10 text-danger-500 border border-danger-500/30 p-3 rounded-lg mb-6 text-body-sm text-center">{error}</div>
      )}

      <form onSubmit={handleLogin} className="space-y-5">
        <div className="relative">
          <Mail className="absolute left-4 top-1/2 -translate-y-1/2 w-5 h-5 text-dark-muted" />
          <input
            type="email"
            placeholder="admin@likizo.co.tz"
            aria-label="Email"
            className="auth-input pl-12"
            value={email}
            onChange={(e) => setEmail(e.target.value)}
            required
            disabled={isLoading}
          />
        </div>

        <div className="relative">
          <Lock className="absolute left-4 top-1/2 -translate-y-1/2 w-5 h-5 text-dark-muted" />
          <input
            type={showPassword ? "text" : "password"}
            placeholder="••••••••"
            aria-label="Password"
            className="auth-input pl-12 pr-12"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            required
            disabled={isLoading}
          />
          <button
            type="button"
            onClick={() => setShowPassword(!showPassword)}
            aria-label={showPassword ? "Hide password" : "Show password"}
            className="absolute right-4 top-1/2 -translate-y-1/2 text-dark-muted hover:text-white transition-colors"
          >
            {showPassword ? <EyeOff className="w-5 h-5" /> : <Eye className="w-5 h-5" />}
          </button>
        </div>

        <div className="flex items-center justify-between pt-2">
          <label className="flex items-center gap-2 cursor-pointer group">
            <input
              type="checkbox"
              checked={remember}
              onChange={(e) => setRemember(e.target.checked)}
              className="w-4 h-4 rounded border-dark-border bg-dark-surface text-neon-cyan focus:ring-neon-cyan"
            />
            <span className="text-body-sm text-dark-muted group-hover:text-white transition-colors">Remember me</span>
          </label>
          <Link to="/forgot" className="text-body-sm text-neon-cyan hover:underline">Forgot password?</Link>
        </div>

        <div className="pt-4">
          <button type="submit" className="auth-btn" disabled={isLoading}>
            {isLoading ? "Signing In..." : <><Rocket className="w-5 h-5" /> Sign In</>}
          </button>
        </div>
        <p className="text-center text-body-sm text-dark-muted"><TermsLink /></p>
      </form>
      {google && (
        <div className="mt-4 space-y-2 text-center">
          <button type="button" aria-label="Sign in with Google" title="Sign in with Google" className={`mx-auto flex h-12 w-12 items-center justify-center rounded-full bg-white transition-transform hover:scale-105 disabled:opacity-60 ${waiting ? "animate-pulse" : ""}`} onClick={googleLogin} disabled={waiting || isLoading}>
            <img src={googleIcon} alt="" className="w-7 h-7" />
          </button>
          {waiting && <p role="status" className="text-body-sm text-dark-muted">Finish signing in in your browser…</p>}
          {waiting && <button type="button" className="text-body-sm text-neon-cyan hover:underline" onClick={() => { invoke("google_cancel").catch(() => {}); }}>Cancel</button>}
        </div>
      )}
    </AuthLayout>
  );
}
