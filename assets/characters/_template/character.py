"""
TEMPLATE — copy this folder to assets/characters/<new_name>/ and edit.

  cp -r assets/characters/_template assets/characters/<new_name>
  # set NAME below, then iterate fast:
  blender -b --factory-startup --python assets/characters/_kit/build.py -- <new_name> --quick
  # final build (4 views + 2x2 preview + .blend + Godot .glb):
  blender -b --factory-startup --python assets/characters/_kit/build.py -- <new_name>

Start from the kit's base body (basic_torso / basic_limbs / basic_head), then spend
your effort ONLY on what makes the character recognizable: silhouette armor pieces,
headgear, cloth, weapons. Every extra part is just (mesh, role) — the kit rigs it.
Roles: torso | cape | head | pelvis | chest | upperarm_l/r | forearm_l/r | hand_l/r |
       thigh_l/r | shin_l/r | foot_l/r | bone:<AnyBoneName>
"""

import math

import bmesh
from mathutils import Matrix

from brkit import (Prop, add_loft, add_polyline_trim, basic_head, basic_limbs, basic_torso, build_mesh_obj,
                   cloth_panel, ellipse_ring, make_gradient_cloth_material, make_material, mirror_sides)

NAME = "_template"           # must match the folder name
ANIM_STYLE = "one_hand"      # one_hand | dual_wield | two_hand | caster (used if animate() is not defined)

# Optional overrides (uncomment as needed):
# RIG = {"Socket_Hand_L": ((0.43, -0.025, 0.905), (0.56, -0.025, 0.905), "Forearm_L", False, False)}
# STUDIO = {"world_strength": 0.65}


def materials(kit):
    return {
        "skin": make_material("Mat_Skin", (0.42, 0.27, 0.20), roughness=0.62),
        "cloth": make_material("Mat_Cloth", (0.10, 0.085, 0.07), roughness=0.9),
        "leather": make_material("Mat_Leather", (0.11, 0.058, 0.036), metallic=0.04, roughness=0.78),
        "iron": make_material("Mat_Iron", (0.30, 0.32, 0.35), metallic=0.9, roughness=0.32),
        "hood": make_gradient_cloth_material("Mat_Hood", (0.16, 0.12, 0.08), (0.05, 0.04, 0.03)),
    }


def build_shoulder_guard(mats, side_name, s):
    bm = bmesh.new()
    add_loft(bm, [
        ellipse_ring(s * 0.262, 0.0, 1.300, 0.100, 0.112, segs=12),
        ellipse_ring(s * 0.250, 0.0, 1.405, 0.112, 0.124, segs=12),
        ellipse_ring(s * 0.215, 0.0, 1.470, 0.070, 0.090, segs=12),
    ], mat_idx=0)
    add_polyline_trim(bm, [(s * 0.17, -0.09, 1.45), (s * 0.30, -0.06, 1.36), (s * 0.34, 0.0, 1.30)], 0.02, 0.02, 1)
    return build_mesh_obj(f"Mesh_Pauldron_{side_name}", bm, [mats["leather"], mats["iron"]])


def build_axe(mats):
    """Hand axe, handle along -Y from the grip (socket) point."""
    bm = bmesh.new()
    add_loft(bm, [[(math.cos(2 * math.pi * i / 8) * 0.016, y, math.sin(2 * math.pi * i / 8) * 0.016) for i in range(8)]
                  for y in (0.10, -0.55)], mat_idx=0)
    add_loft(bm, [
        [(-0.008, -0.44, 0.02), (0.008, -0.44, 0.02), (0.008, -0.56, 0.02), (-0.008, -0.56, 0.02)],
        [(-0.003, -0.40, 0.17), (0.003, -0.40, 0.17), (0.003, -0.60, 0.17), (-0.003, -0.60, 0.17)],
    ], mat_idx=1)
    return build_mesh_obj("Equip_HandAxe", bm, [mats["leather"], mats["iron"]], smooth_angle=30.0)


def build(kit, mats):
    parts = {}
    parts.update(basic_torso(mats, body_mat="cloth", belt_mat="leather"))
    parts.update(basic_limbs(mats, arm_mat="cloth", forearm_mat="leather", hand_mat="leather",
                             thigh_mat="cloth", shin_mat="cloth", boot_mat="leather"))
    parts.update(basic_head(mats, skin_mat="skin"))  # hood_mat="hood" wraps the whole head

    for side_name, s in mirror_sides():
        parts[f"Pauldron_{side_name}"] = (build_shoulder_guard(mats, side_name, s), f"upperarm_{side_name.lower()}")

    # Short tattered cloak on the shared 3-bone Cape chain.
    bm = bmesh.new()
    cloth_panel(bm, rows=[
        (1.455, 0.130, 0.200, 0.008, 0.024),
        (1.150, 0.190, 0.270, 0.022, 0.032),
        (0.800, 0.240, 0.330, 0.032, 0.040),
        (0.520, 0.290, 0.370, 0.040, 0.048),
    ], cols=13, hem_tatters=[0.02, -0.05, 0.03, -0.07, 0.01, -0.04, 0.05, -0.06, 0.02, -0.05, 0.04, -0.06, 0.02])
    parts["Cape"] = (build_mesh_obj("Mesh_Cape", bm, [mats["hood"]], smooth_angle=58.0), "cape")

    return {
        "parts": parts,
        "props": [Prop(build_axe(mats), "Socket_Hand_R", (-0.392, -0.042, 0.795), (-60.0, 0.0, 10.0))],
    }

# Define animate(P) to replace the default Idle/Run/Attack_Slash/Hit/Death set, e.g.:
# def animate(P):
#     kit_default = __import__("brkit").default_animations
#     kit_default(P, "one_hand")                      # keep the generic set...
#     P.keyframes("War_Cry", [                         # ...and add a signature move
#         (1, {}, {}),
#         (10, {"Chest": (-15, 0, 0), "UpperArm_R": (150, 0, -20)}, {}),   # +X = forward/up
#         (30, {}, {}),
#     ])
