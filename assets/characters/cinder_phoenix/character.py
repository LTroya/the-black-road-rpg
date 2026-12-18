"""
The Cinder Phoenix — boss of the Cinderwood (levels 10-24).

Original design: the firebird whose death-fire burnt the wood, standing upright on two taloned
legs. Great wings raised in a V from its shoulders (crimson feathers burning orange to gold at
the tips), a long neck with a ruff of flame, a hooked gold beak under a sweeping crest of fire,
a white-hot heart glowing through cracks in a charred breastplate of feathers, slender arms
with gold talons, and a long burning tail trailing on the ground. ~3.2 m, wings ~3.6 m across.

  blender -b --factory-startup --python assets/characters/_kit/build.py -- cinder_phoenix --quick
  blender -b --factory-startup --python assets/characters/_kit/build.py -- cinder_phoenix
"""

import math
import random
from functools import partial

import bmesh
from mathutils import Vector

from brkit import (add_column, add_glow_line, add_leaf, add_loft, add_orb, add_polyline_trim, add_rock, add_spike,
                   build_mesh_obj, ellipse_ring, make_material, mirror_sides)

NAME = "cinder_phoenix"
LOG_TAG = "CinderPhoenix"
# Designed at ~2.65 m; every number below is pre-scale.
SCALE = 1.2

SLOTS = ("char", "plume", "plume_dark", "ember", "flame", "gold", "core", "eye")
M_CHAR, M_PLUME, M_PLUME_DARK, M_EMBER, M_FLAME, M_GOLD, M_CORE, M_EYE = range(len(SLOTS))


def _rig():
    r = {
        "Root": ((0.0, 0.0, 0.0), (0.0, -0.25, 0.0), None, False, False),
        "Pelvis": ((0.0, 0.0, 1.25), (0.0, 0.0, 1.40), "Root", False, True),
        "Spine": ((0.0, 0.0, 1.40), (0.0, 0.0, 1.68), "Pelvis", True, True),
        "Chest": ((0.0, 0.0, 1.68), (0.0, 0.0, 2.02), "Spine", True, True),
        "Neck": ((0.0, -0.02, 2.02), (0.0, -0.08, 2.24), "Chest", True, True),
        "Head": ((0.0, -0.08, 2.24), (0.0, -0.08, 2.52), "Neck", True, True),
        "Socket_Head": ((0.0, -0.08, 2.36), (0.0, -0.25, 2.36), "Head", False, False),
        "Socket_Back": ((0.0, 0.22, 1.86), (0.0, 0.36, 1.86), "Chest", False, False),
        # The burning tail trails from the lower back to the ground on the Cape chain.
        "Cape_01": ((0.0, 0.20, 1.36), (0.0, 0.42, 1.00), "Chest", False, True),
        "Cape_02": ((0.0, 0.42, 1.00), (0.0, 0.68, 0.60), "Cape_01", True, True),
        "Cape_03": ((0.0, 0.68, 0.60), (0.0, 0.98, 0.20), "Cape_02", True, True),
    }
    for side, s in mirror_sides():
        r[f"Clavicle_{side}"] = ((s * 0.06, 0.0, 1.95), (s * 0.28, 0.0, 1.95), "Chest", False, False)
        r[f"UpperArm_{side}"] = ((s * 0.28, 0.0, 1.95), (s * 0.40, 0.02, 1.56), f"Clavicle_{side}", True, True)
        r[f"Forearm_{side}"] = ((s * 0.40, 0.02, 1.56), (s * 0.46, -0.06, 1.20), f"UpperArm_{side}", True, True)
        r[f"Hand_{side}"] = ((s * 0.46, -0.06, 1.20), (s * 0.48, -0.10, 1.00), f"Forearm_{side}", True, True)
        r[f"Socket_Hand_{side}"] = ((s * 0.47, -0.10, 1.08), (s * 0.47, -0.28, 1.08), f"Hand_{side}", False, False)
        r[f"Thigh_{side}"] = ((s * 0.15, 0.0, 1.26), (s * 0.19, -0.12, 0.78), "Pelvis", False, True)
        r[f"Shin_{side}"] = ((s * 0.19, -0.12, 0.78), (s * 0.21, 0.08, 0.16), f"Thigh_{side}", True, True)
        r[f"Foot_{side}"] = ((s * 0.21, 0.08, 0.16), (s * 0.21, -0.24, 0.03), f"Shin_{side}", True, False)
    return r


RIG = _rig()
SKIN = {"cape": (1.30, 0.95, 0.55)}
STUDIO = {
    "world_strength": 0.5,
    "views": [
        ("front", (0.0, -8.6, 2.0), (0.0, 0.0, 1.75), 52.0, None),
        ("hero_34", (-5.2, -6.8, 2.7), (0.0, 0.0, 1.75), 50.0, None),
        ("back", (1.0, 8.5, 2.2), (0.0, 0.0, 1.75), 52.0, None),
        ("iso_52", (0.0, -8.0, 10.2), (0.0, 0.0, 1.5), None, 44.0),
    ],
}


def materials(kit):
    return {
        "char": make_material("Mat_PhoenixChar", (0.03, 0.022, 0.02), roughness=0.85),
        "plume": make_material("Mat_PhoenixPlume", (0.30, 0.022, 0.008), roughness=0.7, sheen=0.3),
        "plume_dark": make_material("Mat_PhoenixPlumeDark", (0.085, 0.008, 0.005), roughness=0.75, sheen=0.3),
        "ember": make_material("Mat_PhoenixEmber", (1.0, 0.30, 0.02), roughness=0.5,
                               emission=(1.0, 0.18, 0.0), emission_strength=0.8),
        "flame": make_material("Mat_PhoenixFlame", (1.0, 0.45, 0.02), roughness=0.5,
                               emission=(1.0, 0.42, 0.01), emission_strength=1.0),
        "gold": make_material("Mat_PhoenixGold", (0.85, 0.55, 0.14), metallic=0.9, roughness=0.32),
        "core": make_material("Mat_PhoenixCore", (1.0, 0.85, 0.5), roughness=0.3,
                              emission=(1.0, 0.80, 0.40), emission_strength=3.0),
        "eye": make_material("Mat_PhoenixEye", (1.0, 0.9, 0.5), roughness=0.3,
                             emission=(1.0, 0.85, 0.35), emission_strength=2.5),
    }


column = partial(add_column, mat=M_CHAR)
crack = partial(add_glow_line, mat=M_EMBER, width=0.018, depth=0.04)


def _obj(name, bm, mats, smooth=40.0):
    return build_mesh_obj(name, bm, [mats[k] for k in SLOTS], smooth_angle=smooth)


def feather(bm, base, direction, length, width, face_normal=None, base_mat=M_PLUME, tip=True):
    """Crimson feather burning to orange and a gold flame at the tip."""
    d = Vector(direction).normalized()
    b = Vector(base)
    add_leaf(bm, b, d, length, width, mat=base_mat, droop=0.03, face_normal=face_normal)
    if tip:
        add_leaf(bm, b + d * length * 0.5, d, length * 0.5, width * 0.85, mat=M_EMBER, droop=0.02,
                 face_normal=face_normal)
        add_leaf(bm, b + d * length * 0.78, d, length * 0.3, width * 0.6, mat=M_FLAME, droop=0.0,
                 face_normal=face_normal)


def _limb(bm, a, b, r0, r1, mat, segs=8):
    a, b = Vector(a), Vector(b)
    axis = (b - a).normalized()
    u = axis.cross(Vector((0.0, 1.0, 0.0))).normalized()
    v = axis.cross(u)
    add_loft(bm, [[tuple(c + (u * math.cos(t) + v * math.sin(t)) * r) for t in (math.tau * i / segs for i in range(segs))]
                  for c, r in ((a, r0), (b, r1))], mat_idx=mat)


# ---------------------------------------------------------------------------
# Body
# ---------------------------------------------------------------------------

def build_chest(mats):
    """Breast of layered feathers, a charred keel split open over the white-hot heart. Role: chest."""
    rng = random.Random(3)
    bm = bmesh.new()
    column(bm, 0.0, 0.0, [(1.66, 0.20, 0.16, 0, 0), (1.80, 0.26, 0.20, 0, -0.02), (1.94, 0.27, 0.19, 0, 0),
                          (2.04, 0.17, 0.14, 0, 0.0)], mat=M_PLUME_DARK, segs=14)
    # Feather rows: red on the shoulders, burning hotter toward the belly.
    for row, (z, rx, ry) in enumerate(((2.02, 0.22, 0.17), (1.94, 0.27, 0.20), (1.85, 0.27, 0.21), (1.76, 0.24, 0.19))):
        for i in range(14):
            a = math.tau * (i + 0.5 * (row % 2)) / 14
            out = Vector((math.cos(a), math.sin(a), 0.0))
            feather(bm, Vector((math.cos(a) * rx, math.sin(a) * ry, z)) + out * 0.015, out * 0.3 + Vector((0, 0, -1)),
                    rng.uniform(0.13, 0.17), 0.075, face_normal=out, base_mat=M_PLUME if (i + row) % 3 else M_PLUME_DARK,
                    tip=row >= 2 and i % 2 == 0)
    # Charred keel plates and the heart burning through them.
    add_rock(bm, (0.0, -0.20, 1.86), (0.16, 0.06, 0.17), 5, mat=M_CHAR, jitter=0.08, box=0.45)
    add_orb(bm, (0.0, -0.245, 1.86), 0.075, mat=M_CORE)
    for ang in (20, 70, 115, 160, 205, 250, 295, 340):
        a = math.radians(ang)
        pts = [Vector((math.cos(a) * r, -0.255 + 0.04 * r, 1.86 + math.sin(a) * r * 1.1)) for r in (0.07, 0.12, 0.16)]
        crack(bm, pts, (0, -1, 0))
    return _obj("Mesh_Chest", bm, mats)


def build_wing(mats, side, s):
    """A great wing raised in a V from the shoulder blade, primaries fanning out and down. Role: chest."""
    rng = random.Random(41 + int(s))
    bm = bmesh.new()
    spar = [Vector(p) for p in ((s * 0.16, 0.20, 1.96), (s * 0.55, 0.30, 2.32), (s * 1.05, 0.38, 2.58),
                                (s * 1.55, 0.44, 2.52), (s * 1.80, 0.48, 2.30))]
    add_polyline_trim(bm, [tuple(p) for p in spar], 0.09, 0.07, M_PLUME_DARK)
    add_orb(bm, spar[2], 0.07, mat=M_PLUME_DARK)
    n = 15
    for i in range(n):
        t = i / (n - 1)
        k = t * (len(spar) - 1)
        j = min(int(k), len(spar) - 2)
        p = spar[j].lerp(spar[j + 1], k - j)
        d = Vector((s * (0.15 + 0.9 * t), 0.12, -1.0 + 0.25 * t))
        length = 0.55 + 0.75 * math.sin(math.pi * min(1.0, t * 1.15))
        feather(bm, p + Vector((0, 0.02, 0)), d, length * rng.uniform(0.92, 1.05), 0.13,
                face_normal=(s * 0.15, -1.0, 0.2), base_mat=M_PLUME if i % 2 else M_PLUME_DARK)
    # Coverts: a shorter row over the base of the primaries.
    for i in range(10):
        t = (i + 0.5) / 10
        k = t * (len(spar) - 1)
        j = min(int(k), len(spar) - 2)
        p = spar[j].lerp(spar[j + 1], k - j)
        feather(bm, p + Vector((0, -0.03, 0.0)), (s * (0.2 + 0.6 * t), 0.05, -1.0), rng.uniform(0.28, 0.36), 0.12,
                face_normal=(s * 0.15, -1.0, 0.2), base_mat=M_PLUME_DARK, tip=False)
    return _obj(f"Mesh_Wing_{side}", bm, mats, smooth=50.0)


def build_waist(mats):
    bm = bmesh.new()
    column(bm, 0.0, 0.0, [(1.40, 0.17, 0.14, 0, 0), (1.55, 0.15, 0.12, 0, 0), (1.70, 0.20, 0.16, 0, -0.01)],
           mat=M_PLUME_DARK, segs=12)
    return _obj("Mesh_Waist", bm, mats)


def build_pelvis(mats):
    """Hips and a skirt of burning feathers. Role: pelvis."""
    rng = random.Random(7)
    bm = bmesh.new()
    column(bm, 0.0, 0.0, [(1.18, 0.20, 0.16, 0, 0), (1.30, 0.21, 0.17, 0, 0), (1.42, 0.17, 0.14, 0, 0)],
           mat=M_PLUME_DARK, segs=12)
    for i in range(16):
        a = math.tau * i / 16 + rng.uniform(-0.05, 0.05)
        out = Vector((math.cos(a), math.sin(a), 0.0))
        feather(bm, Vector((math.cos(a) * 0.21, math.sin(a) * 0.17, 1.32)) + out * 0.01, out * 0.35 + Vector((0, 0, -1)),
                rng.uniform(0.30, 0.40), 0.09, face_normal=out, base_mat=M_PLUME if i % 2 else M_PLUME_DARK)
    return _obj("Mesh_Pelvis", bm, mats)


def build_tail(mats):
    """Long burning tail feathers trailing to the ground (Cape chain)."""
    rng = random.Random(11)
    bm = bmesh.new()
    for i in range(9):
        x = (i - 4) * 0.07
        d = Vector((x * 0.9, 0.62, -1.0))
        feather(bm, (x, 0.18, 1.36), d, rng.uniform(1.25, 1.55) * (1.0 - 0.06 * abs(i - 4)), 0.16,
                face_normal=(0, 0.6, 0.4), base_mat=M_PLUME if i % 2 else M_PLUME_DARK)
    return _obj("Mesh_Tail", bm, mats, smooth=55.0)


def build_neck(mats):
    """Long neck with a ruff of flame feathers. Role: neck."""
    rng = random.Random(13)
    bm = bmesh.new()
    _limb(bm, (0.0, -0.01, 1.98), (0.0, -0.09, 2.30), 0.10, 0.075, M_PLUME_DARK, segs=10)
    for ring, (z, r) in enumerate(((2.06, 0.12), (2.16, 0.10))):
        for i in range(12):
            a = math.tau * (i + 0.5 * ring) / 12
            out = Vector((math.cos(a), math.sin(a), 0.0))
            feather(bm, Vector((math.cos(a) * r, -0.04 + math.sin(a) * r, z)), out * 0.7 + Vector((0, 0, -0.7)),
                    rng.uniform(0.16, 0.22), 0.06, face_normal=out, base_mat=M_PLUME)
    return _obj("Mesh_Neck", bm, mats)


def build_head(mats):
    rng = random.Random(17)
    bm = bmesh.new()
    add_rock(bm, (0.0, -0.10, 2.36), (0.10, 0.14, 0.11), 3, mat=M_PLUME, jitter=0.02, box=0.0, subdiv=2)
    # Hooked gold beak.
    add_spike(bm, (0.0, -0.21, 2.37), 0.24, 0.05, (100, 0, 0), mat=M_GOLD, segments=6)
    add_spike(bm, (0.0, -0.445, 2.33), 0.07, 0.024, (165, 0, 0), mat=M_GOLD, segments=6)
    add_spike(bm, (0.0, -0.21, 2.32), 0.13, 0.03, (96, 0, 0), mat=M_GOLD, segments=6)
    for _side, s in mirror_sides():
        add_rock(bm, (s * 0.07, -0.19, 2.40), (0.035, 0.014, 0.018), 5, mat=M_CHAR, jitter=0.0, box=0.0, subdiv=2,
                 rot=(0, s * -20, s * 35))
        add_rock(bm, (s * 0.072, -0.197, 2.398), (0.027, 0.011, 0.012), 6, mat=M_EYE, jitter=0.0, box=0.0, subdiv=2,
                 rot=(0, s * -20, s * 35))
    # Crest of fire sweeping up and back.
    for i in range(11):
        t = (i - 5) / 5.0
        feather(bm, (t * 0.07, -0.06 + 0.05 * abs(t), 2.45 - 0.03 * abs(t)), (t * 0.35, 0.75, 0.9 - 0.3 * abs(t)),
                rng.uniform(0.38, 0.52) * (1.15 - 0.4 * abs(t)), 0.07, base_mat=M_EMBER)
    return _obj("Mesh_Head", bm, mats)


def build_arm(mats, side, s):
    out, sl = {}, side.lower()
    rng = random.Random(51 + int(s))
    bm = bmesh.new()
    _limb(bm, (s * 0.28, 0.0, 1.95), (s * 0.40, 0.02, 1.56), 0.075, 0.062, M_PLUME_DARK)
    for i in range(5):  # shingled coverts down the outside of the arm
        p = Vector((s * 0.28, 0.0, 1.95)).lerp(Vector((s * 0.40, 0.02, 1.56)), (i + 0.3) / 5) + Vector((s * 0.06, 0, 0.03))
        feather(bm, p, (s * 0.2, 0.05, -1.0), rng.uniform(0.15, 0.2), 0.08, face_normal=(s, -0.5, 0),
                base_mat=M_PLUME if i % 2 else M_PLUME_DARK, tip=False)
    out[f"UpperArm_{side}"] = (_obj(f"Mesh_UpperArm_{side}", bm, mats), f"upperarm_{sl}")

    bm = bmesh.new()
    _limb(bm, (s * 0.40, 0.02, 1.56), (s * 0.46, -0.06, 1.20), 0.062, 0.05, M_PLUME_DARK)
    for i in range(4):
        p = Vector((s * 0.40, 0.02, 1.56)).lerp(Vector((s * 0.46, -0.06, 1.20)), (i + 0.4) / 4) + Vector((s * 0.05, 0.02, 0))
        feather(bm, p, (s * 0.4, 0.3, -1.0), rng.uniform(0.22, 0.3), 0.08, face_normal=(s, -0.5, 0))
    out[f"Forearm_{side}"] = (_obj(f"Mesh_Forearm_{side}", bm, mats), f"forearm_{sl}")

    bm = bmesh.new()
    hc = Vector((s * 0.47, -0.08, 1.12))
    add_rock(bm, hc, (0.06, 0.065, 0.08), 61 + int(s), mat=M_CHAR, jitter=0.06, box=0.3)
    for dx in (-0.035, 0.0, 0.035):
        add_spike(bm, hc + Vector((dx, -0.03, -0.06)), 0.20, 0.02, (160, 0, dx * 150), mat=M_GOLD, segments=5)
    add_spike(bm, hc + Vector((-s * 0.05, -0.04, 0.0)), 0.11, 0.018, (130, -s * 30, 0), mat=M_GOLD, segments=5)
    out[f"Hand_{side}"] = (_obj(f"Mesh_Hand_{side}", bm, mats), f"hand_{sl}")
    return out


def build_leg(mats, side, s):
    out, sl = {}, side.lower()
    rng = random.Random(71 + int(s))
    bm = bmesh.new()
    _limb(bm, (s * 0.15, 0.0, 1.27), (s * 0.19, -0.12, 0.78), 0.12, 0.085, M_PLUME_DARK, segs=10)
    for i in range(10):  # feathered "trousers"
        a = math.tau * i / 10
        o = Vector((math.cos(a), math.sin(a), 0.0))
        feather(bm, Vector((s * 0.18 + math.cos(a) * 0.1, -0.08 + math.sin(a) * 0.1, 0.98)) + o * 0.01,
                o * 0.3 + Vector((0, 0, -1)), rng.uniform(0.22, 0.28), 0.08, face_normal=o,
                base_mat=M_PLUME if i % 2 else M_PLUME_DARK, tip=i % 3 == 0)
    out[f"Thigh_{side}"] = (_obj(f"Mesh_Thigh_{side}", bm, mats), f"thigh_{sl}")

    bm = bmesh.new()
    _limb(bm, (s * 0.19, -0.12, 0.80), (s * 0.21, 0.08, 0.15), 0.05, 0.04, M_CHAR)
    for k in range(5):  # gold scale bands
        p = Vector((s * 0.19, -0.12, 0.80)).lerp(Vector((s * 0.21, 0.08, 0.15)), 0.2 + 0.15 * k)
        add_loft(bm, [ellipse_ring(p.x, p.y, p.z + dz, 0.055, 0.055, segs=8) for dz in (0.0, -0.03)], mat_idx=M_GOLD)
    out[f"Shin_{side}"] = (_obj(f"Mesh_Shin_{side}", bm, mats), f"shin_{sl}")

    bm = bmesh.new()
    c = Vector((s * 0.21, 0.06, 0.07))
    add_orb(bm, c, 0.05, mat=M_CHAR)
    for ang in (-30, 0, 30):
        d = Vector((math.sin(math.radians(ang)), -math.cos(math.radians(ang)), 0.0))
        _limb(bm, c, c + d * 0.2 + Vector((0, 0, -0.03)), 0.028, 0.022, M_CHAR, segs=6)
        add_spike(bm, c + d * 0.2 + Vector((0, 0, -0.03)), 0.10, 0.02,
                  (90 + 12, 0, math.degrees(math.atan2(-d.x, d.y)) + 180), mat=M_GOLD, segments=5)
    add_spike(bm, c + Vector((0, 0.05, -0.03)), 0.09, 0.02, (-80, 0, 0), mat=M_GOLD, segments=5)
    out[f"Foot_{side}"] = (_obj(f"Mesh_Foot_{side}", bm, mats), f"foot_{sl}")
    return out


def build(kit, mats):
    parts = {
        "Chest": (build_chest(mats), "chest"),
        "Waist": (build_waist(mats), "spine"),
        "Pelvis": (build_pelvis(mats), "pelvis"),
        "Neck": (build_neck(mats), "neck"),
        "Head": (build_head(mats), "head"),
        "Tail": (build_tail(mats), "cape"),
    }
    for side, s in mirror_sides():
        parts[f"Wing_{side}"] = (build_wing(mats, side, s), "chest")
        parts.update(build_arm(mats, side, s))
        parts.update(build_leg(mats, side, s))
    return {"parts": parts, "props": []}


# ---------------------------------------------------------------------------
# Animations: proud, upright, sweeping. +X = toward the front on every bone. The client times
# each skill clip so its midpoint lands on the server's detonation.
# ---------------------------------------------------------------------------

def _stance(b=0.0):
    return ({"Spine": (2 + b, 0, 0), "Chest": (-2 - b, 0, 0), "Neck": (8 + b, 0, 0), "Head": (-10 - b, 0, 0),
             "UpperArm_L": (8, 0, 10 + 2 * b), "Forearm_L": (24 + 4 * b, 0, 0),
             "UpperArm_R": (8, 0, -10 - 2 * b), "Forearm_R": (24 + 4 * b, 0, 0),
             "Thigh_L": (4, 0, 3), "Shin_L": (-4, 0, 0), "Thigh_R": (4, 0, -3), "Shin_R": (-4, 0, 0),
             "Cape_01": (-2 - 2 * b, 0, 0), "Cape_02": (1 + b, 0, 0), "Cape_03": (1 + 2 * b, 0, 0)},
            {"Pelvis": (0, -0.02 - 0.015 * b, 0)})


def _m(base, rots=None, locs=None):
    r, l = dict(base[0]), dict(base[1])
    r.update(rots or {})
    l.update(locs or {})
    return r, l


def animate(P):
    P.keyframes("Idle", [(1, *_stance(0.0)), (36, *_stance(1.0)), (72, *_stance(0.0))])

    def stride(sw):
        return _m(_stance(), {"Spine": (10, 6 * sw, 0), "Chest": (4, -6 * sw, 0), "Neck": (14, 0, 0),
                              "Thigh_L": (4 + 32 * sw, 0, 3), "Shin_L": (-4 - 40 * max(0.0, -sw), 0, 0),
                              "Thigh_R": (4 - 32 * sw, 0, -3), "Shin_R": (-4 - 40 * max(0.0, sw), 0, 0),
                              "UpperArm_L": (8 - 20 * sw, 0, 14), "UpperArm_R": (8 + 20 * sw, 0, -14),
                              "Cape_01": (-10 - 4 * sw, 0, 0), "Cape_02": (-4 + 5 * sw, 0, 0), "Cape_03": (-4 - 5 * sw, 0, 0)},
                  {"Pelvis": (0, -0.06 + 0.05 * abs(sw), 0)})
    P.keyframes("Run", [(f, *stride(sw)) for f, sw in ((1, 1.0), (9, 0.0), (17, -1.0), (25, 0.0), (33, 1.0))])

    # Attack_Slash: a backhand rake of the right talons (impact at frame 8).
    P.keyframes("Attack_Slash", [
        (1, *_m(_stance(), {"Spine": (-4, 16, 0), "UpperArm_R": (100, 0, -60), "Forearm_R": (50, 0, 0)})),
        (8, *_m(_stance(), {"Spine": (16, -16, 0), "Chest": (6, -10, 0), "UpperArm_R": (70, 0, 20), "Forearm_R": (10, 0, 0)},
                {"Pelvis": (0, -0.06, 0.05)})),
        (14, *_m(_stance(), {"Spine": (12, -14, 0), "UpperArm_R": (60, 0, 24), "Forearm_R": (16, 0, 0)},
                 {"Pelvis": (0, -0.05, 0.04)})),
        (26, *_stance()),
    ])
    P.keyframes("Hit", [
        (1, *_stance()),
        (6, *_m(_stance(), {"Spine": (-10, 6, 0), "Chest": (-8, 0, 0), "Neck": (-10, 0, 0), "Head": (-16, -10, 0)},
                {"Pelvis": (0, -0.02, -0.06)})),
        (18, *_stance()),
    ])
    # Death: it folds in on its own fire and collapses into a heap of ash.
    P.keyframes("Death", [
        (1, *_stance()),
        (14, *_m(_stance(), {"Spine": (-16, 0, 0), "Chest": (-14, 0, 0), "Neck": (-20, 0, 0), "Head": (-30, 0, 0),
                             "UpperArm_L": (60, 0, 40), "UpperArm_R": (60, 0, -40)})),
        (42, *_m(_stance(), {"Spine": (50, 0, 6), "Chest": (30, 0, 0), "Neck": (40, 0, 0), "Head": (10, 0, 0),
                             "Thigh_L": (90, 0, 10), "Shin_L": (-130, 0, 0), "Thigh_R": (85, 0, -10), "Shin_R": (-130, 0, 0),
                             "UpperArm_L": (100, 0, 20), "UpperArm_R": (100, 0, -20), "Cape_01": (20, 0, 0)},
                 {"Pelvis": (0, -0.95, 0.30)})),
    ])
    # Roar (phase changes, and its Rebirth): head thrown back, arms and chest flung open.
    P.keyframes("Roar", [
        (1, *_stance()),
        (16, *_m(_stance(), {"Spine": (-14, 0, 0), "Chest": (-18, 0, 0), "Neck": (-24, 0, 0), "Head": (-30, 0, 0),
                             "UpperArm_L": (40, 0, 70), "Forearm_L": (20, 0, 0), "UpperArm_R": (40, 0, -70), "Forearm_R": (20, 0, 0)})),
        (36, *_m(_stance(), {"Spine": (-16, 0, 0), "Chest": (-20, 0, 0), "Neck": (-26, 0, 0), "Head": (-32, 0, 0),
                             "UpperArm_L": (44, 0, 74), "Forearm_L": (24, 0, 0), "UpperArm_R": (44, 0, -74), "Forearm_R": (24, 0, 0)})),
        (56, *_stance()),
    ])
    # Flame_Rake: both talons drawn back and raked down across the front.
    P.keyframes("Flame_Rake", [
        (1, *_stance()),
        (22, *_m(_stance(), {"Spine": (-10, 0, 0), "Chest": (-12, 0, 0), "Neck": (-6, 0, 0),
                             "UpperArm_L": (150, 0, 30), "Forearm_L": (30, 0, 0), "UpperArm_R": (150, 0, -30), "Forearm_R": (30, 0, 0)},
                 {"Pelvis": (0, 0.03, -0.05)})),
        (30, *_m(_stance(), {"Spine": (30, 0, 0), "Chest": (16, 0, 0), "Neck": (18, 0, 0), "Head": (-20, 0, 0),
                             "UpperArm_L": (40, 0, -10), "Forearm_L": (10, 0, 0), "UpperArm_R": (40, 0, 10), "Forearm_R": (10, 0, 0),
                             "Thigh_L": (30, 0, 3), "Shin_L": (-40, 0, 0)},
                 {"Pelvis": (0, -0.14, 0.14)})),
        (42, *_m(_stance(), {"Spine": (24, 0, 0), "UpperArm_L": (36, 0, -6), "UpperArm_R": (36, 0, 6)},
                 {"Pelvis": (0, -0.10, 0.10)})),
        (60, *_stance()),
    ])
    # Ember_Burst: it gathers the fire at its heart, then throws itself open.
    P.keyframes("Ember_Burst", [
        (1, *_stance()),
        (24, *_m(_stance(), {"Spine": (22, 0, 0), "Chest": (16, 0, 0), "Neck": (20, 0, 0), "Head": (-10, 0, 0),
                             "UpperArm_L": (60, 0, -30), "Forearm_L": (90, 0, 0), "UpperArm_R": (60, 0, 30), "Forearm_R": (90, 0, 0),
                             "Thigh_L": (30, 0, 4), "Shin_L": (-50, 0, 0), "Thigh_R": (30, 0, -4), "Shin_R": (-50, 0, 0)},
                 {"Pelvis": (0, -0.22, 0.02)})),
        (32, *_m(_stance(), {"Spine": (-16, 0, 0), "Chest": (-20, 0, 0), "Neck": (-20, 0, 0), "Head": (-24, 0, 0),
                             "UpperArm_L": (30, 0, 90), "Forearm_L": (10, 0, 0), "UpperArm_R": (30, 0, -90), "Forearm_R": (10, 0, 0)},
                 {"Pelvis": (0, 0.06, 0)})),
        (46, *_m(_stance(), {"Spine": (-10, 0, 0), "Chest": (-12, 0, 0), "UpperArm_L": (24, 0, 70), "UpperArm_R": (24, 0, -70)})),
        (64, *_stance()),
    ])
    # Fire_Rain: arms raised to the sky, then swept down as the feathers fall.
    P.keyframes("Fire_Rain", [
        (1, *_stance()),
        (24, *_m(_stance(), {"Spine": (-12, 0, 0), "Chest": (-16, 0, 0), "Neck": (-20, 0, 0), "Head": (-34, 0, 0),
                             "UpperArm_L": (170, 0, 20), "Forearm_L": (10, 0, 0), "UpperArm_R": (170, 0, -20), "Forearm_R": (10, 0, 0)},
                 {"Pelvis": (0, 0.04, 0)})),
        (32, *_m(_stance(), {"Spine": (12, 0, 0), "Chest": (6, 0, 0), "Neck": (10, 0, 0),
                             "UpperArm_L": (40, 0, 60), "Forearm_L": (10, 0, 0), "UpperArm_R": (40, 0, -60), "Forearm_R": (10, 0, 0)},
                 {"Pelvis": (0, -0.06, 0)})),
        (48, *_m(_stance(), {"Spine": (8, 0, 0), "UpperArm_L": (30, 0, 50), "UpperArm_R": (30, 0, -50)})),
        (64, *_stance()),
    ])
    # Pyre_Dive (reborn): a crouch, a leap, and it drops talons-first onto the circle.
    crouch = {"Spine": (24, 0, 0), "Chest": (10, 0, 0), "Neck": (16, 0, 0), "Head": (-20, 0, 0),
              "Thigh_L": (60, 0, 4), "Shin_L": (-90, 0, 0), "Thigh_R": (60, 0, -4), "Shin_R": (-90, 0, 0)}
    P.keyframes("Pyre_Dive", [
        (1, *_stance()),
        (12, *_m(_stance(), dict(crouch, **{"UpperArm_L": (-30, 0, 50), "UpperArm_R": (-30, 0, -50)}),
                 {"Pelvis": (0, -0.36, 0.0)})),
        (22, *_m(_stance(), {"Spine": (-14, 0, 0), "Chest": (-16, 0, 0), "Neck": (-10, 0, 0),
                             "UpperArm_L": (160, 0, 40), "UpperArm_R": (160, 0, -40),
                             "Thigh_L": (24, 0, 0), "Shin_L": (-60, 0, 0), "Thigh_R": (36, 0, 0), "Shin_R": (-80, 0, 0),
                             "Cape_01": (-30, 0, 0), "Cape_02": (-20, 0, 0)}, {"Pelvis": (0, 0.75, 0.35)})),
        (28, *_m(_stance(), dict(crouch, **{"Spine": (36, 0, 0), "UpperArm_L": (70, 0, -20), "UpperArm_R": (70, 0, 20),
                                            "Cape_01": (20, 0, 0)}), {"Pelvis": (0, -0.42, 0.70)})),
        (40, *_m(_stance(), dict(crouch, **{"UpperArm_L": (50, 0, -10), "UpperArm_R": (50, 0, 10)}),
                 {"Pelvis": (0, -0.38, 0.64)})),
        (60, *_stance()),
    ])
