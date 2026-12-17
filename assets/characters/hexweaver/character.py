"""
Hexweaver — curse-caster witch (rig_hexweaver).

Original design, read at the 52 deg camera:
  * pale bone mask with three green slits (two eyes + a third on the brow) under a deep plum hood
  * black thorn halo fanned out behind the head: the silhouette at a distance
  * layered jagged plum shawl hung with parchment hex-tags (violet glyphs)
  * floor-length tattered robe, wide bell sleeves, chain sash with bone charms, long back veil
  * crooked black crook staff; a hex ring with a rot-green core hangs from the hook
  * a violet sigil floats over the open off-hand
Palette: plum / aubergine cloth, near-black under-robe, bone, parchment, violet glyph glow, rot green.
Signature clips are named after the abilities: Withering_Hex, Blight_Bloom, Dark_Mending, Reap.
"""

import math

import bmesh
from mathutils import Matrix, Vector

from brkit import (Prop, add_loft, add_orb, add_polyline_trim, add_spike, basic_head, basic_limbs, basic_torso,
                   build_mesh_obj, cloth_panel, default_animations, ellipse_ring, make_gradient_cloth_material,
                   make_material, mirror_sides)

NAME = "hexweaver"
ANIM_STYLE = "caster"

# Dark plum cloth washes out to grey under the kit's default studio.
STUDIO = {
    "world_strength": 0.45,
    "lights": [
        ("KeyLight", (-2.4, -3.2, 3.8), (52, 0, -36), 200.0, (0.95, 0.92, 1.0), 2.2),
        ("FillLight", (3.0, -2.0, 2.2), (65, 0, 52), 60.0, (0.70, 0.55, 1.0), 3.0),
        ("RotRim", (2.6, 1.4, 2.4), (100, 0, 120), 160.0, (0.45, 1.0, 0.45), 1.4),
        ("HexRim", (-2.5, 2.0, 2.6), (112, 0, -134), 200.0, (0.70, 0.35, 1.0), 1.6),
    ],
}


def materials(kit):
    return {
        "void": make_material("Mat_VoidFace", (0.010, 0.008, 0.014), roughness=0.95),
        "bone": make_material("Mat_BoneMask", (0.84, 0.79, 0.68), roughness=0.5),
        "eyes": make_material("Mat_RotEyes", (0.45, 1.0, 0.40), roughness=0.3,
                              emission=(0.40, 1.0, 0.35), emission_strength=4.0),
        "hood": make_gradient_cloth_material("Mat_PlumHood", (0.17, 0.045, 0.19), (0.05, 0.014, 0.06),
                                             roughness=0.82, z_min=1.40, z_max=1.95, sheen=0.2),
        "robe": make_gradient_cloth_material("Mat_PlumRobe", (0.14, 0.035, 0.16), (0.03, 0.008, 0.04),
                                             roughness=0.84, z_min=0.10, z_max=1.45, sheen=0.2),
        "shawl": make_material("Mat_DeepViolet", (0.085, 0.025, 0.11), roughness=0.85, sheen=0.15),
        "under": make_material("Mat_UnderRobe", (0.035, 0.028, 0.045), roughness=0.9),
        "parchment": make_material("Mat_HexTag", (0.80, 0.72, 0.52), roughness=0.85),
        "glyph": make_material("Mat_VioletGlyph", (0.68, 0.30, 1.0), roughness=0.3,
                               emission=(0.62, 0.22, 1.0), emission_strength=1.5),
        "rot": make_material("Mat_RotCore", (0.30, 0.95, 0.30), roughness=0.15,
                             emission=(0.30, 1.0, 0.28), emission_strength=1.8),
        "thorn": make_material("Mat_BlackThorn", (0.045, 0.030, 0.050), roughness=0.55, coat=0.3),
        "wood": make_material("Mat_CharredWood", (0.075, 0.045, 0.040), roughness=0.8),
        "silver": make_material("Mat_TarnishedSilver", (0.52, 0.50, 0.56), metallic=0.85, roughness=0.4),
    }


def _blade(bm, base, tip, tangent, width, thick, mat_idx):
    """Tapered flat flap from base to tip (shawl tatters)."""
    base, tip, t = Vector(base), Vector(tip), Vector(tangent).normalized()
    d = (tip - base).normalized()
    n = d.cross(t).normalized()
    ring0 = [base + t * width * 0.5 + n * thick * 0.5, base - t * width * 0.5 + n * thick * 0.5,
             base - t * width * 0.5 - n * thick * 0.5, base + t * width * 0.5 - n * thick * 0.5]
    ring1 = [tip + t * 0.004 + n * 0.002, tip - t * 0.004 + n * 0.002, tip - t * 0.004 - n * 0.002, tip + t * 0.004 - n * 0.002]
    add_loft(bm, [[tuple(p) for p in ring0], [tuple(p) for p in ring1]], mat_idx=mat_idx)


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


def _hex_tag(bm, top, width, length, tag_mat, glyph_mat):
    """Parchment strip hanging from `top` (front-facing), with a glowing glyph stroke."""
    x, y, z = top
    bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((x, y, z - length * 0.5))
                          @ Matrix.Diagonal((width, 0.006, length, 1)))
    for f in bm.faces[-6:]:
        f.material_index = tag_mat
    add_polyline_trim(bm, [(x - width * 0.25, y - 0.006, z - length * 0.25), (x + width * 0.2, y - 0.006, z - length * 0.45),
                           (x - width * 0.2, y - 0.006, z - length * 0.62), (x + width * 0.1, y - 0.006, z - length * 0.8)],
                      0.008, 0.004, glyph_mat, pad=0.002)


# ---------------------------------------------------------------------------
# Head: bone mask, hood with side veils, thorn halo
# ---------------------------------------------------------------------------

def build_mask(mats):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=14, v_segments=10, radius=1.0,
                              matrix=Matrix.Translation((0.0, -0.092, 1.690)) @ Matrix.Diagonal((0.082, 0.040, 0.118, 1)))
    for f in bm.faces:
        f.material_index = 0
    # Two slanted eye slits and the third, vertical one on the brow.
    for s in (-1.0, 1.0):
        add_polyline_trim(bm, [(s * 0.020, -0.130, 1.712), (s * 0.052, -0.124, 1.700)], 0.012, 0.006, 1, pad=0.002)
    add_polyline_trim(bm, [(0.0, -0.130, 1.748), (0.0, -0.127, 1.782)], 0.010, 0.006, 1, pad=0.002)
    # Painted violet stripe from brow to chin.
    add_polyline_trim(bm, [(0.0, -0.132, 1.690), (0.0, -0.128, 1.600)], 0.010, 0.004, 2, pad=0.002)
    return build_mesh_obj("Mesh_BoneMask", bm, [mats["bone"], mats["eyes"], mats["glyph"]], smooth_angle=60.0)


def build_hood(mats):
    bm = bmesh.new()
    rows = [  # (z, cy, rx, ry): deep cowl whose peak leans forward over the mask
        (1.470, 0.012, 0.185, 0.160),
        (1.550, 0.012, 0.150, 0.140),
        (1.640, 0.006, 0.132, 0.140),
        (1.730, 0.000, 0.126, 0.140),
        (1.810, -0.004, 0.112, 0.130),
        (1.870, -0.010, 0.080, 0.100),
        (1.905, -0.030, 0.040, 0.055),
        (1.912, -0.060, 0.006, 0.006),
    ]
    add_loft(bm, [ellipse_ring(0.0, cy, z, rx, ry, segs=18, front_bulge=0.012) for z, cy, rx, ry in rows],
             cap_bottom=False, mat_idx=0)
    bm.faces.ensure_lookup_table()
    cut = [f for f in bm.faces if (c := f.calc_center_median()).y < -0.06 and 1.56 < c.z < 1.83 and abs(c.x) < 0.095]
    bmesh.ops.delete(bm, geom=cut, context='FACES')
    # Side veils falling past the shoulders onto the chest.
    for _, s in mirror_sides():
        cloth_panel(bm, rows=[(1.66, -0.090, 0.030, 0.0, 0.0), (1.45, -0.150, 0.045, 0.004, 0.0),
                              (1.22, -0.175, 0.050, 0.008, 0.0)], cols=4, thick=0.012, fold_waves=1.0,
                    hem_tatters=[0.0, -0.06, 0.02, -0.04], x_offset=s * 0.118, x_skew=s * 0.12, mat_idx=0)
    return build_mesh_obj("Mesh_Hood", bm, [mats["hood"]], smooth_angle=50.0)


def build_thorn_halo(mats):
    """Fan of black thorns in a vertical arc behind the head, on a thin silver band."""
    bm = bmesh.new()
    c = Vector((0.0, 0.150, 1.760))
    band = [tuple(c + Vector((math.sin(math.radians(a)) * 0.20, 0.0, math.cos(math.radians(a)) * 0.20)))
            for a in range(-110, 111, 20)]
    add_polyline_trim(bm, band, 0.018, 0.014, 1, pad=0.006)
    for i, a in enumerate(range(-100, 101, 20)):
        r = math.radians(a)
        base = c + Vector((math.sin(r) * 0.19, 0.0, math.cos(r) * 0.19))
        height = (0.20 if i % 2 == 0 else 0.13) * (1.0 - 0.25 * abs(a) / 100.0)
        add_spike(bm, tuple(base), height, 0.020, (0, a, 0), mat=0, segments=5)
    return build_mesh_obj("Mesh_ThornHalo", bm, [mats["thorn"], mats["silver"]], smooth_angle=30.0)


# ---------------------------------------------------------------------------
# Body: shawl + hex tags, robe, sleeves, sash, back veil
# ---------------------------------------------------------------------------

def build_shawl(mats):
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, 0.004, 1.490, 0.160, 0.140, segs=16),
                  ellipse_ring(0.0, 0.010, 1.410, 0.270, 0.190, segs=16, front_bulge=0.02)],
             cap_bottom=False, cap_top=False, mat_idx=0)
    for row, (z0, rx0, ry0, z1, rx1, ry1, n, w, phase) in enumerate((
            (1.420, 0.262, 0.185, 1.140, 0.380, 0.280, 16, 0.115, 0.0),
            (1.460, 0.225, 0.165, 1.250, 0.330, 0.250, 13, 0.110, 0.5))):
        for i in range(n):
            a = 2 * math.pi * (i + phase) / n
            ca, sa = math.cos(a), math.sin(a)
            jag = 0.07 * math.sin(i * 2.9 + row)
            _blade(bm, (ca * rx0, sa * ry0, z0), (ca * rx1, sa * ry1, z1 - jag), (-sa, ca, 0.0), w, 0.018, 0)
    # Hex tags hanging from the front rim of the shawl.
    for x, length in ((-0.15, 0.15), (-0.06, 0.20), (0.07, 0.17), (0.16, 0.13)):
        y = -math.sqrt(max(0.0, 1.0 - (x / 0.33) ** 2)) * 0.245 - 0.012
        _hex_tag(bm, (x, y, 1.215), 0.042, length, 1, 2)
    return build_mesh_obj("Mesh_Shawl", bm, [mats["shawl"], mats["parchment"], mats["glyph"]], smooth_angle=50.0)


def build_robe(mats):
    bm = bmesh.new()
    segs = 20
    rings = [ellipse_ring(0.0, 0.0, 0.960, 0.172, 0.134, segs=segs),
             ellipse_ring(0.0, 0.0, 0.740, 0.245, 0.195, segs=segs),
             ellipse_ring(0.0, 0.0, 0.480, 0.310, 0.255, segs=segs)]
    hem = ellipse_ring(0.0, 0.01, 0.200, 0.360, 0.300, segs=segs)
    hem = [(x, y, z + (0.06 if i % 2 else -0.04) + 0.03 * math.sin(i * 2.1)) for i, (x, y, z) in enumerate(hem)]
    add_loft(bm, rings + [hem], cap_bottom=False, cap_top=False, mat_idx=0)
    # Under-robe panel showing in a front slit, with a violet glyph stripe.
    rows = [(0.93, -0.142, 0.060, 0.0, 0.004), (0.66, -0.215, 0.075, 0.004, 0.006), (0.30, -0.290, 0.090, 0.006, 0.006)]
    cloth_panel(bm, rows, cols=5, thick=0.010, hem_tatters=[0.0, -0.05, 0.02, -0.06, 0.0], fold_waves=1.0, mat_idx=1)
    add_polyline_trim(bm, [(0.0, by - 0.008, z) for (z, by, _, _, _) in rows], 0.014, 0.006, 2)
    return build_mesh_obj("Mesh_Robe", bm, [mats["robe"], mats["under"], mats["glyph"]], smooth_angle=45.0)


def build_sash(mats):
    """Violet sash, a silver chain draped across the hips and small bone charms."""
    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, 0.0, 0.925, 0.180, 0.140, segs=16, front_bulge=0.012),
                  ellipse_ring(0.0, 0.0, 0.995, 0.176, 0.137, segs=16, front_bulge=0.012)], mat_idx=0)
    chain = []
    for k in range(11):
        t = k / 10
        a = math.radians(200 + 140 * t)
        chain.append((math.cos(a) * 0.205, math.sin(a) * 0.165 - 0.010, 0.905 - 0.07 * math.sin(math.pi * t)))
    for p in chain:
        bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.013, matrix=Matrix.Translation(p))
        for f in bm.faces[-20:]:
            f.material_index = 1
    for p in (chain[3], chain[5], chain[7]):
        x, y, z = p
        add_polyline_trim(bm, [(x, y, z - 0.01), (x, y - 0.004, z - 0.07)], 0.006, 0.006, 1, pad=0.0)
        bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((x, y - 0.006, z - 0.10))
                              @ Matrix.Diagonal((0.030, 0.014, 0.050, 1)))
        for f in bm.faces[-6:]:
            f.material_index = 2
    return build_mesh_obj("Mesh_Sash", bm, [mats["shawl"], mats["silver"], mats["bone"]], smooth_angle=40.0)


def build_sleeve(mats, side_name, s):
    """Wide, long bell sleeve with a tattered cuff."""
    bm = bmesh.new()
    rings = [ellipse_ring(s * 0.330, 0.012, 1.085, 0.072, 0.074, segs=12),
             ellipse_ring(s * 0.360, -0.004, 0.950, 0.105, 0.105, segs=12)]
    end = ellipse_ring(s * 0.392, -0.022, 0.800, 0.142, 0.135, segs=12)
    end = [(x, y, z - (0.07 if i % 2 else 0.0) - 0.03 * math.sin(i * 1.7)) for i, (x, y, z) in enumerate(end)]
    add_loft(bm, rings + [end], cap_bottom=False, cap_top=False, mat_idx=0)
    return build_mesh_obj(f"Mesh_Sleeve_{side_name}", bm, [mats["robe"]], smooth_angle=45.0)


def build_back_veil(mats):
    bm = bmesh.new()
    cloth_panel(bm, rows=[
        (1.48, 0.140, 0.120, 0.004, 0.016),
        (1.15, 0.200, 0.180, 0.016, 0.026),
        (0.75, 0.270, 0.230, 0.026, 0.034),
        (0.30, 0.335, 0.250, 0.032, 0.040),
    ], cols=11, thick=0.014, fold_waves=2.5,
        hem_tatters=[0.03, -0.12, 0.0, -0.18, 0.04, -0.10, -0.20, 0.02, -0.14, 0.03, -0.08],
        tatter_prev_row=0.4)
    return build_mesh_obj("Mesh_BackVeil", bm, [mats["shawl"]], smooth_angle=55.0)


# ---------------------------------------------------------------------------
# Props: crook staff (grip at origin, +Z) with a hanging hex ring; floating off-hand sigil
# ---------------------------------------------------------------------------

def build_crook(mats):
    bm = bmesh.new()
    zs = [-0.62, -0.36, -0.10, 0.16, 0.42, 0.68, 0.92, 1.06]
    pts = [(0.020 * math.sin(i * 1.9), 0.016 * math.cos(i * 2.6), z) for i, z in enumerate(zs)]
    # The crook: the shaft curls forward (-Y) and back down into a hook.
    top = Vector(pts[-1])
    hook = []
    for k in range(1, 10):
        a = math.radians(20 * k)
        hook.append(tuple(top + Vector((0.0, -0.13 * (1 - math.cos(a)) - 0.02 * k / 9, 0.13 * math.sin(a) + 0.02))))
    pts += hook
    radii = [0.013, 0.020, 0.018, 0.022, 0.020, 0.024, 0.025, 0.026] + [0.024 - 0.0018 * k for k in range(1, 10)]
    _tube(bm, pts, radii, 0, segs=7)
    for i in (2, 5):                                              # knots
        add_orb(bm, pts[i], 0.030, mat=0, seed=i)
    for z in (0.00, 0.07):                                        # silver grip bands
        _tube(bm, [(0.01, 0.0, z), (0.01, 0.0, z + 0.03)], [0.029, 0.029], 1, segs=8)
    # Hex ring hanging from the hook tip on a short chain: silver hoop, inner thorns, rot core.
    tip = Vector(hook[-1])
    add_polyline_trim(bm, [tuple(tip), tuple(tip + Vector((0, 0, -0.08)))], 0.006, 0.006, 1, pad=0.0)
    ring_c = tip + Vector((0.0, 0.0, -0.17))
    hoop = [tuple(ring_c + Vector((math.cos(math.radians(a)) * 0.085, 0.0, math.sin(math.radians(a)) * 0.085)))
            for a in range(0, 361, 30)]
    add_polyline_trim(bm, hoop, 0.016, 0.014, 1, pad=0.006)
    for a in range(15, 360, 60):
        r = math.radians(a)
        base = ring_c + Vector((math.cos(r) * 0.082, 0.0, math.sin(r) * 0.082))
        # Spike pointing to the centre: tilt about Y so local +Z aims at -radial.
        add_spike(bm, tuple(base), 0.045, 0.010, (0, -90 - a, 0), mat=3, segments=4)
    add_orb(bm, tuple(ring_c), 0.040, mat=2, seed=7)
    return build_mesh_obj("Equip_HexCrook", bm, [mats["wood"], mats["silver"], mats["rot"], mats["thorn"]],
                          smooth_angle=35.0)


def build_sigil(mats):
    """Flat violet sigil hovering over the off-hand: ring, triangle and a rot-green spark."""
    bm = bmesh.new()
    ring = [(math.cos(math.radians(a)) * 0.075, math.sin(math.radians(a)) * 0.075, 0.0) for a in range(0, 361, 30)]
    add_polyline_trim(bm, ring, 0.010, 0.010, 0, pad=0.004)
    tri = [(math.cos(math.radians(90 + 120 * k)) * 0.075, math.sin(math.radians(90 + 120 * k)) * 0.075, 0.0)
           for k in range(4)]
    add_polyline_trim(bm, tri, 0.008, 0.008, 0, pad=0.004)
    add_orb(bm, (0.0, 0.0, 0.03), 0.026, mat=1, seed=3)
    return build_mesh_obj("Equip_HexSigil", bm, [mats["glyph"], mats["rot"]], smooth_angle=60.0)


# ---------------------------------------------------------------------------

def build(kit, mats):
    parts = {}
    parts.update(basic_torso(mats, body_mat="under", belt_mat="shawl", bulk=0.88, chest=0.9))
    parts.update(basic_limbs(mats, arm_mat="robe", forearm_mat="under", hand_mat="bone",
                             thigh_mat="under", shin_mat="under", boot_mat="under", bulk=0.86))
    parts.update(basic_head(mats, skin_mat="void"))

    parts["Mask"] = (build_mask(mats), "head")
    parts["Hood"] = (build_hood(mats), "head")
    parts["ThornHalo"] = (build_thorn_halo(mats), "head")
    parts["Shawl"] = (build_shawl(mats), "chest")
    parts["Robe"] = (build_robe(mats), "pelvis")
    parts["Sash"] = (build_sash(mats), "pelvis")
    for side_name, s in mirror_sides():
        parts[f"Sleeve_{side_name}"] = (build_sleeve(mats, side_name, s), f"forearm_{side_name.lower()}")
    parts["BackVeil"] = (build_back_veil(mats), "cape")

    return {
        "parts": parts,
        "props": [
            # same caster Idle as the magician/cleric -> the staff stays ~upright
            Prop(build_crook(mats), "Socket_Hand_R", (-0.392, -0.040, 0.795), (22.7, -8.9, -12.8)),
            Prop(build_sigil(mats), "Socket_Hand_L", (0.392, -0.150, 0.830), (90.0, 0.0, 0.0)),
        ],
    }


def animate(P):
    default_animations(P, ANIM_STYLE)
    rest = ({}, {})
    # Withering Hex: off-hand clawed at the target, a sharp curse flick.
    claw = {"Spine": (6, -16, 0), "Chest": (4, -12, 0), "Head": (-4, 22, 0),
            "UpperArm_L": (80, 0, 10), "Forearm_L": (25, 0, 0), "Hand_L": (-30, 0, 0),
            "UpperArm_R": (10, 0, -14), "Forearm_R": (30, 0, 8),
            "Thigh_L": (12, 0, 5), "Shin_L": (-10, 0, 0), "Thigh_R": (-10, 0, -5), "Shin_R": (-8, 0, 0)}
    flick = dict(claw, **{"UpperArm_L": (92, 0, 4), "Forearm_L": (4, 0, 0), "Hand_L": (20, 0, 0),
                          "Spine": (10, -20, 0), "Cape_01": (-8, 0, 0)})
    P.keyframes("Withering_Hex", [(1, *rest), (6, claw, {}), (10, flick, {"Pelvis": (0, 0, 0.04)}),
                                  (18, flick, {"Pelvis": (0, 0, 0.04)}), (28, *rest)])
    # Blight Bloom: both arms rise, then the palms push down and the rot bursts from the ground.
    rise = {"Spine": (-8, 0, 0), "Chest": (-6, 0, 0), "Head": (-14, 0, 0),
            "UpperArm_L": (120, 0, 30), "Forearm_L": (20, 0, 0), "UpperArm_R": (110, 0, -26), "Forearm_R": (25, 0, 0),
            "Cape_01": (-6, 0, 0)}
    push = {"Spine": (24, 0, 0), "Chest": (10, 0, 0), "Head": (-10, 0, 0),
            "UpperArm_L": (50, 0, 30), "Forearm_L": (10, 0, 0), "Hand_L": (-50, 0, 0),
            "UpperArm_R": (45, 0, -28), "Forearm_R": (20, 0, 0),
            "Thigh_L": (25, 0, 8), "Shin_L": (-40, 0, 0), "Thigh_R": (22, 0, -8), "Shin_R": (-36, 0, 0),
            "Cape_01": (-20, 0, 0), "Cape_02": (-10, 0, 0)}
    P.keyframes("Blight_Bloom", [(1, *rest), (10, rise, {"Pelvis": (0, 0.03, 0)}), (16, push, {"Pelvis": (0, -0.13, 0.02)}),
                                 (26, push, {"Pelvis": (0, -0.12, 0.02)}), (38, *rest)])
    # Dark Mending: the crook raised high, off-hand palm open toward the ally, a slow weave.
    mend_a = {"Spine": (-4, 8, 0), "Chest": (-2, 6, 0), "Head": (-10, -8, 0),
              "UpperArm_R": (105, 0, -12), "Forearm_R": (20, 0, 0), "Hand_R": (-90, 0, 0),
              "UpperArm_L": (60, 0, 20), "Forearm_L": (35, 0, 0), "Hand_L": (-20, 0, 0)}
    mend_b = dict(mend_a, **{"UpperArm_L": (70, 0, 34), "Forearm_L": (20, 0, 0), "Spine": (-6, -6, 0)})
    P.keyframes("Dark_Mending", [(1, *rest), (10, mend_a, {}), (20, mend_b, {}), (30, mend_a, {}), (40, *rest)])
    # Reap: the crook swept like a scythe, high on the right down across to the left.
    wind = {"Spine": (-4, 30, 0), "Chest": (-2, 24, 0), "Head": (-6, -30, 0),
            "UpperArm_R": (130, 0, -40), "Forearm_R": (30, 0, 0), "Hand_R": (-60, 0, 0),
            "UpperArm_L": (40, 0, 30), "Forearm_L": (40, 0, 0),
            "Thigh_L": (-6, 0, 5), "Thigh_R": (14, 0, -8), "Shin_R": (-12, 0, 0)}
    sweep = {"Spine": (18, -34, 0), "Chest": (10, -26, 0), "Head": (-10, 30, 0),
             "UpperArm_R": (70, 0, 20), "Forearm_R": (10, 0, 0), "Hand_R": (-20, 0, 0),
             "UpperArm_L": (20, 0, 40), "Forearm_L": (30, 0, 0),
             "Thigh_L": (24, 0, 5), "Shin_L": (-28, 0, 0), "Thigh_R": (-12, 0, -5), "Shin_R": (-16, 0, 0),
             "Cape_01": (-18, 0, 0), "Cape_02": (-10, 0, 0)}
    P.keyframes("Reap", [(1, *rest), (12, wind, {"Pelvis": (0, 0.02, -0.03)}), (18, sweep, {"Pelvis": (0, -0.08, 0.10)}),
                         (28, sweep, {"Pelvis": (0, -0.08, 0.10)}), (40, *rest)])
