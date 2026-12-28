# Milestone 6: harden and release

## What changed
- Calendar heatmap: green, lime, yellow, orange, blood red, with a key showing how many people each colour means.
- Making or restoring a backup now asks for your Likizo password.
- Once account recovery is set up, changing the mail server asks for your password.
- You are signed out after 15 minutes without activity.
- A backup can be restored without signing in on a new computer (first setup screen), or when the database
  will not open, for example because its key was lost. The old database file is kept.

## Moving to another computer, or a lost key
1. Keep a recent `.likizobak` file somewhere off the computer, and remember its passphrase.
2. On the new computer, copy the file into Downloads and start Likizo.
3. Choose "Restore a backup" on the welcome screen, then sign in with your old email and password.

## Not yet done
- The `.deb` installer has not been built or tried here. Build it with `pnpm install && pnpm tauri build`.
- The written user guide, and testing with the real system keyring on your machine.
- One week of use by the HR officer. The release checks run again after Milestone 9.
