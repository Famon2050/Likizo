# Likizo user guide

Likizo records leave and absence for your organisation. Everything is kept in one encrypted database on this computer.

## First run
1. Work through the seven setup steps: welcome and terms, your details, organisation, email (can be skipped),
   account recovery, starter data, and a final preview.
2. Keep the printed recovery code somewhere safe.
3. A short guided tour opens on the dashboard. You can skip it, and replay it under **Settings > Tutorial**.
4. **Settings > Overview** shows what is still missing.

## Add your people
Open **Import** and choose an Excel or CSV staff list. Auto-fix tidies the sheet and lists what it changed.
Check the preview, then confirm. Nothing is saved before that. Past leave in the sheet is added to each
person's history.

## Intake: requests as they arrive
**Intake** holds every request until it is registered, whether it came by hand, through the Google Form or by email.
- By hand: **Log a request**.
- Form: **Check the form**.
- Email: **Open leave mail**. Only messages about leave are listed. Open one and press **Log intake**, or
  **Mark attended** if nothing needs registering. Press **Register leave** in Intake to finish; the person is
  sent the acknowledgement with their leave number (if automatic sending is on and email is set up).
- **History** keeps what was registered or dismissed.

## A leave request
1. Open **Applications** and register a new request (or use **New request** on a person's page).
2. Choose the person, leave type and dates. The checks show the working days, the balance and any overlap.
   Weekends and public holidays are not counted.
3. The reporting date is suggested for you. You can change it.
4. Save it, open it, then **Grant** or **Reject**. Later you can **Change dates** or **Cancel leave**.
5. When the person is back, **Confirm return** under **Absence**.

## Documents
Each person's **Documents** tab keeps doctor's notes, receipts and letters (PDF, picture, Word, Excel or text,
up to 10 MB each). Upload or drop files there, or open a leave email and press **Save to record** beside an
attachment. **Save copy** puts a file in your Downloads folder. Documents are included in backups.

## Balances
Pick a leave type to see who has how many days. The coloured bands show who is overdrawn, running low or piling
up; press one to see only those people.

## Holidays
Check the list under **Holidays** each year, especially dates that depend on the moon.

## Messages
**Messages** has two suites, email and SMS. Set each one up in its own **Settings** tab and send a test first.
Email needs an app password from your mail provider.

## Reports and analytics
**Reports** saves PDF or Excel files to your Downloads folder. **Analytics** compares this year with last year.

## Backup (do this weekly)
1. Open **Settings > Backup**, choose a passphrase, enter your Likizo password and press **Create backup now**.
2. Copy the file to a USB drive or another computer.
3. Write the passphrase down safely. Without it the backup cannot be opened.

**Restore** replaces all current data; the old database is kept aside. On a new computer, choose
**Restore a backup** on the welcome screen.

## Signing in and safety
- You are signed out after 15 minutes without activity.
- **Forgot password?** on the sign-in screen uses your recovery email or your printed code.
- Each person who uses Likizo should keep their password to themselves.

## If something goes wrong
- "Cannot reach the system keyring": the computer's password store is not running. On Linux run
  `scripts/check-keyring.sh`.
- "The encryption key is missing": restore your latest backup.

## Making it look right for you
**Settings > Appearance**: theme, font, text size, contrast, motion and background picture.
