# Characters — shared Blender kit

**Do not write a new 1,200-line `build_<name>.py` per character.** Everything common
(mesh helpers, materials, the shared 26-bone rig, skinning, NLA animations, studio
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

```bash
cp -r assets/characters/_template assets/characters/<name>   # then set NAME = "<name>"
# iterate on shapes: one 512px front render, ~4 s
blender -b --factory-startup --python assets/characters/_kit/build.py -- <name> --quick
# final: 4 views + <name>_3d_preview.png + <name>.blend + client-godot/.../rig_<name>.glb, ~20 s
blender -b --factory-startup --python assets/characters/_kit/build.py -- <name>
# sandbox run that touches nothing in the repo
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
| `SKIN` | no | torso / cape weight-band heights if proportions change a lot |
| `STUDIO` | no | lights, views, world strength, resolution |
| `SCALE` | no | uniform size multiplier (meshes, rig, skin bands, props, animation offsets, cameras): variants / elites |
| `RENDER_PREFIX`, `LOG_TAG`, `RIG_NAME` | no | naming |

Roles: `torso`, `cape` (blended weights), and rigid `head`, `neck`, `chest`, `spine`, `pelvis`,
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
Animation: `P.keyframes(name, [(frame, {bone: (rx, ry, rz)}, {bone: (x, y, z)}), ...])`
or the imperative `P.set_rot / P.set_loc / P.key_all / P.push_action`.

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
All six heroes (`spartan_warlord`, `assassin`, `cleric`, `magician`, `ranger`, `hexweaver`) are built only through the
kit. The Ranger holds its bow (modelled along ±Y, string on +Z) in the left hand; the Hexweaver is a `caster` with a crook staff. The Spartan and Assassin were ported from their original standalone scripts (since removed)
with identical geometry; use any of them as a reference `character.py`.
