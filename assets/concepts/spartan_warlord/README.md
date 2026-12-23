# Spartan Warrior art direction

[Open the three-character concept sheet](spartan_lineup.png)

The bronze Spartan on the left is the playable warrior. The iron champion in the middle is a boss concept. The ivory Spartan Warlord on the right is the playable evolution preview.

## Spartan Warrior 3D study

[Reference](tripo/reference.png) · [Painted preview](tripo/preview.webp) · [Original Tripo GLB](tripo/spartan_warrior.glb) · [Godot review GLB](tripo/spartan_warrior_godot.glb)

The bronze Warrior cutout was the only input to a new Tripo H3.1 image-to-3D run through Higgsfield. The back of the helmet, cape and shield are reconstructions. Check those shapes along with the front of the crest and the sword hand. The preview softens the reflections to keep the painted shading visible.

| Mesh | Triangles | Textures | Use |
| --- | ---: | --- | --- |
| Original | 97,378 | 4K color, normal and metallic/roughness | Preserve the source for cleanup. |
| Godot review | 25,998 | 2K color, 1K normal and metallic/roughness | Inspect the silhouette at the [Lion Court](../playground/terrain/README.md) camera angle of 44°. |

Godot 4.7.2 rejected the original file's required `KHR_mesh_quantization` extension. The review copy uses floating-point tangents and preserves UV seams during simplification. Its feet rest at Y = 0, its front points toward +Z and it matches the existing hero's 2.092 m height including the crest.

## Playable rig

[Play Rising cut](https://blackroad.brokenbutfine.xyz/heroes?class=spartan&animation=Attack_Rising) · [Play Phalanx Strike on the evolution](https://blackroad.brokenbutfine.xyz/heroes?class=spartan&form=evolution&animation=Phalanx_Strike) · [All animations and timing](../../characters/ANIMATIONS.md#spartan)

Pause on contact and press **V** to compare the planted lead boot and the shield position. The rising cut is the second basic. Phalanx Strike is the separate **W** skill.

[Playground](https://blackroad.brokenbutfine.xyz/playground?class=spartan) · [Four views](../../characters/spartan_warlord/spartan_warlord_3d_preview.png) · [Blender source](../../characters/spartan_warlord/spartan_warlord.blend) · [Animated GLB](../../../client-godot/assets/models/characters/rig_spartan_warlord.glb)

Press **V** in the playground to switch to the [ivory Warlord](../../characters/spartan_warlord_evolution/spartan_warlord_evolution_3d_preview.png). Its [fitted rig](../../characters/spartan_warlord_evolution/character.py) carries the lion on the collarbone to clear the helmet during War Cry. Both forms share the three-hit sequence. Changing forms preserves the current swing and the next attack.

The [bind mesh](../../characters/spartan_warlord/refs/spartan_bind.glb) preserves the approved silhouette and paint. Separating the limbs, cape and equipment exposed gaps at the joints and inside the grip. Closing those surfaces brought the model to 30,424 triangles across nine meshes. The two static studies above remain available for comparison.

The [shared kit](../../characters/README.md#textured-bind-meshes) fits the 27 base bones to the stance and adds two joints for the crest and a sword tip marker. The helmet follows the head while the plume trails the turn. The sword follows the right fist, the shield rotates with the left forearm and three bones carry the cape. The Blender file opens on Idle and includes all eleven actions baked at 30 fps.

Higgsfield's Meshy Multi Animation supplied nine motion references from the approved Tripo model. Its automatic rig placed the shield hand in the shield. We kept the fitted hands and feet, transferred the hip, torso, head and shoulder movement into [motion.csv](../../characters/spartan_warlord/refs/motion.csv), and retimed the swing and charged slash to follow the three-hit video reference. Each basic plays on its own server event. At 30 fps, the first, second and third attacks land on frames 10, 9 and 9 of their respective clips. Movement can take over after frames 13, 15 and 13. During the first two recoveries the blade settles into the next starting pose. If no new hit arrives, he returns to guard.

| Motion | What to watch |
| --- | --- |
| Idle and Run | The shoulders rise with the breath. The boots keep their rhythm through a moving attack or cast. |
| Attack Thrust | He steps out from behind the shield, drives the point forward and draws it back low past the knee. |
| Attack Rising | The blade catches the light near the right boot. He pivots on the lead leg, sweeping up and over the retreating shield. |
| Attack Slash | He opens the sword arm to the side, raises the blade above the crest and sinks into the overhead cut. |
| Hit and Death | A recoil returns to guard. Defeat ends on one knee with the shield lowered. |
| Q · Shield Bash | The shoulder drives the shield forward as the front foot plants. |
| W · Phalanx Strike | He crouches and draws the sword behind him as a glint runs along its edge. He plants a long step, unwinds through the hips and sends a gold crescent through the cone on frame 16. |
| E · War Cry | The Spartan straightens and raises both arms. |
| R · Aegis Wall | He braces behind the shield and brings it across his chest. |

The source actions were Standard Forward Charge (673, in place), Right Hand Sword Slash (219), Shield Push Left (220), Combat Stance (89), Sword Shout (101), Hit Reaction (178), Sword Parry (147), Charged Slash (242) and Dead (8). The saved motion samples and bind mesh are sufficient to rebuild the character offline.

### Sword combo review

[Sword-only reference](sword_combo_v2.mp4) · [Level 10 comparison](drafts/spartan_level10_study.mp4) · [Authored poses](../../characters/spartan_warlord/character.py) · [Playground checks](../../../client-godot/README.md#combat-playground)

The drive, rising cut and overhead are three independent basics. Keep the left shield defensive. Reserve the kick for a possible skill. **W** remains Phalanx Strike.

Use the sword-only reference for the shape and direction of each swing. The opening of the implementation reel spans 1.43 seconds from first to third contact. In the level 10 playground test, unbuffed attack events arrived 41 simulation ticks apart, about 1.37 seconds **per attack**. The second wind-up is one frame shorter than the first, giving 2.70 seconds from first to third contact. Attack speed changes this interval.

**Previous build.** The drive reaches low guard at frame 24. The rising cut reaches the open side guard at frame 23. Both revisit those poses at frame 41. At level 10 this leaves about 0.6 seconds of small movements in each guard. The rising cut also carries the point behind the body before sweeping back across the front. The return can read as another attack.

**Web test build, under review.** The Warrior and Warlord share new recovery poses. The point lowers gradually through frame 32 of the drive. On the rising cut the lead boot stays planted through frame 17 as the elbow bends and the shoulder comes around. The blade travels about 0.18 m behind the root in the exported clips. The trail stops sampling at frame 12.5 and fades over 0.125 s. The overhead and Phalanx Strike keep their original motion.

The first two attacks can settle into the next guard or continue to idle. A new confirmed attack can take over after contact. The [speed checks](../../characters/README.md#basic-attacks-at-different-speeds) covered both forms at 41 ticks per attack at level 10 and 25 ticks at level 100. The poses never wait for a particular server interval.

#### Reading the level 10 comparison

The linked study predates the local exports. Both sides are local Godot renders from the same camera using the attack spacing measured against Target I. The left shows the previous motion. The right tests a shorter recovery and spark placement. The contacts are identical at **0.50, 1.83 and 3.20 seconds** (frames 30, 110 and 192 at 60 fps). The animations use 30 fps internally.

| Pause at | What to compare |
|---|---|
| 1.00 s | The study gives the first step more time to settle. The point is still lowering toward guard. |
| 2.00–2.35 s | The study keeps the lead foot planted through the pivot and brings the shoulder around sooner. The tip travels about 0.20 m behind the root instead of 0.72 m. The trail stops sampling near frame 12.5 of the rising cut and fades over 0.125 s. |
| 3.20 s | The overhead pose matches. Compare the height of the flash on the board. |

In the previous version, all three flashes land on the same part of the board from the default approach. In the original replay the tip marker and flash origin were about 0.41, 0.41 and 0.50 m apart in world space. The board hides part of the sword. The [web playground’s melee feedback](../../../client-godot/scripts/world/world_entity.gd) projects the active tip onto the visible paint at contact, so the spark sits higher for the overhead. If the camera cannot see the face, the tip is missing or the projection misses the board by too much, the normal target point remains available. Weapon reach, damage, skills and projectiles are unchanged.

**Verified locally.** The isolated study failed only the old requirement to pass more than 0.5 m behind the root at frame 14. Its tips were 0.13 m and 0.14 m behind the root on that frame. In the [Godot suite](../../../client-godot/tests/run_tests.gd) `_check_sword_combo` now samples the full recovery, limits how far the point comes back toward the target and checks the lead boot through the pivot. Both forms retain the low-to-high sweep, one contact, the next guard and the return to idle. Camera checks covered front and side approaches and **V** mid-swing.

## How to get the carved look

Start with the outline. The player has a tall, narrow helmet crest, open shoulders and a tapered waist. The boss sets his head low between stacked shoulder plates. His shield covers most of his torso, and his mane carries the shape sideways. The armored player's crest runs from forehead to nape like the bronze Spartan's. The lion on one shoulder changes the outline while keeping the helmet recognizable.

Build the forms in three passes.

1. **Block out the masses.** Give each forearm, boot and shoulder a few large faces. Taper them at the joints. A broad fist and a narrowed wrist make the grip visible at game distance.
2. **Turn the surfaces.** Follow the bright and dark planes down the sword to its tip. A narrow, sloping cut at an edge is a bevel. The bright gold bevel and dark underside of each shoulder plate show its thickness. Use the same idea on the lion's mane, where each lock is a wedge.
3. **Paint the material.** Keep broad light and shadow shapes visible underneath the scratches. Use sharp, broken highlights on bronze and softer, wider folds on the cape. Keep recesses dark where the plates overlap.

Model the outline, blade ridge, shield rim and shoulder overlap. Paint smaller chips and dents. Check the silhouette from the [game camera](../../../client-godot/scripts/world/isometric_camera.gd) at [44° in the playground](../../characters/spartan_warlord/renders/spartan_iso_44.png) and 52° in the world. At roughly 90 pixels tall, the crest, shield and shoulder shapes should still identify the character.

## One possible class trial

The [current Spartan](../../../data/classes.toml) gains Phalanx Mastery at level 15 and its second rank at level 45. The second rank could open a trial against the iron champion. When the split mountain on his shield lights up, the player times Aegis Wall to survive the blow, then uses Shield Bash and Phalanx Strike during the opening.

Victory could unlock the Spartan Warlord title, ivory armor, lion shoulder and sun shield. For one mechanical change, [Aegis Wall](../../../data/abilities.toml) could keep its personal shield and extend protection to allies standing behind the Warlord. The same button would reward a new skill in a party, positioning the shield between the boss and the back line.

This is a design proposal. The encounter, unlock and appearance change have yet to be implemented.

## Image prompts

<details>
<summary>Original three-character exploration · Higgsfield GPT Image 2.6</summary>

```text
A high-end game art exploration sheet for an ORIGINAL Spartan Warlord, the frontline tank in a mythic fantasy RTS. Three DIFFERENT hero designs in one wide row, evenly spaced, equal height, each entire body from plume to boots and sword tip in its own third with clear gaps. Neutral smoky cool slate-grey studio background, soft contact shadows, no text. They should look like actual 3D units from a beloved early 2000s PC fantasy strategy game, hand-painted diffuse textures, sculpted chunky angular forms, bold painted light and bounce, deep dark occlusion, broad chiseled edge highlights, restrained texture. Powerful mature proportions 5 heads tall, massive shoulders and fists, bold asymmetric silhouettes, feet planted wide in three-quarter combat guard. Each wears a closed Corinthian helm with deep black eye slit, a sweeping crimson horsehair crest, a crimson torn cape, layered armored skirt and greaves. Each carries ONE heavy leaf-bladed short sword in his right hand on viewer left, and ONE large round hoplite shield on his left arm on viewer right, both clearly visible.
LEFT: A lean veteran phalanx captain, sun-worn bronze muscle cuirass, oxblood leather straps and scarf, high arching red crest, red shield bearing a bold raised brass lambda.
CENTER: A massive black-iron siege champion leaning forward, broad swept-back scarlet mane, huge stacked axe-cut pauldrons, tiny amber eyes, oxblood cape, an imposing deep red shield with thick battered gold rim and a single bold angular golden mountain chevron split by a narrow black road up the center.
RIGHT: A regal oathkeeper, ivory enamel plates over dark iron, golden sculpted lion-head shoulder guard, transverse crimson fan crest, dark red cloak, bronze sunburst on a dark round shield.
Readable at thumbnail scale. Painted low-poly game models. Restrained ornamental detail. No pedestal, frames, typography or UI.
```

</details>

<details>
<summary>Front-to-back crest revision · built-in ImageGen</summary>

The input was the attached version of the three-character sheet. The revised PNG measures 1668 × 943 pixels.

```text
Use case: precise-object-edit. Edit the supplied 3-character Black Road concept sheet. Make ONE local change, on the far RIGHT ivory-and-gold warrior with the sculpted lion shoulder and black sun shield. Replace ONLY the sideways transverse red fan on top of his helmet and its curved mounting rail with the same tall, narrow, front-to-back crimson horsehair crest worn by the LEFTMOST bronze warrior. Use the left warrior as the exact reference for the crest's orientation, profile, scale and texture. Run the new narrow gold comb along the right warrior's centerline from his forehead to his nape, rising vertically above his forehead and curving down toward image-left behind his head. It should read as a tall arched mohawk in three-quarter side view. Keep the right helmet's ivory shell, gold face, dark T-slit and head pose exactly intact. Keep the lion pauldron clearly visible and leave grey background where the old horizontal fan was. Preserve the complete wide composition, canvas aspect ratio, margins and all three full figures from crest tip to boots. Preserve the left warrior, central heavy boss, all faces, crests on the other two figures, all arms, swords, shield emblems, armor, capes, proportions, perspective, painterly faceted materials, grey studio backdrop, lighting and shadows exactly. No added objects or text.
```

</details>
