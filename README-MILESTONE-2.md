# Milestone 2: new look and app shell

Includes everything in Milestone 1 (see `README-MILESTONE-1.md`, including the backup warning).

## Run it

```sh
pnpm install
pnpm tauri dev
python3 scripts/check_contrast.py   # text contrast in all four themes (needs Pillow)
```

## What changed

- A background picture for each theme and for sign-in, with glass panels over it.
- Theme colours follow the mockups: blue (Light), violet (Dark), terracotta (Savanna),
  steel blue (Graphite). Some grey and accent text is darker or lighter so it stays readable.
- Plus Jakarta Sans, bundled with the app. New app icon from your artwork.
- New sidebar and top bar, with today's date and Ctrl+K to search.
- Splash screen, shown for about a second at start.
- All pop-up windows now share one dialog: Escape closes it and Tab stays inside it.
  Clicking outside no longer closes anything, so a half-filled form is not lost.
- Table rows, notifications and the profile photo work from the keyboard.
- Shared page header, stat card, tabs and chart pieces for Milestone 4.
- The unused `zod` package is removed.

## Check on your computer

1. **Blur on Linux:** open a long list and scroll in each theme. If it stutters, say so; the blur
   can be turned off without changing the layout.
2. Switch themes from the palette button and read a few screens.
3. Look at the app icon in your applications menu after installing the `.deb`.

## Limits

- Screens were checked in a Chromium browser with sample data, not in the Tauri window (WebKit).
- The `.deb` was not built.
- Sign-in and setup have the new picture and icon only; their redesign is Milestone 3.
- Page layouts are unchanged apart from the header; the redesigns are Milestone 4.
