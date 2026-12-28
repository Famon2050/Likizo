#!/usr/bin/env bash
# Idempotent setup for the Likizo dev machine on Kali (Debian-based, rolling).
# Run as a normal user. sudo is used only for apt.
set -euo pipefail

if [[ ${EUID} -eq 0 ]]; then
  echo "ERROR: do not run as root. Run as a normal user; sudo is used internally." >&2
  exit 1
fi

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" &>/dev/null && pwd)"

echo "== [1/5] System packages (sudo apt) =="
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential curl wget file pkg-config libssl-dev \
  libwebkit2gtk-4.1-dev libxdo-dev libayatana-appindicator3-dev \
  librsvg2-dev libsecret-1-dev libsecret-tools libsqlcipher-dev \
  gnome-keyring dbus-user-session git make

echo "== [2/5] Rust via rustup (>= 1.90 for Tauri updater) =="
if [ ! -x "$HOME/.cargo/bin/rustc" ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --default-toolchain stable --profile minimal
fi
# shellcheck disable=SC1091
. "$HOME/.cargo/env"
rustup component add rustfmt clippy || true
echo "  rustc: $(rustc --version)"

echo "== [3/5] Node LTS via nvm =="
if [ ! -d "$HOME/.nvm" ]; then
  curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.1/install.sh | bash
fi
export NVM_DIR="$HOME/.nvm"
# shellcheck disable=SC1091
. "$NVM_DIR/nvm.sh"
if ! command -v node >/dev/null 2>&1; then
  nvm install --lts
  nvm alias default 'lts/*'
fi
echo "  node:  $(node --version)"

echo "== [4/5] pnpm via corepack =="
if ! command -v pnpm >/dev/null 2>&1; then
  corepack enable || true
  if ! command -v pnpm >/dev/null 2>&1; then
    npm install -g pnpm
  fi
fi
echo "  pnpm:  $(pnpm --version)"

echo "== [5/5] Keyring / Secret Service =="
if ! "$SCRIPT_DIR/check-keyring.sh"; then
  echo "WARNING: Secret Service not running. Likizo will fail to derive its DB key later." >&2
  echo "         Start gnome-keyring or enable KeePassXC's Secret Service before M3." >&2
fi

cat <<'MSG'
== Setup complete ==
Open a new terminal, or run:
  source "$HOME/.cargo/env"
  export NVM_DIR="$HOME/.nvm"; . "$NVM_DIR/nvm.sh"

Then:
  cd likizo
  pnpm install
  pnpm tauri icon assets/app-icon.svg
  pnpm tauri dev
MSG
