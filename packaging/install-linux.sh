#!/usr/bin/env bash
set -euo pipefail

# Linux test installer for Glass Dashboard.
# Installs the binary to ~/.local/bin/glass-dashboard, its icon, and a desktop entry.
# Works either from a local checkout or via:
#   curl -fsSL https://raw.githubusercontent.com/danny19862025/glass-dashboard/linux-test-install/packaging/install-linux.sh | bash

REPO_URL="${GLASS_REPO:-https://github.com/danny19862025/glass-dashboard.git}"
BRANCH="${GLASS_BRANCH:-linux-test-install}"
PREFIX="${GLASS_PREFIX:-$HOME/.local}"
BIN_DIR="$PREFIX/bin"
APP_DIR="$PREFIX/share/applications"
ICON_DIR="$PREFIX/share/icons/hicolor/256x256/apps"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/glass"

say() { printf '\033[1;36m[glass]\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m[glass]\033[0m %s\n' "$*" >&2; }
die() { printf '\033[1;31m[glass]\033[0m %s\n' "$*" >&2; exit 1; }

check_deps() {
  local missing=()

  command -v cargo >/dev/null 2>&1 || missing+=("rust/cargo (https://rustup.rs)")
  command -v pkg-config >/dev/null 2>&1 || missing+=("pkg-config")

  if command -v pkg-config >/dev/null 2>&1; then
    pkg-config --exists gtk+-3.0 || missing+=("gtk+-3.0")
    pkg-config --exists webkit2gtk-4.1 || missing+=("webkit2gtk-4.1")
    pkg-config --exists openssl || missing+=("openssl")
  fi

  if [ "${#missing[@]}" -gt 0 ]; then
    warn "Missing build dependencies: ${missing[*]}"
    echo ""
    echo "Install the system libraries for your distro, then run this script again:"
    echo "  Debian / Ubuntu:  sudo apt install build-essential pkg-config libgtk-3-dev libwebkit2gtk-4.1-dev libssl-dev"
    echo "  Fedora:           sudo dnf install gcc pkgconf-pkg-config gtk3-devel webkit2gtk4.1-devel openssl-devel"
    echo "  Arch / CachyOS:   sudo pacman -S base-devel pkgconf gtk3 webkit2gtk-4.1 openssl"
    echo "  openSUSE:         sudo zypper install gcc pkg-config gtk3-devel webkit2gtk3-devel libopenssl-devel"
    echo "  Gentoo:           sudo emerge --ask --noreplace virtual/pkgconfig x11-libs/gtk+:3 net-libs/webkit-gtk:4.1 dev-libs/openssl"
    echo ""
    echo "If cargo is missing, install Rust from https://rustup.rs"
    exit 1
  fi
}

check_deps

TMP_DIR=""
cleanup() {
  if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then
    rm -rf "$TMP_DIR"
  fi
}
trap cleanup EXIT

# Detect whether we are already inside a glass-dashboard checkout.
SRC_DIR=""
if [ -f "./Cargo.toml" ] && grep -q 'name = "glass-dashboard"' ./Cargo.toml 2>/dev/null; then
  SRC_DIR="$(pwd)"
  say "Building from local checkout: $SRC_DIR"
else
  command -v git >/dev/null 2>&1 || die "git is required to clone $REPO_URL"
  TMP_DIR="$(mktemp -d -t glass-dashboard-XXXXXX)"
  say "Cloning $REPO_URL (branch: $BRANCH)..."
  git clone --depth 1 --branch "$BRANCH" "$REPO_URL" "$TMP_DIR"
  SRC_DIR="$TMP_DIR"
fi

say "Building Glass in release mode (first build may take a couple of minutes)..."
(cd "$SRC_DIR" && cargo build --release)

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR" "$DATA_DIR"

say "Installing binary to $BIN_DIR/glass-dashboard"
install -m 755 "$SRC_DIR/target/release/glass-dashboard" "$BIN_DIR/glass-dashboard"

if [ -f "$SRC_DIR/assets/glass.png" ]; then
  say "Installing icon to $ICON_DIR/glass-dashboard.png"
  install -m 644 "$SRC_DIR/assets/glass.png" "$ICON_DIR/glass-dashboard.png"
fi

say "Creating desktop entry at $APP_DIR/glass-dashboard.desktop"
cat > "$APP_DIR/glass-dashboard.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Glass
Comment=A floating glass sidebar for your desktop
Exec=$BIN_DIR/glass-dashboard
Icon=glass-dashboard
Terminal=false
Categories=Utility;Office;
Keywords=dashboard;tasks;notes;focus;calendar;weather;music;
StartupNotify=false
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "$PREFIX/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo ""
say "Glass (Linux test build) installed!"
echo "  Binary:  $BIN_DIR/glass-dashboard"
echo "  Desktop: $APP_DIR/glass-dashboard.desktop"
echo "  Data:    $DATA_DIR/dashboard.json"
echo ""
case ":$PATH:" in
  *":$BIN_DIR:"*)
    echo "Run it with:  glass-dashboard"
    ;;
  *)
    warn "$BIN_DIR is not in your PATH. Run it with:"
    echo "  $BIN_DIR/glass-dashboard"
    echo "Or add this to your shell profile:  export PATH=\"$BIN_DIR:\$PATH\""
    ;;
esac
echo "You can also launch Glass from your application menu."
