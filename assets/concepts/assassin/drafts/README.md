# Assassin · Weapon studies

[Compare the four designs from left to right](assassin_studies.png) · [Class](../../../../data/classes.toml) · [Abilities](../../../../data/abilities.toml)

The player selected C · Jackal and requested darker clothing and a dagger in his free hand. The [revised Jackal, boss and evolution](../README.md) follow that choice. This sheet preserves all four original designs.

| Draft | Ancestry | Weapon and movement |
| --- | --- | --- |
| A · Raven | Human | The hood, oxblood lining and silver crescent pair carry over the [existing design](../../../characters/assassin/character.py). Check the right wrist against the feathered mantle on the backswing. |
| B · Moonknife | Night Elf | The short sword leads. A much smaller parrying dagger leaves more space for the second hand to pass the torso. The collar ends above both elbows. |
| C · Jackal | Human | One curved blade leaves a hand free for balance. The low guard puts the sword near the leading knee, so check the run cycle from the side. |
| D · Moth | Night Elf | Two compact violet daggers keep both blades close to the hands. The raised guard separates the silhouettes. Check that the blades still show clearly from above. |

## Animation

The [Assassin source](../../../characters/assassin/character.py) already attaches each blade to its own hand socket. In `Attack_DualSlash` the right and left poses land on frames 9 and 14. The [revised Jackal](../jackal.png) can use that rhythm as a starting point. Check the blades against each other, wrists, knees and cloth throughout the run, slash and `Shadowstep_Eviscerate` lunge.

The [dual slash comparison](dual_slash_test.mp4) shows the current Blender rig with two weapon setups. The [test notes](../README.md#dual-wielding) describe the blade geometry, sample count and limits. The [kit guide](../../../characters/README.md) distinguishes the current source from older exported models.

## Image source

Built-in Imagegen produced the 1983 × 793 PNG using the [Glacier Seer](../../magician/drafts/d_glacier_seer.png) and [Dawn Cleric](../../cleric/drafts/staff_studies/c_wings_of_mercy.png) for style and scale.

<details>
<summary>Generation prompt</summary>

```text
Use case: stylized-concept.
Edit target: Replace the subjects of the supplied character art with one wide 2.5:1 landscape design sheet presenting FOUR original starting-rank male ASSASSIN options for our fantasy party RPG. Image 1 is the Night Elf style reference. Image 2 is the Human rendering, lighting, scale and slate studio backdrop reference. Match their exceptional hand-painted low-poly quality. Translate the same chiselled faces, angular hands, large triangular folds, sharp metal bevels, upper-left warm key light, deep indigo occlusion and subtle textured brushwork to four new characters. They have no spellcasting gear and no robes. Each feels like an actual sculpted game miniature with beautiful, legible shapes and expressive eyes.

One continuous, softly textured muted slate grey studio background and a common ground line with small contact shadows. Place four FULL-BODY, head-to-toe characters in one straight horizontal row in equal-width columns, centered at 13%, 38%, 62%, 87%. SAME apparent height for all four, crowns level, boot soles level. Compact, athletic adult proportions around 6.3 heads high. Relaxed staggered feet, lightly bent knees, balanced three-quarter hero-select poses. Handsome mature men, lean springy builds, agile shoulders and strong forearms. Practical fully covering outfits, fitted gloves, tapered trousers, light boots. Keep elbows free, weapons clear of the body and clothing above the knees. Every hand and knife entirely legible. Ensure separate silhouettes, visible air between characters, comfortable margins around all four including every tip and both boots. Fit the width to their poses. Do not crop.

LEFT TO RIGHT, four distinctive choices of appearance and held gear for the same stealth class, all equal rank.

A. HUMAN, the Raven. Shadowed charcoal hood tapering to a small peak, sharp amber eyes visible over a dark cloth half-mask. Angular black raven-feather mantle with flashes of oxblood lining swept behind one shoulder. Cropped belted black leather jacket, one diagonal brown harness, crimson sash and small brass crescent clasp. Exactly TWO matching broad short silver crescent daggers, one per gloved hand, held low and outward to the sides away from both hips, clean silver edges bright against black. Iconic hooded silhouette.

B. NIGHT ELF, the Moonknife. Muted violet skin, long swept pointed ears, white cropped hair slicked back, an intense uncovered face with a cobalt cheek stripe. Deep petrol-blue sleeveless fitted leather vest over long midnight sleeves, high angular collar, diagonal pale blue sash, brushed silver trim. No cape. Exactly TWO asymmetric blades. His right hand on viewer left holds a leaf-shaped silver short sword angled down. His left hand on viewer right holds a visibly MUCH SHORTER silver parrying dagger at waist height pointing outward. Make the difference in length unmistakable. Compact, streamlined duelist.

C. HUMAN, the Jackal. Deep brown skin, swept dark curls tied high, small angular bronze mask over the eyes, visible short beard. Rich burnt saffron scarf wrapped at the neck, contrast of russet leather and dark umber cloth, slender belt with one bronze disc and split short coat tails. Exactly ONE wide dark steel curved short sword with a bright gold spine, held low in one hand outside his knee. His other gloved hand is completely empty, held open near his chest in a quiet balancing gesture. No second weapon.

D. NIGHT ELF, the Moth. Cool lavender-grey skin and long pointed ears. Inky black hair in a single swept high ponytail. Purple veil over nose and mouth. A sculptural folded plum-purple half-mantle like a moth wing, with a single graphic pale lilac eyespot, over black fitted leathers and a magenta waist knot. Exactly TWO identical very compact triangular, straight, broad steel punchy daggers with violet inlays, one in each gloved fist held well apart, one raised just to his side, the other low. Space around wrists. A dynamic, composed portrait with a confident sideways gaze.

Every blade must emerge from a handle securely held in a natural closed hand. No weapons crossing bodies, no blade collisions, no duplicate limbs, no detached items, no extra carried weapons. Keep the art clean without magic, trails, smoke, blood, combat, scenery, UI, text, labels, letters, panel borders, captions or signatures. The only content is these four excellently painted different Assassins.
```

</details>
