# Milestone 3: setup wizard and account recovery

Includes Milestones 1 and 2. **Back up before opening an existing database** (see
`README-MILESTONE-1.md`).

```sh
pnpm install
pnpm tauri dev
cd src-tauri && cargo test
```

## Replace before real use

`src/lib/terms.ts` holds **placeholder** terms and privacy wording. Put in your own, have it
checked against Tanzanian data protection law, and change `TERMS_VERSION`.

## What changed

- Seven-step setup: welcome and terms, HR officer, organisation, email, recovery, starting
  data, preview. The account is created at step 2; closing the app after that resumes where
  you stopped, after signing in. Email and recovery can be finished later.
- "Forgot password?" on sign-in: a code sent to the recovery email, or the printed code (with
  the security question, if one is set).
- Codes are stored only as hashes. Emailed codes last 15 minutes, work once and allow five
  tries. A printed code works once; create a new one after using it.
- The last five passwords cannot be reused.
- Recovery methods are managed under My Profile, Recovery. Changing them asks for your password.
- Existing installs skip setup and see a reminder until a recovery method exists.
- The organisation logo appears at the top of emails.

## Check on your computer

1. Set up a fresh install with your real Gmail app password, and confirm the recovery code
   email arrives.
2. Sign out and reset the password both ways.
3. Press Print under the recovery code. If nothing happens in the app window, copy the code by hand.
4. Open a copy of your existing database: it should go to sign-in, not setup.

## Limits

- The screens were walked through in a Chromium browser with a stand-in backend. The backend
  was tested separately, with a small local mail server. The two were not run together in the
  Tauri window, and the `.deb` was not built.
- If every recovery method is lost, there is still no way in.
- The logo is in emails only; it joins reports when PDF reports arrive in Milestone 4.
