#!/bin/sh
# Miden installer for Linux and macOS.
#   curl -fsSL https://raw.githubusercontent.com/fuvji/Miden/main/installer/install.sh | sh
# Downloads the latest release for this OS and architecture and installs the
# `miden` CLI to ~/.local/bin. Nothing else is changed.

set -eu

REPO="fuvji/Miden"
VERSION="${MIDEN_VERSION:-latest}"
BIN_DIR="${MIDEN_BIN_DIR:-$HOME/.local/bin}"

say() { printf '%s\n' "$*"; }
fail() { printf 'miden: %s\n' "$*" >&2; exit 1; }

os="$(uname -s)"
arch="$(uname -m)"

case "$os" in
  Linux)
    case "$arch" in
      x86_64|amd64) asset="miden-linux-x64.tar.gz" ;;
      *) fail "unsupported Linux architecture: $arch (only x64 builds are published)" ;;
    esac
    ;;
  Darwin)
    case "$arch" in
      arm64|aarch64) asset="miden-macos-arm64.tar.gz" ;;
      x86_64|amd64) asset="miden-macos-x64.tar.gz" ;;
      *) fail "unsupported macOS architecture: $arch" ;;
    esac
    ;;
  *)
    fail "unsupported system: $os (on Windows use installer/install.ps1)"
    ;;
esac

if [ "$VERSION" = "latest" ]; then
  url="https://github.com/$REPO/releases/latest/download/$asset"
else
  url="https://github.com/$REPO/releases/download/$VERSION/$asset"
fi

tmp="$(mktemp -d "${TMPDIR:-/tmp}/miden.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT INT TERM

say "Downloading $asset..."
if command -v curl >/dev/null 2>&1; then
  curl -fsSL "$url" -o "$tmp/$asset" || fail "download failed: $url"
elif command -v wget >/dev/null 2>&1; then
  wget -q "$url" -O "$tmp/$asset" || fail "download failed: $url"
else
  fail "curl or wget is required"
fi

tar -xzf "$tmp/$asset" -C "$tmp" || fail "could not extract $asset"
[ -f "$tmp/miden" ] || fail "miden binary is missing from $asset"

mkdir -p "$BIN_DIR"
install -m 755 "$tmp/miden" "$BIN_DIR/miden" 2>/dev/null || {
  cp "$tmp/miden" "$BIN_DIR/miden"
  chmod 755 "$BIN_DIR/miden"
}

say "Installed $BIN_DIR/miden"

# Set up as the normal user: keep timer, OS tweaks and caches. A tweak that
# needs root is reported by setup; it never asks for a password here.
say ""
say "Setting up Miden (no root needed)..."
"$BIN_DIR/miden" setup || true

case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *)
    say ""
    say "$BIN_DIR is not in your PATH. Add it with:"
    say "  export PATH=\"$BIN_DIR:\$PATH\""
    ;;
esac

say ""
say "Run 'miden' to launch Roblox, or 'miden status' to check the setup."
