"""
The Shattered Colossus — the First Titan (titan_sanctum).

Original design: an ancient marble colossus, ~5 m tall, upright and regal like a ruined temple
statue that walks. Its breastplate is broken open around a molten amber core whose light leaks
through cracks all over the body. A halo of floating stone shards hangs behind its shoulders, a
gold-trimmed crowned helm hides a faceless visor with a single burning slit, the right arm is an
intact gauntleted fist and the left arm is shattered: forearm fragments float apart around a
glowing core, ending in a claw of crystal shards. Stone faulds hang on the Cape chain.

  blender -b --factory-startup --python assets/characters/_kit/build.py -- shattered_colossus --quick
  blender -b --factory-startup --python assets/characters/_kit/build.py -- shattered_colossus
"""

import math
import random
from functools import partial

import bmesh
from mathutils import Euler, Matrix, Vector

from brkit import (add_glow_line, add_loft, add_polyline_trim, add_rock, build_mesh_obj, cloth_panel,
                   ellipse_ring, faces_of, make_material, mirror_sides)

NAME = "shattered_colossus"
LOG_TAG = "ShatteredColossus"
# Designed at ~3.2 m and scaled up: every number below is pre-scale.
SCALE = 1.55

SLOTS = ("marble", "marble_dark", "basalt", "gold", "core", "crack")
MARBLE, MARBLE_DARK, BASALT, GOLD, CORE, CRACK = range(6)


def _rig():
    """Upright giant: broad shoulders, long arms, column legs."""
    r = {
        "Root": ((0.0, 0.0, 0.0), (0.0, -0.30, 0.0), None, False, False),
        "Pelvis": ((0.0, 0.0, 1.25), (0.0, 0.0, 1.50), "Root", False, True),
        "Spine": ((0.0, 0.0, 1.50), (0.0, 0.02, 1.90), "Pelvis", True, True),
        "Chest": ((0.0, 0.02, 1.90), (0.0, 0.04, 2.60), "Spine", True, True),
        "Neck": ((0.0, -0.02, 2.60), (0.0, -0.04, 2.74), "Chest", False, True),
        "Head": ((0.0, -0.04, 2.74), (0.0, -0.04, 3.05), "Neck", True, True),
        "Socket_Head": ((0.0, -0.04, 2.95), (0.0, -0.20, 2.95), "Head", False, False),
        "Socket_Back": ((0.0, 0.50, 2.50), (0.0, 0.66, 2.50), "Chest", False, False),
        # Front stone faulds on the Cape chain, hanging from the Pelvis.
        "Cape_01": ((0.0, -0.40, 1.32), (0.0, -0.42, 1.12), "Pelvis", False, True),
        "Cape_02": ((0.0, -0.42, 1.12), (0.0, -0.42, 0.92), "Cape_01", True, True),
        "Cape_03": ((0.0, -0.42, 0.92), (0.0, -0.40, 0.72), "Cape_02", True, True),
    }
    for side, s in mirror_sides():
        r[f"Clavicle_{side}"] = ((s * 0.18, 0.02, 2.45), (s * 0.80, 0.04, 2.45), "Chest", False, False)
        r[f"UpperArm_{side}"] = ((s * 0.80, 0.04, 2.45), (s * 0.92, 0.06, 1.85), f"Clavicle_{side}", True, True)
        r[f"Forearm_{side}"] = ((s * 0.92, 0.06, 1.85), (s * 0.98, -0.04, 1.28), f"UpperArm_{side}", True, True)
        r[f"Hand_{side}"] = ((s * 0.98, -0.04, 1.28), (s * 1.00, -0.08, 0.95), f"Forearm_{side}", True, True)
        r[f"Socket_Hand_{side}"] = ((s * 0.99, -0.10, 1.10), (s * 0.99, -0.30, 1.10), f"Hand_{side}", False, False)
        r[f"Thigh_{side}"] = ((s * 0.30, 0.0, 1.28), (s * 0.36, -0.02, 0.74), "Pelvis", False, True)
        r[f"Shin_{side}"] = ((s * 0.36, -0.02, 0.74), (s * 0.38, 0.03, 0.18), f"Thigh_{side}", True, True)
        r[f"Foot_{side}"] = ((s * 0.38, 0.03, 0.18), (s * 0.38, -0.32, 0.04), f"Shin_{side}", True, False)
    return r


RIG = _rig()
SKIN = {"cape": (1.34, 1.12, 0.92)}
STUDIO = {
    "world_strength": 0.55,
    "views": [
        ("front", (0.0, -8.2, 1.95), (0.0, 0.0, 1.65), 52.0, None),
        ("hero_34", (-4.8, -6.4, 2.6), (0.0, 0.0, 1.65), 50.0, None),
        ("back", (1.0, 8.0, 2.2), (0.0, 0.0, 1.65), 52.0, None),
        ("iso_52", (0.0, -8.0, 10.2), (0.0, 0.0, 1.45), None, 44.0),
    ],
}


def materials(kit):
    return {
        "marble": make_material("Mat_TitanMarble", (0.46, 0.41, 0.34), roughness=0.82),
        "marble_dark": make_material("Mat_TitanMarbleDark", (0.20, 0.17, 0.15), roughness=0.9),
        "basalt": make_material("Mat_TitanBasalt", (0.022, 0.020, 0.026), roughness=0.7),
        "gold": make_material("Mat_TitanGold", (0.80, 0.55, 0.20), metallic=1.0, roughness=0.32),
        "core": make_material("Mat_TitanCore", (1.0, 0.55, 0.12), roughness=0.3,
                              emission=(1.0, 0.52, 0.10), emission_strength=5.0),
        "crack": make_material("Mat_TitanCrack", (1.0, 0.45, 0.08), roughness=0.4,
                               emission=(1.0, 0.42, 0.06), emission_strength=2.6),
    }


rock = partial(add_rock, mat=MARBLE)
glow = partial(add_glow_line, mat=CRACK)


def _obj(name, bm, mats, smooth=26.0):
    return build_mesh_obj(name, bm, [mats[k] for k in SLOTS], smooth_angle=smooth)


def orb(bm, center, radius, mat=CORE, seed=1):
    """Smooth glowing sphere (the core and its sparks)."""
    rock(bm, center, (radius, radius, radius), seed, mat=mat, jitter=0.02, box=0.0, subdiv=2)


def shard(bm, base, height, radius, tilt_deg, mat=MARBLE, segments=4):
    """Crystal / stone spike from `base` along local +Z tilted by `tilt_deg` (XYZ degrees)."""
    mtx = (Matrix.Translation(base) @ Euler([math.radians(a) for a in tilt_deg], 'XYZ').to_matrix().to_4x4()
           @ Matrix.Translation((0.0, 0.0, height * 0.5)))
    res = bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=True, segments=segments, radius1=radius,
                                radius2=0.0, depth=height, matrix=mtx)
    for f in faces_of(res["verts"]):
        f.material_index = mat


def column(bm, x, y, levels, mat=MARBLE, segs=10):
    """Lofted column through horizontal rings: levels = [(z, rx, ry, dx, dy), ...]."""
    add_loft(bm, [ellipse_ring(x + dx, y + dy, z, rx, ry, segs=segs) for z, rx, ry, dx, dy in levels], mat_idx=mat)


def ring_trim(bm, cx, cy, z, rx, ry, width=0.035, thick=0.03, mat=GOLD, segs=16, arc=(0.0, 360.0)):
    a0, a1 = arc
    n = max(2, int(segs * (a1 - a0) / 360.0) + 1)
    pts = [(cx + math.cos(math.radians(a0 + (a1 - a0) * i / (n - 1))) * rx,
            cy + math.sin(math.radians(a0 + (a1 - a0) * i / (n - 1))) * ry, z) for i in range(n)]
    add_polyline_trim(bm, pts, width, thick, mat)


# ---------------------------------------------------------------------------
# Body parts
# ---------------------------------------------------------------------------

def build_chest(mats):
    """Broken breastplate around the molten core, gold collar, cracks. Role: chest."""
    bm = bmesh.new()
    column(bm, 0.0, 0.04, [(1.90, 0.50, 0.34, 0, 0), (2.10, 0.64, 0.42, 0, 0), (2.34, 0.76, 0.46, 0, 0),
                           (2.52, 0.72, 0.42, 0, 0.02), (2.64, 0.46, 0.32, 0, 0.02)], segs=14)
    # The breach: a dark cavity, the core bulging out of it and broken plate edges around it.
    rock(bm, (0.0, -0.36, 2.22), (0.30, 0.12, 0.28), 3, mat=BASALT, jitter=0.06, box=0.0)
    orb(bm, (0.0, -0.44, 2.22), 0.19, seed=4)
    rng = random.Random(5)
    for i in range(9):
        a = math.tau * i / 9 + rng.uniform(-0.15, 0.15)
        r = rng.uniform(0.30, 0.36)
        rock(bm, (math.cos(a) * r, -0.45, 2.22 + math.sin(a) * r * 0.95), (0.10, 0.06, 0.08), 10 + i,
             jitter=0.18, box=0.5, rot=(rng.uniform(-20, 20), math.degrees(a), rng.uniform(-20, 20)))
    # Cracks spreading from the breach across the plate.
    for pts in (((0.20, 2.42), (0.36, 2.52), (0.52, 2.46)), ((-0.24, 2.40), (-0.42, 2.48), (-0.55, 2.40)),
                ((0.26, 2.04), (0.40, 1.98), (0.46, 2.06)), ((-0.22, 2.02), (-0.34, 1.94))):
        glow(bm, [(x, -0.47 + abs(x) * 0.12, z) for x, z in pts], (0, -1, 0), width=0.028)
    # Gold: collar, pectoral rims, back ridge.
    ring_trim(bm, 0.0, 0.05, 2.62, 0.48, 0.34, width=0.05, thick=0.05)
    for _side, s in mirror_sides():
        add_polyline_trim(bm, [(s * 0.10, -0.45, 2.56), (s * 0.48, -0.40, 2.46), (s * 0.74, -0.20, 2.32)], 0.04, 0.04, GOLD)
    add_polyline_trim(bm, [(0.0, 0.47, 1.95), (0.0, 0.50, 2.30), (0.0, 0.44, 2.58)], 0.06, 0.05, GOLD)
    return _obj("Mesh_Chest", bm, mats)


def build_halo(mats):
    """Shards floating in an arc behind the shoulders, each with a glowing seed. Role: bone:Chest."""
    bm = bmesh.new()
    rng = random.Random(21)
    for i in range(11):
        th = math.radians(12 + 156 * i / 10)
        L = 0.30 + 0.16 * math.sin(math.pi * i / 10) + rng.uniform(-0.04, 0.04)
        p = Vector((math.cos(th) * 1.10, 0.66 + rng.uniform(-0.05, 0.05), 2.42 + math.sin(th) * 0.92))
        rock(bm, p, (0.075, 0.05, L * 0.5), 30 + i, mat=MARBLE if i % 3 else GOLD, jitter=0.15, box=0.55,
             rot=(rng.uniform(-12, 12), 90 - math.degrees(th), 0))
        if i % 2 == 0:
            orb(bm, p - Vector((math.cos(th), 0, math.sin(th))) * (L * 0.62), 0.035, seed=50 + i)
    # A thin broken gold ring joins the arc.
    ring_trim(bm, 0.0, 0.66, 2.42, 0.86, 0.72, width=0.03, thick=0.03, arc=(18, 72))
    ring_trim(bm, 0.0, 0.66, 2.42, 0.86, 0.72, width=0.03, thick=0.03, arc=(108, 162))
    return _obj("Mesh_Halo", bm, mats)


def build_head(mats):
    """Faceless crowned helm with a single burning visor slit. Role: head."""
    bm = bmesh.new()
    column(bm, 0.0, -0.04, [(2.70, 0.17, 0.19, 0, 0), (2.80, 0.21, 0.23, 0, 0), (2.94, 0.22, 0.24, 0, 0),
                            (3.04, 0.17, 0.19, 0, 0.01)], segs=12)
    rock(bm, (0.0, -0.22, 2.84), (0.17, 0.07, 0.15), 61, jitter=0.03, box=0.7)          # face mask
    glow(bm, [(-0.12, -0.295, 2.89), (0.12, -0.295, 2.89)], (0, -1, 0), width=0.03)       # visor slit
    glow(bm, [(0.0, -0.29, 2.80), (0.0, -0.29, 2.70)], (0, -1, 0), width=0.014)           # chin crack
    ring_trim(bm, 0.0, -0.04, 3.02, 0.19, 0.21, width=0.04, thick=0.04)
    for i, a in enumerate((-60, -30, 0, 30, 60)):
        ar = math.radians(a - 90)
        h = 0.30 if a == 0 else 0.20 - abs(a) * 0.001
        shard(bm, (math.cos(ar) * 0.17, -0.04 + math.sin(ar) * 0.19, 3.03), h, 0.045, (-a * 0.25 + 12, a * 0.45, 0),
              mat=GOLD)
    orb(bm, (0.0, -0.245, 3.00), 0.03, seed=66)                                            # brow gem
    return _obj("Mesh_Head", bm, mats)


def build_spine(mats):
    """Stacked stone bands with the core's glow between them. Role: spine."""
    bm = bmesh.new()
    column(bm, 0.0, 0.03, [(1.48, 0.30, 0.24, 0, 0), (1.92, 0.34, 0.27, 0, 0)], mat=BASALT)
    for z0, z1, w in ((1.50, 1.63, 0.46), (1.66, 1.78, 0.50), (1.81, 1.93, 0.54)):
        column(bm, 0.0, 0.03, [(z0, w * 0.92, w * 0.66, 0, 0), ((z0 + z1) / 2, w, w * 0.72, 0, 0),
                               (z1, w * 0.92, w * 0.66, 0, 0)], segs=12)
    for z in (1.645, 1.795):
        ring_trim(bm, 0.0, 0.03, z, 0.40, 0.30, width=0.02, thick=0.02, mat=CRACK, arc=(200, 340))
    return _obj("Mesh_Spine", bm, mats)


def build_pelvis(mats):
    bm = bmesh.new()
    column(bm, 0.0, 0.03, [(1.18, 0.42, 0.30, 0, 0), (1.34, 0.52, 0.34, 0, 0), (1.50, 0.50, 0.34, 0, 0)], segs=12)
    ring_trim(bm, 0.0, 0.03, 1.44, 0.53, 0.36, width=0.06, thick=0.05)
    for _side, s in mirror_sides():   # hip plates
        rock(bm, (s * 0.50, 0.0, 1.22), (0.12, 0.28, 0.22), 71 + int(s), jitter=0.05, box=0.75, rot=(0, s * 18, 0))
    return _obj("Mesh_Pelvis", bm, mats)


def build_faulds(mats):
    """Front stone tassets on the Cape chain, cracked at the hem."""
    bm = bmesh.new()
    cloth_panel(bm, rows=[
        (1.34, -0.38, 0.30, 0.012, 0.03),
        (1.12, -0.42, 0.27, 0.018, 0.03),
        (0.92, -0.43, 0.24, 0.020, 0.03),
        (0.74, -0.42, 0.21, 0.020, 0.03),
    ], cols=7, thick=0.05, mat_idx=MARBLE, fold_waves=0.0,
        hem_tatters=[0.0, -0.06, -0.02, -0.10, -0.02, -0.07, 0.0])
    add_polyline_trim(bm, [(-0.28, -0.42, 1.30), (0.0, -0.44, 1.31), (0.28, -0.42, 1.30)], 0.05, 0.04, GOLD)
    glow(bm, [(0.06, -0.48, 1.08), (-0.04, -0.48, 0.96), (0.03, -0.48, 0.84)], (0, -1, 0), width=0.02)
    return build_mesh_obj("Mesh_Faulds", bm, [mats[k] for k in SLOTS], smooth_angle=40.0)


def pauldron(bm, s, seed, cracked):
    c = (s * 0.86, 0.04, 2.48)
    rock(bm, c, (0.40, 0.40, 0.30), seed, jitter=0.04, box=0.72, rot=(0, s * -14, 0))
    ring_trim(bm, c[0], c[1], 2.30, 0.38, 0.38, width=0.05, thick=0.05)
    for i, a in enumerate((-30, 10, 50)):
        shard(bm, (c[0] + s * 0.10, c[1] - 0.12 + i * 0.12, 2.70), 0.24 - i * 0.04, 0.06,
              (a * 0.3, s * (30 + i * 8), 0), mat=GOLD if i == 1 else MARBLE)
    if cracked:
        glow(bm, [(c[0] - s * 0.10, -0.33, 2.60), (c[0] + s * 0.05, -0.34, 2.48), (c[0] - s * 0.04, -0.33, 2.36)],
             (0, -1, 0), width=0.03)


def build_arm_intact(mats, side, s):
    """The right arm: whole, with a gauntleted fist."""
    out = {}
    bm = bmesh.new()
    pauldron(bm, s, 81, cracked=False)
    column(bm, s * 0.86, 0.05, [(2.30, 0.21, 0.21, 0, 0), (2.05, 0.23, 0.22, s * 0.03, 0),
                                (1.86, 0.19, 0.19, s * 0.06, 0.01)])
    out[f"UpperArm_{side}"] = (_obj(f"Mesh_UpperArm_{side}", bm, mats), f"upperarm_{side.lower()}")

    bm = bmesh.new()
    column(bm, s * 0.92, 0.06, [(1.86, 0.20, 0.20, 0, 0), (1.62, 0.25, 0.24, s * 0.02, -0.03),
                                (1.36, 0.28, 0.26, s * 0.05, -0.08), (1.28, 0.24, 0.22, s * 0.06, -0.10)])
    for z in (1.70, 1.42):
        ring_trim(bm, s * (0.93 + (1.86 - z) * 0.08), 0.06 - (1.86 - z) * 0.17, z, 0.25 + (1.86 - z) * 0.1,
                  0.24 + (1.86 - z) * 0.08, width=0.04, thick=0.035)
    glow(bm, [(s * 0.88, -0.22, 1.60), (s * 0.95, -0.25, 1.50), (s * 0.90, -0.27, 1.40)], (0, -1, 0), width=0.022)
    out[f"Forearm_{side}"] = (_obj(f"Mesh_Forearm_{side}", bm, mats), f"forearm_{side.lower()}")

    bm = bmesh.new()
    hc = (s * 0.99, -0.10, 1.08)
    rock(bm, hc, (0.27, 0.27, 0.24), 91, jitter=0.05, box=0.55)
    for i, dx in enumerate((-0.15, -0.05, 0.05, 0.15)):
        rock(bm, (hc[0] + dx, -0.34, 1.00 + 0.02 * (1 - abs(i - 1.5))), (0.06, 0.08, 0.08), 92 + i,
             jitter=0.10, box=0.5, mat=GOLD if i in (1, 2) else MARBLE)
    rock(bm, (hc[0] - s * 0.22, -0.24, 1.14), (0.08, 0.11, 0.10), 97, jitter=0.10)
    out[f"Hand_{side}"] = (_obj(f"Mesh_Hand_{side}", bm, mats), f"hand_{side.lower()}")
    return out


def build_arm_shattered(mats, side, s):
    """The left arm: the forearm hangs in floating fragments around a glowing tendon of core."""
    out = {}
    bm = bmesh.new()
    pauldron(bm, s, 101, cracked=True)
    column(bm, s * 0.86, 0.05, [(2.30, 0.21, 0.21, 0, 0), (2.05, 0.23, 0.22, s * 0.03, 0),
                                (1.90, 0.18, 0.18, s * 0.05, 0.01)])
    rock(bm, (s * 0.92, 0.06, 1.88), (0.10, 0.10, 0.10), 104, mat=BASALT, jitter=0.04, box=0.0)
    out[f"UpperArm_{side}"] = (_obj(f"Mesh_UpperArm_{side}", bm, mats), f"upperarm_{side.lower()}")

    bm = bmesh.new()
    # Glowing tendon along the bone, fragments drifting around it.
    column(bm, s * 0.92, 0.06, [(1.86, 0.055, 0.055, 0, 0), (1.56, 0.07, 0.07, s * 0.03, -0.05),
                                (1.28, 0.055, 0.055, s * 0.06, -0.10)], mat=CORE, segs=8)
    rng = random.Random(111)
    for i in range(7):
        t = (i + 0.5) / 7
        z = 1.84 - t * 0.56
        a = math.tau * i / 7 * 2.3
        c = (s * (0.92 + t * 0.06) + math.cos(a) * 0.17, 0.06 - t * 0.16 + math.sin(a) * 0.17, z)
        rock(bm, c, (0.10, 0.08, 0.12), 112 + i, jitter=0.2, box=0.5,
             rot=(rng.uniform(-30, 30), rng.uniform(-30, 30), math.degrees(a)))
        if i % 2:
            glow(bm, [(c[0], c[1] - 0.085, c[2] + 0.05), (c[0] + 0.03, c[1] - 0.085, c[2] - 0.05)], (0, -1, 0),
                 width=0.018)
    out[f"Forearm_{side}"] = (_obj(f"Mesh_Forearm_{side}", bm, mats), f"forearm_{side.lower()}")

    bm = bmesh.new()
    hc = (s * 0.99, -0.10, 1.12)
    rock(bm, hc, (0.15, 0.16, 0.12), 121, jitter=0.12, box=0.4)
    orb(bm, (hc[0], -0.22, 1.10), 0.07, seed=122)
    for i, (dx, tilt) in enumerate(((-0.12, -14), (-0.04, -4), (0.04, 6), (0.12, 16))):
        shard(bm, (hc[0] + dx, -0.14, 1.04), 0.34 - abs(dx) * 0.6, 0.05, (160, tilt, 0),
              mat=MARBLE if i % 2 else MARBLE_DARK)
    out[f"Hand_{side}"] = (_obj(f"Mesh_Hand_{side}", bm, mats), f"hand_{side.lower()}")
    return out


def build_leg(mats, side, s):
    out = {}
    sd = int(s)
    bm = bmesh.new()
    column(bm, s * 0.33, 0.0, [(1.30, 0.25, 0.25, 0, 0), (1.04, 0.27, 0.26, s * 0.02, -0.01),
                               (0.76, 0.21, 0.21, s * 0.03, -0.02)])
    ring_trim(bm, s * 0.355, -0.02, 0.80, 0.23, 0.23, width=0.05, thick=0.05)
    out[f"Thigh_{side}"] = (_obj(f"Mesh_Thigh_{side}", bm, mats), f"thigh_{side.lower()}")

    bm = bmesh.new()
    column(bm, s * 0.37, 0.0, [(0.74, 0.21, 0.21, 0, -0.02), (0.50, 0.25, 0.25, 0, 0), (0.20, 0.19, 0.20, s * 0.01, 0.03)])
    rock(bm, (s * 0.36, -0.22, 0.70), (0.16, 0.10, 0.14), 131 + sd, jitter=0.05, box=0.7, mat=GOLD)   # knee guard
    glow(bm, [(s * 0.32, -0.255, 0.52), (s * 0.40, -0.25, 0.42), (s * 0.34, -0.24, 0.30)], (0, -1, 0), width=0.022)
    out[f"Shin_{side}"] = (_obj(f"Mesh_Shin_{side}", bm, mats), f"shin_{side.lower()}")

    bm = bmesh.new()
    rock(bm, (s * 0.38, -0.08, 0.10), (0.27, 0.36, 0.12), 141 + sd, jitter=0.04, box=0.8, floor=0.0)  # plinth sole
    rock(bm, (s * 0.38, -0.02, 0.22), (0.22, 0.24, 0.08), 143 + sd, jitter=0.04, box=0.8, mat=MARBLE_DARK)
    out[f"Foot_{side}"] = (_obj(f"Mesh_Foot_{side}", bm, mats), f"foot_{side.lower()}")
    return out


def build(kit, mats):
    parts = {
        "Chest": (build_chest(mats), "chest"),
        "Halo": (build_halo(mats), "bone:Chest"),
        "Head": (build_head(mats), "head"),
        "Spine": (build_spine(mats), "spine"),
        "Pelvis": (build_pelvis(mats), "pelvis"),
        "Faulds": (build_faulds(mats), "cape"),
    }
    for side, s in mirror_sides():
        parts.update(build_arm_intact(mats, side, s) if side == "R" else build_arm_shattered(mats, side, s))
        parts.update(build_leg(mats, side, s))
    return {"parts": parts, "props": []}


# ---------------------------------------------------------------------------
# Animations: slow, colossal, deliberate. +X = toward the front on every bone.
# The client times each signature clip so its midpoint lands on the server's detonation.
# ---------------------------------------------------------------------------

def _stance(b=0.0):
    return ({"Spine": (3 + b, 0, 0), "Chest": (2 + b, 0, 0), "Head": (-4 - b, 0, 0),
             "UpperArm_L": (2 - 2 * b, 0, 10 + 2 * b), "Forearm_L": (14 + 4 * b, 0, 0),
             "UpperArm_R": (2 - 2 * b, 0, -10 - 2 * b), "Forearm_R": (10 + 3 * b, 0, 0),
             "Thigh_L": (6, 0, 3), "Shin_L": (-10, 0, 0), "Foot_L": (4, 0, 0),
             "Thigh_R": (6, 0, -3), "Shin_R": (-10, 0, 0), "Foot_R": (4, 0, 0),
             "Cape_01": (-1 - b, 0, 0), "Cape_02": (1, 0, 0), "Cape_03": (b, 0, 0)},
            {"Pelvis": (0, -0.02 - 0.02 * b, 0)})


def _m(base, rots=None, locs=None):
    r, l = dict(base[0]), dict(base[1])
    r.update(rots or {})
    l.update(locs or {})
    return r, l


def _kneel():
    return _m(_stance(), {"Spine": (34, 0, 0), "Chest": (20, 0, 0), "Head": (-6, 0, 0),
                          "Thigh_L": (88, 0, 6), "Shin_L": (-120, 0, 0), "Foot_L": (32, 0, 0),
                          "Thigh_R": (30, 0, -6), "Shin_R": (-100, 0, 0), "Foot_R": (70, 0, 0),
                          "UpperArm_L": (60, 0, 12), "Forearm_L": (30, 0, 0),
                          "UpperArm_R": (50, 0, -14), "Forearm_R": (40, 0, 0)},
              {"Pelvis": (0, -0.62, 0.10)})


def animate(P):
    P.keyframes("Idle", [(1, *_stance(0.0)), (50, *_stance(1.0)), (100, *_stance(0.0))])

    def walk(sw):
        return ({"Pelvis": (0, 4 * sw, 3 * sw), "Spine": (6, 5 * sw, 0), "Chest": (4, -6 * sw, 0), "Head": (-8, 4 * sw, 0),
                 "Thigh_L": (8 + 26 * sw, 0, 3), "Shin_L": (-12 - 36 * max(0.0, -sw), 0, 0), "Foot_L": (4, 0, 0),
                 "Thigh_R": (8 - 26 * sw, 0, -3), "Shin_R": (-12 - 36 * max(0.0, sw), 0, 0), "Foot_R": (4, 0, 0),
                 "UpperArm_L": (-16 * sw, 0, 12), "Forearm_L": (18, 0, 0),
                 "UpperArm_R": (16 * sw, 0, -12), "Forearm_R": (16, 0, 0),
                 "Cape_01": (-6 - 5 * sw, 0, 0), "Cape_02": (-3 + 5 * sw, 0, 0), "Cape_03": (-3 - 5 * sw, 0, 0)},
                {"Pelvis": (0, -0.06 + 0.05 * abs(sw), 0)})
    P.keyframes("Run", [(f, *walk(sw)) for f, sw in ((1, 1.0), (11, 0.0), (21, -1.0), (31, 0.0), (41, 1.0))])

    # Attack_Slash: the intact right fist comes down like a hammer (impact at frame 8 after the
    # wind-up, which the client starts when the hit lands).
    P.keyframes("Attack_Slash", [
        (1, *_m(_stance(), {"Spine": (-6, 14, 0), "Chest": (-4, 10, 0), "UpperArm_R": (150, 0, -10), "Forearm_R": (60, 0, 0)},
                {"Pelvis": (0, -0.02, -0.04)})),
        (8, *_m(_stance(), {"Spine": (26, -8, 0), "Chest": (16, -6, 0), "Head": (-20, 4, 0),
                            "UpperArm_R": (44, 0, -6), "Forearm_R": (8, 0, 0), "UpperArm_L": (-10, 0, 18),
                            "Thigh_L": (28, 0, 3), "Shin_L": (-36, 0, 0)},
                {"Pelvis": (0, -0.12, 0.08)})),
        (14, *_m(_stance(), {"Spine": (22, -6, 0), "Chest": (14, -4, 0), "UpperArm_R": (44, 0, -6), "Forearm_R": (10, 0, 0)},
                 {"Pelvis": (0, -0.10, 0.06)})),
        (30, *_stance()),
    ])

    P.keyframes("Hit", [
        (1, *_stance()),
        (7, *_m(_stance(), {"Spine": (-6, 4, 0), "Chest": (-6, 3, 0), "Head": (-14, -6, 0),
                            "UpperArm_L": (10, 0, 22), "UpperArm_R": (10, 0, -22)},
                {"Pelvis": (0, -0.03, -0.06)})),
        (20, *_stance()),
    ])

    # Death: the core gutters, it drops to one knee, then topples forward.
    P.keyframes("Death", [
        (1, *_stance()),
        (14, *_m(_stance(), {"Spine": (-14, 0, 0), "Chest": (-16, 0, 0), "Head": (-30, 0, 0),
                             "UpperArm_L": (30, 0, 40), "UpperArm_R": (30, 0, -40)},
                 {"Pelvis": (0, -0.04, -0.08)})),
        (32, *_kneel()),
        (56, *_m(_kneel(), {"Spine": (64, 0, 6), "Chest": (36, 0, 0), "Head": (-10, 14, 0),
                            "UpperArm_L": (110, 0, 24), "Forearm_L": (20, 0, 0),
                            "UpperArm_R": (100, 0, -30), "Forearm_R": (24, 0, 0)},
                 {"Pelvis": (0, -0.80, 0.50)})),
    ])

    # Awaken_Rise: kneeling under the altar, it rises and spreads its arms (TitanAwakened).
    P.keyframes("Awaken_Rise", [
        (1, *_kneel()),
        (24, *_m(_kneel(), {"Head": (-24, 0, 0), "Chest": (6, 0, 0)}, {"Pelvis": (0, -0.58, 0.08)})),
        (50, *_m(_stance(), {"Spine": (-8, 0, 0), "Chest": (-14, 0, 0), "Head": (-26, 0, 0),
                             "UpperArm_L": (30, 0, 64), "Forearm_L": (30, 0, 0),
                             "UpperArm_R": (30, 0, -64), "Forearm_R": (30, 0, 0)})),
        (70, *_m(_stance(), {"Spine": (-10, 0, 0), "Chest": (-16, 0, 0), "Head": (-28, 0, 0),
                             "UpperArm_L": (34, 0, 70), "Forearm_L": (34, 0, 0),
                             "UpperArm_R": (34, 0, -70), "Forearm_R": (34, 0, 0)})),
        (90, *_stance()),
    ])

    # Roar: phase transitions.
    P.keyframes("Roar", [
        (1, *_stance()),
        (16, *_m(_stance(), {"Spine": (-10, 0, 0), "Chest": (-20, 0, 0), "Head": (-34, 0, 0),
                             "UpperArm_L": (20, 0, 60), "Forearm_L": (50, 0, 0),
                             "UpperArm_R": (20, 0, -60), "Forearm_R": (50, 0, 0)},
                 {"Pelvis": (0, 0.0, -0.05)})),
        (34, *_m(_stance(), {"Spine": (-12, 2, 0), "Chest": (-22, 0, 0), "Head": (-36, 0, 0),
                             "UpperArm_L": (22, 0, 64), "Forearm_L": (54, 0, 0),
                             "UpperArm_R": (22, 0, -64), "Forearm_R": (54, 0, 0)},
                 {"Pelvis": (0, 0.0, -0.05)})),
        (54, *_stance()),
    ])

    # Titan_Stomp: right knee up high, then the foot comes down in front (impact at the midpoint).
    P.keyframes("Titan_Stomp", [
        (1, *_stance()),
        (22, *_m(_stance(), {"Spine": (-6, 0, 0), "Chest": (-6, 0, 0), "Thigh_R": (92, 0, -6), "Shin_R": (-70, 0, 0),
                             "Foot_R": (-10, 0, 0), "Thigh_L": (2, 0, 3), "Shin_L": (-6, 0, 0),
                             "UpperArm_L": (-20, 0, 30), "UpperArm_R": (-20, 0, -30)},
                 {"Pelvis": (0, 0.06, -0.04)})),
        (30, *_m(_stance(), {"Spine": (18, 0, 0), "Chest": (12, 0, 0), "Head": (-16, 0, 0),
                             "Thigh_R": (40, 0, -6), "Shin_R": (-14, 0, 0), "Foot_R": (-6, 0, 0),
                             "Thigh_L": (24, 0, 3), "Shin_L": (-40, 0, 0),
                             "UpperArm_L": (24, 0, 24), "UpperArm_R": (24, 0, -24)},
                 {"Pelvis": (0, -0.16, 0.14)})),
        (40, *_m(_stance(), {"Spine": (14, 0, 0), "Thigh_R": (36, 0, -6), "Shin_R": (-14, 0, 0),
                             "Thigh_L": (20, 0, 3), "Shin_L": (-34, 0, 0)},
                 {"Pelvis": (0, -0.14, 0.12)})),
        (60, *_stance()),
    ])

    # Shard_Volley: the shattered left arm sweeps back, then flings its fragments forward.
    P.keyframes("Shard_Volley", [
        (1, *_stance()),
        (20, *_m(_stance(), {"Spine": (-4, -22, 0), "Chest": (-6, -18, 0), "Head": (-6, 18, 0),
                             "UpperArm_L": (-40, 0, 70), "Forearm_L": (30, 0, 0)},
                 {"Pelvis": (0, -0.04, -0.06)})),
        (30, *_m(_stance(), {"Spine": (14, 20, 0), "Chest": (10, 16, 0), "Head": (-12, -10, 0),
                             "UpperArm_L": (96, 0, 8), "Forearm_L": (4, 0, 0),
                             "Thigh_L": (24, 0, 3), "Shin_L": (-30, 0, 0)},
                 {"Pelvis": (0, -0.08, 0.10)})),
        (42, *_m(_stance(), {"Spine": (10, 12, 0), "UpperArm_L": (70, 0, 12), "Forearm_L": (14, 0, 0)},
                 {"Pelvis": (0, -0.06, 0.06)})),
        (60, *_stance()),
    ])

    # Core_Pulse: arms pulled back, chest thrust out as the core flares.
    P.keyframes("Core_Pulse", [
        (1, *_stance()),
        (22, *_m(_stance(), {"Spine": (12, 0, 0), "Chest": (16, 0, 0), "Head": (6, 0, 0),
                             "UpperArm_L": (-30, 0, 30), "Forearm_L": (60, 0, 0),
                             "UpperArm_R": (-30, 0, -30), "Forearm_R": (60, 0, 0)},
                 {"Pelvis": (0, -0.10, -0.04)})),
        (30, *_m(_stance(), {"Spine": (-14, 0, 0), "Chest": (-24, 0, 0), "Head": (-24, 0, 0),
                             "UpperArm_L": (-50, 0, 46), "Forearm_L": (10, 0, 0),
                             "UpperArm_R": (-50, 0, -46), "Forearm_R": (10, 0, 0)},
                 {"Pelvis": (0, 0.02, -0.08)})),
        (40, *_m(_stance(), {"Spine": (-10, 0, 0), "Chest": (-18, 0, 0), "UpperArm_L": (-40, 0, 40),
                             "UpperArm_R": (-40, 0, -40)})),
        (60, *_stance()),
    ])

    # Shard_Rain: both arms raised to the sky, then swept down as the shards fall.
    P.keyframes("Shard_Rain", [
        (1, *_stance()),
        (24, *_m(_stance(), {"Spine": (-10, 0, 0), "Chest": (-14, 0, 0), "Head": (-34, 0, 0),
                             "UpperArm_L": (170, 0, 14), "Forearm_L": (10, 0, 0),
                             "UpperArm_R": (170, 0, -14), "Forearm_R": (10, 0, 0)},
                 {"Pelvis": (0, 0.04, -0.04)})),
        (32, *_m(_stance(), {"Spine": (10, 0, 0), "Chest": (8, 0, 0), "Head": (-10, 0, 0),
                             "UpperArm_L": (40, 0, 50), "Forearm_L": (10, 0, 0),
                             "UpperArm_R": (40, 0, -50), "Forearm_R": (10, 0, 0)},
                 {"Pelvis": (0, -0.06, 0.02)})),
        (60, *_stance()),
    ])

    # Gravity_Collapse: arms raised, then fists dragged down to the ground as it crouches.
    P.keyframes("Gravity_Collapse", [
        (1, *_stance()),
        (26, *_m(_stance(), {"Spine": (-14, 0, 0), "Chest": (-16, 0, 0), "Head": (-30, 0, 0),
                             "UpperArm_L": (160, 0, 30), "Forearm_L": (30, 0, 0),
                             "UpperArm_R": (160, 0, -30), "Forearm_R": (30, 0, 0)},
                 {"Pelvis": (0, 0.05, -0.05)})),
        (36, *_m(_stance(), {"Spine": (40, 0, 0), "Chest": (26, 0, 0), "Head": (-30, 0, 0),
                             "UpperArm_L": (70, 0, 20), "Forearm_L": (20, 0, 0),
                             "UpperArm_R": (70, 0, -20), "Forearm_R": (20, 0, 0),
                             "Thigh_L": (50, 0, 8), "Shin_L": (-78, 0, 0), "Thigh_R": (50, 0, -8), "Shin_R": (-78, 0, 0)},
                 {"Pelvis": (0, -0.40, 0.10)})),
        (50, *_m(_stance(), {"Spine": (34, 0, 0), "Chest": (22, 0, 0), "Thigh_L": (44, 0, 8), "Shin_L": (-70, 0, 0),
                             "Thigh_R": (44, 0, -8), "Shin_R": (-70, 0, 0)},
                 {"Pelvis": (0, -0.34, 0.08)})),
        (72, *_stance()),
    ])

    # Worldbreaker: alternating fists, each hit short and heavy.
    P.keyframes("Worldbreaker", [
        (1, *_stance()),
        (10, *_m(_stance(), {"Spine": (-6, 16, 0), "UpperArm_R": (150, 0, -10), "Forearm_R": (50, 0, 0)})),
        (16, *_m(_stance(), {"Spine": (24, -10, 0), "Chest": (14, -6, 0), "UpperArm_R": (50, 0, -8),
                             "UpperArm_L": (150, 0, 10), "Forearm_L": (50, 0, 0)},
                 {"Pelvis": (0, -0.12, 0.08)})),
        (24, *_m(_stance(), {"Spine": (24, 10, 0), "Chest": (14, 6, 0), "UpperArm_L": (50, 0, 8),
                             "UpperArm_R": (60, 0, -8)},
                 {"Pelvis": (0, -0.12, 0.08)})),
        (40, *_stance()),
    ])
