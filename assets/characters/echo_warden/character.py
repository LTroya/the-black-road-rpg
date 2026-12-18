"""
Echo Warden — boss of the Sunken Temple of Echoes.

Original design: the temple's great bell given a body to guard it. Its torso IS a cracked bronze
bell green with verdigris, rim at the hips, with a glowing echo-core hanging inside like a
clapper. A carved stone mask with coral horns sits on the crown, stone arms with bronze bracers
come out of the shoulders (the right hand grips the log striker it rings itself with, the left is
a chained claw), and barnacled stone legs carry it under the rim. ~3.2 m.

  blender -b --factory-startup --python assets/characters/_kit/build.py -- echo_warden --quick
  blender -b --factory-startup --python assets/characters/_kit/build.py -- echo_warden
"""

import math
import random
from functools import partial

import bmesh
from mathutils import Vector

from brkit import (add_column, add_glow_line, add_leaf, add_loft, add_orb, add_polyline_trim, add_ring_trim, add_rock,
                   add_spike, build_mesh_obj, ellipse_ring, make_material, mirror_sides)

NAME = "echo_warden"
LOG_TAG = "EchoWarden"
# Designed at ~2.6 m; every number below is pre-scale.
SCALE = 1.25

SLOTS = ("bronze", "verdigris", "stone", "stone_dark", "glow", "coral", "weed")
M_BRONZE, M_VERDIGRIS, M_STONE, M_STONE_DARK, M_GLOW, M_CORAL, M_WEED = range(7)


def _rig():
    r = {
        "Root": ((0.0, 0.0, 0.0), (0.0, -0.25, 0.0), None, False, False),
        "Pelvis": ((0.0, 0.0, 0.95), (0.0, 0.0, 1.12), "Root", False, True),
        "Spine": ((0.0, 0.0, 1.12), (0.0, 0.0, 1.42), "Pelvis", True, True),
        "Chest": ((0.0, 0.0, 1.42), (0.0, 0.0, 1.98), "Spine", True, True),
        "Neck": ((0.0, -0.02, 1.98), (0.0, -0.04, 2.08), "Chest", True, True),
        "Head": ((0.0, -0.04, 2.08), (0.0, -0.04, 2.45), "Neck", True, True),
        "Socket_Head": ((0.0, -0.04, 2.25), (0.0, -0.20, 2.25), "Head", False, False),
        "Socket_Back": ((0.0, 0.45, 1.70), (0.0, 0.60, 1.70), "Chest", False, False),
        # Chains + weed hanging off the back of the rim sway on the Cape chain.
        "Cape_01": ((0.0, 0.62, 1.10), (0.0, 0.66, 0.90), "Chest", False, True),
        "Cape_02": ((0.0, 0.66, 0.90), (0.0, 0.68, 0.70), "Cape_01", True, True),
        "Cape_03": ((0.0, 0.68, 0.70), (0.0, 0.68, 0.50), "Cape_02", True, True),
    }
    for side, s in mirror_sides():
        r[f"Clavicle_{side}"] = ((s * 0.20, 0.0, 1.86), (s * 0.66, 0.0, 1.86), "Chest", False, False)
        r[f"UpperArm_{side}"] = ((s * 0.66, 0.0, 1.86), (s * 0.80, 0.02, 1.38), f"Clavicle_{side}", True, True)
        r[f"Forearm_{side}"] = ((s * 0.80, 0.02, 1.38), (s * 0.86, -0.08, 0.95), f"UpperArm_{side}", True, True)
        r[f"Hand_{side}"] = ((s * 0.86, -0.08, 0.95), (s * 0.88, -0.12, 0.70), f"Forearm_{side}", True, True)
        r[f"Socket_Hand_{side}"] = ((s * 0.87, -0.12, 0.84), (s * 0.87, -0.30, 0.84), f"Hand_{side}", False, False)
        r[f"Thigh_{side}"] = ((s * 0.26, 0.0, 1.00), (s * 0.30, -0.02, 0.56), "Pelvis", False, True)
        r[f"Shin_{side}"] = ((s * 0.30, -0.02, 0.56), (s * 0.32, 0.03, 0.14), f"Thigh_{side}", True, True)
        r[f"Foot_{side}"] = ((s * 0.32, 0.03, 0.14), (s * 0.32, -0.26, 0.03), f"Shin_{side}", True, False)
    return r


RIG = _rig()
SKIN = {"cape": (1.10, 0.90, 0.70)}
STUDIO = {
    "world_strength": 0.55,
    "views": [
        ("front", (0.0, -6.6, 1.65), (0.0, 0.0, 1.35), 52.0, None),
        ("hero_34", (-3.9, -5.2, 2.2), (0.0, 0.0, 1.35), 50.0, None),
        ("back", (0.8, 6.5, 1.8), (0.0, 0.0, 1.35), 52.0, None),
        ("iso_52", (0.0, -6.5, 8.3), (0.0, 0.0, 1.2), None, 34.0),
    ],
}


def materials(kit):
    return {
        "bronze": make_material("Mat_WardenBronze", (0.22, 0.13, 0.05), metallic=0.85, roughness=0.5),
        "verdigris": make_material("Mat_WardenVerdigris", (0.14, 0.38, 0.31), metallic=0.25, roughness=0.75),
        "stone": make_material("Mat_WardenStone", (0.19, 0.22, 0.24), roughness=0.9),
        "stone_dark": make_material("Mat_WardenStoneDark", (0.06, 0.07, 0.08), roughness=0.95),
        "glow": make_material("Mat_WardenGlow", (0.25, 1.0, 0.85), roughness=0.3,
                              emission=(0.2, 1.0, 0.82), emission_strength=4.5),
        "coral": make_material("Mat_WardenCoral", (0.55, 0.16, 0.14), roughness=0.7),
        "weed": make_material("Mat_WardenWeed", (0.08, 0.20, 0.07), roughness=0.8),
    }


rock = partial(add_rock, mat=M_STONE)
glow = partial(add_glow_line, mat=M_GLOW)
column = partial(add_column, mat=M_STONE)
ring_trim = partial(add_ring_trim, mat=M_BRONZE)


def _obj(name, bm, mats, smooth=30.0):
    return build_mesh_obj(name, bm, [mats[k] for k in SLOTS], smooth_angle=smooth)


def barnacles(bm, rng, center, radii, count, min_up=-0.3):
    for _ in range(count):
        d = Vector((rng.uniform(-1, 1), rng.uniform(-1, 1), rng.uniform(min_up, 1))).normalized()
        p = Vector(center) + Vector((d.x * radii[0], d.y * radii[1], d.z * radii[2]))
        rock(bm, p, (0.035, 0.035, 0.028), rng.randint(0, 999), mat=M_STONE_DARK, jitter=0.2, box=0.0)


# (z, radius) of the bell's outer profile, rim at the hips.
BELL = [(0.92, 0.74), (0.98, 0.70), (1.10, 0.62), (1.35, 0.56), (1.60, 0.52), (1.80, 0.48), (1.95, 0.40), (2.03, 0.26)]


def bell_r(z):
    for (z0, r0), (z1, r1) in zip(BELL, BELL[1:]):
        if z0 <= z <= z1:
            return r0 + (r1 - r0) * (z - z0) / (z1 - z0)
    return BELL[-1][1]


def build_bell(mats):
    """The bell body: open at the rim, verdigris bands, a lit crack down the front. Role: chest."""
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, 0.0, z, r, r * 0.92, segs=24) for z, r in BELL], cap_bottom=False, mat_idx=M_BRONZE)
    add_loft(bm, [ellipse_ring(0.0, 0.0, z, r * 0.9, r * 0.82, segs=24) for z, r in BELL[:4]],
             cap_bottom=False, cap_top=False, mat_idx=M_STONE_DARK)                         # dark inside
    for z, w in ((0.95, 0.06), (1.48, 0.035), (1.86, 0.04)):
        ring_trim(bm, 0.0, 0.0, z, bell_r(z) + 0.01, (bell_r(z) + 0.01) * 0.92, width=w, thick=0.025, mat=M_VERDIGRIS,
                  segs=24)
    # Relief runes around the waist and the crack leaking the core's light.
    for i in range(8):
        a = math.tau * i / 8 + 0.2
        r = bell_r(1.66) * 0.93
        p = (math.cos(a) * bell_r(1.66), math.sin(a) * r, 1.66)
        n = (math.cos(a), math.sin(a), 0.0)
        glow(bm, [(p[0], p[1], 1.60), (p[0], p[1], 1.72)], n, width=0.02, depth=0.03, mat=M_VERDIGRIS)
    crack = [(0.04, 1.94), (-0.03, 1.78), (0.05, 1.60), (-0.02, 1.40), (0.06, 1.20), (0.0, 1.02)]
    glow(bm, [(x, -bell_r(z) * 0.92 - 0.005, z) for x, z in crack], (0, -1, 0), width=0.035)
    glow(bm, [(0.05, -bell_r(1.60) * 0.92 - 0.005, 1.60), (0.20, -bell_r(1.52) * 0.9, 1.52)], (0, -1, 0), width=0.02)
    rng = random.Random(9)
    for _ in range(9):   # verdigris crust blooming over the bronze
        a, z = rng.uniform(0, math.tau), rng.uniform(1.05, 1.85)
        r = bell_r(z)
        rock(bm, (math.cos(a) * r, math.sin(a) * r * 0.92, z), (0.10, 0.10, 0.06), rng.randint(0, 999),
             mat=M_VERDIGRIS, jitter=0.15, box=0.2, rot=(0, 0, math.degrees(a)))
    barnacles(bm, rng, (0.0, 0.0, 1.05), (0.70, 0.64, 0.10), 26, min_up=-0.2)
    for i in range(14):
        a = math.tau * i / 14 + rng.uniform(-0.1, 0.1)
        add_leaf(bm, (math.cos(a) * 0.72, math.sin(a) * 0.66, 0.94), (math.cos(a) * 0.1, math.sin(a) * 0.1, -1.0),
                 rng.uniform(0.18, 0.34), 0.06, mat=M_WEED, droop=0.05)
    # Shoulder sockets where the stone arms meet the bronze.
    for _side, s in mirror_sides():
        rock(bm, (s * 0.56, 0.0, 1.86), (0.20, 0.22, 0.18), 30 + int(s), jitter=0.05, box=0.6)
        ring_trim(bm, s * 0.60, 0.0, 1.74, 0.20, 0.20, width=0.05, thick=0.04)
    return _obj("Mesh_Bell", bm, mats)


def build_clapper(mats):
    """The echo-core hanging inside the bell on a chain. Role: spine (sways with the body)."""
    bm = bmesh.new()
    column(bm, 0.0, 0.0, [(1.95, 0.04, 0.04, 0, 0), (1.30, 0.04, 0.04, 0, 0)], mat=M_BRONZE, segs=6)
    add_orb(bm, (0.0, 0.0, 1.15), 0.22, mat=M_GLOW, seed=3)
    for i in range(5):
        a = math.tau * i / 5
        add_spike(bm, (math.cos(a) * 0.15, math.sin(a) * 0.15, 1.15), 0.18, 0.05,
                  (0, 90 + 0, math.degrees(a)), mat=M_STONE_DARK)
    return _obj("Mesh_Clapper", bm, mats)


def build_head(mats):
    """Carved stone mask on the crown, coral horns, glowing eyes. Role: head."""
    bm = bmesh.new()
    column(bm, 0.0, -0.02, [(2.02, 0.24, 0.22, 0, 0), (2.10, 0.27, 0.25, 0, 0), (2.30, 0.24, 0.22, 0, -0.01),
                            (2.42, 0.16, 0.15, 0, 0)], mat=M_STONE, segs=10)
    rock(bm, (0.0, -0.22, 2.22), (0.20, 0.08, 0.18), 41, jitter=0.03, box=0.75)          # mask plate
    for _side, s in mirror_sides():
        glow(bm, [(s * 0.05, -0.305, 2.27), (s * 0.13, -0.29, 2.25)], (0, -1, 0), width=0.035)
        add_spike(bm, (s * 0.18, -0.05, 2.36), 0.36, 0.06, (-10, s * 38, 0), mat=M_CORAL, segments=5)
        add_spike(bm, (s * 0.24, -0.02, 2.28), 0.22, 0.04, (0, s * 70, 0), mat=M_CORAL, segments=5)
    glow(bm, [(0.0, -0.30, 2.16), (0.0, -0.29, 2.08)], (0, -1, 0), width=0.02)              # mouth seam
    ring_trim(bm, 0.0, -0.02, 2.06, 0.28, 0.26, width=0.05, thick=0.04, mat=M_VERDIGRIS)
    add_loft(bm, [ellipse_ring(0.0, -0.02, z, r, r, segs=8) for z, r in ((2.42, 0.07), (2.52, 0.07), (2.56, 0.0))],
             mat_idx=M_BRONZE)                                                                  # bell crown loop
    return _obj("Mesh_Head", bm, mats)


def build_rim_hangings(mats):
    """Chains and weed hanging off the back of the rim (Cape chain)."""
    bm = bmesh.new()
    rng = random.Random(51)
    for i, x in enumerate((-0.40, -0.18, 0.05, 0.28, 0.46)):
        y = 0.62
        pts = [(x, y + 0.02 * j, 1.00 - 0.12 * j) for j in range(5)]
        add_polyline_trim(bm, pts, 0.03, 0.03, M_BRONZE if i % 2 else M_VERDIGRIS)
        add_leaf(bm, (x + 0.04, y, 0.96), (0.0, 0.1, -1.0), rng.uniform(0.3, 0.5), 0.07, mat=M_WEED, droop=0.05)
    return _obj("Mesh_RimHangings", bm, mats, smooth=50.0)


def build_arm(mats, side, s):
    out = {}
    sd = int(s)
    bm = bmesh.new()
    column(bm, s * 0.70, 0.0, [(1.86, 0.17, 0.17, 0, 0), (1.60, 0.19, 0.18, s * 0.04, 0.01),
                               (1.38, 0.15, 0.15, s * 0.09, 0.02)])
    rng = random.Random(60 + sd)
    barnacles(bm, rng, (s * 0.72, 0.0, 1.75), (0.16, 0.16, 0.10), 8, min_up=0.3)
    out[f"UpperArm_{side}"] = (_obj(f"Mesh_UpperArm_{side}", bm, mats), f"upperarm_{side.lower()}")

    bm = bmesh.new()
    column(bm, s * 0.80, 0.02, [(1.38, 0.15, 0.15, 0, 0), (1.18, 0.20, 0.19, s * 0.03, -0.04),
                                (0.98, 0.18, 0.17, s * 0.06, -0.10)])
    for z in (1.20, 1.04):
        ring_trim(bm, s * (0.83 + (1.38 - z) * 0.05), 0.02 - (1.38 - z) * 0.22, z, 0.21, 0.20, width=0.06, thick=0.04)
    glow(bm, [(s * 0.76, -0.20, 1.12), (s * 0.80, -0.22, 1.10)], (0, -1, 0), width=0.025)
    out[f"Forearm_{side}"] = (_obj(f"Mesh_Forearm_{side}", bm, mats), f"forearm_{side.lower()}")

    bm = bmesh.new()
    hc = Vector((s * 0.87, -0.12, 0.84))
    if side == "R":
        # Fist around the striker: a bronze-capped log resting up against the shoulder.
        rock(bm, hc, (0.17, 0.17, 0.15), 71, jitter=0.05, box=0.6)
        log = [hc + Vector((s * 0.03 * k, -0.06 + 0.012 * k, -0.18 + 0.13 * k)) for k in range(9)]
        add_loft(bm, [ellipse_ring(p.x, p.y, p.z, 0.085, 0.085, segs=8) for p in log], mat_idx=M_STONE_DARK)
        tip = log[-1]
        add_loft(bm, [ellipse_ring(tip.x, tip.y, tip.z + dz, r, r, segs=8)
                      for dz, r in ((-0.10, 0.10), (0.04, 0.11), (0.10, 0.07))], mat_idx=M_BRONZE)
    else:
        rock(bm, hc, (0.15, 0.16, 0.13), 72, jitter=0.08, box=0.5)
        for i, dx in enumerate((-0.10, -0.03, 0.04, 0.11)):
            add_spike(bm, (hc.x + dx, -0.18, 0.76), 0.26, 0.045, (165, 8 * (i - 1.5), 0), mat=M_STONE_DARK)
        add_polyline_trim(bm, [(hc.x - 0.12, -0.02, 0.92), (hc.x, -0.06, 0.70), (hc.x + 0.05, -0.02, 0.52)],
                          0.03, 0.03, M_BRONZE)
    out[f"Hand_{side}"] = (_obj(f"Mesh_Hand_{side}", bm, mats), f"hand_{side.lower()}")
    return out


def build_leg(mats, side, s):
    out = {}
    sd = int(s)
    bm = bmesh.new()
    column(bm, s * 0.28, 0.0, [(1.00, 0.20, 0.20, 0, 0), (0.78, 0.21, 0.20, s * 0.01, -0.01),
                               (0.56, 0.16, 0.16, s * 0.02, -0.02)])
    out[f"Thigh_{side}"] = (_obj(f"Mesh_Thigh_{side}", bm, mats), f"thigh_{side.lower()}")
    bm = bmesh.new()
    column(bm, s * 0.31, 0.0, [(0.56, 0.16, 0.16, 0, -0.02), (0.36, 0.19, 0.19, 0, 0), (0.14, 0.15, 0.16, s * 0.01, 0.03)])
    rock(bm, (s * 0.30, -0.17, 0.52), (0.12, 0.08, 0.11), 81 + sd, jitter=0.05, box=0.7, mat=M_BRONZE)
    barnacles(bm, random.Random(82 + sd), (s * 0.31, 0.0, 0.30), (0.17, 0.17, 0.14), 8)
    out[f"Shin_{side}"] = (_obj(f"Mesh_Shin_{side}", bm, mats), f"shin_{side.lower()}")
    bm = bmesh.new()
    rock(bm, (s * 0.32, -0.08, 0.08), (0.22, 0.30, 0.10), 91 + sd, jitter=0.05, box=0.8, floor=0.0)
    out[f"Foot_{side}"] = (_obj(f"Mesh_Foot_{side}", bm, mats), f"foot_{side.lower()}")
    return out


def build(kit, mats):
    parts = {
        "Bell": (build_bell(mats), "chest"),
        "Clapper": (build_clapper(mats), "spine"),
        "Head": (build_head(mats), "head"),
        "RimHangings": (build_rim_hangings(mats), "cape"),
    }
    bm = bmesh.new()
    column(bm, 0.0, 0.0, [(0.92, 0.36, 0.30, 0, 0), (1.12, 0.32, 0.27, 0, 0)], mat=M_STONE_DARK)
    parts["Pelvis"] = (_obj("Mesh_Pelvis", bm, mats), "pelvis")
    for side, s in mirror_sides():
        parts.update(build_arm(mats, side, s))
        parts.update(build_leg(mats, side, s))
    return {"parts": parts, "props": []}


# ---------------------------------------------------------------------------
# Animations: heavy, swinging. +X = toward the front on every bone. The client times each skill
# clip so its midpoint lands on the server's detonation.
# ---------------------------------------------------------------------------

def _stance(b=0.0):
    return ({"Spine": (4 + b, 0, 0), "Chest": (2 + b, 0, 0), "Head": (-6 - b, 0, 0),
             "UpperArm_L": (6, 0, 12 + 2 * b), "Forearm_L": (20 + 4 * b, 0, 0),
             "UpperArm_R": (10, 0, -10 - 2 * b), "Forearm_R": (24 + 3 * b, 0, 0),
             "Thigh_L": (10, 0, 4), "Shin_L": (-16, 0, 0), "Foot_L": (6, 0, 0),
             "Thigh_R": (10, 0, -4), "Shin_R": (-16, 0, 0), "Foot_R": (6, 0, 0),
             "Cape_01": (-2 - 2 * b, 0, 0), "Cape_02": (1, 0, 0), "Cape_03": (b * 2, 0, 0)},
            {"Pelvis": (0, -0.04 - 0.02 * b, 0)})


def _m(base, rots=None, locs=None):
    r, l = dict(base[0]), dict(base[1])
    r.update(rots or {})
    l.update(locs or {})
    return r, l


def animate(P):
    P.keyframes("Idle", [(1, *_stance(0.0)), (40, *_stance(1.0)), (80, *_stance(0.0))])

    def walk(sw):
        return _m(_stance(), {"Pelvis": (0, 5 * sw, 4 * sw), "Spine": (8, 6 * sw, 0), "Chest": (4, -6 * sw, 0),
                              "Thigh_L": (10 + 28 * sw, 0, 4), "Shin_L": (-16 - 36 * max(0.0, -sw), 0, 0),
                              "Thigh_R": (10 - 28 * sw, 0, -4), "Shin_R": (-16 - 36 * max(0.0, sw), 0, 0),
                              "UpperArm_L": (6 - 18 * sw, 0, 14), "UpperArm_R": (10 + 18 * sw, 0, -12),
                              "Cape_01": (-8 - 5 * sw, 0, 0), "Cape_02": (-4 + 5 * sw, 0, 0)},
                  {"Pelvis": (0, -0.07 + 0.05 * abs(sw), 0)})
    P.keyframes("Run", [(f, *walk(sw)) for f, sw in ((1, 1.0), (10, 0.0), (19, -1.0), (28, 0.0), (37, 1.0))])

    # Attack_Slash: the striker comes down overhead (impact at frame 8).
    P.keyframes("Attack_Slash", [
        (1, *_m(_stance(), {"Spine": (-6, 12, 0), "UpperArm_R": (150, 0, -12), "Forearm_R": (40, 0, 0)})),
        (8, *_m(_stance(), {"Spine": (22, -8, 0), "Chest": (12, -6, 0), "UpperArm_R": (60, 0, -6), "Forearm_R": (6, 0, 0)},
                {"Pelvis": (0, -0.10, 0.06)})),
        (14, *_m(_stance(), {"Spine": (18, -6, 0), "UpperArm_R": (58, 0, -6), "Forearm_R": (10, 0, 0)},
                 {"Pelvis": (0, -0.08, 0.05)})),
        (28, *_stance()),
    ])
    P.keyframes("Hit", [
        (1, *_stance()),
        (6, *_m(_stance(), {"Spine": (-8, 6, 0), "Chest": (-6, 4, 0), "Head": (-18, -6, 0)}, {"Pelvis": (0, -0.02, -0.06)})),
        (18, *_stance()),
    ])
    # Death: the bell tips forward and crashes down, rim first.
    P.keyframes("Death", [
        (1, *_stance()),
        (14, *_m(_stance(), {"Spine": (-14, 0, 0), "Chest": (-12, 0, 0), "Head": (-26, 0, 0),
                             "UpperArm_L": (30, 0, 50), "UpperArm_R": (30, 0, -50)})),
        (40, *_m(_stance(), {"Spine": (60, 0, 8), "Chest": (30, 0, 0), "Head": (-10, 0, 0),
                             "Thigh_L": (90, 0, 10), "Shin_L": (-120, 0, 0), "Thigh_R": (80, 0, -10), "Shin_R": (-120, 0, 0),
                             "UpperArm_L": (110, 0, 30), "UpperArm_R": (100, 0, -30)},
                 {"Pelvis": (0, -0.70, 0.45)})),
    ])
    P.keyframes("Roar", [
        (1, *_stance()),
        (16, *_m(_stance(), {"Spine": (-12, 0, 0), "Chest": (-16, 0, 0), "Head": (-30, 0, 0),
                             "UpperArm_L": (30, 0, 60), "Forearm_L": (40, 0, 0), "UpperArm_R": (30, 0, -60), "Forearm_R": (40, 0, 0)})),
        (34, *_m(_stance(), {"Spine": (-12, 4, 0), "Chest": (-18, 0, 0), "Head": (-32, 0, 0),
                             "UpperArm_L": (32, 0, 64), "Forearm_L": (44, 0, 0), "UpperArm_R": (32, 0, -64), "Forearm_R": (44, 0, 0)})),
        (52, *_stance()),
    ])
    # Toll_Strike: a big two-step overhead blow in front.
    P.keyframes("Toll_Strike", [
        (1, *_stance()),
        (22, *_m(_stance(), {"Spine": (-12, 16, 0), "Chest": (-8, 12, 0), "UpperArm_R": (170, 0, -10), "Forearm_R": (30, 0, 0),
                             "UpperArm_L": (40, 0, 30)}, {"Pelvis": (0, 0.02, -0.04)})),
        (30, *_m(_stance(), {"Spine": (30, -10, 0), "Chest": (16, -6, 0), "Head": (-20, 0, 0), "UpperArm_R": (60, 0, -4),
                             "Forearm_R": (4, 0, 0), "Thigh_L": (30, 0, 4), "Shin_L": (-40, 0, 0)},
                 {"Pelvis": (0, -0.16, 0.12)})),
        (42, *_m(_stance(), {"Spine": (24, -6, 0), "UpperArm_R": (58, 0, -6)}, {"Pelvis": (0, -0.12, 0.08)})),
        (60, *_stance()),
    ])
    # Resounding_Toll: it swings the striker back into its own bell.
    P.keyframes("Resounding_Toll", [
        (1, *_stance()),
        (22, *_m(_stance(), {"Spine": (-6, -30, 0), "Chest": (-4, -24, 0), "UpperArm_R": (60, 0, -90), "Forearm_R": (20, 0, 0)})),
        (30, *_m(_stance(), {"Spine": (-4, 22, 0), "Chest": (-10, 18, 0), "Head": (-24, 0, 0), "UpperArm_R": (70, 0, 40),
                             "Forearm_R": (80, 0, 0), "UpperArm_L": (-10, 0, 50)})),
        (44, *_m(_stance(), {"Spine": (-2, 14, 0), "UpperArm_R": (60, 0, 20), "Forearm_R": (60, 0, 0), "UpperArm_L": (0, 0, 40)})),
        (62, *_stance()),
    ])
    # Echo_Wave: both arms raised, then the fists hit the ground on either side.
    P.keyframes("Echo_Wave", [
        (1, *_stance()),
        (24, *_m(_stance(), {"Spine": (-12, 0, 0), "Chest": (-14, 0, 0), "Head": (-28, 0, 0),
                             "UpperArm_L": (150, 0, 40), "UpperArm_R": (150, 0, -40), "Forearm_L": (30, 0, 0), "Forearm_R": (30, 0, 0)})),
        (32, *_m(_stance(), {"Spine": (36, 0, 0), "Chest": (22, 0, 0), "Head": (-24, 0, 0),
                             "UpperArm_L": (70, 0, 30), "UpperArm_R": (70, 0, -30), "Forearm_L": (10, 0, 0), "Forearm_R": (10, 0, 0),
                             "Thigh_L": (44, 0, 8), "Shin_L": (-70, 0, 0), "Thigh_R": (44, 0, -8), "Shin_R": (-70, 0, 0)},
                 {"Pelvis": (0, -0.32, 0.08)})),
        (46, *_m(_stance(), {"Spine": (30, 0, 0), "UpperArm_L": (66, 0, 30), "UpperArm_R": (66, 0, -30),
                             "Thigh_L": (40, 0, 8), "Shin_L": (-64, 0, 0), "Thigh_R": (40, 0, -8), "Shin_R": (-64, 0, 0)},
                 {"Pelvis": (0, -0.28, 0.06)})),
        (66, *_stance()),
    ])
    # Undertow: the chained claw rakes and drags, short and repeated.
    P.keyframes("Undertow", [
        (1, *_stance()),
        (10, *_m(_stance(), {"Spine": (-4, 20, 0), "UpperArm_L": (130, 0, 30), "Forearm_L": (40, 0, 0)})),
        (16, *_m(_stance(), {"Spine": (24, -14, 0), "Chest": (12, -8, 0), "UpperArm_L": (50, 0, -10), "Forearm_L": (10, 0, 0)},
                 {"Pelvis": (0, -0.10, 0.06)})),
        (34, *_stance()),
    ])
