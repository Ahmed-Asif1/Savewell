#!/usr/bin/env bash
set -euo pipefail

VERSION="${1:-0.1.0}"
PLATFORM="${2:-unix}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
BUNDLE_DIR="$DIST_DIR/Savewell"
ARCHIVE="$DIST_DIR/Savewell-v${VERSION}-${PLATFORM}.tar.gz"

rm -rf "$BUNDLE_DIR" "$ARCHIVE"
mkdir -p "$BUNDLE_DIR/profiles" "$BUNDLE_DIR/recipes"

cp "$ROOT_DIR/target/release/savewell-desktop" "$BUNDLE_DIR/Savewell"
cp "$ROOT_DIR/target/release/savewell" "$BUNDLE_DIR/savewell-cli"
chmod +x "$BUNDLE_DIR/Savewell" "$BUNDLE_DIR/savewell-cli"

cp "$ROOT_DIR/LICENSE" "$BUNDLE_DIR/LICENSE"
cp "$ROOT_DIR/profiles/"*.toml "$BUNDLE_DIR/profiles/"
cp "$ROOT_DIR/recipes/"*.toml "$BUNDLE_DIR/recipes/"

cat > "$BUNDLE_DIR/README.txt" <<EOF
Savewell v${VERSION} - Calm, Safe Local Game Save Editor
=======================================================

1. Run ./Savewell to launch the desktop app.
2. Run ./savewell-cli --help for command-line tools or ./savewell-cli mcp for AI assistants.
3. All backups are stored safely outside your game folders.

Source & Docs: https://github.com/Ahmed-Asif1/Safewell
EOF

tar -czf "$ARCHIVE" -C "$DIST_DIR" Savewell
echo "Packaged: $ARCHIVE"
