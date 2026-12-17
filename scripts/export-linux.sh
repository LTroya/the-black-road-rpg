#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_LINUX="$ROOT_DIR/dist/linux"
OUT_TGZ="$ROOT_DIR/dist/BlackRoadRPG-linux-x86_64.tar.gz"

mkdir -p "$DIST_LINUX"
rm -f "$DIST_LINUX/BlackRoadRPG.x86_64" "$DIST_LINUX/BlackRoadRPG.pck" "$OUT_TGZ"

godot --headless --path "$ROOT_DIR/client-godot" --export-release "Linux" "$DIST_LINUX/BlackRoadRPG.x86_64"
chmod +x "$DIST_LINUX/BlackRoadRPG.x86_64"

# tar keeps the executable bit, so players can run it straight after extracting.
tar -C "$DIST_LINUX" -czf "$OUT_TGZ" BlackRoadRPG.x86_64

ls -lh "$DIST_LINUX/BlackRoadRPG.x86_64" "$OUT_TGZ"
