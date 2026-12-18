"""
Drowned Votary — common mob of the Sunken Temple of Echoes (levels 25-45).

Original design: an acolyte of the flooded temple who never stopped ringing its bells. A long
waterlogged robe with a torn, weed-trailing hem, a shoulder mantle crusted with barnacles, and
instead of a face a cracked bronze bell-helm with a slit that glows sea-teal. It fights with a
temple hook (a driftwood haft ending in a bronze crescent) and carries a small echo-lantern.

  blender -b --factory-startup --python assets/characters/_kit/build.py -- drowned_votary --quick
  blender -b --factory-startup --python assets/characters/_kit/build.py -- drowned_votary

`abyssal_votary` (the elite) reuses everything here with another palette and SCALE.
"""

import math
import random

import bmesh
from mathutils import Matrix, Vector

from brkit import (Prop, add_glow_line, add_leaf, add_loft, add_polyline_trim, add_rock, basic_limbs, basic_torso,
                   build_mesh_obj, cloth_panel, default_animations, ellipse_ring, make_gradient_cloth_material,
                   make_material, mirror_sides)

NAME = "drowned_votary"
LOG_TAG = "DrownedVotary"
ANIM_STYLE = "one_hand"

PALETTES = {
    "drowned": {
        "robe_top": (0.045, 0.10, 0.095), "robe_bottom": (0.012, 0.03, 0.03),
        "skin": (0.26, 0.33, 0.35), "bronze": (0.30, 0.19, 0.08), "verdigris": (0.13, 0.34, 0.28),
        "barnacle": (0.55, 0.52, 0.44), "weed": (0.10, 0.24, 0.08), "wood": (0.17, 0.13, 0.09),
        "glow": (0.25, 1.0, 0.85),
    },
    "abyssal": {
        "robe_top": (0.10, 0.05, 0.18), "robe_bottom": (0.02, 0.01, 0.05),
        "skin": (0.22, 0.20, 0.30), "bronze": (0.16, 0.12, 0.10), "verdigris": (0.30, 0.12, 0.36),
        "barnacle": (0.30, 0.26, 0.34), "weed": (0.20, 0.06, 0.16), "wood": (0.07, 0.05, 0.06),
        "glow": (1.0, 0.25, 0.75),
    },
}


def make_materials(p):
    return {
        "robe": make_gradient_cloth_material("Mat_VotaryRobe", p["robe_top"], p["robe_bottom"]),
        "skin": make_material("Mat_VotarySkin", p["skin"], roughness=0.55),
        "bronze": make_material("Mat_VotaryBronze", p["bronze"], metallic=0.85, roughness=0.42),
        "verdigris": make_material("Mat_VotaryVerdigris", p["verdigris"], metallic=0.3, roughness=0.7),
        "barnacle": make_material("Mat_VotaryBarnacle", p["barnacle"], roughness=0.9),
        "weed": make_material("Mat_VotaryWeed", p["weed"], roughness=0.8),
        "wood": make_material("Mat_VotaryWood", p["wood"], roughness=0.85),
        "glow": make_material("Mat_VotaryGlow", p["glow"], roughness=0.3, emission=p["glow"], emission_strength=4.0),
    }


def materials(kit):
    return make_materials(PALETTES["drowned"])


SLOTS = ("robe", "skin", "bronze", "verdigris", "barnacle", "weed", "wood", "glow")
M_ROBE, M_SKIN, M_BRONZE, M_VERDIGRIS, M_BARNACLE, M_WEED, M_WOOD, M_GLOW = range(8)


def _obj(name, bm, mats, smooth=38.0):
    return build_mesh_obj(name, bm, [mats[k] for k in SLOTS], smooth_angle=smooth)


def barnacles(bm, rng, center, radii, count, min_up=-0.2):
    """Little cones of shell crusted onto a surface patch."""
    for _ in range(count):
        d = Vector((rng.uniform(-1, 1), rng.uniform(-1, 1), rng.uniform(min_up, 1))).normalized()
        p = Vector(center) + Vector((d.x * radii[0], d.y * radii[1], d.z * radii[2]))
        add_rock(bm, p, (0.018, 0.018, 0.014), rng.randint(0, 999), mat=M_BARNACLE, jitter=0.2, box=0.0)


def weed_strand(bm, top, length, sway, mat=M_WEED):
    add_leaf(bm, top, (sway, 0.0, -1.0), length, 0.035, mat=mat, droop=0.1)


# ---------------------------------------------------------------------------

SKIRT = [(0.95, 0.170, 0.130), (0.72, 0.225, 0.180), (0.42, 0.275, 0.225), (0.16, 0.320, 0.270)]


def build_skirt(mats):
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, 0.0, z, rx, ry, segs=16) for (z, rx, ry) in SKIRT],
             cap_bottom=False, cap_top=False, mat_idx=M_ROBE)
    rng = random.Random(3)
    # Torn hem: robe tatters and weed hanging below the edge.
    for i in range(16):
        a = math.tau * i / 16
        p = (math.cos(a) * 0.315, math.sin(a) * 0.265, 0.17)
        add_leaf(bm, p, (math.cos(a) * 0.15, math.sin(a) * 0.15, -1.0), rng.uniform(0.08, 0.16), 0.07,
                 mat=M_ROBE if i % 3 else M_WEED, droop=0.05)
    # Verdigris sash knot + the echo-lantern on the left hip.
    add_polyline_trim(bm, [(-0.17, -0.13, 0.93), (0.0, -0.15, 0.91), (0.17, -0.13, 0.93)], 0.05, 0.02, M_VERDIGRIS)
    add_loft(bm, [ellipse_ring(0.21, -0.10, z, r, r, segs=8) for z, r in ((0.80, 0.035), (0.74, 0.055), (0.66, 0.05))],
             mat_idx=M_BRONZE)
    add_rock(bm, (0.21, -0.10, 0.71), (0.036, 0.036, 0.04), 7, mat=M_GLOW, jitter=0.02, box=0.0, subdiv=2)
    return _obj("Mesh_Skirt", bm, mats, smooth=40.0)


def build_mantle(mats):
    """Shoulder mantle crusted with barnacles. Role: chest."""
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, 0.01, 1.50, 0.11, 0.10, segs=16),
                  ellipse_ring(0.0, 0.01, 1.42, 0.25, 0.17, segs=16),
                  ellipse_ring(0.0, 0.015, 1.30, 0.31, 0.20, segs=16)], cap_bottom=False, cap_top=False, mat_idx=M_ROBE)
    rng = random.Random(11)
    for _side, s in mirror_sides():
        barnacles(bm, rng, (s * 0.22, 0.0, 1.40), (0.06, 0.10, 0.04), 9, min_up=0.2)
    for i in range(7):
        a = math.radians(200 + 140 * i / 6)
        weed_strand(bm, (math.cos(a) * 0.30, math.sin(a) * 0.19, 1.30), rng.uniform(0.12, 0.22), rng.uniform(-0.2, 0.2))
    # A bronze prayer-bell on a chain across the chest.
    add_polyline_trim(bm, [(-0.16, -0.14, 1.42), (-0.05, -0.17, 1.30), (0.05, -0.17, 1.30), (0.16, -0.14, 1.42)],
                      0.012, 0.012, M_BRONZE)
    add_loft(bm, [ellipse_ring(0.0, -0.18, z, r, r, segs=10) for z, r in ((1.30, 0.012), (1.27, 0.035), (1.22, 0.05))],
             mat_idx=M_BRONZE)
    return _obj("Mesh_Mantle", bm, mats)


def build_bell_helm(mats):
    """Cracked bronze bell over the head, one glowing slit, weed hanging from the rim. Role: head."""
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, 0.0, 1.55, 0.165, 0.165, segs=18),
                  ellipse_ring(0.0, 0.0, 1.59, 0.150, 0.150, segs=18),
                  ellipse_ring(0.0, 0.0, 1.70, 0.125, 0.125, segs=18),
                  ellipse_ring(0.0, 0.0, 1.82, 0.110, 0.110, segs=18),
                  ellipse_ring(0.0, 0.0, 1.88, 0.060, 0.060, segs=18)], cap_bottom=True, mat_idx=M_BRONZE)
    add_loft(bm, [ellipse_ring(0.0, 0.0, z, r, r, segs=8) for z, r in ((1.88, 0.03), (1.93, 0.03), (1.95, 0.0))],
                  mat_idx=M_BRONZE)
    add_polyline_trim(bm, [(math.cos(a) * 0.168, math.sin(a) * 0.168, 1.565) for a in
                           [math.tau * i / 18 for i in range(19)]], 0.03, 0.012, M_VERDIGRIS)
    add_glow_line(bm, [(-0.095, -0.118, 1.665), (0.0, -0.132, 1.655), (0.095, -0.118, 1.665)], (0, -1, 0), width=0.04,
                  mat=M_GLOW)
    add_glow_line(bm, [(0.05, -0.13, 1.80), (0.02, -0.14, 1.75), (0.045, -0.14, 1.71)], (0, -1, 0), width=0.01, mat=M_GLOW)
    rng = random.Random(21)
    barnacles(bm, rng, (0.0, 0.0, 1.70), (0.13, 0.13, 0.12), 12, min_up=0.0)
    for i in range(9):
        a = math.tau * i / 9 + 0.3
        weed_strand(bm, (math.cos(a) * 0.16, math.sin(a) * 0.16, 1.56), rng.uniform(0.10, 0.20), 0.0)
    return _obj("Mesh_BellHelm", bm, mats)


def build_cape(mats):
    bm = bmesh.new()
    cloth_panel(bm, rows=[
        (1.45, 0.14, 0.20, 0.008, 0.024),
        (1.10, 0.20, 0.25, 0.020, 0.030),
        (0.75, 0.25, 0.29, 0.030, 0.038),
        (0.40, 0.29, 0.32, 0.036, 0.044),
    ], cols=11, mat_idx=M_ROBE,
        hem_tatters=[0.0, -0.09, 0.02, -0.14, -0.03, -0.10, 0.01, -0.16, -0.02, -0.08, 0.0])
    return _obj("Mesh_Cape", bm, mats, smooth=58.0)


def build_hook(mats):
    """Temple hook: driftwood haft along -Y from the grip, bronze crescent at the end."""
    bm = bmesh.new()
    circ = lambda y, r, n=7: [(math.cos(math.tau * i / n) * r, y, math.sin(math.tau * i / n) * r) for i in range(n)]
    add_loft(bm, [circ(0.12, 0.018), circ(-0.30, 0.020), circ(-0.62, 0.017)], mat_idx=M_WOOD)
    add_loft(bm, [circ(-0.02, 0.024), circ(-0.08, 0.024)], mat_idx=M_VERDIGRIS)
    # Crescent: a tapered tube arcing up and back from the tip.
    rings = []
    for k in range(10):
        t = k / 9
        ang = math.radians(-20 + 220 * t)
        c = Vector((0.0, -0.62 - math.sin(ang) * 0.13, 0.13 - math.cos(ang) * 0.13))
        r = 0.026 * (1.0 - 0.85 * t)
        rings.append([tuple(c + Vector((math.cos(math.tau * i / 5) * r, 0.0, math.sin(math.tau * i / 5) * r)))
                      for i in range(5)])
    add_loft(bm, rings, mat_idx=M_BRONZE)
    add_rock(bm, (0.0, -0.64, 0.0), (0.03, 0.03, 0.03), 5, mat=M_GLOW, jitter=0.02, box=0.0, subdiv=2)
    return _obj("Equip_TempleHook", bm, mats, smooth=30.0)


def build(kit, mats):
    parts = {}
    parts.update(basic_torso(mats, body_mat="robe", belt_mat="verdigris", bulk=0.9, chest=0.9))
    parts.update(basic_limbs(mats, arm_mat="robe", forearm_mat="robe", hand_mat="skin",
                             thigh_mat="robe", shin_mat="robe", boot_mat="skin", bulk=0.85))
    parts["Skirt"] = (build_skirt(mats), "pelvis")
    parts["Mantle"] = (build_mantle(mats), "chest")
    parts["BellHelm"] = (build_bell_helm(mats), "head")
    parts["Cape"] = (build_cape(mats), "cape")
    for side_name, s in mirror_sides():   # ragged sleeve cuffs
        bm = bmesh.new()
        add_loft(bm, [ellipse_ring(s * 0.36, -0.01, 0.98, 0.07, 0.072, segs=10),
                      ellipse_ring(s * 0.375, -0.02, 0.88, 0.095, 0.095, segs=10)],
                 cap_bottom=False, cap_top=False, mat_idx=M_ROBE)
        parts[f"Cuff_{side_name}"] = (_obj(f"Mesh_Cuff_{side_name}", bm, mats), f"forearm_{side_name.lower()}")
    return {
        "parts": parts,
        "props": [Prop(build_hook(mats), "Socket_Hand_R", (-0.392, -0.040, 0.795), (0.0, 0.0, -8.0))],
    }


def animate(P):
    default_animations(P, ANIM_STYLE)
    # Undertow_Sweep (the elite's skill): hook dragged back, then swept in a wide arc in front.
    P.keyframes("Undertow_Sweep", [
        (1, {}, {}),
        (16, {"Spine": (-6, -28, 0), "Chest": (-4, -22, 0), "UpperArm_R": (40, 0, -70), "Forearm_R": (30, 0, 0)},
         {"Pelvis": (0, -0.04, 0.0)}),
        (24, {"Spine": (14, 34, 0), "Chest": (10, 26, 0), "UpperArm_R": (80, 0, 40), "Forearm_R": (4, 0, 0),
              "Thigh_L": (24, 0, 0), "Shin_L": (-30, 0, 0)}, {"Pelvis": (0, -0.08, 0.06)}),
        (36, {"Spine": (10, 24, 0), "UpperArm_R": (60, 0, 30)}, {"Pelvis": (0, -0.05, 0.03)}),
        (52, {}, {}),
    ])
