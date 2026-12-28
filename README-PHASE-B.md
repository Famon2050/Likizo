# Likizo — Phase B: backup & restore, cancel/amend leave, accrual

Apply from the project root (after M1–M5, the themes zip and Phase A):

    unzip -o likizo-phase-b.zip
    pnpm tauri dev

No new dependencies. Your database upgrades itself on first start (migration 4 adds carry-forward columns).

## 1. Backup & Restore (Settings -> Backup & Restore)
* **Create backup**: an encrypted copy of the whole database (employees, leave, balances, settings, users) protected by a
  passphrase *you* choose, saved in your Downloads folder as `likizo-backup-DATE.likizobak`. The file is re-opened and checked
  straight after it is written; if the check fails it is deleted and you are told.
* Because the passphrase (not this computer's keyring) protects the file, a backup can be **restored on another computer**:
  copy the file into that computer's Downloads folder, open Backup & Restore, press Refresh.
* **Restore** needs the passphrase and an explicit confirmation. Your current data is **never deleted**: it is kept next to the
  database as `likizo.db.before-restore-<time>`. If anything fails mid-way, the swap is rolled back and your data is untouched.
  Backups from an older version are upgraded automatically; backups from a newer version, wrong passphrases and files that are not
  Likizo backups are refused with a clear message.
* The Dashboard shows a reminder when there is no backup, or the last one is over 30 days old.

## 2. Cancel and change approved leave (Applications -> open a request)
* **Cancel leave** (pending or approved): approved leave gives its days back to the balance; the employee gets the "Leave Cancelled" email.
  Closed leave (returned/absent/rejected) cannot be cancelled.
* **Change dates**: live checks as you type (working days, balance, overlaps; the request is not counted against itself).
  For approved leave the balance is corrected by the difference, with a clear ledger entry ("Leave Amended ... 3 to 5 days").
* **Timeline tab**: the full history of the request (registered, approved, dates changed, cancelled, return confirmed).
* Cancelled leave disappears from the calendar and frees the dates again.

## 3. Automatic accrual and carry-forward (Settings -> Leave Policies)
* Per leave type choose **Accrual**: Off / Monthly (days per year / 12 on the 1st) / Yearly (full amount each January), plus
  **carry-forward**: a maximum number of days and an optional expiry (e.g. carried days expire after 3 months).
* **Turning it on is safe**: accrual starts *next month*; existing balances are never double counted. Preview shows what would
  be posted; Run now posts it. Likizo also catches up automatically when it opens, and every posting is idempotent
  (running twice or after months away never duplicates).
* Rules: a month counts for people who had joined by the 1st; joiners get a prorated yearly grant; December absorbs rounding for
  people who accrued all 12 months; at year end unused days beyond the carry cap (all of them, if the type does not carry) expire.

## Fixed along the way
* Settings now follows `?tab=` when the link changes while the page is already open (found by the screenshot check).

## Verified
36 backend tests pass against the real **SQLCipher** build (encryption of the backup file, wrong passphrase, rollback of a failed
restore, wrong-key staging file, newer/foreign backups, restoring an older-schema backup, cancel/amend balance maths, accrual
idempotency, rounding, joiners, year end, carry cap and expiry). `cargo clippy --all-targets -D warnings` and `pnpm build` are clean;
the new screens were rendered and checked visually.
**Not verified on your machine:** restoring while the real keyring is in use (the logic is tested with the same key handling,
but please try one backup + restore on a copy of your data first).

## Please test
1. Settings -> Backup: create a backup, then restore it (the sign-in screen appears; your old data is kept aside).
2. Approve a leave, change its dates (watch the balance), then cancel it (balance returns, email queued).
3. Settings -> Leave Policies: set Annual to Monthly with carry limit 5 / expire after 3 months, press Turn on, Preview.

---
# UPDATED ROADMAP (after reviewing your two uploaded code bases)

What the uploads are: **likizo-code** is a much larger Likizo lineage (v0.16: roles & permissions, idle lock and sign-in lockout,
command palette, global search, saved views, bulk edit / duplicate merge, attachments, audit diff, scheduled emails, help centre).
**LeaveDesk** is a separate Django app (year-view calendar, import evidence, printable leave form, Excel exports, change requests).
They are different architectures, so I will re-build their best ideas natively in this app (same look, same tests) rather than paste code.

| Phase | Theme | Contents |
|-------|-------|----------|
| **B** (this zip) | Safety & lifecycle | backup/restore, cancel/amend + timeline, accrual + carry-forward |
| **C** | Look & feel | contrast audit on all themes; heatmap green -> yellow -> red; **one superior new theme**; themes also apply to Login / Create Workspace; **marvellous first-start experience** (animated splash + guided setup); **fantastic calendar** (month / week / year views, filters, legend, drag-free quick view); greetings on the dashboard; tasteful animations; general UI polish |
| **D** | Email & settings | **provider presets** (Gmail, Yahoo, Outlook/Microsoft 365, iCloud, Zoho, custom) with saved encrypted credentials; **auto-send queued emails** after a configurable delay; return / overdue reminders; redesigned, simpler Settings |
| **E** | People depth | richer employee profile; **photos**; **documents vault** (health certificates, evidence, contracts) with types, expiry dates and reminders; duplicate finder / merge and bulk edit |
| **F** | Security & governance | users with roles & permissions; sign-in lockout; idle lock; forced password change; audit diff viewer; import rollback |
| **G** | Productivity & output | command palette + global search + shortcuts; saved views / filters; printable leave form (PDF); Excel exports; help centre |
| **H** | Release | full regression, clippy / audit, `.deb` build, final docs |
