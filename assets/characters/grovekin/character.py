"""
Grovekin — common monster of the first biome (ashen_road). Elite variant: ../grovekin_elite.

Original chibi forest spirit (~1.4 m with its crown): a big round stone head with two
glowing eyes and carved seams, a crown of leaves and flowers, a dark bark body with leaves
pressed onto it, a glowing seed buckle, oversized carved gauntlets (spikes on the right
one), chunky boots and a mossy vine mantle on the Cape chain.

Variants reuse this file: they set NAME / SCALE and pick another palette with
make_materials(PALETTES[...]) (see grovekin_elite/character.py).

  blender -b --factory-startup --python assets/characters/_kit/build.py -- grovekin --quick
  blender -b --factory-startup --python assets/characters/_kit/build.py -- grovekin
"""

import math
import random
from functools import partial

import bmesh
from mathutils import Euler, Matrix, Vector

from brkit import (add_glow_line, add_leaf, add_loft, add_rock, build_mesh_obj, cloth_panel, ellipse_ring, faces_of,
                   make_material, mirror_sides, scatter_leaves, scatter_moss)

NAME = "grovekin"
LOG_TAG = "Grovekin"

SLOTS = ("stone", "plate", "bark", "seam", "leaf", "leaf_light", "moss", "petal_a", "petal_b", "core", "glow")
STONE, PLATE, BARK, SEAM, LEAF, LEAF_LIGHT, MOSS, PETAL_A, PETAL_B, CORE, GLOW = range(len(SLOTS))

# key -> (base_color, make_material kwargs)
PALETTES = {
    # Forest: grey-brown stone, dark bark, fresh greens, orange/yellow flowers, lime glow.
    "normal": {
        "stone": ((0.14, 0.125, 0.10), {"roughness": 0.9}),
        "plate": ((0.085, 0.064, 0.045), {"roughness": 0.85}),
        "bark": ((0.032, 0.027, 0.022), {"roughness": 0.95}),
        "seam": ((0.012, 0.011, 0.010), {"roughness": 1.0}),
        "leaf": ((0.075, 0.24, 0.022), {"roughness": 0.75, "sheen": 0.3}),
        "leaf_light": ((0.19, 0.40, 0.04), {"roughness": 0.7, "sheen": 0.3}),
        "moss": ((0.040, 0.105, 0.018), {"roughness": 1.0, "sheen": 0.4}),
        "petal_a": ((0.78, 0.30, 0.03), {"roughness": 0.6}),
        "petal_b": ((0.78, 0.56, 0.05), {"roughness": 0.6}),
        "core": ((0.11, 0.065, 0.02), {"roughness": 0.9}),
        "glow": ((0.25, 0.80, 0.0), {"roughness": 0.4, "emission": (0.38, 1.0, 0.0), "emission_strength": 0.9}),
    },
    # Elite ("ash-blighted"): ash stone, charcoal bark with ember seams, crimson leaves,
    # violet / ash-white flowers, ember-orange glow.
    "elite": {
        "stone": ((0.15, 0.145, 0.15), {"roughness": 0.9}),
        "plate": ((0.030, 0.026, 0.028), {"roughness": 0.8, "metallic": 0.1}),
        "bark": ((0.018, 0.014, 0.014), {"roughness": 0.95}),
        "seam": ((0.06, 0.01, 0.004), {"roughness": 0.8, "emission": (1.0, 0.22, 0.02), "emission_strength": 0.9}),
        "leaf": ((0.28, 0.025, 0.018), {"roughness": 0.75, "sheen": 0.3}),
        "leaf_light": ((0.55, 0.13, 0.02), {"roughness": 0.7, "sheen": 0.3}),
        "moss": ((0.075, 0.020, 0.015), {"roughness": 1.0, "sheen": 0.4}),
        "petal_a": ((0.30, 0.05, 0.42), {"roughness": 0.6}),
        "petal_b": ((0.70, 0.68, 0.62), {"roughness": 0.6}),
        "core": ((0.05, 0.01, 0.01), {"roughness": 0.9}),
        "glow": ((0.85, 0.22, 0.0), {"roughness": 0.4, "emission": (1.0, 0.28, 0.0), "emission_strength": 1.1}),
    },
}
PALETTE = "normal"


def _rig():
    """Chibi proportions: short body, huge head, big gauntlets, stubby legs."""
    r = {
        "Root": ((0.0, 0.0, 0.0), (0.0, -0.15, 0.0), None, False, False),
        "Pelvis": ((0.0, 0.0, 0.42), (0.0, 0.0, 0.54), "Root", False, True),
        "Spine": ((0.0, 0.0, 0.54), (0.0, 0.0, 0.64), "Pelvis", True, True),
        "Chest": ((0.0, 0.0, 0.64), (0.0, 0.0, 0.80), "Spine", True, True),
        "Neck": ((0.0, 0.0, 0.80), (0.0, 0.0, 0.86), "Chest", True, True),
        "Head": ((0.0, 0.0, 0.86), (0.0, 0.0, 1.34), "Neck", True, True),
        "Socket_Head": ((0.0, 0.0, 1.30), (0.0, -0.15, 1.30), "Head", False, False),
        "Socket_Back": ((0.0, 0.20, 0.70), (0.0, 0.32, 0.70), "Chest", False, False),
        "Cape_01": ((0.0, 0.19, 0.84), (0.0, 0.23, 0.64), "Chest", False, True),
        "Cape_02": ((0.0, 0.23, 0.64), (0.0, 0.26, 0.44), "Cape_01", True, True),
        "Cape_03": ((0.0, 0.26, 0.44), (0.0, 0.28, 0.22), "Cape_02", True, True),
    }
    for side, s in mirror_sides():
        r[f"Clavicle_{side}"] = ((s * 0.05, 0.0, 0.78), (s * 0.22, 0.0, 0.78), "Chest", False, False)
        r[f"UpperArm_{side}"] = ((s * 0.22, 0.0, 0.78), (s * 0.31, 0.0, 0.58), f"Clavicle_{side}", True, True)
        r[f"Forearm_{side}"] = ((s * 0.31, 0.0, 0.58), (s * 0.37, -0.03, 0.40), f"UpperArm_{side}", True, True)
        r[f"Hand_{side}"] = ((s * 0.37, -0.03, 0.40), (s * 0.39, -0.06, 0.24), f"Forearm_{side}", True, True)
        r[f"Socket_Hand_{side}"] = ((s * 0.39, -0.06, 0.31), (s * 0.39, -0.20, 0.31), f"Hand_{side}", False, False)
        r[f"Thigh_{side}"] = ((s * 0.11, 0.0, 0.42), (s * 0.13, -0.01, 0.25), "Pelvis", False, True)
        r[f"Shin_{side}"] = ((s * 0.13, -0.01, 0.25), (s * 0.14, 0.0, 0.08), f"Thigh_{side}", True, True)
        r[f"Foot_{side}"] = ((s * 0.14, 0.0, 0.08), (s * 0.14, -0.15, 0.02), f"Shin_{side}", True, False)
    return r


RIG = _rig()
SKIN = {"torso": (0.48, 0.56, 0.60, 0.68, 0.82, 0.04), "cape": (0.82, 0.62, 0.42)}
STUDIO = {
    "views": [
        ("front", (0.0, -2.9, 0.82), (0.0, 0.0, 0.74), 54.0, None),
        ("hero_34", (-1.6, -2.35, 1.05), (0.0, 0.0, 0.72), 52.0, None),
        ("back", (0.35, 2.85, 0.92), (0.0, 0.0, 0.74), 54.0, None),
        ("iso_52", (0.0, -3.0, 3.90), (0.0, 0.0, 0.62), None, 44.0),
    ],
}


def make_materials(palette):
    return {key: make_material(f"Mat_Grovekin_{key}", color, **kw) for key, (color, kw) in palette.items()}


def materials(kit):
    return make_materials(PALETTES[PALETTE])


# ---------------------------------------------------------------------------
# Geometry
# ---------------------------------------------------------------------------

rock = partial(add_rock, mat=STONE)
seam = partial(add_glow_line, mat=SEAM, width=0.009, depth=0.03)

HEAD_C, HEAD_R = Vector((0.0, -0.02, 1.08)), (0.30, 0.27, 0.26)


def _obj(name, bm, mats, smooth=40.0):
    return build_mesh_obj(name, bm, [mats[k] for k in SLOTS], smooth_angle=smooth)


def _on_head(x, z, lift=0.0):
    """Point on the front/side surface of the head ellipsoid at (x, z), and its normal."""
    dx, dz = x - HEAD_C.x, z - HEAD_C.z
    k = max(0.0, 1.0 - (dx / HEAD_R[0]) ** 2 - (dz / HEAD_R[2]) ** 2)
    y = HEAD_C.y - HEAD_R[1] * math.sqrt(k)
    n = Vector((dx / HEAD_R[0] ** 2, (y - HEAD_C.y) / HEAD_R[1] ** 2, dz / HEAD_R[2] ** 2)).normalized()
    return Vector((x, y, z)) + n * lift, n


def flower(bm, center, normal, radius, petal_mat, petals=10):
    n = Vector(normal).normalized()
    c = Vector(center)
    u = n.cross(Vector((0.0, 0.0, 1.0)) if abs(n.z) < 0.9 else Vector((1.0, 0.0, 0.0))).normalized()
    v = n.cross(u)
    for i in range(petals):
        a = math.tau * i / petals
        d = u * math.cos(a) + v * math.sin(a)
        add_leaf(bm, c + d * radius * 0.25, d + n * 0.2, radius, radius * 0.30, mat=petal_mat, droop=0.05,
                 face_normal=n)
    add_rock(bm, c + n * 0.012, (radius * 0.42, radius * 0.42, radius * 0.42), 5, mat=CORE, jitter=0.05, box=0.0)


def build_head(mats):
    rng = random.Random(3)
    bm = bmesh.new()
    rock(bm, HEAD_C, HEAD_R, 1, jitter=0.025, box=0.12, subdiv=2)
    # Carved seams: brow line, a cheek plate and a crack running up the side.
    seam(bm, [_on_head(x, 1.15 + 0.02 * math.cos(x * 9.0), 0.004)[0] for x in (-0.24, -0.16, -0.06, 0.06, 0.16, 0.24)],
         (0, -1, 0))
    seam(bm, [_on_head(x, z, 0.004)[0] for x, z in ((0.15, 1.15), (0.20, 1.03), (0.17, 0.93))], (0.5, -0.8, 0))
    seam(bm, [_on_head(x, z, 0.004)[0] for x, z in ((-0.20, 1.15), (-0.17, 1.03), (-0.07, 0.95))], (-0.5, -0.8, 0))
    for x0, x1 in ((-0.05, -0.02), (0.09, 0.13)):
        seam(bm, [_on_head(x0, 1.15, 0.004)[0], _on_head((x0 + x1) / 2 + 0.01, 1.22, 0.004)[0],
                  _on_head(x1, 1.28, 0.004)[0]], (0, -0.6, 0.8))
    seam(bm, [_on_head(-0.27, 1.02, 0.004)[0], _on_head(-0.25, 0.95, 0.004)[0], _on_head(-0.18, 0.88, 0.004)[0]],
         (-0.9, -0.3, 0))
    # Eyes: glowing ovals hugging the curve, tilted into a slight frown, with a dark socket rim.
    for _side, s in mirror_sides():
        p, n = _on_head(s * 0.11, 1.065)
        rot = (0.0, s * -12.0, s * math.degrees(math.atan2(n.x, -n.y)))
        add_rock(bm, p + n * 0.004, (0.080, 0.026, 0.066), 7, mat=SEAM, jitter=0.0, box=0.0, rot=rot, subdiv=2)
        add_rock(bm, p + n * 0.016, (0.068, 0.022, 0.056), 8, mat=GLOW, jitter=0.0, box=0.0, rot=rot, subdiv=2)
    # Crown: moss cap, ring of leaves, a top tuft and flowers.
    add_rock(bm, (0.0, 0.0, 1.29), (0.25, 0.23, 0.08), 9, mat=MOSS, jitter=0.12, box=0.0)
    scatter_moss(bm, rng, (0.0, 0.0, 1.29), (0.25, 0.23, 0.08), 14, size=(0.03, 0.06), min_up=0.3, mat=MOSS)
    # Three rings of broad leaves, each one steeper and smaller, make a bushy dome.
    # Leaves face outward (not up), so the crown reads from the front as well as from above.
    for ring, (count, rad, z, up, size) in enumerate(((16, 0.21, 1.24, (0.35, 0.8), (0.17, 0.23)),
                                                     (12, 0.14, 1.31, (1.0, 1.6), (0.16, 0.22)),
                                                     (7, 0.06, 1.36, (2.2, 3.2), (0.13, 0.18)))):
        for i in range(count):
            a = math.tau * (i + 0.5 * ring) / count + rng.uniform(-0.12, 0.12)
            out = Vector((math.cos(a), math.sin(a), 0.0))
            d = out + Vector((0.0, 0.0, rng.uniform(*up)))
            L = rng.uniform(*size)
            add_leaf(bm, (math.cos(a) * rad, math.sin(a) * rad * 0.9, z), d, L, L * 0.36,
                     mat=LEAF if (i + ring) % 3 else LEAF_LIGHT, droop=0.12, face_normal=out - d.normalized() * 0.3)
    flower(bm, (0.17, -0.13, 1.33), (0.45, -0.55, 0.75), 0.11, PETAL_A, petals=12)
    flower(bm, (-0.19, -0.10, 1.32), (-0.5, -0.5, 0.75), 0.10, PETAL_A, petals=12)
    flower(bm, (0.01, -0.19, 1.31), (0.05, -0.75, 0.65), 0.07, PETAL_B, petals=10)
    flower(bm, (-0.10, 0.17, 1.36), (-0.2, 0.6, 0.8), 0.07, PETAL_B, petals=10)
    flower(bm, (0.20, 0.10, 1.33), (0.6, 0.3, 0.75), 0.06, PETAL_B, petals=9)
    return _obj("Mesh_Head", bm, mats)


def _body_profile():
    # (z, rx, ry)
    return [(0.40, 0.17, 0.15), (0.48, 0.20, 0.17), (0.58, 0.22, 0.18), (0.68, 0.235, 0.19),
            (0.76, 0.23, 0.185), (0.82, 0.17, 0.15), (0.87, 0.09, 0.09)]


def build_torso(mats):
    rng = random.Random(11)
    bm = bmesh.new()
    prof = _body_profile()
    add_loft(bm, [ellipse_ring(0.0, 0.0, z, rx, ry, segs=16, front_bulge=0.012) for z, rx, ry in prof], mat_idx=BARK)

    def surf(a, z):
        for (z0, rx0, ry0), (z1, rx1, ry1) in zip(prof, prof[1:]):
            if z0 <= z <= z1:
                t = (z - z0) / (z1 - z0)
                rx, ry = rx0 + (rx1 - rx0) * t, ry0 + (ry1 - ry0) * t
                return Vector((math.cos(a) * rx, math.sin(a) * ry, z)), Vector((math.cos(a), math.sin(a), 0.0))
        raise ValueError(z)

    # Bark ridges (vertical seams that wander a little).
    for i in range(10):
        a0 = math.tau * i / 10 + 0.2
        pts = [surf(a0 + 0.08 * math.sin(z * 30 + i), z)[0] for z in (0.50, 0.58, 0.66, 0.74, 0.79)]
        seam(bm, pts, surf(a0, 0.65)[1])
    # Leaves pressed onto the chest and belly, plus a few on the back.
    for k in range(3):  # vines wrapping the body
        a0, z0 = -2.6 + 1.5 * k, 0.52 + 0.05 * k
        pts = [surf(a0 + 0.35 * j, min(0.80, z0 + 0.045 * j + 0.02 * math.sin(j * 1.7))) for j in range(7)]
        add_glow_line(bm, [p + n * 0.01 for p, n in pts], pts[3][1], width=0.022, depth=0.03, mat=LEAF)
    for _ in range(9):
        a = rng.uniform(-math.pi, 0.0) if rng.random() < 0.75 else rng.uniform(0.0, math.pi)
        z = rng.uniform(0.56, 0.80)
        p, n = surf(a, z)
        t = Vector((-math.sin(a), math.cos(a), 0.0)) * rng.uniform(-0.8, 0.8) + Vector((0, 0, -1.0))
        L = rng.uniform(0.09, 0.14)
        add_leaf(bm, p + n * 0.008 + Vector((0, 0, L * 0.4)), t, L, L * 0.42, mat=LEAF if rng.random() < 0.7 else LEAF_LIGHT,
                 droop=0.0, face_normal=n)
    scatter_moss(bm, rng, (0.0, 0.0, 0.80), (0.21, 0.17, 0.05), 12, size=(0.025, 0.045), min_up=0.0, mat=MOSS)
    return _obj("Mesh_Torso", bm, mats, smooth=50.0)


def build_belt(mats):
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, 0.0, z, 0.214, 0.183, segs=16, front_bulge=0.012) for z in (0.455, 0.515)],
             mat_idx=PLATE)
    add_rock(bm, (0.0, -0.200, 0.485), (0.075, 0.030, 0.075), 21, mat=PLATE, jitter=0.03, box=0.15, rot=(90, 0, 0))
    add_rock(bm, (0.0, -0.226, 0.485), (0.046, 0.012, 0.046), 22, mat=GLOW, jitter=0.0, box=0.0)
    for _side, s in mirror_sides():
        add_rock(bm, (s * 0.017, -0.240, 0.488), (0.011, 0.006, 0.011), 23, mat=SEAM, jitter=0.0, box=0.0)
    # Leaf skirt hanging from the belt.
    rng = random.Random(24)
    for i in range(14):
        a = math.tau * i / 14 + rng.uniform(-0.1, 0.1)
        n = Vector((math.cos(a), math.sin(a), 0.0))
        p = Vector((math.cos(a) * 0.21, math.sin(a) * 0.18, 0.46))
        add_leaf(bm, p + n * 0.012, Vector((0, 0, -1.0)) + n * 0.25, rng.uniform(0.10, 0.14), 0.05,
                 mat=LEAF if i % 3 else LEAF_LIGHT, droop=0.0, face_normal=n)
    return _obj("Mesh_Belt", bm, mats)


def build_mantle(mats):
    """Mossy vine mantle from the back of the shoulders (Cape chain)."""
    bm = bmesh.new()
    cloth_panel(bm, rows=[
        (0.84, 0.150, 0.13, 0.008, 0.02),
        (0.66, 0.200, 0.17, 0.016, 0.03),
        (0.46, 0.225, 0.18, 0.022, 0.03),
        (0.26, 0.240, 0.17, 0.026, 0.03),
    ], cols=11, thick=0.018, mat_idx=MOSS, fold_waves=3.0,
        hem_tatters=[0.02, -0.08, 0.03, -0.12, 0.0, -0.06, 0.04, -0.13, 0.01, -0.07, 0.03])
    rng = random.Random(31)
    for _ in range(10):
        x, z = rng.uniform(-0.15, 0.15), rng.uniform(0.40, 0.80)
        add_leaf(bm, (x, 0.24, z), (x * 0.5, 0.15, -1.0), rng.uniform(0.08, 0.12), 0.04,
                 mat=LEAF if rng.random() < 0.6 else LEAF_LIGHT, droop=0.0, face_normal=(0, 1, 0))
    return _obj("Mesh_Mantle", bm, mats, smooth=55.0)


def _limb(bm, a, b, r0, r1, mat):
    a, b = Vector(a), Vector(b)
    axis = (b - a).normalized()
    u = axis.cross(Vector((0.0, 1.0, 0.0))).normalized()
    v = axis.cross(u)
    rings = []
    for c, r in ((a, r0), (b, r1)):
        rings.append([tuple(c + (u * math.cos(t) + v * math.sin(t)) * r)
                      for t in (math.tau * i / 10 for i in range(10))])
    add_loft(bm, rings, mat_idx=mat)


def build_arm(mats, side, s):
    out = {}
    sd = int(s)
    bm = bmesh.new()
    _limb(bm, (s * 0.21, 0.0, 0.79), (s * 0.31, 0.0, 0.57), 0.068, 0.058, BARK)
    add_rock(bm, (s * 0.25, 0.0, 0.80), (0.12, 0.12, 0.07), 41 + sd, mat=PLATE, jitter=0.05, box=0.5, rot=(0, s * 24, 0))
    seam(bm, [(s * 0.17, -0.10, 0.84), (s * 0.30, -0.10, 0.79), (s * 0.35, -0.08, 0.74)], (0, -1, 0.4))
    out[f"UpperArm_{side}"] = (_obj(f"Mesh_UpperArm_{side}", bm, mats), f"upperarm_{side.lower()}")

    bm = bmesh.new()
    gc = Vector((s * 0.345, -0.015, 0.47))
    add_rock(bm, gc, (0.118, 0.118, 0.125), 43 + sd, mat=PLATE, jitter=0.04, box=0.55)
    add_rock(bm, gc + Vector((0, 0, 0.11)), (0.13, 0.13, 0.03), 45 + sd, mat=SEAM, jitter=0.02, box=0.4)  # cuff rim
    seam(bm, [gc + Vector((s * 0.03, -0.112, 0.06)), gc + Vector((-s * 0.02, -0.112, -0.01)),
              gc + Vector((s * 0.02, -0.112, -0.08))], (0, -1, 0))
    if s < 0:  # spiked right gauntlet
        for i, (dy, dz) in enumerate(((-0.05, 0.05), (0.04, 0.03), (-0.01, -0.05))):
            base = gc + Vector((s * 0.10, dy, dz))
            mtx = (Matrix.Translation(base) @ Euler((0.0, math.radians(-90 * s), 0.0), 'XYZ').to_matrix().to_4x4()
                   @ Matrix.Translation((0.0, 0.0, 0.045)))
            res = bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=True, segments=6, radius1=0.028, radius2=0.0,
                                        depth=0.09 + 0.02 * (i == 0), matrix=mtx)
            for f in faces_of(res["verts"]):
                f.material_index = STONE
    out[f"Forearm_{side}"] = (_obj(f"Mesh_Forearm_{side}", bm, mats), f"forearm_{side.lower()}")

    bm = bmesh.new()
    hc = Vector((s * 0.385, -0.05, 0.30))
    add_rock(bm, hc, (0.085, 0.09, 0.075), 47 + sd, mat=PLATE, jitter=0.05, box=0.45)
    for i, dx in enumerate((-0.05, 0.0, 0.05)):
        add_rock(bm, hc + Vector((dx, -0.075, -0.045)), (0.026, 0.04, 0.04), 49 + i + 3 * sd, mat=PLATE, jitter=0.08,
                 box=0.3)
    add_rock(bm, hc + Vector((-s * 0.075, -0.06, 0.01)), (0.028, 0.035, 0.04), 55 + sd, mat=PLATE, jitter=0.08)
    out[f"Hand_{side}"] = (_obj(f"Mesh_Hand_{side}", bm, mats), f"hand_{side.lower()}")
    return out


def build_leg(mats, side, s):
    out = {}
    sd = int(s)
    bm = bmesh.new()
    _limb(bm, (s * 0.11, 0.0, 0.45), (s * 0.13, -0.01, 0.24), 0.088, 0.078, BARK)
    out[f"Thigh_{side}"] = (_obj(f"Mesh_Thigh_{side}", bm, mats), f"thigh_{side.lower()}")

    bm = bmesh.new()
    _limb(bm, (s * 0.13, -0.01, 0.26), (s * 0.14, 0.0, 0.10), 0.078, 0.074, BARK)
    add_loft(bm, [ellipse_ring(s * 0.14, -0.01, z, 0.098, 0.105, segs=12) for z in (0.11, 0.17)], mat_idx=PLATE)
    out[f"Shin_{side}"] = (_obj(f"Mesh_Shin_{side}", bm, mats), f"shin_{side.lower()}")

    bm = bmesh.new()
    add_rock(bm, (s * 0.145, -0.04, 0.065), (0.115, 0.155, 0.075), 61 + sd, mat=PLATE, jitter=0.05, box=0.55, floor=0.0)
    out[f"Foot_{side}"] = (_obj(f"Mesh_Foot_{side}", bm, mats), f"foot_{side.lower()}")
    return out


def build(kit, mats):
    parts = {
        "Head": (build_head(mats), "head"),
        "Torso": (build_torso(mats), "torso"),
        "Belt": (build_belt(mats), "pelvis"),
        "Mantle": (build_mantle(mats), "cape"),
    }
    for side, s in mirror_sides():
        parts.update(build_arm(mats, side, s))
        parts.update(build_leg(mats, side, s))
    return {"parts": parts, "props": []}


# ---------------------------------------------------------------------------
# Animations: bouncy, waddling, punchy. +X = toward the front on every bone.
# ---------------------------------------------------------------------------

def _stance(b=0.0):
    return ({"Spine": (2 + b, 0, 0), "Chest": (2 + b, 0, 0), "Head": (-3 - 2 * b, 0, 0),
             "UpperArm_L": (2 - 2 * b, 0, 10 + 2 * b), "Forearm_L": (16 + 3 * b, 0, 0),
             "UpperArm_R": (2 - 2 * b, 0, -10 - 2 * b), "Forearm_R": (16 + 3 * b, 0, 0),
             "Thigh_L": (6, 0, 3), "Shin_L": (-10, 0, 0), "Foot_L": (4, 0, 0),
             "Thigh_R": (6, 0, -3), "Shin_R": (-10, 0, 0), "Foot_R": (4, 0, 0),
             "Cape_01": (-3 - b, 0, 0), "Cape_02": (-1 - b, 0, 0), "Cape_03": (-1 - b, 0, 0)},
            {"Pelvis": (0, -0.008 - 0.012 * b, 0)})


def _merge(base, rots=None, locs=None):
    r, l = dict(base[0]), dict(base[1])
    r.update(rots or {})
    l.update(locs or {})
    return r, l


def animate(P):
    P.keyframes("Idle", [(1, *_stance(0.0)), (30, *_stance(1.0)), (60, *_stance(0.0))])

    def run(sw):
        return ({"Pelvis": (0, 8 * sw, 6 * sw), "Spine": (8, -4 * sw, 0), "Chest": (4, -6 * sw, 0), "Head": (-8, 4 * sw, -4 * sw),
                 "Thigh_L": (36 * sw, 0, 3), "Shin_L": (-14 - 40 * max(0.0, -sw), 0, 0), "Foot_L": (6, 0, 0),
                 "Thigh_R": (-36 * sw, 0, -3), "Shin_R": (-14 - 40 * max(0.0, sw), 0, 0), "Foot_R": (6, 0, 0),
                 "UpperArm_L": (-34 * sw, 0, 14), "Forearm_L": (30, 0, 0),
                 "UpperArm_R": (34 * sw, 0, -14), "Forearm_R": (30, 0, 0),
                 "Cape_01": (-14 - 4 * abs(sw), 0, 0), "Cape_02": (-8 + 5 * sw, 0, 0), "Cape_03": (-6 - 6 * sw, 0, 0)},
                {"Pelvis": (0, -0.03 + 0.04 * abs(sw), 0)})
    P.keyframes("Run", [(f, *run(sw)) for f, sw in ((1, 1.0), (6, 0.0), (11, -1.0), (16, 0.0), (21, 1.0))])

    # Attack_Slash: right gauntlet haymaker.
    P.keyframes("Attack_Slash", [
        (1, *_stance()),
        (8, *_merge(_stance(), {"Spine": (0, 24, 0), "Chest": (-2, 20, 0), "Head": (-4, -22, 0),
                                "UpperArm_R": (-30, 0, -34), "Forearm_R": (80, 0, 0), "UpperArm_L": (20, 0, 18),
                                "Thigh_R": (14, 0, -3), "Shin_R": (-22, 0, 0)},
                    {"Pelvis": (0, -0.02, -0.02)})),
        (13, *_merge(_stance(), {"Spine": (12, -24, 0), "Chest": (8, -22, 0), "Head": (-10, 18, 0),
                                 "UpperArm_R": (88, 0, -12), "Forearm_R": (8, 0, 0),
                                 "UpperArm_L": (-20, 0, 18), "Forearm_L": (30, 0, 0),
                                 "Thigh_L": (24, 0, 3), "Shin_L": (-24, 0, 0), "Thigh_R": (-10, 0, -3)},
                     {"Pelvis": (0, -0.03, 0.05)})),
        (17, *_merge(_stance(), {"Spine": (10, -20, 0), "Chest": (6, -18, 0), "Head": (-8, 16, 0),
                                 "UpperArm_R": (84, 0, -12), "Forearm_R": (12, 0, 0)},
                     {"Pelvis": (0, -0.03, 0.04)})),
        (26, *_stance()),
    ])

    P.keyframes("Hit", [
        (1, *_stance()),
        (5, *_merge(_stance(), {"Spine": (-10, 6, 0), "Chest": (-8, 0, 0), "Head": (-16, -10, 6),
                                "UpperArm_L": (20, 0, 24), "UpperArm_R": (20, 0, -24)},
                    {"Pelvis": (0, -0.01, -0.04)})),
        (14, *_stance()),
    ])

    # Death: knees buckle, falls on its back, the big head rolls to one side.
    P.keyframes("Death", [
        (1, *_stance()),
        (9, *_merge(_stance(), {"Spine": (-14, 0, 0), "Chest": (-10, 0, 0), "Head": (-18, 0, 0),
                                "Thigh_L": (40, 0, 6), "Shin_L": (-70, 0, 0), "Thigh_R": (36, 0, -6), "Shin_R": (-64, 0, 0),
                                "UpperArm_L": (30, 0, 30), "UpperArm_R": (30, 0, -30)},
                    {"Pelvis": (0, -0.14, -0.04)})),
        (22, *_merge(_stance(), {"Spine": (-48, 0, 0), "Chest": (-22, 0, 0), "Head": (-24, 0, 28),
                                 "Thigh_L": (66, 0, 14), "Shin_L": (-40, 0, 0), "Thigh_R": (58, 0, -14), "Shin_R": (-34, 0, 0),
                                 "UpperArm_L": (40, 0, 60), "Forearm_L": (10, 0, 0),
                                 "UpperArm_R": (40, 0, -60), "Forearm_R": (10, 0, 0), "Cape_01": (20, 0, 0)},
                     {"Pelvis": (0, -0.27, -0.10)})),
    ])
