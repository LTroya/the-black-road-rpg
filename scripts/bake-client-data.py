#!/usr/bin/env python3
"""Bakes the catalog slices the Godot client reads into `client-godot/data/` before an export.

The repo build reads `data/*.toml` directly; an exported build has no `../data`, and Godot only
packs files it can load as resources, so the class list ships as JSON. Generated, not committed.

`obstacles.json` holds every zone's expanded server obstacles (`rpg_core::navigation`, via the
`zone_obstacles` example) for the offline sandbox. `zones.json` contains local map names,
bounds, stops and waypoints. Live servers send these details in `Welcome`.
"""
import json
import pathlib
import shutil
import subprocess
import tomllib

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "client-godot" / "data"

classes = tomllib.loads((ROOT / "data" / "classes.toml").read_text())["classes"]
OUT.mkdir(exist_ok=True)
(OUT / "classes.json").write_text(
    json.dumps(
        [
            {
                "id": c["id"],
                "display_name": c["display_name"],
                "resource_type": c["resource_type"],
                "attack_range": c["attack_range"],
            }
            for c in classes
        ],
        indent=2,
    )
    + "\n"
)
print(f"baked {len(classes)} classes -> {OUT / 'classes.json'}")

# Reuse the gallery's small portraits and spell icons, without shipping the full illustrations.
art = ROOT / "crates" / "control-plane" / "resources" / "images" / "codex"
images = OUT / "playground"
images.mkdir(exist_ok=True)
by_rig = {c["visual_rig_id"]: c for c in classes}
roster = []
for chapter in json.loads((art / "catalog.json").read_text()):
    hero = by_rig[chapter["rig"]]
    roster.append({
        "id": hero["id"], "label": chapter["label"], "slug": chapter["slug"],
        "role": hero["role"], "aliases": chapter.get("aliases", []),
        "hero_name": chapter["forms"]["hero"]["name"],
        "evolution_name": chapter["forms"]["evolution"]["name"],
    })
    for form, suffix in (("hero", ""), ("evolution", "_evolution")):
        portrait = art / chapter["rig"] / f"{form}-portrait.webp"
        shutil.copyfile(portrait, images / f"{hero['id']}{suffix}.webp")

spells = {}
catalog = tomllib.loads((ROOT / "data" / "abilities.toml").read_text())
for ability in catalog["abilities"]:
    if ability["slot"] == "passive":
        continue
    icon = ability["id"] + ".webp"
    if (art / "abilities" / icon).is_file():
        shutil.copyfile(art / "abilities" / icon, images / icon)
    spells[ability["id"]] = {
        "description": ability["description"],
        "targets_fallen": any(e["type"] == "resurrect" for e in ability["effects"]),
    }
(OUT / "playground.json").write_text(json.dumps({"roster": roster, "spells": spells}, indent=2) + "\n")
print(f"baked {len(roster)} hero pairs and {len(spells)} skills for the playground")

# Keep offline bounds and interaction markers in lockstep with the live Welcome.
catalog_zones = tomllib.loads((ROOT / "data" / "zones.toml").read_text())["zones"]
fields = ("display_name", "half_extent", "sites", "waypoint_pos", "is_safe_town",
          "recommended_level_min", "recommended_level_max")
layout = {zone["id"]: {key: zone[key] for key in fields if key in zone} for zone in catalog_zones}
(OUT / "zones.json").write_text(json.dumps(layout, indent=2) + "\n")

obstacles = subprocess.run(
    ["mise", "exec", "--", "cargo", "run", "-q", "-p", "rpg-core", "--example", "zone_obstacles"],
    cwd=ROOT,
    check=True,
    capture_output=True,
    text=True,
).stdout
zones = json.loads(obstacles)
(OUT / "obstacles.json").write_text(json.dumps(zones) + "\n")
print(f"baked obstacles for {len(zones)} zones -> {OUT / 'obstacles.json'}")
