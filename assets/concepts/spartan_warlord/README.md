# Spartan Warrior art direction

[Open the three-character concept sheet](spartan_lineup.png)

The bronze Spartan on the left is the playable warrior. The iron champion in the middle is a boss. The ivory warrior on the right explores how the player could look after a class evolution. The sheet is 2D concept art. The game still uses the existing rig and class.

## How to get the carved look

Start with the outline. The player has a tall, narrow helmet crest, open shoulders and a tapered waist. The boss sets his head low between stacked shoulder plates. His shield covers most of his torso, and his mane carries the shape sideways. The armored player's crest runs from forehead to nape like the bronze Spartan's. The lion on one shoulder changes the outline while keeping the helmet recognizable.

Build the forms in three passes.

1. **Block out the masses.** Give each forearm, boot and shoulder a few large faces. Taper them at the joints. A broad fist and a narrowed wrist make the grip visible at game distance.
2. **Turn the surfaces.** Follow the bright and dark planes down the sword to its tip. A narrow, sloping cut at an edge is a bevel. The bright gold bevel and dark underside of each shoulder plate show its thickness. Use the same idea on the lion's mane, where each lock is a wedge.
3. **Paint the material.** Keep broad light and shadow shapes visible underneath the scratches. Use sharp, broken highlights on bronze and softer, wider folds on the cape. Keep recesses dark where the plates overlap.

For a Blender test, the [shared kit](../../characters/README.md) already supports raised plates, faceted ridges and color per face corner. Model the outline, blade ridge, shield rim and shoulder overlap. Paint smaller chips and dents. Check the silhouette from the [game camera](../../../client-godot/scripts/world/isometric_camera.gd) at its 52° pitch. At roughly 90 pixels tall, the crest, shield and shoulder shapes should still identify the character.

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
