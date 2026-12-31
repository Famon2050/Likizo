# Likizo

Desktop app for staff leave and absence. Built by Fakrudin Mohamed. The client runs it on Windows 11; development is on Kali Linux.

**What changed in each version:** see [CHANGELOG.md](CHANGELOG.md). Read it first when you come back after a break.

## What it is made of

- **Screens:** React, TypeScript, Vite, Tailwind (`src/`)
- **App core:** Rust with Tauri 2 (`src-tauri/src/`)
- **Records:** SQLite encrypted with SQLCipher, kept on the client's computer
- **SMS:** WeSendSMS or Njiwa SMS, chosen by a switch in the app
- **Google:** sign-in, Forms and Drive

## Where to look

| To change | Open |
|---|---|
| A screen | `src/pages/`, `src/components/` |
| Colours and themes | `src/styles/index.css` |
| SMS providers | `src-tauri/src/sms/` |
| Message queue and delivery status | `src-tauri/src/messaging/` |
| App icons | `src-tauri/icons/`, `src/assets/` |
| Tests | `src-tauri/tests/` |

## Work on it

```bash
bash scripts/setup-kali.sh   # once, on a new computer
pnpm tauri dev               # run the app
make test                    # type check and tests
make lint                    # type check and Rust lint
```

## Release a new version

1. Add a `## X.Y.Z` section at the top of `CHANGELOG.md`, saying what changed. It becomes the release notes.
2. Run `bash scripts/release.sh X.Y.Z`.
3. Wait for both jobs on the **Actions** tab to turn green.
4. Try the update yourself, then ask the client to open **Settings > About and updates**.

The app downloads updates from this repository's Releases without signing in, so **updates only work while the repository is public**. First-time setup is in [docs/RELEASING.md](docs/RELEASING.md).

## Never commit

- The update signing key or its password. If they are lost, installed copies can no longer update.
- Google client secret, SMS API keys, GitHub tokens.

The `README-M*`, `README-MILESTONE-*`, `README-PHASE-*` and `README-THEMES` files are notes from earlier stages.
