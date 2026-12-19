#!/usr/bin/env python3
"""Package a Hero-previews review with ImageMagick 7 and the control plane's Vite Plus."""

import argparse
import json
import re
import shutil
import subprocess
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RESOURCES = ROOT / "crates/control-plane/resources"
OUTPUT = RESOURCES / "images/heroes"
VIEWS = ("front", "turn", "rear", "overhead", "away", "action", "battle", "run", "fall")
GODOT = ("before-front", "final-front", "final-overhead", "final-rear", "final-raise",
         "final-slash", "final-guard", "final-bash", "final-run", "final-fall")
COLUMNS = 8


def identifier(value):
    if not re.fullmatch(r"[a-zA-Z0-9_]+", value):
        raise ValueError(f"Unexpected asset name: {value!r}")
    return value


def encode(destination, files, width, height, *, atlas=False):
    destination.parent.mkdir(exist_ok=True, parents=True)
    command = ["magick", "montage"] if atlas else ["magick"]
    command += [str(file) for file in files]
    if atlas:
        # Preserve every RGBA frame in playback order, including empty padding.
        command += ["-background", "none", "-geometry", "+0+0", "-tile", f"{COLUMNS}x",
                    "-define", "webp:lossless=true"]
        width *= COLUMNS
        height *= (len(files) + COLUMNS - 1) // COLUMNS
    else:
        command += ["-quality", "96", "-define", "webp:use-sharp-yuv=true"]
    subprocess.run([*command, "-strip", str(destination)], check=True)
    size = subprocess.check_output(["magick", "identify", "-format", "%wx%h", destination], text=True)
    if size != f"{width}x{height}":
        raise ValueError(f"Unexpected image size {size} in {destination}")


def bake(source, out):
    roster = json.loads((source / "roster.json").read_text())
    catalog = tomllib.loads((ROOT / "data/classes.toml").read_text())
    classes = {c["id"]: c for c in catalog["classes"]}
    aliases = {f"rig_{old}": classes[new] for old, new in catalog.get("class_aliases", {}).items()}
    # Older review folders keep their source names. Export the current rig IDs and labels.
    for hero in roster["heroes"]:
        if renamed := aliases.get(hero["visual_rig_id"]):
            hero.update(visual_rig_id=renamed["visual_rig_id"], label=renamed["display_name"])
    projection = roster["projection"]
    directions = projection["directions"]
    if len(directions) != COLUMNS or projection["size_px"] != 256:
        raise ValueError("Expected eight 256px directions")
    rigs = [hero["visual_rig_id"] for hero in roster["heroes"]]
    if not rigs or len(rigs) != len(set(rigs)):
        raise ValueError("Expected a non-empty roster with unique visual rig IDs")
    heroes = []
    for hero in roster["heroes"]:
        folder = source / identifier(hero["id"])
        rig = identifier(hero["visual_rig_id"])
        for edition in ("before", "after"):
            for view in VIEWS:
                encode(out / rig / f"{edition}-{view}.webp", [folder / edition / f"{view}.png"], 512, 512)
        frames = [folder / edition / f"{identifier(direction)}.png"
                  for edition in ("earlier-directions", "directions") for direction in directions]
        encode(out / rig / "directions.webp", frames, 256, 256, atlas=True)
        # Only publish display metadata. The review also includes private source paths and logs.
        heroes.append({key: hero[key] for key in (
            "visual_rig_id", "label", "note", "approved", "triangles", "previous_triangles",
            "clip", "frame", "bones", "actions", "samples",
        )})
        previous = [old for old, new in aliases.items() if new["visual_rig_id"] == rig]
        if previous:
            heroes[-1]["aliases"] = previous

    motion = json.loads((source / "Motion/manifest.json").read_text())
    comparison = json.loads((source / "Motion/comparison.json").read_text())
    if renamed := aliases.get(motion["visual_rig_id"]):
        motion["visual_rig_id"] = renamed["visual_rig_id"]
    if motion["visual_rig_id"] not in rigs:
        raise ValueError("Motion study has no matching hero")
    clips = {}
    for name, clip in motion["clips"].items():
        identifier(name)
        length = clip["frame_count"]
        for renderer in ("game", "bake"):
            frames = [source / "Motion" / renderer / f"{name}-{n:02}.png" for n in range(1, length + 1)]
            encode(out / "motion" / f"{renderer}-{name}.webp", frames, 256, 256, atlas=True)
        schedules = comparison[name]
        clips[name] = {
            "frames": length,
            "keys": clip["keys"],
            "selected": schedules["selected"]["keep"],
            "alternate": schedules["sampled_15"]["keep"],
        }

    for view in GODOT:
        encode(out / "godot" / f"{view}.webp", [source / "Godot" / f"{view}.png"], 640, 640)
    draws = json.loads((source / "checks/draws.json").read_text())
    if len(draws) != 20:
        raise ValueError("Expected all five presentation modes, two party sizes and both nameplate settings")
    for key in draws:
        if not re.fullmatch(r"[48]-(rig|lit|earlier|match|revised)-(hud|clear)", key):
            raise ValueError(f"Unknown scene: {key}")
        encode(out / "encounter" / f"{key}.webp", [source / "Encounter" / f"{key}.png"], 1280, 720)

    review = {
        "heroes": heroes, "directions": directions, "pitch": projection["pitch"], "columns": COLUMNS,
        "motion": {"rig": motion["visual_rig_id"], "fps": motion["fps"], "clips": clips}, "draws": draws,
    }
    (out / "review.json").write_text(json.dumps(review, ensure_ascii=False, indent=4) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="Extracted Hero-previews directory")
    args = parser.parse_args()
    formatter = RESOURCES.parent / "node_modules/.bin/vp"
    if not formatter.is_file():
        parser.error("Run npm ci in crates/control-plane first")
    with tempfile.TemporaryDirectory() as directory:
        staging = Path(directory)
        bake(args.source.resolve(), staging)
        shutil.copytree(staging, OUTPUT, dirs_exist_ok=True)
        subprocess.run([formatter, "fmt", OUTPUT / "review.json"], cwd=RESOURCES.parent, check=True)
        for old_image in OUTPUT.rglob("*.webp"):
            if not (staging / old_image.relative_to(OUTPUT)).exists():
                old_image.unlink()
        print(f"Packaged {len(list(staging.rglob('*.webp')))} web images in {OUTPUT}")
