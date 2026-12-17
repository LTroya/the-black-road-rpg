"""
Assassin — hooded shadow blade with spiked right pauldron and twin crescent daggers (rig_assassin).

Ported from the original standalone build_assassin.py: modeling functions copied verbatim (same
vertices); rig, skinning, animations, renders and .glb export come from the shared kit.
Leaner rig than the kit default (overridden below) and an asymmetric cloak chain on the left side.
Signature moves: Attack_DualSlash, Shadowstep_Eviscerate.
"""

import math

import bmesh
from mathutils import Euler, Matrix, Vector

from brkit import (Prop, add_loft, add_strap_segment, build_mesh_obj, default_animations, ellipse_ring,
                   link_object, make_gradient_cloth_material, make_material, mirror_sides)

NAME = "assassin"
ANIM_STYLE = "dual_wield"
LOG_TAG = "Assassin"
RIG_NAME = "Rig_Assassin"


def _lean_rig():
    r = {
        "Root": ((0.0, 0.0, 0.0), (0.0, -0.20, 0.0), None, False, False),
        "Pelvis": ((0.0, 0.0, 0.89), (0.0, 0.0, 1.02), "Root", False, True),
        "Spine": ((0.0, 0.0, 1.02), (0.0, 0.0, 1.23), "Pelvis", True, True),
        "Chest": ((0.0, 0.0, 1.23), (0.0, 0.0, 1.45), "Spine", True, True),
        "Neck": ((0.0, 0.0, 1.45), (0.0, 0.0, 1.56), "Chest", True, True),
        "Head": ((0.0, 0.0, 1.56), (0.0, 0.0, 1.84), "Neck", True, True),
        "Socket_Head": ((0.0, 0.0, 1.64), (0.0, -0.15, 1.64), "Head", False, False),
        "Socket_Back": ((0.0, 0.16, 1.30), (0.0, 0.28, 1.30), "Chest", False, False),
        # cloak hangs off the LEFT shoulder (asymmetric chain)
        "Cape_01": ((0.14, 0.16, 1.40), (0.24, 0.22, 0.98), "Chest", False, True),
        "Cape_02": ((0.24, 0.22, 0.98), (0.36, 0.29, 0.58), "Cape_01", True, True),
        "Cape_03": ((0.36, 0.29, 0.58), (0.48, 0.36, 0.20), "Cape_02", True, True),
    }
    for side, s in mirror_sides():
        r[f"Clavicle_{side}"] = ((s * 0.04, 0.0, 1.40), (s * 0.205, 0.0, 1.37), "Chest", False, False)
        r[f"UpperArm_{side}"] = ((s * 0.205, 0.0, 1.37), (s * 0.305, 0.012, 1.075), f"Clavicle_{side}", True, True)
        r[f"Forearm_{side}"] = ((s * 0.305, 0.012, 1.075), (s * 0.360, -0.028, 0.838), f"UpperArm_{side}", True, True)
        r[f"Hand_{side}"] = ((s * 0.360, -0.028, 0.838), (s * 0.375, -0.040, 0.735), f"Forearm_{side}", True, True)
        r[f"Socket_Hand_{side}"] = ((s * 0.370, -0.038, 0.790), (s * 0.370, -0.200, 0.790), f"Hand_{side}", False, False)
        r[f"Thigh_{side}"] = ((s * 0.120, 0.0, 0.88), (s * 0.146, -0.010, 0.51), "Pelvis", False, True)
        r[f"Shin_{side}"] = ((s * 0.146, -0.010, 0.51), (s * 0.158, 0.006, 0.12), f"Thigh_{side}", True, True)
        r[f"Foot_{side}"] = ((s * 0.158, 0.006, 0.12), (s * 0.158, -0.150, 0.03), f"Shin_{side}", True, False)
    return r


RIG = _lean_rig()
SKIN = {"torso": (0.94, 1.04, 1.11, 1.23, 1.46, 0.07), "cape": (1.32, 0.98, 0.58)}

# Dark cloth turns grey under the kit's default 440 W key light.
STUDIO = {
    "world_strength": 0.65,
    "lights": [
        ("KeyLight", (-2.4, -3.2, 3.6), (52, 0, -36), 150.0, (0.92, 0.96, 1.0), 2.2),
        ("FillLight", (3.0, -2.0, 2.2), (65, 0, 52), 45.0, (0.55, 0.72, 1.0), 3.0),
        ("WarmDustRim", (2.6, 1.8, 2.3), (105, 0, 130), 110.0, (1.0, 0.62, 0.28), 1.6),
        ("MoonSteelRim", (-2.5, 2.2, 2.6), (112, 0, -135), 140.0, (0.68, 0.86, 1.0), 1.6),
    ],
}


def _cloth(name, top_color, bottom_color, roughness=0.84):
    return make_gradient_cloth_material(name, top_color, bottom_color, roughness=roughness,
                                        z_min=0.20, z_max=1.48, sheen=0.08)


def materials(kit):
    return create_materials()


def create_materials():
    return {
        "obsidian": make_material("Mat_ObsidianSteel", (0.085, 0.095, 0.120), metallic=0.88, roughness=0.28, coat=0.15),
        "steel_trim": make_material("Mat_SteelTrim", (0.38, 0.42, 0.48), metallic=0.94, roughness=0.20),
        "steel_blade": make_material("Mat_SteelBlade", (0.68, 0.73, 0.80), metallic=0.96, roughness=0.14),
        "charcoal_cloak": _cloth(
            "Mat_CharcoalCloak",
            top_color=(0.068, 0.072, 0.088),
            bottom_color=(0.022, 0.024, 0.032),
            roughness=0.86,
        ),
        "slate_cloth": make_material("Mat_SlateCloth", (0.145, 0.155, 0.175), metallic=0.0, roughness=0.82),
        "crimson_accent": _cloth(
            "Mat_DarkCrimson",
            top_color=(0.22, 0.016, 0.020),
            bottom_color=(0.08, 0.008, 0.010),
            roughness=0.80,
        ),
        "leather": make_material("Mat_DarkLeather", (0.068, 0.040, 0.027), metallic=0.04, roughness=0.76),
        "tunic": make_material("Mat_QuiltedTunic", (0.048, 0.050, 0.062), metallic=0.02, roughness=0.82),
        "mask": make_material("Mat_ShadowMask", (0.018, 0.020, 0.026), metallic=0.0, roughness=0.92),
        "skin": make_material("Mat_ShadowedSkin", (0.28, 0.17, 0.13), metallic=0.0, roughness=0.72),
        "eye_glow": make_material(
            "Mat_EyeGlow", (0.80, 0.95, 1.0), metallic=0.0, roughness=0.1,
            emission=(0.70, 0.92, 1.0), emission_strength=4.5
        ),
        "vial_glow": make_material(
            "Mat_VialGlass", (0.22, 0.58, 0.68), metallic=0.10, roughness=0.12,
            emission=(0.25, 0.72, 0.82), emission_strength=1.2
        ),
    }


# ---------------------------------------------------------------------------
# Unique geometry (verbatim from build_assassin.py)
# ---------------------------------------------------------------------------

def build_body_and_armor(mats):
    parts = {}

    # ------------------------------------------------------------------
    # 1. LEAN ATHLETIC QUILTED TUNIC + X-HARNESS + SCARF + UTILITY BELT
    # ------------------------------------------------------------------
    bm = bmesh.new()
    # Sleeker V-taper than Spartan Warlord (agile lethal assassin silhouette)
    torso_profile = [
        (0.940, 0.148, 0.108,  0.004, 0.008, 0.006),
        (1.030, 0.142, 0.105,  0.002, 0.014, 0.008),  # tight waist
        (1.135, 0.168, 0.118, -0.002, 0.022, 0.012),  # ribs
        (1.245, 0.205, 0.132, -0.005, 0.028, 0.016),  # athletic chest
        (1.355, 0.214, 0.128, -0.002, 0.020, 0.018),  # upper chest
        (1.430, 0.165, 0.108,  0.004, 0.010, 0.012),  # collarbone
        (1.480, 0.095, 0.088,  0.004, 0.004, 0.006),
    ]
    rings = [ellipse_ring(0.0, cy, z, rx, ry, segs=16, front_bulge=fb, back_bulge=bb)
             for (z, rx, ry, cy, fb, bb) in torso_profile]
    add_loft(bm, rings, cap_bottom=True, cap_top=True, mat_idx=0)  # tunic

    # Diagonal Leather X-Harness straps (front & back)
    front_straps = [
        ((-0.145, -0.142, 1.36), (0.000, -0.158, 1.22), (0.140, -0.125, 1.04)),
        (( 0.145, -0.142, 1.36), (0.000, -0.158, 1.22), (-0.140, -0.125, 1.04)),
    ]
    back_straps = [
        ((-0.145,  0.140, 1.36), (0.000,  0.148, 1.21), (0.135,  0.124, 1.04)),
        (( 0.145,  0.140, 1.36), (0.000,  0.148, 1.21), (-0.135,  0.124, 1.04)),
    ]
    for path in front_straps + back_straps:
        add_strap_segment(bm, path[0], path[1], 0.032, 0.018, 2)  # leather
        add_strap_segment(bm, path[1], path[2], 0.032, 0.018, 2)

    # Neck dark cloth
    neck_rings = [
        ellipse_ring(0.0, 0.004, 1.45, 0.072, 0.074, segs=10),
        ellipse_ring(0.0, 0.002, 1.57, 0.066, 0.068, segs=10),
    ]
    add_loft(bm, neck_rings, cap_bottom=True, cap_top=True, mat_idx=3)  # mask

    # Heavy Layered Asymmetric Charcoal Neck Scarf (drapes wide over LEFT shoulder +X!)
    scarf_segs = 18
    scarf_rows = [
        (1.365, 0.220, 0.152, 0.038),
        (1.425, 0.215, 0.150, 0.035),
        (1.475, 0.175, 0.135, 0.025),
        (1.515, 0.125, 0.118, 0.015),
    ]
    s_rings = []
    for ri, (z, rx, ry, fb) in enumerate(scarf_rows):
        ring = []
        for i in range(scarf_segs):
            a = (2.0 * math.pi * i) / scarf_segs
            ca, sa = math.cos(a), math.sin(a)
            # Asymmetric extension over LEFT shoulder (+X) into the cloak mantle
            left_flare = 0.075 * max(0.0, ca) if ri <= 1 else 0.025 * max(0.0, ca)
            left_drop = -0.065 * max(0.0, ca) if ri == 0 else (-0.025 * max(0.0, ca) if ri == 1 else 0.0)
            front_dip = -0.045 * max(0.0, -sa) if ri == 0 else 0.0
            wrinkle = math.sin(a * 6.0 + ri * 1.4) * 0.008
            x = ca * (rx + left_flare + wrinkle)
            y = sa * (ry + wrinkle) - (max(0.0, -sa) ** 1.5) * fb
            ring.append((x, y, z + left_drop + front_dip))
        s_rings.append(ring)
    add_loft(bm, s_rings, cap_bottom=True, cap_top=True, mat_idx=1)  # charcoal_cloak

    # Multi-Strap Assassin Utility Belt + Buckle + Pouches + Glowing Alchemy Vials
    belt_rings = [
        ellipse_ring(0.0, 0.002, 0.925, 0.168, 0.128, segs=16, front_bulge=0.016),
        ellipse_ring(0.0, 0.002, 1.015, 0.164, 0.124, segs=16, front_bulge=0.016),
    ]
    add_loft(bm, belt_rings, cap_bottom=True, cap_top=True, mat_idx=2)  # leather
    # Subtle crimson cloth sash strip peeking above belt
    sash_rings = [
        ellipse_ring(0.0, 0.002, 1.008, 0.162, 0.122, segs=16, front_bulge=0.014),
        ellipse_ring(0.0, 0.002, 1.040, 0.158, 0.118, segs=16, front_bulge=0.014),
    ]
    add_loft(bm, sash_rings, cap_bottom=True, cap_top=True, mat_idx=5)  # crimson_accent

    # Steel belt buckle
    bmesh.ops.create_cube(
        bm, size=1.0,
        matrix=Matrix.Translation((0.0, -0.145, 0.972)) @ Matrix.Diagonal((0.068, 0.028, 0.058, 1.0))
    )
    for f in bm.faces[-6:]:
        f.material_index = 4  # steel_trim

    # Leather belt pouches (left & right hip)
    for px, py in ((-0.162, -0.055), (0.165, -0.045), (-0.150, 0.070)):
        bmesh.ops.create_cube(
            bm, size=1.0,
            matrix=Matrix.Translation((px, py, 0.935)) @ Matrix.Diagonal((0.055, 0.048, 0.082, 1.0))
        )
        for f in bm.faces[-6:]:
            f.material_index = 2  # leather

    # 4 Alchemy Vials tucked around belt (2 front-flank, 2 back)
    for vx, vy in ((-0.095, -0.135), (0.105, -0.132), (-0.075, 0.132), (0.085, 0.130)):
        bmesh.ops.create_cone(
            bm, cap_ends=True, cap_tris=False, segments=8,
            radius1=0.016, radius2=0.014, depth=0.075,
            matrix=Matrix.Translation((vx, vy, 0.945))
        )
        for f in bm.faces[-10:]:
            f.material_index = 6  # vial_glow

    parts["Torso"] = (
        build_mesh_obj(
            "Mesh_Torso", bm,
            [mats["tunic"], mats["charcoal_cloak"], mats["leather"], mats["mask"],
             mats["steel_trim"], mats["crimson_accent"], mats["vial_glow"]],
            smooth_angle=38.0
        ),
        "torso"
    )

    # ------------------------------------------------------------------
    # 2. POINTED DEEP HOOD + CRIMSON LINING + FACE MASK + GLOWING EYES
    # ------------------------------------------------------------------
    bm = bmesh.new()
    # Inner shadowed head/face core
    bmesh.ops.create_uvsphere(
        bm, u_segments=12, v_segments=10, radius=0.092,
        matrix=Matrix.Translation((0.0, -0.008, 1.635)) @ Matrix.Diagonal((0.88, 1.02, 1.15, 1.0))
    )
    for f in bm.faces:
        f.material_index = 3  # shadowed skin around eye bridge

    # Tight black cloth face mask covering nose, cheeks & jaw
    mask_rings = [
        ellipse_ring(0.0, -0.012, 1.535, 0.080, 0.092, segs=12, front_bulge=0.018),
        ellipse_ring(0.0, -0.016, 1.595, 0.084, 0.096, segs=12, front_bulge=0.022),
        ellipse_ring(0.0, -0.014, 1.632, 0.082, 0.094, segs=12, front_bulge=0.016),
    ]
    add_loft(bm, mask_rings, cap_bottom=True, cap_top=True, mat_idx=2)  # mask

    # Piercing Glowing Assassin Eyes (unmistakable focal point under hood!)
    for ex in (-0.032, 0.032):
        bmesh.ops.create_cube(
            bm, size=1.0,
            matrix=Matrix.Translation((ex, -0.098, 1.652)) @ Matrix.Rotation(math.radians(-12 if ex < 0 else 12), 4, 'Y') @ Matrix.Diagonal((0.024, 0.010, 0.010, 1.0))
        )
        for f in bm.faces[-6:]:
            f.material_index = 4  # eye_glow

    # Deep Pointed Charcoal Hood Shell (sweeps forward over brow & tapers to sharp peak!)
    hood_profile = [
        # (z,     rx,    ry,    cy,    front_b, back_b)
        (1.500, 0.118, 0.128,  0.006, 0.016, 0.018),  # base blending into scarf
        (1.585, 0.125, 0.145,  0.008, 0.022, 0.025),  # jaw framing
        (1.665, 0.128, 0.156,  0.010, 0.032, 0.032),  # deep brow overhang!
        (1.745, 0.105, 0.148,  0.022, 0.028, 0.038),  # sloped crown
        (1.815, 0.056, 0.105,  0.045, 0.015, 0.042),  # pointed peak!
        (1.855, 0.016, 0.045,  0.072, 0.002, 0.028),  # sharp hood tip sweeping back
    ]
    # Build open-faced hood (C-wrap leaving front face opening framed sharply!)
    hood_segs = 14
    outer_rings = []
    inner_rings = []
    for ri, (z, rx, ry, cy, fb, bb) in enumerate(hood_profile):
        o_ring, i_ring = [], []
        # Face opening narrows toward the top peak
        open_half_deg = 34.0 if ri <= 2 else (18.0 if ri == 3 else 0.0)
        for k in range(hood_segs):
            if open_half_deg > 0:
                # sweep from -90+open around the back (+Y) to 270-open
                t = k / (hood_segs - 1)
                deg = (-90.0 + open_half_deg) + t * (360.0 - 2.0 * open_half_deg)
            else:
                deg = -90.0 + (360.0 * k) / hood_segs
            a = math.radians(deg)
            ca, sa = math.cos(a), math.sin(a)
            x = ca * rx
            y = cy + sa * ry + (abs(sa) ** 1.6) * (bb if sa > 0 else -fb)
            # Slight downward brow cowl peak at front top
            dz = -0.025 * max(0.0, -sa) if ri == 2 else 0.0
            o_ring.append(bm.verts.new(Vector((x, y, z + dz))))
            i_ring.append(bm.verts.new(Vector((x * 0.87, (y - cy) * 0.87 + cy, z + dz))))
        outer_rings.append(o_ring)
        inner_rings.append(i_ring)

    for r in range(len(hood_profile) - 1):
        for k in range(hood_segs - 1):
            bm.faces.new((outer_rings[r][k], outer_rings[r][k + 1], outer_rings[r + 1][k + 1], outer_rings[r + 1][k])).material_index = 0
            bm.faces.new((inner_rings[r][k + 1], inner_rings[r][k], inner_rings[r + 1][k], inner_rings[r + 1][k + 1])).material_index = 1  # crimson lining!
        # Stitch front cowl trim rim (shows crisp dark-crimson inner hem edge!)
        bm.faces.new((inner_rings[r][0], outer_rings[r][0], outer_rings[r + 1][0], inner_rings[r + 1][0])).material_index = 1
        bm.faces.new((outer_rings[r][-1], inner_rings[r][-1], inner_rings[r + 1][-1], outer_rings[r + 1][-1])).material_index = 1
    # Cap peak
    bm.faces.new(outer_rings[-1]).material_index = 0

    parts["Head"] = (
        build_mesh_obj(
            "Mesh_Head", bm,
            [mats["charcoal_cloak"], mats["crimson_accent"], mats["mask"], mats["skin"], mats["eye_glow"]],
            smooth_angle=40.0
        ),
        "head"
    )

    # ------------------------------------------------------------------
    # 3. ASYMMETRIC SPIKED OBSIDIAN RIGHT PAULDRON (-X ONLY!)
    # ------------------------------------------------------------------
    bm = bmesh.new()
    s = -1.0  # Character's RIGHT shoulder = -X
    tiers = [
        (s * 0.228, 1.448, 1.335, 0.118, 0.134, 0),  # top aggressive dome
        (s * 0.258, 1.365, 1.275, 0.106, 0.120, 0),  # mid lame
        (s * 0.275, 1.298, 1.225, 0.094, 0.106, 1),  # lower steel edge trim
    ]
    for (cx, zt, zb, rx, ry, m_idx) in tiers:
        r_top = ellipse_ring(cx - s * 0.020, 0.0, zt, rx * 0.72, ry * 0.78, segs=12)
        r_mid = ellipse_ring(cx + s * 0.010, 0.0, (zt + zb) * 0.52, rx * 1.06, ry * 1.02, segs=12)
        r_bot = ellipse_ring(cx + s * 0.016, 0.0, zb, rx * 0.94, ry * 0.90, segs=12)
        add_loft(bm, [r_bot, r_mid, r_top], cap_bottom=True, cap_top=True, mat_idx=m_idx)

    # 3 Aggressive Jagged Obsidian-Steel Spikes jutting from Right Pauldron (Ref 1 + Turnaround!)
    spikes = [
        ((-0.265,  0.000, 1.465), (-0.375,  0.015, 1.605), 0.036),  # tall main outer blade-spike!
        ((-0.295, -0.068, 1.395), (-0.395, -0.105, 1.475), 0.024),  # front spike
        ((-0.295,  0.072, 1.395), (-0.395,  0.110, 1.480), 0.024),  # back spike
    ]
    for (base_p, tip_p, rad) in spikes:
        vb, vt = Vector(base_p), Vector(tip_p)
        vec = vt - vb
        rot = vec.to_track_quat('Z', 'Y').to_matrix().to_4x4()
        bmesh.ops.create_cone(
            bm, cap_ends=True, cap_tris=True, segments=6,
            radius1=rad, radius2=0.003, depth=vec.length,
            matrix=Matrix.Translation((vb + vt) * 0.5) @ rot
        )
        for f in bm.faces[-12:]:
            f.material_index = 1  # steel_trim

    parts["Pauldron_R"] = (
        build_mesh_obj("Mesh_Pauldron_R", bm, [mats["obsidian"], mats["steel_trim"]], smooth_angle=34.0),
        "upperarm_r"
    )

    # ------------------------------------------------------------------
    # 4. ARMS: RIGHT = BLADED ARMORED VAMBRACE, LEFT = WRAPPED ASSASSIN SLEEVE
    # ------------------------------------------------------------------
    for side_name, s in (("L", 1.0), ("R", -1.0)):
        # Upper Arm
        bm = bmesh.new()
        ua_rings = [
            ellipse_ring(s * 0.215, 0.004, 1.355, 0.060, 0.064, segs=10),
            ellipse_ring(s * 0.262, 0.006, 1.215, 0.056, 0.060, segs=10),
            ellipse_ring(s * 0.302, 0.012, 1.078, 0.050, 0.052, segs=10),
        ]
        add_loft(bm, ua_rings, cap_bottom=True, cap_top=True, mat_idx=0)  # tunic
        # Leather wraps on left upper arm, steel elbow cop on right arm
        if side_name == "R":
            bmesh.ops.create_uvsphere(
                bm, u_segments=8, v_segments=6, radius=0.058,
                matrix=Matrix.Translation((s * 0.310, 0.024, 1.075)) @ Matrix.Diagonal((0.9, 1.05, 1.15, 1.0))
            )
            for f in bm.faces[-48:]:
                f.material_index = 1  # obsidian
        else:
            for wz in (1.23, 1.16, 1.10):
                t = (1.355 - wz) / (1.355 - 1.078)
                wx = s * (0.215 + t * 0.087)
                w_rings = [
                    ellipse_ring(wx, 0.006, wz - 0.018, 0.058, 0.062, segs=10),
                    ellipse_ring(wx, 0.006, wz + 0.018, 0.058, 0.062, segs=10),
                ]
                add_loft(bm, w_rings, cap_bottom=True, cap_top=True, mat_idx=2)  # leather

        parts[f"UpperArm_{side_name}"] = (
            build_mesh_obj(f"Mesh_UpperArm_{side_name}", bm, [mats["tunic"], mats["obsidian"], mats["leather"]], smooth_angle=38.0),
            f"upperarm_{side_name.lower()}"
        )

        # Forearm
        bm = bmesh.new()
        fa_rings = [
            ellipse_ring(s * 0.305,  0.008, 1.065, 0.058, 0.060, segs=10),
            ellipse_ring(s * 0.334, -0.012, 0.950, 0.052, 0.056, segs=10),
            ellipse_ring(s * 0.358, -0.028, 0.840, 0.042, 0.044, segs=10),
        ]
        add_loft(bm, fa_rings, cap_bottom=True, cap_top=True, mat_idx=0 if side_name == "R" else 2)

        if side_name == "R":
            # Bladed dorsal steel fins along right vambrace (Ref 1 + Turnaround!)
            for fz, fx, fy, flen in ((1.025, -0.355, 0.002, 0.058), (0.945, -0.375, -0.012, 0.052)):
                bmesh.ops.create_cone(
                    bm, cap_ends=True, cap_tris=True, segments=4,
                    radius1=0.018, radius2=0.002, depth=flen,
                    matrix=Matrix.Translation((fx, fy, fz)) @ Matrix.Rotation(math.radians(-62), 4, 'Y')
                )
                for f in bm.faces[-8:]:
                    f.material_index = 1  # steel_trim
        else:
            # Crossed dark-leather forearm wraps on left arm
            for wz, t in ((1.02, 0.2), (0.96, 0.45), (0.90, 0.72), (0.855, 0.92)):
                wx = s * (0.305 + t * 0.053)
                wy = 0.008 - t * 0.036
                w_rings = [
                    ellipse_ring(wx, wy, wz - 0.015, 0.054 - t * 0.008, 0.056 - t * 0.008, segs=10),
                    ellipse_ring(wx, wy, wz + 0.015, 0.054 - t * 0.008, 0.056 - t * 0.008, segs=10),
                ]
                add_loft(bm, w_rings, cap_bottom=True, cap_top=True, mat_idx=2)

        parts[f"Forearm_{side_name}"] = (
            build_mesh_obj(f"Mesh_Forearm_{side_name}", bm, [mats["obsidian"], mats["steel_trim"], mats["leather"]], smooth_angle=36.0),
            f"forearm_{side_name.lower()}"
        )

        # Gloved Hand
        bm = bmesh.new()
        bmesh.ops.create_cube(
            bm, size=1.0,
            matrix=Matrix.Translation((s * 0.370, -0.036, 0.792)) @ Matrix.Rotation(math.radians(s * 10), 4, 'Y') @ Matrix.Diagonal((0.080, 0.086, 0.102, 1.0))
        )
        bmesh.ops.bevel(bm, geom=bm.edges[:], offset=0.014, segments=2, affect='EDGES')
        for f in bm.faces:
            f.material_index = 0
        parts[f"Hand_{side_name}"] = (
            build_mesh_obj(f"Mesh_Hand_{side_name}", bm, [mats["obsidian"] if side_name == "R" else mats["leather"]], smooth_angle=40.0),
            f"hand_{side_name.lower()}"
        )

    # ------------------------------------------------------------------
    # 5. PELVIS + SLATE-GRAY ASYMMETRIC HIP STRIPS + CRIMSON TABARD
    # ------------------------------------------------------------------
    bm = bmesh.new()
    pelvis_rings = [
        ellipse_ring(0.0, 0.004, 0.815, 0.155, 0.118, segs=14),
        ellipse_ring(0.0, 0.004, 0.945, 0.160, 0.122, segs=14),
    ]
    add_loft(bm, pelvis_rings, cap_bottom=True, cap_top=True, mat_idx=0)  # tunic

    def add_cloth_strip(top_pts, bot_pts, thick_vec, mat_idx):
        """Build a clean double-sided tapered cloth/leather strip."""
        mid_pts = [((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5) for a, b in zip(top_pts, bot_pts)]
        rows = [top_pts, mid_pts, bot_pts]
        fg, bg = [], []
        tv = Vector(thick_vec)
        for row in rows:
            rf, rb = [], []
            for p in row:
                v = Vector(p)
                rf.append(bm.verts.new(v))
                rb.append(bm.verts.new(v + tv))
            fg.append(rf)
            bg.append(rb)
        cols = len(top_pts)
        for r in range(len(rows) - 1):
            for c in range(cols - 1):
                bm.faces.new((fg[r][c], fg[r][c + 1], fg[r + 1][c + 1], fg[r + 1][c])).material_index = mat_idx
                bm.faces.new((bg[r][c + 1], bg[r][c], bg[r + 1][c], bg[r + 1][c + 1])).material_index = mat_idx
            bm.faces.new((bg[r][0], fg[r][0], fg[r + 1][0], bg[r + 1][0])).material_index = mat_idx
            bm.faces.new((fg[r][-1], bg[r][-1], bg[r + 1][-1], fg[r + 1][-1])).material_index = mat_idx
        for c in range(cols - 1):
            bm.faces.new((fg[-1][c], fg[-1][c + 1], bg[-1][c + 1], bg[-1][c])).material_index = mat_idx

    # Front & Back Tattered Dark-Crimson Center Tabard Strips
    add_cloth_strip(
        [(-0.075, -0.140, 0.935), (0.0, -0.148, 0.935), (0.075, -0.140, 0.935)],
        [(-0.088, -0.168, 0.560), (0.0, -0.175, 0.495), (0.088, -0.168, 0.575)],
        (0.0, 0.014, 0.0), 2  # crimson_accent
    )
    add_cloth_strip(
        [(0.075, 0.136, 0.935), (0.0, 0.144, 0.935), (-0.075, 0.136, 0.935)],
        [(0.088, 0.168, 0.575), (0.0, 0.176, 0.505), (-0.088, 0.168, 0.565)],
        (0.0, -0.014, 0.0), 2  # crimson_accent
    )

    # Layered Slate-Gray Asymmetric Hip Strips (from Ref 2 & Turnaround!)
    for s in (-1.0, 1.0):
        # Front-side strip
        t_pts = [(s * 0.082, -0.134, 0.930), (s * 0.162, -0.075, 0.930), (s * 0.185, 0.025, 0.930)]
        b_pts = [(s * 0.105, -0.155, 0.610), (s * 0.215, -0.088, 0.545), (s * 0.232, 0.032, 0.625)]
        if s < 0:
            t_pts, b_pts = list(reversed(t_pts)), list(reversed(b_pts))
        add_cloth_strip(t_pts, b_pts, (-s * 0.014, 0.008, 0.0), 1)  # slate_cloth

        # Back-side strip
        t_pts2 = [(s * 0.185, 0.025, 0.930), (s * 0.162, 0.095, 0.930), (s * 0.082, 0.130, 0.930)]
        b_pts2 = [(s * 0.228, 0.032, 0.630), (s * 0.208, 0.115, 0.560), (s * 0.102, 0.152, 0.620)]
        if s < 0:
            t_pts2, b_pts2 = list(reversed(t_pts2)), list(reversed(b_pts2))
        add_cloth_strip(t_pts2, b_pts2, (-s * 0.014, -0.008, 0.0), 1)

    parts["Pelvis"] = (
        build_mesh_obj("Mesh_Pelvis", bm, [mats["tunic"], mats["slate_cloth"], mats["crimson_accent"]], smooth_angle=38.0),
        "pelvis"
    )

    # ------------------------------------------------------------------
    # 6. LEGS: FITTED SHADOW TROUSERS, ANGULAR KNEE GUARDS, WRAPPED SHINS
    # ------------------------------------------------------------------
    for side_name, s in (("L", 1.0), ("R", -1.0)):
        bm = bmesh.new()
        th_rings = [
            ellipse_ring(s * 0.118,  0.002, 0.870, 0.092, 0.098, segs=12),
            ellipse_ring(s * 0.134, -0.005, 0.690, 0.084, 0.090, segs=12),
            ellipse_ring(s * 0.146, -0.012, 0.535, 0.068, 0.072, segs=12),
        ]
        add_loft(bm, th_rings, cap_bottom=True, cap_top=True, mat_idx=0)  # tunic/shadow cloth
        parts[f"Thigh_{side_name}"] = (
            build_mesh_obj(f"Mesh_Thigh_{side_name}", bm, [mats["tunic"]], smooth_angle=42.0),
            f"thigh_{side_name.lower()}"
        )

        bm = bmesh.new()
        shin_rings = [
            ellipse_ring(s * 0.146, -0.010, 0.530, 0.070, 0.076, segs=12, front_bulge=0.016),
            ellipse_ring(s * 0.152,  0.002, 0.355, 0.074, 0.082, segs=12, front_bulge=0.018),
            ellipse_ring(s * 0.156,  0.006, 0.175, 0.058, 0.066, segs=12),
            ellipse_ring(s * 0.158,  0.005, 0.115, 0.054, 0.062, segs=12),
        ]
        add_loft(bm, shin_rings, cap_bottom=True, cap_top=True, mat_idx=2)  # leather wraps

        # Raised leather shin-wrap bands
        for bz in (0.42, 0.34, 0.26, 0.19):
            t = (0.53 - bz) / 0.41
            bx = s * (0.146 + t * 0.012)
            r_wrap = 0.075 - t * 0.016
            add_loft(bm, [
                ellipse_ring(bx, 0.002, bz - 0.016, r_wrap, r_wrap * 1.08, segs=10),
                ellipse_ring(bx, 0.002, bz + 0.016, r_wrap, r_wrap * 1.08, segs=10),
            ], cap_bottom=True, cap_top=True, mat_idx=2)

        # Sharp Angular Steel Knee Guard (Ref 2 + Turnaround!)
        knee_rings = [
            [(s * 0.146 - 0.052, -0.068, 0.562), (s * 0.146, -0.116, 0.592), (s * 0.146 + 0.052, -0.068, 0.562), (s * 0.146, -0.048, 0.568)],
            [(s * 0.146 - 0.060, -0.072, 0.505), (s * 0.146, -0.128, 0.505), (s * 0.146 + 0.060, -0.072, 0.505), (s * 0.146, -0.052, 0.505)],
            [(s * 0.146 - 0.040, -0.065, 0.445), (s * 0.146, -0.108, 0.432), (s * 0.146 + 0.040, -0.065, 0.445), (s * 0.146, -0.048, 0.445)],
        ]
        add_loft(bm, knee_rings, cap_bottom=True, cap_top=True, mat_idx=1)  # steel_trim

        parts[f"Shin_{side_name}"] = (
            build_mesh_obj(f"Mesh_Shin_{side_name}", bm, [mats["obsidian"], mats["steel_trim"], mats["leather"]], smooth_angle=36.0),
            f"shin_{side_name.lower()}"
        )

        # Sleek Armored Assassin Boot
        bm = bmesh.new()
        boot_rings = [
            [(s * 0.158 - 0.054,  0.074, 0.000), (s * 0.158 + 0.054,  0.074, 0.000),
             (s * 0.158 + 0.058, -0.105, 0.000), (s * 0.158 + 0.032, -0.195, 0.000),
             (s * 0.158 - 0.032, -0.195, 0.000), (s * 0.158 - 0.058, -0.105, 0.000)],
            [(s * 0.158 - 0.052,  0.070, 0.064), (s * 0.158 + 0.052,  0.070, 0.064),
             (s * 0.158 + 0.054, -0.092, 0.060), (s * 0.158 + 0.026, -0.170, 0.042),
             (s * 0.158 - 0.026, -0.170, 0.042), (s * 0.158 - 0.054, -0.092, 0.060)],
            [(s * 0.158 - 0.048,  0.060, 0.122), (s * 0.158 + 0.048,  0.060, 0.122),
             (s * 0.158 + 0.046, -0.056, 0.118), (s * 0.158 + 0.024, -0.086, 0.106),
             (s * 0.158 - 0.024, -0.086, 0.106), (s * 0.158 - 0.046, -0.056, 0.118)],
        ]
        add_loft(bm, boot_rings, cap_bottom=True, cap_top=True, mat_idx=0)  # obsidian
        parts[f"Foot_{side_name}"] = (
            build_mesh_obj(f"Mesh_Foot_{side_name}", bm, [mats["obsidian"], mats["steel_trim"]], smooth_angle=34.0),
            f"foot_{side_name.lower()}"
        )

    # ------------------------------------------------------------------
    # 7. ASYMMETRIC BILLOWING TATTERED LEFT-SIDE SHADOW CLOAK (Ref 1 + 3!)
    # Sweeps diagonally from neck/left shoulder (+X) down & outward to the left-back,
    # leaving the spiked right shoulder and back utility vials dramatically exposed!
    # ------------------------------------------------------------------
    bm = bmesh.new()
    cols = 13
    # (z, x_left_inner, x_right_outer, base_y, fold_amp)
    cloak_rows = [
        (1.420, -0.030, 0.255, 0.145, 0.010),  # anchored under scarf from center-back to left shoulder
        (1.220,  0.015, 0.340, 0.185, 0.022),  # drapes diagonally past left arm
        (0.960,  0.055, 0.420, 0.220, 0.034),
        (0.680,  0.095, 0.510, 0.265, 0.046),
        (0.420,  0.145, 0.610, 0.315, 0.054),
        (0.200,  0.195, 0.700, 0.365, 0.062),  # wind-whipped jagged tatters sweeping outward!
    ]
    hem_tatters = [0.08, -0.05, 0.09, -0.08, 0.04, -0.10, 0.06, -0.07, 0.10, -0.09, 0.05, -0.06, 0.11]
    thick = 0.014
    front_grid, back_grid = [], []
    for ri, (z, x0, x1, base_y, amp) in enumerate(cloak_rows):
        rf, rb = [], []
        for ci in range(cols):
            u = ci / (cols - 1)  # 0 (inner back) -> 1 (outer billowing left wing)
            x = x0 + u * (x1 - x0)
            # Wrap slightly forward around left flank near top, sweep backward lower down
            flank_wrap = -0.065 * (u ** 1.4) if ri <= 1 else 0.025 * (u ** 1.3)
            fold = math.sin(u * math.pi * 4.0) * amp
            y = base_y + flank_wrap + fold
            dz = hem_tatters[ci] if ri == len(cloak_rows) - 1 else (hem_tatters[ci] * 0.35 if ri == len(cloak_rows) - 2 else 0.0)
            rf.append(bm.verts.new(Vector((x, y - thick * 0.5, z + dz))))
            rb.append(bm.verts.new(Vector((x, y + thick * 0.5, z + dz))))
        front_grid.append(rf)
        back_grid.append(rb)

    for r in range(len(cloak_rows) - 1):
        for c in range(cols - 1):
            bm.faces.new((back_grid[r][c], back_grid[r][c + 1], back_grid[r + 1][c + 1], back_grid[r + 1][c])).material_index = 0
            bm.faces.new((front_grid[r][c + 1], front_grid[r][c], front_grid[r + 1][c], front_grid[r + 1][c + 1])).material_index = 0
    for r in range(len(cloak_rows) - 1):
        bm.faces.new((front_grid[r][0], back_grid[r][0], back_grid[r + 1][0], front_grid[r + 1][0])).material_index = 0
        bm.faces.new((back_grid[r][-1], front_grid[r][-1], front_grid[r + 1][-1], back_grid[r + 1][-1])).material_index = 0
    for c in range(cols - 1):
        bm.faces.new((back_grid[-1][c], back_grid[-1][c + 1], front_grid[-1][c + 1], front_grid[-1][c])).material_index = 0
        bm.faces.new((front_grid[0][c], front_grid[0][c + 1], back_grid[0][c + 1], back_grid[0][c])).material_index = 0

    parts["Cape"] = (
        build_mesh_obj("Mesh_ShadowCloak", bm, [mats["charcoal_cloak"]], smooth_angle=58.0),
        "cape"
    )

    return parts


def build_curved_dagger(name, mats):
    """
    Ornate curved assassin blade (inspired by Ref 3 & turnaround, ~0.68m for crisp isometric visibility).
    Grip centered at origin, curved blade sweeping along -Y and curving upward (+Z).
    """
    bm = bmesh.new()

    # Hooked obsidian pommel (+Y)
    bmesh.ops.create_icosphere(
        bm, subdivisions=1, radius=0.022,
        matrix=Matrix.Translation((0.0, 0.112, -0.008)) @ Matrix.Diagonal((0.8, 1.3, 0.9, 1.0))
    )
    for f in bm.faces:
        f.material_index = 1  # steel_trim

    # Leather wrapped grip
    hilt_rings = [[(math.cos(2 * math.pi * i / 8) * r, y, math.sin(2 * math.pi * i / 8) * r * 1.15) for i in range(8)]
                  for (y, r) in ((0.095, 0.015), (0.03, 0.017), (-0.03, 0.017), (-0.075, 0.019))]
    add_loft(bm, hilt_rings, cap_bottom=True, cap_top=True, mat_idx=3)  # leather

    # Aggressive swept double-hook crossguard
    guard_rings = [
        [(-0.016, -0.072, -0.088), (0.016, -0.072, -0.088), (0.012, -0.108, -0.105), (-0.012, -0.108, -0.105)],
        [(-0.022, -0.068, -0.032), (0.022, -0.068, -0.032), (0.022, -0.112, -0.036), (-0.022, -0.112, -0.036)],
        [(-0.022, -0.068,  0.032), (0.022, -0.068,  0.032), (0.022, -0.112,  0.036), (-0.022, -0.112,  0.036)],
        [(-0.016, -0.072,  0.088), (0.016, -0.072,  0.088), (0.012, -0.116,  0.110), (-0.012, -0.116,  0.110)],
    ]
    add_loft(bm, guard_rings, cap_bottom=True, cap_top=True, mat_idx=0)  # obsidian

    # Swept Curved Jambiya / Crescent Blade extending along -Y with dramatic upward belly curve!
    # (y, z_center, half_thick_x, half_width_z)
    blade_curve = [
        (-0.110,  0.000, 0.014, 0.034),  # ricasso
        (-0.200,  0.010, 0.013, 0.044),  # notched fuller swell
        (-0.310,  0.036, 0.012, 0.042),  # sweeping crescent curve
        (-0.430,  0.082, 0.010, 0.032),
        (-0.535,  0.145, 0.006, 0.016),
        (-0.600,  0.205, 0.002, 0.002),  # wicked needle tip!
    ]
    b_rings = []
    for (y, zc, tx, wz) in blade_curve:
        b_rings.append([
            (0.0, y, zc - wz),  # outer keen edge
            (tx,  y, zc),       # right ridge
            (0.0, y, zc + wz),  # inner hooked spine
            (-tx, y, zc),       # left ridge
        ])
    add_loft(bm, b_rings, cap_bottom=True, cap_top=True, mat_idx=2)  # steel_blade

    return build_mesh_obj(
        name, bm,
        [mats["obsidian"], mats["steel_trim"], mats["steel_blade"], mats["leather"]],
        smooth_angle=28.0
    )


def _scaled(obj, k):
    obj.data.transform(Matrix.Scale(k, 4))   # Prop has no scale: bake it into the mesh
    return obj


def build(kit, mats):
    return {
        "parts": build_body_and_armor(mats),
        "props": [
            # forward grip, crescent blades sweeping down-forward and outward (1.3x for the 52 deg camera);
            # rotations solved to match the approved preview under the kit Idle
            Prop(_scaled(build_curved_dagger("Equip_AssassinDagger_R", mats), 1.3), "Socket_Hand_R",
                 (-0.372, -0.042, 0.790), (62.0, -11.3, -21.8)),
            Prop(_scaled(build_curved_dagger("Equip_AssassinDagger_L", mats), 1.3), "Socket_Hand_L",
                 (0.372, -0.042, 0.790), (54.0, -7.7, 67.3)),
        ],
    }


def animate(P):
    default_animations(P, ANIM_STYLE)
    # Attack_DualSlash: right blade cuts across, then the left answers.
    P.keyframes("Attack_DualSlash", [
        (1, {}, {}),
        (5, {"Spine": (8, -20, 0), "Chest": (6, -16, 0), "UpperArm_R": (40, 10, -45), "Forearm_R": (40, 0, 0),
              "UpperArm_L": (15, 0, 15), "Forearm_L": (40, 0, 0), "Thigh_L": (15, 0, 5), "Shin_L": (-20, 0, 0),
              "Thigh_R": (-10, 0, -5), "Shin_R": (-15, 0, 0)}, {"Pelvis": (0, -0.06, 0)}),
        (9, {"Spine": (12, 24, 0), "Chest": (8, 20, 0), "UpperArm_R": (85, -10, 25), "Forearm_R": (10, 0, 0),
              "UpperArm_L": (10, 0, 35), "Forearm_L": (45, 0, 0), "Thigh_L": (20, 0, 5), "Shin_L": (-25, 0, 0),
              "Thigh_R": (-12, 0, -5), "Shin_R": (-18, 0, 0), "Cape_01": (-10, 0, 0)}, {"Pelvis": (0, -0.08, 0.06)}),
        (14, {"Spine": (12, -24, 0), "Chest": (8, -20, 0), "UpperArm_L": (85, 10, -25), "Forearm_L": (10, 0, 0),
               "UpperArm_R": (10, 0, -35), "Forearm_R": (45, 0, 0), "Thigh_L": (20, 0, 5), "Shin_L": (-25, 0, 0),
               "Thigh_R": (-12, 0, -5), "Shin_R": (-18, 0, 0), "Cape_01": (-12, 0, 0)}, {"Pelvis": (0, -0.08, 0.08)}),
        (24, {}, {}),
    ])
    # Shadowstep_Eviscerate: coil low, lunge forward, both blades scissor across the target.
    coil = {"Spine": (25, 0, 0), "Chest": (12, 0, 0), "Head": (-20, 0, 0),
             "UpperArm_L": (-35, 0, 35), "Forearm_L": (30, 0, 0), "UpperArm_R": (-35, 0, -35), "Forearm_R": (30, 0, 0),
             "Thigh_L": (45, 0, 8), "Shin_L": (-70, 0, 0), "Thigh_R": (-5, 0, -8), "Shin_R": (-55, 0, 0),
             "Cape_01": (-6, 0, 0)}
    strike = {"Spine": (30, 0, 0), "Chest": (10, 0, 0), "Head": (-22, 0, 0),
               "UpperArm_L": (85, 0, -30), "Forearm_L": (15, 0, 0), "UpperArm_R": (85, 0, 30), "Forearm_R": (15, 0, 0),
               "Thigh_L": (55, 0, 5), "Shin_L": (-35, 0, 0), "Thigh_R": (-35, 0, -5), "Shin_R": (-25, 0, 0),
               "Cape_01": (-30, 0, 0), "Cape_02": (-15, 0, 0), "Cape_03": (-10, 0, 0)}
    P.keyframes("Shadowstep_Eviscerate", [
        (1, {}, {}),
        (8, coil, {"Pelvis": (0, -0.20, -0.04)}),
        (13, strike, {"Pelvis": (0, -0.14, 0.45)}),
        (22, strike, {"Pelvis": (0, -0.14, 0.48)}),
        (34, {}, {}),
    ])
