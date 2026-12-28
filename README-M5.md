# Likizo — Milestone 5 (Final polish & packaging)

## 1. Apply
From the project root, after M1–M4:

    unzip -o likizo-milestone-5.zip
    rm -f src/components/layout/UserMenuModal.tsx src/pages/Placeholder.tsx     # dead code, nothing imports them

## 2. Clean, verify, build, install (copy/paste)

    # one-time tools (skip what you already have)
    bash scripts/setup-kali.sh
    cargo install cargo-audit --locked
    bash scripts/check-keyring.sh            # must print OK: Secret Service available

    # clean
    make clean                               # = rm -rf node_modules dist src-tauri/target

    # verify
    pnpm install --frozen-lockfile
    pnpm typecheck
    (cd src-tauri && cargo test)
    (cd src-tauri && cargo clippy --all-targets -- -D warnings)
    (cd src-tauri && cargo audit)

    # build (bundle target is now deb only)
    pnpm tauri build
    ls -lh src-tauri/target/release/bundle/deb/

    # install / run / remove
    sudo apt install ./src-tauri/target/release/bundle/deb/Likizo_0.1.0_amd64.deb
    likizo                                   # or start "Likizo" from the menu
    sudo apt remove likizo

`make check` runs lint + tests + audit; `make deb` builds; `make install-deb` installs.
Your data lives in `~/.local/share/tz.co.prsl.likizo/`; the encryption key is in the login keyring
(entry `db_encryption_key` / service `tz.co.prsl.likizo`). Removing the package does not delete either.

## 3. What changed in M5
| File | Change |
|------|--------|
| src-tauri/tauri.conf.json | Bundle targets `["deb"]` (was deb+appimage+rpm, which often fail on Kali), valid category, description, `Recommends: gnome-keyring` |
| src-tauri/Cargo.toml, Cargo.lock, capabilities/default.json, src/lib.rs | Removed the unused shell plugin (and the `shell:allow-open` permission): smaller attack surface, 21 fewer crates |
| src-tauri/src/db/mod.rs | Key safety: never creates a new key when `likizo.db` already exists; clear message when the keyring is unreachable; verifies the key before use |
| src-tauri/src/auth/mod.rs, lib.rs | `update_profile` command |
| src-tauri/src/reports/mod.rs | clippy fix |
| src-tauri/tests/*.rs | NEW: 10 integration tests (M1–M4 behaviour) so `cargo test` means something |
| src/pages/Profile.tsx | Was fake (a timer pretending to save, hard-coded "PRSL Ltd" / "HR Manager"). Now saves the name for real, shows role and company from real data, avatar is resized before storing |
| src/components/layout/Sidebar.tsx | Logos imported (the `/src/assets/...` paths 404 in the packaged app) |
| src/components/layout/Footer.tsx | Real app version; replaced the false "All changes synced" (the app is offline) |
| src/components/layout/Topbar.tsx, src/pages/Employees.tsx | The search box did nothing; Enter now opens Employees filtered by what you typed |
| src/App.tsx, src/pages/Gallery.tsx | Component gallery (with its fake "1,248") only exists in dev builds; unused imports removed |
| Makefile | `deb`, `audit`, `check`, `install-deb` targets |

## 4. Verification results (run in a Linux sandbox, not on your Kali machine)
* `pnpm build` (= `tsc` + production bundle): **passes with zero errors**.
* `cargo clippy --all-targets -- -D warnings`: **clean**.
* Rust tests: **14 / 14 pass** (10 integration + 4 key-safety unit tests).
* `cargo audit`: **0 vulnerabilities** in 549 crates. 6 informational warnings, none exploitable here and none fixable by editing your code:
  `chrono` (direct dependency, flagged "unmaintained" — works fine; replacing it with `time` would be a large change I did not make),
  `zbus_names`/`zvariant`/`zvariant_derive` (pulled in by the keyring crate), `proc-macro-error` and `glib` (part of Tauri's GTK stack).
* **`.deb` build**: `pnpm tauri build --bundles deb` produced `Likizo_0.1.0_amd64.deb`. I installed it, checked the metadata
  (`Depends: libwebkit2gtk-4.1-0, libgtk-3-0`, `Recommends: gnome-keyring`), confirmed the binary has no missing shared libraries,
  and launched the installed binary under a virtual display:
  * with a Secret Service running it created the encrypted `likizo.db` and stored the key in the keyring;
  * a second start reused the same key;
  * with the key removed but the database present it refused to create a new key and printed the explanation.
  * without any Secret Service it fails with the "Database Error" screen and the fix (`check-keyring.sh` / install gnome-keyring).
* **Caveat**: because the sandbox has one CPU core, I built the package with an unoptimised profile. The packaging, metadata and
  startup behaviour are verified, but your own `pnpm tauri build` will produce the optimised (smaller, faster) binary and takes several minutes.

## 5. Final checklist — please verify on Kali
- [ ] `scripts/check-keyring.sh` prints OK
- [ ] `pnpm typecheck`, `cargo test`, `cargo clippy`, `cargo audit` as above
- [ ] `.deb` installs with `sudo apt install ./...deb`, "Likizo" appears in the menu, icon shows
- [ ] First launch: Create Workspace fits the window without scrolling -> Dashboard (zeros)
- [ ] Settings -> Data Seeding -> Seed all; Settings -> Email -> Send test email works with your mail account
- [ ] Import your Excel file, open an employee, register leave, approve it, process the email queue
- [ ] Absence: confirm a return; Calendar: heatmap shows the leave; Reports: export a CSV and open it in Excel
- [ ] Profile: change your name, sign out, sign in: the new name is still there
- [ ] Dark mode on every page; close and reopen the app: data and login still work

## 6. Known limits (honest list)
* Employee **sign-in is single-account HR** only; there is no multi-user / permissions screen.
* Holidays have no editor yet and only 2026 is seeded (Islamic dates provisional).
* Leave types are not editable in the UI (seeded, or created by import).
* `package.json` still lists unused JS packages (e.g. `@tauri-apps/plugin-shell`, `recharts`, `zod`, `react-hook-form`,
  `@tanstack/*`, Radix). They are harmless; prune later with `pnpm remove <name>` if you want a leaner install.
* "Sync" columns/tables in the schema are groundwork only; nothing syncs.
