#!/usr/bin/env bash
# Build Image Reader from source and install it as a .deb.
# Usage: ./install.sh        (run as your normal user; asks for sudo when needed)
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")"

say() { printf '\n\033[1;33m==>\033[0m %s\n' "$*"; }
die() { printf '\n\033[1;31mError:\033[0m %s\n' "$*" >&2; exit 1; }

[ "$(id -u)" -ne 0 ] || die "Run as your normal user, not root. The script uses sudo when it needs to."
command -v apt-get >/dev/null || die "apt-get not found. This installer is for Debian/Ubuntu-based systems."
command -v sudo >/dev/null || die "sudo not found."

say "Installing system packages (needs sudo)"
sudo apt-get update
sudo apt-get install -y \
  build-essential curl file pkg-config \
  libwebkit2gtk-4.1-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev \
  || die "Could not install build packages. WebKitGTK 4.1 needs Ubuntu 22.04+ / Debian 12+ or newer."

# Rust toolchain (user-local, via the official rustup installer).
if ! command -v cargo >/dev/null && [ -x "$HOME/.cargo/bin/cargo" ]; then
  export PATH="$HOME/.cargo/bin:$PATH"
fi
if ! command -v cargo >/dev/null; then
  say "Installing Rust (rustup)"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  export PATH="$HOME/.cargo/bin:$PATH"
fi

# Tauri CLI: use npm when a recent Node is present, else build it with cargo.
node_major() { node -p 'process.versions.node.split(".")[0]' 2>/dev/null || echo 0; }
if command -v npm >/dev/null && [ "$(node_major)" -ge 18 ]; then
  say "Installing Tauri CLI (npm)"
  npm ci --no-audit --no-fund
  tauri() { npx --no-install tauri "$@"; }
else
  if ! cargo tauri --version 2>/dev/null | grep -q '^tauri-cli 2'; then
    say "Installing Tauri CLI (cargo, takes a few minutes)"
    cargo install tauri-cli --version '^2' --locked
  fi
  tauri() { cargo tauri "$@"; }
fi

say "Building Image Reader"
tauri build --bundles deb

deb=$(ls -t target/release/bundle/deb/image-reader_*.deb 2>/dev/null | head -n1)
[ -n "$deb" ] || die "Build finished but no .deb was found in target/release/bundle/deb/."

say "Installing $(basename "$deb") (needs sudo)"
sudo apt-get install -y "./$deb"

say "Done. Launch \"Image Reader\" from your app menu, or run: image-reader"
echo "Package kept at: $deb"
