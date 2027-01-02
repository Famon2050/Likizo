import { BadgeCheck, Building2, Calendar, Compass, Database, HardDrive, Info, LayoutGrid, Monitor, PlugZap, Users } from "lucide-react";

export type Tab = "home" | "general" | "leave" | "data" | "google" | "backup" | "signins" | "approvals" | "appearance" | "help" | "about";

export const GROUPS: { name: string; tabs: { id: Tab; label: string; about: string; icon: typeof Building2 }[] }[] = [
  { name: "", tabs: [{ id: "home", label: "Overview", about: "Everything at a glance", icon: LayoutGrid }] },
  { name: "Your workspace", tabs: [
    { id: "general", label: "Organisation", about: "Name, logo and contacts", icon: Building2 },
    { id: "leave", label: "Leave policy", about: "Leave types and how days build up", icon: Calendar },
    { id: "approvals", label: "Approvals", about: "Who approves leave", icon: BadgeCheck },
    { id: "data", label: "Starter data", about: "Regions, holidays, leave types, templates", icon: Database },
  ] },
  { name: "Safety and links", tabs: [
    { id: "backup", label: "Backup", about: "Keep a safe copy of your records", icon: HardDrive },
    { id: "signins", label: "Sign-ins", about: "Who can use Likizo", icon: Users },
    { id: "google", label: "Google", about: "Sign-in and Google Forms", icon: PlugZap },
  ] },
  { name: "Look and help", tabs: [
    { id: "appearance", label: "Appearance", about: "Theme, font, text size, contrast", icon: Monitor },
    { id: "help", label: "Tutorial", about: "Take the guided tour again", icon: Compass },
    { id: "about", label: "About and updates", about: "Version and check for updates", icon: Info },
  ] },
];

export const ALL_TABS = GROUPS.flatMap((g) => g.tabs);
export const isTab = (v: string | null): v is Tab => ALL_TABS.some((t) => t.id === v);

/** What the search box knows about: a setting, the words people might type, and where it lives. */
export const FINDABLE: { label: string; words: string; tab?: Tab; to?: string }[] = [
  { label: "Organisation name", words: "company business", tab: "general" },
  { label: "Logo", words: "picture image report", tab: "general" },
  { label: "Licence number", words: "license registration", tab: "general" },
  { label: "Address, phone and emails", words: "location contact reports email", tab: "general" },
  { label: "Leave types and days", words: "annual sick maternity entitlement carry forward policy", tab: "leave" },
  { label: "Monthly accrual", words: "build up earn automatic", tab: "leave" },
  { label: "Standard data", words: "seed regions holidays templates default days", tab: "data" },
  { label: "Back up and restore", words: "copy safe passphrase recover", tab: "backup" },
  { label: "Approvers", words: "approval boss manager head department send leave card", tab: "approvals" },
  { label: "Add another person", words: "user second login staff sign-in officer", tab: "signins" },
  { label: "Google sign-in and Forms", words: "account link", tab: "google" },
  { label: "Theme", words: "dark light colour color savanna graphite", tab: "appearance" },
  { label: "Font and text size", words: "bigger smaller letters typeface", tab: "appearance" },
  { label: "Contrast and movement", words: "accessibility readable animation background", tab: "appearance" },
  { label: "Tutorial", words: "tour help guide start", tab: "help" },
  { label: "Check for updates", words: "version upgrade new about", tab: "about" },
  { label: "Password", words: "security change", to: "/profile?tab=security" },
  { label: "Account recovery", words: "forgot reset code question", to: "/profile?tab=recovery" },
  { label: "Email server", words: "smtp imap mail notifications", to: "/messages/email?tab=settings" },
  { label: "SMS setup", words: "text message token key sender provider njiwa wesendsms switch", to: "/messages/sms?tab=settings" },
  { label: "Public holidays", words: "dates eid calendar", to: "/holidays" },
];
