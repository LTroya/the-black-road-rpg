# Assassin art direction

The player chose the third figure, C · Jackal, from the [four original studies](drafts/assassin_studies.png). The [draft notes](drafts/README.md) preserve all four alternatives, including the single-blade version. The selected Human Assassin wears darker colors and carries a second, shorter dagger in his raised hand.

## Characters

- **[Jackal](jackal.png)** wears an oxblood scarf over charcoal leather. A bronze mask frames his eyes. He holds the curved, gold-backed knife low in his right hand and the smaller parrying dagger high in his left.
- **[Tomb Reaver](tomb_reaver.png)** is an undead jackal with a long gold mask, an ivory collar and a pair of turquoise-edged sickles. His pointed ears and broad stance give the boss a distinct outline.
- **[Jackal Prince](jackal_prince.png)** keeps the Jackal’s face, high curls, stance and two blade lengths. His scarf opens into a crimson half cape. The upturned points of his gold mask, the cloak clasp and the belt buckle echo the Reaver’s ears.

## Scale

All three sources are 1024 × 1536 transparent PNGs. The coordinates below use zero-based, inclusive pixels at 50% opacity or higher. Align the two human figures from the crown of the bun to the leading sole. The boss measurement includes the ears and front claws.

| Figure | Top y | Bottom y | Face center |
| --- | --- | --- | --- |
| Jackal | 15 | 1511 | 50%, 11% |
| Tomb Reaver | 4 | 1531 | 54%, 20% |
| Jackal Prince | 14 | 1511 | 50%, 11% |

## Gallery

[Open the full lineup](assassin_lineup.png) · [View in Heroes](https://blackroad.brokenbutfine.xyz/heroes?class=assassin) · [View the four ability icons](abilities.png)

The 2688 × 1520 lineup places all three figures at y = 1398. The hero and evolution each measure 1150 pixels from hair to soles. The boss measures 1340 pixels from ear tips to claws. The [game abilities](../../../data/abilities.toml) appear in Q, W, E, R order from left to right across the two rows of the sheet.

## Playable forms

[Play Left diagonal](https://blackroad.brokenbutfine.xyz/heroes?class=assassin&animation=Attack_Offhand) · [Play Shadow Dance on the evolution](https://blackroad.brokenbutfine.xyz/heroes?class=assassin&form=evolution&animation=Shadow_Dance) · [All animations and timing](../../characters/ANIMATIONS.md#assassin)

Pause on frame 8 of the second basic and press **V** to compare the short left dagger. The gallery shows the full Shadow Dance gesture. Use the playground to check the purple effect during a confirmed strike.

[Open the playground](https://blackroad.brokenbutfine.xyz/playground?class=assassin) · [Jackal in 3D](../../characters/assassin/assassin_3d_preview.png) · [Jackal Prince in 3D](../../characters/assassin_evolution/assassin_evolution_3d_preview.png)

**Previous build.** Both forms thrust with the right hand, cut up with the right and cut down with the left. The third attack used the return from the Higgsfield Charged Slash motion.

**Web test build.** The Jackal and Jackal Prince now alternate **right → left → right**. Hold a target through three attacks. Press **V** during a wind-up to carry the current blade, trail and pending contact into the other form. **W** still plays Eviscerate.

## Approved basic attack reference

[Watch the Jackal three-hit study](jackal_three_hit_v2.mp4) · [Base rig](../../characters/assassin/character.py) · [Jackal Prince](../../characters/assassin_evolution/character.py)

**Approved choreography.** The curved main blade stays on the right and the shorter straight dagger on the left. Both forms stay grounded and face the target. A spin could belong to a future skill.

| Hit | Pose and transition | Contact in the study | Contact in its own clip |
|---|---|---|---|
| 1 · Right | Push off the rear foot, drive the curved blade forward and keep the short dagger up. Land balanced, ready to move or bring the left shoulder forward. | Frame 8 · 0.27 s | Frame 8 |
| 2 · Left | Cut diagonally down across the body with the short dagger. Sink through the knees. Keep the right wrist clear and let the low stance lead either to guard or the finisher. | Frame 30 · 1.00 s | Frame 8 |
| 3 · Right | Bring the curved blade over the shoulder for a compact downward cut. Absorb the stop with the lead knee and recover the original high–low guard. | Frame 54 · 1.80 s | Frame 9 |

Frames start at zero at 30 fps. The 2.30 s edit shows the transitions. The playable clips are `Attack_Thrust`, `Attack_Offhand` and `Attack_Slash` in order. Each needs a separate confirmed basic. Running can take over on frames 12, 12 and 13 respectively. After hit two the low stance can unwind to guard without a third event.

**Verified locally.** The [dual-blade checks](../../../client-godot/tests/run_tests.gd) check each knife's mesh, grip, tip, crimson trail and contact frame independently of the clip name. The [speed checks](../../characters/README.md#basic-attacks-at-different-speeds) include **Shadow Dance** starting and expiring. At level 100 the normal 17-tick gap fell to 14 ticks during the buff. Its purple effect appears on resolution even if a confirmed lunge occupies the arms. Captured snapshots reproduced the overlap in both orders and on a shared tick. Each popup now coincides with its own dagger.

## Shadow Dance visibility study

**[Live in the web playground](https://blackroad.brokenbutfine.xyz/playground?class=assassin).** Try **R** as the short left dagger rises. The purple ground rings and motes ease down to **40% of their usual opacity** as the crimson trail appears. The same burst keeps fading through recovery, so it cannot brighten again and suggest a second hit. The purple tint on the hero shows the buff for its full duration, leaving the space above the head clear.

Switch **Rings** off with **Shift+C** to hide both Shadow Dance ground circles. The purple tint and motes remain visible with **VFX** enabled. Toggling the circles back on during the burst resumes the fade at its current point.

The [effect style](../../../client-godot/scripts/world/ability_vfx.gd) selects the left grip and opacity. The [blade trail](../../../client-godot/scripts/world/blade_trail.gd) reads the equipped tip’s parent and the clip’s trail window. Both forms use the same rule. A right-hand strike alone leaves the burst at full strength.

For comparison, replay the same fight at normal playground zoom and then close up. Check the dagger just before frame 8, the single flash at contact and the fade on the way back to guard. At level 10 the study resolves **R** on the same tick as the left swing. At level 100 it resolves three ticks earlier. Switching forms with **V** should preserve the fade and contact.

## Dual wielding

The paired slash below is an earlier blade-size study. Use the three-hit study above for basic attack choreography.

[Watch the paired slash at full and quarter speed](drafts/dual_slash_test.mp4). The left side uses the original matching crescents. The right side tests a curved main blade at 82% of its original length along the shaft and a straight offhand blade at 34%. The proportions approximate the Jackal illustration. Both play the same 24 frames from `Attack_DualSlash` at the same point in time, first from the game angle and then from a three-quarter view. The right hand cuts at frame 9, followed by the left at frame 14.

This early test used the previous Blender model with its original hand sockets and guard, arm and torso poses. For each setup, 403 poses were sampled at half-frame intervals across idle, run, slash, dual slash, hit, death and the Shadowstep lunge. Triangle intersection checks on the posed blade surfaces found no contact with each other or the body and clothing meshes in those samples. The guards and grips were excluded.

For the playable pair, the [current rig](../../characters/assassin/character.py) binds each dagger to its own hand socket. When editing a transition, check clearance at the offhand shoulder and along the knees.

## Image sources

The built-in Imagegen tool used the [Mage ability sheet](../magician/abilities.png) as the layout and style reference for the icons.

<details>
<summary>Ability sheet prompt</summary>

```text
Create one square, edge-to-edge opaque 2x2 atlas of 4 new high quality fantasy RPG ability icons. The reference sheet shows our Mage's spells and only provides the exact 2x2 layout, painterly game style, contrast, composition and scale. REPLACE all of the artwork. One unique action per quadrant. Bold shapes and sharp beveled highlights, lots of impact, painterly facets and shadows, luminous cinematic highlights emerging from dark, richly colored backgrounds. Each individual square centers a large readable silhouette covering roughly 75 to 80 percent of its cell, with action extending to the edges. Readable even at 48px. Clearly separate quadrants, matching exactly at 50% width and 50% height. Four full square painted images, NO gaps, strokes, dividers, margins, letters, words, numbers, frame, captions, interface, logos or rounded edges. No gore.

This is the ASSASSIN's ability bar. Use these four completely different compositions.
TOP LEFT, Shadowstep. Side profile of a darting black hooded rogue with a glowing cool eye, lunging diagonally forward towards the right, trailing two transparent echoes of his hood and streaks of bright purple and blue shadow mist across midnight.
TOP RIGHT, Eviscerate. A single gleaming ivory crescent dagger with an aged brass hilt, a nearly white cutting edge outlined on a vivid scarlet arc of energy as it slashes diagonally through a dark red background. Graphic saturated crimson and obsidian. No body or blood.
BOTTOM LEFT, Fan of Blades. A fan of exactly FIVE gleaming throwing knives with bright silver points and dark grips, handles together near the bottom center, five sharp points spreading up and out evenly into a bright amber background with slender bright golden speed lines following the knives.
BOTTOM RIGHT, Shadow Dance. Two distinct silver curved daggers crossed in a bold X in the center, tips pointing up and out. A vortex of bright turquoise and cobalt wisps spirals around them against dark midnight blue. A glint of light shines where the blades meet.
```

</details>

Built-in Imagegen used the [original Assassin sheet](drafts/assassin_studies.png) as the reference for the Jackal. Separate generations used the [revised Jackal](jackal.png) as the sole reference for the Tomb Reaver and the Jackal Prince. Each generation requested a transparent background.

<details>
<summary>Jackal · starting Assassin</summary>

```text
Use case: identity-preserve. Edit only NUMBER THREE FROM THE LEFT in the supplied Assassin lineup, the adult HUMAN MAN with warm dark brown skin, black curls gathered into a messy high bun, short boxed beard and goatee, angular metal domino mask over his eyes, the large saffron scarf and curved dagger. Render that ONE selected character as his own polished isolated full body cutout in a 2:3 portrait. Absolutely remove the other three characters and all background. He is the human JACKAL, the starting playable Assassin in our fantasy party RPG. Keep the exact same distinctive face, expressive curls, high bun, loose lock beside his brow, narrow amber eyes, human ears, dark groomed beard, mask shape, lean agile proportions, wide planted stance and confident watchful gaze to viewer right. The same three-quarter view, shoulders at an angle, forearms apart. Keep every recognizable shape of his short layered coat, tall wrap collar, diagonal harness, belt with round disk buckle, narrow trousers, fingered leather gloves, wrap greaves and boots. Clean lean athletic build in light clothing. Absolutely no hood or cape.

Make ONLY these two important design changes.
1. A DARKER, stealthy palette. Keep the special chunky angular folded scarf with the short loose end but change the bright orange to a very deep, rich OXBLOOD CRIMSON cloth, with light across the beveled upper folds. Coat and boots are soot-black and midnight charcoal leather with a much darker burgundy lining and aged brass edging. Blue-grey shadows and chestnut highlights separate the layers. The angular mask around the eyes, small round buckle and fittings are old, muted bronze. Preserve visible skin, cheekbones and facial features. Deliberate readable contrast, rich colors and clear planes even in shadow.
2. Give him a SECOND small dagger. His right hand on the VIEWER'S LEFT stays LOW, holding the existing beautifully curved broad dark steel main knife with its bright golden spine, pointed diagonally down in front of his leg as in the reference. On the VIEWER'S RIGHT keep the same raised flexed arm. Close that formerly EMPTY raised hand around the dark grip of a SECOND distinctly shorter, compact parrying dagger. This short bright steel blade with tiny bronze guard angles upward and OUT to the right, clear of face and shoulder, visible negative space. Anatomically sound grip with the blade emerging above the thumb, small pommel below his fist. No crossing blades. Exactly two hands and two individual sharp dagger silhouettes. No extra weapons.

Match the game art painstakingly. Sophisticated hand-painted low-poly fantasy strategy hero with chiseled planar anatomy, angular facets on the face, big sculpted folds, polished metal edge highlights and deep cool occlusion. The same softly warm lighting from top left. Crisp clean edges, no diffuse glow. Usable 3D silhouette at small scale. Average height adult, around 6.3 heads tall. Keep one full figure centered with clear air on every side. Crown of bun at 7% of the 2:3 canvas, soles at 95%, comfortably fit both blades including the tips. Transparent background including all gaps, zero floor, cast shadow, dust, glow, smoke, lettering, labels, panels, watermark, props or extra figures. No blood or combat.
```

</details>

<details>
<summary>Tomb Reaver · boss</summary>

```text
Use case: stylized-concept. Transform the reference's themes of a bronze eye-mask, two knives and sharp folded scarf into a completely NEW epic undead Assassin dungeon BOSS, the TOMB REAVER. The reference is ONLY for the hand-painted, faceted rendering style and an echo of the two weapons. Entirely replace the human with this giant monster. ONE imposing humanoid jackal revenant upright on two legs. A massively built, towering supernatural executioner with a bent predatory stance, formidable broad triangular upper body and compact waist, two arms and two planted powerful digitigrade jackal legs. Three-quarter front view facing slightly toward viewer left, head lowered, staring into the viewer. Full head-to-toe centered 2:3 portrait, all of his ears, weapons and clawed feet inside the canvas. Change the pose, anatomy and costume. This must instantly read as a spectacular, menacing final dungeon boss at thumbnail size.

THE HEAD. A beast's striking elongated JACKAL SKULL of polished black obsidian with a long angular muzzle and two extremely tall, split, swept-back pointed ears edged in aged brass. A distinctive, intimidating sculpted funeral mask of worn old gold fitted to the black canine skull. Long pale fangs, carved cheekbones, sharp snout. An unnatural turquoise cold fire burns in both deep narrow eye sockets. A fan of black spiky fur behind the head. No human face or hair. No crown or headdress obscuring his ears. His different silhouette should still recall a distant, monstrous echo of the little eye-mask on the hero.
THE MANTLE. A magnificent enormous fan-shaped funerary collar of broad tapering ivory bone scales, dark petrol-green enamel, oxidized brass and heavy black stone spreads across his shoulders. A single large cracked turquoise lozenge shines through his sternum. Powerful faceted charcoal arms wrapped in ragged dark teal linen bands with thick engraved brass wrist cuffs. Terrifying as a massive blade-master, agile, not a tank. Weathered midnight teal loincloth over a dark belted layered kilt, torn indigo strips trailing very close behind his legs, turquoise and antique gold edges. Dark jackal calves and heavy clawed paws with brass ankle guards visibly planted in a deep braced stance. High contrast against the hero's red. No red cape.
THE TWO BLADES. Each of the two giant clawed hands grasps ONE short golden grip at his sides. One vicious broad blackened crescent sickle-knife per hand. Huge clean curving, sharply faceted blades with bone-white armoured spines and gleaming icy turquoise cutting edges. One raised diagonally outward at chest level, the other lowered angled toward the ground clear of his knee. Keep both weapons FULLY in frame and visually separate with negative space. Wide, dangerous, ready-to-strike stance, foot advanced. No extra arms, no floating weapons, no magic clouds.

Match the supplied hand-painted fantasy strategy RPG illustration precisely in material finish. Monumental weight, worn patina, square-cut low-poly surfaces, bold angular facets, sharp gilded bevels, rich cool shadow planes and a sculptural warm key light from top left. Graphic shapes with restrained local luminous accents only in the eyes, blades and core. No flat line-art or photorealism. One character isolated on genuine transparent background including holes in silhouette. Leave clear margins around every tip and claw. No dust, atmosphere, environment, ground, cast shadow, blood, gore, lettering, UI or other characters.
```

</details>

<details>
<summary>Jackal Prince · evolution</summary>

```text
Use case: identity-preserve. Evolve this specific playable Human Assassin into the master of his order, the JACKAL PRINCE. Paint a striking high-tier visual upgrade recognizable across the room, while keeping the EXACT same man's distinctive face, human ears, warm dark skin, natural golden eyes, short trimmed beard and mustache, loose black curl, messy high curly bun, angular eye-mask and lean physique. Preserve his precise scale, average height around 6.3 heads tall, same exact height from the crown of his hair to his boots, head angle, vigilant expression, planted stance, bent raised elbow, low knife arm and two-weapon silhouette. Full 2:3 portrait, all of him including clothing, weapons and hair visible. No hood or helmet. An agile master Assassin in mobile dark clothing. NO body growth, excessive bulky armor, added weapons or transformation into an animal.

MAKE THREE unmistakable large changes marking a class evolution.
1. The OXBLOOD MANTLE. His familiar folded red scarf now extends into a dramatic, wind-swept, split-tail half cape. One wide, angular, clean crimson banner flares behind his shoulder and arm to the viewer's left, sweeping down toward mid-calf, with black-to-wine lining and two long gilded zigzag hems. The other narrow tail folds behind the hip. Rich velvet crimson folds over night-black leather. Keep the air around each glove and blade, both elbows and forward leg free, silhouette clear. A small polished gold jackal-head clasp fastens his scarf. No magic or floating elements.
2. The GILDED MASK. Sharpen the existing little bronze domino into a striking polished antique-gold crescent eye-mask with two tiny swept points over his temples. Echo a stylized jackal's slanted ears. Keep his human face fully visible below the eyes and human ears intact. Oxblood leather breast-doublet over black layered trousers. Asymmetric black lacquer and burnished gold scale trim at ONE shoulder, like three overlapping pointed feathers. Slim gold-edged vambraces frame wrist movement. Replace the plain round belt buckle with an unmistakable gilt jackal's head in low relief on a black disk. Small deep garnet accents, contrasting deep warm charcoal and rich wine. Make him elegant and instantly identifiable.
3. The TWO FANGS. Both hands maintain their natural grips and HIGH–LOW asymmetry. His right hand at viewer left still carries the broad dark curved knife low across the thigh with a thick gilded spine. Give it a distinctive gleaming obsidian facet, an exquisite single ruby vein, and a little sculpted gold guard. His left on viewer right still holds a MUCH shorter bright parrying dagger pointing up and outward clear of his face. Give it the same inlays and gilded guard. Small crimson gemstones at blade bases. Keep the sharp silver rims visible at game scale. Exactly two separate weapons. No weapon effects, smoke or blood.

Same masterfully hand-painted strategy game miniature style with decisive chiseled angular planes, square-cut facial facets, deep cool occlusion between folds, warm sculptural highlights from top left, gold edges and controlled brush texture. Powerful clean shape language over tiny ornaments. Keep the ENTIRE figure including bun, feet, blowing mantle and knife tips INSIDE the canvas with a small clear margin. Single figure on true transparent background including gaps between limbs. Nothing else. No scenery, text, UI, ground, cast shadow, glow or frame.
```

</details>
