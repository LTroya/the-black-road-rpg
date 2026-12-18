"""
Cinderling — common mob of the Cinderwood (levels 10-24).

Original design: a coal that crawled out of the burnt forest floor. A lumpy charcoal skull with
two stubby ash horns, ember eyes and a jagged glowing mouth, a crest of flame tongues on top, a
small hunched coal body split by glowing cracks around a hot ember heart, long thin arms ending
in oversized black claws, and stubby legs on cinder feet. ~1.4 m with its flames.

Rig and animations (bouncy chibi waddle, claw haymaker) come from ../grovekin: same proportions.

  blender -b --factory-startup --python assets/characters/_kit/build.py -- cinderling --quick
  blender -b --factory-startup --python assets/characters/_kit/build.py -- cinderling
"""

import importlib.util
import math
import os
import random
from functools import partial

import bmesh
from mathutils import Vector

from brkit import (add_glow_line, add_leaf, add_loft, add_orb, add_rock, add_spike, build_mesh_obj, ellipse_ring,
                   make_material, mirror_sides)

_base_path = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "grovekin", "character.py")
_spec = importlib.util.spec_from_file_location("character_grovekin_rig", _base_path)
grovekin = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(grovekin)

NAME = "cinderling"
LOG_TAG = "Cinderling"
RIG, SKIN, STUDIO = grovekin.RIG, grovekin.SKIN, grovekin.STUDIO
animate = grovekin.animate

SLOTS = ("coal", "coal_light", "ash", "crack", "flame", "flame_tip", "eye", "claw")
M_COAL, M_COAL_LIGHT, M_ASH, M_CRACK, M_FLAME, M_FLAME_TIP, M_EYE, M_CLAW = range(len(SLOTS))


def materials(kit):
    return {
        "coal": make_material("Mat_CinderCoal", (0.025, 0.022, 0.022), roughness=0.85),
        "coal_light": make_material("Mat_CinderCoalLight", (0.07, 0.06, 0.058), roughness=0.8),
        "ash": make_material("Mat_CinderAsh", (0.30, 0.28, 0.27), roughness=0.95),
        "crack": make_material("Mat_CinderCrack", (0.5, 0.1, 0.0), roughness=0.6,
                               emission=(1.0, 0.28, 0.02), emission_strength=1.3),
        "flame": make_material("Mat_CinderFlame", (0.9, 0.3, 0.02), roughness=0.5,
                               emission=(1.0, 0.26, 0.01), emission_strength=0.9),
        "flame_tip": make_material("Mat_CinderFlameTip", (1.0, 0.62, 0.1), roughness=0.5,
                                   emission=(1.0, 0.55, 0.04), emission_strength=1.1),
        "eye": make_material("Mat_CinderEye", (1.0, 0.5, 0.1), roughness=0.3,
                             emission=(1.0, 0.42, 0.03), emission_strength=1.6),
        "claw": make_material("Mat_CinderClaw", (0.012, 0.010, 0.010), metallic=0.3, roughness=0.4),
    }


coal = partial(add_rock, mat=M_COAL)
crack = partial(add_glow_line, mat=M_CRACK, width=0.012, depth=0.03)


def _obj(name, bm, mats, smooth=34.0):
    return build_mesh_obj(name, bm, [mats[k] for k in SLOTS], smooth_angle=smooth)


HEAD_C, HEAD_R = Vector((0.0, -0.05, 1.03)), (0.22, 0.20, 0.19)


def _on_head(x, z, lift=0.004):
    dx, dz = x - HEAD_C.x, z - HEAD_C.z
    k = max(0.0, 1.0 - (dx / HEAD_R[0]) ** 2 - (dz / HEAD_R[2]) ** 2)
    y = HEAD_C.y - HEAD_R[1] * math.sqrt(k)
    n = Vector((dx / HEAD_R[0] ** 2, (y - HEAD_C.y) / HEAD_R[1] ** 2, dz / HEAD_R[2] ** 2)).normalized()
    return Vector((x, y, z)) + n * lift, n


def flame_tongue(bm, base, direction, length, width):
    """Two stacked leaves: an orange flame with a yellow core in front of it."""
    d = Vector(direction).normalized()
    add_leaf(bm, base, d, length, width, mat=M_FLAME, droop=-0.08)
    add_leaf(bm, Vector(base) + Vector((0.0, -0.012, 0.01)), d, length * 0.6, width * 0.55, mat=M_FLAME_TIP, droop=-0.05)


def build_head(mats):
    rng = random.Random(5)
    bm = bmesh.new()
    coal(bm, HEAD_C, HEAD_R, 3, jitter=0.07, box=0.35, subdiv=2)
    # Brow ridge: a heavier lump over the eyes.
    coal(bm, HEAD_C + Vector((0.0, -0.13, 0.07)), (0.19, 0.07, 0.05), 4, jitter=0.1, box=0.3, mat=M_COAL_LIGHT)
    for _side, s in mirror_sides():
        # Narrow slanted ember eyes under the brow.
        p, n = _on_head(s * 0.085, 1.03)
        add_rock(bm, p + n * 0.006, (0.05, 0.02, 0.02), 6, mat=M_EYE, jitter=0.0, box=0.0, subdiv=2,
                 rot=(0.0, s * 22.0, s * math.degrees(math.atan2(n.x, -n.y))))
        # Ash horns sweeping out and back from the temples.
        add_spike(bm, (s * 0.16, -0.02, 1.12), 0.24, 0.05, (-35, s * 55, 0), mat=M_ASH, segments=6)
    # Jagged mouth: a glowing zigzag across the lower face.
    crack(bm, [_on_head(x, 0.935 + (0.018 if i % 2 else 0.0))[0] for i, x in
               enumerate((-0.11, -0.07, -0.035, 0.0, 0.035, 0.07, 0.11))], (0, -1, 0), width=0.022)
    # Cracks wandering over the skull.
    for x0 in (-0.16, 0.03, 0.17):
        crack(bm, [_on_head(x0 + 0.03 * math.sin(i * 2.1), 1.08 + 0.04 * i)[0] for i in range(4)], (0, -0.7, 0.7))
    # Flame crest: tongues fanning up and back from the crown.
    for i in range(9):
        t = (i - 4) / 4.0
        base = (t * 0.13, 0.02 + 0.06 * abs(t), 1.17 - 0.03 * abs(t))
        flame_tongue(bm, base, (t * 0.5, 0.35 + rng.uniform(-0.1, 0.2), 1.0), rng.uniform(0.18, 0.30) * (1.2 - 0.4 * abs(t)),
                     0.05)
    return _obj("Mesh_Head", bm, mats)


BODY = [(0.40, 0.16, 0.14), (0.50, 0.19, 0.16), (0.62, 0.21, 0.18), (0.72, 0.22, 0.19), (0.80, 0.18, 0.16),
        (0.86, 0.10, 0.10)]


def build_torso(mats):
    rng = random.Random(11)
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, -0.01 * (z - 0.4) * 4, z, rx, ry, segs=14) for z, rx, ry in BODY], mat_idx=M_COAL)
    # Coal plates crusted on the shoulders and back: the body reads as lumps, not a tube.
    for _ in range(12):
        a, z = rng.uniform(0, math.tau), rng.uniform(0.50, 0.80)
        p = Vector((math.cos(a) * 0.20, math.sin(a) * 0.17, z))
        coal(bm, p, (0.07, 0.07, 0.05), rng.randint(0, 999), jitter=0.15, box=0.4,
             mat=M_COAL if rng.random() < 0.6 else M_COAL_LIGHT)
    # The ember heart behind a split in the chest, and the cracks running out of it.
    add_orb(bm, (0.0, -0.17, 0.66), 0.06, mat=M_FLAME_TIP)
    for a in (-0.9, -0.3, 0.3, 0.9, 2.4):
        pts = [Vector((math.sin(a) * r * 0.9, -0.19 + abs(math.sin(a)) * r * 0.15, 0.66 + math.cos(a) * r))
               for r in (0.05, 0.10, 0.15)]
        crack(bm, pts, (0, -1, 0))
    return _obj("Mesh_Torso", bm, mats, smooth=40.0)


def build_hips(mats):
    """Ash flakes skirting the hips. Role: pelvis."""
    rng = random.Random(17)
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, 0.0, z, 0.17, 0.15, segs=12) for z in (0.40, 0.48)], mat_idx=M_COAL_LIGHT)
    for i in range(12):
        a = math.tau * i / 12 + rng.uniform(-0.1, 0.1)
        n = Vector((math.cos(a), math.sin(a), 0.0))
        add_leaf(bm, Vector((math.cos(a) * 0.17, math.sin(a) * 0.15, 0.44)) + n * 0.01, Vector((0, 0, -1)) + n * 0.4,
                 rng.uniform(0.07, 0.11), 0.045, mat=M_ASH if i % 3 else M_COAL_LIGHT, droop=0.0, face_normal=n)
    return _obj("Mesh_Hips", bm, mats)


def _limb(bm, a, b, r0, r1, mat):
    a, b = Vector(a), Vector(b)
    axis = (b - a).normalized()
    u = axis.cross(Vector((0.0, 1.0, 0.0))).normalized()
    v = axis.cross(u)
    add_loft(bm, [[tuple(c + (u * math.cos(t) + v * math.sin(t)) * r) for t in (math.tau * i / 8 for i in range(8))]
                  for c, r in ((a, r0), (b, r1))], mat_idx=mat)


def build_arm(mats, side, s):
    out, sd, sl = {}, int(s), side.lower()
    bm = bmesh.new()
    coal(bm, (s * 0.23, 0.0, 0.79), (0.08, 0.08, 0.065), 41 + sd, jitter=0.12, box=0.4, mat=M_COAL_LIGHT)
    _limb(bm, (s * 0.22, 0.0, 0.78), (s * 0.31, 0.0, 0.58), 0.045, 0.038, M_COAL)
    crack(bm, [(s * 0.25, -0.042, 0.72), (s * 0.28, -0.038, 0.65), (s * 0.30, -0.035, 0.60)], (0, -1, 0))
    out[f"UpperArm_{side}"] = (_obj(f"Mesh_UpperArm_{side}", bm, mats), f"upperarm_{sl}")

    bm = bmesh.new()
    _limb(bm, (s * 0.31, 0.0, 0.58), (s * 0.37, -0.03, 0.40), 0.04, 0.034, M_COAL)
    coal(bm, (s * 0.35, -0.02, 0.45), (0.05, 0.05, 0.06), 43 + sd, jitter=0.12, box=0.3, mat=M_COAL_LIGHT)
    out[f"Forearm_{side}"] = (_obj(f"Mesh_Forearm_{side}", bm, mats), f"forearm_{sl}")

    bm = bmesh.new()
    hc = Vector((s * 0.385, -0.05, 0.33))
    coal(bm, hc, (0.075, 0.07, 0.06), 47 + sd, jitter=0.08, box=0.35)
    # Three long hooked claws and a thumb claw.
    for i, dx in enumerate((-0.04, 0.0, 0.04)):
        add_spike(bm, hc + Vector((dx, -0.04, -0.03)), 0.17, 0.018, (155, 0, dx * 200), mat=M_CLAW, segments=5)
    add_spike(bm, hc + Vector((-s * 0.06, -0.04, 0.0)), 0.09, 0.016, (130, -s * 30, 0), mat=M_CLAW, segments=5)
    crack(bm, [hc + Vector((-0.03, -0.072, 0.02)), hc + Vector((0.03, -0.072, 0.0))], (0, -1, 0))
    out[f"Hand_{side}"] = (_obj(f"Mesh_Hand_{side}", bm, mats), f"hand_{sl}")
    return out


def build_leg(mats, side, s):
    out, sd, sl = {}, int(s), side.lower()
    bm = bmesh.new()
    _limb(bm, (s * 0.11, 0.0, 0.43), (s * 0.13, -0.01, 0.24), 0.07, 0.06, M_COAL)
    out[f"Thigh_{side}"] = (_obj(f"Mesh_Thigh_{side}", bm, mats), f"thigh_{sl}")
    bm = bmesh.new()
    _limb(bm, (s * 0.13, -0.01, 0.26), (s * 0.14, 0.0, 0.08), 0.06, 0.055, M_COAL)
    crack(bm, [(s * 0.13, -0.065, 0.22), (s * 0.14, -0.06, 0.15), (s * 0.135, -0.058, 0.10)], (0, -1, 0))
    out[f"Shin_{side}"] = (_obj(f"Mesh_Shin_{side}", bm, mats), f"shin_{sl}")
    bm = bmesh.new()
    coal(bm, (s * 0.145, -0.05, 0.05), (0.08, 0.12, 0.055), 61 + sd, jitter=0.1, box=0.5, floor=0.0)
    for dx in (-0.04, 0.0, 0.04):
        add_spike(bm, (s * 0.145 + dx, -0.15, 0.03), 0.06, 0.014, (95, 0, 0), mat=M_CLAW, segments=4)
    out[f"Foot_{side}"] = (_obj(f"Mesh_Foot_{side}", bm, mats), f"foot_{sl}")
    return out


def build(kit, mats):
    parts = {
        "Head": (build_head(mats), "head"),
        "Torso": (build_torso(mats), "torso"),
        "Hips": (build_hips(mats), "pelvis"),
    }
    for side, s in mirror_sides():
        parts.update(build_arm(mats, side, s))
        parts.update(build_leg(mats, side, s))
    return {"parts": parts, "props": []}
