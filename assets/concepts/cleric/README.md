# Cleric art direction

[Open the lineup](cleric_lineup.png) · [View the Cleric in the gallery](https://blackroad.brokenbutfine.xyz/heroes?class=cleric)

The selected hero is the Human Dawn Cleric with [option C, Wings of Mercy](drafts/staff_studies/c_wings_of_mercy.png). The Sun Hierophant is her evolution. Both forms share the same [Cleric abilities](../../../data/classes.toml).

## Characters

- **[Dawn Cleric](dawn_cleric.png)** wears an ivory hood, a long braid and an embroidered blue stole. A turquoise teardrop floats between the two ivory wings of her staff. Broad, angular folds give the cloth its shape while keeping her shoulders narrow.
- **[Hollow Prelate](../../../crates/control-plane/resources/images/codex/rig_cleric/boss.webp)** retains the cracked bell, fractured halo and smoking censer from the [first lineup](drafts/first_lineup.png). The gallery uses the original boss image and portrait.
- **[Sun Hierophant](sun_hierophant.png)** keeps the same height, face, hood, braid and staff crystal. The staff gains a gold ring, the embroidered half-sun becomes a full disc, and the palm light becomes an eight-pointed star. A trailing cobalt mantle changes her silhouette. Her complete halo echoes the Prelate’s broken one.

## Playable forms

[Dawn Cleric in 3D](../../characters/cleric/cleric_3d_preview.png) · [Sun Hierophant in 3D](../../characters/cleric_evolution/cleric_evolution_3d_preview.png) · [All animations and timing](../../characters/ANIMATIONS.md#cleric)

The staff crystal gives healing its turquoise color. The half-sun on the robes supplies the gold rays for damage. Pause at **Skill cue**, step forward a few frames and toggle **VFX**. Compare forms with **V**.

| Action | Cue at 30 fps | What to look for |
| --- | ---: | --- |
| [Q · Dawn Sanctuary](https://blackroad.brokenbutfine.xyz/heroes?class=cleric&animation=q) | 11 | A single gold sun opens on the ground. Mint light rises around living allies and gold strikes mark enemies. The caster can stand inside the same pulse. |
| [W · Holy Mend](https://blackroad.brokenbutfine.xyz/heroes?class=cleric&animation=w) | 27 | A narrow upward spiral heals a single living hero and cleanses up to two debuffs. The casting sleeve follows the open hand. |
| [E · Purifying Light](https://blackroad.brokenbutfine.xyz/heroes?class=cleric&animation=e) | 13 | A concentrated gold flash strikes one enemy. A Sanctuary Mark pays back the mana on that cast. |
| [R · Rebirth](https://blackroad.brokenbutfine.xyz/heroes?class=cleric&form=evolution&animation=Rebirth) | 60 | The staff’s ivory wing motif unfolds over the fallen ally as they return to life. |

[Practice the four spells together](https://blackroad.brokenbutfine.xyz/playground?class=cleric) in **Allies**. Switch off **Free casts** to see the mana refund. Cast **E** again on the same target after the cooldown to compare its unmarked cost. For solo play, aim **Q** between yourself and the pack, follow with **E** on a marked foe and keep up basic attacks. Save **W** for recovery or a cleanse. The two forms share the rules in [abilities.toml](../../../data/abilities.toml). The original `Sanctuary_Mark` and `Purify` clip names preserve source exports and old links.

## Solo balance checks

Run from the repository root after changing spell costs, scaling, enemy strength or the starting packs.

```sh
mise exec -- cargo test -p game-server --lib solo_cleric -- --include-ignored --nocapture
mise exec -- cargo test -p game-server --lib balance_probe -- --ignored --nocapture
```

The short regression starts at level one and requires a level-up with both damaging spells. The longer test runs ten four-minute fights with different seeds. Every two thirds of a second the player can attack the nearest enemy, heal below 55% health or cast **Q** between the two combatants followed by **E** when ready. The simulation uses regular server movement, costs and cooldowns, without gear upgrades, stat spending, consumables or practice refills.

In the first expanded Ashen Road test, all ten runs reached level six without dying. Time to level two ranged from 19.3 to 21.3 seconds. Player timing, equipment, navigation and future camp layouts can change those results.

The dummy probe measures two minutes against one durable enemy. Read `cleric_solo` for basic attacks with **Q** and **E**. The separate `cleric` column also tries to cast heals on cooldown. At levels 10, 20, 40 and 100 the shorter regression checks that her solo damage more than doubles her basic attacks and stays between 35% and 85% of the Mage’s damage. Compare the healing drill separately before tuning offensive power.

## Gallery artwork

The two transparent PNGs are the full-resolution sources for the gallery. Align the tops of the hoods and the soles, allowing the halo to extend above the hood. In the 2688 × 1520 lineup both women stand 1184 pixels from hood to ground. The larger boss stands between them.

The [WebP assets](../../../crates/control-plane/resources/images/codex/rig_cleric/) include each figure, a portrait and the lineup. The [catalog](../../../crates/control-plane/resources/images/codex/catalog.json) controls the titles and art studies. The first two values of `focus` give the center of a close-up in percent. The optional third value sets the magnification, which defaults to 1.8.

Earlier studies are in the [drafts folder](drafts/README.md).

## Image sources

The built-in Imagegen tool used the [selected staff illustration](drafts/staff_studies/c_wings_of_mercy.png) as the reference for both images. The lineup places these cutouts alongside the existing boss artwork.

<details>
<summary>Sun Hierophant prompt</summary>

```text
Use case: identity-preserving fantasy RPG character evolution. Edit this ONE supplied Human Dawn Cleric equipped with Wings of Mercy into her evolved form, the SUN HIEROPHANT. Deliver one extraordinarily polished, fully visible adult woman as a character-select cutout on true transparency. No floor, scenery, frame, text or other people. The same recognizable human face, warm brown skin, dark eyes, ivory hood and long chestnut braid with gold bands. The identical slender build of an adult healer in fabric, relaxed narrow shoulders, same full-body HEIGHT, natural proportions and three-quarter angle. In a 2:3 portrait frame preserve her face center, her proportions, hood at 7% from top and feet grounded at 95%. Do not stretch her, lift her off the ground or give her a tall crown. Keep her right hand holding the slender upright staff on the viewer's left, free hand at viewer's right, open to cast a blessing. Retain real anatomical hands, a clear gap between the staff head and her hood and clear negative spaces on both sides of her waist.

This is an unmistakable rank-up from the supplied starting robe to a regal master healer. Design three striking connected silhouettes.

1. THE SUN. Behind the hood floats a perfectly circular slender SOLID gold sun disc rim, like an icon halo, with a few short graduated, chunky gold rectangular rays sweeping out around the two sides. Leave the inside open, framing the hood and face against transparent space. It is compact, behind the head only and completely within the image, sunlight caught on gold, never a diffuse glare. A low delicate gilded sunrise diadem with ONE little blue teardrop gem follows the cloth edge of the ivory hood. Keep her face open and human. The hood has a vivid dark blue lining. Retain her long thick braid over one shoulder.
2. WINGS OF MERCY AWAKENED. The staff at viewer left is still a fine ivory shaft with a cobalt wrapped grip and gold accents. Its iconic turquoise faceted teardrop levitates in a polished complete open golden sun ring with negative space. Enfold that ring in two pairs of layered upward swept ivory wings edged with gold, like the original staff's broad chiseled feathers now opening in bloom. A pair of long cobalt silk ribbons with golden tips falls from below the winged head. Compact, elegant and clearly readable, never a mace or a weapon. Keep the entire staff visible from its top (at hood height) to its golden foot. It must never touch the halo. Over her other upturned palm floats a small bright warm gold eight-pointed sun of healing light.
3. THE VESTMENTS. A deep royal cobalt-blue ceremonial silk outer robe and flowing split mantle over warm luminous ivory pleats, a long, elegant cloth silhouette with a gentle outward sweep at the ankles. A single commanding large golden FULL SUN with long rays embroidered on the dark blue front panel replaces the earlier half-sun. Layered gold embroidered hems cut into dramatic pointed sections, delicate gold feather patterns across the hanging bell sleeves echo the staff. A knotted fabric sash with a small gold sun clasp and the familiar short string of turquoise and gold prayer beads. A gentle breeze carries just ONE side of the lined blue mantle out to viewer right, giving the silhouette a graceful, unmistakable sense of movement. Keep her shoulder line soft and close to her body. Long modest fully covering robes from neck to ankle, a glimpse of soft shoes. No armor, pauldrons, breastplate, giant back wings, oversized shoulders or metal skirt.

Match the input illustration precisely in art style: beautifully hand-painted low-poly fantasy game art, decisive broad faceted planes and angled cloth folds, warm bevel highlights, soft amber bounce, deep sculpted indigo shadows and a bright turquoise jewel. Clear large shapes with restrained smaller ornament, rich painterly texture. Warm key from upper left. Art-directed and dignified. Entire figure and every ornament fully in frame with air around outer contours. Transparent background including all holes in the rings and between the limbs. One figure only.
```

</details>

<details>
<summary>Dawn Cleric background removal prompt</summary>

```text
Use case: background-extraction. Produce a pixel-faithful transparent cutout of the existing approved illustrated Human Dawn Cleric, retaining every painted edge and existing character detail. REMOVE ONLY the plain gray studio background and the ground shadow beneath her shoes, including any gray in the narrow gaps around her sleeve, between staff and dress, the open spaces around the floating turquoise staff jewel, and between the hand and the tiny golden floating light. Preserve exactly the image's 2:3 portrait canvas and the source position and scale. Top of hood at 6.25%, feet and staff shoe at 95%. Keep the very same face, skin tone, hair, braid, expression, hands, clothes, cloth shading, angular edge highlights, pose, ivory staff on the left with its two ivory wings, floating blue tear crystal and short blue ribbons, gold hood pin, blue waist rope with beads, embroidered half-sun, and shoes. Keep the small floating golden light over her open palm with a very slight transparent glow. The winged staff must remain perfectly intact, tip to foot. Preserve the native painted style, color and anatomy. No new art, no other characters, no extra details, no shadow or lighting changes. Output the whole single figure on real, clean, fully transparent alpha. No background color, checkerboard, fringe, ground, text or labels.
```

</details>
