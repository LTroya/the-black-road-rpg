#!/usr/bin/env bash
# Turnaround image -> rigged, animated, textured game character (.glb in client-godot).
#
#   make_character.sh <name> <turnaround.jpg> [--tris 8000] [--anim-style one_hand] [--test] [--seed 1234]
#
#   1. split the turnaround into front/left/back views        (PC)
#   2. Hunyuan3D-2mv shape + Hunyuan3D-Paint texture            (PC, RTX GPU)
#   3. decimate, fit shared rig, skin, animate, render, export (server, Blender + _kit/ai_import.py)
#
# --test : sandbox run; writes to /tmp/ai-<name> on the server and touches nothing in the repo.
# Without --test it creates assets/characters/<name>/ (refuses if that folder already exists).
set -euo pipefail

NAME="${1:?name}"; SRC="${2:?turnaround image}"; shift 2
TRIS=8000; STYLE=one_hand; TEST=0; SEED=1234
while [ $# -gt 0 ]; do
  case "$1" in
    --tris) TRIS="$2"; shift 2;;
    --anim-style) STYLE="$2"; shift 2;;
    --seed) SEED="$2"; shift 2;;
    --test) TEST=1; shift;;
    *) echo "unknown arg $1"; exit 1;;
  esac
done

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(dirname "$HERE")"
PY="$ROOT/Hunyuan3D2_WinPortable/python_standalone/python.exe"
export HF_HUB_CACHE="$ROOT/Hunyuan3D2_WinPortable/HuggingFaceHub"
export HY3DGEN_MODELS="$HF_HUB_CACHE"
export U2NET_HOME="$ROOT/Hunyuan3D2_WinPortable/extras"
SERVER="ltroya@ltroya-local-server.tail007d01.ts.net"
REPO="Servers/black-road-rpg"
WORK="$ROOT/work/$NAME"
T0=$(date +%s)

if [ "$TEST" = 0 ]; then
  if ssh -o BatchMode=yes "$SERVER" "test -e $REPO/assets/characters/$NAME"; then
    echo "assets/characters/$NAME already exists on the server. Use another name or --test." >&2
    exit 2
  fi
fi

mkdir -p "$WORK"
cp "$SRC" "$WORK/turnaround${SRC##*.}" 2>/dev/null || cp "$SRC" "$WORK/"
echo "== [1/3] split views"
"$PY" "$HERE/split_turnaround.py" "$SRC" "$WORK/views" 2>&1 | grep -a "^\[split"
echo "== [2/3] shape + texture (GPU)"
"$PY" -u "$HERE/gen3d.py" "$WORK/views" "$WORK/out" --texture --seed "$SEED" 2>&1 | grep -aE "^\[gen3d|Error|Traceback"
test -f "$WORK/out/textured.glb"
T1=$(date +%s)

echo "== [3/3] rig + animate + export (server Blender)"
if [ "$TEST" = 1 ]; then
  DEST="/tmp/ai-$NAME"; OUTARG="--out $DEST"
else
  DEST="$REPO/assets/characters/$NAME"; OUTARG=""
fi
ssh -o BatchMode=yes "$SERVER" "mkdir -p $DEST/ai_source/views"
scp -q "$WORK/out/textured.glb" "$WORK/out/shape.glb" "$SERVER:$DEST/ai_source/"
scp -q "$WORK"/views/*.png "$SERVER:$DEST/ai_source/views/"
scp -q "$SRC" "$SERVER:$DEST/ai_source/"
ssh -o BatchMode=yes "$SERVER" bash -s <<EOF
cd ~/$REPO
blender -b --factory-startup --python assets/characters/_kit/ai_import.py -- $NAME $DEST/ai_source/textured.glb --tris $TRIS --anim-style $STYLE $OUTARG > /tmp/ai_import_$NAME.log 2>&1 || { tail -30 /tmp/ai_import_$NAME.log; exit 1; }
grep -a "^\[ai_import" /tmp/ai_import_$NAME.log
EOF
scp -q "$SERVER:$DEST/${NAME}_3d_preview.png" "$WORK/${NAME}_3d_preview.png"
T2=$(date +%s)
echo "== done: GPU $((T1 - T0))s, Blender $((T2 - T1))s, total $((T2 - T0))s"
echo "   preview: $WORK/${NAME}_3d_preview.png"
[ "$TEST" = 1 ] && echo "   sandbox: $SERVER:$DEST" || echo "   godot:   client-godot/assets/models/characters/rig_$NAME.glb"
