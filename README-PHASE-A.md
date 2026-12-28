# Likizo — Phase A: Holidays & leave types

Apply from the project root (after M1–M5 and the themes zip):

    unzip -o likizo-phase-a.zip
    pnpm tauri dev

No new dependencies. Your database upgrades itself on first start (migration 3); your seeded 2026 holidays are kept
(names lose the "(provisional)" suffix and become a proper Provisional flag).

## What you get
* **Upcoming Holidays card** on the Dashboard: next four holidays with date badge, weekday, countdown ("In 9 days"),
  "Provisional date" and "Falls on a weekend" notes. "All holidays" opens the new page.
* **Holidays page** (sidebar): browse by year, add / edit / delete, Confirm provisional dates.
* **Four ways to get every holiday, including Eid and Maulid:**
  1. **Generate {year}** (offline, any year 1990–2100): fixed holidays, Good Friday / Easter Monday (computed), and Eid al-Fitr (+ second day),
     Eid al-Adha and Maulid from the Islamic calendar. Islamic dates are flagged **Provisional**.
     Checked against observed dates 2024–2026 (all exact) and projected for 2027; moon sighting can still move a date by a day.
  2. **Import calendar file**: any `.ics` (Google / Outlook "Holidays in Tanzania" export) or a CSV with a date and a name column.
  3. **Fetch online**: pulls the year from the free public Nager.Date service (needs internet; the only network call the app makes).
  4. **Add holiday** by hand (company days, extra gazetted days, a Monday substitute when a holiday falls on Sunday).
* **Smart corrections:** when an imported file has "Eid al-Fitr" on a different day than the computed one, the existing
  holiday is moved (and the second day of Eid moves with it) instead of creating a duplicate. Re-importing changes nothing.
  Edited or deleted generated holidays are never re-created by "Generate".
* **Leave types editor** (Settings -> Leave Policies): add, rename, set days per year, carry-forward, archive. Archived types vanish from
  new requests but history and balances stay; Annual cannot be archived. Duplicate names are refused.
* Settings -> Data Seeding -> "Public Holidays" now generates this year and next year.

## Files
src-tauri: `holidays/mod.rs` (new), `db/migrations.rs`, `seed/mod.rs`, `catalog/mod.rs`, `lib.rs`, `tauri.conf.json` (allows the single host `date.nager.at`), tests.
src: `lib/holidayImport.ts` (new), `pages/Holidays.tsx` (new), `components/settings/LeaveTypesEditor.tsx` (new), `pages/Dashboard.tsx`, `pages/Settings.tsx`, `components/layout/Sidebar.tsx`, `App.tsx`.

## Verified
22 Rust tests pass (generation, idempotency, edits/deletes, import matching, the upgrade of already-seeded data, upcoming list, leave types),
file parsers unit-tested (folded ICS lines, multi-day events, cancelled events, CSV in either column order), `cargo clippy -D warnings` clean,
`pnpm build` clean, and the three screens were rendered and checked visually.
**Not verified:** "Fetch online" against the live service (my sandbox cannot reach it; the answer parsing is tested with sample data), and
what the Nager.Date list contains for Tanzania (review the result on the Holidays page).

## Please test
1. Dashboard shows the Upcoming Holidays card (generate holidays first if it says none).
2. Holidays -> 2027 -> Generate: ~17 holidays; Eid / Maulid show Provisional.
3. Edit an Eid date, press Generate again: no duplicate appears.
4. Import a `.ics` file, then import it again: second time reports "already present".
5. Settings -> Leave Policies: add a leave type, rename it, archive it.

## Next (Phase B / C)
B: encrypted backup & restore, cancel/amend approved leave, accrual + carry-forward.
C: automatic reminders, import rollback, attachments, printable PDF letter, multiple users with roles.
