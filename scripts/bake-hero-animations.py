#!/usr/bin/env python3
"""Index only playable GLBs for Vite and verify the linked hero animation reference."""

import argparse
import json
import re
import struct
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RESOURCES = ROOT / "crates/control-plane/resources"
MODELS = Path("client-godot/assets/models/characters")
MODULE = RESOURCES / "js/codex/rigs.generated.ts"
GUIDE = ROOT / "assets/characters/ANIMATIONS.md"
SITE = "https://blackroad.brokenbutfine.xyz/heroes"
FPS = 30


def frame(seconds):
    if seconds is None:
        return None
    value = seconds * FPS
    if abs(value - round(value)) > 0.001:
        raise ValueError(f"Expected a {FPS} fps key at {seconds} s")
    return round(value)


def inspect(rig):
    # GLB 2 stores a JSON chunk before the binary geometry, motion and textures.
    with (ROOT / MODELS / f"{rig}.glb").open("rb") as source:
        magic, version, _, size, chunk = struct.unpack("<4sIII4s", source.read(20))
        if (magic, version, chunk) != (b"glTF", 2, b"JSON"):
            raise ValueError(f"{rig} is not a GLB 2 export")
        model = json.loads(source.read(size))
    metadata = [n["extras"] for n in model["nodes"] if "impact_seconds" in n.get("extras", {})]
    if len(metadata) != 1:
        raise ValueError(f"{rig} must have one armature with impact_seconds")
    extras = metadata[0]
    cues = extras["impact_seconds"]
    exits = extras.get("locomotion_after_seconds", {})
    clips = {}
    for animation in model["animations"]:
        name = animation["name"]
        end = frame(max(model["accessors"][s["input"]]["max"][0] for s in animation["samplers"]))
        cue, exit_frame = frame(cues.get(name)), frame(exits.get(name))
        if name in clips or not end or (cue is not None and not 0 < cue < end):
            raise ValueError(f"{rig} has an invalid clip or cue for {name}")
        if exit_frame is not None and (cue is None or not cue < exit_frame <= end):
            raise ValueError(f"{rig} has an invalid movement cue for {name}")
        clips[name] = end, cue, exit_frame
    if (cues.keys() | exits.keys()) - clips.keys():
        raise ValueError(f"{rig} has timing metadata for a missing clip")
    return clips, extras.get("projectile", {}).get("socket")


def reference(chapter, hero, abilities):
    rig = chapter["rig"]
    clips, socket = inspect(rig)
    if inspect(rig + "_evolution") != (clips, socket):
        raise ValueError(f"{rig} and its evolution disagree on clips, timing or release socket")
    slug = chapter["slug"]
    base, evolved = (chapter["forms"][form]["name"] for form in ("hero", "evolution"))
    url = f"{SITE}?class={slug}"
    rows = {"Idle": "Idle", "Run": "Run"}
    attacks = chapter["attacks"]
    if bool(socket) != ("Attack_Cast" in attacks):
        raise ValueError(f"{rig} needs matching ranged attack and release socket")
    for i, (clip, attack) in enumerate(attacks.items(), 1):
        kind = ("Basic" if clip == "Attack_Cast" else "Alternate") if socket else f"Basic {i}"
        rows[clip] = f"{kind} · {attack['name']}"
    for ability_id in hero["active_abilities"]:
        ability = abilities[ability_id]
        matches = [name for name in clips if ability_id.endswith("_" + name.lower())]
        if len(matches) != 1:
            raise ValueError(f"{rig} needs one clip for {ability_id}, found {matches}")
        rows[matches[0]] = f"{ability['slot'].upper()} · {ability['display_name']}"
    rows.update(Hit="Hit reaction", Death="Death")
    if rows.keys() != clips.keys() or len(rows) != 4 + len(attacks) + len(hero["active_abilities"]):
        raise ValueError(f"{rig} has missing, duplicate or unlisted clips: {rows.keys() ^ clips.keys()}")
    lines = [
        f"## {chapter['label']}", "",
        f"[{base}]({url}&animation=Idle) · [{evolved}]({url}&form=evolution&animation=Idle)"
        f" · [Design notes](../concepts/{hero['id']}/README.md)", "",
    ]
    if socket:
        lines.extend([f"The basic attack launches from `{socket}`. The melee sweep is an alternate motion.", ""])
    lines.extend(["| Motion | Play | Clip | Length | Cue | Run from |", "|---|---|---|---:|---:|---:|"])
    for clip, label in rows.items():
        end, cue, move = clips[clip]
        if clip not in ("Idle", "Run", "Hit", "Death") and cue is None:
            raise ValueError(f"{rig} is missing the cue for {clip}")
        links = f"[Hero]({url}&animation={clip}) · [Evolution]({url}&form=evolution&animation={clip})"
        lines.append(f"| {label} | {links} | `{clip}` | {end / FPS:.2f} s | {cue or '—'} | {move or '—'} |")
    return lines, len(rows)


def generate():
    chapters = json.loads((RESOURCES / "images/codex/catalog.json").read_text())
    classes = tomllib.loads((ROOT / "data/classes.toml").read_text())["classes"]
    heroes = {c["visual_rig_id"]: c for c in classes}
    abilities = {a["id"]: a for a in tomllib.loads((ROOT / "data/abilities.toml").read_text())["abilities"]}
    imports = ["// Generated by scripts/bake-hero-animations.py. Only playable forms enter the web build.",
               "import type { PlayableForm } from './catalog';"]
    models = []
    sections = []
    count = 0
    for chapter in chapters:
        rig = chapter["rig"]
        if not re.fullmatch(r"rig_[a-z0-9_]+", rig):
            raise ValueError(f"Invalid rig identifier {rig!r}")
        for name in (rig, rig + "_evolution"):
            imports.append(f"import {name} from '../../../../../{MODELS}/{name}.glb?url';")
        models.append(f"    {rig}: {{ hero: {rig}, evolution: {rig}_evolution }},")
        lines, total = reference(chapter, heroes[rig], abilities)
        count += 2 * total
        sections.extend(["", *lines])
    module = [*imports, "", "export const rigs: Record<string, Record<PlayableForm, string>> = {", *models, "};"]
    guide = [
        "# Hero animations", "",
        "<!-- Generated by scripts/bake-hero-animations.py. Edit the source data and regenerate. -->", "",
        f"Select **Hero** or **Evolution** beside a move to play it in [Heroes]({SITE}). "
        f"The {len(chapters)} pairs have {count} playable clips across both forms. "
        "Press **V** to compare the same pose.", "",
        "Select **Contact**, **Release** or **Skill cue** to pause at the marked frame. "
        "The slider steps through the original motion at 30 frames per second, starting with frame 0. "
        "**Run from** is the first frame when movement can take over the recovery.", "",
        "Each melee basic needs its own confirmed attack. A ranged cue marks launch, before the projectile arrives. "
        "Skill cues mark poses, including buffs and heals. Clip length is independent of attack speed and cooldown. "
        "Toggle **VFX** to compare trails, projectile flight and [skill effects](../vfx/README.md) at the same frame. "
        "The gallery uses short demonstration distances. Try the [playground](../../client-godot/README.md#combat-playground) "
        "for actual targeting, healing, status effects and combat timing.", "",
        " · ".join(f"[{c['label']}](#{c['label'].lower()})" for c in chapters),
        *sections, "", "See the [kit guide](README.md#hero-animation-previews) for controls, rebuilding and verification.",
    ]
    return {MODULE: "\n".join(module) + "\n", GUIDE: "\n".join(guide) + "\n"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Report stale output without writing files")
    args = parser.parse_args()
    for path, text in generate().items():
        if args.check:
            if not path.exists() or path.read_text() != text:
                raise SystemExit(f"Out of date: {path.relative_to(ROOT)}. Run python3 scripts/bake-hero-animations.py")
        else:
            path.write_text(text)
        print(f"{'Checked' if args.check else 'Wrote'} {path.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
