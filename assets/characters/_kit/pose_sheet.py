"""Render a strip of animation poses from a built .blend to eyeball skinning.
  blender -b <file.blend> --python pose_sheet.py -- <out.png> Action:frame [Action:frame ...]"""
import os, sys, math
import bpy
from mathutils import Vector
argv = sys.argv[sys.argv.index("--") + 1:]
out, shots = argv[0], argv[1:]
scene = bpy.context.scene
scene.render.resolution_x = scene.render.resolution_y = 512
arm = next(o for o in scene.objects if o.type == 'ARMATURE')
cam = scene.camera
cam.location = Vector((-2.3, -3.0, 1.38))
cam.rotation_euler = (Vector((0, 0, 1.0)) - cam.location).to_track_quat('-Z', 'Y').to_euler()
cam.data.lens_unit = 'MILLIMETERS'; cam.data.lens = 50
paths = []
for i, s in enumerate(shots):
    act, fr = s.split(":")
    for t in arm.animation_data.nla_tracks:
        t.mute = True
    arm.animation_data.action = bpy.data.actions[act]
    if hasattr(arm.animation_data, "action_slot") and bpy.data.actions[act].slots:
        arm.animation_data.action_slot = bpy.data.actions[act].slots[0]
    scene.frame_set(int(fr))
    p = os.path.join(os.path.dirname(out), f"_pose_{i}.png")
    scene.render.filepath = p
    bpy.ops.render.render(write_still=True)
    paths.append(p)
import numpy as np
imgs = [bpy.data.images.load(p) for p in paths]
w, h = imgs[0].size
arr = np.zeros((h, w * len(imgs), 4), dtype=np.float32)
for i, im in enumerate(imgs):
    a = np.empty(w * h * 4, dtype=np.float32); im.pixels.foreach_get(a)
    arr[:, i * w:(i + 1) * w] = a.reshape((h, w, 4))
arr[..., 3] = 1
comp = bpy.data.images.new("strip", w * len(imgs), h, alpha=False)
comp.pixels.foreach_set(arr.ravel()); comp.filepath_raw = out; comp.file_format = 'PNG'; comp.save()
print("[pose_sheet]", out)
