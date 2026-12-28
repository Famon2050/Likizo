import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useNavigate } from "react-router-dom";
import { AuthLayout } from "../components/layout/AuthLayout";

interface Options { emailHint: string | null; printedCode: boolean; question: string | null; }

export function ForgotPassword() {
  const navigate = useNavigate();
  const [email, setEmail] = useState("");
  const [options, setOptions] = useState<Options | null>(null);
  const [method, setMethod] = useState<"email" | "printed" | null>(null);
  const [code, setCode] = useState("");
  const [answer, setAnswer] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const run = async (action: () => Promise<void>) => {
    setBusy(true); setError("");
    try { await action(); } catch (err) { setError(String(err)); }
    setBusy(false);
  };

  const find = (e: React.FormEvent) => {
    e.preventDefault();
    run(async () => {
      const found = await invoke<Options>("get_recovery_options", { email });
      if (!found.emailHint && !found.printedCode) throw "No recovery method is available for that email.";
      setOptions(found);
    });
  };

  const useEmail = () => run(async () => { await invoke("request_reset_code", { email }); setMethod("email"); });

  const reset = (e: React.FormEvent) => {
    e.preventDefault();
    run(async () => {
      if (password !== confirm) throw "The passwords do not match.";
      if (method === "email") await invoke("reset_with_email_code", { email, code, newPassword: password });
      else await invoke("reset_with_recovery_code", { email, code, answer, newPassword: password });
      navigate("/login", { replace: true, state: { notice: "Password changed. Sign in with the new one." } });
    });
  };

  const field = "auth-input px-4";

  return (
    <AuthLayout title="Forgot password" subtitle="Prove it is you, then choose a new password." showBack>
      {error && <div role="alert" className="bg-danger-500/10 text-danger-500 border border-danger-500/30 p-3 rounded-lg mb-4 text-body-sm text-center">{error}</div>}

      {!options ? (
        <form onSubmit={find} className="space-y-4">
          <input type="email" aria-label="Sign-in email" placeholder="Your sign-in email" className={field} value={email} onChange={(e) => setEmail(e.target.value)} required />
          <button className="auth-btn" disabled={busy}>Continue</button>
        </form>
      ) : !method ? (
        <div className="space-y-3">
          {options.emailHint && <button className="auth-btn" disabled={busy} onClick={useEmail}>Email a code to {options.emailHint}</button>}
          {options.printedCode && <button className="auth-btn" disabled={busy} onClick={() => setMethod("printed")}>Use my printed recovery code</button>}
        </div>
      ) : (
        <form onSubmit={reset} className="space-y-3">
          <input aria-label="Code" placeholder={method === "email" ? "6-digit code from the email" : "Printed recovery code"} className={field} value={code} onChange={(e) => setCode(e.target.value)} required />
          {method === "printed" && options.question && (
            <input aria-label="Answer" placeholder={options.question} title={options.question} className={field} value={answer} onChange={(e) => setAnswer(e.target.value)} required />
          )}
          {method === "printed" && options.question && <p className="text-body-sm text-dark-muted">{options.question}</p>}
          <input type="password" aria-label="New password" placeholder="New password" className={field} value={password} onChange={(e) => setPassword(e.target.value)} minLength={8} maxLength={128} required />
          <input type="password" aria-label="Confirm new password" placeholder="Confirm new password" className={field} value={confirm} onChange={(e) => setConfirm(e.target.value)} required />
          <button className="auth-btn" disabled={busy}>Change password</button>
          <button type="button" className="w-full text-body-sm text-dark-muted hover:text-white" onClick={() => { setMethod(null); setCode(""); setError(""); }}>Try another way</button>
        </form>
      )}
    </AuthLayout>
  );
}
