"""
Cleric — radiant raid healer (rig_cleric).

Refs (assets/characters/cleric/refs/):
  ref_white_priestess.png   ivory robe + gold trim + royal-blue front panel, bell sleeves, banded cap,
                            long blonde hair, ornate gold staff with blue orbs
  ref_navy_cape_bishop.png  tall mitre, sky-blue shoulder capelet, belt + satchel
  ref_sun_scarf_cleric.png  long open white coat, crossbody strap, gold sun/crescent staff, laced boots

Read at the 52 deg camera: tall white mitre + sky-blue capelet on top, bright ivory/blue/gold
column below, and a glowing crystal staff that is the brightest point on screen.
"""

import math

import bmesh
from mathutils import Matrix, Vector

from brkit import (Prop, add_loft, add_polyline_trim, add_strap_segment, basic_head, basic_limbs, basic_torso,
                   build_mesh_obj, cloth_panel, default_animations, ellipse_ring, make_gradient_cloth_material,
                   make_material, mirror_sides)

NAME = "cleric"
ANIM_STYLE = "caster"

# Bright ivory cloth blows out under the kit's default (dark-armor) studio lights.
STUDIO = {
    "world_strength": 0.45,
    "lights": [
        ("KeyLight", (-2.4, -3.2, 3.8), (52, 0, -36), 170.0, (1.0, 0.97, 0.92), 2.2),
        ("FillLight", (3.0, -2.0, 2.2), (65, 0, 52), 55.0, (0.55, 0.72, 1.0), 3.0),
        ("HolyRim", (2.6, 1.4, 2.4), (100, 0, 120), 140.0, (1.0, 0.78, 0.42), 1.4),
        ("SkyRim", (-2.5, 2.0, 2.6), (112, 0, -134), 150.0, (0.62, 0.82, 1.0), 1.6),
    ],
}


def materials(kit):
    return {
        "skin": make_material("Mat_Skin", (0.62, 0.42, 0.33), roughness=0.6),
        "eyes": make_material("Mat_Eyes", (0.03, 0.12, 0.45), roughness=0.25),
        "robe": make_gradient_cloth_material("Mat_IvoryRobe", (0.80, 0.78, 0.72), (0.50, 0.54, 0.60),
                                             roughness=0.72, z_min=0.10, z_max=1.50, sheen=0.15),
        "blue": make_gradient_cloth_material("Mat_RoyalBlue", (0.040, 0.110, 0.520), (0.020, 0.060, 0.300),
                                             roughness=0.62, z_min=0.10, z_max=1.45, sheen=0.2),
        "sky": make_material("Mat_SkyCapelet", (0.34, 0.58, 0.82), roughness=0.66, sheen=0.2),
        "gold": make_material("Mat_Gold", (0.95, 0.66, 0.24), metallic=0.92, roughness=0.28),
        "hair": make_material("Mat_BlondeHair", (0.78, 0.56, 0.24), roughness=0.55, sheen=0.3),
        "boot": make_material("Mat_BootLeather", (0.16, 0.075, 0.040), metallic=0.04, roughness=0.7),
        "wood": make_material("Mat_DarkStaffWood", (0.040, 0.028, 0.024), metallic=0.1, roughness=0.45),
        "gem_red": make_material("Mat_RubyClasp", (0.55, 0.02, 0.06), metallic=0.2, roughness=0.15,
                                 emission=(0.6, 0.05, 0.1), emission_strength=0.6),
        "crystal": make_material("Mat_HolyCrystal", (0.10, 0.38, 0.95), roughness=0.08,
                                 emission=(0.12, 0.48, 1.0), emission_strength=1.6),
    }


def ring_pts(cx, cy, z, rx, ry, segs=16):
    pts = ellipse_ring(cx, cy, z, rx, ry, segs=segs)
    return pts + [pts[0]]


# ---------------------------------------------------------------------------
# Robe: skirt cone + royal-blue front panel with gold edges + gold hem
# ---------------------------------------------------------------------------

SKIRT = [  # (z, rx, ry)
    (0.945, 0.178, 0.132),
    (0.760, 0.235, 0.182),
    (0.480, 0.285, 0.240),
    (0.170, 0.355, 0.300),
]


def skirt_ry(z):
    for (z0, _, ry0), (z1, _, ry1) in zip(SKIRT, SKIRT[1:]):
        if z1 <= z <= z0:
            return ry0 + (ry1 - ry0) * (z0 - z) / (z0 - z1)
    return SKIRT[-1][2]


def build_skirt(mats):
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, 0.0, z, rx, ry, segs=18) for (z, rx, ry) in SKIRT],
             cap_bottom=False, cap_top=False, mat_idx=0)
    # gold hem band + gold buckle
    add_polyline_trim(bm, ring_pts(0.0, 0.0, 0.185, 0.358, 0.303, segs=18), 0.03, 0.012, 1)

    # Royal-blue front panel hugging the skirt front, widening toward the hem.
    rows = []
    for z, hw in ((0.94, 0.060), (0.70, 0.090), (0.42, 0.120), (0.17, 0.140)):
        rows.append((z, -(skirt_ry(z) + 0.014), hw, 0.003, 0.004))
    cloth_panel(bm, rows, cols=7, thick=0.010, mat_idx=2, fold_waves=1.0)
    for s in (-1.0, 1.0):
        add_polyline_trim(bm, [(s * hw, base_y - 0.006, z) for (z, base_y, hw, _, _) in rows], 0.022, 0.012, 1)
    return build_mesh_obj("Mesh_RobeSkirt", bm, [mats["robe"], mats["gold"], mats["blue"]], smooth_angle=40.0)


def build_belt_gear(mats):
    """Buckle + satchel on the left hip (pelvis)."""
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((0.0, -0.140, 0.968)) @ Matrix.Diagonal((0.07, 0.02, 0.055, 1)))
    for f in bm.faces[-6:]:
        f.material_index = 0
    bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((0.205, -0.03, 0.860))
                          @ Matrix.Rotation(math.radians(8), 4, 'Y') @ Matrix.Diagonal((0.06, 0.12, 0.13, 1)))
    for f in bm.faces[-6:]:
        f.material_index = 1
    bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((0.240, -0.03, 0.885)) @ Matrix.Diagonal((0.012, 0.03, 0.03, 1)))
    for f in bm.faces[-6:]:
        f.material_index = 0
    return build_mesh_obj("Mesh_BeltGear", bm, [mats["gold"], mats["boot"]], smooth_angle=30.0)


# ---------------------------------------------------------------------------
# Upper body: blue bodice panel, crossbody strap, sky capelet, brooch
# ---------------------------------------------------------------------------

def build_bodice(mats):
    bm = bmesh.new()
    rows = [(1.42, -0.150, 0.055, 0.0, 0.004), (1.31, -0.176, 0.075, 0.0, 0.006),
            (1.15, -0.152, 0.068, 0.0, 0.006), (1.00, -0.133, 0.062, 0.0, 0.004)]
    cloth_panel(bm, rows, cols=5, thick=0.010, mat_idx=0, fold_waves=1.0)
    # gold V-trims framing the blue bodice
    for s in (-1.0, 1.0):
        add_polyline_trim(bm, [(s * hw, by - 0.006, z) for (z, by, hw, _, _) in rows], 0.020, 0.012, 1)
    add_polyline_trim(bm, [(-0.075, -0.186, 1.30), (0.0, -0.192, 1.24), (0.075, -0.186, 1.30)], 0.018, 0.012, 1)
    # crossbody satchel strap (right shoulder -> left hip)
    add_polyline_trim(bm, [(-0.15, -0.150, 1.41), (-0.05, -0.188, 1.27), (0.08, -0.170, 1.10), (0.17, -0.140, 0.98)],
                      0.030, 0.010, 2)
    return build_mesh_obj("Mesh_Bodice", bm, [mats["blue"], mats["gold"], mats["boot"]], smooth_angle=34.0)


def build_capelet(mats):
    bm = bmesh.new()
    rings = [
        ellipse_ring(0.0, 0.004, 1.545, 0.088, 0.088, segs=20),
        ellipse_ring(0.0, 0.006, 1.480, 0.215, 0.160, segs=20, front_bulge=0.01),
        ellipse_ring(0.0, 0.010, 1.395, 0.318, 0.200, segs=20, front_bulge=0.02),
        ellipse_ring(0.0, 0.020, 1.270, 0.338, 0.225, segs=20, front_bulge=0.02, back_bulge=0.03),
    ]
    add_loft(bm, rings, cap_bottom=False, cap_top=False, mat_idx=0)
    # gold scalloped edge + high collar trim
    hem = rings[-1] + [rings[-1][0]]
    add_polyline_trim(bm, [(x * 1.01, y * 1.01, z) for (x, y, z) in hem], 0.03, 0.012, 1)
    add_polyline_trim(bm, ring_pts(0.0, 0.004, 1.548, 0.092, 0.092, segs=12), 0.03, 0.012, 1)
    # brooch: gold disc + ruby
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.034,
                               matrix=Matrix.Translation((0.0, -0.170, 1.455)) @ Matrix.Diagonal((1.0, 0.45, 1.0, 1)))
    for f in bm.faces[-20:]:
        f.material_index = 1
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.018,
                               matrix=Matrix.Translation((0.0, -0.186, 1.455)))
    for f in bm.faces[-20:]:
        f.material_index = 2
    return build_mesh_obj("Mesh_Capelet", bm, [mats["sky"], mats["gold"], mats["gem_red"]], smooth_angle=45.0)


def build_bell_sleeve(mats, side_name, s):
    """Wide ivory bell sleeve over the forearm, gold cuff."""
    bm = bmesh.new()
    rings = [
        ellipse_ring(s * 0.330, 0.012, 1.080, 0.068, 0.070, segs=12),
        ellipse_ring(s * 0.356, -0.004, 0.960, 0.095, 0.098, segs=12),
        ellipse_ring(s * 0.384, -0.018, 0.830, 0.135, 0.130, segs=12),
    ]
    add_loft(bm, rings, cap_bottom=False, cap_top=False, mat_idx=0)
    add_polyline_trim(bm, rings[-1] + [rings[-1][0]], 0.032, 0.012, 1)
    return build_mesh_obj(f"Mesh_BellSleeve_{side_name}", bm, [mats["robe"], mats["gold"]], smooth_angle=45.0)


# ---------------------------------------------------------------------------
# Head: hair (cap, long back fall, face-framing locks) + mitre
# ---------------------------------------------------------------------------

def build_hair_cap(mats):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=14, v_segments=10, radius=0.118,
                              matrix=Matrix.Translation((0.0, 0.014, 1.712)) @ Matrix.Diagonal((0.92, 1.02, 1.02, 1)))
    # open the face
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if v.co.y < -0.035 and v.co.z < 1.745], context='VERTS')
    for f in bm.faces:
        f.material_index = 0
    # face-framing locks
    for s in (-1.0, 1.0):
        add_loft(bm, [ellipse_ring(s * 0.096, -0.040, z, rx, 0.022, segs=6)
                      for z, rx in ((1.745, 0.030), (1.62, 0.034), (1.50, 0.030), (1.40, 0.012))], mat_idx=0)
    # eyes (blue, faintly lit) — readable in close-ups, nearly invisible at the 52 deg camera
    for s in (-1.0, 1.0):
        bmesh.ops.create_uvsphere(bm, u_segments=6, v_segments=4, radius=0.016,
                                  matrix=Matrix.Translation((s * 0.036, -0.100, 1.700)) @ Matrix.Diagonal((1.0, 0.5, 0.8, 1)))
        for f in bm.faces[-24:]:
            f.material_index = 1
    return build_mesh_obj("Mesh_HairCap", bm, [mats["hair"], mats["eyes"]], smooth_angle=50.0)


def build_long_hair(mats):
    bm = bmesh.new()
    cloth_panel(bm, rows=[
        (1.74, 0.085, 0.100, 0.004, 0.010),
        (1.56, 0.120, 0.135, 0.010, 0.020),
        (1.32, 0.190, 0.160, 0.014, 0.022),
        (1.04, 0.235, 0.145, 0.018, 0.020),
    ], cols=9, thick=0.03, hem_tatters=[0.03, -0.04, 0.01, -0.06, 0.0, -0.06, 0.01, -0.04, 0.03], fold_waves=2.5)
    return build_mesh_obj("Mesh_LongHair", bm, [mats["hair"]], smooth_angle=55.0)


def build_mitre(mats):
    bm = bmesh.new()
    add_loft(bm, [
        ellipse_ring(0.0, 0.006, 1.750, 0.112, 0.122, segs=16),
        ellipse_ring(0.0, 0.006, 1.830, 0.120, 0.128, segs=16),
        ellipse_ring(0.0, 0.006, 1.930, 0.124, 0.124, segs=16),
        ellipse_ring(0.0, 0.006, 2.010, 0.108, 0.090, segs=16),
        ellipse_ring(0.0, 0.006, 2.060, 0.070, 0.040, segs=16),
    ], mat_idx=0)
    # royal-blue band with gold edges
    add_loft(bm, [ellipse_ring(0.0, 0.006, 1.748, 0.122, 0.132, segs=16),
                  ellipse_ring(0.0, 0.006, 1.812, 0.128, 0.137, segs=16)], mat_idx=1)
    add_polyline_trim(bm, ring_pts(0.0, 0.006, 1.750, 0.125, 0.135, segs=16), 0.014, 0.010, 2)
    add_polyline_trim(bm, ring_pts(0.0, 0.006, 1.812, 0.131, 0.140, segs=16), 0.014, 0.010, 2)
    # gold sun emblem on the front + vertical orphrey stripe
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.036,
                               matrix=Matrix.Translation((0.0, -0.128, 1.895)) @ Matrix.Diagonal((1.0, 0.35, 1.0, 1)))
    for f in bm.faces[-20:]:
        f.material_index = 2
    for i in range(8):
        a = 2 * math.pi * i / 8
        add_strap_segment(bm, (0.0, -0.134, 1.895), (math.sin(a) * 0.062, -0.128, 1.895 + math.cos(a) * 0.062),
                          0.010, 0.008, 2, pad=0.0)
    add_polyline_trim(bm, [(0.0, -0.126, 1.94), (0.0, -0.110, 2.00), (0.0, -0.072, 2.05)], 0.022, 0.010, 2)
    return build_mesh_obj("Mesh_Mitre", bm, [mats["robe"], mats["blue"], mats["gold"]], smooth_angle=40.0)


# ---------------------------------------------------------------------------
# Long open coat (back) on the cape chain
# ---------------------------------------------------------------------------

def build_coat(mats):
    bm = bmesh.new()
    rows = [
        (1.44, 0.135, 0.200, 0.006, 0.020),
        (1.15, 0.190, 0.280, 0.018, 0.030),
        (0.80, 0.255, 0.350, 0.028, 0.040),
        (0.45, 0.315, 0.400, 0.036, 0.045),
        (0.14, 0.355, 0.430, 0.040, 0.050),
    ]
    cloth_panel(bm, rows, cols=15, thick=0.014, fold_waves=3.0, mat_idx=0)
    # gold hem + blue inner border stripe on the hem (ref 1 lining)
    z, by, hw, _, bow = rows[-1]
    hem = []
    for ci in range(15):
        u = (ci / 14) * 2.0 - 1.0
        fold = math.sin(u * math.pi * 3.0) * 0.040 + math.cos(u * math.pi * 2.0) * 0.040 * 0.35
        hem.append((u * hw, by + (1 - u * u) * bow + fold + 0.012, z + 0.02))
    add_polyline_trim(bm, hem, 0.032, 0.012, 1)
    add_polyline_trim(bm, [(x, y + 0.002, z + 0.05) for (x, y, z) in hem], 0.03, 0.010, 2)
    return build_mesh_obj("Mesh_Coat", bm, [mats["robe"], mats["gold"], mats["blue"]], smooth_angle=55.0)


# ---------------------------------------------------------------------------
# Sun & crescent staff (grip at origin, shaft along +Z)
# ---------------------------------------------------------------------------

def _tube_ring(center, tangent, radius, segs=6):
    t = Vector(tangent).normalized()
    a = Vector((0.0, 1.0, 0.0))
    n = t.cross(a).normalized()
    b = t.cross(n).normalized()
    c = Vector(center)
    return [tuple(c + (math.cos(2 * math.pi * i / segs) * n + math.sin(2 * math.pi * i / segs) * b) * radius)
            for i in range(segs)]


def build_staff(mats):
    bm = bmesh.new()
    circ = lambda z, r, n=8: [(math.cos(2 * math.pi * i / n) * r, math.sin(2 * math.pi * i / n) * r, z) for i in range(n)]
    add_loft(bm, [circ(-0.60, 0.016), circ(0.98, 0.018)], mat_idx=0)                       # shaft
    add_loft(bm, [circ(-0.60, 0.022), circ(-0.67, 0.016), circ(-0.72, 0.003)], mat_idx=1)  # ferrule
    add_loft(bm, [circ(0.26, 0.022), circ(0.32, 0.022)], mat_idx=1)                         # grip collar
    add_loft(bm, [circ(0.90, 0.024), circ(0.98, 0.032), circ(1.06, 0.020)], mat_idx=1)     # head socket

    # crescent ring open at the top
    zc, R = 1.215, 0.155
    rings = []
    for k in range(19):
        tdeg = -150.0 + 300.0 * k / 18
        t = math.radians(tdeg)
        center = (R * math.sin(t), 0.0, zc - R * math.cos(t))
        tangent = (math.cos(t), 0.0, math.sin(t))
        taper = 1.0 - 0.75 * (abs(tdeg) / 150.0) ** 3
        rings.append(_tube_ring(center, tangent, 0.020 * taper))
    add_loft(bm, rings, mat_idx=1)

    # sun rays fanning up through the opening
    for adeg, length in ((-60, 0.22), (-30, 0.27), (0, 0.33), (30, 0.27), (60, 0.22)):
        a = math.radians(adeg)
        d = Vector((math.sin(a), 0.0, math.cos(a)))
        base = Vector((0.0, 0.0, zc)) + d * 0.07
        tip = Vector((0.0, 0.0, zc)) + d * length
        add_loft(bm, [_tube_ring(base, d, 0.016, segs=4), _tube_ring(tip, d, 0.002, segs=4)], mat_idx=1)

    # glowing holy crystal + small orb in the socket
    bmesh.ops.create_icosphere(bm, subdivisions=2, radius=0.060,
                               matrix=Matrix.Translation((0.0, 0.0, zc)) @ Matrix.Diagonal((0.9, 0.9, 1.15, 1)))
    for f in bm.faces[-80:]:
        f.material_index = 2
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.028, matrix=Matrix.Translation((0.0, 0.0, 1.00)))
    for f in bm.faces[-20:]:
        f.material_index = 2
    return build_mesh_obj("Equip_SunStaff", bm, [mats["wood"], mats["gold"], mats["crystal"]], smooth_angle=30.0)


# ---------------------------------------------------------------------------

def build(kit, mats):
    parts = {}
    parts.update(basic_torso(mats, body_mat="robe", belt_mat="boot", bulk=0.92, chest=0.95))
    parts.update(basic_limbs(mats, arm_mat="robe", forearm_mat="robe", hand_mat="skin",
                             thigh_mat="robe", shin_mat="boot", boot_mat="boot", bulk=0.9))
    parts.update(basic_head(mats, skin_mat="skin"))

    parts["RobeSkirt"] = (build_skirt(mats), "pelvis")
    parts["BeltGear"] = (build_belt_gear(mats), "pelvis")
    parts["Bodice"] = (build_bodice(mats), "chest")
    parts["Capelet"] = (build_capelet(mats), "chest")
    for side_name, s in mirror_sides():
        parts[f"BellSleeve_{side_name}"] = (build_bell_sleeve(mats, side_name, s), f"forearm_{side_name.lower()}")
    parts["HairCap"] = (build_hair_cap(mats), "head")
    parts["LongHair"] = (build_long_hair(mats), "chest")
    parts["Mitre"] = (build_mitre(mats), "head")
    parts["Coat"] = (build_coat(mats), "cape")

    return {
        "parts": parts,
        # rotation solved so the staff stands ~upright in Idle (crown 6 deg out, 5 deg forward)
        "props": [Prop(build_staff(mats), "Socket_Hand_R", (-0.392, -0.040, 0.795), (22.7, -8.9, -12.8))],
    }


def animate(P):
    default_animations(P, ANIM_STYLE)
    # Signature heal: staff thrust up-forward (wrist keeps it ~40 deg off vertical),
    # off-hand open toward the target.
    heal = {"Spine": (-6, 0, 0), "Chest": (-8, 0, 0), "Head": (-12, 0, 0),
            "UpperArm_R": (95, 0, -10), "Forearm_R": (20, 0, 0), "Hand_R": (-75, 0, 0),
            "UpperArm_L": (70, 0, 28), "Forearm_L": (25, 0, 0),
            "Cape_01": (-6, 0, 0), "Cape_02": (-4, 0, 0)}
    peak = {**heal, "UpperArm_R": (105, 0, -10), "Hand_R": (-82, 0, 0), "UpperArm_L": (78, 0, 32),
            "Chest": (-10, 0, 0), "Cape_01": (-9, 0, 0), "Cape_02": (-6, 0, 4)}
    P.keyframes("Cast_Heal", [
        (1, {}, {}),
        (10, heal, {"Pelvis": (0, 0.02, 0)}),
        (24, peak, {"Pelvis": (0, 0.03, 0)}),
        (36, {}, {}),
    ])
