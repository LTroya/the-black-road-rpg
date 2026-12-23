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
  <name>/refs/           reference images, optional textured bind mesh and motion samples
```

## Workflow

Start with a [compatible character](#reuse-by-body-and-weapon). In the concept
notes, name the donor, what can be reused and what the new silhouette or move
requires. Try a local change before commissioning another mesh, rig or action.
Keep approved inputs locally so Blender and Godot can run offline.

**Playable pairs.** Each hero and evolution has a separate textured Tripo mesh.
Both forms share action timing and impact cues. Each has idle, run, hit,
death and four class abilities. The Spartan and Assassin add three melee
basics for eleven clips per form. The four ranged classes add a projectile
release and an alternate melee action for ten clips per form.
The [animation index](ANIMATIONS.md) links to every move.

| Base folder | Hero | Evolution | Rig details |
|---|---|---|---|
| `spartan_warlord` | Spartan Warrior | Spartan Warlord | Sword, shield, crest and cape. The lion moves with the collarbone. |
| `cleric` | Dawn Cleric | Sun Hierophant | Staff, light over the free hand, pendant sleeves and robe hem |
| `magician` | Glacier Seer | Starfall Archmage | Left-hand staff, floating star and rotating armillary ring |
| `ranger` | Trail Trapper | Golden Harrier | Bending bow limbs, nock, string and arrow |
| `assassin` | Jackal | Jackal Prince | Two independent daggers, ponytail and trailing cloth |
| `warlock` | Blight Keeper | Briar King | Staff, beard, layered mantle and opening bloom |

Append `_evolution` to the base folder name to build the second form. For
example, build `ranger` and `ranger_evolution` after changing the draw. Press
**V** in the playground to compare them during the same action.

```bash
cp -r assets/characters/_template assets/characters/<name>   # then set NAME = "<name>"
# One 512px review image in a temporary directory
blender -b --factory-startup --python-exit-code 1 --python assets/characters/_kit/build.py -- ranger --quick --out /tmp/black-road-ranger
# After shape approval, build the four views, preview sheet, Blender file and game GLB
blender -b --factory-startup --python assets/characters/_kit/build.py -- <name>
# Use --out to stage an approved build outside the repo
blender -b --factory-startup --python assets/characters/_kit/build.py -- <name> --out /tmp/<name>
```

## Hero animation previews

Open [Heroes](https://blackroad.brokenbutfine.xyz/heroes) and select **Animations**
below the character, or use the play button beside a skill. Both **Hero** and
**Evolution** have playable 3D models. The boss illustrations remain concepts.
Previewing a clip uses WebGL 2 and opens no combat session.

- Pick a movement, reaction or attack. **Q**, **W**, **E** and **R** select the
  active skills. The address bar follows the selected form and clip, so you
  can send someone the [Jackal Prince’s left cut](https://blackroad.brokenbutfine.xyz/heroes?class=assassin&form=evolution&animation=Attack_Offhand)
  or the [Dawn Cleric’s Rebirth](https://blackroad.brokenbutfine.xyz/heroes?class=cleric&animation=Rebirth).
- Drag the model to turn it, or focus the model and use the left and right
  arrow keys. **Studio** resets the view. **Playground · 44°** raises the camera.
  Press **V** to compare the other form at the same point in the motion.
- Use **Play**, **Pause**, **Replay** and the speed menu. Drag the timeline
  to pause or focus it and step one frame with the arrow keys. **Contact**,
  **Release** and **Skill cue** jump to the model’s authored pose. Death holds
  its final pose. With reduced motion enabled, clips start paused.
- Switch **VFX** off and on at the same frame. The gallery follows the
  exported sockets for blades and ranged releases. Skill previews use the
  [shared spell art](../vfx/README.md), a short demonstration range and
  sample recipients. Step a few frames beyond the cue to see the full burst.
- Use the [combat playground](../../client-godot/README.md#combat-playground)
  for moving targets, attack cadence, transitions into running, persistent
  status effects, actual areas, combat numbers and server timing.

### Refresh the gallery

After exporting either form, check the pair from the repository root.
`scripts/bake-hero-animations.py` reads the GLB animation tracks and timing
metadata, the [art catalog](../../crates/control-plane/resources/images/codex/catalog.json)
and the class and ability registries. It writes the [clip index](ANIMATIONS.md)
and the [Vite model imports](../../crates/control-plane/resources/js/codex/rigs.generated.ts).
For a new class, give each weapon clip a name and viewing note under `attacks`
in play order. Keep each skill clip’s lowercase name equal to the suffix of
its ability ID. A change to a spell's display name does not require renaming
the source action. The registry's `vfx_id` selects the effect. Set `framing.front`, `framing.side` and `framing.height` in
metres to cover the full reach of the weapons for both forms. Check the
side view, the overhead cut or cast, and the final pose of Death.

```bash
python3 scripts/bake-hero-animations.py          # refresh the two generated files
python3 scripts/bake-hero-animations.py --check  # read-only check for drift
python3 assets/vfx/bake.py --check               # shared skill art
python3 scripts/bake-client-data.py              # Godot labels, icons and practice data
cd crates/control-plane
npm ci
npm run types:check && npm run build
node --test tests/hero-gallery.test.mjs
```

Vite fingerprints the playable GLBs from `client-godot/assets/models/characters/`.
Opening the viewer loads the selected model and one shared effects binary.
The other form loads on request. Both remain cached for the lifetime of the
dialog. Raw motion still works if the effect data is unavailable. Rebuild
the control plane to publish these changes. The
[Godot export](../../scripts/export-playground.sh)
updates the separate playground.

## `character.py` contract

| Name | Required | What |
|---|---|---|
| `NAME` | yes | folder name; output is `rig_<NAME>.glb` |
| `materials(kit) -> dict` | yes | palette, `{key: material}` |
| `build(kit, mats) -> {"parts": {...}, "props": [...]}` | yes | `parts = {key: (mesh_obj, role)}`, `props = [Prop(obj, socket, loc, rot_deg)]` |
| `build` result keys `paint_atlas`, `groups` | no | For painted lofts, supply the square texture size in pixels. To combine skinned pieces after animation, map each output mesh name to its list of part keys. Keep swappable gear separate. |
| `animate(P)` | no | custom actions; default = `default_animations(P, ANIM_STYLE)` → Idle, Run, Attack_Slash, Hit, Death (+ Attack_Cast for `caster`) |
| `ANIM_STYLE` | no | `one_hand` / `dual_wield` / `two_hand` / `caster` / `archer` (bow in the left hand: ready Idle + an `Attack_Cast` draw-and-loose; `archer_draw_pose` builds custom shots) |
| `RIG` | no | per-bone overrides `{bone: (head, tail, parent, connect, align_roll)}` (proportions, sockets, asymmetric cape chain) |
| `IMPACT_SECONDS` | no | Seconds from clip start to contact, release or spell activation for each action, stored as `extras.impact_seconds`. For a strike on frame 9 of a zero-based 30 fps clip use `9/30`. |
| `PROJECTILE` | no | Ranged basic attack settings in `extras.projectile`. `socket` names the release bone, `color` gives the trail tint in hex and an optional `mesh` names the carried projectile. Point its tip along -Y in Blender. |
| `BLADE_TRAILS` | no | For each clip, supply the weapon's `socket`, a hex `color` and the `start` and `end` times in seconds. An optional earlier `charge` starts a glint during the wind-up. Set `lifetime` to change the fade duration in seconds (default 0.115). The kit adds a tip marker to the grip and writes `extras.blade_trails`. |
| `LOCOMOTION_AFTER_SECONDS` | no | Map a clip name to the earliest point when movement can blend its recovery into a run. The kit writes this to the armature's glTF `extras.locomotion_after_seconds`. Clips without a cue play to completion. |
| `RUN_UNDER_ACTIONS` | no | Enable stride blending in Godot through `extras.run_under_actions`. Supply grip clearances in bind metres, `cape_lift_degrees` and optional per-bone `trail_degrees`. The kit adds the model scale. |
| `SKIN` | no | torso, cape and skirt weight bands for custom proportions |
| `STUDIO` | no | lights, views, world strength, resolution, optional `playback_action` to open in the saved Blender file |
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

## Reuse by body and weapon

| Need | Start from | Reuse and refit |
|---|---|---|
| Elite with the same anatomy | [Grovekin Elite](grovekin_elite/character.py), [Abyssal Votary](abyssal_votary/character.py), [Ashwing Broodmother](ashwing_broodmother/character.py) | Inherit the build, rig and actions. Change palette, uniform scale or removable gear. Check reach and foot contact after scaling. |
| New enemy with a familiar gait | [Cinderling](cinderling/character.py) and [Grovekin](grovekin/character.py) | Keep proportions, skin settings and motion functions. Replace geometry and materials. |
| Organic enemies with different builds | [Cap Stalker](cap_stalker/character.py), [Gillblade](gillblade/character.py), [Cathedral Morel](cathedral_morel/character.py) | Share the mask, cap, roots and leg controls. Fit the joints and wrist targets to each silhouette. The elite adds moving petals and a sickle. The boss adds fingers, an opening canopy and a carried stone. |
| Evolution | [Jackal Prince](assassin_evolution/character.py) | Use the base actions and cues with the evolution's own bind mesh. Check clearance on the longer cloth and new gear. |
| Sword and shield or paired knives | [Spartan](spartan_warlord/character.py), [Jackal](assassin/character.py) | Fit `Socket_Hand_R` and `Socket_Hand_L` independently. Fit the shield to the forearm. Check the active tip and trail on every cut. |
| Bow | [Ranger](ranger/character.py) | Keep the left grip, bending limbs, string, nock and arrow together. `Attack_Cast` releases the arrow from `Bow_Top` on frame 12. |
| Staff and focus | [Cleric](cleric/character.py), [Magician](magician/character.py), [Warlock](warlock/character.py) | Cleric and Warlock hold the staff on the right, Magician on the left. `Attack_Cast` releases from `Wisp` on frame 10 for Cleric and Magician, frame 12 for Warlock. |
| Boss or new anatomy | [Golem](mossback_golem/character.py), [Warden](echo_warden/character.py), [Colossus](shattered_colossus/character.py), [Phoenix](cinder_phoenix/character.py) | Start with the closest gait. Reuse compatible reactions and locomotion. Give each phase a readable silhouette, wind-up and recovery. Check special attacks against the server telegraph. |

Compare hierarchy, rest transforms, bone axes, scale, track paths and accessory
bones before sharing a baked clip. If proportions differ, reuse the source motion
and refit grips and foot targets. Keep swappable props separate and record the
source part, socket, pivot, orientation, scale and material. Check head and back
attachments against capes, crests and raised weapons from the gameplay camera.

### Before spending credits

1. Explore silhouettes, palettes and attack poses with existing art. For manual
   [Higgsfield](https://higgsfield.ai/) exploration, check the exact model, quality
   and expiry in **Active unlimited models**. Select the model in **Image** or
   **Video**, enable **Unlimited generation** and verify **Generate Unlimited**
   after setting references, duration, resolution and batch size. A numeric quote
   means the selected job is priced in credits. Check Tripo, Meshy and automated
   jobs separately.
2. For a mesh, approve a clear neutral pose with separated limbs and removable
   equipment. Match pose, scale and lighting across any additional views. For a
   move, keep the gameplay camera fixed and vary one beat at a time. Use a still
   for identity when a video keeps reproducing an unwanted attack.
3. Quote only the missing work. Compare a batch of missing actions with individual
   requests on the same rig. Record the settings, output count, quote, spending
   limit and destination before submitting. Save the accepted source, actual
   cost and any cleanup notes with the character. Review imports and retime
   locally before requesting another generation.

### Textured bind meshes

Both forms have a bind mesh in their own `refs/` folder. Use `bind.glb` for
the fitted outfits and `spartan_bind.glb` for the two Spartans. The base
folder holds the pair's retimed Higgsfield motion samples in `refs/motion.csv`.
An evolution imports its base with `character_spec`, selects its own parts
and reuses the base's animation functions. Rebuild both forms if you change a
shared skeleton, animation, motion sample or release cue.

For the fitted outfits, `fitted_rig` establishes the joints and grips.
`fitted_outfit` maps named mesh parts to skin weights and rigid props to
sockets. `HeroMotion` and `CasterMotion` bake the limb targets and secondary
motion. The Archer solves the string against the hand after smoothing the
arm poses, then hides the carried arrow at release. Godot reuses that mesh
in flight and on the moving target. During basic-shot recovery the hand
brings up the next arrow by frame 21. The casters use the `Wisp` bone for
the focus over the free hand.

The [Spartan build](spartan_warlord/character.py) reads [spartan_bind.glb](spartan_warlord/refs/spartan_bind.glb).
This is the editable input for shape and texture changes. Keep the nine mesh names,
their stance, UVs and shared material intact. Export static meshes without parents
or a skeleton. The kit fits the skeleton, sets the weights and bakes the motions on
each build. Edits made only to the generated Blender file will be replaced.

[motion.csv](spartan_warlord/refs/motion.csv) contains the retimed hip, torso,
head and shoulder offsets. Frame numbers use 30 fps, `shift` and `lift` are
millimetres, and rotations are degrees. Edit the grip and foot targets in
`character.py`. The build solves the limbs against those targets and bakes all
eleven actions for each Spartan. The client selects the available basics in
order from `Attack_Thrust`, `Attack_Rising`, `Attack_Offhand` and `Attack_Slash`.
The Spartan has the rising cut and the Jackal has the offhand cut. Both
finish with `Attack_Slash`. Basic attacks stay out of skill matching.
The [Jackal reference](../concepts/assassin/README.md#approved-basic-attack-reference)
maps each beat to the active socket and its own clip-local contact.

Use `kit.import_bind_meshes(path)` to load the parts by name. A part's role can be a
function of a bind-space vertex position returning up to four bone names and weights.
The kit normalizes the weights and gives both sides of a UV seam the same influences.
Rigid gear uses the standard `Prop` sockets. Author weights and reach targets at
the base size so the same poses work when the kit applies a uniform `SCALE`.
Check the imported maps and run
`python3 assets/characters/_kit/glb_check.py client-godot/assets/models/characters/rig_spartan_warlord.glb`
after rebuilding.

The saved Spartan opens on **Idle** in the **Layout** workspace. Press Space
to play. In **Animation**, choose an action in the Action Editor to see the
painted character alongside the skeleton. Adjust the timeline end to the
action's last key when looping a shorter clip.

### Painted creatures

The [Inkcap Choir](../concepts/ashen_road/README.md) builds offline from editable
Blender geometry and the Jackal and Spartan motion samples. Start a related design
with `kit.character_spec("cap_stalker")`. Use `kit.sweep_sections` for the local
axes on a curved stem and `kit.painted_loft` for equal-size rings of
`(position, linear_rgb)` pairs. `kit.shade_paint` darkens creases in the bind pose.
The pigment material must read its base color from a connected node.

Quick builds preview the brush shader on packed UVs. Full builds bake just the
pigment with Cycles, pack `PaintedAlbedo` in the Blender file and export it as
the base color map. Emission stays separate. The original `Tint` attribute and
brush nodes remain in the source. Godot needs no custom shader or companion PNG.
Use `HeroMotion(..., foot_mesh="Roots")` when the contact points are on separate
foot meshes. `hem_rig` and `follow_hem` let a skirt or a ring of petals follow the
legs independently of the arms.

### Painted armor and cloth

For procedural geometry, use `banded_loft` to color the strips between rings and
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

For fitted robes, follow the [Warlock's](warlock/character.py) use of
`robe_weights`. Check the waist, knee lift and trailing hem from both sides
and from above.

### Poses and equipment

Use `P.keyframes(name, [(frame, {bone: (rx, ry, rz)}, {bone: (x, y, z)}), ...])`
or the imperative `P.set_rot / P.set_loc / P.key_all / P.push_action`.
For custom equipment, `default_animation_keys(style)` gives a fresh copy of the kit's
clip data. Use `leg_pose` for a pair of hip, knee and ankle rotations.
Keep equipment rigid on the hand sockets and check both the wind-up and impact.

The Spartan uses `ModelPose` to author targets in model space. Set the pelvis and
torso first. Use `reach` to solve each joint pair toward a grip or ankle, with a
direction for the elbow or knee. `sample_targets` interpolates between authored
poses. `ModelPose.key` bakes local bone transforms at 30 fps. Godot plays the
result without an IK solver. Keep the root stationary and check the soles during
foot contact, the shield against the forward knee and the cape during recovery.

`fitted_animation_keys` retains the shared clip timing and adapts the stance to the
fitted boots. Use `fitted_animations` to record those clips and obtain the rest pose
for signature actions. `planted_pose` pairs upper-body poses with footwork. Casters
use `staff_prop` and `staff_guard` together to keep the shaft clear of the sleeve.

Conventions: faces -Y, +Z up, Right = -X, Left = +X, meters.
Pose rotations: +X tilts a bone toward the front on EVERY bone (forearm +X bends the elbow,
shin -X folds the knee, cape -X flares back). Pelvis location is bone-local `(x, up, forward)`.
For procedural hand-held weapons, model the blade along -Y with the grip at the
origin and attach it at the hand socket with rotation near `(0, 0, ±8)`. Model
staffs along +Z. Set each attack's impact cue at the pose where the blade
connects or the bolt leaves the hand. Godot defers the confirmed hit feedback
until the cue and waits for projectile travel on ranged basic attacks.
Check every action for animated channels in the `.blend` and for motion after
import. Use the shared `Socket_Hand_R`, `Socket_Hand_L`, `Socket_Back` and
`Socket_Head` names for gear. Check [rig compatibility](#reuse-by-body-and-weapon)
before transferring a clip.

## Basic attacks at different speeds

Use the [Spartan sword study](../concepts/spartan_warlord/README.md#sword-combo-review)
and the [Jackal dagger study](../concepts/assassin/README.md#approved-basic-attack-reference)
to choose poses. Each basic needs its own wind-up, one contact or release, and
a recovery that works alone, on the move and into the next strike. A video
can show three strikes even when the player will stop after one. Reserve long
spins, kicks and extra contacts for skills designed around them.

**Timing contract.** The [simulation](../../crates/game-server/src/sim/mod.rs)
confirms each attack. [CharacterRig](../../client-godot/scripts/world/character_rig.gd)
advances the melee sequence only when it starts a swing. Basics currently play
at their authored rate. A later event can replace recovery after contact.
`LOCOMOTION_AFTER_SECONDS` controls the transition to running separately.
The server owns damage, range and cadence throughout.

The web test build uses these zero-based frames, shared by each pair. The
last two columns record observed gaps between events on Target I in ticks
at 30 Hz. Never use those gaps as a timer in an animation.

| Pair | Contact | Run can resume | Level 10 | Level 100 |
|---|---|---|---|---|
| Warrior and Warlord | 10 / 9 / 9 | 13 / 15 / 13 | 41 | 25 |
| Jackal and Jackal Prince | 8 / 8 / 9 | 12 / 12 / 13 | 37 | 17, then 14 during Shadow Dance |

When checking Shadow Dance, resolve **R** just before a basic, in the same
snapshot, and one tick later. On a shared tick the cast and resolution arrive
first. Look for one buff activation and one damage number on the striking
dagger. Repeat with **V** during wind-up. Test the return to normal spacing
when the status ends.

1. Work in zero-based 30 fps frames. Set `IMPACT_SECONDS` from the start of
   each clip. Check the tip and the target at contact with trails hidden, then
   align the active grip, trail and visible hit. For ranged attacks check the
   release socket first and damage feedback on arrival. Keep the root fixed.
2. At slow speeds, let the weight settle into a guard that can breathe. At
   fast speeds, keep anticipation short and make the return easy to interrupt.
   Avoid a second apparent strike on the way back. Leave power in the hips,
   shoulder and planted foot even when the next event cuts recovery short.
3. Test the [real playground](../../client-godot/README.md#combat-playground)
   at normal speed, a higher level and across a buff starting and ending.
   In an isolated playback test, also feed events near the
   [attack-speed cap](../../crates/rpg-core/src/stats.rs). At 4.0 the
   [nominal interval](../../crates/rpg-core/src/combat.rs) is 0.375 s before
   tick rounding. Check early interruptions and crowded frames. Speeding up
   an entire video cannot test event spacing.
4. Stop after each hit, run, change targets, switch forms during wind-up and
   repeat through the last-to-first transition. Check the gameplay camera
   before close-ups. Count one visible contact per confirmed basic, with no
   foot slide, grip swap, forced follow-up or duplicate feedback. Check low
   and high draw rates. Inspect boss tells against their server timing.

After changing a shared attack, rebuild and check both forms. Run the
[Godot checks](../../client-godot/tests/run_tests.gd) from the repository root
with `godot --headless --path client-godot --script res://tests/run_tests.gd`.
The GLB channel check alone cannot assess foot plants, target contact or timing.

## Variants (elites)

A variant is a folder whose `character.py` loads the base one and changes only what differs:
`grovekin_elite/character.py` reuses `grovekin`'s `build` / `animate` / `RIG`, sets `SCALE = 1.2` and picks
another palette. Keep palettes as data (`PALETTES` dict) in the base character so variants stay ~20 lines.

## Reference

The Ashen Road uses `cap_stalker`, `gillblade` and `cathedral_morel`. The earlier
`grovekin`, `grovekin_elite` and `mossback_golem` sources remain available as donors.
Cinderwood: `cinderling` (reuses `grovekin`'s chibi rig and animations with its own geometry), `ashwing_harpy`
(+ `ashwing_broodmother`; wings are feathers on the arm parts) and the boss `cinder_phoenix` (custom `RIG`, wings on the
chest, tail on the Cape chain).
Sunken Temple: `drowned_votary` (+ `abyssal_votary`, a 1.2x variant with its own palette) and its boss
`echo_warden` (a bell-bodied construct with a custom `RIG`). Titan: `shattered_colossus` and `colossus_shardling`.
