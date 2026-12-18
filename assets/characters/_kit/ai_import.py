"""
AI mesh -> game-ready rigged character, using the shared kit rig/animations/studio/export.

  blender -b --factory-startup --python assets/characters/_kit/ai_import.py -- <name> <mesh.glb>
        [--tris 8000] [--height 1.86] [--turn 0] [--anim-style one_hand] [--quick] [--out DIR]

Steps: import GLB -> join -> face the -Y axis (rotate with --turn degrees if needed) ->
scale to --height, feet on z=0 -> decimate to --tris -> fit the shared rig to the mesh ->
skin weights (bone heat on a voxel-remeshed proxy, transferred back) -> default animations ->
kit studio renders + 2x2 preview -> .blend + client-godot rig_<name>.glb
"""

import math
import os
import sys
import time

KIT_DIR = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, KIT_DIR)

import bpy  # noqa: E402
import bmesh  # noqa: E402
from mathutils import Vector, Matrix  # noqa: E402

import brkit  # noqa: E402


def arg(argv, name, default):
    return type(default)(argv[argv.index(name) + 1]) if name in argv else default


def import_and_join(path):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    meshes = [o for o in bpy.data.objects if o not in before and o.type == 'MESH']
    for o in bpy.data.objects:
        if o not in before and o.type != 'MESH':
            bpy.data.objects.remove(o, do_unlink=True)
    bpy.ops.object.select_all(action='DESELECT')
    for o in meshes:
        o.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    if len(meshes) > 1:
        bpy.ops.object.join()
    obj = bpy.context.view_layer.objects.active
    obj.parent = None
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    obj.name = "Mesh_Body"
    return obj


def normalize(obj, height, turn_deg):
    if turn_deg:
        obj.rotation_euler = (0.0, 0.0, math.radians(turn_deg))
        bpy.ops.object.transform_apply(rotation=True)
    vs = [v.co for v in obj.data.vertices]
    mn = Vector((min(v.x for v in vs), min(v.y for v in vs), min(v.z for v in vs)))
    mx = Vector((max(v.x for v in vs), max(v.y for v in vs), max(v.z for v in vs)))
    s = height / (mx.z - mn.z)
    # Center on the torso column (median of mid-height verts) rather than the bbox, so a sword or
    # shield sticking out to one side does not shift the body off the origin.
    mid = [v for v in vs if mn.z + 0.45 * (mx.z - mn.z) < v.z < mn.z + 0.7 * (mx.z - mn.z)]
    cx = sorted(v.x for v in mid)[len(mid) // 2]
    cy = sorted(v.y for v in mid)[len(mid) // 2]
    obj.data.transform(Matrix.Scale(s, 4) @ Matrix.Translation((-cx, -cy, -mn.z)))
    obj.data.update()


def decimate(obj, tris):
    obj.data.calc_loop_triangles()
    cur = len(obj.data.loop_triangles)
    if cur > tris:
        mod = obj.modifiers.new("Decimate", 'DECIMATE')
        mod.ratio = tris / cur
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.modifier_apply(modifier=mod.name)
    obj.data.calc_loop_triangles()
    return cur, len(obj.data.loop_triangles)


def fitted_rig(obj, height):
    """Scale the shared rig to the mesh height and stretch shoulders/hips to the mesh width."""
    rig = brkit.default_rig()
    k = height / 1.86
    vs = [v.co for v in obj.data.vertices]
    # Body half-width at chest height (ignore far outliers like weapons with a percentile).
    chest = sorted(abs(v.x) for v in vs if 1.25 * k < v.z < 1.40 * k)
    hips = sorted(abs(v.x) for v in vs if 0.80 * k < v.z < 0.95 * k)
    chest_w = chest[int(len(chest) * 0.90)] if chest else 0.25 * k
    hip_w = hips[int(len(hips) * 0.85)] if hips else 0.17 * k
    kx_arm = max(0.75, min(1.4, chest_w / (0.27 * k)))
    kx_leg = max(0.75, min(1.4, hip_w / (0.19 * k)))
    out = {}
    for name, (h, t, parent, connect, align) in rig.items():
        kx = kx_arm if any(p in name for p in ("Clavicle", "Arm", "Hand", "Forearm")) else (
            kx_leg if any(p in name for p in ("Thigh", "Shin", "Foot")) else 1.0)
        f = lambda p: (p[0] * k * kx, p[1] * k, p[2] * k)  # noqa: E731
        out[name] = (f(h), f(t), parent, connect, align)
    print(f"[ai_import] rig fit: height x{k:.2f}, arms x{kx_arm:.2f}, legs x{kx_leg:.2f}")
    return out


DEFORM = [n for n in brkit._BONE_ORDER if not n.startswith("Socket") and n != "Root"]


def skin(obj, arm_obj, voxel=0.02):
    """Bone-heat weights on a watertight voxel proxy, transferred to the real mesh."""
    bpy.ops.object.select_all(action='DESELECT')
    proxy = obj.copy()
    proxy.data = obj.data.copy()
    proxy.name = "SkinProxy"
    bpy.context.scene.collection.objects.link(proxy)
    rm = proxy.modifiers.new("Remesh", 'REMESH')
    rm.mode = 'VOXEL'
    rm.voxel_size = voxel
    bpy.context.view_layer.objects.active = proxy
    bpy.ops.object.modifier_apply(modifier=rm.name)

    # Only deform bones take part in auto weights.
    for b in arm_obj.data.bones:
        b.use_deform = b.name in DEFORM
    proxy.select_set(True)
    arm_obj.select_set(True)
    bpy.context.view_layer.objects.active = arm_obj
    bpy.ops.object.parent_set(type='ARMATURE_AUTO')
    ok = len(proxy.vertex_groups) > 0 and any(
        g.weight > 0 for v in proxy.data.vertices[:200] for g in v.groups)
    if not ok:
        print("[ai_import] bone heat failed, falling back to envelope weights")
        proxy.parent = None
        proxy.select_set(True)
        arm_obj.select_set(True)
        bpy.context.view_layer.objects.active = arm_obj
        bpy.ops.object.parent_set(type='ARMATURE_ENVELOPE')

    for name in DEFORM:
        if name not in obj.vertex_groups:
            obj.vertex_groups.new(name=name)
    dt = obj.modifiers.new("WeightXfer", 'DATA_TRANSFER')
    dt.object = proxy
    dt.use_vert_data = True
    dt.data_types_verts = {'VGROUP_WEIGHTS'}
    dt.vert_mapping = 'POLYINTERP_NEAREST'
    dt.layers_vgroup_select_src = 'ALL'
    dt.layers_vgroup_select_dst = 'NAME'
    bpy.ops.object.select_all(action='DESELECT')
    bpy.context.view_layer.objects.active = obj
    obj.select_set(True)
    bpy.ops.object.modifier_apply(modifier=dt.name)
    bpy.data.objects.remove(proxy, do_unlink=True)

    obj.parent = arm_obj
    mod = obj.modifiers.new("Armature", 'ARMATURE')
    mod.object = arm_obj
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.vertex_group_limit_total(group_select_mode='ALL', limit=4)
    bpy.ops.object.vertex_group_normalize_all(lock_active=False)
    for b in arm_obj.data.bones:
        b.use_deform = True


def main():
    argv = sys.argv[sys.argv.index("--") + 1:]
    name, src = argv[0], os.path.abspath(argv[1])
    height = arg(argv, "--height", 1.86)
    out_dir = os.path.abspath(argv[argv.index("--out") + 1]) if "--out" in argv else None
    quick = "--quick" in argv
    t0 = time.time()

    char_dir = os.path.join(brkit.CHARACTERS_DIR, name)
    base = out_dir or char_dir
    renders_dir = os.path.join(base, "renders")
    glb_out = os.path.join(out_dir, f"rig_{name}.glb") if out_dir else os.path.join(brkit.GODOT_CHAR_DIR, f"rig_{name}.glb")
    os.makedirs(renders_dir, exist_ok=True)
    os.makedirs(os.path.dirname(glb_out), exist_ok=True)

    brkit.clear_scene()
    obj = import_and_join(src)
    normalize(obj, height, arg(argv, "--turn", 0.0))
    before, after = decimate(obj, arg(argv, "--tris", 8000))
    print(f"[ai_import] tris {before} -> {after}")
    brkit.set_auto_smooth(obj, 50.0)

    arm_obj = brkit.create_armature(f"Rig_{name}", fitted_rig(obj, height))
    skin(obj, arm_obj)
    brkit.run_animations(arm_obj, lambda P: brkit.default_animations(P, arg(argv, "--anim-style", "one_hand")))

    studio = dict(brkit.DEFAULT_STUDIO)
    studio_col, paths = brkit.setup_studio_and_render(arm_obj, studio, renders_dir, name, quick=quick)
    if quick:
        print(f"[ai_import] QUICK: {paths[0]} ({time.time() - t0:.0f}s)")
        return
    brkit.stitch_composite(paths, os.path.join(base, f"{name}_3d_preview.png"))
    brkit.export_glb(studio_col, glb_out)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(base, f"{name}.blend"))
    print(f"[ai_import] done in {time.time() - t0:.0f}s -> {glb_out}")


main()
