"""
Colossus Shardling — add summoned by the Shattered Colossus (titan_sanctum, Fracture phase).

A ~1.3 m fragment of the Titan that learned to walk: a hunched marble husk around a small amber
core, no head (a crest of shards and a single burning slit), heavy forearms that end in long
crystal blades instead of hands, and stubby plinth legs. Same palette and helpers as the Titan.

  blender -b --factory-startup --python assets/characters/_kit/build.py -- colossus_shardling --quick
  blender -b --factory-startup --python assets/characters/_kit/build.py -- colossus_shardling
"""

import importlib.util
import math
import os
import random

import bmesh
from mathutils import Vector

from brkit import add_polyline_trim, mirror_sides

_titan_path = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "shattered_colossus",
                           "character.py")
_spec = importlib.util.spec_from_file_location("character_shattered_colossus_base", _titan_path)
titan = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(titan)

NAME = "colossus_shardling"
LOG_TAG = "ColossusShardling"
SCALE = 1.0

MARBLE, MARBLE_DARK, BASALT, GOLD, CORE, CRACK = range(6)
rock, glow, orb, shard, column, ring_trim, _obj = (titan.rock, titan.glow, titan.orb, titan.shard, titan.column,
                                                   titan.ring_trim, titan._obj)
materials = titan.materials


def _rig():
    """Hunched little construct: long arms, short legs, the chest carries everything."""
    r = {
        "Root": ((0.0, 0.0, 0.0), (0.0, -0.20, 0.0), None, False, False),
        "Pelvis": ((0.0, 0.0, 0.50), (0.0, 0.0, 0.60), "Root", False, True),
        "Spine": ((0.0, 0.0, 0.60), (0.0, -0.02, 0.76), "Pelvis", True, True),
        "Chest": ((0.0, -0.02, 0.76), (0.0, -0.06, 1.06), "Spine", True, True),
        "Neck": ((0.0, -0.08, 1.04), (0.0, -0.10, 1.10), "Chest", False, True),
        "Head": ((0.0, -0.10, 1.10), (0.0, -0.10, 1.30), "Neck", True, True),
        "Socket_Head": ((0.0, -0.10, 1.18), (0.0, -0.24, 1.18), "Head", False, False),
        "Socket_Back": ((0.0, 0.20, 0.98), (0.0, 0.32, 0.98), "Chest", False, False),
        # Back crest of shards on the Cape chain, so it sways when it moves.
        "Cape_01": ((0.0, 0.18, 1.02), (0.0, 0.24, 0.90), "Chest", False, True),
        "Cape_02": ((0.0, 0.24, 0.90), (0.0, 0.26, 0.78), "Cape_01", True, True),
        "Cape_03": ((0.0, 0.26, 0.78), (0.0, 0.26, 0.66), "Cape_02", True, True),
    }
    for side, s in mirror_sides():
        r[f"Clavicle_{side}"] = ((s * 0.08, -0.02, 0.98), (s * 0.34, -0.02, 0.98), "Chest", False, False)
        r[f"UpperArm_{side}"] = ((s * 0.34, -0.02, 0.98), (s * 0.42, -0.04, 0.74), f"Clavicle_{side}", True, True)
        r[f"Forearm_{side}"] = ((s * 0.42, -0.04, 0.74), (s * 0.46, -0.10, 0.48), f"UpperArm_{side}", True, True)
        r[f"Hand_{side}"] = ((s * 0.46, -0.10, 0.48), (s * 0.47, -0.14, 0.30), f"Forearm_{side}", True, True)
        r[f"Socket_Hand_{side}"] = ((s * 0.46, -0.14, 0.40), (s * 0.46, -0.30, 0.40), f"Hand_{side}", False, False)
        r[f"Thigh_{side}"] = ((s * 0.14, 0.0, 0.52), (s * 0.17, -0.01, 0.30), "Pelvis", False, True)
        r[f"Shin_{side}"] = ((s * 0.17, -0.01, 0.30), (s * 0.18, 0.02, 0.08), f"Thigh_{side}", True, True)
        r[f"Foot_{side}"] = ((s * 0.18, 0.02, 0.08), (s * 0.18, -0.14, 0.02), f"Shin_{side}", True, False)
    return r


RIG = _rig()
SKIN = {"cape": (1.02, 0.90, 0.78)}
STUDIO = {
    "world_strength": 0.55,
    "views": [
        ("front", (0.0, -3.6, 0.95), (0.0, 0.0, 0.68), 52.0, None),
        ("hero_34", (-2.2, -2.9, 1.2), (0.0, 0.0, 0.68), 50.0, None),
        ("back", (0.5, 3.5, 1.0), (0.0, 0.0, 0.68), 52.0, None),
        ("iso_52", (0.0, -3.5, 4.4), (0.0, 0.0, 0.60), None, 20.0),
    ],
}


def build_chest(mats):
    """Hunched husk around the core, gold collar fragment. Role: chest."""
    bm = bmesh.new()
    column(bm, 0.0, -0.02, [(0.76, 0.22, 0.17, 0, 0), (0.86, 0.30, 0.21, 0, -0.01), (0.98, 0.34, 0.22, 0, -0.03),
                            (1.06, 0.24, 0.17, 0, -0.06)], segs=12)
    rock(bm, (0.0, -0.18, 0.90), (0.13, 0.06, 0.12), 3, mat=BASALT, jitter=0.06, box=0.0)
    orb(bm, (0.0, -0.22, 0.90), 0.085, seed=4)
    rng = random.Random(7)
    for i in range(6):
        a = math.tau * i / 6 + rng.uniform(-0.2, 0.2)
        rock(bm, (math.cos(a) * 0.15, -0.22, 0.90 + math.sin(a) * 0.14), (0.05, 0.03, 0.04), 10 + i,
             jitter=0.2, box=0.5, rot=(0, math.degrees(a), 0))
    for pts in (((0.10, 1.00), (0.20, 1.03)), ((-0.12, 0.80), (-0.22, 0.84))):
        glow(bm, [(x, -0.22 + abs(x) * 0.1, z) for x, z in pts], (0, -1, 0), width=0.016)
    add_polyline_trim(bm, [(-0.22, -0.12, 1.02), (-0.08, -0.17, 1.06), (0.06, -0.16, 1.05)], 0.03, 0.03, GOLD)
    for _side, s in mirror_sides():   # shoulder rocks
        rock(bm, (s * 0.31, -0.02, 0.99), (0.13, 0.13, 0.11), 20 + int(s), jitter=0.06, box=0.65)
    return _obj("Mesh_Chest", bm, mats)


def build_head(mats):
    """No head: a low stone knob with a burning slit and a fan of shards. Role: head."""
    bm = bmesh.new()
    rock(bm, (0.0, -0.10, 1.13), (0.10, 0.09, 0.08), 31, jitter=0.05, box=0.6)
    glow(bm, [(-0.05, -0.19, 1.14), (0.05, -0.19, 1.14)], (0, -1, 0), width=0.018)
    for i, a in enumerate((-40, -14, 14, 40)):
        shard(bm, (math.sin(math.radians(a)) * 0.06, -0.08, 1.16), 0.20 - abs(a) * 0.002, 0.028,
              (-10, a * 0.8, 0), mat=GOLD if i in (1, 2) else MARBLE)
    return _obj("Mesh_Head", bm, mats)


def build_spine(mats):
    bm = bmesh.new()
    column(bm, 0.0, 0.0, [(0.58, 0.13, 0.11, 0, 0), (0.78, 0.15, 0.12, 0, -0.02)], mat=BASALT, segs=10)
    column(bm, 0.0, 0.0, [(0.64, 0.17, 0.13, 0, 0), (0.68, 0.19, 0.14, 0, 0), (0.72, 0.17, 0.13, 0, -0.01)], segs=10)
    ring_trim(bm, 0.0, 0.0, 0.62, 0.15, 0.12, width=0.012, thick=0.012, mat=CRACK, arc=(200, 340))
    return _obj("Mesh_Spine", bm, mats)


def build_pelvis(mats):
    bm = bmesh.new()
    column(bm, 0.0, 0.0, [(0.46, 0.17, 0.12, 0, 0), (0.54, 0.21, 0.14, 0, 0), (0.60, 0.19, 0.13, 0, 0)], segs=10)
    ring_trim(bm, 0.0, 0.0, 0.57, 0.21, 0.145, width=0.03, thick=0.025)
    return _obj("Mesh_Pelvis", bm, mats)


def build_crest(mats):
    """Shards jutting from the back, swaying on the Cape chain."""
    bm = bmesh.new()
    for i, (z, h, tilt) in enumerate(((0.98, 0.26, -60), (0.86, 0.22, -70), (0.74, 0.16, -80))):
        for _side, s in mirror_sides():
            shard(bm, (s * 0.07, 0.17, z), h, 0.035, (tilt, s * 22, 0), mat=MARBLE if i else GOLD)
        orb(bm, (0.0, 0.19, z - 0.02), 0.022, seed=40 + i)
    return _obj("Mesh_Crest", bm, mats)


def build_arm(mats, side, s):
    out = {}
    bm = bmesh.new()
    column(bm, s * 0.38, -0.03, [(0.96, 0.08, 0.08, 0, 0), (0.86, 0.09, 0.09, s * 0.02, 0), (0.75, 0.07, 0.07, s * 0.04, 0)])
    out[f"UpperArm_{side}"] = (_obj(f"Mesh_UpperArm_{side}", bm, mats), f"upperarm_{side.lower()}")

    bm = bmesh.new()   # heavy forearm block, cracked open
    column(bm, s * 0.42, -0.04, [(0.75, 0.08, 0.08, 0, 0), (0.64, 0.12, 0.12, s * 0.01, -0.02),
                                 (0.52, 0.13, 0.12, s * 0.03, -0.05), (0.47, 0.10, 0.09, s * 0.04, -0.06)])
    ring_trim(bm, s * 0.445, -0.09, 0.53, 0.135, 0.125, width=0.022, thick=0.02)
    glow(bm, [(s * 0.40, -0.17, 0.66), (s * 0.45, -0.18, 0.60), (s * 0.42, -0.18, 0.55)], (0, -1, 0), width=0.014)
    out[f"Forearm_{side}"] = (_obj(f"Mesh_Forearm_{side}", bm, mats), f"forearm_{side.lower()}")

    bm = bmesh.new()   # the blade: two crystal shards growing out of the wrist
    hc = Vector((s * 0.46, -0.11, 0.46))
    rock(bm, hc, (0.07, 0.07, 0.05), 51 + int(s), jitter=0.1, box=0.4, mat=MARBLE_DARK)
    orb(bm, hc + Vector((0, -0.05, -0.02)), 0.028, seed=53)
    shard(bm, hc + Vector((0, -0.02, -0.02)), 0.34, 0.045, (172, s * -6, 0), mat=MARBLE, segments=4)
    shard(bm, hc + Vector((s * 0.04, 0.0, -0.01)), 0.20, 0.03, (165, s * 14, 0), mat=MARBLE_DARK, segments=4)
    out[f"Hand_{side}"] = (_obj(f"Mesh_Hand_{side}", bm, mats), f"hand_{side.lower()}")
    return out


def build_leg(mats, side, s):
    out = {}
    sd = int(s)
    bm = bmesh.new()
    column(bm, s * 0.15, 0.0, [(0.52, 0.09, 0.09, 0, 0), (0.42, 0.10, 0.10, s * 0.01, 0), (0.30, 0.08, 0.08, s * 0.02, -0.01)])
    out[f"Thigh_{side}"] = (_obj(f"Mesh_Thigh_{side}", bm, mats), f"thigh_{side.lower()}")

    bm = bmesh.new()
    column(bm, s * 0.17, 0.0, [(0.30, 0.08, 0.08, 0, -0.01), (0.20, 0.10, 0.10, 0, 0), (0.08, 0.08, 0.08, s * 0.01, 0.02)])
    rock(bm, (s * 0.17, -0.09, 0.28), (0.06, 0.04, 0.05), 61 + sd, jitter=0.06, box=0.7, mat=GOLD)
    out[f"Shin_{side}"] = (_obj(f"Mesh_Shin_{side}", bm, mats), f"shin_{side.lower()}")

    bm = bmesh.new()
    rock(bm, (s * 0.18, -0.04, 0.045), (0.10, 0.14, 0.05), 71 + sd, jitter=0.05, box=0.8, floor=0.0)
    out[f"Foot_{side}"] = (_obj(f"Mesh_Foot_{side}", bm, mats), f"foot_{side.lower()}")
    return out


def build(kit, mats):
    parts = {
        "Chest": (build_chest(mats), "chest"),
        "Head": (build_head(mats), "head"),
        "Spine": (build_spine(mats), "spine"),
        "Pelvis": (build_pelvis(mats), "pelvis"),
        "Crest": (build_crest(mats), "cape"),
    }
    for side, s in mirror_sides():
        parts.update(build_arm(mats, side, s))
        parts.update(build_leg(mats, side, s))
    return {"parts": parts, "props": []}


# ---------------------------------------------------------------------------
# Animations: quick and twitchy, the opposite of the Titan. +X = toward the front.
# ---------------------------------------------------------------------------

def _stance(b=0.0):
    return ({"Spine": (14 + 2 * b, 0, 0), "Chest": (10 + 2 * b, 0, 0), "Head": (-18 - 2 * b, 0, 0),
             "UpperArm_L": (16, 0, 14 + 3 * b), "Forearm_L": (30 + 4 * b, 0, 0),
             "UpperArm_R": (16, 0, -14 - 3 * b), "Forearm_R": (30 + 4 * b, 0, 0),
             "Thigh_L": (24, 0, 6), "Shin_L": (-34, 0, 0), "Foot_L": (10, 0, 0),
             "Thigh_R": (24, 0, -6), "Shin_R": (-34, 0, 0), "Foot_R": (10, 0, 0),
             "Cape_01": (-b * 4, 0, 0), "Cape_02": (b * 3, 0, 0), "Cape_03": (-b * 3, 0, 0)},
            {"Pelvis": (0, -0.04 - 0.01 * b, 0)})


def _m(base, rots=None, locs=None):
    r, l = dict(base[0]), dict(base[1])
    r.update(rots or {})
    l.update(locs or {})
    return r, l


def animate(P):
    P.keyframes("Idle", [(1, *_stance(0.0)), (20, *_stance(1.0)), (40, *_stance(0.0))])

    def scuttle(sw):
        return _m(_stance(), {"Pelvis": (0, 6 * sw, 4 * sw), "Spine": (24, 6 * sw, 0), "Chest": (14, -8 * sw, 0),
                              "Thigh_L": (24 + 34 * sw, 0, 6), "Shin_L": (-34 - 40 * max(0.0, -sw), 0, 0),
                              "Thigh_R": (24 - 34 * sw, 0, -6), "Shin_R": (-34 - 40 * max(0.0, sw), 0, 0),
                              "UpperArm_L": (16 - 30 * sw, 0, 16), "UpperArm_R": (16 + 30 * sw, 0, -16),
                              "Cape_01": (-12, 0, 0), "Cape_02": (-8 + 6 * sw, 0, 0), "Cape_03": (-6 - 6 * sw, 0, 0)},
                  {"Pelvis": (0, -0.06 + 0.04 * abs(sw), 0)})
    P.keyframes("Run", [(f, *scuttle(sw)) for f, sw in ((1, 1.0), (6, 0.0), (11, -1.0), (16, 0.0), (21, 1.0))])

    # Attack_Slash: right blade raised high, then a diagonal slash across (impact at frame 8).
    P.keyframes("Attack_Slash", [
        (1, *_m(_stance(), {"Spine": (4, 16, 0), "UpperArm_R": (150, 0, -24), "Forearm_R": (40, 0, 0)})),
        (8, *_m(_stance(), {"Spine": (30, -18, 0), "Chest": (18, -12, 0), "UpperArm_R": (60, 0, 20),
                            "Forearm_R": (6, 0, 0), "UpperArm_L": (-10, 0, 24)},
                {"Pelvis": (0, -0.08, -0.02)})),
        (14, *_m(_stance(), {"Spine": (26, -14, 0), "UpperArm_R": (56, 0, 16), "Forearm_R": (10, 0, 0)},
                 {"Pelvis": (0, -0.07, -0.02)})),
        (24, *_stance()),
    ])

    P.keyframes("Hit", [
        (1, *_stance()),
        (5, *_m(_stance(), {"Spine": (-4, 6, 0), "Chest": (-6, 4, 0), "Head": (-30, -8, 0),
                            "UpperArm_L": (0, 0, 34), "UpperArm_R": (0, 0, -34)},
                {"Pelvis": (0, 0.03, -0.03)})),
        (14, *_stance()),
    ])

    # Death: it cracks apart and collapses into a heap of stone.
    P.keyframes("Death", [
        (1, *_stance()),
        (8, *_m(_stance(), {"Spine": (-20, 0, 8), "Chest": (-14, 0, 0), "Head": (-40, 0, 0),
                            "UpperArm_L": (20, 0, 60), "UpperArm_R": (20, 0, -60)})),
        (26, *_m(_stance(), {"Spine": (60, 0, 14), "Chest": (30, 0, 0), "Head": (10, 20, 0),
                             "UpperArm_L": (60, 0, 70), "Forearm_L": (10, 0, 0),
                             "UpperArm_R": (40, 0, -80), "Forearm_R": (0, 0, 0),
                             "Thigh_L": (90, 0, 20), "Shin_L": (-130, 0, 0),
                             "Thigh_R": (80, 0, -24), "Shin_R": (-130, 0, 0)},
                 {"Pelvis": (0, -0.30, 0.06)})),
    ])
