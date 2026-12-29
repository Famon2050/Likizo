import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Link } from "react-router-dom";
import { Download } from "lucide-react";

const EVERY = 6 * 60 * 60 * 1000;

/** Looks for a new version on opening and a few times a day. Silent when there is none or no internet. */
export function UpdateBanner() {
  const [found, setFound] = useState<{ version: string; notes: string } | null>(null);

  useEffect(() => {
    const check = () => { invoke<{ version: string; notes: string } | null>("check_update").then((v) => setFound(v?.version ? v : null)).catch(() => {}); };
    check();
    const timer = setInterval(check, EVERY);
    return () => clearInterval(timer);
  }, []);

  if (!found) return null;
  return (
    <div role="status" className="mb-5 bg-emerald-50 text-ink-900 border border-emerald-500 p-3 rounded-lg flex items-center gap-3 text-body-sm">
      <Download className="w-4 h-4 shrink-0" />
      <span className="flex-1">Update available: Likizo {found.version}.</span>
      <Link to="/settings?tab=about" className="font-semibold underline whitespace-nowrap">See what is new and update</Link>
    </div>
  );
}
