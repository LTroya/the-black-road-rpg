#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEST="${1:-$ROOT_DIR/dist/playground}"
mkdir -p "$DEST"
DEST="$(cd "$DEST" && pwd)"
stage="$(mktemp -d "$DEST/.export.XXXXXXXX")"
trap 'rm -rf -- "$stage"' EXIT

python3 "$ROOT_DIR/scripts/bake-client-data.py"
godot --headless --path "$ROOT_DIR/client-godot" --import
godot --headless --path "$ROOT_DIR/client-godot" --export-release "Playground Web" "$stage/arena.html"
# Some Godot export errors still return success. Verify the complete bundle before publishing.
for suffix in wasm pck js html; do
    [[ -s "$stage/arena.$suffix" ]] || { echo "Missing arena.$suffix" >&2; exit 1; }
done
grep -q 'black-road:' "$stage/arena.html" || { echo 'Missing playground shell' >&2; exit 1; }
for asset in "$stage"/*; do
    [[ "$asset" == "$stage/arena.html" ]] || mv -f "$asset" "$DEST/"
done
mv -f "$stage/arena.html" "$DEST/"
ls -lh "$DEST"/arena.*
