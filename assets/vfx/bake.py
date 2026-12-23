#!/usr/bin/env python3
"""Compile shared spell artwork. Run with --check to verify the committed web and Godot assets."""
import argparse
import json
from pathlib import Path
import tomllib

import hero_spells

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "client-godot" / "assets" / "vfx"
ANCHORS = {"body", "field", "fan", "point", "ray", "hit", "ally"}


def bake():
    catalog = tomllib.loads((ROOT / "data" / "abilities.toml").read_text())
    classes = tomllib.loads((ROOT / "data" / "classes.toml").read_text())["classes"]
    active = {key for hero in classes for key in hero["active_abilities"]}
    skills = {a["vfx_id"]: a for a in catalog["abilities"] if a["id"] in active}
    definitions = {}
    for build in (hero_spells.cleric, hero_spells.spartan, hero_spells.assassin,
                  hero_spells.magician, hero_spells.ranger, hero_spells.warlock):
        for key, spell in build().items():
            if key in definitions:
                raise ValueError(f"Repeated effect {key}")
            definitions[key] = spell
    if definitions.keys() != skills.keys():
        raise ValueError(f"Update the effects for {sorted(definitions.keys() ^ skills.keys())}")

    binary = bytearray()
    meshes = []
    index = {}
    for key, spell in definitions.items():
        skill = skills[key]
        if bool(spell["windup"]) != (skill.get("cast_time_secs", 0) > 0):
            raise ValueError(f"Wind-up mismatch on {key}")
        for phase in ["layers", "windup"]:
            layers = spell[phase]
            if set(layers) - ANCHORS or len(layers) > 4 or (phase == "layers" and not layers):
                raise ValueError(f"Invalid anchors in {key}")
            if "ally" in layers and "ally_heal" not in skill:
                raise ValueError(f"Unexpected ally cue on {key}")
            if "field" in layers and not skill.get("radius"):
                raise ValueError(f"No radius to size {key}")
            for anchor, mesh in layers.items():
                if mesh.duration > 1.7 or len(mesh.indices) > 3 * 2000:
                    raise ValueError(f"Check lifetime and triangles on {key}.{anchor}")
                if mesh not in index:
                    index[mesh] = len(meshes)
                    meshes.append(mesh.pack(binary))
                layers[anchor] = index[mesh]

    document = {"version": 1, "effects": definitions, "meshes": meshes}
    return {
        "hero_effects.json": (json.dumps(document, indent=2) + "\n").encode(),
        "hero_effects.bin": binary,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    files = bake()
    for name, contents in files.items():
        path = OUT / name
        if args.check:
            if not path.is_file() or path.read_bytes() != contents:
                raise SystemExit(f"Stale {name}. Run python3 assets/vfx/bake.py")
        else:
            OUT.mkdir(parents=True, exist_ok=True)
            path.write_bytes(contents)
    data = json.loads(files["hero_effects.json"])
    print(f"{len(data['effects'])} skills, {len(data['meshes'])} meshes, "
          f"{len(files['hero_effects.bin']) / 1024:.0f} KiB, "
          f"largest mesh {max(m['indices'] // 3 for m in data['meshes'])} triangles")


if __name__ == "__main__":
    main()
