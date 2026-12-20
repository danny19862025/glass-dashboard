#!/usr/bin/env bash
set -euo pipefail

# macOS test installer for Glass Dashboard.
# Builds from source and installs Glass.app into /Applications (or ~/Applications).
# Works either from a local checkout or via:
#   curl -fsSL https://raw.githubusercontent.com/danny19862025/glass-dashboard/macos-test-install/packaging/install-macos.sh | bash

REPO_URL="${GLASS_REPO:-https://github.com/danny19862025/glass-dashboard.git}"
BRANCH="${GLASS_BRANCH:-macos-test-install}"
DATA_DIR="$HOME/Library/Application Support/Glass"

say() { printf '\033[1;36m[glass]\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m[glass]\033[0m %s\n' "$*" >&2; }
die() { printf '\033[1;31m[glass]\033[0m %s\n' "$*" >&2; exit 1; }

if [ "$(uname -s)" != "Darwin" ]; then
  die "This installer is for macOS. For Linux, use packaging/install-linux.sh on the linux-test-install branch."
fi

check_deps() {
  local missing=()

  xcode-select -p >/dev/null 2>&1 || missing+=("Xcode Command Line Tools (run: xcode-select --install)")
  command -v cargo >/dev/null 2>&1 || missing+=("Rust / cargo (https://rustup.rs)")

  if [ "${#missing[@]}" -gt 0 ]; then
    warn "Missing build prerequisites:"
    for item in "${missing[@]}"; do
      echo "  - $item"
    done
    echo ""
    echo "Install the prerequisites above, then run this script again."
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

VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$SRC_DIR/Cargo.toml" | head -n 1)"
VERSION="${VERSION:-0.1.5}"

if [ -n "${GLASS_APP_DIR:-}" ]; then
  APP_PARENT="$GLASS_APP_DIR"
elif [ -w "/Applications" ]; then
  APP_PARENT="/Applications"
else
  APP_PARENT="$HOME/Applications"
fi

APP_BUNDLE="$APP_PARENT/Glass.app"
mkdir -p "$APP_BUNDLE/Contents/MacOS" "$APP_BUNDLE/Contents/Resources" "$DATA_DIR"

say "Installing Glass.app to $APP_BUNDLE"
cp "$SRC_DIR/target/release/glass-dashboard" "$APP_BUNDLE/Contents/MacOS/glass-dashboard"
chmod 755 "$APP_BUNDLE/Contents/MacOS/glass-dashboard"

# Build Glass.icns from assets/glass.png using macOS sips + iconutil if available.
if [ -f "$SRC_DIR/assets/glass.png" ] && command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
  ICONSET_DIR="$(mktemp -d -t glass-iconset-XXXXXX)/Glass.iconset"
  mkdir -p "$ICONSET_DIR"
  for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$SRC_DIR/assets/glass.png" --out "$ICONSET_DIR/icon_${size}x${size}.png" >/dev/null 2>&1 || true
    size2=$((size * 2))
    sips -z "$size2" "$size2" "$SRC_DIR/assets/glass.png" --out "$ICONSET_DIR/icon_${size}x${size}@2x.png" >/dev/null 2>&1 || true
  done
  iconutil -c icns "$ICONSET_DIR" -o "$APP_BUNDLE/Contents/Resources/Glass.icns" >/dev/null 2>&1 || true
  rm -rf "$(dirname "$ICONSET_DIR")"
fi

cat > "$APP_BUNDLE/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>Glass</string>
  <key>CFBundleExecutable</key>
  <string>glass-dashboard</string>
  <key>CFBundleIconFile</key>
  <string>Glass</string>
  <key>CFBundleIdentifier</key>
  <string>com.danny19862025.glass-dashboard</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Glass</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

echo ""
say "Glass (macOS test build) installed!"
echo "  App:   $APP_BUNDLE"
echo "  Data:  $DATA_DIR/dashboard.json"
echo ""
echo "Launch it from Spotlight / Applications, or run:"
echo "  open \"$APP_BUNDLE\""
