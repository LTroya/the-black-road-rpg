"""
Mossback Golem — boss of the first combat biome (ashen_road).

Original design inspired by generic moss/stone golem references (refs/): a ~2.9 m hunched
golem made of faceted boulders, a huge moss-and-leaf hump over its back and shoulders, a
small head sunk into a chest cavity with two glowing eyes, oversized stone forearms and
fists, short thick legs and glowing green "root" runes. A leaf loincloth hangs in front
on the Cape chain (re-parented to the Pelvis).

  blender -b --factory-startup --python assets/characters/_kit/build.py -- mossback_golem --quick
  blender -b --factory-startup --python assets/characters/_kit/build.py -- mossback_golem
"""

import math
import random
from functools import partial

import bmesh
from mathutils import Euler, Matrix, Vector

from brkit import (add_glow_line, add_leaf, add_rock, build_mesh_obj, cloth_panel, faces_of, make_material,
                   mirror_sides, rock_face_distance, scatter_leaves, scatter_moss)

NAME = "mossback_golem"
LOG_TAG = "MossbackGolem"

# Material slot order shared by every part mesh.
SLOTS = ("stone", "stone_dark", "moss", "leaf", "rune")
STONE, DARK, MOSS, LEAF, RUNE = range(5)


def _golem_rig():
    """Boss proportions: hunched 2.9 m, wide shoulders, long gorilla arms, short legs."""
    r = {
        "Root": ((0.0, 0.0, 0.0), (0.0, -0.30, 0.0), None, False, False),
        "Pelvis": ((0.0, 0.0, 1.05), (0.0, 0.0, 1.25), "Root", False, True),
        "Spine": ((0.0, 0.0, 1.25), (0.0, 0.02, 1.60), "Pelvis", True, True),
        "Chest": ((0.0, 0.02, 1.60), (0.0, 0.04, 2.15), "Spine", True, True),
        "Neck": ((0.0, -0.20, 1.84), (0.0, -0.34, 1.92), "Chest", False, True),
        "Head": ((0.0, -0.34, 1.92), (0.0, -0.34, 2.18), "Neck", True, True),
        "Socket_Head": ((0.0, -0.34, 2.05), (0.0, -0.50, 2.05), "Head", False, False),
        "Socket_Back": ((0.0, 0.62, 2.25), (0.0, 0.78, 2.25), "Chest", False, False),
        # Front leaf loincloth chain, hanging from the Pelvis.
        "Cape_01": ((0.0, -0.33, 1.10), (0.0, -0.35, 0.94), "Pelvis", False, True),
        "Cape_02": ((0.0, -0.35, 0.94), (0.0, -0.35, 0.78), "Cape_01", True, True),
        "Cape_03": ((0.0, -0.35, 0.78), (0.0, -0.34, 0.60), "Cape_02", True, True),
    }
    for side, s in mirror_sides():
        r[f"Clavicle_{side}"] = ((s * 0.15, 0.05, 2.00), (s * 0.72, 0.05, 2.02), "Chest", False, False)
        r[f"UpperArm_{side}"] = ((s * 0.72, 0.05, 2.02), (s * 0.88, 0.06, 1.45), f"Clavicle_{side}", True, True)
        r[f"Forearm_{side}"] = ((s * 0.88, 0.06, 1.45), (s * 0.98, -0.06, 0.88), f"UpperArm_{side}", True, True)
        r[f"Hand_{side}"] = ((s * 0.98, -0.06, 0.88), (s * 1.00, -0.10, 0.48), f"Forearm_{side}", True, True)
        r[f"Socket_Hand_{side}"] = ((s * 0.99, -0.10, 0.66), (s * 0.99, -0.30, 0.66), f"Hand_{side}", False, False)
        r[f"Thigh_{side}"] = ((s * 0.30, 0.0, 1.08), (s * 0.35, -0.03, 0.62), "Pelvis", False, True)
        r[f"Shin_{side}"] = ((s * 0.35, -0.03, 0.62), (s * 0.38, 0.02, 0.16), f"Thigh_{side}", True, True)
        r[f"Foot_{side}"] = ((s * 0.38, 0.02, 0.16), (s * 0.38, -0.30, 0.04), f"Shin_{side}", True, False)
    return r


RIG = _golem_rig()
# Only the loincloth uses the "cape" role: nothing above z0 (no Chest anchor), then 3 bands.
SKIN = {"cape": (1.12, 0.94, 0.78)}
STUDIO = {
    "world_strength": 0.6,
    "views": [
        ("front", (0.0, -7.4, 1.75), (0.0, 0.0, 1.45), 56.0, None),
        ("hero_34", (-4.3, -5.8, 2.30), (0.0, 0.0, 1.45), 54.0, None),
        ("back", (0.9, 7.2, 2.00), (0.0, 0.0, 1.45), 56.0, None),
        ("iso_52", (0.0, -7.2, 9.20), (0.0, 0.0, 1.30), None, 44.0),
    ],
}


def materials(kit):
    return {
        "stone": make_material("Mat_GolemStone", (0.105, 0.085, 0.066), roughness=0.95),
        "stone_dark": make_material("Mat_GolemStoneDark", (0.030, 0.027, 0.025), roughness=0.95),
        "moss": make_material("Mat_GolemMoss", (0.040, 0.105, 0.018), roughness=1.0, sheen=0.4),
        "leaf": make_material("Mat_GolemLeaf", (0.085, 0.26, 0.025), roughness=0.75, sheen=0.3),
        "rune": make_material("Mat_GolemRune", (0.05, 0.40, 0.06), roughness=0.4,
                              emission=(0.12, 1.0, 0.08), emission_strength=1.6),
    }


# ---------------------------------------------------------------------------
# Geometry helpers (rocks, moss, leaves, glowing runes)
# ---------------------------------------------------------------------------

# Kit helpers bound to this mesh's material slots (callers can still pass mat=...).
rock = partial(add_rock, mat=STONE)
moss_cap = partial(scatter_moss, mat=MOSS)
leaf = partial(add_leaf, mat=LEAF)
leaf_spray = partial(scatter_leaves, mat=LEAF)
glow_line = partial(add_glow_line, mat=RUNE)
_surf = rock_face_distance


def root_rune(bm, origin, right, up, normal, scale):
    """Original glyph: a trunk with two branching roots and a crown arc (the golem's sigil)."""
    o, rt, u = Vector(origin), Vector(right) * scale, Vector(up) * scale
    glow_line(bm, [o - u * 0.9, o + u * 0.55], normal)
    glow_line(bm, [o - u * 0.2, o - u * 0.55 - rt * 0.5, o - u * 0.95 - rt * 0.62], normal)
    glow_line(bm, [o - u * 0.2, o - u * 0.55 + rt * 0.5, o - u * 0.95 + rt * 0.62], normal)
    arc = [o + u * 0.55 + rt * math.sin(t) * 0.6 + u * (math.cos(t) - 1.0) * -0.35
           for t in (math.radians(a) for a in (-80, -40, 0, 40, 80))]
    glow_line(bm, arc, normal)


def crack(bm, pts, normal):
    glow_line(bm, pts, normal, width=0.018, depth=0.05)


def crystal(bm, base, height, radius, tilt_deg, mat=RUNE):
    mtx = (Matrix.Translation(base) @ Euler([math.radians(a) for a in tilt_deg], 'XYZ').to_matrix().to_4x4()
           @ Matrix.Translation((0.0, 0.0, height * 0.5)))
    res = bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=True, segments=5, radius1=radius, radius2=0.0,
                                depth=height, matrix=mtx)
    for f in faces_of(res["verts"]):
        f.material_index = mat


def _obj(name, bm, mats, smooth=24.0):
    return build_mesh_obj(name, bm, [mats[k] for k in SLOTS], smooth_angle=smooth)


# ---------------------------------------------------------------------------
# Body parts
# ---------------------------------------------------------------------------

def build_chest(mats):
    """Chest boulder + giant mossy hump + head cavity collar + crystals. Role: chest."""
    rng = random.Random(7)
    bm = bmesh.new()
    rock(bm, (0.0, 0.10, 1.82), (0.66, 0.46, 0.46), 11, jitter=0.07)              # rib boulder
    rock(bm, (0.0, -0.38, 1.68), (0.44, 0.14, 0.21), 12, jitter=0.05, box=0.45)   # chest plate under head
    rock(bm, (0.0, -0.34, 1.98), (0.25, 0.16, 0.22), 13, mat=DARK, jitter=0.05, box=0.0)  # cavity shadow
    rock(bm, (0.0, -0.44, 2.19), (0.27, 0.15, 0.09), 14, jitter=0.10, rot=(-12, 0, 0))   # brow
    for _side, s in mirror_sides():
        rock(bm, (s * 0.25, -0.42, 1.98), (0.09, 0.12, 0.17), 15 + int(s), jitter=0.10)  # cheek pillars
        rock(bm, (s * 0.52, 0.22, 2.20), (0.42, 0.46, 0.38), 17 + int(s), jitter=0.10)  # shoulder lobes
    # The hump: a huge boulder over the upper back, buried under a moss blanket.
    rock(bm, (0.0, 0.30, 2.30), (0.86, 0.58, 0.50), 19, jitter=0.08)
    rock(bm, (0.0, 0.36, 2.46), (0.84, 0.58, 0.38), 20, mat=MOSS, jitter=0.12, box=0.0)
    hump_c, hump_r = (0.0, 0.34, 2.52), (0.84, 0.56, 0.30)
    moss_cap(bm, rng, hump_c, hump_r, 46, size=(0.15, 0.25), min_up=0.15, sink=0.35)
    moss_cap(bm, rng, (0.0, 0.42, 2.36), (0.82, 0.58, 0.42), 30, size=(0.09, 0.16), min_up=-0.5)  # drapes down the back
    moss_cap(bm, rng, (0.0, 0.10, 1.95), (0.62, 0.44, 0.40), 10, size=(0.05, 0.08), min_up=0.55)
    leaf_spray(bm, rng, hump_c, (0.94, 0.64, 0.42), 40, min_up=-0.1, length=(0.16, 0.26))
    leaf_spray(bm, rng, (0.0, -0.40, 2.22), (0.20, 0.08, 0.04), 6, min_up=0.3, length=(0.08, 0.13))
    for base, h, tilt in (((0.24, 0.46, 2.70), 0.30, (-18, 12, 0)), ((0.36, 0.38, 2.66), 0.20, (-6, 28, 0)),
                          ((-0.30, 0.52, 2.64), 0.22, (-24, -22, 0))):
        crystal(bm, base, h, h * 0.2, tilt)
    # Glowing cracks / sigil on the chest plate and rib boulder.
    root_rune(bm, (0.0, -0.38 - _surf(0.14, 0.45), 1.69), (1, 0, 0), (0, 0, 1), (0, -1, 0), 0.13)
    return _obj("Mesh_Chest", bm, mats)


def build_head(mats):
    bm = bmesh.new()
    rock(bm, (0.0, -0.37, 2.00), (0.15, 0.15, 0.15), 31, jitter=0.06, box=0.4)
    rock(bm, (0.0, -0.46, 1.94), (0.11, 0.07, 0.06), 32, jitter=0.08, box=0.5)   # jaw
    for _side, s in mirror_sides():
        glow_line(bm, [(s * 0.035, -0.505, 2.035), (s * 0.095, -0.495, 2.050)], (0, -1, 0), width=0.030, depth=0.05)
    return _obj("Mesh_Head", bm, mats)


def build_spine(mats):
    rng = random.Random(41)
    bm = bmesh.new()
    rock(bm, (0.0, 0.04, 1.42), (0.44, 0.34, 0.30), 42, mat=DARK, jitter=0.06, box=0.0)   # core
    rock(bm, (0.0, -0.19, 1.45), (0.34, 0.17, 0.19), 43, jitter=0.10, rot=(0, 7, 4))                      # abdomen
    rock(bm, (0.0, 0.24, 1.50), (0.42, 0.22, 0.26), 44, jitter=0.10, rot=(8, -6, 0))                       # lower back
    for _side, s in mirror_sides():
        rock(bm, (s * 0.34, 0.0, 1.44), (0.16, 0.24, 0.20), 45 + int(s), jitter=0.12, rot=(0, s * 14, 0))
    # Moss belt (ref idea: a band of moss around the waist).
    moss_cap(bm, rng, (0.0, 0.02, 1.30), (0.40, 0.32, 0.06), 22, size=(0.05, 0.09), min_up=-0.4)
    crack(bm, [(-0.05, -0.37, 1.53), (0.04, -0.37, 1.45), (-0.02, -0.37, 1.37)], (0, -1, 0))
    return _obj("Mesh_Spine", bm, mats)


def build_pelvis(mats):
    rng = random.Random(51)
    bm = bmesh.new()
    rock(bm, (0.0, 0.03, 1.15), (0.46, 0.32, 0.22), 52, jitter=0.10, rot=(0, 5, 0))
    rock(bm, (0.0, 0.02, 1.02), (0.30, 0.22, 0.14), 53, mat=DARK, jitter=0.05, box=0.0)
    leaf_spray(bm, rng, (0.0, -0.10, 1.20), (0.42, 0.26, 0.05), 10, min_up=-0.2, length=(0.10, 0.16))
    return _obj("Mesh_Pelvis", bm, mats)


def build_loincloth(mats):
    """Leaf skirt on the Cape chain (moss cloth + overlapping big leaves)."""
    bm = bmesh.new()
    cloth_panel(bm, rows=[
        (1.10, -0.31, 0.24, 0.010, 0.02),
        (0.94, -0.34, 0.21, 0.016, 0.02),
        (0.78, -0.35, 0.18, 0.020, 0.02),
        (0.62, -0.34, 0.15, 0.022, 0.02),
    ], cols=9, thick=0.02, mat_idx=MOSS, fold_waves=2.0,
        hem_tatters=[0.03, -0.05, 0.02, -0.08, 0.0, -0.07, 0.03, -0.04, 0.02])
    for i, x in enumerate((-0.16, -0.06, 0.05, 0.15, -0.11, 0.10)):
        z = 1.02 if i < 4 else 0.80
        leaf(bm, (x, -0.375, z), (x * 0.4, -0.08, -1.0), 0.30 if i < 4 else 0.24, 0.09)
    return build_mesh_obj("Mesh_Loincloth", bm, [mats[k] for k in SLOTS], smooth_angle=50.0)


def build_arm(mats, side, s):
    out = {}
    rng = random.Random(60 + int(s))
    sd = int(s)

    bm = bmesh.new()  # upper arm: shoulder boulder + bicep + joint core
    shoulder_c, shoulder_r = (s * 0.80, 0.06, 2.06), (0.34, 0.36, 0.30)
    rock(bm, shoulder_c, shoulder_r, 61 + sd, jitter=0.10)
    rock(bm, (s * 0.85, 0.06, 1.68), (0.22, 0.22, 0.30), 63 + sd, jitter=0.10, rot=(6, s * 12, 0))
    rock(bm, (s * 0.87, 0.05, 1.46), (0.18, 0.18, 0.16), 65 + sd, mat=DARK, jitter=0.05, box=0.0)
    moss_cap(bm, rng, shoulder_c, shoulder_r, 18, size=(0.06, 0.11), min_up=0.35)
    leaf_spray(bm, rng, shoulder_c, shoulder_r, 12, min_up=0.35)
    out[f"UpperArm_{side}"] = (_obj(f"Mesh_UpperArm_{side}", bm, mats), f"upperarm_{side.lower()}")

    bm = bmesh.new()  # forearm: the massive club of stone
    fc, fr = (s * 0.95, 0.0, 1.14), (0.31, 0.31, 0.38)
    rock(bm, fc, fr, 67 + sd, jitter=0.05, box=0.4)
    rock(bm, (s * 0.90, 0.14, 1.42), (0.17, 0.15, 0.13), 69 + sd, jitter=0.12)
    rock(bm, (s * 0.96, -0.02, 0.90), (0.21, 0.21, 0.08), 71 + sd, mat=DARK, jitter=0.04, box=0.0)  # wrist core
    moss_cap(bm, rng, (fc[0], fc[1], fc[2] + 0.04), fr, 12, size=(0.05, 0.09), min_up=0.55)
    root_rune(bm, (fc[0] + s * 0.02, fc[1] - _surf(fr[1], 0.4), fc[2] + 0.02), (1, 0, 0), (0, 0, 1), (0, -1, 0), 0.15)
    out[f"Forearm_{side}"] = (_obj(f"Mesh_Forearm_{side}", bm, mats), f"forearm_{side.lower()}")

    bm = bmesh.new()  # fist
    hc = (s * 0.99, -0.10, 0.68)
    rock(bm, hc, (0.24, 0.25, 0.22), 73 + sd, jitter=0.07, box=0.45)
    for i, dx in enumerate((-0.13, -0.045, 0.045, 0.13)):
        rock(bm, (hc[0] + dx, -0.30, 0.60 + 0.02 * (1 - abs(i - 1.5))), (0.055, 0.075, 0.075), 75 + i + 4 * sd,
             jitter=0.10, box=0.45)
    rock(bm, (hc[0] - s * 0.20, -0.22, 0.74), (0.07, 0.10, 0.09), 84 + sd, jitter=0.10)  # thumb
    out[f"Hand_{side}"] = (_obj(f"Mesh_Hand_{side}", bm, mats), f"hand_{side.lower()}")
    return out


def build_leg(mats, side, s):
    out = {}
    rng = random.Random(90 + int(s))
    sd = int(s)

    bm = bmesh.new()
    rock(bm, (s * 0.33, -0.01, 0.84), (0.24, 0.24, 0.28), 91 + sd, jitter=0.10, rot=(8, s * -10, s * 10))
    rock(bm, (s * 0.35, 0.0, 0.62), (0.18, 0.18, 0.14), 93 + sd, mat=DARK, jitter=0.05, box=0.0)
    out[f"Thigh_{side}"] = (_obj(f"Mesh_Thigh_{side}", bm, mats), f"thigh_{side.lower()}")

    bm = bmesh.new()
    sc, sr = (s * 0.37, 0.0, 0.38), (0.26, 0.28, 0.29)
    rock(bm, sc, sr, 95 + sd, jitter=0.05, box=0.45)
    rock(bm, (s * 0.36, -0.20, 0.61), (0.13, 0.08, 0.11), 97 + sd, jitter=0.12)    # knee cap
    moss_cap(bm, rng, sc, sr, 9, size=(0.05, 0.08), min_up=0.3)
    fy = -_surf(sr[1], 0.45)
    crack(bm, [(sc[0] - s * 0.05, fy, 0.50), (sc[0] + s * 0.03, fy, 0.38), (sc[0] - s * 0.04, fy, 0.24)],
          (0, -1, 0))
    for i in range(3):
        a = rng.uniform(0, math.tau)
        leaf(bm, (sc[0] + math.cos(a) * 0.24, math.sin(a) * 0.26, 0.48 + 0.06 * i),
             (math.cos(a), math.sin(a), 0.4), 0.14, 0.05)
    out[f"Shin_{side}"] = (_obj(f"Mesh_Shin_{side}", bm, mats), f"shin_{side.lower()}")

    bm = bmesh.new()
    rock(bm, (s * 0.38, -0.08, 0.08), (0.27, 0.34, 0.10), 99 + sd, jitter=0.08, box=0.45, floor=0.0)
    for i, dx in enumerate((-0.15, 0.0, 0.15)):
        rock(bm, (s * 0.38 + dx, -0.38, 0.06), (0.07, 0.08, 0.06), 101 + i + 3 * sd, jitter=0.12, floor=0.0)
    out[f"Foot_{side}"] = (_obj(f"Mesh_Foot_{side}", bm, mats), f"foot_{side.lower()}")
    return out


def build(kit, mats):
    parts = {
        "Chest": (build_chest(mats), "chest"),
        "Head": (build_head(mats), "head"),
        "Spine": (build_spine(mats), "spine"),
        "Pelvis": (build_pelvis(mats), "pelvis"),
        "Loincloth": (build_loincloth(mats), "cape"),
    }
    for side, s in mirror_sides():
        parts.update(build_arm(mats, side, s))
        parts.update(build_leg(mats, side, s))
    return {"parts": parts, "props": []}


# ---------------------------------------------------------------------------
# Animations: heavy, slow, lumbering. +X = toward the front on every bone.
# ---------------------------------------------------------------------------

def _stance(b=0.0):
    """Base stance: hunched, knees bent, arms hanging nearly to the ground."""
    return ({"Spine": (6 + 2 * b, 0, 0), "Chest": (4 + 2 * b, 0, 0), "Head": (-10 - 2 * b, 0, 0),
             "UpperArm_L": (4 - 3 * b, 0, 6 + 2 * b), "Forearm_L": (12 + 4 * b, 0, 0),
             "UpperArm_R": (4 - 3 * b, 0, -6 - 2 * b), "Forearm_R": (12 + 4 * b, 0, 0),
             "Thigh_L": (16, 0, 4), "Shin_L": (-26, 0, 0), "Foot_L": (10, 0, 0),
             "Thigh_R": (16, 0, -4), "Shin_R": (-26, 0, 0), "Foot_R": (10, 0, 0),
             "Cape_01": (-2 - b, 0, 0), "Cape_02": (1, 0, 0), "Cape_03": (2 * b, 0, 0)},
            {"Pelvis": (0, -0.03 - 0.02 * b, 0)})


def _merge(base, rots=None, locs=None):
    r, l = dict(base[0]), dict(base[1])
    r.update(rots or {})
    l.update(locs or {})
    return r, l


def animate(P):
    P.keyframes("Idle", [(1, *_stance(0.0)), (40, *_stance(1.0)), (80, *_stance(0.0))])

    def walk(sw):
        # Pelvis yaw + roll = the side-to-side weight shift of a heavy body.
        return ({"Pelvis": (0, 5 * sw, 4 * sw), "Spine": (10, 6 * sw, 0), "Chest": (6, -8 * sw, 0), "Head": (-14, 6 * sw, 0),
                 "Thigh_L": (14 + 30 * sw, 0, 4), "Shin_L": (-22 - 40 * max(0.0, -sw), 0, 0), "Foot_L": (10, 0, 0),
                 "Thigh_R": (14 - 30 * sw, 0, -4), "Shin_R": (-22 - 40 * max(0.0, sw), 0, 0), "Foot_R": (10, 0, 0),
                 "UpperArm_L": (-22 * sw, 0, 8), "Forearm_L": (22, 0, 0),
                 "UpperArm_R": (22 * sw, 0, -8), "Forearm_R": (22, 0, 0),
                 "Cape_01": (-8 - 6 * sw, 0, 0), "Cape_02": (-4 + 6 * sw, 0, 0), "Cape_03": (-4 - 6 * sw, 0, 0)},
                {"Pelvis": (0, -0.08 + 0.06 * abs(sw), 0)})
    P.keyframes("Run", [(f, *walk(sw)) for f, sw in ((1, 1.0), (9, 0.0), (17, -1.0), (25, 0.0), (33, 1.0))])

    # Attack_Slash: right-hand overhead hammer fist.
    P.keyframes("Attack_Slash", [
        (1, *_stance()),
        (11, *_merge(_stance(), {"Spine": (-8, 18, 0), "Chest": (-6, 14, 0), "Head": (-4, -18, 0),
                                 "UpperArm_R": (150, 0, -12), "Forearm_R": (70, 0, 0),
                                 "UpperArm_L": (12, 0, 14), "Thigh_R": (24, 0, -4), "Shin_R": (-34, 0, 0)},
                     {"Pelvis": (0, -0.02, -0.04)})),
        (17, *_merge(_stance(), {"Spine": (30, -10, 0), "Chest": (18, -8, 0), "Head": (-24, 6, 0),
                                 "UpperArm_R": (38, 0, -8), "Forearm_R": (8, 0, 0),
                                 "UpperArm_L": (-12, 0, 16), "Forearm_L": (24, 0, 0),
                                 "Thigh_L": (36, 0, 4), "Shin_L": (-46, 0, 0), "Thigh_R": (6, 0, -4), "Shin_R": (-24, 0, 0)},
                     {"Pelvis": (0, -0.14, 0.10)})),
        (22, *_merge(_stance(), {"Spine": (26, -8, 0), "Chest": (16, -6, 0), "Head": (-22, 4, 0),
                                 "UpperArm_R": (40, 0, -8), "Forearm_R": (10, 0, 0),
                                 "Thigh_L": (34, 0, 4), "Shin_L": (-44, 0, 0)},
                     {"Pelvis": (0, -0.12, 0.08)})),
        (34, *_stance()),
    ])

    P.keyframes("Hit", [
        (1, *_stance()),
        (6, *_merge(_stance(), {"Spine": (-8, 6, 0), "Chest": (-8, 4, 0), "Head": (-20, -8, 0),
                                "UpperArm_L": (14, 0, 18), "UpperArm_R": (14, 0, -18)},
                    {"Pelvis": (0, -0.04, -0.07)})),
        (18, *_stance()),
    ])

    # Death: stagger back, drop to the knees, topple forward and crumble.
    P.keyframes("Death", [
        (1, *_stance()),
        (10, *_merge(_stance(), {"Spine": (-12, 0, 0), "Chest": (-10, 0, 0), "Head": (-24, 0, 0),
                                 "UpperArm_L": (20, 0, 28), "UpperArm_R": (20, 0, -28)},
                     {"Pelvis": (0, -0.04, -0.10)})),
        (24, *_merge(_stance(), {"Spine": (22, 0, 0), "Chest": (16, 0, 0), "Head": (-6, 0, 0),
                                 "Thigh_L": (72, 0, 8), "Shin_L": (-102, 0, 0), "Foot_L": (30, 0, 0),
                                 "Thigh_R": (66, 0, -8), "Shin_R": (-96, 0, 0), "Foot_R": (30, 0, 0),
                                 "UpperArm_L": (26, 0, 10), "UpperArm_R": (26, 0, -10)},
                     {"Pelvis": (0, -0.46, 0.14)})),
        (42, *_merge(_stance(), {"Spine": (52, 0, 6), "Chest": (34, 0, 0), "Head": (-12, 14, 0),
                                 "Thigh_L": (84, 0, 10), "Shin_L": (-118, 0, 0), "Foot_L": (40, 0, 0),
                                 "Thigh_R": (80, 0, -10), "Shin_R": (-114, 0, 0), "Foot_R": (40, 0, 0),
                                 "UpperArm_L": (96, 0, 24), "Forearm_L": (18, 0, 0),
                                 "UpperArm_R": (90, 0, -30), "Forearm_R": (24, 0, 0)},
                     {"Pelvis": (0, -0.70, 0.42)})),
    ])

    # Signature moves, played by the client when the boss telegraphs a skill. The client times
    # each clip so its midpoint lands on the server's detonation, so keep the impact centred.
    P.keyframes("Ground_Slam", [
        (1, *_stance()),
        (16, *_merge(_stance(), {"Spine": (-14, 0, 0), "Chest": (-10, 0, 0), "Head": (-6, 0, 0),
                                 "UpperArm_L": (165, 0, -6), "Forearm_L": (55, 0, 0),
                                 "UpperArm_R": (165, 0, 6), "Forearm_R": (55, 0, 0),
                                 "Thigh_L": (8, 0, 4), "Shin_L": (-12, 0, 0), "Thigh_R": (8, 0, -4), "Shin_R": (-12, 0, 0)},
                     {"Pelvis": (0, 0.02, -0.06)})),
        (23, *_merge(_stance(), {"Spine": (42, 0, 0), "Chest": (24, 0, 0), "Head": (-30, 0, 0),
                                 "UpperArm_L": (72, 0, 6), "Forearm_L": (10, 0, 0),
                                 "UpperArm_R": (72, 0, -6), "Forearm_R": (10, 0, 0),
                                 "Thigh_L": (42, 0, 6), "Shin_L": (-62, 0, 0), "Thigh_R": (42, 0, -6), "Shin_R": (-62, 0, 0)},
                     {"Pelvis": (0, -0.28, 0.12)})),
        (32, *_merge(_stance(), {"Spine": (38, 0, 0), "Chest": (22, 0, 0), "Head": (-28, 0, 0),
                                 "UpperArm_L": (70, 0, 6), "UpperArm_R": (70, 0, -6),
                                 "Thigh_L": (40, 0, 6), "Shin_L": (-58, 0, 0), "Thigh_R": (40, 0, -6), "Shin_R": (-58, 0, 0)},
                     {"Pelvis": (0, -0.26, 0.11)})),
        (46, *_stance()),
    ])
    # Boulder_Toss: crouch, rip a boulder out of the ground, heave it overhead, hurl it forward.
    # Release at frame 28 (the midpoint).
    P.keyframes("Boulder_Toss", [
        (1, *_stance()),
        (12, *_merge(_stance(), {"Spine": (40, 0, 0), "Chest": (20, 0, 0), "Head": (-22, 0, 0),
                                 "UpperArm_L": (82, 0, 4), "Forearm_L": (24, 0, 0),
                                 "UpperArm_R": (82, 0, -4), "Forearm_R": (24, 0, 0),
                                 "Thigh_L": (44, 0, 6), "Shin_L": (-66, 0, 0), "Thigh_R": (44, 0, -6), "Shin_R": (-66, 0, 0)},
                     {"Pelvis": (0, -0.30, 0.12)})),
        (22, *_merge(_stance(), {"Spine": (-18, 0, 0), "Chest": (-14, 0, 0), "Head": (-8, 0, 0),
                                 "UpperArm_L": (172, 0, -4), "Forearm_L": (42, 0, 0),
                                 "UpperArm_R": (172, 0, 4), "Forearm_R": (42, 0, 0),
                                 "Thigh_R": (-10, 0, -4), "Shin_R": (-10, 0, 0)},
                     {"Pelvis": (0, 0.03, -0.08)})),
        (28, *_merge(_stance(), {"Spine": (30, 0, 0), "Chest": (18, 0, 0), "Head": (-20, 0, 0),
                                 "UpperArm_L": (96, 0, 6), "Forearm_L": (6, 0, 0),
                                 "UpperArm_R": (96, 0, -6), "Forearm_R": (6, 0, 0),
                                 "Thigh_L": (34, 0, 6), "Shin_L": (-44, 0, 0), "Thigh_R": (-6, 0, -4), "Shin_R": (-14, 0, 0)},
                     {"Pelvis": (0, -0.12, 0.14)})),
        (40, *_merge(_stance(), {"Spine": (22, 0, 0), "Chest": (12, 0, 0), "Head": (-16, 0, 0),
                                 "UpperArm_L": (58, 0, 10), "Forearm_L": (14, 0, 0),
                                 "UpperArm_R": (58, 0, -10), "Forearm_R": (14, 0, 0),
                                 "Thigh_L": (28, 0, 6), "Shin_L": (-38, 0, 0)},
                     {"Pelvis": (0, -0.10, 0.10)})),
        (56, *_stance()),
    ])
    P.keyframes("Roar", [
        (1, *_stance()),
        (14, *_merge(_stance(), {"Spine": (-10, 0, 0), "Chest": (-18, 0, 0), "Head": (-30, 0, 0),
                                 "UpperArm_L": (24, 0, 52), "Forearm_L": (44, 0, 0),
                                 "UpperArm_R": (24, 0, -52), "Forearm_R": (44, 0, 0)},
                     {"Pelvis": (0, 0.0, -0.05)})),
        (22, *_merge(_stance(), {"Spine": (-12, 2, 0), "Chest": (-20, 0, 0), "Head": (-32, 0, 0),
                                 "UpperArm_L": (26, 0, 56), "Forearm_L": (48, 0, 0),
                                 "UpperArm_R": (26, 0, -56), "Forearm_R": (48, 0, 0)},
                     {"Pelvis": (0, 0.0, -0.05)})),
        (30, *_merge(_stance(), {"Spine": (-10, -2, 0), "Chest": (-18, 0, 0), "Head": (-30, 0, 0),
                                 "UpperArm_L": (24, 0, 52), "Forearm_L": (44, 0, 0),
                                 "UpperArm_R": (24, 0, -52), "Forearm_R": (44, 0, 0)},
                     {"Pelvis": (0, 0.0, -0.05)})),
        (48, *_stance()),
    ])
