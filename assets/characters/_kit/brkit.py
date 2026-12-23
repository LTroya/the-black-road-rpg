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

import csv
import importlib.util
import math
import os
import random
import sys
from collections import namedtuple
from functools import partial
from itertools import pairwise

import bmesh
import bpy
from mathutils import Euler, Matrix, Vector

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


def palette_material(name, **surface):
    """Read linear base colors from glTF COLOR_0, sharing a material across painted details."""
    mat = make_material(name, (1.0, 1.0, 1.0), **surface)
    nt = mat.node_tree
    tint = nt.nodes.new('ShaderNodeVertexColor')
    tint.layer_name = 'Tint'
    nt.links.new(tint.outputs['Color'], nt.nodes['Principled BSDF'].inputs['Base Color'])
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


def banded_loft(bm, rings, bands):
    """Closed loft with a palette index per strip. End caps match the adjacent strip."""
    n = len(rings[0])
    if len(bands) != len(rings) - 1 or not bands or any(len(r) != n for r in rings):
        raise ValueError("Expected equal-sized rings and one band between each pair")
    faces = add_loft(bm, rings)
    for i, face in enumerate(faces[:-2]):
        face.material_index = bands[i // n]
    faces[-2].material_index = bands[0]
    faces[-1].material_index = bands[-1]
    return faces


def painted_loft(bm, rows, mat_idx=0):
    """Sweep rings of (position, linear RGB) pairs. Keep paint continuous around each ring."""
    tint = bm.loops.layers.float_color.get("Tint") or bm.loops.layers.float_color.new("Tint")
    uv = bm.loops.layers.uv.verify()
    faces = add_loft(bm, [[co for co, _ in row] for row in rows], mat_idx=mat_idx)
    n = len(rows[0])
    # Unroll along the fibre. Keep the two end caps separate from the seam.
    widths = [sum((co - row[i-1][0]).length for i, (co, _) in enumerate(row)) for row in rows]
    du = max(widths) / n
    heights = [0.]
    for a, b in pairwise(rows):
        heights.append(heights[-1] + sum((p-q).length for (p,_), (q,_) in zip(a, b))/n)
    for index, face in enumerate(faces[:-2]):
        j, i = divmod(index, n)
        for loop, (r, c) in zip(face.loops, ((j, i), (j, i+1), (j+1, i+1), (j+1, i))):
            loop[tint] = (*rows[r][c % n][1], 1.)
            loop[uv].uv = (c*du, heights[r])
    for cap, row, width in zip(faces[-2:], (reversed(rows[0]), rows[-1]), (widths[0], widths[-1])):
        for i, (loop, (_, color)) in enumerate(zip(cap.loops, row)):
            loop[tint] = (*color, 1.)
            a = math.tau*i/n
            loop[uv].uv = (math.cos(a)*width/math.tau, -width + math.sin(a)*width/math.tau)
    return faces


def shade_paint(parts, radius):
    """Bake short-range occlusion into bind-space Tint. Keep luminous parts bright in creases."""
    from mathutils.bvhtree import BVHTree

    meshes = [obj.data for obj, _role in parts.values()]
    points, polygons = [], []
    for mesh in meshes:
        offset = len(points)
        points.extend(v.co for v in mesh.vertices)
        polygons.extend([offset + i for i in face.vertices] for face in mesh.polygons)
    tree = BVHTree.FromPolygons(points, polygons)
    # Stratified cosine-weighted hemisphere. The same sample pattern keeps builds repeatable.
    rays = []
    for i in range(16):
        r = math.sqrt((i+.5) / 16)
        rays.append((r*math.cos(i*2.4), r*math.sin(i*2.4), math.sqrt(1-r*r)))
    for mesh in meshes:
        colors = mesh.color_attributes["Tint"]
        mesh.color_attributes.active_color = colors
        lights = {i for i, mat in enumerate(mesh.materials)
                  if mat.node_tree.nodes["Principled BSDF"].inputs["Emission Strength"].default_value > 0}
        wash = []
        for v in mesh.vertices:
            n = v.normal
            u = n.orthogonal().normalized()
            w = n.cross(u)
            origin = v.co + n * (radius * .016)
            shade = 0
            for x, y, z in rays:
                distance = tree.ray_cast(origin, u*x + w*y + n*z, radius)[3]
                if distance is not None:
                    shade += 1. - distance/radius
            wash.append(1. - .84*shade/len(rays))
        for face in mesh.polygons:
            if face.material_index in lights:
                continue
            light = 1.04 + .18 * face.normal.z
            for i in face.loop_indices:
                k = light * wash[mesh.loops[i].vertex_index]
                r, g, b, _ = colors.data[i].color
                colors.data[i].color = (min(1, r*k**1.13), min(1, g*k), min(1, b*k**.76), 1)


def pack_paint(parts, size, *, bake):
    """Pack painted lofts together. Bake their pigment into one portable albedo map for Godot."""
    objects = [obj for obj, _role in parts.values()]
    bpy.ops.object.select_all(action='DESELECT')
    for obj in objects:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = objects[0]
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.uv.select_all(action='SELECT')
    bpy.ops.uv.pack_islands(rotate=False, margin_method='FRACTION', margin=3/size, shape_method='AABB')
    bpy.ops.object.mode_set(mode='OBJECT')
    if not bake:
        return

    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.samples = 1
    atlas = bpy.data.images.new("PaintedAlbedo", width=size, height=size, alpha=False)
    trees = []
    for mat in dict.fromkeys(m for obj in objects for m in obj.data.materials):
        nt = mat.node_tree
        shader = nt.nodes["Principled BSDF"]
        pigment = shader.inputs["Base Color"].links[0].from_socket
        output = nt.nodes["Material Output"].inputs["Surface"]
        emission = nt.nodes.new("ShaderNodeEmission")
        nt.links.new(pigment, emission.inputs["Color"])
        nt.links.new(emission.outputs[0], output)
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = atlas
        tex.location = (-340, 300)
        nt.nodes.active = tex
        trees.append((nt, shader, tex, output, emission))
    # Bake albedo alone, never the studio lighting or the glow strength.
    bpy.ops.object.bake(type='EMIT', use_clear=True, margin=3, margin_type='EXTEND')
    atlas.pack()
    for nt, shader, tex, output, emission in trees:
        nt.nodes.remove(emission)
        nt.links.new(shader.outputs[0], output)
        nt.links.new(tex.outputs["Color"], shader.inputs["Base Color"])


def raised_plate(bm, outline, offset, face, rim, inset=0.12, peak=None):
    """Extrude a convex outline toward offset, bevel its rim and optionally crown it at peak."""
    outline = [Vector(p) for p in outline]
    center = sum(outline, Vector()) / len(outline)
    offset = Vector(offset)
    top = [p.lerp(center, inset) + offset for p in outline]
    faces = add_loft(bm, [outline, top], cap_top=peak is None, mat_idx=rim)
    if peak is None:
        faces[-1].material_index = face
    else:
        tip = bm.verts.new(Vector(peak))
        for side in faces[:-1]:
            bm.faces.new((side.verts[3], side.verts[2], tip)).material_index = face


def add_rivet(bm, center, radius, normal=(0, -1, 0), colors=(0, 1), sides=8):
    """Short tapered rivet, with its head facing out of the armor."""
    origin = Vector(center)
    axis = Vector(normal).normalized()
    swivel = axis.to_track_quat("Z", "Y")
    rings = [
        [origin + swivel @ Vector(p) for p in ellipse_ring(0, 0, d * radius, r * radius, r * radius, sides)]
        for d, r in ((-0.4, 0.92), (0.0, 1.0), (0.46, 0.62))
    ]
    banded_loft(bm, rings, colors)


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


def build_palette_mesh(name, bm, palette, smooth_angle=38.0):
    """Map face indices to (material, linear RGB) pairs. A color can also be a function of position."""
    tint = bm.loops.layers.float_color.new('Tint')
    slots = {}
    for face in bm.faces:
        material, color = palette[face.material_index]
        face.material_index = slots.setdefault(material, len(slots))
        for loop in face.loops:
            rgb = color(loop.vert.co) if callable(color) else color
            loop[tint] = (*rgb, 1.0)
    obj = build_mesh_obj(name, bm, list(slots), smooth_angle)
    obj.data.color_attributes.active_color = obj.data.color_attributes['Tint']
    return obj


def mirror_sides():
    """Iterate (side_name, sign): L = +X, R = -X."""
    return (("L", 1.0), ("R", -1.0))


# ---------------------------------------------------------------------------
# Reusable part generators (parametric; pass your own numbers to restyle)
# ---------------------------------------------------------------------------

def cloth_panel(bm, rows, cols=15, thick=0.016, hem_tatters=None, fold_waves=3.5,
                fold_secondary=0.35, mat_idx=0, tatter_prev_row=0.30, x_offset=0.0, x_skew=0.0,
                hem_mat=None, border_mat=None):
    """Thick draped cloth sheet (capes, cloaks, tabards, loincloths).

    rows: [(z, base_y, half_w, fold_amp, bow_y), ...] top -> bottom.
      base_y > 0 hangs behind the body (cape), < 0 in front (tabard).
    hem_tatters: per-column Z offsets for the bottom row (len == cols) -> torn hem.
    x_skew: X drift per meter of drop (asymmetric cloaks).
    hem_mat, border_mat: optional palette indices for the last row and outer columns.
    Returns the +Y grid of points for details that follow the folds, such as embroidery.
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
            color = mat_idx
            if border_mat is not None and c in (0, cols - 2):
                color = border_mat
            if hem_mat is not None and r == n - 2:
                color = hem_mat
            bm.faces.new((back_grid[r][c], back_grid[r][c + 1], back_grid[r + 1][c + 1], back_grid[r + 1][c])).material_index = color
            bm.faces.new((front_grid[r][c + 1], front_grid[r][c], front_grid[r + 1][c], front_grid[r + 1][c + 1])).material_index = color
        bm.faces.new((front_grid[r][0], back_grid[r][0], back_grid[r + 1][0], front_grid[r + 1][0])).material_index = mat_idx
        bm.faces.new((back_grid[r][-1], front_grid[r][-1], front_grid[r + 1][-1], back_grid[r + 1][-1])).material_index = mat_idx
    for c in range(cols - 1):
        bm.faces.new((back_grid[-1][c], back_grid[-1][c + 1], front_grid[-1][c + 1], front_grid[-1][c])).material_index = mat_idx
        bm.faces.new((front_grid[0][c], front_grid[0][c + 1], back_grid[0][c + 1], back_grid[0][c])).material_index = mat_idx
    return [[v.co.copy() for v in row] for row in back_grid]


def add_embroidery(bm, rows, path, color, *, side=1, lift=0.006):
    """A draped ribbon on a cape. Points are (column from center, half-width, row)
    in grid units. Reflect a stroke across the center fold with side=-1.
    """
    center = (len(rows[0]) - 1) / 2

    def on_fold(u, row):
        col = center + u
        i, j = min(int(row), len(rows) - 2), min(int(col), len(rows[0]) - 2)

        def across(r):
            return Vector(rows[r][j]).lerp(Vector(rows[r][j + 1]), col - j)

        return across(i).lerp(across(i + 1), row - i) + Vector((0, lift, 0))

    previous = None
    for a, b in pairwise(path):
        for step in range(1 if previous else 0, 7):
            x, width, row = Vector(a).lerp(Vector(b), step / 6)
            pair = [bm.verts.new(on_fold(side * (x + d * width), row)) for d in (-1, 1)]
            if previous:
                bm.faces.new((*previous, *reversed(pair))).material_index = color
            previous = pair


def color_fade(dark, light, low, high):
    """Linear vertex-color falloff along local Z, retained when the mesh is exported."""
    def tint(co):
        t = max(0.0, min(1.0, (co.z - low) / (high - low)))
        return tuple(a + t * (b - a) for a, b in zip(dark, light))
    return tint


def hero_palette(name, cloth, metal, lights=None):
    """Two shared finishes, plus optional emissive accents keyed by face palette index."""
    woven = palette_material(name + "_Cloth", roughness=0.8, sheen=0.055)
    forged = palette_material(name + "_Metal", metallic=0.47, roughness=0.34, coat=0.09)
    palette = {i: (woven, rgb) for i, rgb in cloth.items()}
    palette.update({i: (forged, rgb) for i, rgb in metal.items()})
    for i, (color, strength) in (lights or {}).items():
        mat = palette_material(f"{name}_Glow_{i}", emission=color, emission_strength=strength)
        palette[i] = (mat, color)
    return palette


def add_profile(bm, levels, bands, sides=12, center=(0, 0)):
    """A stack of elliptical sections, each (z, radius_x, radius_y[, offset_x, offset_y])."""
    rings = []
    for z, rx, ry, *offset in levels:
        dx, dy = offset or (0.0, 0.0)
        rings.append(ellipse_ring(center[0] + dx, center[1] + dy, z, rx, ry, sides))
    if isinstance(bands, int):
        bands = [bands] * (len(levels) - 1)
    return banded_loft(bm, rings, bands)


def add_tube(bm, path, radii, colors, sides=7):
    """Sweep a tapered tube along a path, transporting the cross-section through bends."""
    points = [Vector(p) for p in path]
    if isinstance(radii, (float, int)):
        radii = [radii] * len(points)
    if isinstance(colors, int):
        colors = [colors] * (len(points) - 1)
    rings = []
    tangent = None
    for i, p in enumerate(points):
        axis = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
        if tangent is None or abs(tangent.dot(axis)) > 0.995:
            tangent = axis.orthogonal().normalized()
        tangent = (tangent - axis * tangent.dot(axis)).normalized()
        across = axis.cross(tangent)
        rings.append([p + radii[i] * (tangent * math.cos(j * math.tau / sides) +
                                      across * math.sin(j * math.tau / sides)) for j in range(sides)])
    return banded_loft(bm, rings, colors)


def sweep_sections(path, reference=(1, 0, 0)):
    """Parallel-transport frames along a bent path, for carved flutes and asymmetric sections."""
    points = list(map(Vector, path))
    u = Vector(reference)
    previous = None
    for i, p in enumerate(points):
        axis = (points[min(i + 1, len(points)-1)] - points[max(i-1, 0)]).normalized()
        if previous is not None:
            u = previous.rotation_difference(axis) @ u
        if abs(u.dot(axis)) > .995:
            u = axis.orthogonal()
        u = (u - axis * u.dot(axis)).normalized()
        yield p, u, axis.cross(u)
        previous = axis


def add_facet(bm, path, across, front, colors, depth=0.014):
    """Ridge with beveled sides. Path rows are (x, y, z, half_width) from root to tip."""
    u = Vector(across).normalized()
    n = Vector(front).normalized()
    rings = []
    for x, y, z, w in path:
        p = Vector((x, y, z))
        d = min(w * 0.7, depth)
        rings.append([p + u * (w * a) + n * (d * b) for a, b in
                      ((-1, 0), (-0.8, 0.5), (0, 1), (0.8, 0.5), (1, 0), (0, -0.45))])
    face, shade, edge = colors
    faces = add_loft(bm, rings, mat_idx=shade)
    for i, f in enumerate(faces[:-2]):
        f.material_index = (edge, face, shade, edge, shade, shade)[i % 6]


def add_jewel(bm, center, radii, color, sides=6):
    """Faceted gem with a point above and below its girdle."""
    x, y, z = center
    w, d, h = radii
    add_profile(bm, [(z - h, w * 0.06, d * 0.06), (z - h * 0.15, w, d),
                     (z + h * 0.34, w * 0.89, d * 0.89), (z + h, w * 0.08, d * 0.08)],
                color, sides, (x, y))


def add_hood(bm, outer, rim, lining, shadow, *, width=0.17, peak=0.0, fold=0.0):
    """Hollow pointed hood with an inset face well and a rolled, projecting edge."""
    # Front opening in local XZ. Deep cheeks leave the liner visible under the brow.
    outline = [(0, 1.792), (.049, 1.78), (.096, 1.744), (.111, 1.681),
               (.107, 1.587), (.092, 1.508), (0, 1.493), (-.092, 1.508),
               (-.107, 1.587), (-.111, 1.681), (-.096, 1.744), (-.049, 1.78)]
    def ring(y, sx, sz, lift, bend, skew):
        pts = []
        for x, z in outline:
            top = max(0, (z - 1.68) / .112)
            point = top ** 4
            h = 1.666 + (z - 1.666) * sz + lift + peak * point * bend
            d = y - (0.069 * top + 0.04 * point) * bend + abs(x) * .39 * skew
            pts.append((x * sx * width / .17 + fold * top * bend, d, h))
        return pts

    banded_loft(bm, [ring(-.091, .95, .93, 0, .12, .5),
                     ring(-.142, 1.0, 1, 0, .65, 1),
                     ring(-.15, 1.11, 1.11, .002, .73, 1),
                     ring(-.143, 1.21, 1.22, .006, .77, 1),
                     ring(-.08, 1.44, 1.36, .013, .81, .4),
                     ring(.036, 1.55, 1.43, .023, .73, .15),
                     ring(.128, 1.36, 1.27, .032, .4, 0),
                     ring(.179, .97, .98, .04, .16, 0),
                     ring(.201, .38, .51, .041, 0, 0)],
                [shadow, lining, rim, outer, outer, outer, outer, outer])


def add_wrap(bm, levels, bands, sides=18):
    """Layered scarf or mantle. Each ring is (height, width, depth, front drop, tilt)."""
    rings = []
    for z, w, d, drop, tilt in levels:
        rings.append([(x, y, z - drop * max(0, -y / d) ** 2 + tilt * x / w)
                      for x, y, _ in ellipse_ring(0, 0, z, w, d, sides)])
    banded_loft(bm, rings, bands)


def add_visor_eyes(bm, color, *, y=-.128, z=1.686, size=.037, rise=.011):
    """A pair of angled insets against a recessed face."""
    for _, s in mirror_sides():
        raised_plate(bm, [(s * (.052 + u * size), y + .011 * u, z + rise * u + h)
                          for u, h in [(-1, 0), (-.63, .011), (.91, .01), (.56, -.009), (-.5, -.012)]],
                     (0, -.008, 0), color, color, .08)


def add_medallion(bm, center, radius, colors, sides=8):
    """A metal mount, bevel and raised central stone facing -Y."""
    x, y, z = center
    rim, bevel, inset = colors
    rings = []
    for depth, scale in ((-.34, .83), (0, 1), (.23, .86), (.25, .64), (.53, .47), (.62, .25)):
        rings.append([(x + scale * radius * math.sin(i * math.tau / sides),
                       y - depth * radius, z + scale * radius * math.cos(i * math.tau / sides))
                      for i in range(sides)])
    banded_loft(bm, rings, [rim, bevel, rim, inset, inset])


def add_pleated_skirt(bm, levels, colors, folds=10, pleat=0.017, scallop=0.0, slit=0.0):
    """Flared cloth from waist to hem. The front slit reveals the contrasting underlayer."""
    rings = []
    sides = 4 * folds
    for z, rx, ry in levels:
        t = (levels[0][0] - z) / (levels[0][0] - levels[-1][0])
        ring = []
        count = sides + 1 if slit else sides
        for i in range(count):
            gap = slit * (0.08 + 0.92 * t)
            a = gap + (math.tau - 2 * gap) * i / sides
            dr = pleat * t * math.cos(i * math.pi / 2)
            hem = scallop * (t ** 3) * (.5 + .5 * math.cos(i * math.pi / 2))
            ring.append(((rx + dr) * math.sin(a), -(ry + dr) * math.cos(a), z - hem))
        rings.append(ring)

    # Join the lining to the hem with narrow quads. A single cap over the whole
    # opening would span both legs and can fold through the boots during a stride.
    outside = [[bm.verts.new(p) for p in ring] for ring in rings]
    lining = [[bm.verts.new((x * .95, y * .94, z)) for x, y, z in ring] for ring in rings]

    def seam(a, b, color):
        for i in range(sides):
            j = (i + 1) % len(a)
            bm.faces.new((a[i], a[j], b[j], b[i])).material_index = color

    for i, color in enumerate(colors):
        seam(outside[i], outside[i + 1], color)
        seam(lining[i + 1], lining[i], color)
        if slit:
            for j in (0, -1):
                bm.faces.new((outside[i][j], lining[i][j], lining[i + 1][j], outside[i + 1][j])).material_index = color
    seam(lining[0], outside[0], colors[0])
    seam(outside[-1], lining[-1], colors[-1])


def fitted_limbs(palette, *, sleeve, bracer, glove, trousers, boot, sole, trim, bulk=1.0,
                 arm_width=1.0, leg_width=1.0, cuffs=None, greaves=None, long_skirt=False):
    """Segmented sleeves, gripping hands and boots on the humanoid bones.

    Optional cuffs and greaves draw additional detail directly into the matching mesh.
    The width factors move the joint centers for narrower rigs, bulk sets thickness.
    Under a long skirt, omit the concealed thigh mesh while preserving the rig.
    """
    parts = {}
    for side, s in mirror_sides():
        def finish(name, bm, side=side):
            key = name + "_" + side
            parts[key] = (build_palette_mesh("Mesh_" + key, bm, palette, 33), key.lower())

        def limb(rows, colors, width, sides=12, s=s):
            bm = bmesh.new()
            add_profile(bm, [(z, r * bulk, (r + 0.008) * bulk, s * x * width, y)
                             for z, r, x, y in rows], colors, sides)
            return bm

        arm = limb([(1.038, .056, .331, .013), (1.084, .065, .328, .009),
                    (1.121, .079, .315, .006), (1.137, .081, .312, .005),
                    (1.212, .083, .282, .005), (1.307, .089, .254, .004),
                    (1.366, .087, .237, .002), (1.416, .045, .223, .001)],
                   [glove, sleeve, trim, sleeve, sleeve, sleeve, sleeve], arm_width)
        finish("UpperArm", arm)
        forearm = limb([(.824, .05, .388, -.034), (.845, .066, .382, -.031),
                        (.863, .067, .38, -.029), (.873, .059, .374, -.027),
                        (.966, .078, .352, -.008), (1.018, .083, .341, .002),
                        (1.036, .083, .337, .004), (1.046, .064, .335, .006),
                        (1.112, .06, .324, .012)],
                       [glove, trim, sole, bracer, bracer, trim, sole, sleeve], arm_width)
        if cuffs:
            cuffs(forearm, side, s)
        finish("Forearm", forearm)

        hand = bmesh.new()
        cx = s * .392 * arm_width
        add_profile(hand, [(.725, .031, .04), (.748, .05, .059), (.797, .063, .062),
                           (.835, .051, .047), (.855, .044, .041)], [sole, glove, glove, bracer],
                    10, (cx, -.043))
        for i in range(3):
            z = .742 + i * .026
            add_tube(hand, [(cx + s * .047, -.051, z), (cx + s * .033, -.093, z),
                            (cx - s * .023, -.096, z), (cx - s * .037, -.076, z)],
                     [.017, .018, .016, .013], glove, 6)
        add_tube(hand, [(cx - s * .04, -.033, .821), (cx - s * .053, -.073, .798),
                        (cx - s * .021, -.107, .793)], [.028, .023, .016], glove)
        finish("Hand", hand)

        if not long_skirt:
            thigh = limb([(.48, .058, .159, -.012), (.53, .074, .158, -.012),
                          (.586, .085, .153, -.008), (.731, .103, .14, -.003),
                          (.842, .111, .131, 0), (.908, .103, .127, 0)], trousers, leg_width)
            finish("Thigh", thigh)
        if long_skirt:
            # Taper the boot inside the lining, where a raised knee needs space.
            shin = limb([(.103, .048, .17, .005), (.133, .056, .17, .006),
                         (.158, .063, .167, .007), (.176, .054, .166, .01),
                         (.312, .059, .162, .01), (.396, .051, .156, 0),
                         (.423, .052, .155, -.002), (.477, .034, .154, -.01)],
                        [sole, trim, boot, boot, boot, trim, trousers], leg_width, 10)
        else:
            shin = limb([(.102, .056, .172, .006), (.137, .068, .172, .006),
                         (.158, .068, .171, .008), (.176, .059, .17, .01),
                         (.333, .084, .166, .016), (.413, .08, .163, .006),
                         (.435, .091, .162, .002), (.471, .089, .161, -.004),
                         (.486, .085, .16, -.006), (.549, .068, .158, -.012)],
                        [sole, trim, boot, boot, boot, sole, bracer, trim, trousers], leg_width)
        if greaves:
            greaves(shin, side, s)
        finish("Shin", shin)

        foot = bmesh.new()
        x = s * .172 * leg_width
        add_profile(foot, [(0, .072, .139, x, -.057), (.022, .079, .146, x, -.057),
                           (.037, .08, .144, x, -.056), (.049, .077, .139, x, -.055),
                           (.086, .072, .128, x, -.052), (.117, .064, .087, x, -.018),
                           (.164, .06, .061, x, .003)], [sole, sole, trim, boot, boot, boot])
        raised_plate(foot, [(x + u, y, h) for u, y, h in
                           ((-.057, -.106, .077), (0, -.171, .086), (.057, -.106, .077),
                            (.052, -.062, .102), (0, -.043, .134), (-.052, -.062, .102))],
                     (0, -.005, .006), bracer, trim, .13, (x, -.103, .123))
        finish("Foot", foot)
    return parts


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
    for a, b in pairwise(pts):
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
# Shared humanoid rig (27 bones including sockets). Same bone names for every character so Godot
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
    # skirt: pinned waist, knee, hem and half-width of the central blend
    "skirt": (.875, .526, .14, .222),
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


def character_spec(name):
    """Load a character definition. Evolutions can share a base rig and choreography."""
    path = os.path.join(CHARACTERS_DIR, name, "character.py")
    if not os.path.isfile(path):
        raise FileNotFoundError(path)
    loader = importlib.util.spec_from_file_location(f"character_{name}", path)
    spec = importlib.util.module_from_spec(loader)
    loader.loader.exec_module(spec)
    return spec


def import_bind_meshes(path):
    """Load named, static glTF parts in Blender bind space, retaining UVs and packed maps."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=os.fspath(path))
    objects = set(bpy.data.objects) - before
    if not objects or any(o.type != 'MESH' or o.parent for o in objects):
        raise ValueError(f"Expected unparented bind meshes in {path}")
    for obj in objects:
        if not obj.matrix_world.is_identity:
            obj.data.transform(obj.matrix_world)
            obj.matrix_world = Matrix.Identity(4)
    return {obj.name: obj for obj in objects}


def fitted_outfit(path, rig, roles, equipment):
    """Bind a complete outfit, moving each rigid prop's origin to its socket."""
    meshes = import_bind_meshes(path)
    parts = {name: (meshes.pop(name), weights) for name, weights in roles.items()}
    props = []
    for name, socket in equipment.items():
        origin = rig[socket][0]
        obj = meshes.pop(name)
        obj.name = "Equip_" + name
        obj.data.transform(Matrix.Translation(-Vector(origin)))
        props.append(Prop(obj, socket, origin))
    if meshes:
        raise ValueError(f"Unbound meshes in {path}: {list(meshes)}")
    return {"parts": parts, "props": props}


def _skin_by_position(obj, arm_obj, weights, scale):
    """Paint the same weights on both copies of a UV seam. Godot accepts four influences."""
    _parent_with_armature(obj, arm_obj)
    groups = {}
    for v in obj.data.vertices:
        values = weights(v.co / scale)
        if not values or len(values) > 4 or any(w < 0 or not math.isfinite(w) for w in values.values()):
            raise ValueError(f"{obj.name} vertex {v.index} has invalid weights {values}")
        total = sum(values.values())
        if total <= 0:
            raise ValueError(f"{obj.name} vertex {v.index} has no influence")
        for name, weight in values.items():
            if weight == 0:
                continue
            if name not in groups:
                if name not in arm_obj.data.bones:
                    raise ValueError(f"{obj.name} references unknown bone {name}")
                groups[name] = obj.vertex_groups.new(name=name)
            groups[name].add([v.index], weight / total, 'REPLACE')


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


def _skin_skirt(obj, arm_obj, t):
    """Anchor the belt, spread the folds over each knee and let the lower hem
    follow the nearer shin. Keep the center smooth and use at most four bones.
    """
    waist, knee, hem, width = t
    _parent_with_armature(obj, arm_obj)
    groups = {n: obj.vertex_groups.new(name=n) for n in
              ("Pelvis", "Thigh_L", "Thigh_R", "Shin_L", "Shin_R")}
    for v in obj.data.vertices:
        x, y, z = v.co
        free = max(0.0, min(1.0, (waist - z) / (waist - knee)))
        below = max(0.0, min(1.0, (knee - z) / (knee - hem)))
        # Spread the transition as the skirt flares so a step cannot pull the
        # two center pleats in opposite directions at the ankle.
        span = width * (1.0 + .64 * below)
        left = max(0.0, min(1.0, .5 + .5 * x / span))
        # The back of the robe trails the shins. A rising knee must only
        # pull the front forward, leaving room at the rear for the other boot.
        rear = max(0.0, min(1.0, y / (.72 * width)))
        support = .75 * free * (1.0 - .17 * below) * (1.0 - rear)
        shin = support * below * min(1.0, abs(x) / span * .72)
        upper = support - shin
        shin += .64 * rear * free * min(1.0, abs(x) / width)
        support = upper + shin
        for bone, weight in (("Pelvis", 1.0 - support), ("Thigh_L", left * upper),
                             ("Thigh_R", (1.0 - left) * upper), ("Shin_L" if x > 0 else "Shin_R", shin)):
            if weight > 0:
                groups[bone].add([v.index], weight, 'REPLACE')


def bind_parts(arm_obj, parts, skin=None, scale=1.0):
    """A role is a standard part name, bone:<name> or a bind-position weight function."""
    skin = {**DEFAULT_SKIN, **(skin or {})}
    for key, (obj, role) in parts.items():
        if callable(role):
            _skin_by_position(obj, arm_obj, role, scale)
        elif role == "torso":
            _skin_torso(obj, arm_obj, skin["torso"])
        elif role == "cape":
            _skin_cape(obj, arm_obj, skin["cape"])
        elif role == "skirt":
            _skin_skirt(obj, arm_obj, skin["skirt"])
        elif role.startswith("bone:"):
            assign_single_bone(obj, arm_obj, role[5:])
        else:
            base, _, side = role.partition("_")
            if base not in _RIGID_ROLES:
                raise ValueError(f"Unknown role '{role}' for part '{key}'")
            bone = _RIGID_ROLES[base] + (f"_{side.upper()}" if side else "")
            assign_single_bone(obj, arm_obj, bone)


def group_skin(parts, groups):
    """Combine skinned pieces that move together. Keep swappable equipment independent."""
    for name, keys in groups.items():
        objects = [parts[key][0] for key in keys]
        bpy.ops.object.select_all(action='DESELECT')
        for obj in objects:
            obj.select_set(True)
        bpy.context.view_layer.objects.active = objects[0]
        bpy.ops.object.join()
        objects[0].name = objects[0].data.name = name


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


def blade_trails(rig, props, clips):
    """Put a marker at each fitted blade's tip, parented to its grip. The
    client can trace the actual blade even during a moving or blended attack.
    """
    trails = {}
    for clip, cue in clips.items():
        socket = cue["socket"]
        if not 0 <= cue.get("charge", 0) <= cue["start"] < cue["end"]:
            raise ValueError(f"Invalid blade trail timing for {clip}")
        prop = next(p for p in props if p.socket == socket)
        marker = "Tip_" + prop.obj.name
        if marker not in rig:
            basis = Euler(tuple(map(math.radians, prop.rotation_deg)), 'XYZ').to_matrix()
            grip = Vector(rig[socket][0])
            tip = max((Vector(prop.location) + basis @ v.co for v in prop.obj.data.vertices),
                      key=lambda point: (point - grip).length_squared)
            rig[marker] = (tip, tip + (tip - grip).normalized() * .04, socket, False, False)
        trails[clip] = {k: v for k, v in cue.items() if k != "socket"}
        trails[clip]["tip"] = marker
    return trails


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


class ModelPose:
    """Build a pose in model space, then bake local rotations into the standard kit actions.

    A rotation describes the change from the mesh's rest orientation. Author parents
    before children. Unspecified bones follow their parent with the bind offset.
    """
    def __init__(self, poser, pelvis_offset=(0, 0, 0)):
        self.poser = poser
        self.bones = poser.arm.data.bones
        self.offset = Vector(pelvis_offset) * poser.scale
        self.rotations = {}
        self.targets = {}
        self.sizes = {}

    def rotation(self, bone):
        if bone is None:
            return Matrix.Identity(3)
        if bone.name in self.rotations:
            return self.rotations[bone.name]
        return self.rotation(bone.parent)

    def head(self, name):
        bone = self.bones[name]
        parent = bone.parent
        if parent is None:
            return bone.head_local.copy()
        delta = self.rotation(parent) @ (bone.head_local - parent.head_local)
        if name == 'Pelvis':
            delta += self.offset
        return self.head(parent.name) + delta

    def aim(self, name, direction):
        bone = self.bones[name]
        axis = bone.tail_local - bone.head_local
        self.rotations[name] = axis.rotation_difference(Vector(direction)).to_matrix()

    def reach(self, upper, lower, target, pole, *, softness=0.0):
        """Two-bone IK. Optional softness in bind metres eases the joint into extension.

        Leave it at zero for hard contacts such as planted feet. For a swinging
        weapon, ease out over the last part of the reach and keep a small bend
        even as the target travels outside the arm's range.
        """
        origin = self.head(upper)
        a, b = self.bones[upper].length, self.bones[lower].length
        axis = Vector(target) * self.poser.scale - origin
        margin = 1e-5 * self.poser.scale
        length = axis.length
        soft = min(softness * self.poser.scale, min(a, b))
        if soft > 0:
            limit = a + b - soft / 8
            start = limit - soft
            if length > start:
                length = limit - soft * math.exp((start - length) / soft)
        length = min(a + b - margin, max(abs(a - b) + margin, length))
        axis.normalize()
        bend = Vector(pole) - axis * axis.dot(Vector(pole))
        if not axis.length or bend.length < 1e-5:
            raise ValueError(f"Singular IK target or pole on {upper}")
        along = (a * a + length * length - b * b) / (2 * length)
        elbow = axis * along + bend.normalized() * math.sqrt(max(0, a * a - along * along))
        self.aim(upper, elbow)
        self.aim(lower, axis * length - elbow)

    def key(self, frame):
        """Keep the Euler representation continuous through an overhead swing."""
        for name in self.poser.anim_bones:
            bone = self.bones[name]
            pose = self.poser.arm.pose.bones[name]
            basis = bone.matrix_local.to_3x3()
            local = basis.transposed() @ self.rotation(bone.parent).transposed() @ self.rotation(bone) @ basis
            pose.rotation_euler = local.to_euler('XYZ', pose.rotation_euler)
            pose.location = basis.transposed() @ self.offset if name == 'Pelvis' else (0, 0, 0)
            # Unconnected accessory bones can move to a model-space point
            # (e.g. the archer's nock) independently of the hand carrying them.
            if name in self.targets:
                delta = self.targets[name] - self.head(name)
                pose.location = basis.transposed() @ self.rotation(bone.parent).transposed() @ delta
            if name in self.sizes:
                pose.scale = (self.sizes[name],) * 3
                pose.keyframe_insert(data_path="scale", frame=frame)
        self.poser.key_all(frame)


def smooth_rotations(poses, names, passes=1):
    """Soften quick changes of direction after solving IK, in model space.

    Only filter the requested joints. Preserve the opening and closing
    poses, root path and contacts. Use quaternion midpoints across angle wraps.
    """
    for name in names:
        curve = [p.rotations[name].to_quaternion() for p in poses]
        for _ in range(passes):
            middle = [b.slerp(a.slerp(c, .5), .5) for a, b, c in zip(curve, curve[1:], curve[2:])]
            curve[1:-1] = middle
        for pose, q in zip(poses, curve):
            pose.rotations[name] = q.to_matrix()


def sample_targets(keys, frame):
    """Interpolate equally shaped tuples of IK targets. Stop at each extremum to
    avoid overshooting planted feet or pushing a prop through its contact point.
    """
    if frame <= keys[0][0]:
        return keys[0][1]
    if frame >= keys[-1][0]:
        return keys[-1][1]
    i = next(k for k in range(len(keys) - 1) if frame <= keys[k + 1][0])
    left, a = keys[i]
    right, b = keys[i + 1]
    prev, before = keys[max(0, i - 1)]
    after, following = keys[min(i + 2, len(keys) - 1)]
    span = right - left
    t = (frame - left) / span

    def tangent(x, y):
        return 2 * x * y / (x + y) if x * y > 0 else 0.

    def blend(w, x, y, z):
        if isinstance(x, tuple):
            return tuple(blend(*values) for values in zip(w, x, y, z, strict=True))
        speed = (y - x) / span
        m = tangent((x - w) / (left - prev), speed) if prev < left else 0.
        n = tangent((z - y) / (after - right), speed) if right < after else 0.
        return x + (y - x) * t*t*(3 - 2*t) + span * t*(1 - t) * ((1 - t)*m - t*n)

    return blend(before, a, b, following)


# One complete right-boot arc. First four frames travel backward at 6.5 m/s
# to hold contact, then the toe rolls off and the heel folds behind the knee.
STEP = (
    (-.375, .132, -7), (-.1583, .116, 0), (.0583, .116, 0), (.275, .146, 8),
    (.457, .224, 28), (.563, .345, 52), (.616, .459, 69), (.582, .538, 79),
    (.502, .565, 80), (.374, .542, 74), (.222, .493, 63), (.063, .438, 51),
    (-.115, .384, 37), (-.296, .342, 21), (-.444, .309, 5), (-.523, .276, -7),
    (-.534, .242, -13), (-.489, .193, -13),
)
BOUNCE = (-.063, -.089, -.096, -.083, -.054, -.022, -.006, -.008, -.03)


def fitted_rig(*, spine, arms, legs, cape, back):
    """Anatomical landmarks measured on the painted bind. Sockets sit inside the grips."""
    rig = {}

    def chain(names, points, parent, *, connect=False):
        for name, (head, tail) in zip(names, pairwise(points), strict=True):
            rig[name] = (head, tail, parent, connect, not name.startswith(("Foot_", "Clavicle_")))
            parent, connect = name, True

    chain(("Pelvis", "Spine", "Chest", "Neck", "Head"), spine, "Root")
    chain(("Cape_01", "Cape_02", "Cape_03"), cape, "Chest")
    top = Vector(spine[-1])
    rig["Socket_Head"] = (top, top + Vector((0, -.15, 0)), "Head", False, False)
    rig["Socket_Back"] = (back, Vector(back) + Vector((0, .13, 0)), "Chest", False, False)
    for side, sign in mirror_sides():
        shoulder, elbow, wrist, grip = arms[side]
        origin = (sign * .04, 0, shoulder[2] + .035)
        tip = Vector(wrist).lerp(Vector(grip), 1.62)
        chain([f"{bone}_{side}" for bone in ("Clavicle", "UpperArm", "Forearm", "Hand")],
              [origin, shoulder, elbow, wrist, tip], "Chest")
        rig["Socket_Hand_" + side] = (grip, Vector(grip) + Vector((0, -.16, 0)), "Hand_" + side, False, False)
        chain([f"{bone}_{side}" for bone in ("Thigh", "Shin", "Foot")], legs[side], "Pelvis")
    return rig


def ease(start, end, value):
    t = min(1., max(0., (value - start) / (end - start)))
    return t * t * (3 - 2 * t)


def mix_bones(a, b, t):
    return {a: 1. - t, b: t}


def fitted_limbs(rig):
    """Project onto each joint bisector so pre-bent arms keep the grip on the hand."""
    def arm(side):
        clav, upper, fore, palm = [bone + "_" + side for bone in ("Clavicle", "UpperArm", "Forearm", "Hand")]
        shoulder, elbow, wrist = (Vector(rig[b][0]) for b in (upper, fore, palm))
        grip = Vector(rig["Socket_Hand_" + side][0])
        above, below = (elbow - shoulder).normalized(), (wrist - elbow).normalized()
        bend = (above + below).normalized()
        cuff = (below + (grip - wrist).normalized()).normalized()

        def weights(point):
            hand = ease(-.026, .031, (point - wrist).dot(cuff))
            if hand and (point - wrist).length < (point - elbow).length:
                return mix_bones(fore, palm, hand)
            lift = .78 * ease(.084, -.039, (point - shoulder).dot(above))
            if lift and (point - shoulder).length < (point - elbow).length:
                return mix_bones(upper, clav, lift)
            return mix_bones(upper, fore, ease(-.062, .062, (point - elbow).dot(bend)))
        return weights

    def leg(side):
        thigh, shin, boot = [bone + "_" + side for bone in ("Thigh", "Shin", "Foot")]
        knee, ankle = Vector(rig[shin][0]), Vector(rig[boot][0])

        def weights(point):
            if point.z < (knee.z + ankle.z) * .5:
                height = point.z - ankle.z + .18 * (point.y - ankle.y)
                return mix_bones(boot, shin, ease(-.024, .062, height))
            return mix_bones(shin, thigh, ease(-.069, .081, point.z - knee.z + .13 * (point.y - knee.y)))
        return weights

    return {part + "_" + side: factory(side) for part, factory in (("Arm", arm), ("Leg", leg))
            for side in ("L", "R")}


def fitted_torso(rig, *, skirt=0.):
    waist, ribs, collar = (rig[n][0][2] for n in ("Spine", "Chest", "Neck"))

    def weights(point):
        x, _, z = point
        if z <= waist - .048:
            lift = skirt * ease(waist - .052, waist - .386, z)
            left = ease(-.092, .092, x)
            return {"Pelvis": 1 - lift, "Thigh_L": lift * left, "Thigh_R": lift * (1 - left)}
        if z <= waist + .044:
            return mix_bones("Pelvis", "Spine", ease(waist - .048, waist + .044, z))
        if z < ribs:
            return mix_bones("Spine", "Chest", ease(waist + .044, ribs, z))
        side = "L" if x > 0 else "R"
        spread = abs(rig["UpperArm_" + side][0][0])
        shoulder = .59 * ease(.54 * spread, spread * 1.26, abs(x)) * ease(ribs, collar - .066, z)
        neck = .42 * ease(collar - .05, collar + .067, z) * ease(.153, .072, abs(x))
        return {"Chest": 1. - shoulder - neck, "Clavicle_" + side: shoulder, "Neck": neck}
    return weights


def cloak_chain(top, middle, bottom, hem):
    def weights(point):
        z = point.z
        if z > middle:
            return mix_bones("Chest", "Cape_01", ease(top, middle, z))
        if z > bottom:
            return mix_bones("Cape_01", "Cape_02", ease(middle, bottom, z))
        return mix_bones("Cape_02", "Cape_03", ease(bottom, hem, z))
    return weights


def body_rotation(yaw=0, pitch=0, roll=0):
    return (Matrix.Rotation(math.radians(yaw), 3, "Z")
            @ Matrix.Rotation(math.radians(pitch), 3, "X")
            @ Matrix.Rotation(math.radians(roll), 3, "Y"))


def read_motion(path):
    """Retimed Meshy performance for the trunk and shoulders, in millimetres and degrees."""
    tracks = {}
    with path.open(newline="") as source:
        rows = csv.reader(source)
        channels = namedtuple("Channels", next(rows)[2:])
        for name, frame, *values in rows:
            tracks.setdefault(name, []).append((int(frame), tuple(map(float, values))))

    def sample(keys, frame):
        return channels(*sample_targets(keys, frame))
    return {name: partial(sample, keys) for name, keys in tracks.items()}


def running_stride(frame, *, width=.129, toe=12., stride=1., lift=1.):
    """Heel strike, loaded sole, toe roll and recovery over one 18-frame running cycle."""
    i = frame % len(STEP)
    phase = math.tau * i / len(STEP)
    feet = ()
    for sign, step in ((-1, i), (1, (i + 9) % 18)):
        y, z, pitch = STEP[step]
        arc = math.sin(math.pi * max(0, step - 3) / 15) ** 2
        feet += (sign * (width + .026 * arc), y * stride, .092 + (z - .116) * lift,
                 -sign * (toe - 6 * arc), pitch * lift)
    return phase, (-.024 * math.cos(phase - .46), .008 * math.cos(2 * phase - 1.36), BOUNCE[i % 9]), feet


class HeroMotion:
    """Retarget a performance to a fitted rig. Root, gaze, hands, cloth and boots
    are keyed in model space, independent of the stance in the source sculpture.
    """

    knee_spread = .31

    def __init__(self, poser, source, *, extra=(), foot_mesh="Leg"):
        self.poser = poser
        poser.anim_bones.extend(("Clavicle_R", "Clavicle_L", "Neck", *extra))
        self.tracks = read_motion(source)
        self.soles = {}
        self.grips = {}
        bones = poser.arm.data.bones
        for side in ("R", "L"):
            ankle = bones["Foot_" + side].head_local
            leg = next(o for o in poser.arm.children if o.name == foot_mesh + "_" + side)
            self.soles[side] = [(v.co - ankle) / poser.scale for v in leg.data.vertices if v.co.z < ankle.z]
            self.grips[side] = (bones["Hand_" + side].head_local -
                                bones["Socket_Hand_" + side].head_local) / poser.scale

    def body(self, m, root, body, feet):
        hip, yaw, lean, bank, look, nod = body
        hip += m.hip_yaw
        yaw += m.chest_yaw
        lean += m.chest_pitch
        bank += m.chest_roll
        look += m.look
        nod += m.nod
        p = ModelPose(self.poser, (root[0] + m.shift * .001, root[1], root[2] + m.lift * .001))
        p.rotations["Pelvis"] = body_rotation(hip, m.hip_pitch, m.hip_roll)
        p.rotations["Spine"] = body_rotation(.55 * yaw + .45 * hip, .56 * lean + .44 * m.hip_pitch,
                                            .62 * bank + .38 * m.hip_roll)
        p.rotations["Chest"] = body_rotation(yaw, lean, bank)
        p.rotations["Neck"] = body_rotation(.45 * yaw + .55 * look, .46 * lean + .54 * nod, .57 * bank)
        p.rotations["Head"] = body_rotation(look, nod, .28 * bank + m.tilt)
        for i, side in enumerate(("R", "L")):
            x, y, z, toe, tilt = feet[i*5:i*5+5]
            boot = body_rotation(0, tilt) @ body_rotation(toe)
            z = max(z, -min(boot[2].dot(point) for point in self.soles[side]))
            pole = (math.sin(math.radians(toe)) + self.knee_spread * (2*i-1), -1, 0)
            p.reach("Thigh_" + side, "Shin_" + side, (x, y, z), pole)
            p.rotations["Foot_" + side] = boot
        return p

    def reach(self, p, m, side, grip, hand, *, pole=None, softness=.05):
        """Lead the reach with the clavicle. Distribute forearm twist without
        changing where the edge, bow or staff points in the character's hands.
        """
        sign = -1 if side == "R" else 1
        advance, raise_arm = ((m.right_forward, m.right_up) if sign == -1 else
                              (m.left_forward, m.left_up))
        upper, lower = "UpperArm_" + side, "Forearm_" + side
        raised = ease(1.08, 1.715, grip[2])
        forward = ease(.1, .724, p.offset.y / self.poser.scale - grip[1])
        collar = body_rotation(-sign * (advance + 14 * forward), 0, -sign * (raise_arm + 16 * raised))
        p.rotations["Clavicle_" + side] = p.rotations["Chest"] @ collar
        wrist = Vector(grip) + hand @ self.grips[side]
        if pole is None:
            pole = (sign, .54 - 1.24 * raised, -.93)
        p.reach(upper, lower, wrist, pole, softness=softness)
        rest = p.bones[lower].tail_local - p.bones[lower].head_local
        axis = (p.head("Hand_" + side) - p.head(lower)).normalized()

        def roll(frame):
            return (frame @ rest).rotation_difference(axis) @ frame.to_quaternion()

        p.rotations[lower] = roll(p.rotations[upper]).slerp(roll(hand), .57).to_matrix()
        p.rotations["Hand_" + side] = hand

    def pose(self, m, root, body, right, left, cloth, feet):
        p = self.body(m, root, body, feet)
        self.arms(p, m, right, left)
        top, middle, hem, sway = cloth
        for i, (pitch, damping) in enumerate(((top, .66), (middle, .32), (hem, .13)), 1):
            p.rotations[f"Cape_{i:02}"] = body_rotation((body[1] + m.chest_yaw) * damping, pitch,
                                                       sway * (1.16 - damping))
        return p

    def secondary(self, poses, clip, looping):
        """Override for hair, strings, independent sleeves or floating accessories."""

    def trail(self, poses, bone, parent, delay, strength, looping, wind=0):
        """Drag a loose section behind its attachment. Wrap the history at loop boundaries."""
        points = [p.head(bone) / self.poser.scale for p in poses]
        end = len(poses) - 1
        for t, p in enumerate(poses):
            frame = p.rotations[parent]
            past = (t - delay) % end if looping else max(0, t - delay)
            lag = frame.transposed() @ (points[past] - points[t])
            gain = strength if looping else strength * ease(end, end - delay, t)
            p.rotations[bone] = frame @ body_rotation(-gain * math.tanh(6 * lag.x),
                                                       wind + gain * math.tanh(5 * lag.z + 3 * lag.y))

    def bake(self, clip, length, controls, *, period=0, motion=None, smooth=1):
        sample = self.tracks[motion or clip]

        def record():
            poses = [self.pose(sample(t % period if period else t), *controls(t))
                     for t in range(length + 1)]
            if smooth and not period:
                smooth_rotations(poses, ("Spine", "Chest", "Neck", "Head", "Clavicle_R", "Clavicle_L",
                                          "UpperArm_R", "Forearm_R", "Hand_R",
                                          "UpperArm_L", "Forearm_L", "Hand_L"), passes=smooth)
            self.secondary(poses, clip, bool(period))
            for t, pose in enumerate(poses):
                pose.key(t)
        self.poser.push_action(clip, 0, length, record)

    def action(self, clip, keys, **options):
        def controls(t):
            root, body, right, left, cloth, feet = sample_targets(keys, t)
            delay = ease(keys[-1][0], keys[-1][0] - 5, t)
            mid = sample_targets(keys, t - delay)[4]
            hem = sample_targets(keys, t - 2 * delay)[4]
            return root, body, right, left, (cloth[0], mid[1], hem[2], mid[3]), feet
        self.bake(clip, keys[-1][0], controls, **options)


HEM = ("Hem_Front_R", "Hem_Back_R", "Hem_Front_L", "Hem_Back_L")
SLEEVES = ("Sleeve_R", "Sleeve_L")
CASTER_CHANNELS = (*HEM, *SLEEVES, "Wisp")


def hem_rig(rig, width):
    for i, name in enumerate(HEM):
        side = -1 if i < 2 else 1
        back = -1 if i % 2 == 0 else 1
        rig[name] = ((side * width * .46, back * .069, .941), (side * width, back * .178, .206),
                     "Pelvis", False, True)


def follow_hem(p, phase, running):
    # Let the panels span the two boots. The leading knee pushes
    # forward while the opposite heel lifts the back of the hem.
    for i, name in enumerate(HEM):
        side = "R" if i < 2 else "L"
        front = i % 2 == 0
        foot = p.head("Foot_" + side) / p.poser.scale
        knee = p.head("Shin_" + side) / p.poser.scale
        lift = max(0., foot.z - .111)
        origin = p.offset / p.poser.scale
        reach = min(0., min(foot.y + .039, knee.y) - origin.y + .068)
        back = max(0., foot.y - origin.y - .106)
        ripple = math.sin(phase * (1 if running else 2) - i * 1.47)
        motion = reach if front else back
        billow = (.093 * abs(motion) + .08 * lift) if front else -.032 * lift
        spread = (.086 * abs(motion) + .057 * lift) * (-1 if i < 2 else 1)
        offset = Vector((.012 * ripple + spread, motion * (.89 if front else .42),
                         -.96 * origin.z + billow + .011 * ripple))
        sweep = motion * (13 if front else 48)
        if running:
            # Extend the lower edge ahead of the toe on the swing, then
            # carry the train clear of the heel as it leaves the ground.
            sweep += (-13 * ease(-.10, -.34, foot.y) if front else
                      8 * ease(.13, .42, foot.y))
        p.rotations[name] = body_rotation(yaw=4 * ripple, pitch=sweep)
        p.targets[name] = p.head(name) + offset * p.poser.scale


def drape_rig(rig, *, palm, hover, width):
    """Add loose sleeves, four overlapping skirt panels and a focus over the free hand."""
    hem_rig(rig, width)
    for side in ("R", "L"):
        fore = "Forearm_" + side
        pivot = Vector(rig[fore][0]).lerp(Vector(rig[fore][1]), .69)
        rig["Sleeve_" + side] = (pivot, pivot + Vector((0, 0, -.34)), fore, False, True)
    center = Vector(rig["Socket_Hand_" + palm][0]) + Vector((0, 0, hover))
    rig["Wisp"] = (center, center + Vector((0, 0, .107)), "Hand_" + palm, False, False)


def robe_weights(rig, span):
    torso = fitted_torso(rig)

    def weights(point):
        if point.z >= .985:
            return torso(point)
        free = ease(.985, .595, point.z)
        left = ease(-span * .67, span * .67, point.x)
        back = ease(-span * .7, span * .7, point.y)
        result = {"Pelvis": 1 - free, HEM[0]: free * (1 - left) * (1 - back),
                  HEM[1]: free * (1 - left) * back, HEM[2]: free * left * (1 - back),
                  HEM[3]: free * left * back}
        del result[min(result, key=result.get)]
        return result
    return weights


def caster_limbs(rig, *, hanging):
    parts = fitted_limbs(rig)

    def sleeve(side, base, drop):
        fore, loose = "Forearm_" + side, "Sleeve_" + side
        elbow = Vector(rig[fore][0])
        grip = Vector(rig["Socket_Hand_" + side][0])
        wrist = Vector(rig["Hand_" + side][0])
        direction = (grip - wrist).normalized()

        def weights(point):
            fabric = ease(drop + .091, drop - .081, point.z)
            if fabric >= 1:
                return {loose: 1.}
            if point.z > drop and (point - grip).length < (point - elbow).length * .64:
                hand = ease(-.061, .014, (point - wrist).dot(direction))
                return mix_bones(fore, "Hand_" + side, hand)
            w = base(point)
            return {**{bone: value * (1 - fabric) for bone, value in w.items()}, loose: fabric}
        return weights

    for side, drop in hanging.items():
        key = "Arm_" + side
        parts[key] = sleeve(side, parts[key], drop)
    return parts


def radiant_focus(name, center, *, radius, rays, color, accent, depth=.44):
    """A cut jewel or a small sunburst with alternating lit and shaded facets."""
    bm = bmesh.new()
    origin = Vector(center)
    front = bm.verts.new(origin + Vector((0, -radius * depth, 0)))
    rear = bm.verts.new(origin + Vector((0, radius * depth, 0)))
    rim = []
    for i in range(rays * 2):
        a = math.tau * i / (2 * rays)
        r = radius * (1. if i % 2 == 0 else .387)
        rim.append(bm.verts.new(origin + Vector((r * math.sin(a), 0, r * math.cos(a)))))
    for i, v in enumerate(rim):
        nxt = rim[(i + 1) % len(rim)]
        bm.faces.new([front, v, nxt]).material_index = i % 2
        bm.faces.new([rear, nxt, v]).material_index = (i + 1) % 2
    return build_mesh_obj(name, bm, [
        make_material(name + "_Core", color, roughness=.28, emission=color, emission_strength=1.65),
        make_material(name + "_Edge", accent, metallic=.34, roughness=.26, emission=accent, emission_strength=.52),
    ], smooth_angle=1.)


class CasterMotion(HeroMotion):
    """Grip-led staff motions. A mirrored caster still performs with their own measured limbs."""

    def __init__(self, poser, source, rig, *, staff, extra=()):
        super().__init__(poser, source, extra=(*CASTER_CHANNELS, *extra))
        self.sign = -1 if staff == "R" else 1
        self.staff, self.palm = staff, "L" if staff == "R" else "R"
        self.length = rig["Socket_Hand_" + staff][0][2]
        self.hover = rig["Wisp"][0].z - rig["Socket_Hand_" + self.palm][0][2]

    def breathe(self, t, length, guard, spread, gaze):
        root, body, staff, hand, cloth, feet = guard
        phase = math.tau * t / length
        sway, breath = math.sin(phase), .5 - .5 * math.cos(2 * phase)
        lag = math.sin(2 * phase - .63)
        look = ease(.14, .36, t / length) * ease(.75, .56, t / length)

        def add(values, *delta):
            return tuple(v + spread * d for v, d in zip(values, delta, strict=True))

        return (
            add(root, .023 * sway, -.014 * breath, .012 * lag),
            add(body, 2 * sway, 3 * sway, 1.7 * breath, -1.8 * sway, gaze * look - 2 * sway, 2 * lag),
            add(staff, .013 * sway, -.026 * breath, .019 * breath, 2 * lag, 3 * sway, 3 * lag),
            add(hand, .026 * sway, -.044 * breath, .048 * lag, 6 * sway, 7 * lag, -6 * breath),
            add(cloth, 3 * breath, 4 * lag, 6 * lag, 4 * sway), feet,
        )

    def running(self, t, *, width, toe, lift, staff, hand, lean, stride=1.):
        phase, root, boots = running_stride(t, width=width, toe=toe, lift=lift, stride=stride)
        swing = -self.sign * math.cos(phase + .27)
        trail = -self.sign * math.cos(phase - .35)
        load = math.cos(2 * phase - 1.38)
        x, y, z, slope, twist, roll = staff
        a, b, c, turn, pitch, bank = hand
        return (
            (-self.sign * root[0], root[1], root[2]), (0, -3, lean, 0, 1, 5),
            (x + .047 * swing, y + .157 * swing, z - .051 * trail, slope - 13 * trail, twist - 4 * swing, roll),
            (a - .043 * swing, b - .201 * swing, c + .128 * trail, turn + 8 * trail, pitch + 13 * trail, bank),
            (17 + 4 * swing, 32 + 5 * load, 47 - 8 * trail, 9 * swing), boots,
        )

    def reactions(self, guard, *, width, weight):
        """Recoil, recover and settle on the staff-side knee. Brace against the staff on the way down."""
        feet = guard[-1]
        ws, wh = guard[2][0], guard[3][0]
        high = self.length + .07
        self.action("Hit", [
            (0, guard),
            (4, ((-.05, .064, -.094), (-9, -21, -12, -7, 9, -19),
                 (ws + .052, -.112, high, -19, 7, 4), (wh + .043, -.194, 1.437, 12, -8, 7),
                 (0, 19, 28, -8), feet)),
            (9, ((.032, -.049, -.131), (6, 11, 21, 6, -9, 17),
                 (ws + .044, -.423, high - .084, 24, -3, -4), (wh - .044, -.494, 1.153, 42, 25, 6),
                 (22, 31, 42, 7), feet)), (17, guard),
        ])
        back = (width, .352, .196, -self.sign * 16, 71)
        lead = (width, -.327, .095, self.sign * 18, 0)
        r, l = (back, lead) if self.sign < 0 else (lead, back)
        kneel = (-r[0], *r[1:], *l)
        fallen = ((-.033, .049, -.398 * weight), (-3, -8, 44, -7, -10, 63),
                  (ws + .018, -.412, .441, 76, -11, 5), (wh, -.49, .426, 32, 66, 19),
                  (28, 44, 59, -6), kneel)
        self.action("Death", [
            (0, guard),
            (6, ((.022, .073, -.059), (4, 17, -15, 4, 13, -28),
                 (ws + .087, -.126, high + .093, -25, 11, 7), (wh + .089, -.161, 1.446, 29, -13, 14),
                 (4, 22, 27, 6), feet)),
            (13, ((-.054, -.026, -.171), (9, 21, 15, -7, 1, 8),
                  (ws + .017, -.446, high - .14, 37, -8, -5), (wh + .04, -.306, 1.039, 9, 22, 8),
                  (24, 34, 38, -4), feet)),
            (23, ((-.041, .016, -.4 * weight), (5, 8, 23, -6, 4, 31),
                  (ws - .013, -.506, .666, 63, -9, -2), (wh, -.424, .667, 32, 41, 9),
                  (41, 63, 68, -3), kneel)),
            (30, ((-.027, .066, -.346 * weight), (2, -3, 21, 0, -3, 27),
                  (ws + .027, -.414, .726, 61, -10, 2), (wh, -.362, .738, 29, 51, 14),
                  (32, 52, 70, 0), kneel)), (47, fallen), (56, fallen),
        ])

    def pose(self, m, root, body, staff, hand, cloth, feet):
        # Author towards the staff or free hand. Shoulder motion from each
        # performance is already in the source character's own handedness.
        flip = -self.sign
        hip, yaw, pitch, bank, gaze, nod = body
        pose = super().pose(m, (flip * root[0], *root[1:]),
                            (flip * hip, flip * yaw, pitch, flip * bank, flip * gaze, nod),
                            staff, hand, cloth, feet)
        pose.lift = hand[4]
        return pose

    def arms(self, p, m, staff, palm):
        s = self.sign
        x, y, z, lean, slope, twist = staff
        grip = (s * x, y, z)
        self.reach(p, m, self.staff, grip, body_rotation(s * twist, lean, s * slope),
                   pole=(s, .72, -.87), softness=.036)
        x, y, z, turn, pitch, bank = palm
        self.reach(p, m, self.palm, (-s * x, y, z), body_rotation(s * turn, pitch, -s * bank),
                   pole=(-s, .52 - .92 * ease(1.17, 1.74, z), -1.04), softness=.048)

    def secondary(self, poses, clip, looping):
        running = clip == "Run"
        end = len(poses) - 1
        if not looping:
            smooth_rotations(poses, ("Forearm_L", "Forearm_R"), passes=2)
        for t, p in enumerate(poses):
            phase = math.tau * t / end
            # Roll the staff away from the feet if the solved hand is low.
            # Clamp in model space after the IK smoothing pass.
            wrist = "Hand_" + self.staff
            direction = p.rotations[wrist]
            grip = p.head("Socket_Hand_" + self.staff) / self.poser.scale
            clearance = grip.z - self.length * direction[2][2]
            if clearance < .007:
                down = Vector((0, 0, -1))
                axis = down.cross(direction @ down)
                if axis.length < .05:
                    axis = Vector((1, 0, 0))
                angle = math.acos(max(-1., min(1., (grip.z - .007) / self.length)))
                tilting = angle - math.acos(max(-1., min(1., direction[2][2])))
                p.rotations[wrist] = Matrix.Rotation(tilting, 3, axis) @ direction

            # Lag the sleeve ends behind the wrist instead of rotating them
            # through the caster's face when the palms turn up.
            for side, sign in mirror_sides():
                bone = "Sleeve_" + side
                prev = (t - 3) % end if looping else max(0, t - 3)
                lag = (poses[prev].head(bone) - p.head(bone)) / self.poser.scale
                amount = 1. if looping else ease(end, end - 4, t)
                trail = amount * 29 * math.tanh(3.2 * lag.y)
                swing = amount * 19 * math.tanh(4.2 * lag.x)
                p.rotations[bone] = body_rotation(0, trail + (24 if running else 2), -sign * 7 - swing)

            follow_hem(p, phase, running)

            palm = p.head("Socket_Hand_" + self.palm)
            height = self.hover + .016 * math.sin(phase * 2)
            horizon = min(75., max(0., p.lift * .88))
            p.targets["Wisp"] = palm + body_rotation(0, horizon) @ Vector((0, 0, height * self.poser.scale))
            p.rotations["Wisp"] = body_rotation(16 * math.sin(phase), 3, 12 * math.sin(phase * 2))


def default_animations(P, style="one_hand"):
    """Record the kit's unmodified clip set."""
    for name, keys in default_animation_keys(style).items():
        P.keyframes(name, keys)


def leg_pose(left, right):
    """Two leg poses in degrees, each (hip flexion, hip spread, knee flexion, ankle XYZ)."""
    pose = {}
    for side, (hip, spread, knee, ankle) in (('L', left), ('R', right)):
        pose['Thigh_' + side] = (hip, 0, spread)
        pose['Shin_' + side] = (knee, 0, 0)
        pose['Foot_' + side] = ankle
    return pose


def default_animation_keys(style="one_hand"):
    """Generic Idle / Run / Attack_Slash / Hit / Death (+ Attack_Cast for casters) for the shared rig.
    style: one_hand | dual_wield | two_hand | caster | archer (changes arm guard poses).
    Every bone: +X = toward the front (see 'Animation helpers' above)."""
    clips = {}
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
    clips["Idle"] = [(1, *idle(0.0)), (30, *idle(1.0)), (60, *idle(0.0))]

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
    clips["Run"] = [(f, *run_pose(sw)) for f, sw in ((1, 1.0), (7, 0.0), (13, -1.0), (19, 0.0), (25, 1.0))]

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
    clips["Attack_Slash"] = [
        (1, *rest),
        (5, *chop(-6, -12, (160, 0, -16), 55, 0, 0.2)),
        (8, *chop(16, 10, (90, 0, 2), 6, -50, 1.0)),
        (12, *chop(18, 14, (56, 0, 8), 12, -46, 1.0)),
        (24, *rest),
    ]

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
        clips["Attack_Cast"] = [
            (1, *rest),
            (4, *cast(-6, 8, (25, 0, 10), 100, (15, 0, -12), 40, 12)),
            (8, *cast(12, -16, (100, 0, -4), 0, (45, 0, -10), 55, -12)),
            (14, *cast(10, -14, (94, 0, -4), 6, (42, 0, -10), 52, -10)),
            (26, *rest),
        ]

    if style == "archer":
        clips["Attack_Cast"] = archer_shot_keys(rest)

    clips["Hit"] = [
        (1, {}, {}),
        (5, {"Spine": (-12, 6, 0), "Chest": (-10, 4, 0), "Head": (-14, -8, 0), "UpperArm_L": (20, 0, -20),
             "UpperArm_R": (20, 0, 20), "Cape_01": (6, 0, 0)}, {"Pelvis": (0, -0.02, -0.05)}),
        (14, {}, {}),
    ]
    clips["Death"] = [
        (1, {}, {}),
        (10, {"Spine": (-18, 0, 0), "Chest": (-14, 0, 0), "Head": (-20, 0, 0), "Thigh_L": (20, 0, 0), "Shin_L": (-40, 0, 0),
              "Thigh_R": (20, 0, 0), "Shin_R": (-40, 0, 0), "UpperArm_L": (30, 0, -30), "UpperArm_R": (30, 0, 30)},
         {"Pelvis": (0, -0.25, -0.10)}),
        (24, {"Spine": (-30, 0, 0), "Chest": (-20, 0, 0), "Head": (-25, 20, 0), "Thigh_L": (40, 0, 10), "Shin_L": (-60, 0, 0),
              "Thigh_R": (30, 0, -10), "Shin_R": (-50, 0, 0), "UpperArm_L": (60, 0, -50), "UpperArm_R": (60, 0, 50),
              "Cape_01": (-30, 0, 0)},
         {"Pelvis": (0, -0.70, -0.30)}),
    ]
    return clips


def planted_pose(body, stance="ready"):
    """Pair a hero's gesture with planted boots. Each pose sets hips, knees and
    ankles together with the corresponding pelvis height and forward travel.
    """
    if stance == "ready":
        move = (0, -.02, 0)
        legs = leg_pose((17.2, 3.7, -14.5, (3.1, -6.4, -4.3)), (.5, -3.7, -16.2, (-15.3, 6.5, 1.1)))
    elif stance == "lean":
        move = (0, -.04, .04)
        legs = leg_pose((23.1, 4.3, -31.2, (-7.8, -7.5, -2.5)), (2.1, -4.4, -25.5, (-23.1, 6.9, -.4)))
    elif stance == "recoil":
        move = (0, -.042, -.05)
        legs = leg_pose((25.8, 3.9, -23.3, (2.9, -6.8, -4.4)), (12.8, -3.8, -32.8, (-19.8, 6.9, .7)))
    elif stance == "step":
        move = (0, -.064, .08)
        legs = leg_pose((33.3, 4.6, -25.8, (7.9, -7.4, -5)), (3.3, -4.6, -34.6, (-31, 6.7, -1.8)))
    elif stance == "brace":
        move = (0, -.086, .015)
        legs = leg_pose((39.5, 4.7, -49.2, (-9.4, -8.5, -2.2)), (14.1, -4.8, -50.1, (-35.8, 7, -2.5)))
    else:
        raise ValueError(f"Unknown footwork: {stance}")
    return {**body, **legs}, {"Pelvis": move}


def fitted_animation_keys(style="one_hand", guard=None):
    """Apply boot and knee angles for the fitted humanoid proportions to the shared clips.

    Keep the same foot support through the idle breath, swap the supporting foot halfway
    through Run and lift the leading boot into the slash. A custom grip can supply a
    function of the breathing phase returning a dictionary of rotations.
    """
    clips = default_animation_keys(style)
    stance, _ = planted_pose({})
    breath = leg_pose((22, 3.8, -23.4, (-1.1, -6.8, -3.8)), (4.7, -3.8, -24.5, (-19.5, 6.7, 0.6)))
    stride = leg_pose((49, 1.4, -40.1, (1.1, -4.8, -6.8)), (7.1, -1.9, -74.5, (-26.4, 4, -3.6)))
    passing = leg_pose((22, 0.7, -44.5, (-22.4, -5.4, -2.9)), (49.7, -1.5, -103.5, (-15.8, 6.5, -2.4)))
    windup = leg_pose((37, 4.6, -40.2, (-0.9, -8.1, -3.4)), (3.9, -3.8, -25.4, (-21.2, 6.6, 0.3)))
    lunge = leg_pose((29, 5.2, -16.5, (13, -7.4, -5.6)), (1.4, -4.1, -30.6, (-29, 6.5, -1.1)))

    if style == "caster":
        # A shorter stride keeps the passing boot inside a floor-length robe.
        stride = leg_pose((40.6, -.2, -43.3, (-8.5, -4.2, -6.1)), (21.3, .2, -73.7, (-19.4, 5.3, .1)))
        passing = leg_pose((24.1, -.4, -43.8, (-19.5, -4.7, -4.2)), (42.5, .3, -94, (-25.5, 6.1, -.1)))

    def mirror(angles):
        return {bone[:-1] + ('R' if bone.endswith('L') else 'L'): (x, -y, -z)
                for bone, (x, y, z) in angles.items()}

    for name, poses in (("Idle", (stance, breath, stance)),
                        ("Run", (stride, passing, mirror(stride), mirror(passing), stride)),
                        ("Attack_Slash", (stance, windup, lunge, lunge, stance))):
        for (_, body, _), pose in zip(clips[name], poses, strict=True):
            body.update(pose)
    if guard:
        for frame, pose, _ in clips["Idle"]:
            pose.update(guard(1 if frame == 30 else 0))
    rest = clips["Idle"][0][1:]
    for clip in ("Attack_Slash", "Attack_Cast", "Hit", "Death"):
        if clip in clips:
            keys = clips[clip]
            keys[0] = (1, *rest)
            if clip != "Death":
                keys[-1] = (keys[-1][0], *rest)
    # Keep weapons outside the hips on impact. The fall ends on the right knee.
    arms = guard(0) if guard else {}
    clips["Hit"][1] = (5, *planted_pose({
        **arms, "Spine": (-12, 6, 0), "Chest": (-10, 4, 0), "Head": (-14, -8, 0),
        "Cape_01": (6, 0, 0),
    }, "recoil"))
    clips["Death"][1:] = [
        (10, {
            **arms,
            **leg_pose((50.3, 4.7, -50.7, (0, -8.6, -3.9)), (16.3, -4.5, -62.2, (-29.8, 6.3, -3.7))),
            "Spine": (-1, 1, 0), "Chest": (-4, 2, 0), "Head": (-16, -6, 0),
            "Cape_01": (-15, 0, 0), "Cape_02": (-9, 0, 0), "Cape_03": (-4, 0, 0),
        }, {"Pelvis": (0, -.096, .047)}),
        (24, {
            **arms,
            **leg_pose((87.9, 11.3, -81.5, (7.1, -15.7, -2.4)), (12.8, -13.3, -112.6, (-30.9, -6.4, -14.9))),
            "Spine": (17, 3, 0), "Chest": (13, 5, 0), "Head": (26, 8, 0),
            "Cape_01": (15, -6, 0), "Cape_02": (-4, 0, 0), "Cape_03": (-30, 0, 0),
        }, {"Pelvis": (0, -.38, .12)}),
    ]
    return clips


def staff_prop(obj):
    """Seat a +Z shaft across the caster's palm, clear of the sleeve."""
    # Grip the upper end of the leather wrap so the ferrule hovers just above the floor.
    obj.data.transform(Matrix.Translation((0, 0, -.078)))
    return Prop(obj, "Socket_Hand_R", (-.398, -.052, .759), (83, -4, -11))


def staff_guard(breath):
    """Bring the shaft forward of flared sleeves and free the off hand for a spell."""
    return {
        "UpperArm_R": (5 + breath, 12, -8), "Forearm_R": (58, 12, 7), "Hand_R": (12 - breath, 1, -1),
        "UpperArm_L": (13 - 2 * breath, -6, 1), "Forearm_L": (44 + 3 * breath, 0, -3),
        "Hand_L": (5, 0, 0),
    }


def staff_arm(upper, elbow, wrist):
    """Right-handed staff position for a fitted caster."""
    return {"UpperArm_R": upper, "Forearm_R": elbow, "Hand_R": wrist}


def raised_staff(high=False):
    """Hold the staff to the right of the head while channelling a spell."""
    if high:
        return staff_arm((70, 35, -34), (12, 49, 6), (-12, 1, 0))
    return staff_arm((69, 37, -13), (12, 15, 11), (-12, 8, 4))


def _staff_clips(clips):
    # The long shaft clears the floor only if the wrist travels with the elbow.
    advance = staff_arm((41, 3, -7), (63, 6, 9), (0, 5, -4))
    pass_hip = staff_arm((9, 22, -16), (82, 7, 6), (2, 9, 0))
    trailing = staff_arm((-20, 15, -26), (88, 18, 7), (10, 17, -2))
    for (_, body, _), arm in zip(clips["Run"], [advance, pass_hip, trailing, pass_hip, advance], strict=True):
        body.update(arm)
        x = body["UpperArm_L"][0]
        body.update(UpperArm_L=(x, -8, 8), Forearm_L=(45, -9, 0))
    stagger = staff_arm((-4, -4, -24), (57, 16, 3), (-10, 2, 4))
    clips["Hit"][1][1].update(stagger)
    # A robed caster buckles over the staff. Keep the full length of the gown above ground.
    clips["Death"][1:] = [
        (10, *planted_pose({**staff_guard(0), **stagger, "Spine": (-9, 0, 0), "Head": (-15, 0, 0)}, "ready")),
        (24, *planted_pose({
            **staff_arm((2, 25, -23), (91, 13, 7), (11, 14, -3)),
            "Spine": (17, 0, 0), "Chest": (11, 0, 0), "Head": (29, 12, -12),
            "UpperArm_L": (-8, -4, 14), "Forearm_L": (9, 0, 0),
            "Cape_01": (-21, 0, 0), "Cape_02": (-6, 0, 0),
        }, "brace")),
    ]
    backswing = staff_arm((44, -2, -24), (65, 23, 10), (-2, 5, 1))
    press = staff_arm((53, 6, -30), (45, 36, 7), (-2, 5, 1))
    for i, (arm, stance) in enumerate([(stagger, "ready"), (backswing, "lean"), (backswing, "lean")], 1):
        frame, body, _ = clips["Attack_Cast"][i]
        if i == 1:
            body.update(UpperArm_L=(37, -8, 11), Forearm_L=(72, -7, 0))
        else:
            body["UpperArm_L"] = (body["UpperArm_L"][0], -6, 5)
        clips["Attack_Cast"][i] = (frame, *planted_pose({**body, **arm}, stance))
    for i, arm in enumerate([raised_staff(), press, press], 1):
        frame, body, _ = clips["Attack_Slash"][i]
        body.update(arm)
        body.update(UpperArm_L=(26, -6, 14), Forearm_L=(29, 0, 0))


def fitted_animations(P, style="one_hand", guard=None):
    """Record the fitted clips and return the rest pose for signature animations."""
    clips = fitted_animation_keys(style, guard)
    if style == "caster":
        _staff_clips(clips)
    elif style == "archer" and guard:
        # Keep the bow outside the leading knee as the torso changes sides.
        bow = {"UpperArm_L": (35, -20, 18), "Forearm_L": (30, -22, -2), "Hand_L": (19, -14, -6)}
        for _, body, _ in clips["Run"] + clips["Attack_Slash"][1:-1]:
            body.update(bow)
        clips["Death"][1][1].update(bow)
        clips["Death"][2][1].update(UpperArm_L=(45, -22, 21), Forearm_L=(23, -32, -1), Hand_L=(4, -13, 4))
        for i, (frame, pose, _) in enumerate(clips["Attack_Cast"][1:-1], 1):
            clips["Attack_Cast"][i] = (frame, *planted_pose(pose, "lean"))
    elif style == "dual_wield" and guard:
        for _, body, _ in clips["Run"]:
            body.update(UpperArm_L=(body["UpperArm_L"][0], -5, 11), Forearm_L=(30, 0, 6),
                        UpperArm_R=(body["UpperArm_R"][0], 5, -11), Forearm_R=(30, 0, -6))
        for _, body, _ in clips["Attack_Slash"][1:-1]:
            body.update(UpperArm_L=(14, -5, 17), Forearm_L=(23, 3, 6))
        clips["Attack_Slash"][1][1].update(UpperArm_R=(106, 24, -28), Forearm_R=(25, 5, 2), Hand_R=(17, 2, 4))
        clips["Attack_Slash"][3][1].update(UpperArm_R=(59, 6, -19), Forearm_R=(19, 2, -5), Hand_R=(-18, -3, 0))
        for _, _, location in clips["Attack_Slash"][1:-1]:
            x, height, z = location["Pelvis"]
            location["Pelvis"] = (x, height + .004, z)
    for name, keys in clips.items():
        P.keyframes(name, keys)
    return clips["Idle"][0][1:]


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
    radius = studio.get("plinth_radius", .88)
    bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=28, radius1=radius+.07, radius2=radius, depth=0.08,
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


def export_glb(studio_col, glb_out, *, export_extras=False, baked_paint=False):
    restore_gradients = _flatten_gradients_for_gltf()
    bpy.ops.object.select_all(action='DESELECT')
    studio_objs = set(studio_col.objects)
    for obj in bpy.context.scene.objects:
        if obj not in studio_objs:
            obj.select_set(True)
    meshes = [o for o in bpy.context.selected_objects if o.type == 'MESH']
    # glTF ignores parent transforms on skinned meshes. The armature modifier
    # supplies the skin on its own. Keep the editor hierarchy in the .blend.
    parents = {o: o.parent for o in meshes
               if o.parent and o.parent.type == 'ARMATURE' and o.parent.matrix_world.is_identity
               and any(m.type == 'ARMATURE' and m.object == o.parent for m in o.modifiers)}
    try:
        for obj in parents:
            obj.parent = None
        bpy.ops.export_scene.gltf(
            filepath=glb_out, export_format='GLB', use_selection=True, export_yup=True, export_apply=False,
            export_materials='EXPORT', export_animations=True, export_animation_mode='NLA_TRACKS',
            # The source Tint layers and brush UVs are editable in the .blend.
            # A baked diffuse atlas needs only UVs and normals at runtime.
            export_tangents=not baked_paint and any(o.data.uv_layers for o in meshes),
            export_vertex_color='NONE' if baked_paint else 'MATERIAL',
            export_all_vertex_colors=not baked_paint,
            export_def_bones=False, export_extras=export_extras,
        )
    finally:
        for obj, parent in parents.items():
            obj.parent = parent
        restore_gradients()


def count_tris():
    total = 0
    for obj in bpy.context.scene.objects:
        if obj.type == 'MESH':
            obj.data.calc_loop_triangles()
            total += len(obj.data.loop_triangles)
    return total


def _setup_playback(arm_obj, studio):
    """Open the saved source on an editable action with the hero framed in the viewport."""
    action = bpy.data.actions[studio["playback_action"]]
    arm_obj.animation_data.action = action
    if action.slots:
        arm_obj.animation_data.action_slot = action.slots[0]
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end = map(int, action.frame_range)
    scene.frame_set(scene.frame_start)
    scene.render.filepath = "//renders/playback/"
    bpy.ops.object.select_all(action='DESELECT')
    arm_obj.select_set(True)
    bpy.context.view_layer.objects.active = arm_obj
    arm_obj.show_in_front = True
    arm_obj.data.display_type = 'STICK'

    # Select the color map for Workbench's textured view, even on a machine
    # without material-preview shaders. Other maps stay linked to the shader.
    for mat in bpy.data.materials:
        shader = mat.node_tree.nodes.get("Principled BSDF") if mat.node_tree else None
        if shader and shader.inputs["Base Color"].is_linked:
            source = shader.inputs["Base Color"].links[0].from_node
            if source.type == 'TEX_IMAGE':
                mat.node_tree.nodes.active = source
        elif shader:
            mat.diffuse_color = shader.inputs["Base Color"].default_value

    views = studio["views"]
    _, eye, target, lens, _ = next((v for v in views if v[0] == "hero_34"), views[0])
    direction = Vector(target) - Vector(eye)
    scene.camera.location = eye
    scene.camera.rotation_euler = direction.to_track_quat('-Z', 'Y').to_euler()
    scene.camera.data.lens = lens or 50
    for screen in bpy.data.screens:
        if screen.name not in {"Layout", "Animation"}:
            continue
        for area in screen.areas:
            if screen.name == "Animation" and area.type == 'DOPESHEET_EDITOR' and area.ui_type == 'DOPESHEET':
                area.spaces.active.mode = 'ACTION'
                area.spaces.active.dopesheet.show_only_selected = False
            if area.type != 'VIEW_3D':
                continue
            space = area.spaces.active
            space.shading.type = 'SOLID'
            space.shading.light = 'FLAT'
            space.shading.color_type = 'TEXTURE'
            view = space.region_3d
            editing = screen.name == "Animation" and view.view_perspective != 'CAMERA'
            space.overlay.show_overlays = editing
            space.overlay.show_extras = space.overlay.show_relationship_lines = False
            if view.view_perspective == 'CAMERA':
                view.view_camera_zoom = 14
                continue
            view.view_perspective = 'ORTHO'
            view.view_rotation = Vector((0, 1, 0)).to_track_quat('-Z', 'Y') if editing else scene.camera.rotation_euler.to_quaternion()
            view.view_location = Vector(target)
            view.view_distance = direction.length * .72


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
    if built.get("paint_atlas"):
        pack_paint(parts, built["paint_atlas"], bake=not quick)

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
    trails = blade_trails(rig, props, getattr(spec, "BLADE_TRAILS", {}))
    arm_obj = create_armature(getattr(spec, "RIG_NAME", f"Rig_{name}"), rig)
    bind_parts(arm_obj, parts, skin, scale)
    attach_props(arm_obj, props)

    animate = getattr(spec, "animate", None) or (lambda P: default_animations(P, getattr(spec, "ANIM_STYLE", "one_hand")))
    run_animations(arm_obj, animate, scale)
    if built.get("groups"):
        group_skin(parts, built["groups"])
    # Contact and recovery are animation cues. The server owns combat timing.
    for field in ("IMPACT_SECONDS", "LOCOMOTION_AFTER_SECONDS"):
        cues = getattr(spec, field, {})
        for clip, seconds in cues.items():
            action = bpy.data.actions.get(clip)
            if action is None or not 0 < seconds < action.frame_range[1] / bpy.context.scene.render.fps:
                raise ValueError(f"Invalid {field} cue for {clip}: {seconds}")
        if cues:
            arm_obj[field.lower()] = cues
    if trails:
        for clip, trail in trails.items():
            if not 0 <= trail["start"] < spec.IMPACT_SECONDS[clip] < trail["end"] <= (
                    bpy.data.actions[clip].frame_range[1] / bpy.context.scene.render.fps):
                raise ValueError(f"Blade trail must span the hit within {clip}")
        arm_obj["blade_trails"] = trails
    projectile = getattr(spec, "PROJECTILE", {})
    if projectile:
        if projectile.get("socket") not in arm_obj.data.bones:
            raise ValueError(f"Unknown projectile socket: {projectile}")
        if "mesh" in projectile and projectile["mesh"] not in parts:
            raise ValueError(f"Unknown projectile mesh: {projectile}")
        arm_obj["projectile"] = projectile
    run_under_actions = getattr(spec, "RUN_UNDER_ACTIONS", {})
    if run_under_actions:
        if bpy.data.actions.get("Run") is None:
            raise ValueError("Layered actions require a Run clip")
        arm_obj["run_under_actions"] = {**run_under_actions, "scale": scale}
    print(f"[{tag}] Total character + gear triangles: {count_tris()}")

    studio_col, paths = setup_studio_and_render(arm_obj, studio, renders_dir, prefix, quick=quick)
    if quick:
        print(f"[{tag}] QUICK preview: {paths[0]}  ({time.time() - t0:.1f}s)")
        return
    stitch_composite(paths, preview_out)
    export_glb(studio_col, glb_out, export_extras=bool(arm_obj.keys()), baked_paint=bool(built.get("paint_atlas")))
    if studio.get("playback_action"):
        _setup_playback(arm_obj, studio)
    bpy.ops.wm.save_as_mainfile(filepath=blend_out)
    print(f"[{tag}] Saved .blend: {blend_out}")
    print(f"[{tag}] Exported .glb: {glb_out}")
    print(f"[{tag}] Rendered preview: {preview_out}  ({time.time() - t0:.1f}s)")
