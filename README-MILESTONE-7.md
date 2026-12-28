# Milestone 7: the message suites, a new profile page, connection status

## What changed

**Messages** now opens on a hub with two suites, Email and SMS. Each shows how many were sent (30 days and
all time), a 14-day chart, what is waiting or needs attention, and the latest five messages.

Inside a suite:

| Tab | Email | SMS |
|---|---|---|
| Inbox | yes (30 newest, read over IMAP) | no, WeSendSMS sending only |
| Sent and outbox | yes | yes |
| New message | yes, can start from a template | yes, can start from a template |
| Templates | write, edit, remove, import | write, edit, remove, import |
| Settings | mail server, inbox server, signature, automatic messages | token, sender, signature, automatic messages |

The mail server settings **moved** from Settings to Messages, Email, Settings.

**Profile** has a new layout: a staff pass with your photo and licence number, your work counts and recent
activity, a four-part account protection check, and tabs for details, security and appearance.

**Footer** says whether the computer is online. It checks every 30 seconds by opening a connection to a public
DNS address (1.1.1.1, 8.8.8.8 or 9.9.9.9, port 443). Nothing is sent over it. It also reacts to the
system's network up/down events.

## Template files

TXT, templates separated by a line with three dashes (email needs a subject):

    Name: Office notice
    Subject: A notice from {{company}}
    Hello {{employee_name}},
    ...
    ---
    Name: Holiday greetings
    Subject: Happy holidays
    Wishing you a restful break.

JSON:

    [{ "name": "Office notice", "subject": "A notice", "body": "Hello {{employee_name}}" }]

You see a list before anything is saved, including what will be replaced and what is left out and why.

## Inbox

Uses the same username and app password as sending. For Gmail and Microsoft 365 the server is worked out from
the sending server. Reading does not mark or delete anything. It shows plain text only and lists attachment
names without opening them.

## Please test on your computer

Tests here use stand-in servers and a mocked app window. These are **not** verified:

1. Reading your real Gmail or Microsoft inbox (Messages, Email, Inbox). Microsoft 365 may refuse app
   passwords for IMAP; if it does, tell me the message shown.
2. Sending a real email and SMS from each suite.
3. Pulling out the network cable or turning Wi-Fi off: the footer should change within 30 seconds.
4. The new screens in the real app window (not only a browser).
5. Building the .deb. It has not been built.
