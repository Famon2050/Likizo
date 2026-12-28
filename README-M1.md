# Likizo — Milestone 1 (UI/UX purge & state stabilisation)

## Apply
From your project root (the folder that contains `package.json`):

    unzip -o likizo-milestone-1.zip
    pnpm tauri dev

Files overwrite in place; nothing needs deleting. No new dependencies.

## What is in this zip
| File | Why |
|------|-----|
| src/styles/index.css | Restores the `ink-*` / `emerald-*` / `.card` / `.btn` / `.input` / `.pill` tokens that had been wiped, adds a real `.dark` palette that re-maps those same tokens, keeps the neon auth theme |
| src/lib/store.ts | Theme applied at start-up (no flash), safe localStorage |
| src/App.tsx | `AuthGuard` + `PublicOnly` guards using `<Navigate>`; setup can no longer get stuck; logos imported (work in release builds) |
| src/pages/Dashboard.tsx | Every number from SQLite (0 when empty); "Absences This Month" is real now |
| src/pages/SetupWizard.tsx | Fixed navigation, avatar picker (was never rendered), labels |
| src/pages/Login.tsx | Working "Remember my email", setup link logic moved to the guard |
| src/components/layout/NotificationDropdown.tsx | Real pending requests + audit entries, live badge count, persisted read state, 60 s refresh |
| src/components/layout/AuthLayout.tsx | Logo imported instead of `/src/assets/...` (404s in the packaged app) |
| src/pages/Audit.tsx | One invisible-in-dark-mode class fixed |
| src-tauri/src/lib.rs | **Was a 38-line stub** (no `run()`, no `DbState`, no auth commands). Now a complete command layer |
| src-tauri/src/catalog/mod.rs | NEW: `get_employees`, `create_employee`, `get_locations`, `get_leave_types`, `get_home_stats` (these were called by the UI but did not exist) |

## Confirm (please test these)
1. Fresh start: app opens on **Create Workspace** → fill form → lands on the **Dashboard** (no stuck screen).
2. Dashboard shows `0 / 0 / 0 / 0` on an empty database (no 1,248).
3. Sign out → **Sign In** works; tick "Remember my email", sign out, email is pre-filled.
4. Toggle dark mode: every page readable, no grey blocks.
5. Bell: shows pending leave requests / recent activity; click opens the item.

To reset a bad half-created workspace during testing, close the app and delete
`~/.local/share/tz.co.prsl.likizo/likizo.db*` (the encryption key stays in the keyring and is reused).

## Not in M1 (by plan)
Seed buttons, CSV export and SMTP are M3/M4; `pnpm build` still fails on unused imports in
Absence/Calendar/Emails/Gallery/Settings/Footer — those files are rewritten or cleaned in M3–M5.
`pnpm tauri dev` is unaffected.
