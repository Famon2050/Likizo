# Releasing Likizo

You do the setup once. After that, a new version is one command.

The code stays in the private repository `Likizo`. The installers are published to a second, public repository, `likizo-downloads`, which holds no code. The app updates from there. Anyone who has the link can download an installer, but none of your code or anyone's records.

## 1. Make the signing key (once)

In the project folder:

```bash
pnpm install
pnpm tauri signer generate -w ~/likizo-update.key
```

Choose a password. Copy `~/likizo-update.key` and the password somewhere safe, such as a USB drive.
If you lose them, installed copies can never update again. Never commit or send the key.

## 2. Make the Google project (once)

At https://console.cloud.google.com :

1. Create a project.
2. Enable the **Google Forms API**.
3. Set up the OAuth consent screen: user type **External**, scopes `openid`, `email` and `.../auth/drive.file`.
4. **Publish the app** (status "In production"). Left in "Testing", access stops after 7 days.
5. Create an OAuth client of type **Desktop app**. Keep its client ID and secret for the next step.

You can skip this section for now; the app then asks for a client ID under Settings, Google, as before.

## 3. Tell GitHub (once)

Repository **Settings > Secrets and variables > Actions**.

| Kind | Name | Value |
|---|---|---|
| Variable | `UPDATE_PUBLIC_KEY` | contents of `~/likizo-update.key.pub` |
| Secret | `TAURI_SIGNING_PRIVATE_KEY` | contents of `~/likizo-update.key` |
| Secret | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | the password |
| Secret | `GOOGLE_CLIENT_ID` | from step 2 |
| Secret | `GOOGLE_CLIENT_SECRET` | from step 2 |

## The downloads repository (once)

1. At https://github.com/new make a **public** repository named `likizo-downloads` and tick **Add a README file**.
2. At https://github.com/settings/personal-access-tokens/new make a token: repository access **Only select repositories** > `likizo-downloads`, permission **Contents: Read and write**.
3. In the private `Likizo` repository, add it as the secret `RELEASES_TOKEN`.

The token expires on the date you choose. When a release fails with "Bad credentials", make a new one.

## 4. First release

Unzip the code into an empty folder, then:

```bash
git init -b main
git add -A
git commit -m "Likizo 1.2.0"
git remote add origin https://github.com/Famon2050/Likizo.git
git push -u origin main
git tag v1.2.0
git push origin v1.2.0
```

Watch the **Actions** tab. When both jobs are green, the **Releases** page has the Windows
`-setup.exe`. Install that on the client's computer by hand, this one time.

## 5. Every fix after that

Make the change, then:

```bash
bash scripts/release.sh 1.2.1
```

When the Actions jobs finish, the client opens **Settings > About and updates**, presses
**Check for updates**, then **Update now**. Her records stay. A copy of them is also kept
in the app's data folder as `likizo-before-<old version>.db`.

Try each release on your own computer before telling her.
