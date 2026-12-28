# Likizo — Milestone 4 (Absence, Calendar & Reports)

## Apply (project root, after M1–M3)
    unzip -o likizo-milestone-4.zip
    pnpm tauri dev

No new dependencies, no database migration. These replace the M3 versions of `lib.rs`,
`applications/mod.rs` and `catalog/mod.rs`.

## What changed
| File | Change |
|------|--------|
| src-tauri/src/reports/mod.rs | NEW: native CSV export for the four reports |
| src-tauri/src/lib.rs | `export_report` and `get_holidays` commands |
| src-tauri/src/applications/mod.rs | Absence lifecycle fixed (see below) |
| src-tauri/src/catalog/mod.rs | `get_holidays` for the calendar |
| src/pages/Calendar.tsx | Real heatmap, holidays, day details, 6-week months |
| src/pages/Absence.tsx | Three sections, errors shown, resolve absent people |
| src/pages/Reports.tsx | Month picker, saved path + row count, errors shown |

## Bugs fixed
* **Heatmap showed no data.** The statistics only counted leave still in status "Approved"; the moment someone's return was
  confirmed (Returned / Returned (Late) / Absent) their leave vanished from every chart. They now count all taken leave.
  The Heatmap tab is now a genuine day-by-day heatmap of the visible month (darker = more people on leave, peak shown),
  with the three all-time ranking cards underneath.
* **Absence status didn't update / people disappeared.** `confirm_return` was not registered until M1, and once someone was marked
  *Absent* they dropped off the page forever. Now an **Absent** person stays in a "Marked Absent" section with a
  "They're back" button (Returned late). Closed records can't be closed twice, errors are shown in the dialog instead of the console,
  and "Due back today" / "N days overdue" are shown. The audit entry records the date of the confirmation.
* **CSV export failed.** Reports are written by Rust straight into your real Downloads folder (not a hard-coded
  `/home/user/Downloads`; on Kali that is `~/Downloads`; it falls back to `~/Downloads`, then the app data folder).
  Files: `likizo-leave-liability-DATE.csv`, `likizo-absence-YYYY-MM.csv`, `likizo-balances-DATE.csv`, `likizo-audit-trail-DATE.csv`.
  They open correctly in Excel (UTF-8 BOM), an existing file is never overwritten (`-2`, `-3` ...), and any text starting with
  `= + - @` is neutralised so imported names can't run as spreadsheet formulas.
* Calendar: leave-type colours matched on the old combined "Maternity / Paternity" name (now two types); month grid assumed 5 rows
  (6-week months overflowed); dates were parsed in a way that can shift a day in some time zones. Public holidays are now shown,
  click any day for the full list of who is away, and pending (dashed) / absent (red ring) leave is labelled in a legend.

## Report contents
* **Liability**: employee, department, location, leave type, days owed (balances > 0).
* **Monthly absence**: pick a month; every approved/returned/absent leave touching it, total days and *working days inside that month* (weekends/holidays excluded).
* **Balances**: one column per leave type for every employee.
* **Audit trail**: complete log, newest first.

## Verified
Rust tests: report contents (including the injection guard, BOM, no-overwrite, month filter), the full absence lifecycle
(approved -> absent -> returned late, double-close rejected), statistics after return, holidays query. Frontend typechecks
(no errors in any M4 file) and builds; the whole Tauri crate compiles without warnings.
**Not tested**: the screens themselves in the running app, and the export folder lookup through Tauri's path resolver on your Kali machine.

## Please test
1. Calendar: switch months (including one spanning 6 weeks), click a day, open Heatmap — days with leave are shaded, holidays labelled (seed holidays first).
2. Absence: confirm one return "on time", one "late", one "not returned"; the last one stays under "Marked Absent" until you press "They're back".
3. Reports: export all four; open the files in Excel; export the same one twice and see `-2`.

## Left for M5
The only remaining TypeScript errors are unused imports in `Footer.tsx` and `Gallery.tsx`; logos in `Sidebar.tsx` still use
`/src/assets/...` paths that won't exist in the packaged app; then `cargo audit`, `cargo clippy` and the `.deb` build.
