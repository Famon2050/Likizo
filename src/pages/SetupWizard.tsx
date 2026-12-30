import { RestoreAtStart } from "../components/RestoreAtStart";
import { useTour } from "../lib/tour";
import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Bell, CalendarDays, Check, FileText, ShieldCheck, Users, Camera, ImagePlus } from "lucide-react";
import { format, parseISO } from "date-fns";
import { useAuthStore } from "../lib/store";
import { Button } from "../components/ui/Button";
import { Input } from "../components/ui/Input";
import { PasswordStrength } from "../components/ui/PasswordStrength";
import { RecoveryPanel } from "../components/settings/RecoveryPanel";
import { LeavePolicy } from "../components/settings/LeavePolicy";
import { TERMS, TERMS_VERSION } from "../lib/terms";
import { shrinkImage } from "../lib/image";
import { holidayIcon } from "../lib/holidayIcon";
import { hasRecovery, type SetupState } from "../lib/setup";
import appIcon from "../assets/app-mark.webp";

const STEPS = ["Welcome", "HR officer", "Organisation", "Email", "Recovery", "Starting data", "Preview"];

const NEWS = [
  { icon: Users, title: "Employees and balances", text: "Keep every leave balance in one ledger." },
  { icon: CalendarDays, title: "Tanzanian holidays", text: "Public holidays are left out when days are counted." },
  { icon: Bell, title: "Messages", text: "Staff get an email when their leave is decided." },
  { icon: FileText, title: "Reports", text: "Export records that open in Excel." },
  { icon: ShieldCheck, title: "New: account recovery", text: "An emailed code or a printed code gets you back in." },
];

interface LoggedInUser { user_id: string; full_name: string; role: string; avatar: string | null; }
interface Holiday { id: string; name: string; date: string; provisional: boolean; }
interface Lookup { id: string; name: string; }

function PicturePicker({ label, value, onPick, round, max, type }: { label: string; value: string; onPick: (data: string) => void; round?: boolean; max: number; type: "image/jpeg" | "image/png" }) {
  const [error, setError] = useState("");
  return (
    <div className="flex items-center gap-3">
      <label className={`w-16 h-16 shrink-0 flex items-center justify-center overflow-hidden border border-dashed border-ink-300 cursor-pointer focus-within:ring-2 focus-within:ring-emerald-500 ${round ? "rounded-full" : "rounded-xl"}`}>
        {value ? <img src={value} alt="" className="w-full h-full object-contain" /> : round ? <Camera className="w-5 h-5 text-ink-500" /> : <ImagePlus className="w-5 h-5 text-ink-500" />}
        <input type="file" accept="image/png,image/jpeg" aria-label={label} className="sr-only" onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = "";
          if (file) shrinkImage(file, max, type).then((d) => { setError(""); onPick(d); }).catch((err) => setError(String(err)));
        }} />
      </label>
      <div>
        <p className="text-body font-medium text-ink-900">{label}</p>
        <p className={`text-body-sm ${error ? "text-danger-500" : "text-ink-500"}`}>{error || "Optional. Click the box to choose a picture."}</p>
      </div>
    </div>
  );
}

export function SetupWizard() {
  const [restoring, setRestoring] = useState(false);
  const user = useAuthStore((s) => s.user);
  const setUser = useAuthStore((s) => s.setUser);
  const setIsSetup = useAuthStore((s) => s.setIsSetup);
  const setSetupDone = useAuthStore((s) => s.setSetupDone);
  const startTour = useTour((s) => s.go);

  const [step, setStep] = useState(1);
  const [reached, setReached] = useState(1);
  const [state, setState] = useState<SetupState | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const [accepted, setAccepted] = useState(false);
  const [admin, setAdmin] = useState({ fullName: "", email: "", password: "", confirm: "", position: "", phone: "", address: "", avatar: "" });
  const [org, setOrg] = useState({ name: "", location: "", email: "", licenceNo: "", logo: "" });
  const [mail, setMail] = useState({ host: "smtp.gmail.com", port: "587", address: "", password: "" });
  const [data, setData] = useState<{ holidays: Holiday[]; cities: Lookup[] } | null>(null);

  const refresh = useCallback(async () => {
    const s = await invoke<SetupState>("get_setup_state");
    setState(s);
    return s;
  }, []);

  // signed in already: the app was closed part way, so carry on from the furthest step
  useEffect(() => {
    if (!user) return;
    refresh().then((s) => {
      if (s.complete) { setSetupDone(true); return; }
      setOrg({ name: s.orgName, location: s.orgLocation, email: s.orgEmail, licenceNo: s.licenceNo, logo: s.logo });
      setMail((m) => ({ ...m, address: m.address || s.orgEmail }));
      setStep((cur) => Math.max(cur, s.step));
      setReached((cur) => Math.max(cur, s.step));
    }).catch((e) => setError(String(e)));
  }, [user, refresh, setSetupDone]);

  const loadData = useCallback(async () => {
    const year = new Date().getFullYear();
    const [a, b, cities] = await Promise.all([
      invoke<Holiday[]>("get_holidays_for_year", { year }),
      invoke<Holiday[]>("get_holidays_for_year", { year: year + 1 }),
      invoke<Lookup[]>("get_locations"),
    ]);
    const today = format(new Date(), "yyyy-MM-dd");
    setData({ holidays: [...a, ...b].filter((h) => h.date >= today).slice(0, 18), cities });
  }, []);
  useEffect(() => { if (step === 6 && user) loadData().catch((e) => setError(String(e))); }, [step, user, loadData]);

  const go = (n: number) => { setError(""); setNotice(""); setStep(n); setReached((r) => Math.max(r, n)); };

  const run = async (action: () => Promise<void>) => {
    setBusy(true); setError(""); setNotice("");
    try { await action(); } catch (err) { setError(String(err)); }
    setBusy(false);
  };

  const advance = (n: number) => run(async () => { await invoke("advance_setup", { step: n }); await refresh(); go(n); });

  const createAccount = (e: React.FormEvent) => {
    e.preventDefault();
    run(async () => {
      if (admin.password !== admin.confirm) throw "The passwords do not match.";
      const { confirm: _confirm, avatar, ...rest } = admin;
      await invoke("create_admin", { admin: { ...rest, avatar: avatar || null, termsVersion: TERMS_VERSION } });
      const signedIn = await invoke<LoggedInUser>("login", { email: admin.email.trim(), password: admin.password });
      setUser(signedIn);
      setIsSetup(true);
      go(3);
    });
  };

  const saveOrganisation = (e: React.FormEvent) => {
    e.preventDefault();
    run(async () => {
      await invoke("save_organisation", { org });
      await refresh();
      setMail((m) => ({ ...m, address: m.address || org.email }));
      go(4);
    });
  };

  const testEmail = (e: React.FormEvent) => {
    e.preventDefault();
    run(async () => {
      const port = mail.port.trim();
      await invoke("save_settings", { settings: Object.entries({
        smtp_host: mail.host, smtp_port: port, smtp_encryption: port === "465" ? "ssl" : "starttls",
        smtp_user: mail.address, smtp_pass: mail.password, smtp_from_email: mail.address, smtp_from_name: org.name,
      }).map(([key, value]) => ({ key, value })) });
      await invoke("send_test_email", { to: mail.address });
      await refresh();
      setNotice(`Test email sent to ${mail.address}. Check the inbox, then continue.`);
    });
  };

  const addStandardData = () => run(async () => {
    for (const cmd of ["seed_locations", "seed_leave_types", "seed_holidays", "seed_email_templates"]) await invoke(cmd);
    await loadData();
    setNotice("Standard cities, leave types, holidays and message templates are in place.");
  });

  const finish = () => run(async () => { await invoke("finish_setup"); startTour(0); setSetupDone(true); });

  const set = <T,>(setter: React.Dispatch<React.SetStateAction<T>>, key: keyof T) => (e: React.ChangeEvent<HTMLInputElement>) =>
    setter((v) => ({ ...v, [key]: e.target.value }));

  return (
    <div className="h-screen flex gap-3 p-3 overflow-hidden">
      <div className="app-backdrop" aria-hidden />
      <nav aria-label="Setup steps" className="glass w-[232px] shrink-0 rounded-2xl p-4 flex flex-col">
        <div className="flex items-center gap-3 mb-6">
          <img src={appIcon} alt="" className="w-10 h-10" />
          <span className="text-h2 font-extrabold text-ink-900">Likizo</span>
        </div>
        <ol className="space-y-1">
          {STEPS.map((name, i) => {
            const n = i + 1;
            // once the account exists, the first two steps are behind you
            const open = n <= reached && (!user || n >= 3);
            return (
              <li key={name}>
                <button type="button" disabled={!open || busy} onClick={() => go(n)} aria-current={n === step ? "step" : undefined}
                  className={`w-full flex items-center gap-3 h-10 px-3 rounded-xl text-body font-medium text-left ${n === step ? "bg-brand-primary text-white" : "text-ink-700 enabled:hover:bg-ink-100"}`}>
                  <span className="w-5 text-center tnum">{n < reached && n !== step ? <Check className="w-4 h-4 inline" /> : n}</span>
                  {name}
                </button>
              </li>
            );
          })}
        </ol>
      </nav>

      <main className="glass flex-1 min-w-0 rounded-2xl flex flex-col overflow-hidden">
        <div className="flex-1 min-h-0 overflow-y-auto p-8">
          {/* signed in but the saved progress has not arrived yet: show nothing rather than step 1 */}
          <div className={`max-w-2xl mx-auto space-y-5 ${user && !state ? "invisible" : ""}`}>
            {error && <div role="alert" className="bg-danger-50 text-danger-500 p-3 rounded-lg text-body-sm">{error}</div>}
            {notice && <div role="status" className="bg-success-50 text-success-500 p-3 rounded-lg text-body-sm">{notice}</div>}

            {step === 1 && (
              <>
                <h1 className="text-h1 font-bold text-ink-900">Welcome to Likizo</h1>
                <ul className="card grid grid-cols-2 gap-4">
                  {NEWS.map((n) => (
                    <li key={n.title} className="flex gap-3">
                      <n.icon className="w-5 h-5 shrink-0 text-emerald-500" />
                      <div><p className="text-body font-semibold text-ink-900">{n.title}</p><p className="text-body-sm text-ink-500">{n.text}</p></div>
                    </li>
                  ))}
                </ul>
                <section aria-label="Terms and privacy" tabIndex={0} className="card h-44 overflow-y-auto space-y-3">
                  {TERMS.map((t) => <div key={t.heading}><h2 className="text-body font-semibold text-ink-900">{t.heading}</h2><p className="text-body-sm text-ink-700">{t.text}</p></div>)}
                </section>
                <label className="flex items-center gap-2 text-body text-ink-900">
                  <input type="checkbox" checked={accepted} onChange={(e) => setAccepted(e.target.checked)} /> I accept the terms and privacy policy
                </label>
                <Button disabled={!accepted} onClick={() => go(2)}>Continue</Button>
                {!user && (
                  <p className="text-body-sm text-ink-500">
                    Moving from another computer? <button type="button" onClick={() => setRestoring(true)} className="font-semibold underline">Restore a backup</button> instead of setting up again.
                  </p>
                )}
                {restoring && <RestoreAtStart onClose={() => setRestoring(false)} />}
              </>
            )}

            {step === 2 && !user && (
              <form onSubmit={createAccount} className="space-y-4">
                <h1 className="text-h1 font-bold text-ink-900">About you</h1>
                <PicturePicker label="Your photo" round value={admin.avatar} max={128} type="image/jpeg" onPick={(avatar) => setAdmin((a) => ({ ...a, avatar }))} />
                <div className="grid grid-cols-2 gap-3">
                  <Input label="Full name" value={admin.fullName} onChange={set(setAdmin, "fullName")} required />
                  <Input label="Position" value={admin.position} onChange={set(setAdmin, "position")} required />
                  <Input label="Personal email (you sign in with this)" type="email" value={admin.email} onChange={set(setAdmin, "email")} required />
                  <Input label="Phone" type="tel" value={admin.phone} onChange={set(setAdmin, "phone")} required />
                </div>
                <Input label="Address" value={admin.address} onChange={set(setAdmin, "address")} required />
                <div className="grid grid-cols-2 gap-3">
                  <Input label="Password (8 characters or more)" type="password" value={admin.password} onChange={set(setAdmin, "password")} minLength={8} maxLength={128} required />
                  <Input label="Confirm password" type="password" value={admin.confirm} onChange={set(setAdmin, "confirm")} required />
                </div>
                <PasswordStrength password={admin.password} />
                <Button type="submit" isLoading={busy}>Create my account</Button>
              </form>
            )}

            {step === 3 && (
              <form onSubmit={saveOrganisation} className="space-y-4">
                <h1 className="text-h1 font-bold text-ink-900">Your organisation</h1>
                <PicturePicker label="Logo for emails" value={org.logo} max={240} type="image/png" onPick={(logo) => setOrg((o) => ({ ...o, logo }))} />
                <Input label="Organisation name" value={org.name} onChange={set(setOrg, "name")} required />
                <Input label="Location" value={org.location} onChange={set(setOrg, "location")} required />
                <div className="grid grid-cols-2 gap-3">
                  <Input label="Business email" type="email" value={org.email} onChange={set(setOrg, "email")} required />
                  <Input label="Licence number" value={org.licenceNo} onChange={set(setOrg, "licenceNo")} />
                </div>
                <Button type="submit" isLoading={busy}>Save and continue</Button>
              </form>
            )}

            {step === 4 && (
              <form onSubmit={testEmail} className="space-y-4">
                <h1 className="text-h1 font-bold text-ink-900">Email</h1>
                <p className="text-body text-ink-700">For Gmail, create an app password in your Google account (it needs 2-Step Verification) and paste it here. Your normal password will not work.</p>
                <div className="grid grid-cols-[1fr_7rem] gap-3">
                  <Input label="Mail server" value={mail.host} onChange={set(setMail, "host")} required />
                  <Input label="Port" inputMode="numeric" value={mail.port} onChange={set(setMail, "port")} required />
                </div>
                <Input label="Email address" type="email" value={mail.address} onChange={set(setMail, "address")} required />
                <Input label="App password" type="password" value={mail.password} onChange={set(setMail, "password")} required />
                <div className="flex gap-3">
                  <Button type="submit" variant="secondary" isLoading={busy}>Send test email</Button>
                  <Button type="button" disabled={busy} onClick={() => advance(5)}>{state?.emailConfigured ? "Continue" : "Finish this later"}</Button>
                </div>
              </form>
            )}

            {step === 5 && state && (
              <>
                <h1 className="text-h1 font-bold text-ink-900">Account recovery</h1>
                <p className="text-body text-ink-700">If you forget your password, these are your way back in.</p>
                <RecoveryPanel recovery={state.recovery} emailReady={state.emailConfigured} knownPassword={admin.password} onChanged={() => { refresh().catch((e) => setError(String(e))); }} />
                <Button disabled={busy} onClick={() => advance(6)}>{hasRecovery(state.recovery) ? "Continue" : "Finish this later"}</Button>
              </>
            )}

            {step === 6 && (
              <>
                <h1 className="text-h1 font-bold text-ink-900">Starting data</h1>
                <Button variant="secondary" onClick={addStandardData} isLoading={busy}>Add standard holidays, cities and leave types</Button>
                {data && data.holidays.length > 0 && (
                  <ul className="card p-4 grid grid-cols-3 gap-3" aria-label="Upcoming holidays">
                    {data.holidays.map((h) => {
                      const Icon = holidayIcon(h.name);
                      return (
                        <li key={h.id} className="flex items-center gap-2 min-w-0">
                          <Icon className="w-5 h-5 shrink-0 text-emerald-500" />
                          <div className="min-w-0">
                            <p className="text-body-sm font-medium text-ink-900 truncate">{h.name}</p>
                            <p className="text-micro text-ink-500">{format(parseISO(h.date), "d MMM yyyy")}{h.provisional ? ", provisional" : ""}</p>
                          </div>
                        </li>
                      );
                    })}
                  </ul>
                )}
                {data && data.cities.length > 0 && <p className="card p-4 text-body-sm text-ink-700"><span className="font-semibold text-ink-900">Cities: </span>{data.cities.map((c) => c.name).join(", ")}</p>}
                {/* remounts after seeding so the new types show */}
                <LeavePolicy key={data?.holidays.length ?? 0} />
                <Button disabled={busy} onClick={() => advance(7)}>Continue</Button>
              </>
            )}

            {step === 7 && state && (
              <>
                <h1 className="text-h1 font-bold text-ink-900">Check before you start</h1>
                {[
                  { n: 2, title: "You", editable: false, rows: [state.fullName, state.position, state.email, state.phone, state.address] },
                  { n: 3, title: "Organisation", editable: true, rows: [state.orgName, state.orgLocation, state.orgEmail, state.licenceNo && `Licence ${state.licenceNo}`] },
                  { n: 4, title: "Email", editable: true, rows: [state.emailConfigured ? "Set up" : "Not set up yet"] },
                  { n: 5, title: "Recovery", editable: true, rows: [
                    state.recovery.emailVerified ? `Email: ${state.recovery.email}` : "No recovery email",
                    state.recovery.question ? "Security question set" : "No security question",
                    state.recovery.hasPrintedCode ? "Printed code created" : "No printed code",
                  ] },
                ].map((c) => (
                  <section key={c.title} className="card p-4 flex items-start gap-4">
                    <div className="flex-1 min-w-0">
                      <h2 className="text-body-lg font-semibold text-ink-900">{c.title}</h2>
                      {c.rows.filter(Boolean).map((r) => <p key={r} className="text-body-sm text-ink-700 break-words">{r}</p>)}
                    </div>
                    {c.editable && <Button variant="ghost" size="sm" onClick={() => go(c.n)} aria-label={`Edit ${c.title}`}>Edit</Button>}
                  </section>
                ))}
                <Button isLoading={busy} onClick={finish}>Open the dashboard</Button>
              </>
            )}
          </div>
        </div>
      </main>
    </div>
  );
}
