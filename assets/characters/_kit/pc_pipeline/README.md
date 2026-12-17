## AI pipeline: turnaround image -> game character (~3 min)

The fastest path. Runs the 3D generation on the gaming PC (RTX 5070 Ti, Hunyuan3D-2mv +
Hunyuan3D-Paint, installed at `D:\AI\Hunyuan3D2`) and the rigging here with Blender.

```bash
# on the PC (Git Bash)
bash /d/AI/Hunyuan3D2/pipeline/make_character.sh <name> <turnaround.jpg> [--anim-style dual_wield] [--tris 8000]
bash /d/AI/Hunyuan3D2/pipeline/make_character.sh <name> <turnaround.jpg> --test   # sandbox: /tmp/ai-<name>
```

1. `split_turnaround.py` cuts the sheet into front / left-facing side / back views (rembg, shared scale).
2. `gen3d.py`: Hunyuan3D-2mv shape (~80 s, 5.5 GB VRAM) + Hunyuan3D-Paint texture (~40 s).
3. `_kit/ai_import.py` (server Blender, ~20 s): normalize to 1.86 m facing -Y, decimate to `--tris`,
   fit the shared rig, bone-heat skin on a voxel proxy, default animations, renders, `.glb` export.

It refuses to overwrite an existing `assets/characters/<name>/`. Sources and views are kept in
`<name>/ai_source/`. Copies of the PC scripts live in `_kit/pc_pipeline/`.

**Turnaround rules for best results**
- Same scale in every view, character standing on the same ground line, plain background.
- Order: front | side facing image-left | back | (optional 3/4, ignored).
- **No weapons in hand.** Weapons fused to the body bend with the arm and can't be swapped.
  Generate weapons as separate props and attach them to `Socket_Hand_R/L` (see `Prop` in brkit).
- Arms slightly away from the body (A-pose) gives cleaner skin weights than arms touching the torso.

**Check a build**
```bash
python3 assets/characters/_kit/glb_check.py client-godot/assets/models/characters/rig_<name>.glb   # animations really move?
blender -b <name>.blend --python assets/characters/_kit/pose_sheet.py -- /tmp/poses.png Run:13 Attack_Slash:14 Death:24
```

## Known issue in the hand-written scripts

`build_spartan_warlord.py` / `build_assassin.py` call `bpy.context.scene.frame_set(frame)` inside
`key_all()` before inserting keys. That re-evaluates the action being built, so every keyframe gets the
first key's values: the exported `rig_spartan_warlord.glb` and `rig_assassin.glb` animations are static
(`glb_check.py` reports 0 moving channels). Removing that one line fixes it. The shared kit already has the fix (commit cc2774b ported both characters to character.py).
