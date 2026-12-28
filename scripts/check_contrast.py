#!/usr/bin/env python3
"""Checks text contrast (WCAG 4.5:1) for every theme over its background picture.

The picture is deliberately NOT blurred here, so the result also holds on a
computer where the blur is weak or missing. Needs Pillow.
    python3 scripts/check_contrast.py
"""
import pathlib
import re
import sys

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
CSS = (ROOT / "src/styles/index.css").read_text()


def variables(selector):
    found = {}
    for body in re.findall(r"^" + re.escape(selector) + r" \{(.*?)^\}", CSS, re.S | re.M):
        found.update(re.findall(r"(--[\w-]+):\s*([^;]+);", body))
    return found


BASE = {**variables("@theme"), **variables(":root")}
THEMES = {
    "light": BASE,
    "dark": {**BASE, **variables(".dark")},
    "savanna": {**BASE, **variables(".theme-savanna")},
    "graphite": {**BASE, **variables(".dark"), **variables(".theme-graphite")},
}


def rgba(value):
    value = value.strip()
    if value.startswith("#"):
        return tuple(int(value[i:i + 2], 16) for i in (1, 3, 5)) + (1.0,)
    r, g, b, a = re.match(r"rgb\((\d+) (\d+) (\d+) / ([\d.]+)\)", value).groups()
    return int(r), int(g), int(b), float(a)


def over(top, under):
    r, g, b, a = top
    return tuple(a * t + (1 - a) * u for t, u in zip((r, g, b), under))


def luminance(c):
    def lin(v):
        v /= 255
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4
    return 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])


def ratio(a, b):
    hi, lo = sorted((luminance(a), luminance(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


failed = False
for name, v in THEMES.items():
    path = re.search(r'bg/(\w+)\.webp', v["--bg-image"]).group(1)
    image = Image.open(ROOT / f"src/assets/bg/{path}.webp").convert("RGB").resize((320, 180))
    pixels = [image.getpixel((x, y)) for y in range(image.height) for x in range(image.width)]
    shell = [over(rgba(v["--glass-shell"]), over(rgba(v["--scrim"]), p)) for p in pixels]
    card = [over(rgba(v["--glass-card"]), p) for p in shell]
    checks = []
    for text in ("--color-ink-900", "--color-ink-700", "--color-ink-500", "--color-ink-400", "--color-emerald-500"):
        colour = rgba(v[text])[:3]
        for surface, values in (("panel", shell), ("card", card)):
            checks.append((min(ratio(colour, p) for p in values), f"{text[8:]} on {surface}"))
    white = rgba(v.get("--color-white", "#FFFFFF"))[:3]
    checks.append((ratio(white, rgba(v["--color-brand-primary"])[:3]), "button label"))
    for tone in ("success", "warning", "danger", "info"):
        checks.append((ratio(rgba(v[f"--color-{tone}-500"])[:3], rgba(v[f"--color-{tone}-50"])[:3]), f"{tone} pill"))
    low = [(round(r, 2), label) for r, label in checks if r < 4.5]
    failed |= bool(low)
    print(f"{name:9} lowest {min(checks)[0]:.2f} ({min(checks)[1]})" + (f"  FAIL {low}" if low else "  ok"))
sys.exit(1 if failed else 0)
