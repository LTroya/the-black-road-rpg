#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_WIN="$ROOT_DIR/dist/windows"
OUT_ZIP="$ROOT_DIR/dist/BlackRoadRPG-windows-x86_64.zip"

mkdir -p "$DIST_WIN"
rm -f "$DIST_WIN/BlackRoadRPG.exe" "$DIST_WIN/BlackRoadRPG.pck" "$OUT_ZIP"

godot --headless --path "$ROOT_DIR/client-godot" --export-release "Windows Desktop" "$DIST_WIN/BlackRoadRPG.exe"

(
  cd "$DIST_WIN"
  zip -9 "$OUT_ZIP" BlackRoadRPG.exe
)

ls -lh "$DIST_WIN/BlackRoadRPG.exe" "$OUT_ZIP"
