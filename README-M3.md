# Likizo — Milestone 3 (Settings, SMTP & data seeding)

## Apply (project root, after M1 and M2)
    unzip -o likizo-milestone-3.zip
    pnpm tauri dev

No new dependencies. On first start your existing database upgrades itself (migration 2 adds an
`email` column to employees); nothing is lost. These files replace the M2 versions of
`applications/mod.rs`, `lib.rs`, `EmployeeProfile.tsx` and `importParser.ts`.

## What changed
| File | Change |
|------|--------|
| src-tauri/src/email/mod.rs | Rewritten: real SMTP (STARTTLS / SSL / none), template rendering, queue, test mail |
| src-tauri/src/seed/mod.rs | NEW: locations, 2026 holidays, leave types (idempotent) |
| src-tauri/src/lib.rs | Seed + email commands; async mail commands that never hold the DB lock while sending |
| src-tauri/src/db/migrations.rs | Migration 2: `employees.email` |
| src-tauri/src/applications/mod.rs | Receipt / approval / rejection emails use the templates and the employee's address; SMTP password masked; settings validated |
| src-tauri/src/catalog/mod.rs | Email when creating an employee |
| src/pages/Settings.tsx | Persisting save with verification, new **Email (SMTP)** tab, seeding tab with results |
| src/pages/Emails.tsx | Status tiles, preview, error reasons, retry, placeholder picker, load templates |
| src/pages/EmployeeProfile.tsx | Editable email address |
| src/components/employees/AddEmployeeModal.tsx | Email field |
| src/lib/importParser.ts | Imports an "Email" column |

## Why things were broken
* **Settings did not persist**: the `save_settings` command was never registered in the stub `lib.rs` (fixed in M1);
  here the save is also transactional, validated, re-read from the database and shown as "Unsaved changes" until stored.
* **SMTP could never work**: the old code always used implicit TLS (port 465) while connecting on 587, held the database
  lock during the whole send (freezing the app), and queued every message to the hard-coded `employee@example.com`.
* Employees had no email address at all. Now: add it when creating, in the import file, or on the profile page.
  Employees without an address get a visible grey "skipped" entry (not a silent loss).

## How email works now
1. Register / approve / reject a leave request -> the matching template is rendered (`{{employee_name}}`, `{{reference}}`,
   `{{start_date}}` ...) and queued. Edit wording in Email Center -> Templates; plain text keeps its line breaks, HTML is allowed.
2. **Process Queue** sends. Failures show the server's reason; **Retry failed** requeues them.
3. Settings -> Email (SMTP): server, port, security, username, password, From name/address, **Test connection** and **Send test email**.
   The password is stored only inside the encrypted database and is never sent back to the screen.

Common settings: Gmail `smtp.gmail.com` + STARTTLS 587 (app password) · Microsoft 365 `smtp.office365.com` + STARTTLS 587.

## Seeding (Settings -> Data Seeding; safe to press repeatedly)
* **31 locations**: Tanzania has 31 regions (26 Mainland + 5 Zanzibar), so that is what is seeded, not 30.
* **17 public holidays for 2026**. Eid al-Fitr, Eid al-Adha and Maulid depend on moon sighting and sources differ by a day,
  so they are labelled "(provisional)". Union Day (26 Apr) falls on a Sunday; I did not add a Monday substitute because sources disagree.
  There is no holiday editor yet, so please verify against the official government notice.
* **8 leave types**: Annual, Sick, Maternity, Paternity (3), Compassionate (4), Study, Unpaid, Emergency; Annual/Sick/Maternity entitlements
  come from Settings -> Leave Policies (maternity default is now 84 days).
* **15 email templates**; edited templates are never overwritten.

## Verified
Rust unit tests (seeds, rendering, recipients, masking, failure handling) and a real SMTP conversation with a local test server
(multipart plain+HTML message, correct sender, UTF-8 subject). The full Tauri crate compiles without warnings; the frontend typechecks and builds.
**Not tested here**: STARTTLS/SSL against a real provider — please run "Send test email" with your actual mail account.

## Please test
1. Settings -> Email: fill in your SMTP details -> Send test email to yourself. Close and reopen the app: values are still there (password shows as dots).
2. Data Seeding -> Seed all; press again -> "Already up to date".
3. Add an employee with an email, register a leave request for them -> Email Center shows it queued -> Process Queue -> it arrives.
4. Register leave for an employee without an email -> grey "skipped" row explaining why.

## Still open
Calendar colours expect a "Maternity / Paternity" type name (now two types) — handled in M4. `pnpm build` stops on unused imports in Absence/Calendar/Footer/Gallery — M4/M5.
