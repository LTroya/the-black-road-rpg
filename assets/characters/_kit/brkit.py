"""
brkit — shared Blender 5.x character pipeline for Black Road RPG.

Everything that is identical between characters lives here: mesh helpers,
materials, the shared humanoid rig, skinning by role, NLA animation helpers,
studio renders, the 2x2 preview sheet, .blend save and Godot .glb export.

A character only provides `assets/characters/<name>/character.py`
(see assets/characters/README.md and _template/character.py).

Run:
  blender -b --factory-startup --python assets/characters/_kit/build.py -- <name> [--quick] [--out DIR]

Conventions: character faces -Y, +Z up, character Right = -X, Left = +X, 1 unit = 1 m.
"""

import math
import os
import random
import sys

import bpy
import bmesh
from mathutils import Vector, Matrix, Euler

KIT_DIR = os.path.dirname(os.path.abspath(__file__))
CHARACTERS_DIR = os.path.dirname(KIT_DIR)
REPO_ROOT = os.path.abspath(os.path.join(CHARACTERS_DIR, "..", ".."))
GODOT_CHAR_DIR = os.path.join(REPO_ROOT, "client-godot", "assets", "models", "characters")


# ---------------------------------------------------------------------------
# Scene, materials, mesh helpers
# ---------------------------------------------------------------------------

def clear_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def make_material(name, base_color, metallic=0.0, roughness=0.5, coat=0.0, sheen=0.0,
                  emission=None, emission_strength=0.0):
    mat = bpy.data.materials.new(name=name)
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = (*base_color, 1.0)
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    if coat > 0.0 and "Coat Weight" in bsdf.inputs:
        bsdf.inputs["Coat Weight"].default_value = coat
    if sheen > 0.0 and "Sheen Weight" in bsdf.inputs:
        bsdf.inputs["Sheen Weight"].default_value = sheen
    if emission is not None and "Emission Color" in bsdf.inputs:
        bsdf.inputs["Emission Color"].default_value = (*emission, 1.0)
        bsdf.inputs["Emission Strength"].default_value = emission_strength
    return mat


def make_gradient_cloth_material(name, top_color, bottom_color, roughness=0.78,
                                 z_min=0.15, z_max=1.45, sheen=0.25):
    """Cloth that darkens toward the hem (object-space Z gradient, glTF friendly)."""
    mat = bpy.data.materials.new(name=name)
    nt = mat.node_tree
    bsdf = nt.nodes.get("Principled BSDF")
    bsdf.inputs["Metallic"].default_value = 0.0
    bsdf.inputs["Roughness"].default_value = roughness
    if "Sheen Weight" in bsdf.inputs:
        bsdf.inputs["Sheen Weight"].default_value = sheen
    tex_coord = nt.nodes.new("ShaderNodeTexCoord")
    sep = nt.nodes.new("ShaderNodeSeparateXYZ")
    map_r = nt.nodes.new("ShaderNodeMapRange")
    map_r.inputs["From Min"].default_value = z_min
    map_r.inputs["From Max"].default_value = z_max
    map_r.clamp = True
    mix = nt.nodes.new("ShaderNodeMix")
    mix.data_type = 'RGBA'
    mix.inputs["A"].default_value = (*bottom_color, 1.0)
    mix.inputs["B"].default_value = (*top_color, 1.0)
    nt.links.new(tex_coord.outputs["Object"], sep.inputs["Vector"])
    nt.links.new(sep.outputs["Z"], map_r.inputs["Value"])
    nt.links.new(map_r.outputs["Result"], mix.inputs["Factor"])
    nt.links.new(mix.outputs["Result"], bsdf.inputs["Base Color"])
    return mat


def link_object(obj, collection=None):
    (collection or bpy.context.scene.collection).objects.link(obj)
    return obj


def set_auto_smooth(obj, angle_deg=38.0):
    mesh = obj.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bm.edges.ensure_lookup_table()
    rad = math.radians(angle_deg)
    for f in bm.faces:
        f.smooth = True
    for e in bm.edges:
        if len(e.link_faces) == 2:
            if e.calc_face_angle(0.0) > rad:
                e.smooth = False
        else:
            e.smooth = False
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()


def add_loft(bm, rings, cap_bottom=True, cap_top=True, mat_idx=0):
    """Skin a list of equal-length point rings into quads (+ optional n-gon caps)."""
    bm_rings = [[bm.verts.new(Vector(p)) for p in ring] for ring in rings]
    faces = []
    n = len(bm_rings[0])
    for r_i in range(len(bm_rings) - 1):
        r0, r1 = bm_rings[r_i], bm_rings[r_i + 1]
        for i in range(n):
            j = (i + 1) % n
            f = bm.faces.new((r0[i], r0[j], r1[j], r1[i]))
            f.material_index = mat_idx
            faces.append(f)
    if cap_bottom and n >= 3:
        f = bm.faces.new(list(reversed(bm_rings[0])))
        f.material_index = mat_idx
        faces.append(f)
    if cap_top and n >= 3:
        f = bm.faces.new(bm_rings[-1])
        f.material_index = mat_idx
        faces.append(f)
    return faces


def ellipse_ring(cx, cy, z, rx, ry, segs=14, front_bulge=0.0, back_bulge=0.0, pec_split=0.0, phase=0.0):
    """Horizontal ellipse ring at height z. front = -Y. pec_split adds twin pectoral swells."""
    pts = []
    for i in range(segs):
        a = phase + (2.0 * math.pi * i) / segs
        ca, sa = math.cos(a), math.sin(a)
        x = cx + ca * rx
        y = cy + sa * ry
        if sa < 0:
            y -= (abs(sa) ** 1.8) * front_bulge
            if pec_split > 0.0:
                y -= pec_split * (math.sin(abs(ca) * math.pi) ** 1.5) * abs(sa)
        else:
            y += (abs(sa) ** 1.8) * back_bulge
        pts.append((x, y, z))
    return pts


def add_strap_segment(bm, p0, p1, width, thick, mat_idx, pad=0.008):
    """Box spanning p0->p1 (straps, trims, ridges). width = local Z, thick = local Y."""
    v0, v1 = Vector(p0), Vector(p1)
    vec = v1 - v0
    rot = vec.to_track_quat('X', 'Z').to_matrix().to_4x4()
    bmesh.ops.create_cube(
        bm, size=1.0,
        matrix=Matrix.Translation((v0 + v1) * 0.5) @ rot @ Matrix.Diagonal((vec.length + pad, thick, width, 1.0))
    )
    for f in bm.faces[-6:]:
        f.material_index = mat_idx


def add_polyline_trim(bm, pts, width, thick, mat_idx, pad=0.010):
    """Chain of strap segments through pts (brow ridges, chest chevrons, belts)."""
    for i in range(len(pts) - 1):
        add_strap_segment(bm, pts[i], pts[i + 1], width, thick, mat_idx, pad=pad)


def build_mesh_obj(name, bm, materials, smooth_angle=38.0):
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    for m in materials:
        obj.data.materials.append(m)
    link_object(obj)
    set_auto_smooth(obj, smooth_angle)
    return obj


def mirror_sides():
    """Iterate (side_name, sign): L = +X, R = -X."""
    return (("L", 1.0), ("R", -1.0))


# ---------------------------------------------------------------------------
# Reusable part generators (parametric; pass your own numbers to restyle)
# ---------------------------------------------------------------------------

def cloth_panel(bm, rows, cols=15, thick=0.016, hem_tatters=None, fold_waves=3.5,
                fold_secondary=0.35, mat_idx=0, tatter_prev_row=0.30, x_offset=0.0, x_skew=0.0):
    """Thick draped cloth sheet (capes, cloaks, tabards, loincloths).

    rows: [(z, base_y, half_w, fold_amp, bow_y), ...] top -> bottom.
      base_y > 0 hangs behind the body (cape), < 0 in front (tabard).
    hem_tatters: per-column Z offsets for the bottom row (len == cols) -> torn hem.
    x_skew: X drift per meter of drop (asymmetric cloaks).
    """
    hem = hem_tatters or [0.0] * cols
    front_grid, back_grid = [], []
    z_top = rows[0][0]
    for ri, (z, base_y, hw, amp, bow) in enumerate(rows):
        rf, rb = [], []
        for ci in range(cols):
            u = (ci / (cols - 1)) * 2.0 - 1.0
            x = x_offset + u * hw + (z_top - z) * x_skew
            fold = math.sin(u * math.pi * fold_waves) * amp + math.cos(u * math.pi * 2.0) * amp * fold_secondary
            y = base_y + (1.0 - u * u) * bow * (1 if base_y >= 0 else -1) + fold
            if ri == len(rows) - 1:
                dz = hem[ci]
            elif ri == len(rows) - 2:
                dz = hem[ci] * tatter_prev_row
            else:
                dz = 0.0
            rf.append(bm.verts.new(Vector((x, y - thick * 0.5, z + dz))))
            rb.append(bm.verts.new(Vector((x, y + thick * 0.5, z + dz))))
        front_grid.append(rf)
        back_grid.append(rb)
    n = len(rows)
    for r in range(n - 1):
        for c in range(cols - 1):
            bm.faces.new((back_grid[r][c], back_grid[r][c + 1], back_grid[r + 1][c + 1], back_grid[r + 1][c])).material_index = mat_idx
            bm.faces.new((front_grid[r][c + 1], front_grid[r][c], front_grid[r + 1][c], front_grid[r + 1][c + 1])).material_index = mat_idx
        bm.faces.new((front_grid[r][0], back_grid[r][0], back_grid[r + 1][0], front_grid[r + 1][0])).material_index = mat_idx
        bm.faces.new((back_grid[r][-1], front_grid[r][-1], front_grid[r + 1][-1], back_grid[r + 1][-1])).material_index = mat_idx
    for c in range(cols - 1):
        bm.faces.new((back_grid[-1][c], back_grid[-1][c + 1], front_grid[-1][c + 1], front_grid[-1][c])).material_index = mat_idx
        bm.faces.new((front_grid[0][c], front_grid[0][c + 1], back_grid[0][c + 1], back_grid[0][c])).material_index = mat_idx


def basic_limbs(mats, arm_mat="cloth", forearm_mat="cloth", hand_mat="leather", thigh_mat="leather",
                shin_mat="cloth", boot_mat="leather", s_scale=1.0, bulk=1.0):
    """Plain humanoid arms/legs/hands/boots that fit the default rig.

    Returns parts dict {key: (obj, role)}. Use it as the base layer of a new character,
    then add armor pieces on top (pauldrons, greaves...) as extra parts with the same roles.
    bulk scales limb thickness (0.85 slim rogue, 1.0 default, 1.15 brute).
    """
    parts = {}
    k = s_scale
    b = bulk
    for side_name, s in mirror_sides():
        sl = side_name.lower()
        bm = bmesh.new()
        add_loft(bm, [
            ellipse_ring(s * 0.240 * k, 0.004, 1.370, 0.068 * b, 0.072 * b, segs=10),
            ellipse_ring(s * 0.285 * k, 0.006, 1.225, 0.064 * b, 0.068 * b, segs=10),
            ellipse_ring(s * 0.325 * k, 0.012, 1.085, 0.056 * b, 0.058 * b, segs=10),
        ], mat_idx=0)
        parts[f"UpperArm_{side_name}"] = (build_mesh_obj(f"Mesh_UpperArm_{side_name}", bm, [mats[arm_mat]]), f"upperarm_{sl}")

        bm = bmesh.new()
        add_loft(bm, [
            ellipse_ring(s * 0.328 * k, 0.008, 1.085, 0.056 * b, 0.058 * b, segs=10),
            ellipse_ring(s * 0.355 * k, -0.012, 0.955, 0.052 * b, 0.055 * b, segs=10),
            ellipse_ring(s * 0.378 * k, -0.028, 0.845, 0.040 * b, 0.042 * b, segs=10),
        ], mat_idx=0)
        parts[f"Forearm_{side_name}"] = (build_mesh_obj(f"Mesh_Forearm_{side_name}", bm, [mats[forearm_mat]]), f"forearm_{sl}")

        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0, matrix=Matrix.Translation((s * 0.392 * k, -0.038, 0.795))
                              @ Matrix.Rotation(math.radians(s * 10), 4, 'Y') @ Matrix.Diagonal((0.080 * b, 0.088 * b, 0.105, 1.0)))
        bmesh.ops.bevel(bm, geom=bm.edges[:], offset=0.014, segments=2, affect='EDGES')
        parts[f"Hand_{side_name}"] = (build_mesh_obj(f"Mesh_Hand_{side_name}", bm, [mats[hand_mat]], smooth_angle=40.0), f"hand_{sl}")

        bm = bmesh.new()
        add_loft(bm, [
            ellipse_ring(s * 0.128 * k, 0.002, 0.875, 0.100 * b, 0.108 * b, segs=12),
            ellipse_ring(s * 0.145 * k, -0.005, 0.695, 0.092 * b, 0.099 * b, segs=12),
            ellipse_ring(s * 0.158 * k, -0.012, 0.535, 0.074 * b, 0.080 * b, segs=12),
        ], mat_idx=0)
        parts[f"Thigh_{side_name}"] = (build_mesh_obj(f"Mesh_Thigh_{side_name}", bm, [mats[thigh_mat]], smooth_angle=42.0), f"thigh_{sl}")

        bm = bmesh.new()
        add_loft(bm, [
            ellipse_ring(s * 0.158 * k, -0.010, 0.535, 0.074 * b, 0.080 * b, segs=12),
            ellipse_ring(s * 0.164 * k, 0.002, 0.360, 0.070 * b, 0.078 * b, segs=12, back_bulge=0.016),
            ellipse_ring(s * 0.170 * k, 0.008, 0.150, 0.052 * b, 0.058 * b, segs=12),
        ], mat_idx=0)
        parts[f"Shin_{side_name}"] = (build_mesh_obj(f"Mesh_Shin_{side_name}", bm, [mats[shin_mat]]), f"shin_{sl}")

        bm = bmesh.new()
        cx = s * 0.172 * k
        add_loft(bm, [
            [(cx - 0.058, 0.074, 0.000), (cx + 0.058, 0.074, 0.000), (cx + 0.062, -0.105, 0.000),
             (cx + 0.036, -0.185, 0.000), (cx - 0.036, -0.185, 0.000), (cx - 0.062, -0.105, 0.000)],
            [(cx - 0.056, 0.070, 0.065), (cx + 0.056, 0.070, 0.065), (cx + 0.058, -0.092, 0.060),
             (cx + 0.028, -0.160, 0.042), (cx - 0.028, -0.160, 0.042), (cx - 0.058, -0.092, 0.060)],
            [(cx - 0.052, 0.060, 0.170), (cx + 0.052, 0.060, 0.170), (cx + 0.050, -0.052, 0.165),
             (cx + 0.024, -0.075, 0.150), (cx - 0.024, -0.075, 0.150), (cx - 0.050, -0.052, 0.165)],
        ], mat_idx=0)
        parts[f"Foot_{side_name}"] = (build_mesh_obj(f"Mesh_Foot_{side_name}", bm, [mats[boot_mat]], smooth_angle=34.0), f"foot_{sl}")
    return parts


def basic_torso(mats, body_mat="cloth", belt_mat="leather", bulk=1.0, chest=1.0):
    """Simple torso + neck + belt + pelvis block on the default rig. Returns parts dict."""
    parts = {}
    b, c = bulk, chest
    bm = bmesh.new()
    profile = [
        (0.955, 0.160, 0.118, 0.010, 0.008), (1.035, 0.152, 0.114, 0.014, 0.010),
        (1.125, 0.178 * c, 0.126, 0.020, 0.012), (1.215, 0.214 * c, 0.138, 0.024, 0.016),
        (1.310, 0.232 * c, 0.144, 0.026, 0.020), (1.395, 0.220 * c, 0.134, 0.016, 0.018),
        (1.455, 0.172, 0.112, 0.008, 0.012), (1.495, 0.100, 0.092, 0.004, 0.006),
    ]
    add_loft(bm, [ellipse_ring(0.0, 0.0, z, rx * b, ry * b, segs=16, front_bulge=fb, back_bulge=bb)
                  for (z, rx, ry, fb, bb) in profile], mat_idx=0)
    add_loft(bm, [ellipse_ring(0.0, 0.005, 1.46, 0.072, 0.072, segs=10),
                  ellipse_ring(0.0, 0.002, 1.60, 0.066, 0.068, segs=10)], mat_idx=0)
    add_loft(bm, [ellipse_ring(0.0, 0.002, 0.935, 0.170 * b, 0.130 * b, segs=16, front_bulge=0.014),
                  ellipse_ring(0.0, 0.002, 1.005, 0.166 * b, 0.126 * b, segs=16, front_bulge=0.014)], mat_idx=1)
    parts["Torso"] = (build_mesh_obj("Mesh_Torso", bm, [mats[body_mat], mats[belt_mat]], smooth_angle=36.0), "torso")

    bm = bmesh.new()
    add_loft(bm, [ellipse_ring(0.0, 0.004, 0.820, 0.164 * b, 0.126 * b, segs=14),
                  ellipse_ring(0.0, 0.004, 0.955, 0.168 * b, 0.128 * b, segs=14)], mat_idx=0)
    parts["Pelvis"] = (build_mesh_obj("Mesh_Pelvis", bm, [mats[body_mat]]), "pelvis")
    return parts


def basic_head(mats, skin_mat="skin", hood_mat=None):
    """Egg head (+ optional hood shell) bound to Head."""
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=14, v_segments=10, radius=0.105,
                              matrix=Matrix.Translation((0.0, -0.008, 1.69)) @ Matrix.Diagonal((0.86, 0.98, 1.12, 1.0)))
    mat_list = [mats[skin_mat]]
    if hood_mat:
        bmesh.ops.create_uvsphere(bm, u_segments=14, v_segments=10, radius=0.128,
                                  matrix=Matrix.Translation((0.0, 0.018, 1.71)) @ Matrix.Diagonal((0.95, 1.05, 1.10, 1.0)))
        n_hood = 14 * 10
        for f in bm.faces[-n_hood:]:
            f.material_index = 1
        mat_list.append(mats[hood_mat])
    return {"Head": (build_mesh_obj("Mesh_Head", bm, mat_list, smooth_angle=50.0), "head")}


# ---------------------------------------------------------------------------
# Organic / creature building blocks (rocks, leaves, moss, glowing runes).
# Every function takes the material slot index `mat` of the mesh being built.
# ---------------------------------------------------------------------------

def faces_of(verts):
    """Faces touching the given verts (to set material_index on freshly created primitives)."""
    return {f for v in verts for f in v.link_faces}


def add_rock(bm, center, radii, seed, mat=0, jitter=0.12, box=0.32, rot=(0.0, 0.0, 0.0), subdiv=1, floor=None):
    """Faceted boulder: icosphere pushed toward a cube (box 0..1) with per-vertex radial noise.
    box=0, jitter~0.03, subdiv=2 gives a smooth pebble; floor clamps world Z (flat soles)."""
    rng = random.Random(seed)
    verts = bmesh.ops.create_icosphere(bm, subdivisions=subdiv, radius=1.0)["verts"]
    xf = Matrix.Translation(center) @ Euler([math.radians(a) for a in rot], 'XYZ').to_matrix().to_4x4()
    for v in verts:
        d = v.co.normalized()
        m = max(abs(d.x), abs(d.y), abs(d.z))
        p = d.lerp(d / m * 0.84, box) * (1.0 + rng.uniform(-jitter, jitter))
        w = xf @ Vector((p.x * radii[0], p.y * radii[1], p.z * radii[2]))
        if floor is not None and w.z < floor:
            w.z = floor
        v.co = w
    for f in faces_of(verts):
        f.material_index = mat


def rock_face_distance(radius, box):
    """Distance from an add_rock center to its (flattened) face along an axis: put decals there."""
    return radius * (1.0 - 0.16 * box)


def add_leaf(bm, base, direction, length, width, mat=0, droop=0.25, face_normal=None):
    """Rounded, slightly drooping leaf (or petal) from base along direction (thin two-sided slab).
    face_normal: lay the leaf flat on a surface with that normal (plastered leaves, petals)."""
    b = Vector(base)
    d = Vector(direction).normalized()
    if face_normal is not None:
        side = Vector(face_normal).cross(d).normalized() * width
    else:
        ref = Vector((0.0, 0.0, 1.0)) if abs(d.z) < 0.9 else Vector((1.0, 0.0, 0.0))
        side = d.cross(ref).normalized() * width
    n = d.cross(side).normalized() * 0.006
    sag = Vector((0.0, 0.0, -droop * length))
    q1, q2 = b + d * length * 0.28, b + d * length * 0.64 + sag * 0.4
    ring = [b, q1 + side * 0.8, q2 + side * 0.85, b + d * length + sag, q2 - side * 0.85, q1 - side * 0.8]
    top = [bm.verts.new(p + n) for p in ring]
    bot = [bm.verts.new(p - n) for p in ring]
    bm.faces.new(top).material_index = mat
    bm.faces.new(list(reversed(bot))).material_index = mat


def _ellipsoid_dir(rng, min_up):
    while True:
        d = Vector((rng.gauss(0, 1), rng.gauss(0, 1), rng.gauss(0, 1)))
        if d.length > 1e-6:
            d.normalize()
            if d.z >= min_up:
                return d


def scatter_moss(bm, rng, center, radii, count, size=(0.06, 0.12), min_up=0.25, sink=0.45, mat=0):
    """Lumpy moss clumps over the part of an ellipsoid whose normal.z >= min_up."""
    c = Vector(center)
    for _ in range(count):
        d = _ellipsoid_dir(rng, min_up)
        p = c + Vector((d.x * radii[0], d.y * radii[1], d.z * radii[2]))
        r = rng.uniform(*size)
        add_rock(bm, p - d * r * sink, (r * 1.15, r * 1.15, r * 0.8), rng.randrange(1 << 30), mat=mat,
                 jitter=0.25, box=0.0)


def scatter_leaves(bm, rng, center, radii, count, min_up=0.2, length=(0.12, 0.22), mat=0, width_ratio=0.30):
    """Leaves sprouting outward/upward from the surface of an ellipsoid."""
    c = Vector(center)
    for _ in range(count):
        d = _ellipsoid_dir(rng, min_up)
        p = c + Vector((d.x * radii[0], d.y * radii[1], d.z * radii[2]))
        tilt = Vector((rng.uniform(-0.5, 0.5), rng.uniform(-0.5, 0.5), rng.uniform(-0.1, 0.5)))
        L = rng.uniform(*length)
        add_leaf(bm, p - d * 0.02, d + tilt, L, L * width_ratio, mat=mat)


def add_glow_line(bm, pts, normal, width=0.026, depth=0.05, mat=0):
    """Chain of flat boxes through pts lying on a surface with the given outward normal
    (runes, glowing cracks, seams). Unlike add_polyline_trim the strip never twists."""
    n = Vector(normal).normalized()
    for a, b in zip(pts, pts[1:]):
        a, b = Vector(a), Vector(b)
        x = b - a
        length = x.length
        x.normalize()
        z = x.cross(n).normalized()
        y = z.cross(x)
        basis = Matrix((x, y, z)).transposed().to_4x4()
        mtx = Matrix.Translation((a + b) * 0.5) @ basis @ Matrix.Diagonal((length + width * 0.8, depth, width, 1.0))
        for f in faces_of(bmesh.ops.create_cube(bm, size=1.0, matrix=mtx)["verts"]):
            f.material_index = mat



def add_orb(bm, center, radius, mat=0, seed=1):
    """Smooth sphere (glowing cores, gems, sparks)."""
    add_rock(bm, center, (radius, radius, radius), seed, mat=mat, jitter=0.02, box=0.0, subdiv=2)


def add_spike(bm, base, height, radius, tilt_deg, mat=0, segments=4):
    """Crystal / stone / metal spike from `base` along local +Z, tilted by `tilt_deg` (XYZ degrees)."""
    mtx = (Matrix.Translation(base) @ Euler([math.radians(a) for a in tilt_deg], 'XYZ').to_matrix().to_4x4()
           @ Matrix.Translation((0.0, 0.0, height * 0.5)))
    res = bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=True, segments=segments, radius1=radius,
                                radius2=0.0, depth=height, matrix=mtx)
    for f in faces_of(res["verts"]):
        f.material_index = mat


def add_column(bm, x, y, levels, mat=0, segs=10):
    """Lofted column through horizontal rings: levels = [(z, rx, ry, dx, dy), ...] (limbs, bodies, bells)."""
    add_loft(bm, [ellipse_ring(x + dx, y + dy, z, rx, ry, segs=segs) for z, rx, ry, dx, dy in levels], mat_idx=mat)


def add_ring_trim(bm, cx, cy, z, rx, ry, width=0.035, thick=0.03, mat=0, segs=16, arc=(0.0, 360.0)):
    """Horizontal band (or arc of one) around an ellipse: bracers, belts, rims, halos."""
    a0, a1 = arc
    n = max(2, int(segs * (a1 - a0) / 360.0) + 1)
    pts = [(cx + math.cos(math.radians(a0 + (a1 - a0) * i / (n - 1))) * rx,
            cy + math.sin(math.radians(a0 + (a1 - a0) * i / (n - 1))) * ry, z) for i in range(n)]
    add_polyline_trim(bm, pts, width, thick, mat)

# ---------------------------------------------------------------------------
# Shared humanoid rig (~26 bones). Same bone names for every character so Godot
# can share/retarget animations and attach equipment to Socket_* bones.
# ---------------------------------------------------------------------------

def default_rig():
    """{bone: (head, tail, parent, connect, align_roll)} — spartan_warlord proportions (1.86 m)."""
    r = {
        "Root": ((0.0, 0.0, 0.0), (0.0, -0.20, 0.0), None, False, False),
        "Pelvis": ((0.0, 0.0, 0.90), (0.0, 0.0, 1.03), "Root", False, True),
        "Spine": ((0.0, 0.0, 1.03), (0.0, 0.0, 1.24), "Pelvis", True, True),
        "Chest": ((0.0, 0.0, 1.24), (0.0, 0.0, 1.47), "Spine", True, True),
        "Neck": ((0.0, 0.0, 1.47), (0.0, 0.0, 1.58), "Chest", True, True),
        "Head": ((0.0, 0.0, 1.58), (0.0, 0.0, 1.86), "Neck", True, True),
        "Socket_Head": ((0.0, 0.0, 1.66), (0.0, -0.15, 1.66), "Head", False, False),
        "Socket_Back": ((0.0, 0.17, 1.32), (0.0, 0.30, 1.32), "Chest", False, False),
        "Cape_01": ((0.0, 0.14, 1.43), (0.0, 0.22, 1.02), "Chest", False, True),
        "Cape_02": ((0.0, 0.22, 1.02), (0.0, 0.29, 0.62), "Cape_01", True, True),
        "Cape_03": ((0.0, 0.29, 0.62), (0.0, 0.38, 0.22), "Cape_02", True, True),
    }
    for side, s in mirror_sides():
        r[f"Clavicle_{side}"] = ((s * 0.04, 0.0, 1.41), (s * 0.225, 0.0, 1.39), "Chest", False, False)
        r[f"UpperArm_{side}"] = ((s * 0.225, 0.0, 1.39), (s * 0.328, 0.012, 1.082), f"Clavicle_{side}", True, True)
        r[f"Forearm_{side}"] = ((s * 0.328, 0.012, 1.082), (s * 0.382, -0.030, 0.840), f"UpperArm_{side}", True, True)
        r[f"Hand_{side}"] = ((s * 0.382, -0.030, 0.840), (s * 0.398, -0.042, 0.735), f"Forearm_{side}", True, True)
        r[f"Socket_Hand_{side}"] = ((s * 0.392, -0.040, 0.795), (s * 0.392, -0.220, 0.795), f"Hand_{side}", False, False)
    for side, s in mirror_sides():
        r[f"Thigh_{side}"] = ((s * 0.130, 0.0, 0.89), (s * 0.158, -0.010, 0.52), "Pelvis", False, True)
        r[f"Shin_{side}"] = ((s * 0.158, -0.010, 0.52), (s * 0.172, 0.006, 0.12), f"Thigh_{side}", True, True)
        r[f"Foot_{side}"] = ((s * 0.172, 0.006, 0.12), (s * 0.172, -0.155, 0.03), f"Shin_{side}", True, False)
    return r


# Order matters for edit-bone parenting.
_BONE_ORDER = [
    "Root", "Pelvis", "Spine", "Chest", "Neck", "Head", "Socket_Head", "Socket_Back",
    "Cape_01", "Cape_02", "Cape_03",
    "Clavicle_L", "UpperArm_L", "Forearm_L", "Hand_L", "Socket_Hand_L",
    "Clavicle_R", "UpperArm_R", "Forearm_R", "Hand_R", "Socket_Hand_R",
    "Thigh_L", "Shin_L", "Foot_L", "Thigh_R", "Shin_R", "Foot_R",
]


def create_armature(rig_name, rig):
    arm_data = bpy.data.armatures.new(rig_name)
    arm_obj = bpy.data.objects.new("Armature", arm_data)
    link_object(arm_obj)
    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode='EDIT')
    eb = arm_data.edit_bones
    order = _BONE_ORDER + [n for n in rig if n not in _BONE_ORDER]
    for name in order:
        head, tail, parent, connect, align = rig[name]
        b = eb.new(name)
        b.head = Vector(head)
        b.tail = Vector(tail)
        if parent is not None:
            b.parent = eb[parent]
            b.use_connect = connect
        if align:
            b.align_roll(Vector((0.0, -1.0, 0.0)))
    bpy.ops.object.mode_set(mode='OBJECT')
    return arm_obj


# ---------------------------------------------------------------------------
# Skinning by role
# ---------------------------------------------------------------------------

DEFAULT_SKIN = {
    # torso: Pelvis->Spine blend over [a, b], Spine->Chest over [c, d], Chest->Neck over [e, e+f]
    "torso": (0.94, 1.04, 1.12, 1.24, 1.47, 0.07),
    # cape bands (z): chest anchor above c0, then 3-bone chain
    "cape": (1.35, 1.00, 0.60),
}

_RIGID_ROLES = {
    "head": "Head", "neck": "Neck", "chest": "Chest", "spine": "Spine", "pelvis": "Pelvis",
    "upperarm": "UpperArm", "forearm": "Forearm", "hand": "Hand",
    "thigh": "Thigh", "shin": "Shin", "foot": "Foot",
}


def _parent_with_armature(obj, arm_obj):
    obj.parent = arm_obj
    mod = obj.modifiers.new(name="Armature", type='ARMATURE')
    mod.object = arm_obj


def assign_single_bone(obj, arm_obj, bone_name):
    _parent_with_armature(obj, arm_obj)
    vg = obj.vertex_groups.new(name=bone_name)
    vg.add([v.index for v in obj.data.vertices], 1.0, 'REPLACE')


def _skin_torso(obj, arm_obj, t):
    a, b, c, d, e, f = t
    _parent_with_armature(obj, arm_obj)
    vg_p, vg_s = obj.vertex_groups.new(name="Pelvis"), obj.vertex_groups.new(name="Spine")
    vg_c, vg_n = obj.vertex_groups.new(name="Chest"), obj.vertex_groups.new(name="Neck")
    for v in obj.data.vertices:
        z = v.co.z
        if z < b:
            w = max(0.0, min(1.0, (z - a) / (b - a)))
            vg_p.add([v.index], 1.0 - w, 'REPLACE')
            if w > 0:
                vg_s.add([v.index], w, 'REPLACE')
        elif z < d:
            w = max(0.0, min(1.0, (z - c) / (d - c)))
            vg_s.add([v.index], 1.0 - w, 'REPLACE')
            if w > 0:
                vg_c.add([v.index], w, 'REPLACE')
        elif z < e:
            vg_c.add([v.index], 1.0, 'REPLACE')
        else:
            w = max(0.0, min(1.0, (z - e) / f))
            vg_c.add([v.index], 1.0 - w, 'REPLACE')
            vg_n.add([v.index], w, 'REPLACE')


def _skin_cape(obj, arm_obj, t):
    z0, z1, z2 = t
    _parent_with_armature(obj, arm_obj)
    vg_ch = obj.vertex_groups.new(name="Chest")
    vg_1, vg_2, vg_3 = (obj.vertex_groups.new(name=n) for n in ("Cape_01", "Cape_02", "Cape_03"))
    for v in obj.data.vertices:
        z = v.co.z
        if z >= z0:
            vg_ch.add([v.index], 0.72, 'REPLACE')
            vg_1.add([v.index], 0.28, 'REPLACE')
        elif z >= z1:
            k = (z0 - z) / (z0 - z1)
            vg_1.add([v.index], 1.0 - k * 0.45, 'REPLACE')
            vg_2.add([v.index], k * 0.45, 'REPLACE')
        elif z >= z2:
            k = (z1 - z) / (z1 - z2)
            vg_1.add([v.index], (1.0 - k) * 0.25, 'REPLACE')
            vg_2.add([v.index], 0.75 - k * 0.35, 'REPLACE')
            vg_3.add([v.index], k * 0.60, 'REPLACE')
        else:
            vg_2.add([v.index], 0.15, 'REPLACE')
            vg_3.add([v.index], 0.85, 'REPLACE')


def bind_parts(arm_obj, parts, skin=None):
    """parts: {key: (obj, role)}. role: torso | cape | head | pelvis | upperarm_l | ... | bone:<BoneName>."""
    skin = {**DEFAULT_SKIN, **(skin or {})}
    for key, (obj, role) in parts.items():
        if role == "torso":
            _skin_torso(obj, arm_obj, skin["torso"])
        elif role == "cape":
            _skin_cape(obj, arm_obj, skin["cape"])
        elif role.startswith("bone:"):
            assign_single_bone(obj, arm_obj, role[5:])
        else:
            base, _, side = role.partition("_")
            if base not in _RIGID_ROLES:
                raise ValueError(f"Unknown role '{role}' for part '{key}'")
            bone = _RIGID_ROLES[base] + (f"_{side.upper()}" if side else "")
            assign_single_bone(obj, arm_obj, bone)


class Prop:
    """Equipment mesh attached rigidly to a socket bone (weapons, shields, quivers).
    Hand-held weapons: model the blade along -Y with the grip at the origin and attach at the
    socket head with rotation ~(0, 0, 0): the blade then leaves the fist forward (along the socket)
    instead of running up through the forearm, and the default attacks aim it at the target."""

    def __init__(self, obj, socket, location, rotation_deg=(0.0, 0.0, 0.0)):
        self.obj, self.socket, self.location, self.rotation_deg = obj, socket, location, rotation_deg


def attach_props(arm_obj, props):
    for p in props:
        p.obj.location = Vector(p.location)
        p.obj.rotation_euler = Euler([math.radians(a) for a in p.rotation_deg], 'XYZ')
        bpy.context.view_layer.update()
        assign_single_bone(p.obj, arm_obj, p.socket)


# ---------------------------------------------------------------------------
# Animation helpers
# With align_roll((0,-1,0)) every bone's local Z faces the front, so on EVERY bone
# +X rotates its tail toward the front (measured on the posed rig, 2026-12-16):
#   Spine/Chest/Head: +X leans forward      UpperArm/Thigh: +X swings forward, -X back
#   Forearm: +X bends the elbow (-X hyperextends)   Shin: -X folds the knee (+X hyperextends)
#   Cape_*: -X flares away behind the body, +X pushes into the legs
#   UpperArm Z: R -Z / L +Z raise the arm sideways (away from the body); +Y twists at rest, but once
#   the arm is raised forward (X ~ 90) Y swings it horizontally (L: -Y outward, +Y across the chest)
# Bone-local LOCATION on Pelvis (and other upward bones) is (x, up, forward):
#   set_loc("Pelvis", 0, -0.2, 0) crouches 20 cm, (0, 0, 0.1) steps 10 cm forward.
# ---------------------------------------------------------------------------

ANIM_BONES = [
    "Pelvis", "Spine", "Chest", "Head",
    "UpperArm_L", "Forearm_L", "Hand_L",
    "UpperArm_R", "Forearm_R", "Hand_R",
    "Thigh_L", "Shin_L", "Foot_L",
    "Thigh_R", "Shin_R", "Foot_R",
    "Cape_01", "Cape_02", "Cape_03",
]


class Poser:
    """Passed to character.animate(P). Build poses with set_rot/set_loc, then key_all(frame)."""

    def __init__(self, arm_obj, scale=1.0):
        self.arm = arm_obj
        self.anim_bones = list(ANIM_BONES)
        self.scale = scale  # character SCALE: bone locations (Pelvis drops/steps) are authored at 1.0

    def clear_pose(self):
        for pb in self.arm.pose.bones:
            pb.location = (0.0, 0.0, 0.0)
            pb.rotation_euler = (0.0, 0.0, 0.0)

    def set_rot(self, name, rx=0.0, ry=0.0, rz=0.0):
        self.arm.pose.bones[name].rotation_euler = (math.radians(rx), math.radians(ry), math.radians(rz))

    def set_loc(self, name, x=0.0, y=0.0, z=0.0):
        k = self.scale
        self.arm.pose.bones[name].location = (x * k, y * k, z * k)

    def pose(self, rots=None, locs=None):
        """Clear, then apply {bone: (rx, ry, rz)} and {bone: (x, y, z)} in one call."""
        self.clear_pose()
        for n, r in (rots or {}).items():
            self.set_rot(n, *r)
        for n, l in (locs or {}).items():
            self.set_loc(n, *l)

    def key_all(self, frame, bone_names=None):
        # NOTE: never call scene.frame_set() here. It re-evaluates the action being built and
        # overwrites the pose with already-keyed values, so every key ends up identical
        # (that bug shipped static animations in the original build_<name>.py scripts).
        for name in (bone_names or self.anim_bones):
            pb = self.arm.pose.bones[name]
            pb.keyframe_insert(data_path="rotation_euler", frame=frame)
            pb.keyframe_insert(data_path="location", frame=frame)

    def push_action(self, name, start_f, end_f, key_fn):
        self.clear_pose()
        act = bpy.data.actions.new(name=name)
        self.arm.animation_data.action = act
        key_fn()
        track = self.arm.animation_data.nla_tracks.new()
        track.name = name
        strip = track.strips.new(name, start_f, act)
        strip.action_frame_start = start_f
        strip.action_frame_end = end_f
        self.arm.animation_data.action = None
        return act

    def keyframes(self, name, keys):
        """Declarative action: keys = [(frame, {bone: rot}, {bone: loc}), ...]."""
        def fn():
            for k in keys:
                frame, rots = k[0], k[1]
                locs = k[2] if len(k) > 2 else None
                self.pose(rots, locs)
                self.key_all(frame)
        return self.push_action(name, 1, keys[-1][0], fn)


def default_animations(P, style="one_hand"):
    """Generic Idle / Run / Attack_Slash / Hit / Death (+ Attack_Cast for casters) for the shared rig.
    style: one_hand | dual_wield | two_hand | caster | archer (changes arm guard poses).
    Every bone: +X = toward the front (see 'Animation helpers' above)."""
    guard_l = {"one_hand": (-10.0, -6.0, -10.0), "dual_wield": (20.0, 8.0, -12.0),
               "two_hand": (30.0, 20.0, -20.0), "caster": (15.0, 0.0, -20.0),
               "archer": (22.0, 0.0, -6.0)}[style]
    # Right (weapon) arm at rest. Casters hold a staff/orb out from the hip so a long
    # prop clears robes; everyone else keeps the relaxed, slightly-back pose.
    guard_r = {"caster": (4.0, 0.0, -14.0)}.get(style, (-12.0, 4.0, 12.0))

    def idle(breath):
        return ({"Spine": (4 + 2 * breath, 0, 0), "Chest": (3 + 2 * breath, 0, 0), "Head": (-4 - 2 * breath, 0, 0),
                 "UpperArm_L": (guard_l[0] - 3 * breath, guard_l[1], guard_l[2]), "Forearm_L": (20, 0, -8),
                 "UpperArm_R": (guard_r[0] + 3 * breath, guard_r[1], guard_r[2]), "Forearm_R": (22, 0, 8),
                 "Thigh_L": (6, 0, 5), "Shin_L": (-8, 0, 0), "Thigh_R": (-6, 0, -5), "Shin_R": (-6, 0, 0),
                 "Cape_01": (-3 - 2 * breath, 0, 0), "Cape_02": (-2 - 3 * breath, 0, 0), "Cape_03": (-2 - 3 * breath, 0, 0)},
                {"Pelvis": (0, -0.02 - 0.012 * breath, 0)})
    P.keyframes("Idle", [(1, *idle(0.0)), (30, *idle(1.0)), (60, *idle(0.0))])

    # Keep a forward-pointing blade level while the arm pumps (staffs stay upright).
    run_wrist = 0.0 if style == "caster" else -28.0

    def run_pose(sw):
        return ({"Spine": (14, -8 * sw, 0), "Chest": (8, -10 * sw, 0), "Head": (-16, 8 * sw, 0),
                 "Thigh_L": (38 * sw, 0, 0), "Shin_L": (-22 - 34 * max(0.0, -sw), 0, 0),
                 "Thigh_R": (-38 * sw, 0, 0), "Shin_R": (-22 - 34 * max(0.0, sw), 0, 0),
                 "UpperArm_L": (-30 * sw, 0, -10), "Forearm_L": (35, 0, -8),
                 "UpperArm_R": (30 * sw, 0, 10), "Forearm_R": (35, 0, 8), "Hand_R": (run_wrist, 0, 0),
                 "Cape_01": (-12 - 4 * abs(sw), 0, 0), "Cape_02": (-8 + 4 * sw, 0, 0), "Cape_03": (-6 - 5 * sw, 0, 0)},
                {"Pelvis": (0, -0.06 + abs(sw) * 0.04, 0)})
    P.keyframes("Run", [(f, *run_pose(sw)) for f, sw in ((1, 1.0), (7, 0.0), (13, -1.0), (19, 0.0), (25, 1.0))])

    # Melee auto-attack: overhead chop that lands EARLY (frame 8 of 24) because the client starts the
    # clip when the server's damage event arrives. Grip convention (see Prop): a weapon attached with
    # rotation (0, 0, 0) points along the hand socket (forward, -Y), so its blade angle from straight
    # down is UpperArm X + Forearm X + Hand X + 90: windup ~305 (behind the head), impact ~125 (out
    # in front, at head height), follow-through ~105. The weapon never crosses the body.
    rest = idle(0.0)

    def chop(lean, twist, arm, fore, hand, step):
        return ({"Spine": (8 + lean, twist, 0), "Chest": (4 + 0.6 * lean, 0.8 * twist, 0), "Head": (-6 - 0.8 * lean, -1.4 * twist, 0),
                 "UpperArm_R": arm, "Forearm_R": (fore, 0, 8), "Hand_R": (hand, 0, 0),
                 "UpperArm_L": guard_l, "Forearm_L": (40, 0, -12),
                 "Thigh_L": (12 + 16 * step, 0, 5), "Shin_L": (-18 - 8 * step, 0, 0),
                 "Thigh_R": (-10 - 10 * step, 0, -5), "Shin_R": (-14, 0, 0),
                 "Cape_01": (-3 - 6 * step, 0, 0), "Cape_02": (-2 - 4 * step, 0, 0), "Cape_03": (-2 - 2 * step, 0, 0)},
                {"Pelvis": (0, -0.03 - 0.03 * step, 0.08 * step)})
    P.keyframes("Attack_Slash", [
        (1, *rest),
        (5, *chop(-6, -12, (160, 0, -16), 55, 0, 0.2)),
        (8, *chop(16, 10, (90, 0, 2), 6, -50, 1.0)),
        (12, *chop(18, 14, (56, 0, 8), 12, -46, 1.0)),
        (24, *rest),
    ])

    # Ranged auto-attack (casters): gather at the chest, then thrust the open off hand at the target
    # and raise the staff in front of the chest; the client adds the bolt. Twisting right brings the
    # left shoulder forward. A staff (modelled along +Z) tilts with UpperArm + Forearm + Hand X:
    # the wrist cancels the arm so the head stays upright and leans slightly toward the target.
    def cast(lean, twist, arm_l, fore_l, arm_r, fore_r, staff_tilt):
        return ({"Spine": (6 + lean, twist, 0), "Chest": (3 + 0.6 * lean, 0.8 * twist, 0), "Head": (-4 - 0.8 * lean, -1.6 * twist, 0),
                 "UpperArm_L": arm_l, "Forearm_L": (fore_l, 0, -6), "Hand_L": (-15, 0, 0),
                 "UpperArm_R": arm_r, "Forearm_R": (fore_r, 0, 8), "Hand_R": (staff_tilt - arm_r[0] - fore_r, 0, 0),
                 "Thigh_L": (14, 0, 5), "Shin_L": (-16, 0, 0), "Thigh_R": (-12, 0, -5), "Shin_R": (-12, 0, 0),
                 "Cape_01": (-3 - 0.3 * lean, 0, 0), "Cape_02": (-2, 0, 0), "Cape_03": (-2, 0, 0)},
                {"Pelvis": (0, -0.03, 0.02 * lean / 10.0)})
    if style == "caster":
        P.keyframes("Attack_Cast", [
            (1, *rest),
            (4, *cast(-6, 8, (25, 0, 10), 100, (15, 0, -12), 40, 12)),
            (8, *cast(12, -16, (100, 0, -4), 0, (45, 0, -10), 55, -12)),
            (14, *cast(10, -14, (94, 0, -4), 6, (42, 0, -10), 52, -10)),
            (26, *rest),
        ])

    if style == "archer":
        P.keyframes("Attack_Cast", archer_shot_keys(rest))

    P.keyframes("Hit", [
        (1, {}, {}),
        (5, {"Spine": (-12, 6, 0), "Chest": (-10, 4, 0), "Head": (-14, -8, 0), "UpperArm_L": (20, 0, -20),
             "UpperArm_R": (20, 0, 20), "Cape_01": (6, 0, 0)}, {"Pelvis": (0, -0.02, -0.05)}),
        (14, {}, {}),
    ])
    P.keyframes("Death", [
        (1, {}, {}),
        (10, {"Spine": (-18, 0, 0), "Chest": (-14, 0, 0), "Head": (-20, 0, 0), "Thigh_L": (20, 0, 0), "Shin_L": (-40, 0, 0),
              "Thigh_R": (20, 0, 0), "Shin_R": (-40, 0, 0), "UpperArm_L": (30, 0, -30), "UpperArm_R": (30, 0, 30)},
         {"Pelvis": (0, -0.25, -0.10)}),
        (24, {"Spine": (-30, 0, 0), "Chest": (-20, 0, 0), "Head": (-25, 20, 0), "Thigh_L": (40, 0, 10), "Shin_L": (-60, 0, 0),
              "Thigh_R": (30, 0, -10), "Shin_R": (-50, 0, 0), "UpperArm_L": (60, 0, -50), "UpperArm_R": (60, 0, 50),
              "Cape_01": (-30, 0, 0)},
         {"Pelvis": (0, -0.70, -0.30)}),
    ])


def archer_draw_pose(draw=1.0, release=0.0, lean=0.0):
    """Bow shot pose for a bow held in the LEFT hand (see `archer` style): the torso turns the left
    shoulder toward the target, the bow arm points straight at it and the right hand pulls the string
    back to the jaw (`draw` 0..1). `release` 0..1 lets the string hand fly open after the shot.
    Solved on the default rig (2026-12-17): once an upper arm is raised forward, its Y rotation
    swings it horizontally (Z only rolls it), so the bow arm uses Y to come back on target."""
    d, r = draw, release
    return ({"Spine": (4 + lean, -22 * d, 0), "Chest": (2 + 0.6 * lean, -16 * d, 0), "Head": (-4 - 0.6 * lean, 34 * d, 0),
             "UpperArm_L": (22 + 64 * d, -25 * d, -6 * (1 - d)), "Forearm_L": (20 * (1 - d), 0, -8 * (1 - d)),
             "Hand_L": (0, 0, 0),
             "UpperArm_R": (-12 + 102 * d - 12 * r, 4 + 26 * d, 12 - 82 * d), "Forearm_R": (22 + 108 * d - 55 * r, 0, 8 * (1 - d)),
             "Hand_R": (-20 * d, 0, 0),
             "Thigh_L": (14 * d, 0, 5 + 6 * d), "Shin_L": (-10 * d, 0, 0), "Thigh_R": (-12 * d, 0, -5 - 4 * d),
             "Shin_R": (-8 * d, 0, 0),
             "Cape_01": (-3, 0, 0), "Cape_02": (-2, 0, 0), "Cape_03": (-2, 0, 0)},
            {"Pelvis": (0, -0.03 * d, 0)})


def archer_shot_keys(rest):
    """Ranged auto-attack for bow users. The string is loosed at frame 6, because the client starts
    the clip when the server's damage event arrives and fires the bolt right away."""
    return [
        (1, *rest),
        (4, *archer_draw_pose(1.0)),
        (6, *archer_draw_pose(1.0, release=0.4)),
        (9, *archer_draw_pose(0.95, release=1.0)),
        (16, *archer_draw_pose(0.8, release=1.0)),
        (26, *rest),
    ]


def run_animations(arm_obj, animate_fn, scale=1.0):
    bpy.context.scene.render.fps = 30
    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode='POSE')
    for pb in arm_obj.pose.bones:
        pb.rotation_mode = 'XYZ'
    if arm_obj.animation_data is None:
        arm_obj.animation_data_create()
    P = Poser(arm_obj, scale)
    animate_fn(P)
    P.clear_pose()
    bpy.ops.object.mode_set(mode='OBJECT')


# ---------------------------------------------------------------------------
# Studio + renders + export
# ---------------------------------------------------------------------------

DEFAULT_STUDIO = {
    "resolution": 768,
    "world_color": (0.022, 0.027, 0.038),
    "world_strength": 0.55,
    "plinth_color": (0.085, 0.092, 0.110),
    "lights": [
        ("KeyLight", (-2.4, -3.2, 3.8), (52, 0, -36), 440.0, (0.94, 0.96, 1.0), 2.2),
        ("FillLight", (3.0, -2.0, 2.2), (65, 0, 52), 130.0, (0.50, 0.68, 1.0), 3.0),
        ("EmberRim", (2.6, 1.4, 2.2), (96, 0, 118), 220.0, (1.0, 0.36, 0.12), 1.4),
        ("SteelRim", (-2.5, 2.0, 2.6), (112, 0, -134), 210.0, (0.72, 0.84, 1.0), 1.6),
    ],
    # (tag, cam_loc, target, lens_mm or None, fov_deg or None)
    "views": [
        ("front", (0.0, -4.1, 1.15), (0.0, 0.0, 1.02), 54.0, None),
        ("hero_34", (-2.3, -3.0, 1.38), (0.0, 0.0, 1.02), 52.0, None),
        ("back", (0.5, 4.0, 1.22), (0.0, 0.0, 1.02), 54.0, None),
        ("iso_52", (0.0, -4.2, 5.40), (0.0, 0.0, 0.92), None, 44.0),  # in-game 52 deg camera
    ],
    "pose_action": "Idle",
    "pose_frame": 1,
}


def setup_studio_and_render(arm_obj, studio, renders_dir, prefix, quick=False):
    scene = bpy.context.scene
    scene.render.engine = 'BLENDER_EEVEE'
    res = 512 if quick else studio["resolution"]
    scene.render.resolution_x = res
    scene.render.resolution_y = res
    scene.render.film_transparent = False
    scene.view_settings.view_transform = 'AgX'
    scene.view_settings.look = 'AgX - High Contrast'

    world = bpy.data.worlds.new("StudioWorld")
    scene.world = world
    bg = world.node_tree.nodes.get("Background")
    bg.inputs["Color"].default_value = (*studio["world_color"], 1.0)
    bg.inputs["Strength"].default_value = studio["world_strength"]

    studio_col = bpy.data.collections.new("StudioPreviewOnly")
    scene.collection.children.link(studio_col)

    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=28, radius1=0.95, radius2=0.88, depth=0.08,
                          matrix=Matrix.Translation((0.0, 0.0, -0.04)))
    plinth = build_mesh_obj("Studio_Plinth", bm,
                            [make_material("Mat_StonePlinth", studio["plinth_color"], metallic=0.06, roughness=0.84)],
                            smooth_angle=35.0)
    scene.collection.objects.unlink(plinth)
    studio_col.objects.link(plinth)

    for (name, loc, rot_deg, energy, color, size) in studio["lights"]:
        ld = bpy.data.lights.new(name=name, type='AREA')
        ld.energy = energy
        ld.color = color
        ld.size = size
        lo = bpy.data.objects.new(name=name, object_data=ld)
        lo.location = Vector(loc)
        lo.rotation_euler = Euler([math.radians(a) for a in rot_deg], 'XYZ')
        studio_col.objects.link(lo)

    cam_data = bpy.data.cameras.new("PreviewCam")
    cam_obj = bpy.data.objects.new("PreviewCam", cam_data)
    studio_col.objects.link(cam_obj)
    scene.camera = cam_obj

    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode='POSE')
    act = bpy.data.actions.get(studio["pose_action"])
    if act:
        arm_obj.animation_data.action = act
        scene.frame_set(studio["pose_frame"])
    bpy.ops.object.mode_set(mode='OBJECT')

    views = studio["views"][:1] if quick else studio["views"]
    paths = []
    for tag, loc, tgt, lens, fov in views:
        cam_obj.location = Vector(loc)
        cam_obj.rotation_euler = (Vector(tgt) - cam_obj.location).to_track_quat('-Z', 'Y').to_euler()
        if fov is not None:
            cam_data.lens_unit = 'FOV'
            cam_data.angle = math.radians(fov)
        else:
            cam_data.lens_unit = 'MILLIMETERS'
            cam_data.lens = lens
        out_path = os.path.join(renders_dir, f"{prefix}_{tag}.png")
        scene.render.filepath = out_path
        bpy.ops.render.render(write_still=True)
        paths.append(out_path)

    arm_obj.animation_data.action = None
    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.mode_set(mode='POSE')
    for pb in arm_obj.pose.bones:
        pb.location = (0.0, 0.0, 0.0)
        pb.rotation_euler = (0.0, 0.0, 0.0)
    bpy.ops.object.mode_set(mode='OBJECT')
    return studio_col, paths


def stitch_composite(paths, out_path):
    """2x2 sheet: [front | hero] over [back | iso]."""
    import numpy as np
    imgs = [bpy.data.images.load(p) for p in paths]
    w, h = imgs[0].size
    comp = bpy.data.images.new("CompositePreview", width=w * 2, height=h * 2, alpha=False)
    arr = np.zeros((h * 2, w * 2, 4), dtype=np.float32)

    def to_np(im):
        a = np.empty(w * h * 4, dtype=np.float32)
        im.pixels.foreach_get(a)
        return a.reshape((h, w, 4))

    slots = [(slice(h, 2 * h), slice(0, w)), (slice(h, 2 * h), slice(w, 2 * w)),
             (slice(0, h), slice(0, w)), (slice(0, h), slice(w, 2 * w))]
    for im, (ys, xs) in zip(imgs, slots):
        arr[ys, xs, :] = to_np(im)
    arr[h - 2:h + 2, :, :3] = 0.22
    arr[:, w - 2:w + 2, :3] = 0.22
    arr[:, :, 3] = 1.0
    comp.pixels.foreach_set(arr.ravel())
    comp.filepath_raw = out_path
    comp.file_format = 'PNG'
    comp.save()


def _flatten_gradients_for_gltf():
    """glTF can't carry the procedural Mix gradient (the exporter writes NO base color, so
    Godot imports the cloth white). Temporarily replace it with a solid color weighted
    toward the top color; returns restore() so the saved .blend keeps the gradient."""
    relinks = []
    for mat in bpy.data.materials:
        nt = mat.node_tree
        bsdf = nt.nodes.get("Principled BSDF") if nt else None
        if not bsdf or not bsdf.inputs["Base Color"].is_linked:
            continue
        link = bsdf.inputs["Base Color"].links[0]
        mix = link.from_node
        if mix.bl_idname != "ShaderNodeMix":
            continue
        a, b = mix.inputs["A"].default_value, mix.inputs["B"].default_value
        bsdf.inputs["Base Color"].default_value = tuple(0.4 * a[i] + 0.6 * b[i] for i in range(4))
        relinks.append((nt, link.from_socket, bsdf.inputs["Base Color"]))
        nt.links.remove(link)

    def restore():
        for nt, out_sock, in_sock in relinks:
            nt.links.new(out_sock, in_sock)
    return restore


def export_glb(studio_col, glb_out):
    restore_gradients = _flatten_gradients_for_gltf()
    bpy.ops.object.select_all(action='DESELECT')
    studio_objs = set(studio_col.objects)
    for obj in bpy.context.scene.objects:
        if obj not in studio_objs:
            obj.select_set(True)
    bpy.ops.export_scene.gltf(
        filepath=glb_out, export_format='GLB', use_selection=True, export_yup=True, export_apply=False,
        export_materials='EXPORT', export_animations=True, export_animation_mode='NLA_TRACKS',
        export_def_bones=False,
    )
    restore_gradients()


def count_tris():
    total = 0
    for obj in bpy.context.scene.objects:
        if obj.type == 'MESH':
            obj.data.calc_loop_triangles()
            total += len(obj.data.loop_triangles)
    return total


# ---------------------------------------------------------------------------
# Orchestrator
# ---------------------------------------------------------------------------

def build_character(spec, char_dir, quick=False, out_dir=None):
    """spec = the character.py module. See assets/characters/README.md for its contract."""
    import time
    t0 = time.time()
    name = spec.NAME
    tag = getattr(spec, "LOG_TAG", name)
    prefix = getattr(spec, "RENDER_PREFIX", name)
    base = out_dir or char_dir
    renders_dir = os.path.join(base, "renders")
    glb_out = os.path.join(out_dir, f"rig_{name}.glb") if out_dir else os.path.join(GODOT_CHAR_DIR, f"rig_{name}.glb")
    blend_out = os.path.join(base, f"{name}.blend")
    preview_out = os.path.join(base, f"{name}_3d_preview.png")
    os.makedirs(renders_dir, exist_ok=True)
    os.makedirs(os.path.dirname(glb_out), exist_ok=True)

    clear_scene()
    kit = sys.modules[__name__]
    mats = spec.materials(kit)
    built = spec.build(kit, mats)
    parts, props = built["parts"], built.get("props", [])

    rig = default_rig()
    rig.update(getattr(spec, "RIG", {}))
    skin = {**DEFAULT_SKIN, **getattr(spec, "SKIN", {})}
    studio = {**DEFAULT_STUDIO, **getattr(spec, "STUDIO", {})}
    # SCALE (optional): uniform size multiplier baked into meshes, rig, skin bands, props,
    # animation offsets and cameras. Variants (elites, bosses) reuse a design at another size.
    scale = getattr(spec, "SCALE", 1.0)
    if scale != 1.0:
        sm = Matrix.Scale(scale, 4)
        for obj, _role in parts.values():
            obj.data.transform(sm)
        for p in props:
            p.obj.data.transform(sm)
            p.location = tuple(c * scale for c in p.location)
        rig = {n: (tuple(c * scale for c in h), tuple(c * scale for c in t), par, con, al)
               for n, (h, t, par, con, al) in rig.items()}
        skin = {k: tuple(v * scale for v in vals) for k, vals in skin.items()}
        studio["views"] = [(tag_, tuple(c * scale for c in loc), tuple(c * scale for c in tgt), lens, fov)
                           for tag_, loc, tgt, lens, fov in studio["views"]]
    arm_obj = create_armature(getattr(spec, "RIG_NAME", f"Rig_{name}"), rig)
    bind_parts(arm_obj, parts, skin)
    attach_props(arm_obj, props)

    animate = getattr(spec, "animate", None) or (lambda P: default_animations(P, getattr(spec, "ANIM_STYLE", "one_hand")))
    run_animations(arm_obj, animate, scale)
    print(f"[{tag}] Total character + gear triangles: {count_tris()}")

    studio_col, paths = setup_studio_and_render(arm_obj, studio, renders_dir, prefix, quick=quick)
    if quick:
        print(f"[{tag}] QUICK preview: {paths[0]}  ({time.time() - t0:.1f}s)")
        return
    stitch_composite(paths, preview_out)
    export_glb(studio_col, glb_out)
    bpy.ops.wm.save_as_mainfile(filepath=blend_out)
    print(f"[{tag}] Saved .blend: {blend_out}")
    print(f"[{tag}] Exported .glb: {glb_out}")
    print(f"[{tag}] Rendered preview: {preview_out}  ({time.time() - t0:.1f}s)")
