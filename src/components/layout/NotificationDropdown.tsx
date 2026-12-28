import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Bell, CheckCircle2, Clock } from "lucide-react";
import { useNavigate } from "react-router-dom";

interface PendingRequest {
  id: string;
  employee_name: string;
  leave_type: string;
  days_deducted: number;
}

interface AuditEntry {
  id: string;
  action: string;
  details: string;
}

interface DashboardSummary {
  pending_applications: number;
  pending_requests_list: PendingRequest[];
  audit_logs: AuditEntry[];
}

interface Notification {
  id: string;
  title: string;
  description: string;
  type: "approval" | "info";
  link: string;
}

const READ_KEY = "likizo_read_notifications";
const REFRESH_MS = 60_000;

function loadRead(): Set<string> {
  try {
    const raw = localStorage.getItem(READ_KEY);
    return new Set(raw ? (JSON.parse(raw) as string[]) : []);
  } catch {
    return new Set();
  }
}

function saveRead(ids: Set<string>) {
  try {
    // keep the list from growing forever
    localStorage.setItem(READ_KEY, JSON.stringify([...ids].slice(-200)));
  } catch { /* storage unavailable */ }
}

export function NotificationDropdown() {
  const [isOpen, setIsOpen] = useState(false);
  const [notifications, setNotifications] = useState<Notification[]>([]);
  const [pendingTotal, setPendingTotal] = useState(0);
  const [readIds, setReadIds] = useState<Set<string>>(loadRead);
  const dropdownRef = useRef<HTMLDivElement>(null);
  const navigate = useNavigate();

  const refresh = useCallback(() => {
    invoke<DashboardSummary>("get_dashboard_summary")
      .then((data) => {
        const notes: Notification[] = [];

        data.pending_requests_list.forEach((req) => {
          notes.push({
            id: `app-${req.id}`,
            title: "Leave Approval Pending",
            description: `${req.employee_name} requested ${req.days_deducted} day(s) of ${req.leave_type}.`,
            type: "approval",
            link: `/applications/${req.id}`,
          });
        });

        data.audit_logs.slice(0, 3).forEach((log) => {
          notes.push({
            id: `log-${log.id}`,
            title: "System Activity",
            description: log.details,
            type: "info",
            link: "/audit",
          });
        });

        setNotifications(notes);
        setPendingTotal(data.pending_applications);
      })
      .catch(console.error);
  }, []);

  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, REFRESH_MS);
    return () => clearInterval(timer);
  }, [refresh]);

  useEffect(() => {
    function handleClickOutside(event: MouseEvent) {
      if (dropdownRef.current && !dropdownRef.current.contains(event.target as Node)) setIsOpen(false);
    }
    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, []);

  const unreadApprovals = notifications.filter((n) => n.type === "approval" && !readIds.has(n.id)).length;
  // Badge: pending requests we haven't acknowledged (never less than what is visible).
  const badgeCount = unreadApprovals === 0 ? 0 : Math.max(unreadApprovals, Math.min(pendingTotal, 99));

  const markAllRead = () => {
    const next = new Set(readIds);
    notifications.forEach((n) => next.add(n.id));
    setReadIds(next);
    saveRead(next);
  };

  const toggleOpen = () => {
    if (!isOpen) refresh();
    setIsOpen(!isOpen);
  };

  const handleNotificationClick = (n: Notification) => {
    const next = new Set(readIds);
    next.add(n.id);
    setReadIds(next);
    saveRead(next);
    setIsOpen(false);
    navigate(n.link);
  };

  return (
    <div className="relative" ref={dropdownRef}>
      <button
        onClick={toggleOpen}
        aria-label="Notifications"
        className="relative p-2 text-ink-500 dark:text-dark-muted hover:bg-ink-50 dark:hover:bg-dark-bg rounded-full transition-colors"
      >
        <Bell className="w-5 h-5" />
        {badgeCount > 0 && (
          <span className="absolute -top-0.5 -right-0.5 min-w-[18px] h-[18px] px-1 bg-danger-500 text-white text-[10px] font-bold rounded-full flex items-center justify-center border-2 border-white dark:border-dark-surface">
            {badgeCount}
          </span>
        )}
      </button>

      {isOpen && (
        <div className="absolute right-0 mt-2 w-80 bg-white dark:bg-dark-surface border border-ink-200 dark:border-dark-border rounded-xl shadow-e3 z-50 overflow-hidden">
          <div className="p-3 border-b border-ink-200 dark:border-dark-border bg-ink-50 dark:bg-dark-bg flex justify-between items-center">
            <span className="text-label font-semibold text-ink-900 dark:text-dark-text">
              Notifications{pendingTotal > 0 ? ` · ${pendingTotal} pending` : ""}
            </span>
            <button onClick={markAllRead} className="text-micro text-emerald-500 hover:underline">
              Mark all as read
            </button>
          </div>

          <div className="max-h-80 overflow-y-auto">
            {notifications.length === 0 ? (
              <p className="p-6 text-center text-body-sm text-ink-500 dark:text-dark-muted">No new notifications</p>
            ) : (
              notifications.map((n) => {
                const unread = !readIds.has(n.id);
                return (
                  <button
                    type="button"
                    key={n.id}
                    onClick={() => handleNotificationClick(n)}
                    className={`w-full text-left p-4 border-b border-ink-100 dark:border-dark-border hover:bg-ink-50 dark:hover:bg-dark-bg transition-colors cursor-pointer flex gap-3 ${unread ? "" : "opacity-60"}`}
                  >
                    {n.type === "approval" ? (
                      <Clock className="w-5 h-5 text-warning-500 shrink-0" />
                    ) : (
                      <CheckCircle2 className="w-5 h-5 text-success-500 shrink-0" />
                    )}
                    <div className="min-w-0">
                      <p className="text-body-sm text-ink-900 dark:text-dark-text font-medium">{n.title}</p>
                      <p className="text-micro text-ink-500 dark:text-dark-muted mt-1 break-words">{n.description}</p>
                    </div>
                  </button>
                );
              })
            )}
          </div>
        </div>
      )}
    </div>
  );
}
