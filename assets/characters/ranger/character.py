"""
Ranger — forest warden archer (rig_ranger).

Original design, read at the 52 deg camera:
  * deep green pointed hood (tip falls back) with two small bone antler tines, shadowed face with
    lime eyes, cowl scarf over the mouth
  * overlapping leaf-scale mantle on the shoulders, short tattered moss cloak
  * olive tunic + tan leather: bracer on the bow arm, crossbody quiver strap, belt pouches, knife
  * quiver on the back with rust-fletched arrows peeking over the right shoulder
  * warden longbow in the LEFT hand with a glowing lime string (class colour)
Palette: forest/moss greens, olive, tan + dark leather, bone, rust fletching, lime glow.
Animations: the kit's `archer` style (bow-ready Idle, Attack_Cast = draw and loose) plus signature
clips named after the abilities (Piercing_Arrow, Hunters_Mark, Snare_Volley, Heartseeker).
"""

import math

import bmesh
from mathutils import Matrix, Vector

from brkit import (Prop, add_leaf, add_loft, add_polyline_trim, add_ring_trim, add_spike, archer_draw_pose,
                   basic_head, basic_limbs, basic_torso, build_mesh_obj, cloth_panel, default_animations,
                   ellipse_ring, make_gradient_cloth_material, make_material, mirror_sides)

NAME = "ranger"
ANIM_STYLE = "archer"

STUDIO = {
    "world_strength": 0.5,
    "lights": [
        ("KeyLight", (-2.4, -3.2, 3.8), (52, 0, -36), 230.0, (1.0, 0.97, 0.9), 2.2),
        ("FillLight", (3.0, -2.0, 2.2), (65, 0, 52), 70.0, (0.75, 0.9, 1.0), 3.0),
        ("LeafRim", (2.6, 1.4, 2.4), (100, 0, 120), 160.0, (0.65, 1.0, 0.45), 1.4),
        ("WarmRim", (-2.5, 2.0, 2.6), (112, 0, -134), 170.0, (1.0, 0.8, 0.5), 1.6),
    ],
}


def materials(kit):
    return {
        "shadow": make_material("Mat_HoodShadow", (0.012, 0.016, 0.012), roughness=0.95),
        "eyes": make_material("Mat_LimeEyes", (0.6, 1.0, 0.35), roughness=0.3,
                              emission=(0.55, 1.0, 0.25), emission_strength=4.0),
        "hood": make_gradient_cloth_material("Mat_ForestHood", (0.10, 0.27, 0.09), (0.035, 0.09, 0.035),
                                             roughness=0.82, z_min=1.45, z_max=1.95, sheen=0.15),
        "cloak": make_gradient_cloth_material("Mat_MossCloak", (0.11, 0.24, 0.07), (0.035, 0.07, 0.025),
                                              roughness=0.85, z_min=0.45, z_max=1.45, sheen=0.15),
        "leaf": make_material("Mat_LeafScale", (0.16, 0.36, 0.08), roughness=0.7, sheen=0.1),
        "tunic": make_material("Mat_OliveTunic", (0.20, 0.17, 0.07), roughness=0.88),
        "trousers": make_material("Mat_DarkTrousers", (0.06, 0.06, 0.045), roughness=0.9),
        "leather": make_material("Mat_TanLeather", (0.30, 0.16, 0.065), metallic=0.03, roughness=0.7),
        "dark_leather": make_material("Mat_DarkLeather", (0.085, 0.045, 0.025), metallic=0.03, roughness=0.75),
        "bone": make_material("Mat_Antler", (0.80, 0.72, 0.56), roughness=0.55),
        "wood": make_material("Mat_BowWood", (0.30, 0.15, 0.06), roughness=0.6, coat=0.2),
        "brass": make_material("Mat_Brass", (0.70, 0.50, 0.22), metallic=0.85, roughness=0.35),
        "fletch": make_material("Mat_RustFletch", (0.62, 0.14, 0.06), roughness=0.8),
        "glow": make_material("Mat_LeafGlow", (0.55, 1.0, 0.30), roughness=0.3,
                              emission=(0.50, 1.0, 0.22), emission_strength=1.4),
    }


def _tube(bm, pts, radii, mat_idx, segs=7):
    rings = []
    for i, p in enumerate(pts):
        a = Vector(pts[min(i + 1, len(pts) - 1)]) - Vector(pts[max(i - 1, 0)])
        t = a.normalized()
        ref = Vector((0.0, 1.0, 0.0)) if abs(t.y) < 0.9 else Vector((1.0, 0.0, 0.0))
        n = t.cross(ref).normalized()
        b = t.cross(n).normalized()
        rings.append([tuple(Vector(p) + (math.cos(2 * math.pi * k / segs) * n + math.sin(2 * math.pi * k / segs) * b) * radii[i])
                      for k in range(segs)])
    add_loft(bm, rings, mat_idx=mat_idx)


# ---------------------------------------------------------------------------
# Head: pointed hood with antler tines, glowing eyes, cowl
# ---------------------------------------------------------------------------

def build_eyes(mats):
    bm = bmesh.new()
    for s in (-1.0, 1.0):
        bmesh.ops.create_uvsphere(bm, u_segments=8, v_segments=6, radius=0.018,
                                  matrix=Matrix.Translation((s * 0.036, -0.100, 1.712)) @ Matrix.Diagonal((1.25, 0.45, 0.8, 1)))
    return build_mesh_obj("Mesh_LimeEyes", bm, [mats["eyes"]], smooth_angle=60.0)


def build_hood(mats):
    bm = bmesh.new()
    segs = 18
    rows = [  # (z, cy, rx, ry)
        (1.470, 0.010, 0.175, 0.150),
        (1.540, 0.012, 0.140, 0.132),
        (1.620, 0.014, 0.124, 0.130),
        (1.700, 0.016, 0.120, 0.132),
        (1.780, 0.028, 0.112, 0.126),
        (1.850, 0.052, 0.088, 0.104),
        (1.900, 0.090, 0.056, 0.070),
        (1.915, 0.150, 0.030, 0.036),
        (1.880, 0.230, 0.012, 0.014),
        (1.820, 0.285, 0.003, 0.003),
    ]
    add_loft(bm, [ellipse_ring(0.0, cy, z, rx, ry, segs=segs, front_bulge=0.012 if z < 1.8 else 0.0)
                  for z, cy, rx, ry in rows], cap_bottom=False, mat_idx=0)
    # Face opening: the shadowed head shows through.
    bm.faces.ensure_lookup_table()
    cut = [f for f in bm.faces if (c := f.calc_center_median()).y < -0.05 and 1.585 < c.z < 1.805 and abs(c.x) < 0.09]
    bmesh.ops.delete(bm, geom=cut, context='FACES')
    # Rim around the opening, so the cut reads as a thick hood edge.
    rim = [(math.sin(a) * 0.088, -0.118 + 0.02 * (1 - math.cos(a)), 1.695 + math.cos(a) * 0.115)
           for a in [math.radians(-110 + 220 * i / 12) for i in range(13)]]
    add_polyline_trim(bm, rim, 0.024, 0.018, 0, pad=0.006)
    # Two small antler tines branching out of the hood.
    for _, s in mirror_sides():
        base = (s * 0.072, 0.035, 1.835)
        add_spike(bm, base, 0.17, 0.016, (-28, s * 34, 0), mat=1, segments=6)
        add_spike(bm, (s * 0.105, 0.010, 1.905), 0.075, 0.010, (10, s * 62, 0), mat=1, segments=5)
        add_spike(bm, (s * 0.118, 0.045, 1.950), 0.060, 0.008, (-50, s * 20, 0), mat=1, segments=5)
    return build_mesh_obj("Mesh_Hood", bm, [mats["hood"], mats["bone"]], smooth_angle=50.0)


def build_cowl(mats):
    bm = bmesh.new()
    add_loft(bm, [
        ellipse_ring(0.0, 0.0, 1.470, 0.160, 0.140, segs=14, front_bulge=0.01),
        ellipse_ring(0.0, -0.008, 1.560, 0.130, 0.128, segs=14, front_bulge=0.02),
        ellipse_ring(0.0, -0.012, 1.630, 0.108, 0.118, segs=14, front_bulge=0.02),
        ellipse_ring(0.0, -0.010, 1.668, 0.098, 0.110, segs=14),
    ], mat_idx=0)
    return build_mesh_obj("Mesh_Cowl", bm, [mats["cloak"]], smooth_angle=50.0)


# ---------------------------------------------------------------------------
# Body: leaf mantle, quiver strap, bracer, belt, skirt flaps, cloak
# ---------------------------------------------------------------------------

def build_leaf_mantle(mats):
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, 0.004, 1.480, 0.160, 0.135, segs=16),
                  ellipse_ring(0.0, 0.008, 1.405, 0.255, 0.180, segs=16, front_bulge=0.02)],
             cap_bottom=False, cap_top=False, mat_idx=0)
    for row, (z, rx, ry, n, length, phase) in enumerate(((1.420, 0.250, 0.180, 18, 0.19, 0.0),
                                                         (1.465, 0.205, 0.152, 15, 0.15, 0.5))):
        for i in range(n):
            a = 2 * math.pi * (i + phase) / n
            ca, sa = math.cos(a), math.sin(a)
            if sa < -0.80:          # keep the chest (strap, buckle) visible
                continue
            base = (ca * rx, sa * ry, z)
            out = Vector((ca, sa * 0.8, 0.0)).normalized()
            direction = out * 0.75 + Vector((0.0, 0.0, -0.66))
            normal = out + Vector((0.0, 0.0, 0.55))
            add_leaf(bm, base, direction, length * (1.0 + 0.12 * math.sin(i * 2.3)), length * 0.34,
                     mat=0, droop=0.10, face_normal=normal)
    return build_mesh_obj("Mesh_LeafMantle", bm, [mats["leaf"]], smooth_angle=45.0)


def build_chest_gear(mats):
    """Quiver strap from the right shoulder to the left hip + buckle + vest panels."""
    bm = bmesh.new()
    add_polyline_trim(bm, [(-0.17, -0.080, 1.43), (-0.08, -0.168, 1.30), (0.04, -0.170, 1.14),
                           (0.15, -0.140, 1.00), (0.18, -0.06, 0.96)], 0.036, 0.012, 0)
    bmesh.ops.create_cone(bm, cap_ends=True, segments=10, radius1=0.032, radius2=0.032, depth=0.014,
                          matrix=Matrix.Translation((-0.025, -0.180, 1.22)) @ Matrix.Rotation(math.radians(90), 4, 'X'))
    for f in bm.faces[-12:]:
        f.material_index = 1
    # Fitted dark jerkin over the tunic, laced up the front, with brass rivets on the sides.
    jerkin = [(0.985, 0.166, 0.128, 0.012), (1.125, 0.180, 0.134, 0.020), (1.215, 0.207, 0.144, 0.024),
              (1.310, 0.221, 0.149, 0.026), (1.400, 0.210, 0.139, 0.016)]
    add_loft(bm, [ellipse_ring(0.0, 0.0, z, rx, ry, segs=16, front_bulge=fb) for z, rx, ry, fb in jerkin],
             cap_bottom=False, cap_top=False, mat_idx=2)
    front = [(z, -(ry + fb) - 0.006) for z, rx, ry, fb in jerkin]

    def front_y(z):
        for (z0, y0), (z1, y1) in zip(front, front[1:]):
            if z0 <= z <= z1:
                return y0 + (y1 - y0) * (z - z0) / (z1 - z0)
        return front[-1][1]
    lace = [(0.022 * (1 if k % 2 else -1), front_y(z), z) for k, z in enumerate(
        [1.37 - 0.045 * i for i in range(8)])]
    add_polyline_trim(bm, lace, 0.010, 0.008, 3, pad=0.004)
    for _, s in mirror_sides():
        for z in (1.06, 1.16, 1.26):
            bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.011,
                                       matrix=Matrix.Translation((s * 0.120, front_y(z) + 0.035, z)))
            for f in bm.faces[-20:]:
                f.material_index = 1
    return build_mesh_obj("Mesh_ChestGear", bm, [mats["leather"], mats["brass"], mats["dark_leather"], mats["tunic"]],
                          smooth_angle=35.0)


def build_bracer(mats):
    """Bow-arm bracer on the left forearm with a lime leaf inlay."""
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.336, 0.006, 1.050, 0.066, 0.068, segs=12),
                  ellipse_ring(0.356, -0.010, 0.960, 0.064, 0.066, segs=12),
                  ellipse_ring(0.374, -0.024, 0.870, 0.052, 0.054, segs=12)], mat_idx=0)
    for z, x, y, r in ((1.040, 0.337, 0.004, 0.070), (0.880, 0.373, -0.023, 0.057)):
        add_ring_trim(bm, x, y, z, r, r, width=0.016, thick=0.012, mat=2, segs=12)
    add_leaf(bm, (0.418, -0.020, 1.010), (0.25, -0.05, -1.0), 0.10, 0.028, mat=1, droop=0.0,
             face_normal=(1.0, -0.2, 0.0))
    return build_mesh_obj("Mesh_Bracer", bm, [mats["dark_leather"], mats["glow"], mats["brass"]], smooth_angle=40.0)


def build_leg_wraps(mats, side_name, s):
    """Tan cloth wraps spiralling down the boot shaft."""
    bm = bmesh.new()
    for k in range(3):
        z = 0.46 - 0.11 * k
        t = (0.535 - z) / 0.385
        cx = s * (0.158 + 0.012 * t)
        add_ring_trim(bm, cx, -0.008 + 0.012 * t, z, 0.080 - 0.012 * t, 0.086 - 0.010 * t,
                      width=0.020, thick=0.008, mat=0, segs=12)
    return build_mesh_obj(f"Mesh_LegWraps_{side_name}", bm, [mats["leather"]], smooth_angle=40.0)


def build_belt(mats):
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, 0.0, 0.925, 0.178, 0.138, segs=16, front_bulge=0.012),
                  ellipse_ring(0.0, 0.0, 0.990, 0.174, 0.135, segs=16, front_bulge=0.012)], mat_idx=0)
    for (x, y, z, sx, sy, sz, rz) in ((0.17, -0.07, 0.87, 0.07, 0.09, 0.10, 20), (0.12, 0.14, 0.88, 0.09, 0.06, 0.10, 0)):
        bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((x, y, z)) @ Matrix.Rotation(math.radians(rz), 4, 'Z')
                              @ Matrix.Diagonal((sx, sy, sz, 1)))
        for f in bm.faces[-6:]:
            f.material_index = 1
    # Hunting knife on the right hip: sheath + pommel.
    add_polyline_trim(bm, [(-0.185, -0.050, 0.93), (-0.205, -0.080, 0.70)], 0.045, 0.022, 1, pad=0.0)
    add_polyline_trim(bm, [(-0.183, -0.047, 0.95), (-0.180, -0.044, 1.04)], 0.026, 0.026, 2, pad=0.0)
    bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((-0.009, -0.152, 0.958)) @ Matrix.Diagonal((0.05, 0.016, 0.045, 1)))
    for f in bm.faces[-6:]:
        f.material_index = 2
    return build_mesh_obj("Mesh_Belt", bm, [mats["dark_leather"], mats["leather"], mats["brass"]], smooth_angle=35.0)


def build_skirt(mats):
    """Split tunic skirt: front and back flaps with torn hems."""
    bm = bmesh.new()
    for base_y, bow in ((-0.150, 0.020), (0.145, 0.025)):
        sign = -1 if base_y < 0 else 1
        cloth_panel(bm, rows=[(0.95, base_y, 0.120, 0.004, 0.004), (0.78, base_y + sign * 0.035, 0.135, 0.010, bow),
                              (0.60, base_y + sign * 0.060, 0.140, 0.014, bow)],
                    cols=7, thick=0.014, fold_waves=1.5, hem_tatters=[0.0, -0.05, 0.02, -0.07, 0.01, -0.04, 0.0],
                    mat_idx=0)
    return build_mesh_obj("Mesh_Skirt", bm, [mats["tunic"]], smooth_angle=45.0)


def build_cloak(mats):
    bm = bmesh.new()
    cloth_panel(bm, rows=[
        (1.42, 0.140, 0.170, 0.006, 0.018),
        (1.15, 0.200, 0.235, 0.018, 0.028),
        (0.85, 0.255, 0.280, 0.028, 0.036),
        (0.58, 0.300, 0.300, 0.034, 0.040),
    ], cols=13, thick=0.016, fold_waves=3.0,
        hem_tatters=[0.03, -0.12, 0.02, -0.16, 0.04, -0.09, -0.18, 0.02, -0.13, 0.03, -0.10, -0.15, 0.02],
        tatter_prev_row=0.4)
    return build_mesh_obj("Mesh_Cloak", bm, [mats["cloak"]], smooth_angle=55.0)


def build_quiver(mats):
    """Back quiver, mouth over the right shoulder, with rust-fletched arrows."""
    bm = bmesh.new()
    bot, top = Vector((0.06, 0.235, 0.96)), Vector((-0.17, 0.255, 1.47))
    axis = (top - bot).normalized()
    pts = [bot + (top - bot) * t for t in (0.0, 0.08, 0.5, 0.92, 1.0)]
    _tube(bm, [tuple(p) for p in pts], [0.040, 0.058, 0.060, 0.064, 0.064], 0, segs=10)
    for t in (0.12, 0.90):
        c = bot + (top - bot) * t
        _tube(bm, [tuple(c - axis * 0.016), tuple(c + axis * 0.016)], [0.068, 0.068], 1, segs=10)
    side = axis.cross(Vector((0.0, 1.0, 0.0))).normalized()
    for k, (u, v) in enumerate(((-0.025, -0.02), (0.02, -0.015), (0.0, 0.02), (-0.03, 0.022), (0.03, 0.018))):
        start = top + side * u + Vector((0.0, v, 0.0)) - axis * 0.10
        tip = start + axis * (0.27 + 0.03 * (k % 2))
        _tube(bm, [tuple(start), tuple(tip)], [0.007, 0.007], 2, segs=5)
        for vane in (side, Vector((0.0, 1.0, 0.0))):
            for sgn in (1, -1):
                add_leaf(bm, tip - axis * 0.11, axis + vane * sgn * 0.35, 0.10, 0.022, mat=3, droop=0.0,
                         face_normal=vane.cross(axis))
    return build_mesh_obj("Mesh_Quiver", bm, [mats["dark_leather"], mats["brass"], mats["wood"], mats["fletch"]],
                          smooth_angle=40.0)


# ---------------------------------------------------------------------------
# Prop: warden longbow (grip at the origin; limbs along +-Y, string on +Z so it faces the archer
# once the bow arm is raised at the target)
# ---------------------------------------------------------------------------

def build_bow(mats):
    bm = bmesh.new()
    half = 0.64
    for sgn in (1.0, -1.0):
        pts, radii = [], []
        for k in range(9):
            t = k / 8
            y = sgn * half * t
            z = 0.17 * t ** 1.6 - 0.05 * max(0.0, t - 0.82) / 0.18     # recurve at the tips
            pts.append((0.0, y, z))
            radii.append(0.026 * (1.0 - 0.62 * t) + 0.004)
        _tube(bm, pts, radii, 0, segs=7)
        # Leaf carvings near the riser and a nock cap at the tip.
        add_leaf(bm, (0.0, sgn * 0.10, 0.018), (0.0, sgn * 1.0, -0.35), 0.13, 0.04, mat=2, droop=0.0,
                 face_normal=(1.0, 0.0, 0.0))
        tip = Vector(pts[-1])
        bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.014, matrix=Matrix.Translation(tuple(tip)))
        for f in bm.faces[-20:]:
            f.material_index = 3
    # Leather grip wrap.
    _tube(bm, [(0.0, -0.07, 0.0), (0.0, 0.07, 0.0)], [0.034, 0.034], 1, segs=8)
    # Glowing string between the nocks.
    z_tip = 0.17 - 0.05
    _tube(bm, [(0.0, -half, z_tip), (0.0, half, z_tip)], [0.0045, 0.0045], 2, segs=5)
    return build_mesh_obj("Equip_WardenBow", bm, [mats["wood"], mats["dark_leather"], mats["glow"], mats["bone"]],
                          smooth_angle=40.0)


# ---------------------------------------------------------------------------

def build(kit, mats):
    parts = {}
    parts.update(basic_torso(mats, body_mat="tunic", belt_mat="dark_leather", bulk=0.92, chest=0.95))
    parts.update(basic_limbs(mats, arm_mat="tunic", forearm_mat="leather", hand_mat="dark_leather",
                             thigh_mat="trousers", shin_mat="dark_leather", boot_mat="dark_leather", bulk=0.9))
    parts.update(basic_head(mats, skin_mat="shadow"))

    parts["Eyes"] = (build_eyes(mats), "head")
    parts["Hood"] = (build_hood(mats), "head")
    parts["Cowl"] = (build_cowl(mats), "neck")
    parts["LeafMantle"] = (build_leaf_mantle(mats), "chest")
    parts["ChestGear"] = (build_chest_gear(mats), "chest")
    parts["Quiver"] = (build_quiver(mats), "chest")
    parts["Bracer"] = (build_bracer(mats), "forearm_l")
    parts["Belt"] = (build_belt(mats), "pelvis")
    parts["Skirt"] = (build_skirt(mats), "pelvis")
    parts["Cloak"] = (build_cloak(mats), "cape")
    for side_name, s in mirror_sides():
        parts[f"LegWraps_{side_name}"] = (build_leg_wraps(mats, side_name, s), f"shin_{side_name.lower()}")

    return {
        "parts": parts,
        "props": [Prop(build_bow(mats), "Socket_Hand_L", (0.392, -0.040, 0.795), (0.0, 0.0, 0.0))],
    }


def _aim_up(pose, degrees):
    """Tilts a draw pose so the arrow leaves upward (volleys)."""
    rots, locs = dict(pose[0]), dict(pose[1])
    for bone in ("UpperArm_L", "UpperArm_R"):
        rx, ry, rz = rots[bone]
        rots[bone] = (rx + degrees, ry, rz)
    sx, sy, sz = rots["Spine"]
    rots["Spine"] = (sx - degrees * 0.35, sy, sz)
    hx, hy, hz = rots["Head"]
    rots["Head"] = (hx - degrees * 0.4, hy, hz)
    return rots, locs


def animate(P):
    default_animations(P, ANIM_STYLE)
    rest = ({}, {})
    # Piercing Arrow: step in, full draw with a forward lean, loose hard.
    P.keyframes("Piercing_Arrow", [
        (1, *rest),
        (8, *archer_draw_pose(1.0, lean=6)),
        (11, *archer_draw_pose(1.0, release=0.5, lean=8)),
        (14, *archer_draw_pose(0.95, release=1.0, lean=10)),
        (24, *archer_draw_pose(0.85, release=1.0, lean=6)),
        (34, *rest),
    ])
    # Hunter's Mark: the string hand points two fingers at the quarry while the bow stays low.
    point = {"Spine": (4, -10, 0), "Chest": (2, -8, 0), "Head": (-6, 16, 0),
             "UpperArm_R": (84, 0, -4), "Forearm_R": (4, 0, 0), "Hand_R": (-10, 0, 0),
             "UpperArm_L": (18, 0, -6), "Forearm_L": (30, 0, -8),
             "Thigh_L": (10, 0, 5), "Shin_L": (-8, 0, 0), "Thigh_R": (-8, 0, -5), "Shin_R": (-6, 0, 0)}
    P.keyframes("Hunters_Mark", [(1, *rest), (8, point, {}), (20, point, {}), (30, *rest)])
    # Snare Volley: draw aimed high and loose the volley into the sky.
    P.keyframes("Snare_Volley", [
        (1, *rest),
        (8, *_aim_up(archer_draw_pose(1.0), 38)),
        (11, *_aim_up(archer_draw_pose(1.0, release=0.5), 40)),
        (14, *_aim_up(archer_draw_pose(0.95, release=1.0), 40)),
        (24, *_aim_up(archer_draw_pose(0.85, release=1.0), 30)),
        (34, *rest),
    ])
    # Heartseeker: a slow, low, fully held draw (1 s cast), then the release.
    crouch = archer_draw_pose(1.0, lean=10)
    crouch[1]["Pelvis"] = (0, -0.10, 0)
    released = archer_draw_pose(0.95, release=1.0, lean=12)
    released[1]["Pelvis"] = (0, -0.10, 0.02)
    P.keyframes("Heartseeker", [
        (1, *rest),
        (10, *archer_draw_pose(0.7, lean=4)),
        (26, *crouch),
        (30, *archer_draw_pose(1.0, release=0.5, lean=12)),
        (34, *released),
        (48, *rest),
    ])
