import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Link, Navigate, useParams, useSearchParams } from "react-router-dom";
import { ArrowLeft } from "lucide-react";
import { PageHeader } from "../components/ui/PageHeader";
import { Tabs } from "../components/ui/Tabs";
import { LoadError, Skeleton } from "../components/ui/States";
import { Compose } from "../components/messages/Compose";
import { Outbox } from "../components/messages/Outbox";
import { Templates } from "../components/messages/Templates";
import { Inbox, type Mail } from "../components/messages/Inbox";
import { ProviderSwitch } from "../components/messages/ProviderSwitch";
import { SuiteSettings } from "../components/messages/SuiteSettings";
import { newDraft, type MessageSetup, type Suite } from "../lib/messaging";

function SuitePage({ suite }: { suite: Suite }) {
  const [params, setParams] = useSearchParams();
  const tab = params.get("tab") ?? (suite === "email" ? "inbox" : "sent");
  const [setup, setSetup] = useState<MessageSetup | null>(null);
  const [signature, setSignature] = useState("");
  const [error, setError] = useState("");
  // kept here so that switching tabs does not lose a half-written message
  const [draft, setDraft] = useState(() => newDraft(suite));
  const [sent, setSent] = useState("");

  const load = useCallback(() => {
    setError("");
    invoke<MessageSetup>("get_message_setup").then(setSetup).catch((e) => setError(String(e)));
    invoke<{ key: string; value: string }[]>("get_settings")
      .then((rows) => setSignature(rows.find((r) => r.key === `${suite}_signature`)?.value ?? ""))
      .catch((e) => setError(String(e)));
  }, [suite]);
  useEffect(load, [load]);

  const go = (id: string) => { if (id !== "sent") setSent(""); setParams({ tab: id }, { replace: true }); };
  const reply = (mail: Mail) => {
    if (!mail.employeeId) return;
    const subject = /^re:/i.test(mail.subject) ? mail.subject : `Re: ${mail.subject}`;
    setDraft({ ...newDraft("email"), audience: { kind: "people", department: "", employeeIds: [mail.employeeId] }, subject });
    go("new");
  };

  const tabs = setup ? [
    ...(suite === "email" ? [{ id: "inbox", label: "Inbox", content: <Inbox onReply={reply} /> }] : []),
    { id: "sent", label: "Sent and outbox", content: <Outbox suite={suite} first={sent} /> },
    { id: "new", label: suite === "email" ? "New email" : "New text", content: <Compose draft={draft} setDraft={setDraft} setup={setup} signature={signature} onQueued={(text) => { setSent(text); setDraft(newDraft(suite)); setParams({ tab: "sent" }, { replace: true }); }} /> },
    { id: "templates", label: "Templates", content: <Templates suite={suite} /> },
    { id: "settings", label: "Settings", content: <SuiteSettings suite={suite} setup={setup} signature={signature} onSignature={setSignature} onChanged={load} /> },
  ] : [];

  return (
    <div className="space-y-4">
      <Link to="/messages" className="inline-flex items-center gap-1.5 text-body-sm font-medium text-ink-700 hover:underline"><ArrowLeft className="w-4 h-4" /> Messages</Link>
      <PageHeader title={suite === "email" ? "Email suite" : "SMS suite"} subtitle={suite === "email" ? "Your inbox, what you have sent, and the wording you reuse." : "Text messages sent through your SMS provider. Replies are not received."} />
      {error && <LoadError message={error} onRetry={load} />}
      {!setup && !error && <Skeleton label="Loading the suite" />}
      {setup && suite === "sms" && <ProviderSwitch setup={setup} onChanged={load} />}
      {setup && <Tabs value={tab} onChange={go} tabs={tabs} />}
    </div>
  );
}

export function MessageSuite() {
  const { suite } = useParams();
  if (suite !== "email" && suite !== "sms") return <Navigate to="/messages" replace />;
  // a fresh page per suite, so one suite's draft never shows in the other
  return <SuitePage key={suite} suite={suite} />;
}
