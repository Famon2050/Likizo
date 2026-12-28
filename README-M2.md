# Likizo — Milestone 2 (Core engine: Intake, Employees, Balances, Import)

## Apply (project root, after M1)
    unzip -o likizo-milestone-2.zip
    pnpm tauri dev

No new dependencies. Includes the wizard follow-up you asked for.

## Wizard follow-up
`AuthLayout.tsx` is now `h-screen overflow-hidden` and `SetupWizard.tsx` uses a compact two-column
layout (avatar picker is the round icon at the top), so the Create Workspace screen fits without scrolling.

## What changed
| File | Change |
|------|--------|
| src-tauri/src/applications/mod.rs | Full rewrite (see below) |
| src-tauri/src/policy/mod.rs | `is_weekend`, holiday counting, no panic at date limits |
| src-tauri/src/lib.rs | `bulk_import_employees` now returns an import summary |
| src/lib/importParser.ts | NEW: header detection, fuzzy column matching, safe date/number parsing |
| src/pages/Import.tsx | Preview + column-mapping screen before anything is saved |
| src/pages/EmployeeProfile.tsx | Full leave history + ledger tabs, safe dates, status colours |
| src/pages/RegisterApplication.tsx | Validation panel state fixed |
| src/pages/SetupWizard.tsx, src/components/layout/AuthLayout.tsx | No-scroll wizard |

### Bugs fixed in the engine
* **Import crashed on the first duplicate employee ID** and aborted everything. Each row now runs in its own
  savepoint: duplicates / bad rows are skipped and reported, the rest import.
* **History references (`LV-HIST-…`) collided** (they used the timestamp prefix of a UUID) -> UNIQUE crash.
  Now sequential.
* Random `TMP-xxxx` codes could collide; now guaranteed unique (also in Intake).
* Imported history used a fixed 1 day and status Approved (which made old leave show as "Overdue Returns").
  Days are now computed (weekends + holidays excluded); past leave is saved as *Returned*.
  Opening balance is NOT deducted again (it already reflects past leave).
* Import no longer drops the opening balance when no "Annual" leave type exists (it is created).
* Removed the hard-coded "zanzibar" row skip and the hard-coded Male / Dar es Salaam / today defaults.
  Heading rows ("Zanzibar") are detected generically and used as the location for rows below.
* `validate_application`: weekends + public holidays excluded (shows how many holidays), zero-working-day
  requests fail, balance accounts for days already pending, overlap covers Returned/Absent too,
  reporting-date-on-weekend warning, policy rules (notice / max consecutive) when configured,
  bad dates return a failed check instead of an error.
* `register_application` re-validates on the server and uses the server's day count (the browser value is ignored).
  Reference numbers use MAX+1 per year.
* `get_employee_profile` returns history from `applications` AND the ledger from `ledger_entries`.
* `confirm_return` only accepts approved leave; deleted rows are filtered everywhere.

## Import: what the parser understands
Header on any row (title lines above are fine) · typos ("Employe Id") · many synonyms ("Staff Name", "Duty Station", "Sex", "DOJ") ·
dates as Excel serials, `05/03/2025`, `5.3.25`, `2025-03-05`, `5 Mar 2025`, `March 5th, 2025` (day-first unless a part is > 12) ·
numbers like `12,5` / `1,234.5` / `7 days` / `N/A` · total rows ignored · one employee on several rows = several leaves ·
optional columns: Leave start / Leave end / Reporting date / Leave type.
Nothing is saved until you press Import, and you can change any column mapping first.

## Please test
1. Import your real Excel file: check the preview, fix any column, import. Then import it again: everything should be skipped, nothing crashes.
2. Open an imported employee: Leave History + Ledger tabs populated, joined date correct (or "—").
3. Applications -> Register: pick dates spanning a weekend; days exclude it; a too-large request shows a red check and cannot be saved.
4. Wizard screen fits the window without scrolling.

## Still open (later milestones)
Email recipients are still the placeholder `employee@example.com` (employees have no email column) — M3.
Seed buttons / CSV export — M3 / M4. `pnpm build` still stops on unused imports in M3–M5 files.
