#!/usr/bin/env python3
"""Bakes the catalog slices the Godot client reads into `client-godot/data/` before an export.

The repo build reads `data/*.toml` directly; an exported build has no `../data`, and Godot only
packs files it can load as resources, so the class list ships as JSON. Generated, not committed.

`obstacles.json` holds every zone's expanded server obstacles (`rpg_core::navigation`, via the
`zone_obstacles` example) for the offline sandbox; live servers send them in `Welcome`.
"""
import json
import pathlib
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
