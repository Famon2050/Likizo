# Milestone 4: page redesigns and analytics

## What changed
- **Dashboard**: greeting, four figures with six-month trend lines, leave days by month, next holidays, requests waiting, recent activity.
- **Employee profile**: photo, email and phone editable in place, balances, leave history, balance changes, timeline.
- **My profile**: full name, position, phone, home address, photo. Password and recovery as before.
- **Absence**: out today, overdue returns, marked absent, month view.
- **Settings**: Organisation (now with licence number and logo), Leave policy, Email, Backup, Starter data, Appearance.
- **Leave policy**: per leave type, with notice days, longest single leave, accrual, carry-forward and a plain-words preview.
- **Holidays**: year calendar with icons, list view, holidays for one city only.
- **Import**: upload, match columns, fix errors, confirm, summary.
- **Reports**: city and department filters, preview, PDF (logo and licence number) and CSV.
- **Analytics** (new): days by type, month, department and city; balances owed; start weekday; export.

## Behaviour to know about
- A city holiday is not counted as leave only for employees assigned to that city. Leave already registered is not recalculated.
- "Longest single leave" counts calendar days and blocks the request. Notice days only warn.
- PDF text covers Latin letters; other characters print as "?". Long cells are shortened; CSV keeps them whole.
- Import: the same employee ID under two different names is now reported instead of merged.
- The database upgrades itself (version 6, employee photos). Make a backup before first run.
- Linking a Google account comes with Google sign-in in Milestone 5.

## Please check on your computer
These have only been checked in a test browser with sample data:
1. Each page in the real app window, in all four themes.
2. Photo and logo pickers.
3. Save a PDF and a CSV, and open both from Downloads.
4. Add a holiday for one city and register leave for someone in it.
