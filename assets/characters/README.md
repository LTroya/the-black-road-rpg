# Characters — shared Blender kit

**Do not write a new 1,200-line `build_<name>.py` per character.** Everything common
(mesh helpers, materials, the shared 27-bone rig including sockets, skinning, NLA animations, studio
renders, 2x2 preview sheet, `.blend` save, Godot `.glb` export) lives in
`_kit/brkit.py`. A character is one `character.py` with only what makes it unique.

```
assets/characters/
  _kit/brkit.py          shared pipeline (edit here once, every character benefits)
  _kit/build.py          CLI entry point
  _template/             copy this to start a new character
  <name>/character.py    palette + unique geometry + sockets (+ optional signature anims)
  <name>/refs/           reference images
```

## Workflow

**Current hero builds.** The refreshed Spartan Warlord has an approved Blender source,
preview sheet and game GLB. The Assassin, Cleric, Warlock, Magician and Ranger have
new `character.py` designs under review. Their checked-in Blender files, renders and
game models still show the previous designs. Use a temporary output directory for
shape review so those files stay intact.

```bash
cp -r assets/characters/_template assets/characters/<name>   # then set NAME = "<name>"
# One 512px review image in a temporary directory
blender -b --factory-startup --python-exit-code 1 --python assets/characters/_kit/build.py -- ranger --quick --out /tmp/black-road-ranger
# After shape approval, build the four views, preview sheet, Blender file and game GLB
blender -b --factory-startup --python assets/characters/_kit/build.py -- <name>
# Use --out to stage an approved build outside the repo
blender -b --factory-startup --python assets/characters/_kit/build.py -- <name> --out /tmp/<name>
```

## `character.py` contract

| Name | Required | What |
|---|---|---|
| `NAME` | yes | folder name; output is `rig_<NAME>.glb` |
| `materials(kit) -> dict` | yes | palette, `{key: material}` |
| `build(kit, mats) -> {"parts": {...}, "props": [...]}` | yes | `parts = {key: (mesh_obj, role)}`, `props = [Prop(obj, socket, loc, rot_deg)]` |
| `animate(P)` | no | custom actions; default = `default_animations(P, ANIM_STYLE)` → Idle, Run, Attack_Slash, Hit, Death (+ Attack_Cast for `caster`) |
| `ANIM_STYLE` | no | `one_hand` / `dual_wield` / `two_hand` / `caster` / `archer` (bow in the left hand: ready Idle + an `Attack_Cast` draw-and-loose; `archer_draw_pose` builds custom shots) |
| `RIG` | no | per-bone overrides `{bone: (head, tail, parent, connect, align_roll)}` (proportions, sockets, asymmetric cape chain) |
| `LOCOMOTION_AFTER_SECONDS` | no | Map a clip name to the earliest point when movement can blend its recovery into a run. The kit writes this to the armature's glTF `extras.locomotion_after_seconds`. Clips without a cue play to completion. |
| `SKIN` | no | torso, cape and skirt weight bands for custom proportions |
| `STUDIO` | no | lights, views, world strength, resolution |
| `SCALE` | no | uniform size multiplier (meshes, rig, skin bands, props, animation offsets, cameras): variants / elites |
| `RENDER_PREFIX`, `LOG_TAG`, `RIG_NAME` | no | naming |

Roles include `torso`, `cape` and `skirt` with blended weights, plus rigid `head`, `neck`, `chest`, `spine`, `pelvis`,
`upperarm_l/r`, `forearm_l/r`, `hand_l/r`, `thigh_l/r`, `shin_l/r`, `foot_l/r`, or `bone:<BoneName>`.

Kit building blocks: `add_loft`, `ellipse_ring`, `add_strap_segment`, `add_polyline_trim`,
`cloth_panel` (capes/tabards/loincloths with torn hems), `basic_torso`, `basic_limbs`,
`basic_head`, `make_material`, `make_gradient_cloth_material`, `mirror_sides`.
Creatures / organic: `add_rock` (faceted boulder, or smooth pebble with `box=0, subdiv=2`), `rock_face_distance`
(where to put decals on a rock), `add_leaf` (leaves / petals, `face_normal` lays them flat), `scatter_moss`,
`scatter_leaves`, `add_glow_line` (runes, glowing cracks, seams that never twist), `faces_of`.
Constructs / ruins: `add_orb` (glowing cores), `add_spike` (shards, horns, coral), `add_column`
(stacked lofted pillars and limbs), `add_ring_trim` (bands and partial arcs around a lofted body).
Bind a material once with `functools.partial(add_orb, mat=CORE)` instead of re-passing it.

### Painted armor and cloth

`spartan_warlord/character.py` uses `banded_loft` to color the strips between rings and
`raised_plate` for beveled cheek guards, armor and shield details. Use `palette_material` to
share one surface finish across many colors. Pass `build_palette_mesh` a mapping from
face indices to `(material, linear_rgb)` pairs. The second value can also be a function
of a vertex's local position, as on the cape. The kit stores the result on face corners
and exports it as glTF `COLOR_0`. Check the imported colors with the target engine's
lighting, especially when a mesh uses only one surface.

`hero_palette` creates shared cloth and metal finishes with optional emissive accents.
Use `color_fade` to tint a finish by height. Start with `add_profile` for elliptical
sections, `add_tube` for curved shafts, `add_facet` for ridges and `add_hood` for a
recessed face. `cloth_panel` returns the back surface grid, so `add_embroidery` can
place a motif along its folds without adding another material or a texture.

Pair `fitted_limbs(long_skirt=True)` with `add_pleated_skirt` and the `skirt` role
for robes. The waist follows the pelvis, the knees lift the front and the shins
carry the back of the hem. Check the stride from both sides and from above.

### Poses and equipment

Use `P.keyframes(name, [(frame, {bone: (rx, ry, rz)}, {bone: (x, y, z)}), ...])`
or the imperative `P.set_rot / P.set_loc / P.key_all / P.push_action`.
For custom equipment, `default_animation_keys(style)` gives a fresh copy of the kit's
clip data. Use `leg_pose` for a pair of hip, knee and ankle rotations. The Spartan uses
these to plant its feet, keep the shield clear and start and end attacks in its guard.
Keep equipment rigid on the hand sockets and check both the wind-up and impact.

`fitted_animation_keys` retains the shared clip timing and adapts the stance to the
fitted boots. Use `fitted_animations` to record those clips and obtain the rest pose
for signature actions. `planted_pose` pairs upper-body poses with footwork. Casters
use `staff_prop` and `staff_guard` together to keep the shaft clear of the sleeve.

Conventions: faces -Y, +Z up, Right = -X, Left = +X, meters.
Pose rotations: +X tilts a bone toward the front on EVERY bone (forearm +X bends the elbow,
shin -X folds the knee, cape -X flares back). Pelvis location is bone-local `(x, up, forward)`.
Hand-held weapons: model the blade along -Y with the grip at the origin and attach it at the hand
socket with rotation ~`(0, 0, ±8)`. The blade then leaves the fist forward instead of running up
the forearm, and the kit's `Attack_Slash` (an overhead chop whose impact lands at frame 8, since the
client starts it when the damage event arrives) aims it at the target. Staffs are modelled along +Z;
casters' `Attack_Cast` levels them at the target and the client adds the bolt.
Check that actions really move: a character's `.blend` should have animated channels in every action. All characters share bone
names, so Godot can reuse animations and attach items to `Socket_Hand_R/L`, `Socket_Back`, `Socket_Head`.

## Variants (elites)

A variant is a folder whose `character.py` loads the base one and changes only what differs:
`grovekin_elite/character.py` reuses `grovekin`'s `build` / `animate` / `RIG`, sets `SCALE = 1.2` and picks
another palette. Keep palettes as data (`PALETTES` dict) in the base character so variants stay ~20 lines.

## Reference

Monsters: `grovekin` (+ `grovekin_elite`) is the chibi common mob of the first biome, `mossback_golem` its boss.
Cinderwood: `cinderling` (reuses `grovekin`'s chibi rig and animations with its own geometry), `ashwing_harpy`
(+ `ashwing_broodmother`; wings are feathers on the arm parts) and the boss `cinder_phoenix` (custom `RIG`, wings on the
chest, tail on the Cape chain).
Sunken Temple: `drowned_votary` (+ `abyssal_votary`, a 1.2x variant with its own palette) and its boss
`echo_warden` (a bell-bodied construct with a custom `RIG`). Titan: `shattered_colossus` and `colossus_shardling`.
All six heroes (`spartan_warlord`, `assassin`, `cleric`, `magician`, `ranger`, `warlock`) are built only through the
kit. The Ranger holds its bow (modelled along ±Y, string on +Z) in the left hand. The Warlock
is a `caster` with a crook staff. The Spartan's shield attaches to the left forearm and its
blade attaches to the right hand. The shield emblem repeats on the back of the cape.
