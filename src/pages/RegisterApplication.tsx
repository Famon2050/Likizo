import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { sendLeaveNotices } from "../lib/notify";
import { useNavigate, useSearchParams } from "react-router-dom";
import { ArrowLeft, CheckCircle2, XCircle, AlertTriangle, Save, Loader2 } from "lucide-react";
import { Button } from "../components/ui/Button";
import { Input } from "../components/ui/Input";
import { PageHeader } from "../components/ui/PageHeader";
import { PersonPicker, type PickPerson } from "../components/ui/PersonPicker";
import { LeaveTiles } from "../components/ui/LeaveTiles";
import { useBalances } from "../lib/useBalances";

type Employee = PickPerson;
interface LeaveType { id: string; name: string; }
interface Check { status: "pass" | "warn" | "fail"; message: string; }
interface Preview { days_deducted: number; checks: Check[]; }

export function RegisterApplication() {
  const navigate = useNavigate();
  const [params] = useSearchParams();
  const preselected = params.get("employee");
  const intakeId = params.get("intake");
  const preselectedType = params.get("type");
  // dates asked for on a form
  const askedStart = params.get("start") ?? "";
  const askedEnd = params.get("end") ?? "";

  const [employees, setEmployees] = useState<Employee[]>([]);
  const [leaveTypes, setLeaveTypes] = useState<LeaveType[]>([]);
  const [formData, setFormData] = useState(() => ({ employee_id: "", leave_type_id: "", start_date: askedStart, end_date: askedEnd, reporting_date: "" }));
  const [reportingTouched, setReportingTouched] = useState(false);

  const [checks, setChecks] = useState<Check[]>([]);
  const [daysDeducted, setDaysDeducted] = useState(0);
  const [isValidating, setIsValidating] = useState(false);
  const [isSaving, setIsSaving] = useState(false);
  const [saveError, setSaveError] = useState("");

  useEffect(() => {
    invoke<Employee[]>("get_employees").then((res) => {
      setEmployees(res);
      // nobody is chosen for you: registering leave for the wrong person is easy to miss
      const pick = res.find((e) => e.id === preselected);
      if (pick) setFormData((prev) => ({ ...prev, employee_id: pick.id }));
    }).catch(console.error);
    invoke<LeaveType[]>("get_leave_types").then((res) => {
      setLeaveTypes(res);
      const annual = res.find((l) => l.id === preselectedType) ?? res.find((l) => l.name.toLowerCase() === "annual") ?? res[0];
      if (annual) setFormData((prev) => ({ ...prev, leave_type_id: annual.id }));
    }).catch(console.error);
  }, [preselected, preselectedType]);

  const balances = useBalances(formData.employee_id);
  const complete = Boolean(formData.employee_id && formData.leave_type_id && formData.start_date && formData.end_date && formData.reporting_date);

  // Suggest the reporting date (next day that is not a weekend or holiday) until the user sets it.
  const { employee_id, end_date } = formData;
  useEffect(() => {
    if (reportingTouched || !employee_id || !end_date) return;
    let cancelled = false;
    invoke<string | null>("suggest_reporting_date", { employeeId: employee_id, endDate: end_date })
      .then((day) => { if (day && !cancelled) setFormData((prev) => ({ ...prev, reporting_date: day })); })
      .catch(console.error);
    return () => { cancelled = true; };
  }, [employee_id, end_date, reportingTouched]);

  // Live validation. Stale answers are ignored and incomplete forms clear the panel.
  useEffect(() => {
    if (!complete) { setChecks([]); setDaysDeducted(0); setIsValidating(false); return; }
    let cancelled = false;
    setIsValidating(true);
    const timer = setTimeout(() => {
      invoke<Preview>("validate_application", { req: formData })
        .then((res) => { if (!cancelled) { setChecks(res.checks); setDaysDeducted(res.days_deducted); } })
        .catch((err) => { if (!cancelled) { setChecks([{ status: "fail", message: String(err) }]); setDaysDeducted(0); } })
        .finally(() => { if (!cancelled) setIsValidating(false); });
    }, 300);
    return () => { cancelled = true; clearTimeout(timer); };
  }, [formData, complete]);

  const update = (patch: Partial<typeof formData>) => {
    setSaveError("");
    // A date picked by hand is kept unless the leave now runs up to or past it.
    if (patch.end_date && (!formData.reporting_date || formData.reporting_date <= patch.end_date)) setReportingTouched(false);
    setFormData((prev) => {
      const next = { ...prev, ...patch };
      if (patch.start_date && next.end_date && next.end_date < patch.start_date) next.end_date = patch.start_date;
      return next;
    });
  };

  const hasErrors = checks.some((c) => c.status === "fail");
  const canSave = complete && !isValidating && !hasErrors && checks.length > 0 && !isSaving;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!canSave) return;
    setIsSaving(true); setSaveError("");
    try {
      const reference = await invoke<string>("register_application", { app: { ...formData, days_deducted: daysDeducted }, intakeId });
      sendLeaveNotices(reference);
      navigate(intakeId ? "/intake" : "/applications");
    } catch (err) {
      setSaveError(String(err));
      setIsSaving(false);
    }
  };

  return (
    <div className="max-w-4xl mx-auto space-y-6">
      <button onClick={() => navigate(-1)} className="flex items-center gap-2 text-body text-ink-500 dark:text-dark-muted hover:text-ink-900 dark:hover:text-dark-text transition-colors">
        <ArrowLeft className="w-4 h-4" /> Back
      </button>

      <PageHeader title="Register Application" subtitle="Formally register a leave request." />

      <div className="flex gap-6 items-start">
        <div className="flex-1 card">
          {employees.length === 0 ? (
            <p className="text-body text-ink-500 dark:text-dark-muted">
              No employees yet. <button className="text-emerald-500 font-medium hover:underline" onClick={() => navigate("/employees")}>Add one</button> or use Import first.
            </p>
          ) : (
            <form onSubmit={handleSubmit} className="space-y-5">
              {saveError && <div className="bg-danger-50 text-danger-500 border border-danger-200 p-3 rounded-md text-body-sm">{saveError}</div>}

              <PersonPicker label="Employee" people={employees} value={formData.employee_id} onChange={(id) => update({ employee_id: id })} />
              <LeaveTiles types={leaveTypes} value={formData.leave_type_id} onChange={(id) => update({ leave_type_id: id })} balances={balances} />

              <div className="grid grid-cols-2 gap-4 pt-2">
                <Input label="Start Date" type="date" value={formData.start_date} onChange={(e) => update({ start_date: e.target.value })} required />
                <Input label="End Date" type="date" min={formData.start_date || undefined} value={formData.end_date} onChange={(e) => update({ end_date: e.target.value })} required />
              </div>

              <Input
                label="Reporting Date (Return to work)" type="date" min={formData.end_date || undefined}
                helperText={reportingTouched ? undefined : "Suggested: next working day after the leave ends, skipping holidays"}
                value={formData.reporting_date}
                onChange={(e) => { setReportingTouched(true); update({ reporting_date: e.target.value }); }}
                required
              />

              <div className="pt-6 border-t border-ink-200 dark:border-dark-border flex justify-end">
                <Button type="submit" isLoading={isSaving} disabled={!canSave} className="w-full sm:w-auto">
                  <Save className="w-4 h-4" /> Save Application
                </Button>
              </div>
            </form>
          )}
        </div>

        <div className="w-80 shrink-0">
          <div className="card bg-ink-50 border-ink-200 dark:bg-dark-surface">
            <h2 className="text-h3 font-semibold text-ink-900 dark:text-dark-text mb-4 flex items-center gap-2">
              Checks {isValidating && <Loader2 className="w-4 h-4 animate-spin text-ink-400" />}
            </h2>

            {balances && formData.leave_type_id && daysDeducted > 0 && (
              <p className="mb-4 rounded-xl bg-emerald-50 px-3 py-2 text-body text-ink-900">
                Balance <strong className="tnum">{balances[formData.leave_type_id] ?? 0}</strong> now, <strong className="tnum">{(balances[formData.leave_type_id] ?? 0) - daysDeducted}</strong> if granted
              </p>
            )}
            {checks.length === 0 ? (
              <p className="text-body-sm text-ink-500 dark:text-dark-muted">Choose the person and the dates to see the checks.</p>
            ) : (
              <div className={`space-y-3 transition-opacity ${isValidating ? "opacity-50" : ""}`}>
                {checks.map((check, idx) => (
                  <div key={idx} className="flex items-start gap-2.5">
                    {check.status === "pass" && <CheckCircle2 className="w-4 h-4 text-success-500 shrink-0 mt-0.5" />}
                    {check.status === "fail" && <XCircle className="w-4 h-4 text-danger-500 shrink-0 mt-0.5" />}
                    {check.status === "warn" && <AlertTriangle className="w-4 h-4 text-warning-500 shrink-0 mt-0.5" />}
                    <span className={`text-body-sm ${check.status === "fail" ? "text-danger-500 font-medium" : check.status === "warn" ? "text-warning-500" : "text-ink-700 dark:text-dark-muted"}`}>
                      {check.message}
                    </span>
                  </div>
                ))}

                {daysDeducted > 0 && (
                  <div className="mt-4 pt-4 border-t border-ink-200 dark:border-dark-border flex justify-between items-center">
                    <span className="text-body font-medium text-ink-900 dark:text-dark-text">Total Deductible Days</span>
                    <span className="text-h2 font-bold text-emerald-500 tnum">{daysDeducted}</span>
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
