"""
Magician — frost elemental caster (rig_magician).

Refs (assets/characters/magician/refs/): hooded cat wizard with red rune beads + lantern staff,
chibi wide-hat mage with glowing eyes, mushroom-hat witch with layered tattered mantle,
blue wizard with a void face, rune-lined hat and glowing orb staff.

What they share, and what this model keeps:
  * huge wide-brim pointed hat with a crooked, curled-back tip (the whole silhouette at 52 deg)
  * void-black face under the brim, only two glowing eyes; scarf pulled up to the nose
  * ragged layered mantle (jagged flaps) over a tattered robe and a long torn cloak
  * gnarled wooden staff: forked claw cradling a frost-cyan orb + a small ember lantern
  * belts, pouches, crossbody strap, red rune-bead necklace, frost wisp in the off-hand
Palette: deep indigo/blue cloth, pale-cyan runes, dark slate under-robe, brown leather,
frost-cyan glow (class colour) with ember-red accents.
"""

import math

import bmesh
from mathutils import Matrix, Vector

from brkit import (Prop, add_loft, add_polyline_trim, basic_head, basic_limbs, basic_torso, build_mesh_obj,
                   cloth_panel, default_animations, ellipse_ring, make_gradient_cloth_material, make_material,
                   mirror_sides)

NAME = "magician"
ANIM_STYLE = "caster"

# Dark cloth washes out to grey under the kit's default (440 W key) studio.
STUDIO = {
    "world_strength": 0.45,
    "lights": [
        ("KeyLight", (-2.4, -3.2, 3.8), (52, 0, -36), 190.0, (0.92, 0.95, 1.0), 2.2),
        ("FillLight", (3.0, -2.0, 2.2), (65, 0, 52), 60.0, (0.50, 0.68, 1.0), 3.0),
        ("EmberRim", (2.6, 1.4, 2.4), (100, 0, 120), 150.0, (1.0, 0.45, 0.22), 1.4),
        ("FrostRim", (-2.5, 2.0, 2.6), (112, 0, -134), 200.0, (0.45, 0.85, 1.0), 1.6),
    ],
}


def materials(kit):
    return {
        "void": make_material("Mat_VoidFace", (0.010, 0.010, 0.016), roughness=0.95),
        "eyes": make_material("Mat_GlowEyes", (1.0, 0.85, 0.25), roughness=0.3,
                              emission=(1.0, 0.82, 0.22), emission_strength=5.0),
        "hat": make_gradient_cloth_material("Mat_IndigoHat", (0.10, 0.20, 0.62), (0.035, 0.065, 0.24),
                                            roughness=0.8, z_min=1.70, z_max=2.40, sheen=0.15),
        "cloak": make_gradient_cloth_material("Mat_IndigoCloak", (0.085, 0.15, 0.48), (0.030, 0.040, 0.13),
                                              roughness=0.82, z_min=0.20, z_max=1.50, sheen=0.15),
        "robe": make_gradient_cloth_material("Mat_SlateRobe", (0.13, 0.15, 0.24), (0.05, 0.055, 0.09),
                                             roughness=0.85, z_min=0.30, z_max=1.10, sheen=0.1),
        "scarf": make_material("Mat_NavyScarf", (0.07, 0.11, 0.30), roughness=0.9, sheen=0.15),
        "tunic": make_material("Mat_DarkTunic", (0.035, 0.035, 0.05), roughness=0.85),
        "sash": make_material("Mat_WineSash", (0.26, 0.035, 0.06), roughness=0.75),
        "rune": make_material("Mat_FrostRune", (0.55, 0.88, 1.0), roughness=0.4,
                              emission=(0.45, 0.85, 1.0), emission_strength=1.2),
        "leather": make_material("Mat_Leather", (0.13, 0.065, 0.035), metallic=0.04, roughness=0.75),
        "brass": make_material("Mat_Brass", (0.70, 0.48, 0.20), metallic=0.85, roughness=0.35),
        "wood": make_material("Mat_GnarledWood", (0.20, 0.10, 0.06), roughness=0.85),
        "ember": make_material("Mat_EmberGlow", (1.0, 0.22, 0.08), roughness=0.3,
                               emission=(1.0, 0.25, 0.06), emission_strength=3.0),
        "frost": make_material("Mat_FrostOrb", (0.05, 0.45, 0.95), roughness=0.08,
                               emission=(0.10, 0.62, 1.0), emission_strength=1.8),
    }


def _blade(bm, base, tip, tangent, width, thick, mat_idx):
    """Tapered flat flap from base to tip (mantle feathers, tatters, rays)."""
    base, tip, t = Vector(base), Vector(tip), Vector(tangent).normalized()
    d = (tip - base).normalized()
    n = d.cross(t).normalized()
    ring0 = [base + t * width * 0.5 + n * thick * 0.5, base - t * width * 0.5 + n * thick * 0.5,
             base - t * width * 0.5 - n * thick * 0.5, base + t * width * 0.5 - n * thick * 0.5]
    ring1 = [tip + t * 0.004 + n * 0.002, tip - t * 0.004 + n * 0.002, tip - t * 0.004 - n * 0.002, tip + t * 0.004 - n * 0.002]
    add_loft(bm, [[tuple(p) for p in ring0], [tuple(p) for p in ring1]], mat_idx=mat_idx)


def _ring(cx, cy, z, rx, ry, segs):
    pts = ellipse_ring(cx, cy, z, rx, ry, segs=segs)
    return pts + [pts[0]]


# ---------------------------------------------------------------------------
# Head: void face + eyes, scarf, witch hat
# ---------------------------------------------------------------------------

def build_face(mats):
    bm = bmesh.new()
    for s in (-1.0, 1.0):
        bmesh.ops.create_uvsphere(bm, u_segments=8, v_segments=6, radius=0.020,
                                  matrix=Matrix.Translation((s * 0.038, -0.098, 1.705)) @ Matrix.Diagonal((1.0, 0.45, 1.25, 1)))
    for f in bm.faces:
        f.material_index = 0
    return build_mesh_obj("Mesh_GlowEyes", bm, [mats["eyes"]], smooth_angle=60.0)


def build_scarf(mats):
    bm = bmesh.new()
    add_loft(bm, [
        ellipse_ring(0.0, 0.0, 1.485, 0.150, 0.130, segs=14, front_bulge=0.01),
        ellipse_ring(0.0, -0.008, 1.560, 0.128, 0.128, segs=14, front_bulge=0.02),
        ellipse_ring(0.0, -0.014, 1.640, 0.112, 0.120, segs=14, front_bulge=0.02),
        ellipse_ring(0.0, -0.010, 1.668, 0.100, 0.108, segs=14),
    ], mat_idx=0)
    # scarf tail hanging over the right chest
    cloth_panel(bm, rows=[(1.52, -0.150, 0.050, 0.004, 0.004), (1.36, -0.170, 0.055, 0.008, 0.006),
                          (1.20, -0.160, 0.050, 0.010, 0.006)], cols=4, thick=0.016,
                hem_tatters=[0.02, -0.03, 0.01, -0.02], x_offset=-0.085, x_skew=0.05, mat_idx=0)
    return build_mesh_obj("Mesh_Scarf", bm, [mats["scarf"]], smooth_angle=50.0)


def build_hat(mats):
    bm = bmesh.new()
    segs = 20
    # Wide drooping brim with a wavy edge (top + bottom skin).
    def brim_ring(r_scale, z, wave):
        pts = []
        for i in range(segs):
            a = 2 * math.pi * i / segs
            x, y = math.cos(a) * 0.46 * r_scale, math.sin(a) * 0.45 * r_scale + 0.01
            pts.append((x, y, z + wave * math.sin(a * 3.0 + 0.7) - (0.03 * r_scale if r_scale > 0.5 else 0.0)))
        return pts
    inner_top = ellipse_ring(0.0, 0.012, 1.790, 0.150, 0.158, segs=segs)
    add_loft(bm, [inner_top, brim_ring(0.72, 1.772, 0.008), brim_ring(1.0, 1.745, 0.030),
                  brim_ring(1.0, 1.727, 0.030), brim_ring(0.72, 1.755, 0.008),
                  ellipse_ring(0.0, 0.012, 1.772, 0.150, 0.158, segs=segs)], cap_bottom=False, cap_top=False, mat_idx=0)
    # Crooked cone: leans back, then the tip curls back and down.
    cone = []
    steps = 11
    for k in range(steps):
        t = k / (steps - 1)
        bend = max(0.0, t - 0.45) / 0.55                    # crooked top half
        z = 1.79 + 0.60 * t - 0.16 * bend ** 2
        y = 0.012 + 0.08 * t * t + 0.10 * bend ** 2
        x = 0.30 * bend ** 2.2                                # flops over to the character's left
        r = 0.150 * (1.0 - t) ** 0.9 + 0.006
        cone.append(ellipse_ring(x, y, z, r, r * 1.04, segs=12))
    add_loft(bm, cone, cap_bottom=False, mat_idx=0)
    # Pale-cyan rune band + rune strokes on the crown front.
    add_loft(bm, [ellipse_ring(0.0, 0.016, 1.800, 0.150, 0.158, segs=12),
                  ellipse_ring(0.0, 0.022, 1.848, 0.138, 0.146, segs=12)], cap_bottom=False, cap_top=False, mat_idx=1)
    for pts in ([(-0.06, -0.122, 1.88), (0.0, -0.105, 1.97), (0.06, -0.120, 1.88)],
                [(-0.04, -0.110, 1.94), (0.04, -0.110, 1.94)],
                [(0.0, -0.104, 1.99), (0.0, -0.080, 2.06)]):
        add_polyline_trim(bm, pts, 0.010, 0.008, 1, pad=0.004)
    return build_mesh_obj("Mesh_WitchHat", bm, [mats["hat"], mats["rune"]], smooth_angle=48.0)


# ---------------------------------------------------------------------------
# Body: layered jagged mantle, rune beads, robe with torn hem, sash, belts
# ---------------------------------------------------------------------------

def build_mantle(mats):
    bm = bmesh.new()
    # base collar so the flaps have something to hang from
    add_loft(bm, [ellipse_ring(0.0, 0.004, 1.500, 0.150, 0.130, segs=16),
                  ellipse_ring(0.0, 0.008, 1.420, 0.265, 0.185, segs=16, front_bulge=0.02)],
             cap_bottom=False, cap_top=False, mat_idx=0)
    for row, (z0, rx0, ry0, z1, rx1, ry1, n, w, phase) in enumerate((
            (1.440, 0.250, 0.180, 1.100, 0.390, 0.285, 15, 0.120, 0.0),
            (1.470, 0.220, 0.160, 1.230, 0.345, 0.255, 13, 0.110, 0.5))):
        for i in range(n):
            a = 2 * math.pi * (i + phase) / n
            ca, sa = math.cos(a), math.sin(a)
            jag = 0.06 * math.sin(i * 2.7 + row)          # ragged lengths
            base = (ca * rx0, sa * ry0 + (0.015 if sa < 0 else 0.0) * -1, z0)
            tip = (ca * rx1, sa * ry1, z1 - jag)
            _blade(bm, base, tip, (-sa, ca, 0.0), w, 0.018, 0)
    return build_mesh_obj("Mesh_Mantle", bm, [mats["cloak"]], smooth_angle=50.0)


def build_rune_beads(mats):
    bm = bmesh.new()
    pts = []
    for k in range(9):
        a = math.radians(205 + 130 * k / 8)          # front arc (front = -Y), on the mantle collar
        z = 1.462 - 0.035 * math.sin(math.pi * k / 8)
        pts.append((math.cos(a) * 0.222, math.sin(a) * 0.178 - 0.016, z))
    add_polyline_trim(bm, pts, 0.008, 0.008, 1, pad=0.004)
    for p in pts[1:-1]:
        bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.024, matrix=Matrix.Translation(p))
        for f in bm.faces[-20:]:
            f.material_index = 0
    return build_mesh_obj("Mesh_RuneBeads", bm, [mats["ember"], mats["leather"]], smooth_angle=60.0)


def build_chest_gear(mats):
    """Crossbody strap (left shoulder -> right hip) with a brass medallion."""
    bm = bmesh.new()
    add_polyline_trim(bm, [(0.16, -0.150, 1.40), (0.06, -0.178, 1.25), (-0.06, -0.168, 1.10), (-0.16, -0.140, 0.98)],
                      0.034, 0.012, 0)
    bmesh.ops.create_cone(bm, cap_ends=True, segments=10, radius1=0.034, radius2=0.034, depth=0.014,
                              matrix=Matrix.Translation((0.03, -0.186, 1.21)) @ Matrix.Rotation(math.radians(90), 4, 'X'))
    for f in bm.faces[-12:]:
        f.material_index = 1
    return build_mesh_obj("Mesh_ChestGear", bm, [mats["leather"], mats["brass"]], smooth_angle=35.0)


def build_robe(mats):
    bm = bmesh.new()
    segs = 18
    rings = [ellipse_ring(0.0, 0.0, 0.950, 0.172, 0.132, segs=segs),
             ellipse_ring(0.0, 0.0, 0.740, 0.240, 0.185, segs=segs),
             ellipse_ring(0.0, 0.0, 0.520, 0.300, 0.240, segs=segs)]
    hem = ellipse_ring(0.0, 0.0, 0.360, 0.330, 0.270, segs=segs)
    hem = [(x, y, z + (0.07 if i % 2 else -0.03) + 0.03 * math.sin(i * 1.9)) for i, (x, y, z) in enumerate(hem)]
    add_loft(bm, rings + [hem], cap_bottom=False, cap_top=False, mat_idx=0)

    # Wine sash panel hanging in front (ref: cat wizard), with a rune stripe.
    rows = [(0.96, -0.150, 0.065, 0.0, 0.004), (0.74, -0.200, 0.072, 0.004, 0.006), (0.46, -0.258, 0.078, 0.006, 0.006)]
    cloth_panel(bm, rows, cols=5, thick=0.010, hem_tatters=[0.0, -0.05, 0.02, -0.06, 0.0], fold_waves=1.0, mat_idx=1)
    add_polyline_trim(bm, [(0.0, by - 0.008, z) for (z, by, _, _, _) in rows[:-1]] + [(0.0, -0.262, 0.52)], 0.016, 0.008, 2)

    # Belt + pouches + glowing frost amulet (ref: cat wizard / blue wizard).
    add_loft(bm, [ellipse_ring(0.0, 0.0, 0.925, 0.176, 0.136, segs=16, front_bulge=0.012),
                  ellipse_ring(0.0, 0.0, 0.985, 0.172, 0.133, segs=16, front_bulge=0.012)], mat_idx=3)
    for (x, y, z, sx, sy, sz, rz) in ((0.19, -0.04, 0.86, 0.07, 0.10, 0.11, 10), (-0.14, -0.12, 0.87, 0.08, 0.06, 0.09, -30),
                                      (0.08, 0.15, 0.88, 0.09, 0.06, 0.10, 0)):
        bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((x, y, z)) @ Matrix.Rotation(math.radians(rz), 4, 'Z')
                              @ Matrix.Diagonal((sx, sy, sz, 1)))
        for f in bm.faces[-6:]:
            f.material_index = 3
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.032,
                               matrix=Matrix.Translation((-0.075, -0.158, 0.900)) @ Matrix.Diagonal((1.0, 0.7, 1.2, 1)))
    for f in bm.faces[-20:]:
        f.material_index = 2
    return build_mesh_obj("Mesh_Robe", bm, [mats["robe"], mats["sash"], mats["rune"], mats["leather"]], smooth_angle=45.0)


def build_sleeve(mats, side_name, s):
    """Wide tattered sleeve over the forearm."""
    bm = bmesh.new()
    rings = [ellipse_ring(s * 0.330, 0.012, 1.080, 0.070, 0.072, segs=10),
             ellipse_ring(s * 0.358, -0.004, 0.955, 0.098, 0.100, segs=10)]
    end = ellipse_ring(s * 0.386, -0.020, 0.840, 0.128, 0.122, segs=10)
    end = [(x, y, z - (0.05 if i % 2 else 0.0)) for i, (x, y, z) in enumerate(end)]
    add_loft(bm, rings + [end], cap_bottom=False, cap_top=False, mat_idx=0)
    return build_mesh_obj(f"Mesh_Sleeve_{side_name}", bm, [mats["cloak"]], smooth_angle=45.0)


def build_cloak(mats):
    bm = bmesh.new()
    cloth_panel(bm, rows=[
        (1.45, 0.130, 0.190, 0.006, 0.020),
        (1.15, 0.195, 0.270, 0.020, 0.030),
        (0.80, 0.265, 0.330, 0.032, 0.040),
        (0.42, 0.320, 0.370, 0.040, 0.045),
    ], cols=15, thick=0.016, fold_waves=3.5,
        hem_tatters=[0.04, -0.10, 0.02, -0.14, 0.05, -0.08, -0.16, 0.03, -0.12, 0.04, -0.09, -0.15, 0.02, -0.11, 0.05],
        tatter_prev_row=0.4)
    return build_mesh_obj("Mesh_Cloak", bm, [mats["cloak"]], smooth_angle=55.0)


# ---------------------------------------------------------------------------
# Props: gnarled frost staff (grip at origin, +Z) and off-hand frost wisp
# ---------------------------------------------------------------------------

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


def build_staff(mats):
    bm = bmesh.new()
    # Wobbly knotted shaft.
    zs = [-0.66, -0.40, -0.12, 0.15, 0.42, 0.68, 0.92, 1.08]
    pts = [(0.022 * math.sin(i * 1.7), 0.018 * math.cos(i * 2.3), z) for i, z in enumerate(zs)]
    radii = [0.012, 0.020, 0.018, 0.022, 0.019, 0.024, 0.026, 0.030]
    _tube(bm, pts, radii, 0)
    for i in (2, 5):                                   # knots
        bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.032, matrix=Matrix.Translation(pts[i]))
        for f in bm.faces[-20:]:
            f.material_index = 0
    # Cloth wraps at the grip and under the head.
    for z in (0.02, 0.08, 0.86, 0.92):
        add_loft(bm, [ellipse_ring(0.01, 0.0, z, 0.028, 0.028, segs=8), ellipse_ring(0.01, 0.0, z + 0.035, 0.028, 0.028, segs=8)],
                 mat_idx=1)
    # Forked claw cradling the orb (3 curling prongs).
    top = Vector(pts[-1])
    orb_c = top + Vector((0.0, 0.0, 0.17))
    for k in range(3):
        a = 2 * math.pi * k / 3 + 0.4
        d = Vector((math.cos(a), math.sin(a), 0.0))
        prong = [top, top + d * 0.05 + Vector((0, 0, 0.06)), top + d * 0.09 + Vector((0, 0, 0.16)),
                 top + d * 0.06 + Vector((0, 0, 0.26)), top + d * 0.01 + Vector((0, 0, 0.29))]
        _tube(bm, [tuple(p) for p in prong], [0.022, 0.018, 0.014, 0.009, 0.003], 0, segs=5)
    bmesh.ops.create_icosphere(bm, subdivisions=2, radius=0.075, matrix=Matrix.Translation(orb_c))
    for f in bm.faces[-80:]:
        f.material_index = 2
    # Side branch with a hanging ember lantern (ref: cat wizard).
    b0 = Vector(pts[6])
    branch = [b0, b0 + Vector((-0.07, 0.0, 0.05)), b0 + Vector((-0.15, 0.0, 0.06)), b0 + Vector((-0.19, 0.0, 0.03))]
    _tube(bm, [tuple(p) for p in branch], [0.016, 0.013, 0.010, 0.006], 0, segs=5)
    hook = branch[-1]
    add_polyline_trim(bm, [tuple(hook), tuple(hook + Vector((0, 0, -0.10)))], 0.006, 0.006, 3, pad=0.0)
    lc = hook + Vector((0.0, 0.0, -0.16))
    add_loft(bm, [ellipse_ring(lc.x, lc.y, lc.z + 0.06, 0.012, 0.012, segs=6),
                  ellipse_ring(lc.x, lc.y, lc.z + 0.03, 0.040, 0.040, segs=6),
                  ellipse_ring(lc.x, lc.y, lc.z - 0.03, 0.040, 0.040, segs=6),
                  ellipse_ring(lc.x, lc.y, lc.z - 0.07, 0.006, 0.006, segs=6)], mat_idx=4)   # glowing glass
    for dz in (0.045, -0.045):                                                       # brass bands
        add_loft(bm, [ellipse_ring(lc.x, lc.y, lc.z + dz - 0.008, 0.044, 0.044, segs=6),
                      ellipse_ring(lc.x, lc.y, lc.z + dz + 0.008, 0.044, 0.044, segs=6)], mat_idx=3)
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=0.030, matrix=Matrix.Translation(tuple(lc)))
    for f in bm.faces[-20:]:
        f.material_index = 4
    return build_mesh_obj("Equip_FrostStaff", bm, [mats["wood"], mats["leather"], mats["frost"], mats["brass"],
                                                   mats["ember"]], smooth_angle=35.0)


def build_wisp(mats):
    """Floating frost flame above the off-hand palm."""
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=2, radius=0.045, matrix=Matrix.Translation((0.0, 0.0, 0.0)))
    for k in range(5):
        a = 2 * math.pi * k / 5
        _blade(bm, (math.cos(a) * 0.025, math.sin(a) * 0.025, 0.02),
               (math.cos(a) * 0.02, math.sin(a) * 0.02, 0.10 + 0.03 * (k % 2)), (-math.sin(a), math.cos(a), 0), 0.03, 0.01, 0)
    return build_mesh_obj("Equip_FrostWisp", bm, [mats["frost"]], smooth_angle=60.0)


# ---------------------------------------------------------------------------

def build(kit, mats):
    parts = {}
    parts.update(basic_torso(mats, body_mat="tunic", belt_mat="leather", bulk=0.9, chest=0.92))
    parts.update(basic_limbs(mats, arm_mat="cloak", forearm_mat="tunic", hand_mat="void",
                             thigh_mat="tunic", shin_mat="tunic", boot_mat="leather", bulk=0.9))
    parts.update(basic_head(mats, skin_mat="void"))

    parts["GlowEyes"] = (build_face(mats), "head")
    parts["Hat"] = (build_hat(mats), "head")
    parts["Scarf"] = (build_scarf(mats), "neck")
    parts["Mantle"] = (build_mantle(mats), "chest")
    parts["RuneBeads"] = (build_rune_beads(mats), "chest")
    parts["ChestGear"] = (build_chest_gear(mats), "chest")
    parts["Robe"] = (build_robe(mats), "pelvis")
    for side_name, s in mirror_sides():
        parts[f"Sleeve_{side_name}"] = (build_sleeve(mats, side_name, s), f"forearm_{side_name.lower()}")
    parts["Cloak"] = (build_cloak(mats), "cape")

    return {
        "parts": parts,
        "props": [
            # same caster Idle as the cleric -> same solved rotation keeps the staff ~upright
            Prop(build_staff(mats), "Socket_Hand_R", (-0.392, -0.040, 0.795), (22.7, -8.9, -12.8)),
            Prop(build_wisp(mats), "Socket_Hand_L", (0.392, -0.150, 0.800), (0.0, 0.0, 0.0)),
        ],
    }


def animate(P):
    default_animations(P, ANIM_STYLE)
    # Frost Nova: staff raised high, then slammed into the ground in a crouch.
    raised = {"Spine": (-8, 0, 0), "Chest": (-8, 0, 0), "Head": (-10, 0, 0),
              "UpperArm_R": (115, 0, -8), "Forearm_R": (25, 0, 0), "Hand_R": (-95, 0, 0),
              "UpperArm_L": (30, 0, 45), "Forearm_L": (20, 0, 0),
              "Cape_01": (-6, 0, 0), "Cape_02": (-4, 0, 0)}
    slam = {"Spine": (22, 0, 0), "Chest": (12, 0, 0), "Head": (-8, 0, 0),
            "UpperArm_R": (55, 0, -10), "Forearm_R": (25, 0, 0), "Hand_R": (-45, 0, 0),
            "UpperArm_L": (20, 0, 60), "Forearm_L": (10, 0, 0),
            "Thigh_L": (30, 0, 8), "Shin_L": (-45, 0, 0), "Thigh_R": (25, 0, -8), "Shin_R": (-40, 0, 0),
            "Cape_01": (-22, 0, 0), "Cape_02": (-12, 0, 0), "Cape_03": (-8, 0, 0)}
    P.keyframes("Cast_FrostNova", [
        (1, {}, {}),
        (12, raised, {"Pelvis": (0, 0.03, 0)}),
        (18, slam, {"Pelvis": (0, -0.14, 0.03)}),
        (28, slam, {"Pelvis": (0, -0.13, 0.03)}),
        (40, {}, {}),
    ])
    # Frost Bolt: off-hand thrust toward the target, staff held back.
    P.keyframes("Cast_FrostBolt", [
        (1, {}, {}),
        (8, {"Spine": (4, -18, 0), "Chest": (2, -14, 0), "UpperArm_L": (60, 0, 15), "Forearm_L": (55, 0, 0),
             "UpperArm_R": (-10, 0, -14), "Forearm_R": (22, 0, 8)}, {}),
        (14, {"Spine": (10, 14, 0), "Chest": (8, 12, 0), "UpperArm_L": (88, 0, 8), "Forearm_L": (5, 0, 0),
              "UpperArm_R": (-14, 0, -14), "Forearm_R": (22, 0, 8), "Cape_01": (-8, 0, 0)}, {"Pelvis": (0, 0, 0.04)}),
        (26, {}, {}),
    ])
