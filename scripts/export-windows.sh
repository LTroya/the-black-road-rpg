#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_WIN="$ROOT_DIR/dist/windows"
OUT_ZIP="$ROOT_DIR/dist/BlackRoadRPG-windows-x86_64.zip"

mkdir -p "$DIST_WIN"
rm -f "$DIST_WIN/BlackRoadRPG.exe" "$DIST_WIN/BlackRoadRPG.pck"

python3 "$ROOT_DIR/scripts/bake-client-data.py"
godot --headless --path "$ROOT_DIR/client-godot" --import
godot --headless --path "$ROOT_DIR/client-godot" --export-release "Windows Desktop" "$DIST_WIN/BlackRoadRPG.exe"
# Godot can fail (e.g. missing export templates) without a non-zero exit: keep the published
# archive until a new binary really exists.
[[ -s "$DIST_WIN/BlackRoadRPG.exe" ]] || { echo "Windows export failed; $OUT_ZIP left untouched" >&2; exit 1; }

(
  cd "$DIST_WIN"
  rm -f "$OUT_ZIP.tmp"
  zip -9 "$OUT_ZIP.tmp" BlackRoadRPG.exe
)
mv -f "$OUT_ZIP.tmp" "$OUT_ZIP"

ls -lh "$DIST_WIN/BlackRoadRPG.exe" "$OUT_ZIP"
