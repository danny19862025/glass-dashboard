#!/usr/bin/env bash
set -euo pipefail

# Uninstalls the Linux test build of Glass Dashboard.

PREFIX="${GLASS_PREFIX:-$HOME/.local}"
BIN_DIR="$PREFIX/bin"
APP_DIR="$PREFIX/share/applications"
ICON_DIR="$PREFIX/share/icons/hicolor/256x256/apps"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/glass"

rm -f "$BIN_DIR/glass-dashboard"
rm -f "$APP_DIR/glass-dashboard.desktop"
rm -f "$ICON_DIR/glass-dashboard.png"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

echo "[glass] Uninstalled Glass from $PREFIX."
echo "[glass] Your saved data was kept at: $DATA_DIR"
echo "[glass] Remove it too if you like: rm -rf \"$DATA_DIR\""
