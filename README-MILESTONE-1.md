# Milestone 1: safe foundation

**Back up your database before you open it with this version.** The database is upgraded to
schema 5 on first run, and there is no way back to the old version except from a backup.

## Run it

```sh
pnpm install
pnpm tauri dev                  # try it
pnpm tauri build                # make the .deb
cd src-tauri && cargo test      # 51 tests
```

## What changed

**Sign-in and security**
- The backend keeps the signed-in session. Every command except `is_setup_complete`, `run_setup`,
  `login` and `logout` is refused without one, and takes the user from it, not from the screen.
- Audit entries made by catalog, applications, holidays and accrual now carry the signed-in user.
- Setup cannot run a second time.
- After 5 wrong passwords the account locks for 30 seconds, doubling up to 15 minutes.
- Passwords must be 8 to 128 characters, checked in Rust.
- Changing the SMTP server, or turning encryption off, requires typing the mail password again.

**Fixes**
- Intake: blank fields are stored as empty, Register carries the employee and leave type across,
  the entry leaves the inbox once registered, and there is a Dismiss button.
- Cancelling or amending leave only returns days that were actually deducted.
- Settings saves only what that screen owns and changed.
- Accrual counts leave from its start date, and never expires days already booked.
- Two tests that depended on today's date are fixed.

**Groundwork for later milestones** (tables and columns only, no screens yet)
Employee phone; user email, phone, address, position and recovery fields; password history,
recovery codes, messages and form responses.

**Dependencies**
`xlsx` is replaced by `read-excel-file`. `fix-m2.sh` is removed.

## Check by hand

1. Upgrade a **copy** of your real database: sign in, compare a few employees' balances.
2. Sign out and in again. Enter a wrong password five times.
3. Import one of your real `.xlsx` files and check the dates in the preview.
4. Log an intake, register it, and confirm it leaves the inbox.
5. Save Settings, and send a test email with your real mail server.

## Behaviour changes to know about

- **Imported leave:** cancelling it returns no days, because none were deducted here.
  Adjust the balance by hand if that person should get them back.
- **Old `.xls` and `.ods` files** can no longer be imported. Save them as `.xlsx`.
- **New intake employees** start with a zero balance, so paid leave may need a balance
  adjustment before it can be registered.
- **Password minimum** is 8. The pasted proposal suggested 12; say if you want that.

## Not verified

The desktop window was not opened or clicked through, the `.deb` was not built, and the real
system keyring and mail server were not used.
