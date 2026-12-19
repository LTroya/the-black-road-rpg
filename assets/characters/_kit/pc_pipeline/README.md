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
- Check the split images before generating geometry. For a right-facing profile, rename the
  split `left.png` to `right.png` in the temporary views directory and run `gen3d.py` directly.
  The Spartan reference has a right-facing profile and the automatic split clips its sword tip.
- **No weapons in hand.** Weapons fused to the body bend with the arm and can't be swapped.
  Generate weapons as separate props and attach them to `Socket_Hand_R/L` (see `Prop` in brkit).
- Arms slightly away from the body (A-pose) gives cleaner skin weights than arms touching the torso.

**Check a build**
```bash
python3 assets/characters/_kit/glb_check.py client-godot/assets/models/characters/rig_<name>.glb   # animations really move?
blender -b <name>.blend --python assets/characters/_kit/pose_sheet.py -- /tmp/poses.png Run:13 Attack_Slash:14 Death:24
```

## Optional Direct3D-V3 refinement on the gaming PC

Start `D:\AI\BlackRoad3D\Launch.cmd` and open `06-Spartan-512.json` in ComfyUI.
The isolated installation has its own README and the gated DINOv3 image encoder. Its
[PixelArtistry 06 workflow](https://github.com/pixelartistry/PixelArtistry-Direct3D-V3/blob/d67fb1b7c4e59c46968ae32d13131fe2d48662e8/workflows/PixelArtistry_Direct3D_06_Your_Mesh.json)
uses a mesh and a matching transparent front view. Save a separate copy for new characters.

The Spartan test used the painted 40,000-triangle GLB and its front view. Both the 512 and
1024 stages ran on the RTX 5070 Ti with 8 steps, seed 1234 and a 75,000-token limit.
Start at 512 for a quick look at the silhouette. The results are normalized, static,
untextured sculpts. Check the mesh for open edges, restore scale, simplify and reproject
the paint before rigging. Keep generated sculpts and model weights outside the project.

Check the actual poses in addition to channel motion. In the first Spartan test the rig
assigned some sword-tip vertices to the foot. A higher triangle count preserved the error.
Build removable gear as separate parts with the shared kit.
