#!/usr/bin/env bash
# Verify a working Secret Service (org.freedesktop.secrets) is on the session bus.
# Likizo stores its SQLCipher key here (see Tech Stack §4.2).
set -euo pipefail

fail() {
  echo "ERROR: $*" >&2
  echo "Likizo needs a Secret Service. On Kali/XFCE, install and start gnome-keyring:" >&2
  echo "  sudo apt install -y gnome-keyring dbus-user-session" >&2
  echo "  gnome-keyring-daemon --start --components=secrets" >&2
  echo "Or run KeePassXC with its Secret Service integration enabled." >&2
  exit 1
}

# Preferred: exercise an actual store/clear round-trip.
if command -v secret-tool >/dev/null 2>&1; then
  test_value="likizo-keyring-$(date +%s%N)"
  if ! printf '%s' "$test_value" | secret-tool store --label="likizo-keyring-check" likizo-test check >/dev/null 2>&1; then
    fail "secret-tool store failed (Secret Service unavailable or locked)."
  fi
  stored="$(secret-tool lookup likizo-test check 2>/dev/null || true)"
  secret-tool clear likizo-test check >/dev/null 2>&1 || true
  if [ "$stored" != "$test_value" ]; then
    fail "secret-tool round-trip mismatch (keyring may be locked)."
  fi
  echo "OK: Secret Service available (secret-tool round-trip succeeded)."
  exit 0
fi

# Fallback: check for the well-known service name on the bus.
if command -v dbus-send >/dev/null 2>&1; then
  if dbus-send --session --print-reply \
      --dest=org.freedesktop.DBus \
      /org/freedesktop/DBus \
      org.freedesktop.DBus.NameHasOwner \
      string:org.freedesktop.secrets 2>/dev/null \
      | grep -q 'boolean true'; then
    echo "OK: org.freedesktop.secrets is present on the session bus."
    exit 0
  fi
fi

fail "no Secret Service detected (org.freedesktop.secrets not owned)."
