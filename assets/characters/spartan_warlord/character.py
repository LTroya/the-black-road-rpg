"""
Spartan Warlord — obsidian hoplite with crimson cape, round shield and sword (rig_spartan_warlord).

Ported from the original standalone build_spartan_warlord.py: the modeling functions below are
copied verbatim (same vertices), while rig, skinning, animations, renders and .glb export now
come from the shared kit. Signature move: Shield_Bash.
"""

import math

import bmesh
from mathutils import Euler, Matrix, Vector

from brkit import (Prop, add_loft, add_strap_segment, build_mesh_obj, default_animations, ellipse_ring,
                   link_object, make_gradient_cloth_material, make_material, mirror_sides)

NAME = "spartan_warlord"
ANIM_STYLE = "one_hand"
RENDER_PREFIX = "spartan"
LOG_TAG = "SpartanWarlord"
RIG_NAME = "Rig_SpartanWarlord"

# Shield socket sits on the outer left forearm (shield strapped on, not held by the hand).
RIG = {"Socket_Hand_L": ((0.428, -0.025, 0.905), (0.560, -0.025, 0.905), "Forearm_L", False, False)}


def materials(kit):
    return create_materials()


def create_materials():
    return {
        "obsidian": make_material("Mat_ObsidianSteel", (0.062, 0.070, 0.092), metallic=0.88, roughness=0.28, coat=0.15),
        "obsidian_dark": make_material("Mat_ObsidianDark", (0.032, 0.036, 0.048), metallic=0.82, roughness=0.38),
        "steel_trim": make_material("Mat_SteelTrim", (0.34, 0.38, 0.45), metallic=0.94, roughness=0.20),
        "steel_blade": make_material("Mat_SteelBlade", (0.62, 0.67, 0.74), metallic=0.96, roughness=0.16),
        "visor": make_material("Mat_VisorVoid", (0.008, 0.009, 0.012), metallic=0.0, roughness=0.96),
        # Deep blood crimson (stays rich ruby/crimson under AgX rather than washing out to coral!)
        "crimson_cape": make_gradient_cloth_material(
            "Mat_CrimsonCape",
            top_color=(0.24, 0.012, 0.016),
            bottom_color=(0.075, 0.005, 0.008),
            roughness=0.80,
        ),
        "crimson_plume": make_material("Mat_CrimsonPlume", (0.32, 0.014, 0.018), metallic=0.0, roughness=0.68, sheen=0.3),
        "shield_red": make_material("Mat_ShieldCrimson", (0.20, 0.014, 0.018), metallic=0.16, roughness=0.36, coat=0.15),
        "leather": make_material("Mat_DarkLeather", (0.11, 0.058, 0.036), metallic=0.04, roughness=0.78),
        "cloth": make_material("Mat_UnderCloth", (0.042, 0.044, 0.054), metallic=0.0, roughness=0.90),
    }


# ---------------------------------------------------------------------------
# Unique geometry (verbatim from build_spartan_warlord.py)
# ---------------------------------------------------------------------------

def build_body_and_armor(mats):
    parts = {}

    # ------------------------------------------------------------------
    # 1. SCULPTED ANATOMICAL CUIRASS + WAIST PLATES + DRAPED NECK SCARF
    # ------------------------------------------------------------------
    bm = bmesh.new()
    # Heroic V-taper obsidian breastplate with sculpted pec & ab definition
    torso_profile = [
        # (z,     rx,    ry,    cy,    front_b, back_b, pec_split)
        (0.955, 0.165, 0.122,  0.004,  0.012,  0.008,  0.000),  # waist under belt
        (1.035, 0.158, 0.118,  0.002,  0.018,  0.010,  0.004),  # cinched athletic waist
        (1.125, 0.188, 0.132, -0.002,  0.026,  0.014,  0.010),  # ribcage
        (1.215, 0.232, 0.148, -0.006,  0.028,  0.020,  0.028),  # lower pec shelf
        (1.310, 0.252, 0.154, -0.004,  0.032,  0.026,  0.032),  # broad heroic chest
        (1.395, 0.238, 0.142,  0.000,  0.020,  0.024,  0.014),  # upper chest
        (1.455, 0.185, 0.120,  0.004,  0.010,  0.016,  0.000),  # collarbone gorget
        (1.495, 0.108, 0.098,  0.005,  0.004,  0.006,  0.000),  # neck ring
    ]
    rings = [ellipse_ring(0.0, cy, z, rx, ry, segs=16, front_bulge=fb, back_bulge=bb, pec_split=ps)
             for (z, rx, ry, cy, fb, bb, ps) in torso_profile]
    add_loft(bm, rings, cap_bottom=True, cap_top=True, mat_idx=0)  # obsidian

    # Sculpted curved V-plate chest armor trim (under-pec chevron + side ribs)
    for z_band, r_scale, front_y in ((1.195, 1.03, -0.188), (1.095, 1.04, -0.160)):
        band_pts = [
            (-0.185 * r_scale, -0.055, z_band + 0.025),
            (-0.110 * r_scale, front_y + 0.025, z_band + 0.005),
            ( 0.000,           front_y - 0.010, z_band - 0.022),
            ( 0.110 * r_scale, front_y + 0.025, z_band + 0.005),
            ( 0.185 * r_scale, -0.055, z_band + 0.025),
        ]
        for i in range(len(band_pts) - 1):
            p0, p1 = Vector(band_pts[i]), Vector(band_pts[i + 1])
            mid = (p0 + p1) * 0.5
            vec = p1 - p0
            rot = vec.to_track_quat('X', 'Z').to_matrix().to_4x4()
            bmesh.ops.create_cube(
                bm, size=1.0,
                matrix=Matrix.Translation(mid) @ rot @ Matrix.Diagonal((vec.length + 0.010, 0.018, 0.018, 1.0))
            )
            for f in bm.faces[-6:]:
                f.material_index = 1  # steel_trim

    # Armored Neck Collar / Dark Under-neck
    neck_rings = [
        ellipse_ring(0.0, 0.005, 1.46, 0.082, 0.082, segs=10),
        ellipse_ring(0.0, 0.002, 1.59, 0.074, 0.076, segs=10),
    ]
    add_loft(bm, neck_rings, cap_bottom=True, cap_top=True, mat_idx=3)  # cloth

    # Draped Pleated Crimson Collar Scarf (organic asymmetric sweep over right clasp!)
    scarf_segs = 18
    scarf_rows = [
        (1.405, 0.228, 0.160, 0.045),
        (1.448, 0.212, 0.152, 0.036),
        (1.485, 0.168, 0.132, 0.022),
        (1.512, 0.118, 0.112, 0.010),
    ]
    s_rings = []
    for ri, (z, rx, ry, fb) in enumerate(scarf_rows):
        ring = []
        for i in range(scarf_segs):
            a = (2.0 * math.pi * i) / scarf_segs
            ca, sa = math.cos(a), math.sin(a)
            # Asymmetric dip across front chest (lower on right clasp side)
            dip = -0.042 * max(0.0, -sa) * (1.0 - 0.35 * ca) if ri == 0 else (-0.020 * max(0.0, -sa) if ri == 1 else 0.0)
            wrinkle = math.sin(a * 5.0 + ri * 1.1) * 0.007
            x = ca * (rx + wrinkle)
            y = sa * (ry + wrinkle) - (max(0.0, -sa) ** 1.6) * fb
            ring.append((x, y, z + dip))
        s_rings.append(ring)
    add_loft(bm, s_rings, cap_bottom=True, cap_top=True, mat_idx=2)  # crimson_cape

    # Circular Steel Cape Clasp on right upper chest (-X, -Y)
    bmesh.ops.create_cone(
        bm, cap_ends=True, cap_tris=False, segments=14,
        radius1=0.042, radius2=0.036, depth=0.026,
        matrix=Matrix.Translation((-0.145, -0.158, 1.405)) @ Matrix.Rotation(math.radians(75), 4, 'X') @ Matrix.Rotation(math.radians(-26), 4, 'Z')
    )
    for f in bm.faces[-16:]:
        f.material_index = 1

    # Leather Double War-Belt + Diagonal Strap + Steel Buckle
    belt_rings = [
        ellipse_ring(0.0, 0.002, 0.935, 0.184, 0.142, segs=16, front_bulge=0.018),
        ellipse_ring(0.0, 0.002, 1.025, 0.180, 0.138, segs=16, front_bulge=0.018),
    ]
    add_loft(bm, belt_rings, cap_bottom=True, cap_top=True, mat_idx=4)  # leather

    # Belt buckle frame
    bmesh.ops.create_cube(
        bm, size=1.0,
        matrix=Matrix.Translation((0.0, -0.158, 0.985)) @ Matrix.Diagonal((0.082, 0.032, 0.072, 1.0))
    )
    for f in bm.faces[-6:]:
        f.material_index = 1

    parts["Torso"] = (
        build_mesh_obj("Mesh_Torso", bm,
                       [mats["obsidian"], mats["steel_trim"], mats["crimson_cape"], mats["cloth"], mats["leather"]],
                       smooth_angle=36.0),
        "torso"
    )

    # ------------------------------------------------------------------
    # 2. CORINTHIAN SPARTAN HELMET + NOTCHED BLOOD-CRIMSON PLUME
    # ------------------------------------------------------------------
    bm = bmesh.new()
    # Dark shadowed inner visor void
    bmesh.ops.create_uvsphere(
        bm, u_segments=12, v_segments=8, radius=0.098,
        matrix=Matrix.Translation((0.0, -0.005, 1.655)) @ Matrix.Diagonal((0.88, 1.05, 1.18, 1.0))
    )
    for f in bm.faces:
        f.material_index = 2  # visor

    # Sculpted Corinthian Dome
    dome_profile = [
        (1.685, 0.114, 0.136,  0.002, 0.012, 0.016),
        (1.738, 0.120, 0.140,  0.004, 0.008, 0.014),
        (1.790, 0.106, 0.124,  0.006, 0.004, 0.008),
        (1.830, 0.064, 0.076,  0.006, 0.000, 0.002),
        (1.848, 0.018, 0.022,  0.006, 0.000, 0.000),
    ]
    rings = [ellipse_ring(0.0, cy, z, rx, ry, segs=16, front_bulge=fb, back_bulge=bb)
             for (z, rx, ry, cy, fb, bb) in dome_profile]
    add_loft(bm, rings, cap_bottom=True, cap_top=True, mat_idx=0)

    # Sharp V-brow ridge
    brow_pts = [
        (-0.110, -0.045, 1.698), (-0.068, -0.128, 1.702), (0.0, -0.154, 1.680),
        (0.068, -0.128, 1.702), (0.110, -0.045, 1.698),
    ]
    for i in range(len(brow_pts) - 1):
        p0, p1 = Vector(brow_pts[i]), Vector(brow_pts[i + 1])
        mid = (p0 + p1) * 0.5
        vec = p1 - p0
        rot = vec.to_track_quat('X', 'Z').to_matrix().to_4x4()
        bmesh.ops.create_cube(
            bm, size=1.0,
            matrix=Matrix.Translation(mid) @ rot @ Matrix.Diagonal((vec.length + 0.012, 0.024, 0.022, 1.0))
        )
        for f in bm.faces[-6:]:
            f.material_index = 1

    # Nose guard
    nose_rings = [
        [(-0.017, -0.144, 1.692), (0.017, -0.144, 1.692), (0.013, -0.120, 1.692), (-0.013, -0.120, 1.692)],
        [(-0.013, -0.148, 1.635), (0.013, -0.148, 1.635), (0.009, -0.122, 1.635), (-0.009, -0.122, 1.635)],
        [(-0.005, -0.138, 1.588), (0.005, -0.138, 1.588), (0.004, -0.120, 1.588), (-0.004, -0.120, 1.588)],
    ]
    add_loft(bm, nose_rings, cap_bottom=True, cap_top=True, mat_idx=1)

    # Corinthian Cheek Plates
    for side in (-1.0, 1.0):
        cheek_rings = [
            [(side * 0.114,  0.035, 1.694), (side * 0.118, -0.058, 1.690),
             (side * 0.100, -0.118, 1.674), (side * 0.088, -0.092, 1.674),
             (side * 0.096,  0.025, 1.694)],
            [(side * 0.106,  0.028, 1.615), (side * 0.108, -0.070, 1.610),
             (side * 0.044, -0.136, 1.600), (side * 0.034, -0.110, 1.600),
             (side * 0.086,  0.018, 1.615)],
            [(side * 0.094,  0.020, 1.545), (side * 0.084, -0.066, 1.540),
             (side * 0.028, -0.124, 1.532), (side * 0.022, -0.102, 1.535),
             (side * 0.076,  0.012, 1.545)],
        ]
        if side < 0:
            cheek_rings = [list(reversed(r)) for r in cheek_rings]
        add_loft(bm, cheek_rings, cap_bottom=True, cap_top=True, mat_idx=0)

    # Back neck guard flare
    neck_guard_rings = [
        [(-0.108, 0.025, 1.694), (-0.084, 0.128, 1.694), (0.0, 0.148, 1.694), (0.084, 0.128, 1.694), (0.108, 0.025, 1.694),
         (0.088, 0.025, 1.694), (0.068, 0.108, 1.694), (0.0, 0.125, 1.694), (-0.068, 0.108, 1.694), (-0.088, 0.025, 1.694)],
        [(-0.106, 0.025, 1.610), (-0.088, 0.135, 1.608), (0.0, 0.158, 1.605), (0.088, 0.135, 1.608), (0.106, 0.025, 1.610),
         (0.086, 0.025, 1.610), (0.070, 0.115, 1.608), (0.0, 0.135, 1.605), (-0.070, 0.115, 1.608), (-0.086, 0.025, 1.610)],
        [(-0.112, 0.032, 1.550), (-0.098, 0.152, 1.546), (0.0, 0.178, 1.542), (0.098, 0.152, 1.546), (0.112, 0.032, 1.550),
         (0.090, 0.032, 1.550), (0.078, 0.130, 1.546), (0.0, 0.154, 1.542), (-0.078, 0.130, 1.546), (-0.090, 0.032, 1.550)],
    ]
    add_loft(bm, neck_guard_rings, cap_bottom=True, cap_top=True, mat_idx=0)

    # Metallic Crest Holder Spine
    holder_pts = [
        (-0.098, 1.778), (-0.055, 1.838), (0.008, 1.862), (0.075, 1.842),
        (0.128, 1.785), (0.155, 1.705), (0.168, 1.612),
    ]
    holder_rings = [[(-0.020, hy, hz - 0.022), (0.020, hy, hz - 0.022),
                     (0.015, hy, hz + 0.024), (-0.015, hy, hz + 0.024)]
                    for (hy, hz) in holder_pts]
    add_loft(bm, holder_rings, cap_bottom=True, cap_top=True, mat_idx=1)

    # Iconic Swept Blood-Crimson Plume with sculpted jagged bristle crest tufts!
    plume_spine = [
        # (inner_y, inner_z, outer_y, outer_z, wi, wo)
        (-0.118, 1.788, -0.168, 1.945, 0.012, 0.020),
        (-0.085, 1.828, -0.115, 2.025, 0.014, 0.028),
        (-0.045, 1.855, -0.060, 2.010, 0.015, 0.024),  # bristle notch
        ( 0.005, 1.872,  0.005, 2.095, 0.016, 0.034),  # high apex tuft
        ( 0.055, 1.862,  0.085, 2.035, 0.015, 0.026),  # notch
        ( 0.105, 1.832,  0.165, 2.015, 0.014, 0.030),  # back sweep
        ( 0.148, 1.775,  0.235, 1.905, 0.013, 0.026),
        ( 0.172, 1.690,  0.268, 1.775, 0.011, 0.022),
        ( 0.182, 1.598,  0.258, 1.625, 0.008, 0.016),
        ( 0.186, 1.535,  0.220, 1.495, 0.004, 0.006),
    ]
    plume_rings = [[(-wi, iy, iz), (wi, iy, iz), (wo, oy, oz), (-wo, oy, oz)]
                   for (iy, iz, oy, oz, wi, wo) in plume_spine]
    add_loft(bm, plume_rings, cap_bottom=True, cap_top=True, mat_idx=3)

    parts["Head"] = (
        build_mesh_obj("Mesh_Helmet", bm,
                       [mats["obsidian"], mats["steel_trim"], mats["visor"], mats["crimson_plume"]],
                       smooth_angle=34.0),
        "head"
    )

    # ------------------------------------------------------------------
    # 3. LAYERED SPARTAN PAULDRONS (Left +X, Right -X)
    # ------------------------------------------------------------------
    for side_name, s in (("L", 1.0), ("R", -1.0)):
        bm = bmesh.new()
        tiers = [
            (s * 0.252, 1.472, 1.355, 0.125, 0.144, 0),
            (s * 0.282, 1.385, 1.292, 0.112, 0.130, 0),
            (s * 0.298, 1.312, 1.235, 0.100, 0.114, 1),
        ]
        for (cx, zt, zb, rx, ry, m_idx) in tiers:
            r_top = ellipse_ring(cx - s * 0.022, 0.0, zt, rx * 0.72, ry * 0.78, segs=12)
            r_mid = ellipse_ring(cx + s * 0.008, 0.0, (zt + zb) * 0.52, rx * 1.06, ry * 1.04, segs=12)
            r_bot = ellipse_ring(cx + s * 0.016, 0.0, zb, rx * 0.96, ry * 0.92, segs=12)
            add_loft(bm, [r_bot, r_mid, r_top], cap_bottom=True, cap_top=True, mat_idx=m_idx)

        # Steel top crest ridge on pauldron
        bmesh.ops.create_cube(
            bm, size=1.0,
            matrix=Matrix.Translation((s * 0.252, 0.0, 1.478)) @ Matrix.Rotation(math.radians(s * -16), 4, 'Y') @ Matrix.Diagonal((0.145, 0.032, 0.022, 1.0))
        )
        for f in bm.faces[-6:]:
            f.material_index = 1

        parts[f"Pauldron_{side_name}"] = (
            build_mesh_obj(f"Mesh_Pauldron_{side_name}", bm, [mats["obsidian"], mats["steel_trim"]], smooth_angle=36.0),
            f"upperarm_{side_name.lower()}"
        )

    # ------------------------------------------------------------------
    # 4. ARMS (Natural relaxed A-pose ~15 deg outward, beefy proportions)
    # ------------------------------------------------------------------
    for side_name, s in (("L", 1.0), ("R", -1.0)):
        # Upper Arm
        bm = bmesh.new()
        ua_rings = [
            ellipse_ring(s * 0.240, 0.004, 1.370, 0.072, 0.076, segs=10),
            ellipse_ring(s * 0.285, 0.006, 1.225, 0.068, 0.072, segs=10),
            ellipse_ring(s * 0.325, 0.012, 1.085, 0.060, 0.062, segs=10),
        ]
        add_loft(bm, ua_rings, cap_bottom=True, cap_top=True, mat_idx=0)  # cloth
        # Steel elbow cop
        bmesh.ops.create_uvsphere(
            bm, u_segments=10, v_segments=6, radius=0.068,
            matrix=Matrix.Translation((s * 0.332, 0.024, 1.082)) @ Matrix.Diagonal((0.95, 1.05, 1.15, 1.0))
        )
        for f in bm.faces[-60:]:
            f.material_index = 1  # obsidian
        parts[f"UpperArm_{side_name}"] = (
            build_mesh_obj(f"Mesh_UpperArm_{side_name}", bm, [mats["cloth"], mats["obsidian"]], smooth_angle=38.0),
            f"upperarm_{side_name.lower()}"
        )

        # Forearm Vambrace Gauntlet
        bm = bmesh.new()
        fa_rings = [
            ellipse_ring(s * 0.328,  0.008, 1.070, 0.070, 0.074, segs=10),
            ellipse_ring(s * 0.355, -0.012, 0.955, 0.062, 0.066, segs=10),
            ellipse_ring(s * 0.378, -0.028, 0.845, 0.048, 0.050, segs=10),
        ]
        add_loft(bm, fa_rings, cap_bottom=True, cap_top=True, mat_idx=0)  # obsidian
        cuff_rings = [
            ellipse_ring(s * 0.324, 0.010, 1.084, 0.076, 0.078, segs=10),
            ellipse_ring(s * 0.330, 0.006, 1.054, 0.074, 0.076, segs=10),
        ]
        add_loft(bm, cuff_rings, cap_bottom=True, cap_top=True, mat_idx=1)  # steel_trim
        parts[f"Forearm_{side_name}"] = (
            build_mesh_obj(f"Mesh_Forearm_{side_name}", bm, [mats["obsidian"], mats["steel_trim"]], smooth_angle=36.0),
            f"forearm_{side_name.lower()}"
        )

        # Armored Fist
        bm = bmesh.new()
        bmesh.ops.create_cube(
            bm, size=1.0,
            matrix=Matrix.Translation((s * 0.392, -0.038, 0.795)) @ Matrix.Rotation(math.radians(s * 10), 4, 'Y') @ Matrix.Diagonal((0.092, 0.098, 0.114, 1.0))
        )
        bmesh.ops.bevel(bm, geom=bm.edges[:], offset=0.016, segments=2, affect='EDGES')
        for f in bm.faces:
            f.material_index = 0
        parts[f"Hand_{side_name}"] = (
            build_mesh_obj(f"Mesh_Hand_{side_name}", bm, [mats["obsidian"], mats["steel_trim"]], smooth_angle=40.0),
            f"hand_{side_name.lower()}"
        )

    # ------------------------------------------------------------------
    # 5. PELVIS, 3-TIER SEGMENTED HIP TASSETS & TATTERED CRIMSON TABARD
    # ------------------------------------------------------------------
    bm = bmesh.new()
    pelvis_rings = [
        ellipse_ring(0.0, 0.004, 0.820, 0.174, 0.134, segs=14),
        ellipse_ring(0.0, 0.004, 0.955, 0.178, 0.136, segs=14),
    ]
    add_loft(bm, pelvis_rings, cap_bottom=True, cap_top=True, mat_idx=2)

    # Segmented steel hip tassets (all 3 tiers obsidian steel with subtle rim bevel)
    for s in (-1.0, 1.0):
        for tier in range(3):
            zt = 0.945 - tier * 0.092
            zb = zt - 0.086
            flare = tier * 0.018
            t_rings = [
                [(s * (0.095 + flare * 0.4), -0.148 - flare * 0.3, zt),
                 (s * (0.194 + flare),       -0.082 - flare * 0.2, zt),
                 (s * (0.212 + flare),        0.045,               zt),
                 (s * (0.160 + flare * 0.7),  0.128 + flare * 0.2, zt),
                 (s * (0.138 + flare * 0.7),  0.106 + flare * 0.2, zt),
                 (s * (0.186 + flare),        0.038,               zt),
                 (s * (0.170 + flare),       -0.068 - flare * 0.2, zt),
                 (s * (0.088 + flare * 0.4), -0.124 - flare * 0.3, zt)],
                [(s * (0.104 + flare * 0.5), -0.156 - flare * 0.3, zb),
                 (s * (0.206 + flare),       -0.088 - flare * 0.2, zb),
                 (s * (0.226 + flare),        0.052,               zb),
                 (s * (0.172 + flare * 0.7),  0.136 + flare * 0.2, zb),
                 (s * (0.150 + flare * 0.7),  0.114 + flare * 0.2, zb),
                 (s * (0.198 + flare),        0.044,               zb),
                 (s * (0.182 + flare),       -0.076 - flare * 0.2, zb),
                 (s * (0.096 + flare * 0.5), -0.132 - flare * 0.3, zb)],
            ]
            if s < 0:
                t_rings = [list(reversed(r)) for r in t_rings]
            add_loft(bm, t_rings, cap_bottom=True, cap_top=True, mat_idx=0)

    # Tattered Blood-Crimson Front Tabard
    tabard_cols = 7
    tabard_rows = [
        (0.955, -0.152, 0.088, 0.0),
        (0.830, -0.165, 0.098, 0.0),
        (0.695, -0.175, 0.108, 0.0),
        (0.540, -0.180, 0.116, 1.0),
    ]
    tatter_offsets = [0.02, -0.055, 0.015, -0.075, 0.020, -0.050, 0.01]
    grid_front, grid_back = [], []
    for (z, y, half_w, is_bot) in tabard_rows:
        rf, rb = [], []
        for ci in range(tabard_cols):
            u = (ci / (tabard_cols - 1)) * 2.0 - 1.0
            x = u * half_w
            dz = tatter_offsets[ci] if is_bot > 0.5 else 0.0
            fold_y = math.sin(u * math.pi * 2.0) * 0.008
            curve_y = y + (u * u) * 0.018 + fold_y
            rf.append(bm.verts.new(Vector((x, curve_y, z + dz))))
            rb.append(bm.verts.new(Vector((x, curve_y + 0.016, z + dz))))
        grid_front.append(rf)
        grid_back.append(rb)
    for r in range(len(grid_front) - 1):
        for c in range(tabard_cols - 1):
            bm.faces.new((grid_front[r][c], grid_front[r][c + 1], grid_front[r + 1][c + 1], grid_front[r + 1][c])).material_index = 3
            bm.faces.new((grid_back[r][c + 1], grid_back[r][c], grid_back[r + 1][c], grid_back[r + 1][c + 1])).material_index = 3
    for r in range(len(grid_front) - 1):
        bm.faces.new((grid_back[r][0], grid_front[r][0], grid_front[r + 1][0], grid_back[r + 1][0])).material_index = 3
        bm.faces.new((grid_front[r][-1], grid_back[r][-1], grid_back[r + 1][-1], grid_front[r + 1][-1])).material_index = 3
    for c in range(tabard_cols - 1):
        bm.faces.new((grid_front[-1][c], grid_front[-1][c + 1], grid_back[-1][c + 1], grid_back[-1][c])).material_index = 3

    parts["Pelvis"] = (
        build_mesh_obj("Mesh_Pelvis", bm,
                       [mats["obsidian"], mats["steel_trim"], mats["cloth"], mats["crimson_cape"]],
                       smooth_angle=36.0),
        "pelvis"
    )

    # ------------------------------------------------------------------
    # 6. LEGS: Muscular Thighs, Diamond Knee Cops, Sculpted Greaves, Boots
    # ------------------------------------------------------------------
    for side_name, s in (("L", 1.0), ("R", -1.0)):
        bm = bmesh.new()
        th_rings = [
            ellipse_ring(s * 0.128,  0.002, 0.875, 0.106, 0.114, segs=12),
            ellipse_ring(s * 0.145, -0.005, 0.695, 0.098, 0.105, segs=12),
            ellipse_ring(s * 0.158, -0.012, 0.540, 0.078, 0.084, segs=12),
        ]
        add_loft(bm, th_rings, cap_bottom=True, cap_top=True, mat_idx=0)
        parts[f"Thigh_{side_name}"] = (
            build_mesh_obj(f"Mesh_Thigh_{side_name}", bm, [mats["leather"]], smooth_angle=42.0),
            f"thigh_{side_name.lower()}"
        )

        bm = bmesh.new()
        shin_rings = [
            ellipse_ring(s * 0.158, -0.010, 0.535, 0.086, 0.092, segs=12, front_bulge=0.024),
            ellipse_ring(s * 0.164,  0.002, 0.360, 0.092, 0.104, segs=12, front_bulge=0.032, back_bulge=0.022),
            ellipse_ring(s * 0.170,  0.008, 0.175, 0.070, 0.080, segs=12, front_bulge=0.020),
            ellipse_ring(s * 0.172,  0.006, 0.118, 0.062, 0.072, segs=12),
        ]
        add_loft(bm, shin_rings, cap_bottom=True, cap_top=True, mat_idx=0)

        # Sharp sculpted diamond knee guard with raised steel crest
        knee_rings = [
            [(s * 0.158 - 0.058, -0.080, 0.562), (s * 0.158, -0.128, 0.595), (s * 0.158 + 0.058, -0.080, 0.562), (s * 0.158, -0.058, 0.572)],
            [(s * 0.158 - 0.068, -0.084, 0.505), (s * 0.158, -0.142, 0.505), (s * 0.158 + 0.068, -0.084, 0.505), (s * 0.158, -0.062, 0.505)],
            [(s * 0.158 - 0.044, -0.076, 0.440), (s * 0.158, -0.118, 0.430), (s * 0.158 + 0.044, -0.076, 0.440), (s * 0.158, -0.058, 0.440)],
        ]
        add_loft(bm, knee_rings, cap_bottom=True, cap_top=True, mat_idx=1)

        parts[f"Shin_{side_name}"] = (
            build_mesh_obj(f"Mesh_Shin_{side_name}", bm, [mats["obsidian"], mats["steel_trim"]], smooth_angle=34.0),
            f"shin_{side_name.lower()}"
        )

        # Grounded heavy armored sabaton boot
        bm = bmesh.new()
        boot_rings = [
            [(s * 0.172 - 0.064,  0.082, 0.000), (s * 0.172 + 0.064,  0.082, 0.000),
             (s * 0.172 + 0.070, -0.115, 0.000), (s * 0.172 + 0.040, -0.205, 0.000),
             (s * 0.172 - 0.040, -0.205, 0.000), (s * 0.172 - 0.070, -0.115, 0.000)],
            [(s * 0.172 - 0.062,  0.078, 0.070), (s * 0.172 + 0.062,  0.078, 0.070),
             (s * 0.172 + 0.064, -0.100, 0.068), (s * 0.172 + 0.032, -0.180, 0.048),
             (s * 0.172 - 0.032, -0.180, 0.048), (s * 0.172 - 0.064, -0.100, 0.068)],
            [(s * 0.172 - 0.058,  0.068, 0.130), (s * 0.172 + 0.058,  0.068, 0.130),
             (s * 0.172 + 0.054, -0.062, 0.124), (s * 0.172 + 0.028, -0.095, 0.112),
             (s * 0.172 - 0.028, -0.095, 0.112), (s * 0.172 - 0.054, -0.062, 0.124)],
        ]
        add_loft(bm, boot_rings, cap_bottom=True, cap_top=True, mat_idx=0)
        parts[f"Foot_{side_name}"] = (
            build_mesh_obj(f"Mesh_Foot_{side_name}", bm, [mats["obsidian"], mats["steel_trim"]], smooth_angle=34.0),
            f"foot_{side_name.lower()}"
        )

    # ------------------------------------------------------------------
    # 7. DRAMATIC PLEATED & TATTERED BLOOD-CRIMSON WAR-CAPE
    # ------------------------------------------------------------------
    bm = bmesh.new()
    cols = 15
    cape_rows = [
        # (z,     base_y, half_w, fold_amp, bow_y)
        (1.455, 0.142, 0.220, 0.010, 0.028),
        (1.255, 0.196, 0.295, 0.026, 0.036),
        (0.990, 0.242, 0.365, 0.038, 0.044),
        (0.700, 0.288, 0.430, 0.048, 0.052),
        (0.430, 0.340, 0.490, 0.056, 0.060),
        (0.215, 0.395, 0.535, 0.062, 0.068),
    ]
    hem_tatters = [0.03, -0.06, 0.05, -0.07, 0.02, -0.04, 0.07, -0.09, 0.04, -0.06, 0.06, -0.08, 0.02, -0.05, 0.03]
    thick = 0.016
    front_grid, back_grid = [], []
    for ri, (z, base_y, hw, amp, bow) in enumerate(cape_rows):
        rf, rb = [], []
        for ci in range(cols):
            u = (ci / (cols - 1)) * 2.0 - 1.0
            x = u * hw
            # Rich sculptural vertical drapery pleats
            fold = math.sin(u * math.pi * 3.5) * amp + math.cos(u * math.pi * 2.0) * amp * 0.35
            arch = (1.0 - u * u) * bow
            y = base_y + arch + fold
            dz = hem_tatters[ci] if ri == len(cape_rows) - 1 else (hem_tatters[ci] * 0.30 if ri == len(cape_rows) - 2 else 0.0)
            rf.append(bm.verts.new(Vector((x, y - thick * 0.5, z + dz))))
            rb.append(bm.verts.new(Vector((x, y + thick * 0.5, z + dz))))
        front_grid.append(rf)
        back_grid.append(rb)

    for r in range(len(cape_rows) - 1):
        for c in range(cols - 1):
            bm.faces.new((back_grid[r][c], back_grid[r][c + 1], back_grid[r + 1][c + 1], back_grid[r + 1][c])).material_index = 0
            bm.faces.new((front_grid[r][c + 1], front_grid[r][c], front_grid[r + 1][c], front_grid[r + 1][c + 1])).material_index = 0
    for r in range(len(cape_rows) - 1):
        bm.faces.new((front_grid[r][0], back_grid[r][0], back_grid[r + 1][0], front_grid[r + 1][0])).material_index = 0
        bm.faces.new((back_grid[r][-1], front_grid[r][-1], front_grid[r + 1][-1], back_grid[r + 1][-1])).material_index = 0
    for c in range(cols - 1):
        bm.faces.new((back_grid[-1][c], back_grid[-1][c + 1], front_grid[-1][c + 1], front_grid[-1][c])).material_index = 0
        bm.faces.new((front_grid[0][c], front_grid[0][c + 1], back_grid[0][c + 1], back_grid[0][c])).material_index = 0

    parts["Cape"] = (
        build_mesh_obj("Mesh_Cape", bm, [mats["crimson_cape"]], smooth_angle=58.0),
        "cape"
    )

    return parts


def build_shield(mats):
    """Large round riveted crimson & obsidian-steel hoplite shield (diameter ~0.78m), outer face +X."""
    bm = bmesh.new()
    segs = 24
    profile = [
        (0.098, 0.001, 1),
        (0.090, 0.062, 1),
        (0.062, 0.110, 1),
        (0.056, 0.130, 2),
        (0.042, 0.250, 2),
        (0.014, 0.340, 2),
        (0.022, 0.356, 0),
        (0.020, 0.396, 0),
        (-0.024, 0.396, 0),
        (-0.026, 0.345, 0),
        (0.004, 0.250, 3),
        (0.022, 0.001, 3),
    ]
    rings = []
    for (xo, r, _m) in profile:
        rings.append([bm.verts.new(Vector((xo, math.cos(2 * math.pi * i / segs) * r, math.sin(2 * math.pi * i / segs) * r)))
                      for i in range(segs)])
    for ri in range(len(rings) - 1):
        r0, r1 = rings[ri], rings[ri + 1]
        m_idx = profile[ri][2]
        for i in range(segs):
            j = (i + 1) % segs
            bm.faces.new((r0[i], r0[j], r1[j], r1[i])).material_index = m_idx

    # Steel rivets around rim & inner boss flange
    for i in range(12):
        a = (2.0 * math.pi * i) / 12
        bmesh.ops.create_icosphere(
            bm, subdivisions=1, radius=0.015,
            matrix=Matrix.Translation((0.026, math.cos(a) * 0.372, math.sin(a) * 0.372))
        )
        for f in bm.faces[-20:]:
            f.material_index = 1

    # Inner grip strap
    bmesh.ops.create_cube(
        bm, size=1.0,
        matrix=Matrix.Translation((-0.035, 0.0, 0.0)) @ Matrix.Diagonal((0.032, 0.16, 0.050, 1.0))
    )
    for f in bm.faces[-6:]:
        f.material_index = 3

    return build_mesh_obj(
        "Equip_HopliteShield", bm,
        [mats["obsidian"], mats["steel_trim"], mats["shield_red"], mats["leather"]],
        smooth_angle=36.0
    )


def build_sword(mats):
    """Sleek Spartan leaf-blade short-greatsword (~1.02m total), blade pointing along -Y."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(
        bm, subdivisions=1, radius=0.030,
        matrix=Matrix.Translation((0.0, 0.135, 0.0)) @ Matrix.Diagonal((0.9, 1.35, 0.9, 1.0))
    )
    for f in bm.faces:
        f.material_index = 1

    hilt_rings = [[(math.cos(2 * math.pi * i / 8) * r, y, math.sin(2 * math.pi * i / 8) * r * 1.2) for i in range(8)]
                  for (y, r) in ((0.112, 0.019), (0.04, 0.021), (-0.03, 0.021), (-0.090, 0.024))]
    add_loft(bm, hilt_rings, cap_bottom=True, cap_top=True, mat_idx=3)

    guard_rings = [
        [(-0.024, -0.090, -0.125), (0.024, -0.090, -0.125), (0.018, -0.132, -0.145), (-0.018, -0.132, -0.145)],
        [(-0.030, -0.085, -0.042), (0.030, -0.085, -0.042), (0.030, -0.138, -0.048), (-0.030, -0.138, -0.048)],
        [(-0.030, -0.085,  0.042), (0.030, -0.085,  0.042), (0.030, -0.138,  0.048), (-0.030, -0.138,  0.048)],
        [(-0.024, -0.090,  0.125), (0.024, -0.090,  0.125), (0.018, -0.132,  0.145), (-0.018, -0.132,  0.145)],
    ]
    add_loft(bm, guard_rings, cap_bottom=True, cap_top=True, mat_idx=0)

    blade_sections = [
        (-0.132, 0.018, 0.040),
        (-0.260, 0.015, 0.034),
        (-0.500, 0.016, 0.054),
        (-0.720, 0.013, 0.046),
        (-0.850, 0.008, 0.020),
        (-0.920, 0.002, 0.002),
    ]
    b_rings = [[(0.0, y, -wz), (tx, y, 0.0), (0.0, y, wz), (-tx, y, 0.0)] for (y, tx, wz) in blade_sections]
    add_loft(bm, b_rings, cap_bottom=True, cap_top=True, mat_idx=2)

    return build_mesh_obj(
        "Equip_SpartanSword", bm,
        [mats["obsidian"], mats["steel_trim"], mats["steel_blade"], mats["leather"]],
        smooth_angle=28.0
    )


def build(kit, mats):
    # Prop rotations solved so shield + sword sit exactly where the approved preview had them
    # under the kit Idle (arms now bend the right way, so the old socket angles no longer apply).
    return {
        "parts": build_body_and_armor(mats),
        "props": [
            Prop(build_shield(mats), "Socket_Hand_L", (0.442, -0.040, 0.915), (-31.9, -14.7, -47.6)),
            Prop(build_sword(mats), "Socket_Hand_R", (-0.392, -0.042, 0.795), (-69.7, 6.8, 19.0)),
        ],
    }


def animate(P):
    default_animations(P, ANIM_STYLE)
    # Shield_Bash: wind up with the torso turned away, then drive the shield forward off the front foot.
    P.keyframes("Shield_Bash", [
        (1, {}, {}),
        (8, {"Spine": (2, 22, 0), "Chest": (0, 18, 0), "Head": (-4, -20, 0),
              "UpperArm_L": (10, 0, 30), "Forearm_L": (55, 0, 0), "UpperArm_R": (-20, 0, 15), "Forearm_R": (25, 0, 8),
              "Thigh_L": (-10, 0, 5), "Shin_L": (-15, 0, 0), "Thigh_R": (-12, 0, -5), "Shin_R": (-20, 0, 0),
              "Cape_01": (-4, 0, 0)}, {"Pelvis": (0, -0.05, -0.03)}),
        (13, {"Spine": (14, -22, 0), "Chest": (10, -18, 0), "Head": (-10, 20, 0),
               "UpperArm_L": (80, 0, 5), "Forearm_L": (25, 0, 0), "UpperArm_R": (-30, 0, 15), "Forearm_R": (30, 0, 8),
               "Thigh_L": (35, 0, 5), "Shin_L": (-25, 0, 0), "Thigh_R": (-25, 0, -5), "Shin_R": (-10, 0, 0),
               "Cape_01": (-14, 0, 0), "Cape_02": (-8, 0, 0)}, {"Pelvis": (0, -0.06, 0.12)}),
        (18, {"Spine": (12, -20, 0), "Chest": (8, -16, 0), "Head": (-8, 18, 0),
               "UpperArm_L": (75, 0, 5), "Forearm_L": (28, 0, 0), "UpperArm_R": (-28, 0, 15), "Forearm_R": (30, 0, 8),
               "Thigh_L": (32, 0, 5), "Shin_L": (-25, 0, 0), "Thigh_R": (-22, 0, -5), "Shin_R": (-10, 0, 0),
               "Cape_01": (-10, 0, 0), "Cape_02": (-6, 0, 0)}, {"Pelvis": (0, -0.06, 0.11)}),
        (30, {}, {}),
    ])
