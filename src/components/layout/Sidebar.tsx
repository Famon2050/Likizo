import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { NavLink } from "react-router-dom";
import { LOGO_CHANGED } from "../settings/LogoCard";
import { ChartPie, LayoutDashboard, Users, Inbox, FileText, Calendar, CalendarDays, UserMinus, Scale, Mail, BarChart2, Upload, Shield, Settings } from "lucide-react";
import { cn } from "../../lib/cn";
import { STEPS, useTour } from "../../lib/tour";
import appIcon from "../../assets/app-icon.webp";

const navItems = [
  { name: "Dashboard", path: "/", icon: LayoutDashboard },
  { name: "Employees", path: "/employees", icon: Users },
  { name: "Intake", path: "/intake", icon: Inbox },
  { name: "Applications", path: "/applications", icon: FileText },
  { name: "Calendar", path: "/calendar", icon: Calendar },
  { name: "Holidays", path: "/holidays", icon: CalendarDays },
  { name: "Absence", path: "/absence", icon: UserMinus },
  { name: "Balances", path: "/balances", icon: Scale },
  { name: "Messages", path: "/messages", icon: Mail },
  { name: "Reports", path: "/reports", icon: BarChart2 },
  { name: "Analytics", path: "/analytics", icon: ChartPie },
  { name: "Import", path: "/import", icon: Upload },
  { name: "Audit", path: "/audit", icon: Shield },
  { name: "Settings", path: "/settings", icon: Settings },
];

/** The company's own logo and name, read again whenever they are changed. */
function useCompany() {
  const [company, setCompany] = useState({ logo: "", name: "" });
  useEffect(() => {
    const load = () => {
      invoke<{ key: string; value: string }[]>("get_settings").then((rows) => {
        const get = (k: string) => rows?.find((r) => r.key === k)?.value ?? "";
        setCompany({ logo: get("org_logo"), name: get("org_name") });
      }).catch(console.error);
    };
    load();
    window.addEventListener(LOGO_CHANGED, load);
    return () => window.removeEventListener(LOGO_CHANGED, load);
  }, []);
  return company;
}

export function Sidebar() {
  const company = useCompany();
  // the menu entry the tour is talking about gets a ring around it
  const step = useTour((s) => s.step);
  const pointed = step === null ? "" : STEPS[step].path.split("?")[0];
  return (
    <aside className="glass w-[232px] rounded-2xl flex flex-col shrink-0 overflow-hidden">
      <div className="h-16 flex items-center gap-3 px-5">
        <img src={appIcon} alt="" className="w-10 h-10" />
        <span className="text-h2 font-extrabold tracking-tight text-ink-900">Likizo</span>
        {company.logo && <img src={company.logo} alt={company.name || "Company logo"} title={company.name} className="ml-auto h-9 max-w-[60px] object-contain rounded-md bg-white p-0.5" />}
      </div>
      
      <nav className="side-menu flex-1 min-h-0 overflow-y-auto py-2 px-3 space-y-1">
        {navItems.map((item) => (
          <NavLink
            key={item.name}
            to={item.path}
            className={({ isActive }) =>
              cn(
                "flex items-center gap-3 h-9 px-3 rounded-xl text-body font-medium transition-colors",
                isActive ? "bg-brand-primary text-white shadow-e2" : "text-ink-700 hover:bg-ink-100",
                item.path === pointed && "ring-2 ring-emerald-500 ring-inset"
              )
            }
          >
            <item.icon className="w-[18px] h-[18px] shrink-0" />
            {item.name}
          </NavLink>
        ))}
      </nav>
    </aside>
  );
}
