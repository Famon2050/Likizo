# Milestone 8: employees, reports, import, analytics, absence

## Employees
A suite with an overview and a directory, and a page for each person: staff pass, days left, the year's
leave in pictures, messages, balance changes and timeline.

## Reports: PDF and Excel only
CSV is gone. Both files carry your organisation's name, a summary and totals; the PDF also carries the logo.
There is a new **Leave history** report. Analytics saves PDF and Excel too.

## Import
- **Auto-fix** (on by default) removes repeated header, separator, footer and duplicate rows, fixes names typed
  all in capitals or lower case, clears stray spaces, and rewrites dates, balances and email addresses in one
  form. It lists what it changed, can be switched off, and can save the cleaned sheet as Excel.
- **Leave history** for people already on file is added to their record. Balances are not touched, repeats are
  skipped, and leave that has not finished yet is left out. A matching employee ID under a different name is
  refused. Without an ID, the name must match exactly one person.
- **Phone** is now imported. Columns Likizo has no field for are kept and shown on the person's page under
  "Imported details" (new people only).

## Analytics
The year against the year before, month by month (chart or table), with Overview, Patterns, and People and
places tabs.

## Absence
Today (who is away and who leaves soon), a six-week timeline, and returns to confirm.

## Database
One new column (`employees.extra`), added automatically when the app first opens. Back up before upgrading.

## Please test on your computer
Checked here with automated tests and in a browser with made-up data, not in the real app window:
import one of your own files with auto-fix on; save a report as PDF and as Excel and open both;
send an email and a text from a person's page; change a photo. The .deb has not been built.

## Next: milestone 9
Redesigned Settings with search, font, text size, contrast and motion options, a guided tour on a fresh
install, then the release checks again.
