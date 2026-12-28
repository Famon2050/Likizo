import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { X, MapPin, BadgeCheck } from "lucide-react";
import { Button } from "../ui/Button";
import { Input } from "../ui/Input";
import { Modal } from "../ui/Modal";

interface LeaveType {
  id: string;
  name: string;
}

interface EmployeeContext {
  id: string;
  employee_id: string;
  full_name: string;
  location_name: string | null;
}

export function AdjustBalanceModal({ employee, onClose, onSuccess }: { employee: EmployeeContext, onClose: () => void, onSuccess: () => void }) {
  const [leaveTypes, setLeaveTypes] = useState<LeaveType[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState("");

  const [formData, setFormData] = useState({
    leave_type_id: "",
    amount: "",
    reason: "",
  });

  useEffect(() => {
    invoke<LeaveType[]>("get_leave_types").then((res) => {
      setLeaveTypes(res);
      if (res.length > 0) setFormData(prev => ({ ...prev, leave_type_id: res[0].id }));
    });
  }, []);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setIsLoading(true);
    setError("");

    try {
      await invoke("adjust_balance", {
        adj: {
          employee_id: employee.id,
          leave_type_id: formData.leave_type_id,
          amount: parseFloat(formData.amount),
          reason: formData.reason,
        }
      });
      onSuccess();
    } catch (err) {
      setError(String(err));
      setIsLoading(false);
    }
  };

  return (
    <Modal label="Adjust balance" onClose={onClose}>
      <div className="bg-white rounded-xl shadow-e3 w-full max-w-md overflow-hidden">
        <div className="flex items-center justify-between p-6 border-b border-ink-200">
          <h2 className="text-h2 font-bold text-ink-900">Adjust Balance</h2>
          <button type="button" onClick={onClose} aria-label="Close" className="p-2 hover:bg-ink-100 rounded-md text-ink-500"><X className="w-5 h-5" /></button>
        </div>

        <form onSubmit={handleSubmit} className="p-6 space-y-5">
          {/* Employee Context Summary */}
          <div className="bg-ink-50 p-4 rounded-lg border border-ink-200 space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-label text-ink-500">Employee</span>
              <span className="text-body font-medium text-ink-900">{employee.full_name}</span>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-label text-ink-500">Employee ID</span>
              <span className="text-body font-mono text-ink-700 flex items-center gap-1">
                <BadgeCheck className="w-3 h-3 text-emerald-500" /> {employee.employee_id}
              </span>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-label text-ink-500">Location</span>
              <span className="text-body text-ink-700 flex items-center gap-1">
                <MapPin className="w-3 h-3 text-ink-400" /> {employee.location_name || "Not Assigned"}
              </span>
            </div>
          </div>

          {error && <div className="bg-danger-50 text-danger-500 p-3 rounded-md text-sm">{error}</div>}

          <div className="flex flex-col gap-1.5">
            <label className="text-label text-ink-700 font-medium">Leave Type</label>
            <select
              className="input"
              value={formData.leave_type_id}
              onChange={(e) => setFormData({ ...formData, leave_type_id: e.target.value })}
              required
            >
              {leaveTypes.map(lt => <option key={lt.id} value={lt.id}>{lt.name}</option>)}
            </select>
          </div>

          <Input
            label="Amount of Days (+/-)"
            type="number"
            step="1"
            placeholder="e.g. 28 or -2"
            value={formData.amount}
            onChange={(e) => setFormData({ ...formData, amount: e.target.value })}
            required
          />
          <Input
            label="Reason (Mandatory)"
            placeholder="e.g. Correction of misread form"
            value={formData.reason}
            onChange={(e) => setFormData({ ...formData, reason: e.target.value })}
            required
          />

          <div className="pt-4 flex justify-end gap-3">
            <Button type="button" variant="ghost" onClick={onClose}>Cancel</Button>
            <Button type="submit" isLoading={isLoading}>Save Adjustment</Button>
          </div>
        </form>
      </div>
    </Modal>
  );
}
