import { useEffect, useRef, useState } from "react";
import { Search, LogOut, CalendarDays } from "lucide-react";
import { format } from "date-fns";
import { useAuthStore } from "../../lib/store";
import { useNavigate } from "react-router-dom";
import { NotificationDropdown } from "./NotificationDropdown";
import { ThemeMenu } from "./ThemeMenu";

export function Topbar() {
  const { user, setUser } = useAuthStore();
  const navigate = useNavigate();
  const [query, setQuery] = useState("");
  const searchRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); searchRef.current?.focus(); }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, []);

  const initials = user?.full_name ? user.full_name.split(" ").map(n => n[0]).join("").substring(0, 2).toUpperCase() : "??";

  return (
    <header className="glass h-16 rounded-2xl flex items-center justify-between gap-4 px-4 shrink-0 relative z-50">
      <div className="relative w-full max-w-md">
        <Search className="w-4 h-4 text-ink-500 absolute left-3 top-1/2 -translate-y-1/2" />
        <input ref={searchRef} type="text" aria-label="Search employees" placeholder="Search employees, then press Enter" value={query} onChange={(e) => setQuery(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && query.trim()) navigate(`/employees?q=${encodeURIComponent(query.trim())}`); }} className="input h-10 pl-9 pr-16 text-body rounded-xl" />
        <kbd className="absolute right-3 top-1/2 -translate-y-1/2 text-micro font-mono text-ink-500">Ctrl K</kbd>
      </div>

      <div className="flex items-center justify-end gap-2 shrink-0">
        <span className="flex items-center gap-2 h-9 px-3 mr-1 rounded-xl border border-ink-200 text-body-sm text-ink-700">
          <CalendarDays className="w-4 h-4" /> {format(new Date(), "EEE, d MMM yyyy")}
        </span>

        <ThemeMenu />

        {/* New Notification Dropdown */}
        <NotificationDropdown />

        <div className="w-px h-6 bg-ink-200 dark:bg-dark-border mx-1"></div>

        <div className="flex items-center gap-2">
          <button onClick={() => navigate("/profile")} className="flex items-center gap-2 hover:bg-ink-50 dark:hover:bg-dark-bg p-1.5 rounded-md transition-colors">
            {user?.avatar ? (
              <img src={user.avatar} alt="Profile" className="w-8 h-8 rounded-full object-cover shadow-sm" />
            ) : (
              <div className="w-8 h-8 rounded-full bg-emerald-50 text-emerald-500 flex items-center justify-center font-bold text-body-sm">{initials}</div>
            )}
            <div className="hidden sm:flex flex-col items-start mr-2 text-left">
              <span className="text-body-sm font-medium text-ink-900 dark:text-dark-text leading-tight">{user?.full_name}</span>
              <span className="text-micro text-ink-500 leading-tight">{user?.role}</span>
            </div>
          </button>
          
          <button onClick={() => setUser(null)} className="p-2 text-ink-500 hover:bg-danger-50 dark:hover:bg-red-900/30 hover:text-danger-500 rounded-md transition-colors" title="Sign Out">
            <LogOut className="w-4 h-4" />
          </button>
        </div>
      </div>
    </header>
  );
}
