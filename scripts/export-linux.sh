#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_LINUX="$ROOT_DIR/dist/linux"
OUT_TGZ="$ROOT_DIR/dist/BlackRoadRPG-linux-x86_64.tar.gz"

mkdir -p "$DIST_LINUX"
rm -f "$DIST_LINUX/BlackRoadRPG.x86_64" "$DIST_LINUX/BlackRoadRPG.pck"

python3 "$ROOT_DIR/scripts/bake-client-data.py"
godot --headless --path "$ROOT_DIR/client-godot" --import
godot --headless --path "$ROOT_DIR/client-godot" --export-release "Linux" "$DIST_LINUX/BlackRoadRPG.x86_64"
# Godot can fail (e.g. missing export templates) without a non-zero exit: keep the published
# archive until a new binary really exists.
[[ -s "$DIST_LINUX/BlackRoadRPG.x86_64" ]] || { echo "Linux export failed; $OUT_TGZ left untouched" >&2; exit 1; }
chmod +x "$DIST_LINUX/BlackRoadRPG.x86_64"

# tar keeps the executable bit, so players can run it straight after extracting.
tar -C "$DIST_LINUX" -czf "$OUT_TGZ.tmp" BlackRoadRPG.x86_64
mv -f "$OUT_TGZ.tmp" "$OUT_TGZ"

ls -lh "$DIST_LINUX/BlackRoadRPG.x86_64" "$OUT_TGZ"
