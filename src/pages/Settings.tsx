import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Save, CheckCircle2, AlertCircle, MapPin, Database, CalendarDays, FileText, Sparkles,
} from "lucide-react";
import { Navigate, useSearchParams } from "react-router-dom";
import { Button } from "../components/ui/Button";
import { Input } from "../components/ui/Input";
import { Appearance } from "../components/settings/Appearance";
import { SettingsHelp, SettingsHome, SettingsNav, SettingsSearch } from "../components/settings/Hub";
import { isTab, type Tab } from "../components/settings/sections";
import { LeavePolicy } from "../components/settings/LeavePolicy";
import { shrinkImage } from "../lib/image";
import { AccrualPanel } from "../components/settings/AccrualPanel";
import { SignInsPanel } from "../components/settings/SignInsPanel";
import { BackupPanel } from "../components/settings/BackupPanel";
import { AboutPanel } from "../components/settings/AboutPanel";
import { GooglePanel } from "../components/settings/GooglePanel";
import { PageHeader } from "../components/ui/PageHeader";

interface SeedResult { added: number; existing: number; }
interface Notice { kind: "ok" | "error"; text: string; }

const DEFAULTS: Record<string, string> = {
  org_name: "", org_licence: "", org_logo: "", org_address: "", org_email: "", org_phone: "", report_email: "",
  default_annual: "28", default_sick: "14", default_maternity: "84",
};

const SEEDS = [
  { id: "locations", cmd: "seed_locations", title: "Locations & Regions", desc: "The 31 regions of Tanzania (26 Mainland + 5 Zanzibar).", icon: MapPin },
  { id: "holidays", cmd: "seed_holidays", title: "Public Holidays", desc: "This year and next, including Eid and Maulid (provisional). Fine-tune them on the Holidays page.", icon: CalendarDays },
  { id: "leave_types", cmd: "seed_leave_types", title: "Leave Types", desc: "Annual, Sick, Maternity, Paternity, Compassionate, Study, Unpaid, Emergency.", icon: Database },
  { id: "email_templates", cmd: "seed_email_templates", title: "Email Templates", desc: "The 15 standard notification templates.", icon: FileText },
] as const;

const isEmail = (v: string) => /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(v.trim());

export function Settings() {
  const [params, setParams] = useSearchParams();
  const wanted = params.get("tab");
  const activeTab: Tab = isTab(wanted) ? wanted : "home";
  const setActiveTab = (tab: Tab) => setParams(tab === "home" ? {} : { tab });
  const [accrualKey, setAccrualKey] = useState(0);
  const [isLoading, setIsLoading] = useState(true);
  const [isSaving, setIsSaving] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);

  const [settings, setSettings] = useState<Record<string, string>>(DEFAULTS);
  const [saved, setSaved] = useState<Record<string, string>>(DEFAULTS);

  const [seedBusy, setSeedBusy] = useState("");
  const [seedResults, setSeedResults] = useState<Record<string, string>>({});

  // which keys the database already holds, so that shown defaults get written once
  const storedKeys = useRef(new Set<string>());

  const load = useCallback(async () => {
    const res = await invoke<{ key: string; value: string }[]>("get_settings");
    const map: Record<string, string> = { ...DEFAULTS };
    res.forEach((item) => { map[item.key] = item.value; });
    storedKeys.current = new Set(res.map((item) => item.key));
    setSettings(map);
    setSaved(map);
  }, []);

  useEffect(() => {
    load().catch((e) => setNotice({ kind: "error", text: String(e) })).finally(() => setIsLoading(false));
  }, [load]);

  const dirty = useMemo(() => Object.keys(settings).some((k) => settings[k] !== saved[k]), [settings, saved]);
  const set = (key: string, value: string) => { setNotice(null); setSettings((p) => ({ ...p, [key]: value })); };

  const validate = (): string | null => {
    for (const k of ["default_annual", "default_sick", "default_maternity"]) {
      if (!/^\d+(\.\d+)?$/.test(settings[k].trim())) return "Leave defaults must be positive numbers.";
    }
    for (const k of ["org_email", "report_email"]) {
      if (settings[k].trim() && !isEmail(settings[k])) return `"${settings[k]}" is not a valid email address.`;
    }
    return null;
  };

  /** Persists everything, then re-reads it so the screen shows exactly what is stored. */
  const persist = async (): Promise<boolean> => {
    const problem = validate();
    if (problem) { setNotice({ kind: "error", text: problem }); return false; }
    setIsSaving(true);
    try {
      // send only what this screen owns and has changed, so newer values saved elsewhere are not overwritten
      const changed = Object.keys(DEFAULTS)
        .filter((key) => settings[key] !== saved[key] || !storedKeys.current.has(key))
        .map((key) => ({ key, value: settings[key] }));
      await invoke("save_settings", { settings: changed, password: null });
      await load();
      setNotice({ kind: "ok", text: "Settings saved." });
      return true;
    } catch (err) {
      setNotice({ kind: "error", text: String(err) });
      return false;
    } finally {
      setIsSaving(false);
    }
  };

  const runSeed = async (id: string, cmd: string) => {
    const res = await invoke<SeedResult>(cmd);
    const text = res.added === 0 ? `Already up to date (${res.existing} present).` : `Added ${res.added}${res.existing ? `, ${res.existing} already present` : ""}.`;
    setSeedResults((p) => ({ ...p, [id]: text }));
  };

  const seedOne = async (id: string, cmd: string) => {
    setSeedBusy(id);
    try { await runSeed(id, cmd); } catch (err) { setSeedResults((p) => ({ ...p, [id]: `Failed: ${String(err)}` })); }
    setSeedBusy("");
  };

  const seedAll = async () => {
    setSeedBusy("all");
    for (const s of SEEDS) {
      try { await runSeed(s.id, s.cmd); } catch (err) { setSeedResults((p) => ({ ...p, [s.id]: `Failed: ${String(err)}` })); }
    }
    setSeedBusy("");
  };

  // the mail server now lives with the email suite; old links still land there
  if (wanted === "email") return <Navigate to="/messages/email?tab=settings" replace />;
  if (isLoading) return <div className="p-12 text-center text-ink-500 dark:text-dark-muted">Loading...</div>;

  const NoticeBox = ({ n }: { n: Notice }) => (
    <div className={`p-3 rounded-lg flex items-start gap-2 text-body-sm ${n.kind === "ok" ? "bg-success-50 text-success-500" : "bg-danger-50 text-danger-500 border border-danger-200"}`}>
      {n.kind === "ok" ? <CheckCircle2 className="w-4 h-4 shrink-0 mt-0.5" /> : <AlertCircle className="w-4 h-4 shrink-0 mt-0.5" />}
      <span className="break-words min-w-0">{n.text}</span>
    </div>
  );

  return (
    <div className="space-y-4">
      <div className="flex justify-between items-end gap-4">
        <PageHeader title="Settings" subtitle="Your organisation, leave rules, safety and how Likizo looks." />
        <div className="flex items-center gap-3">
          <SettingsSearch onPick={setActiveTab} />
          {dirty && <span className="text-body-sm text-warning-500">Unsaved changes</span>}
          {(dirty || activeTab === "general" || activeTab === "data") && <Button onClick={persist} isLoading={isSaving} disabled={!dirty}><Save className="w-4 h-4 mr-2" /> Save</Button>}
        </div>
      </div>

      {notice && <div className="max-w-xl"><NoticeBox n={notice} /></div>}

      <div className="flex gap-4 items-start">
        <SettingsNav active={activeTab} onPick={setActiveTab} />

        <div className={activeTab === "home" ? "flex-1 min-w-0" : "flex-1 min-w-0 card"}>
          {activeTab === "home" && <SettingsHome settings={saved} onPick={setActiveTab} />}

          {activeTab === "help" && <SettingsHelp />}

          {activeTab === "general" && (
            <div className="space-y-4 max-w-2xl">
              <h2 className="text-h3 font-semibold text-ink-900">Organisation</h2>
              <p className="text-body-sm text-ink-500">The name, licence number and logo appear on emails and PDF reports.</p>
              <div className="flex items-center gap-4">
                <div className="w-20 h-20 rounded-lg border border-ink-200 bg-white flex items-center justify-center overflow-hidden">
                  {settings.org_logo ? <img src={settings.org_logo} alt="Organisation logo" className="max-w-full max-h-full" /> : <span className="text-micro text-ink-500">No logo</span>}
                </div>
                <label className="text-body-sm text-ink-700">
                  <span className="block font-medium mb-1">Logo (PNG or JPEG)</span>
                  <input type="file" accept="image/png,image/jpeg" onChange={(e) => {
                    const file = e.target.files?.[0];
                    e.target.value = "";
                    if (file) shrinkImage(file, 320, "image/png").then((v) => set("org_logo", v)).catch((err) => setNotice({ kind: "error", text: String(err) }));
                  }} />
                </label>
              </div>
              <div className="grid grid-cols-2 gap-4">
                <Input label="Organisation name" value={settings.org_name} onChange={(e) => set("org_name", e.target.value)} />
                <Input label="Licence number" value={settings.org_licence} onChange={(e) => set("org_licence", e.target.value)} />
                <Input label="Location" value={settings.org_address} onChange={(e) => set("org_address", e.target.value)} />
                <Input label="Phone" value={settings.org_phone} onChange={(e) => set("org_phone", e.target.value)} />
                <Input label="Business email" type="email" value={settings.org_email} onChange={(e) => set("org_email", e.target.value)} />
                <Input label="Reports email" type="email" helperText="Receives summaries and test emails." value={settings.report_email} onChange={(e) => set("report_email", e.target.value)} />
              </div>
            </div>
          )}

          {activeTab === "leave" && (
            <div className="space-y-4">
              <LeavePolicy onChanged={() => setAccrualKey((k) => k + 1)} />
              <div className="pt-4 border-t border-ink-200"><AccrualPanel reloadKey={accrualKey} /></div>
            </div>
          )}

          {activeTab === "google" && <GooglePanel />}

          {activeTab === "about" && <AboutPanel />}

          {activeTab === "backup" && <BackupPanel />}

          {activeTab === "signins" && <SignInsPanel />}

          {activeTab === "data" && (
            <div className="space-y-4 max-w-xl">
              <div className="flex items-start justify-between gap-4">
                <div>
                  <h2 className="text-h3 font-semibold text-ink-900 dark:text-dark-text">Starter data</h2>
                  <p className="text-body-sm text-ink-500 dark:text-dark-muted mt-1">Safe to press more than once: only missing items are added and your edits are never overwritten.</p>
                </div>
                <Button onClick={seedAll} isLoading={seedBusy === "all"} disabled={seedBusy !== ""}><Sparkles className="w-4 h-4" /> Seed all</Button>
              </div>

              <div className="grid grid-cols-3 gap-3">
                <Input label="Annual days" type="number" min="0" value={settings.default_annual} onChange={(e) => set("default_annual", e.target.value)} />
                <Input label="Sick days" type="number" min="0" value={settings.default_sick} onChange={(e) => set("default_sick", e.target.value)} />
                <Input label="Maternity days" type="number" min="0" value={settings.default_maternity} onChange={(e) => set("default_maternity", e.target.value)} />
              </div>
              <p className="text-body-sm text-ink-500">Used when you add the standard leave types. Press Save first if you change them.</p>

              {SEEDS.map((s) => (
                <div key={s.id} className="flex items-center justify-between gap-4 p-4 border border-ink-200 dark:border-dark-border rounded-lg">
                  <div className="min-w-0">
                    <p className="text-body font-medium text-ink-900 dark:text-dark-text">{s.title}</p>
                    <p className="text-body-sm text-ink-500 dark:text-dark-muted">{s.desc}</p>
                    {seedResults[s.id] && (
                      <p className={`text-body-sm mt-1 ${seedResults[s.id].startsWith("Failed") ? "text-danger-500" : "text-success-500"}`}>{seedResults[s.id]}</p>
                    )}
                  </div>
                  <Button variant="secondary" onClick={() => seedOne(s.id, s.cmd)} isLoading={seedBusy === s.id} disabled={seedBusy !== ""}>
                    <s.icon className="w-4 h-4 mr-2" /> Seed
                  </Button>
                </div>
              ))}
            </div>
          )}

          {activeTab === "appearance" && (
            <div className="space-y-3 max-w-3xl">
              <h2 className="text-h3 font-semibold text-ink-900">Appearance</h2>
              <Appearance />
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
