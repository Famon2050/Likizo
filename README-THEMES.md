# Likizo — two new themes: Savanna & Graphite

Apply from the project root (after M1–M5):

    unzip -o likizo-themes.zip
    pnpm tauri dev

No new dependencies, no database change.

## The four themes
| Theme | Look | Accent |
|-------|------|--------|
| Light | clean white (existing) | emerald |
| Dark | deep navy (existing) | green |
| **Savanna** (new, light) | warm cream surfaces, soft brown text | terracotta |
| **Graphite** (new, dark) | neutral charcoal, no blue tint | violet |

Switch from the **palette button** in the top bar, or Settings -> Appearance (and Profile -> Preferences), where each
theme shows a live miniature. The choice is remembered on this computer.

## How it works
A theme is a class on `<html>` that re-maps the colour tokens (`ink-*`, accent `emerald-*`, `dark-*`). Every page already used
those tokens, so the accent colour, backgrounds, borders and text change everywhere at once. Graphite also carries the `dark`
class so all existing `dark:` styles apply. To add a fifth theme later: add an entry in `src/lib/themes.ts` and a block in
`src/styles/index.css`.

## What changed
| File | Change |
|------|--------|
| src/lib/themes.ts | NEW: theme list, apply/read/store helpers |
| src/lib/store.ts | `theme` is now one of four; `setTheme()` replaces the light/dark toggle |
| src/styles/index.css | Savanna + Graphite token sets; new `dark-panel/canvas/line` tokens; themed focus ring |
| src/components/ui/ThemePicker.tsx | NEW: picker cards with live previews |
| src/components/layout/ThemeMenu.tsx | NEW: top-bar quick switcher |
| Topbar, AppLayout, Sidebar, Footer, Audit | Hard-coded navy hex colours replaced with theme tokens (they would have stayed navy in Graphite); removed hard-coded green overrides |
| Settings, Profile | Appearance sections use the picker |
| Dashboard, NotificationDropdown | Links use the theme accent instead of fixed cyan |
| App.tsx | Applies themes through `applyTheme` |

## Checked
Contrast ratios computed for both palettes (body text 15:1+, secondary text 5:1+, accent text/buttons 4.5:1+).
The built app was rendered in a WebKit browser with sample data and screenshotted in all four themes on the Dashboard, Employees,
Employee Profile, Calendar and Settings -> Appearance, plus the top-bar menu. Typecheck and production build pass.

## Notes
* The **Login / Create Workspace** screens keep their always-dark neon look in every theme (by design).
* Calendar leave-type colours are fixed on purpose so a leave type looks the same in every theme.
* Themes are stored per computer (like before), not in the database.
