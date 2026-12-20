#!/usr/bin/env bash
set -euo pipefail

# Uninstalls the macOS test build of Glass Dashboard.

PLIST="$HOME/Library/LaunchAgents/com.danny19862025.glass-dashboard.plist"
DATA_DIR="$HOME/Library/Application Support/Glass"

rm -rf "/Applications/Glass.app" "$HOME/Applications/Glass.app"
rm -f "$PLIST"

echo "[glass] Uninstalled Glass.app and its LaunchAgent."
echo "[glass] Your saved data was kept at: $DATA_DIR"
echo "[glass] Remove it too if you like: rm -rf \"$DATA_DIR\""
