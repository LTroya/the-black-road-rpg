#!/usr/bin/env python3
"""Bakes the catalog slices the Godot client reads into `client-godot/data/` before an export.

The repo build reads `data/*.toml` directly; an exported build has no `../data`, and Godot only
packs files it can load as resources, so the class list ships as JSON. Generated, not committed.
"""
import json
import pathlib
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
