import { useCallback, useEffect, useRef, useState } from "react";
import { formatDay } from "../lib/dates";
import { invoke } from "@tauri-apps/api/core";
import { Link, useSearchParams } from "react-router-dom";
import { Check } from "lucide-react";
import { useAuthStore } from "../lib/store";
import { RecoveryPanel } from "../components/settings/RecoveryPanel";
import { PhonePanel } from "../components/settings/PhonePanel";
import { GoogleLink } from "../components/settings/GoogleLink";
import type { SetupState } from "../lib/setup";
import type { GoogleStatus } from "../lib/google";
import { Button } from "../components/ui/Button";
import { Input } from "../components/ui/Input";
import { Appearance } from "../components/settings/Appearance";
import { PhotoButton } from "../components/ui/Avatar";
import { LoadError, Notice } from "../components/ui/States";
import { Tabs } from "../components/ui/Tabs";

interface Activity {
  memberSince: string; leaveRegistered: number; changesToLeave: number; messagesWritten: number; backups: number;
  recent: { action: string; details: string; at: string }[];
}

const TABS = ["overview", "details", "security", "phone", "appearance"];
const sentence = (code: string) => code.charAt(0) + code.slice(1).toLowerCase().replace(/_/g, " ");
const day = (iso: string) => (iso ? formatDay(iso) : "");

export function Profile() {
  const { user, setUser } = useAuthStore();
  const [params, setParams] = useSearchParams();
  const wanted = params.get("tab") ?? "overview";
  const tab = wanted === "recovery" ? "security" : TABS.includes(wanted) ? wanted : "overview";
  const [account, setAccount] = useState<SetupState | null>(null);
  const [activity, setActivity] = useState<Activity | null>(null);
  const [google, setGoogle] = useState<GoogleStatus | null>(null);
  const [busy, setBusy] = useState("");
  const [success, setSuccess] = useState("");
  const [error, setError] = useState("");
  const [fullName, setFullName] = useState(user?.full_name || "");
  const [details, setDetails] = useState({ position: "", phone: "", address: "" });
  const [pwd, setPwd] = useState({ old: "", next: "", confirm: "" });

  const loadAccount = useCallback(() => {
    invoke<SetupState>("get_setup_state").then(setAccount).catch((e) => setError(String(e)));
    invoke<GoogleStatus>("get_google_status").then(setGoogle).catch(() => setGoogle(null));
  }, []);
  // on opening and on every tab change, so the protection list is never stale
  useEffect(loadAccount, [loadAccount, tab]);
  useEffect(() => { invoke<Activity>("get_my_activity").then(setActivity).catch((e) => setError(String(e))); }, [tab]);

  // fill the form once, so a later reload does not overwrite what is being typed
  const filled = useRef(false);
  useEffect(() => {
    if (!account || filled.current) return;
    filled.current = true;
    setDetails({ position: account.position, phone: account.phone, address: account.address });
  }, [account]);

  const go = (id: string) => { setSuccess(""); setError(""); setParams(id === "overview" ? {} : { tab: id }, { replace: true }); };

  const run = async (name: string, action: () => Promise<string>) => {
    setBusy(name); setError(""); setSuccess("");
    try { setSuccess(await action()); } catch (e) { setError(String(e)); }
    setBusy("");
  };
  const saveAvatar = (avatar: string) => run("photo", async () => {
    await invoke("update_avatar", { avatar });
    if (user) setUser({ ...user, avatar });
    return "Photo updated.";
  });
  const saveDetails = (e: React.FormEvent) => {
    e.preventDefault();
    run("details", async () => {
      await invoke("update_my_details", { details: { full_name: fullName, ...details } });
      if (user) setUser({ ...user, full_name: fullName.trim().replace(/\s+/g, " ") });
      loadAccount();
      return "Your details are saved.";
    });
  };
  const changePassword = (e: React.FormEvent) => {
    e.preventDefault();
    run("password", async () => {
      if (pwd.next !== pwd.confirm) throw "The two new passwords do not match.";
      if (pwd.next.length < 8) throw "The password must be at least 8 characters.";
      await invoke("change_password", { oldPassword: pwd.old, newPassword: pwd.next });
      setPwd({ old: "", next: "", confirm: "" });
      return "Password changed.";
    });
  };

  const guards = account ? [
    { done: account.recovery.emailVerified, label: "Recovery email confirmed", to: "security" },
    { done: account.recovery.hasPrintedCode, label: "Printed recovery code", to: "security" },
    { done: account.recovery.question !== "", label: "Security question", to: "security" },
    { done: google?.linkedEmail != null, label: "Google sign-in linked", to: "security" },
  ] : [];
  const held = guards.filter((g) => g.done).length;

  const overview = (
    <div className="grid grid-cols-[1fr_20rem] gap-4 items-start">
      <div className="space-y-4">
        <section className="card p-5" aria-labelledby="work-heading">
          <h2 id="work-heading" className="text-h3 font-bold text-ink-900">Your work in Likizo</h2>
          {activity && <p className="text-body-sm text-ink-500">Since {day(activity.memberSince)}</p>}
          <dl className="grid grid-cols-4 gap-3 mt-4">
            {([["Leave registered", activity?.leaveRegistered], ["Changes to leave", activity?.changesToLeave], ["Messages written", activity?.messagesWritten], ["Backups made", activity?.backups]] as const).map(([label, n]) => (
              <div key={label} className="flex flex-col-reverse border-l-4 border-brand-primary pl-3">
                <dt className="text-body-sm text-ink-500">{label}</dt>
                <dd className="text-h1 font-bold tnum text-ink-900">{n ?? "–"}</dd>
              </div>
            ))}
          </dl>
        </section>
        <section className="card p-5" aria-labelledby="recent-heading">
          <h2 id="recent-heading" className="text-h3 font-bold text-ink-900 mb-3">Lately</h2>
          {activity && activity.recent.length === 0 && <p className="text-body-sm text-ink-500">Nothing yet. What you do appears here.</p>}
          <ol className="border-l-2 border-ink-200 ml-1 space-y-3">
            {activity?.recent.map((r, i) => (
              <li key={i} className="relative pl-4">
                <span className="absolute -left-[5px] top-2 w-2 h-2 rounded-full bg-brand-primary" aria-hidden />
                <p className="text-body text-ink-900">{sentence(r.action)}</p>
                <p className="text-body-sm text-ink-500 break-words">{day(r.at)}{r.details ? `, ${r.details}` : ""}</p>
              </li>
            ))}
          </ol>
        </section>
      </div>
      <section className="card p-5 space-y-3" aria-labelledby="safety-heading">
        <h2 id="safety-heading" className="text-h3 font-bold text-ink-900">Account protection</h2>
        <div className="flex gap-1.5" role="img" aria-label={`${held} of 4 protections in place`}>
          {[0, 1, 2, 3].map((i) => <span key={i} className={`h-2 flex-1 rounded-full ${i < held ? "bg-success-500" : "bg-ink-200"}`} />)}
        </div>
        <p className="text-body-sm text-ink-700">{held === 4 ? "Everything is in place." : `${held} of 4 in place.`}</p>
        <ul className="space-y-2">
          {guards.map((g) => (
            <li key={g.label} className="flex items-center gap-2 text-body text-ink-900">
              <span className={`w-5 h-5 rounded-full flex items-center justify-center shrink-0 ${g.done ? "bg-success-50 text-success-500" : "border border-ink-300"}`}>{g.done && <Check className="w-3.5 h-3.5" />}</span>
              <span className="flex-1">{g.label}<span className="sr-only">{g.done ? ", done" : ", not set"}</span></span>
              {!g.done && <button className="text-body-sm font-medium underline" onClick={() => go(g.to)} aria-label={`Set up: ${g.label}`}>Set up</button>}
            </li>
          ))}
        </ul>
      </section>
    </div>
  );

  const detailsForm = (
    <form onSubmit={saveDetails} className="card p-5 space-y-4 max-w-3xl">
      <div className="grid grid-cols-2 gap-4">
        <Input label="Full name" value={fullName} onChange={(e) => setFullName(e.target.value)} required />
        <Input label="Position" value={details.position} onChange={(e) => setDetails({ ...details, position: e.target.value })} />
        <Input label="Phone number" type="tel" value={details.phone} onChange={(e) => setDetails({ ...details, phone: e.target.value })} />
        <Input label="Home address" value={details.address} onChange={(e) => setDetails({ ...details, address: e.target.value })} />
      </div>
      <Button type="submit" isLoading={busy === "details"}>Save details</Button>
    </form>
  );

  const security = (
    <div className="grid grid-cols-2 gap-4 items-start">
      <div className="space-y-4">
        <form onSubmit={changePassword} className="card p-5 space-y-3">
          <h2 className="text-h3 font-bold text-ink-900">Password</h2>
          <Input label="Current password" type="password" value={pwd.old} onChange={(e) => setPwd({ ...pwd, old: e.target.value })} required />
          <Input label="New password" type="password" value={pwd.next} onChange={(e) => setPwd({ ...pwd, next: e.target.value })} required />
          <Input label="New password again" type="password" value={pwd.confirm} onChange={(e) => setPwd({ ...pwd, confirm: e.target.value })} required />
          <Button type="submit" isLoading={busy === "password"}>Change password</Button>
        </form>
        <div className="card p-5 [&>section]:mt-0 [&>section]:pt-0 [&>section]:border-0"><GoogleLink /></div>
      </div>
      <section className="card p-5 space-y-3">
        <h2 className="text-h3 font-bold text-ink-900">Ways back in</h2>
        {account && <RecoveryPanel recovery={account.recovery} emailReady={account.emailConfigured} onChanged={loadAccount} />}
      </section>
    </div>
  );

  return (
    <div className="space-y-4">
      <header className="relative overflow-hidden rounded-xl border border-ink-200">
        <div aria-hidden className="h-32" style={{ background: "var(--bg-image) center / cover" }} />
        <div className="card rounded-none border-0 border-t flex items-end gap-5 px-6 py-4">
          {/* the staff pass: a lanyard slot, the photo, the licence along the foot */}
          <div className="-mt-28 w-44 shrink-0 rounded-2xl border border-ink-200 shadow-e3 overflow-hidden text-center" style={{ background: "var(--glass-solid)" }}>
            <div aria-hidden className="mx-auto mt-2 h-2 w-12 rounded-full bg-ink-200" />
            <div className="flex justify-center py-3"><PhotoButton src={user?.avatar} name={user?.full_name ?? ""} onPick={saveAvatar} onError={setError} /></div>
            <p className="bg-brand-primary text-white text-micro px-2 py-1.5 truncate">{account?.licenceNo ? `Licence ${account.licenceNo}` : "Likizo staff pass"}</p>
          </div>
          <div className="min-w-0 flex-1">
            <h1 className="text-display font-bold tracking-tight text-ink-900 truncate">{user?.full_name}</h1>
            <p className="text-body-lg text-ink-700 truncate">{[account?.position, account?.orgName].filter(Boolean).join(" at ")}</p>
            <p className="text-body-sm text-ink-500 truncate">{account?.email}</p>
          </div>
          <Link to="/audit" className="btn btn-secondary">Full activity log</Link>
        </div>
      </header>

      {success && <Notice kind="ok">{success}</Notice>}
      {error && <LoadError message={error} />}

      <Tabs value={tab} onChange={go} tabs={[
        { id: "overview", label: "Overview", content: overview },
        { id: "details", label: "Edit details", content: detailsForm },
        { id: "security", label: "Security", content: security },
        { id: "phone", label: "Phone", content: <PhonePanel /> },
        { id: "appearance", label: "Appearance", content: <div className="card p-5 max-w-4xl"><Appearance /></div> },
      ]} />
    </div>
  );
}
