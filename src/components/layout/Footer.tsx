import { TermsLink } from "../ui/TermsLink";
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { ShieldCheck, Wifi, WifiOff } from "lucide-react";

const EVERY = 30_000;

/** Whether the internet answers, asked every half minute and whenever the computer says the network changed. */
function useOnline() {
  const [online, setOnline] = useState<boolean | null>(null);
  useEffect(() => {
    let alive = true;
    let latest = 0;
    const check = () => {
      const turn = ++latest;
      invoke<boolean>("check_connection").then((v) => { if (alive && turn === latest) setOnline(v === true); }).catch(() => { if (alive && turn === latest) setOnline(false); });
    };
    const lost = () => { latest++; setOnline(false); };
    check();
    const timer = setInterval(check, EVERY);
    window.addEventListener("online", check);
    window.addEventListener("offline", lost);
    return () => { alive = false; clearInterval(timer); window.removeEventListener("online", check); window.removeEventListener("offline", lost); };
  }, []);
  return online;
}

export function Footer() {
  const [version, setVersion] = useState("");
  const online = useOnline();
  useEffect(() => { getVersion().then(setVersion).catch(() => setVersion("")); }, []);

  return (
    <footer className="glass h-9 rounded-xl flex items-center justify-between px-4 shrink-0 text-micro text-ink-700">
      <span className="flex items-center gap-1.5">Likizo{version ? ` v${version}` : ""}<ShieldCheck className="w-3.5 h-3.5 text-success-500" /> Records are encrypted on this computer<TermsLink className="ml-3" /></span>
      <span role="status" className="flex items-center gap-1.5">
        {online === null ? "Checking the connection…" : online
          ? <><Wifi className="w-3.5 h-3.5 text-success-500" /> Online: connected to the internet</>
          : <><WifiOff className="w-3.5 h-3.5 text-warning-500" /> Offline: records still work, messages wait in the outbox</>}
      </span>
    </footer>
  );
}
