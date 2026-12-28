# Milestone 5: Message suite and Google

## New
- **Messages** (replaces Emails): write to everyone, a department or chosen people by email, SMS or both; a review with a WeSendSMS price quote; one outbox with status and retry; editable email and SMS templates with preview.
- **SMS** through WeSendSMS v2. Batches of up to 1000, one `Idempotency-Key` per batch that is reused on retry, so a retry is not charged twice. Status stops at "Submitted": the provider does not confirm that a phone received it.
- **Automatic messages**: optional SMS on decisions and cancellations, optional return reminders and overdue notices.
- **Google sign-in** (PKCE, system browser, no server). Link it on My profile, Security. Only a linked account can sign in; email addresses are never used to match.
- **Google Forms**: answers arrive in Intake with their dates filled in. Each answer is imported once. Unknown senders are flagged, no employee is created and nothing is approved automatically.

## One change in behaviour
"Send leave messages at once" is **on**. Leave emails that used to wait for a button now go as they are created. Turn it off under Messages, Settings.

## Set up
### SMS
1. In WeSendSMS make a token with `messages:write`, `messages:read`, `account:read`.
2. Messages, Settings: paste it, press **Save and connect**, choose your sender name.

### Google
1. In Google Cloud make a project, turn on the **Google Forms API**, and set up the consent screen.
2. Add an OAuth client of type **Desktop app**.
3. Publish the app to production. In Testing, access stops after 7 days. Google may ask to review the Forms permissions.
4. Settings, Google: paste the client ID and secret, then **Connect Google Forms** and paste the form's *edit* address.
5. In the form use **Date** questions for start and end, and set "Collect email addresses" to **Verified**.

## Not tested against the real services
The WeSendSMS and Google calls are tested against stand-ins built from their documentation. Before relying on them:
- [ ] Send one SMS to your own number and press **Check SMS status**.
- [ ] Link your Google account, sign out, sign in with Google.
- [ ] Connect the form, submit one answer, press **Check form** in Intake, register it and approve it.
- [ ] Confirm that your browser opens from the installed app.
