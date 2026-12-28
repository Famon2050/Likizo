# Milestone 9: settings, appearance, tutorial, release checks

## What changed
- **Settings** has an overview with a readiness ring, sections and a search box.
- **Appearance**: theme, five fonts, text size, contrast, motion and background picture.
- **Guided tour** opens after first setup; skippable and replayable under Settings.
- The suggested reporting date now skips public holidays as well as weekends.
- Dates read the same everywhere (3 Mar 2025).
- The import confirmation also shows past leave records and rows left out.
- User guide: `docs/USER-GUIDE.md`.

## Checked here
- Rust tests, including an upgrade of an encrypted first-release database with its data kept.
- Clippy, the web build, and automated accessibility checks on Settings and the tour.
- The `.deb` was built, installed and run in a test desktop.

## Still yours to do
- One week of real use by the HR officer.
- Replace the placeholder terms in `src/lib/terms.ts`.
- Try Gmail, SMS and Google sign-in with your own accounts.
