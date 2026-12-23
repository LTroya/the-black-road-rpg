# Playground terrain studies

[Open the comparison](index.html) · [Current Godot floor](current.png) · [Camera reference](layout.png) · [Spartan art direction](../../spartan_warlord/README.md)

**[A · Lion Court](a_lion_court.png)** is the selected playground direction. The worn slate keeps the floor quiet around the heroes. Save **[B · The Old Road](b_the_old_road.png)** for open-world exploration. The foundry and the terrace remain alternate studies.

| Study | Ground | Detail to check |
| --- | --- | --- |
| [A · Lion Court](a_lion_court.png) | Worn slate and a broken brass octagon | The brass follows the bevel on the Spartan’s shield. Check how easily the red warning separates from the warm stone. |
| [B · The Old Road](b_the_old_road.png) | Packed earth with a few stubborn rows of paving | The diagonal suggests a journey through the forest. Look for the Archer’s gold cloak against the sunlit road. |
| [C · Cinder Foundry](c_cinder_foundry.png) | Anvil-shaped iron plates over black basalt | Bright spells have a cool, dark backdrop. Check the Assassin’s silhouette near the iron seams. |
| [D · Tideglass Terrace](d_tideglass_terrace.png) | Pale shell-shaped slabs and turquoise mosaic | The dark heroes stand out. Check the Cleric’s sleeves and staff over the lightest stone. |

## Comparing the four

Open [index.html](index.html) directly in a browser from this checkout. It uses the six transparent cutouts from the [Heroes gallery](../../../../crates/control-plane/resources/images/codex/catalog.json) and works offline.

- **Inspect** opens a single terrain. Choose a hero and click the ground to move them. The position carries over between views. With the floor focused, the arrow keys move the cutout and Enter resets it.
- **Compare** starts with the current playground on the left. Pick a surface for each side and drag the divider. **Zoom** enlarges the same area of both images.
- **Ground Slam** draws the Mossback Golem’s 4 m warning in the center. The fill grows for 1.6 seconds, then holds for inspection. Toggle it off and on to replay it. Reduced motion shows the filled ring immediately.

These are 2D studies. The front-facing heroes give an approximate scale reference. Their lighting and pose stay fixed. Mouse placement does not test collisions. The comparison runs independently of the game and has no effect on combat.

## Camera and materials

The [current floor](current.png) is a Godot render of the [playground scene](../../../../client-godot/scenes/zones/playground.tscn) with the HUD and actors removed. The [layout reference](layout.png) uses the same shot with a plain floor to keep the generator from repeating the compass rose. The camera uses the playground’s 44° pitch and 44° field of view at 20.2 m, pulled back from 14.7 m to show all four braziers.

The capture uses the [playground obstacles](../../../../data/zones.toml) at x = ±6.8 m and z = ±4.8 m. The paintings approximate those positions. The overlay follows the projected circle from the same camera and uses the [warning colors](../../../../client-godot/scripts/ui/telegraph_ring.gd) and [first-phase timing](../../../../data/monsters.toml). The illustrated walls, vegetation and water are visual proposals.

The four original PNGs measure 1586 × 992 pixels. For a playable build, keep the floor, braziers and outer scenery separate so the camera can move and spell effects can follow the ground.

## Image prompts

Built-in ImageGen created each direction separately. The first reference was the [camera layout](layout.png) and the second was the approved [Spartan lineup](../../spartan_warlord/spartan_lineup.png). Each request used the shared prompt below with the matching passage substituted for `{{brief}}`.

<details>
<summary>Shared prompt</summary>

```text
Use case: style-transfer / original game environment concept. One beautiful full-bleed landscape 16:10 image for the Black Road RPG terrain review. Produce a FINISHED, hand-painted 2.5D action-strategy RPG environment plate, as if looking down into a playable, lovingly sculpted fantasy map with the HUD off. Image 1 is the camera and spatial blockout to repaint from scratch. Precisely preserve its elevated three-quarter top-down camera, scale, unobstructed central ground, perspective, cropping, and locations of all FOUR short upright braziers (foot points at 28% / 35%, 72% / 35%, 19% / 75%, 81% / 75% of the canvas). Retain exactly these four obstacles. Completely redesign every single material and sculptural shape including the braziers, and reimagine the boundary. Image 2 is a binding STYLE reference only: the approved original heroes' chunky square shape language, angular chiseled planes, exaggerated hand-cut bevels, painterly color breaks and gouges. Bring their level of art direction and craftsmanship to the ground. Absolutely NO characters, animals, warriors, shields, weapons, figures or faces in the arena.

ART DIRECTION
{{brief}}

COMPOSITION
This image is about the terrain and its tactile surface; design it on purpose, do not leave a blank floor. A typical standing hero will be only as tall as one fire post, use it as scale. Edges get rich details, center gets the most carefully designed interlocking materials with wider, calmer value shapes and low contrast joints so units and spells can be read. Substantial volume even on a flat floor. Visible hand-painted facets on all the planes, exquisite chipped bevel highlights, small painted surface breakup following the forms, contact shadows and restrained atmospheric color. Keep it sharp and richly colored across the frame. Show only the play area and its fringes from the reference camera, no horizon, no sky, no dollhouse base, no miniature floating island, no outer frame. Avoid realistic photography, asset-store PBR, random noise, tiny repetitive grids, cartoon outlines, flat vector graphics, extremely simple untextured low-poly placeholders, overly shiny plastic, bloom and depth blur. No typography, icons, compass, UI, labels, collage, border, people, enemies, target dummies or spell effects. One complete environment, gameplay angle.
```

</details>

<details>
<summary>A · Lion Court</summary>

```text
A weatherbeaten Spartan officers' training terrace in late afternoon, here called LION COURT. The surface is the hero. Great broad warm grey-blue slate pavers in a staggered running bond with visibly chamfered chipped corners, softly polished tracks of foot traffic, weather stains, sandstone grit in low joints. In the paving, one large elegant broken octagonal border of antique dull inlaid brass, echoing the raised shield edges and stepped shoulder plates in the reference. Interrupted diagonal blade-shaped keys at the eight corners, unevenly abraded by generations of boots. The octagon rests flat in the middle 55 percent of the ground, surrounding a quiet unadorned center made of the same slate. NO centerpiece or pictogram. Four handsome squat stepped basalt braziers with battered bronze splayed rims and small amber flames, oxidized bands on the bases. At the very edges a faded oxblood standard and its torn twin hang from crumbling sand-colored fluted square piers, one carved leonine relief in the low retaining wall across the upper edge, sparse sunlit dry amber grasses, straw leaves blown to margins. Traces of amber valley haze through gaps in the parapet, no horizon. Strong contrast between cool slate middle and the tarnished gold and muted red of the periphery. Warm raking light from the upper left, long soft-square shadows over the margins. Evoke disciplined classical fortifications and years of hard use. Richly hand painted. No generic round magic sigil, no bullseye, no neat checkerboard.
```

</details>

<details>
<summary>B · The Old Road</summary>

```text
THE OLD ROAD, an ancient procession road disappearing into a mossy, wild oak forest. A broad, flat irregular strip of packed warm umber soil with worn wheels' grooves, skittered chips and embedded broken green-grey flagstones crosses the playable field on a slight diagonal from wider bottom-left toward upper right. It is a large open clearing. A few strips of long RECTANGULAR heavy stone pavers survive, flush with the dirt in interrupted staggered courses like the straps of segmented armour, with bare earth across most of the center. Soft mossy irregular pavement edges taper away into low burnt-gold grasses and lively layers of clumps of fern, little ochre fallen leaves and quiet blue shadows. Rich saturated forest-green canopy clustered just at edges. Huge angular roots grip the sides of tumbled square pier foundations and an ancient toppled carving at extreme upper left, dry-laid low stone verge across far edge, sun through branches produces broad quiet swathes of broken warm sunlight coming from upper left. Four separate braziers here are squat hand-cut mossy square boundary posts with beautifully hammered bronze iron fire-baskets, small honey-colored flames. Through gaps at the very top a misty teal forest recedes. This feels like the first wilderness road you would fight on in a mythic journey. Nature is reclaiming masonry. Ground is the focus, three quarters of the image. Keep vegetation and vertical shapes concentrated at the outside. No circle, no center emblem, no target, no geometric arena outline, no steps through the play field.
```

</details>

<details>
<summary>C · Cinder Foundry</summary>

```text
CINDER FOUNDRY, a suspended forging floor over a deep volcanic cleft, restrained, powerful and ruinously heavy. The ground design is a wide uninterrupted apron of dark graphite and muted plum iron with the shapes of an ancient smith's anvil and the layers of the middle warrior's armour from the style reference. Huge broad bevel-cut square and trapezoidal forge plates alternating with near-black cracked basalt, interlocked along two oblique recessed bands of rusted metal plates, each with a few square bronze pin-heads. Softly painted slag, hammering scars and hazy blue-purple reflected skylight across the cool, lighter charcoal center, smooth and calm underfoot. Very different chunky shapes and overlap shadows, readable at game scale. No circular motif. Beyond the playable margins two angular cuts expose small wedges of glowing molten orange liquid deep below the floor. At the extreme side and upper borders, cropped mammoth iron chain links, one huge toothed dark flywheel, broken black extrusions and stepped fortress abutments silhouetted against firelight. Four matching compact braziers shaped as blackened thick, tapered, iron furnace vents with faceted copper collars, small gold fire visible through the mouths, warm highlights close to their bases. Strong cold light from upper left, ember reflections only at outer margins. Let deep steel violet and muted wine blacks dominate, with restrained warm glints. Absolutely no lava crossing playable floor, no fire-colored cracks in the middle, no machinery over the main field. Keep central shadows open and mid-valued, not pitch black. No sci-fi.
```

</details>

<details>
<summary>D · Tideglass Terrace</summary>

```text
TIDEGLASS TERRACE, a bright sea-worn marble sanctuary where turquoise tidal water has overtaken the outermost edges. Sheltered sunlit Mediterranean light. The hero is the tiled floor. Opalescent pale sand and muted blue-grey limestone pavers cut into a few broad, staggered, asymmetrically interlocking fan shapes, small terraced fragments of blue-green glazed tile mosaic at the seams toward the perimeter, echoing overlapping feathers and the lion's mane from the reference. Give the surface bevels, chipped edges, weathered shell fossils, occasional slick patches where tidewater just receded. Two broken bands of muted teal tesserae arc across opposite corners like a section of an enormous shell, flush with the ground. The middle is a quiet field of worn silver-beige stone in broad shapes with soft cool shadows, no central feature. Four squat patinated copper bowls perched on weighty ivory stepped stone pilasters, little honey flames. At the far upper and side borders, a broken coastal balustrade, fragments of fluted marble plinths and hunks of coastline rock reveal calm clear deep jade water with simply painted faceted ripples; pale foam licking ruin edges and a few scattered coral-pink petals from a gnarled flowering branch at the very top right. Strong cool turquoise cast shadows, crisp warm edge light from upper left. Natural bounce from the sea, no glow or bloom. The water is strictly outside the floor. No dividing river, no bridge, no center circle, no magic glyph. Airy with enough contrast for pale characters.
```

</details>
