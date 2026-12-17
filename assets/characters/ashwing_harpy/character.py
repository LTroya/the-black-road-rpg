"""
Ashwing Harpy — common mob of the Cinderwood (levels 10-24). Elite: ../ashwing_broodmother.

Original design: a lean bird-woman that nests in the burnt canopy. Ash-grey plumage with ember
tips, wings that grow from her arms (long primaries hanging from the wrists, folded at rest),
a smooth pale face-mask with a hooked bone beak and ember eyes, a swept-back crest, a mane of
feathers round the neck, a feather cloak down the back, feathered thighs over thin scaled bird
shins and four-toed talons. Her hands end in hooked claws.

  blender -b --factory-startup --python assets/characters/_kit/build.py -- ashwing_harpy --quick
  blender -b --factory-startup --python assets/characters/_kit/build.py -- ashwing_harpy

`ashwing_broodmother` reuses everything here with another palette and SCALE.
"""

import math
import random

import bmesh
import bpy
from mathutils import Vector

from brkit import (add_leaf, add_loft, add_orb, add_rock, add_spike, basic_limbs, basic_torso, build_mesh_obj,
                   default_animations, ellipse_ring, make_material, mirror_sides)

NAME = "ashwing_harpy"
LOG_TAG = "AshwingHarpy"
ANIM_STYLE = "dual_wield"

PALETTES = {
    "ash": {
        "plume": (0.10, 0.095, 0.095), "plume_dark": (0.035, 0.032, 0.032), "skin": (0.42, 0.38, 0.37),
        "bone": (0.52, 0.47, 0.38), "scale": (0.10, 0.08, 0.06), "tip": (1.0, 0.34, 0.03), "eye": (1.0, 0.45, 0.05),
    },
    "brood": {
        "plume": (0.30, 0.035, 0.025), "plume_dark": (0.07, 0.012, 0.01), "skin": (0.34, 0.24, 0.20),
        "bone": (0.80, 0.56, 0.16), "scale": (0.12, 0.05, 0.02), "tip": (1.0, 0.72, 0.10), "eye": (1.0, 0.80, 0.20),
    },
}


def make_materials(p):
    return {
        "plume": make_material("Mat_HarpyPlume", p["plume"], roughness=0.85, sheen=0.4),
        "plume_dark": make_material("Mat_HarpyPlumeDark", p["plume_dark"], roughness=0.85, sheen=0.4),
        "skin": make_material("Mat_HarpySkin", p["skin"], roughness=0.55),
        "bone": make_material("Mat_HarpyBone", p["bone"], metallic=0.2, roughness=0.45),
        "scale": make_material("Mat_HarpyScale", p["scale"], roughness=0.6),
        "tip": make_material("Mat_HarpyTip", p["tip"], roughness=0.5, emission=p["tip"], emission_strength=1.0),
        "eye": make_material("Mat_HarpyEye", p["eye"], roughness=0.3, emission=p["eye"], emission_strength=1.6),
    }


def materials(kit):
    return make_materials(PALETTES["ash"])


SLOTS = ("plume", "plume_dark", "skin", "bone", "scale", "tip", "eye")
M_PLUME, M_PLUME_DARK, M_SKIN, M_BONE, M_SCALE, M_TIP, M_EYE = range(len(SLOTS))


def _obj(name, bm, mats, smooth=40.0):
    return build_mesh_obj(name, bm, [mats[k] for k in SLOTS], smooth_angle=smooth)


def feather(bm, base, direction, length, width, mat=M_PLUME, tip=True, face_normal=None):
    """A long feather; the last third glows like a coal (ember tip)."""
    d = Vector(direction).normalized()
    add_leaf(bm, base, d, length, width, mat=mat, droop=0.04, face_normal=face_normal)
    if tip:
        add_leaf(bm, Vector(base) + d * length * 0.62, d, length * 0.4, width * 0.8, mat=M_TIP, droop=0.02,
                 face_normal=face_normal)


# ---------------------------------------------------------------------------

def build_head(mats):
    rng = random.Random(7)
    bm = bmesh.new()
    # Dark feathered head with a pale facial disc on the front only.
    add_rock(bm, (0.0, 0.01, 1.71), (0.10, 0.115, 0.12), 4, mat=M_PLUME_DARK, jitter=0.03, box=0.0, subdiv=2)
    add_rock(bm, (0.0, -0.085, 1.70), (0.075, 0.04, 0.085), 3, mat=M_SKIN, jitter=0.0, box=0.0, subdiv=2)
    # Hooked beak: a long upper bill curling down over a short lower bill.
    add_spike(bm, (0.0, -0.11, 1.70), 0.21, 0.042, (98, 0, 0), mat=M_BONE, segments=5)
    add_spike(bm, (0.0, -0.315, 1.668), 0.06, 0.02, (165, 0, 0), mat=M_BONE, segments=5)
    add_spike(bm, (0.0, -0.11, 1.665), 0.11, 0.024, (95, 0, 0), mat=M_BONE, segments=5)
    for _side, s in mirror_sides():
        # Ember eyes in dark brow notches, slanted into a glare.
        add_rock(bm, (s * 0.04, -0.118, 1.735), (0.034, 0.012, 0.016), 5, mat=M_PLUME_DARK, jitter=0.0, box=0.0,
                 subdiv=2, rot=(0, s * -22, s * 20))
        add_rock(bm, (s * 0.04, -0.126, 1.73), (0.026, 0.01, 0.011), 6, mat=M_EYE, jitter=0.0, box=0.0, subdiv=2,
                 rot=(0, s * -22, s * 20))
    # Swept-back crest.
    for i in range(7):
        t = (i - 3) / 3.0
        feather(bm, (t * 0.05, 0.0, 1.81 - 0.02 * abs(t)), (t * 0.25, 1.0, 0.55 - 0.1 * abs(t)),
                rng.uniform(0.22, 0.32) * (1.1 - 0.3 * abs(t)), 0.035)
    # Mane round the neck.
    for i in range(14):
        a = math.tau * i / 14
        out = Vector((math.cos(a), math.sin(a), 0.0))
        feather(bm, (math.cos(a) * 0.085, math.sin(a) * 0.085, 1.60), out * 0.6 + Vector((0, 0, -1.0)),
                rng.uniform(0.12, 0.17), 0.04, mat=M_PLUME if i % 2 else M_PLUME_DARK, tip=i % 3 == 0, face_normal=out)
    return _obj("Mesh_Head", bm, mats)


def build_breast(mats):
    """Layered feathers over the chest and shoulders. Role: chest."""
    rng = random.Random(9)
    bm = bmesh.new()
    for row, (z, rx, ry) in enumerate(((1.44, 0.17, 0.12), (1.36, 0.20, 0.135), (1.28, 0.215, 0.14),
                                       (1.20, 0.205, 0.135), (1.12, 0.18, 0.125))):
        n = 12
        for i in range(n):
            a = math.tau * (i + 0.5 * (row % 2)) / n
            out = Vector((math.cos(a), math.sin(a), 0.0))
            p = Vector((math.cos(a) * rx, math.sin(a) * ry, z))
            feather(bm, p + out * 0.012, out * 0.25 + Vector((0, 0, -1.0)), rng.uniform(0.09, 0.12), 0.05,
                    mat=M_PLUME if (i + row) % 3 else M_PLUME_DARK, tip=False, face_normal=out)
    return _obj("Mesh_Breast", bm, mats)


def build_skirt(mats):
    """Feather skirt over the hips. Role: pelvis."""
    rng = random.Random(13)
    bm = bmesh.new()
    for i in range(16):
        a = math.tau * i / 16 + rng.uniform(-0.06, 0.06)
        out = Vector((math.cos(a), math.sin(a), 0.0))
        p = Vector((math.cos(a) * 0.17, math.sin(a) * 0.135, 0.97))
        feather(bm, p + out * 0.01, out * 0.3 + Vector((0, 0, -1.0)), rng.uniform(0.18, 0.26), 0.06,
                mat=M_PLUME if i % 2 else M_PLUME_DARK, tip=i % 2 == 0, face_normal=out)
    return _obj("Mesh_Skirt", bm, mats)


def build_cloak(mats):
    """Feather cloak hanging down the back (Cape chain)."""
    rng = random.Random(17)
    bm = bmesh.new()
    for row, z in enumerate((1.44, 1.22, 1.00, 0.78)):
        for i in range(7):
            x = (i - 3) * 0.06 * (1.0 + 0.25 * row)
            y = 0.15 + 0.035 * row
            feather(bm, (x, y, z), (x * 0.6, 0.12, -1.0), rng.uniform(0.30, 0.38), 0.07,
                    mat=M_PLUME if (i + row) % 2 else M_PLUME_DARK, tip=row == 3, face_normal=(0, 1, 0))
    return _obj("Mesh_Cloak", bm, mats, smooth=55.0)


def build_wing(mats, side, s):
    """Arm-wing feathers by segment: a fan hanging out and down from each arm, facing forward so the
    wing reads from the front and the isometric camera."""
    out = {}
    sl = side.lower()
    rng = random.Random(21 + int(s))
    segs = {
        # role: (start, end, count, length range)
        "upperarm": ((s * 0.23, 0.03, 1.38), (s * 0.32, 0.04, 1.09), 5, (0.20, 0.30)),
        "forearm": ((s * 0.33, 0.04, 1.08), (s * 0.38, 0.0, 0.85), 5, (0.32, 0.42)),
        "hand": ((s * 0.385, 0.0, 0.84), (s * 0.40, -0.01, 0.76), 4, (0.48, 0.62)),
    }
    for role, (a, b, n, (l0, l1)) in segs.items():
        bm = bmesh.new()
        a, b = Vector(a), Vector(b)
        for i in range(n):
            t = i / max(1, n - 1)
            p = a.lerp(b, t) + Vector((s * 0.02, 0.04, 0))
            d = Vector((s * (0.35 + 0.45 * t), 0.30, -1.0))
            feather(bm, p, d, rng.uniform(l0, l1), 0.075, mat=M_PLUME if i % 2 else M_PLUME_DARK,
                    face_normal=(s * 0.25, -1.0, 0.1))
        if role != "hand":
            # Coverts: small feathers shingled down the outside of the arm, hiding the limb.
            for i in range(4):
                p = a.lerp(b, (i + 0.3) / 4) + Vector((s * 0.05, -0.02, 0.02))
                feather(bm, p, (b - a) + Vector((s * 0.04, 0, 0)), 0.13, 0.06, mat=M_PLUME_DARK if i % 2 else M_PLUME,
                        tip=False, face_normal=(s * 1.0, -0.6, 0.0))
        if role == "hand":
            # Hooked claws on the fingers.
            for dy in (-0.03, 0.0, 0.03):
                add_spike(bm, (s * 0.40, -0.05 + dy, 0.74), 0.11, 0.013, (165, 0, 0), mat=M_BONE, segments=5)
        key = {"upperarm": "UpperArm", "forearm": "Forearm", "hand": "Hand"}[role]
        out[f"Wing{key}_{side}"] = (_obj(f"Mesh_Wing{key}_{side}", bm, mats), f"{role}_{sl}")
    return out


def build_leg(mats, side, s):
    """Feathered thigh shag, scaled shin and a four-toed talon."""
    out, sl = {}, side.lower()
    rng = random.Random(31 + int(s))
    bm = bmesh.new()
    for i in range(10):
        a = math.tau * i / 10
        o = Vector((math.cos(a), math.sin(a), 0.0))
        z = 0.70 + 0.12 * (i % 2)
        feather(bm, Vector((s * 0.15 + math.cos(a) * 0.09, math.sin(a) * 0.095, z)) + o * 0.01, o * 0.3 + Vector((0, 0, -1)),
                rng.uniform(0.16, 0.22), 0.06, mat=M_PLUME if i % 2 else M_PLUME_DARK, tip=False, face_normal=o)
    out[f"ThighShag_{side}"] = (_obj(f"Mesh_ThighShag_{side}", bm, mats), f"thigh_{sl}")

    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(s * 0.16, -0.005, 0.50, 0.045, 0.05, segs=8),
                  ellipse_ring(s * 0.168, 0.0, 0.30, 0.035, 0.038, segs=8),
                  ellipse_ring(s * 0.172, 0.006, 0.13, 0.03, 0.032, segs=8)], mat_idx=M_SCALE)
    for z in (0.44, 0.36, 0.28, 0.20):  # scale bands
        add_loft(bm, [ellipse_ring(s * 0.168, -0.002, zz, 0.042, 0.044, segs=8) for zz in (z, z - 0.025)],
                 mat_idx=M_BONE)
    out[f"Shin_{side}"] = (build_mesh_obj(f"Mesh_Shin_{side}", bm, [mats[k] for k in SLOTS]), f"shin_{sl}")

    bm = bmesh.new()
    c = Vector((s * 0.172, -0.01, 0.06))
    add_orb(bm, c, 0.03, mat=M_SCALE)
    for ang in (-28, 0, 28):
        d = Vector((math.sin(math.radians(ang)), -math.cos(math.radians(ang)), 0.0))
        add_loft(bm, [ellipse_ring(c.x + d.x * k, c.y + d.y * k, 0.035 - 0.01 * k, 0.018, 0.018, segs=6)
                      for k in (0.0, 0.12)], mat_idx=M_SCALE)
        add_spike(bm, (c.x + d.x * 0.12, c.y + d.y * 0.12, 0.03), 0.07, 0.014,
                  (90 - 15, 0, math.degrees(math.atan2(-d.x, d.y)) + 180), mat=M_BONE, segments=5)
    add_spike(bm, c + Vector((0, 0.04, -0.02)), 0.07, 0.014, (-80, 0, 0), mat=M_BONE, segments=5)
    out[f"Foot_{side}"] = (build_mesh_obj(f"Mesh_Foot_{side}", bm, [mats[k] for k in SLOTS]), f"foot_{sl}")
    return out


def build(kit, mats):
    parts = {}
    parts.update(basic_torso(mats, body_mat="plume_dark", belt_mat="bone", bulk=0.82, chest=0.85))
    limbs = basic_limbs(mats, arm_mat="plume", forearm_mat="plume", hand_mat="scale",
                        thigh_mat="plume_dark", shin_mat="scale", boot_mat="scale", bulk=0.78)
    for key in ("Shin_L", "Shin_R", "Foot_L", "Foot_R"):   # replaced by bird legs below
        bpy.data.objects.remove(limbs.pop(key)[0])
    parts.update(limbs)
    parts["Head"] = (build_head(mats), "head")
    parts["Breast"] = (build_breast(mats), "chest")
    parts["Skirt"] = (build_skirt(mats), "pelvis")
    parts["Cloak"] = (build_cloak(mats), "cape")
    for side, s in mirror_sides():
        parts.update(build_wing(mats, side, s))
        parts.update(build_leg(mats, side, s))
    return {"parts": parts, "props": []}


def animate(P):
    default_animations(P, ANIM_STYLE)
    # Cinder_Dive (the Broodmother's skill): crouch, wings flung up, a leap, then she drops
    # talons-first onto the marked circle at the clip's midpoint and rises out of the crouch.
    crouch = {"Spine": (20, 0, 0), "Chest": (10, 0, 0), "Head": (-20, 0, 0),
              "Thigh_L": (60, 0, 6), "Shin_L": (-90, 0, 0), "Foot_L": (30, 0, 0),
              "Thigh_R": (60, 0, -6), "Shin_R": (-90, 0, 0), "Foot_R": (30, 0, 0)}
    P.keyframes("Cinder_Dive", [
        (1, {}, {}),
        (12, dict(crouch, **{"UpperArm_L": (-40, 0, -60), "UpperArm_R": (-40, 0, 60), "Forearm_L": (20, 0, 0),
                             "Forearm_R": (20, 0, 0)}), {"Pelvis": (0, -0.30, 0.0)}),
        (20, {"Spine": (-10, 0, 0), "Chest": (-8, 0, 0), "Head": (-10, 0, 0),
              "UpperArm_L": (160, 0, -30), "UpperArm_R": (160, 0, 30), "Forearm_L": (10, 0, 0), "Forearm_R": (10, 0, 0),
              "Thigh_L": (20, 0, 0), "Shin_L": (-50, 0, 0), "Thigh_R": (30, 0, 0), "Shin_R": (-70, 0, 0),
              "Cape_01": (-30, 0, 0), "Cape_02": (-20, 0, 0)}, {"Pelvis": (0, 0.55, 0.25)}),
        (26, dict(crouch, **{"Spine": (34, 0, 0), "UpperArm_L": (70, 0, -70), "UpperArm_R": (70, 0, 70),
                             "Cape_01": (20, 0, 0)}), {"Pelvis": (0, -0.34, 0.55)}),
        (36, dict(crouch, **{"Spine": (28, 0, 0), "UpperArm_L": (50, 0, -60), "UpperArm_R": (50, 0, 60)}),
         {"Pelvis": (0, -0.30, 0.50)}),
        (52, {}, {}),
    ])
