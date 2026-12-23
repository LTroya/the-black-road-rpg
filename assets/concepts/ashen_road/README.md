# Enemy lineups by combat map

The outpost is the safe starting town. Each lineup runs from common to elite to boss.

| Map | Direction | Fit with the current world |
|---|---|---|
| 1 · [The Ashen Road](../../../data/zones.toml) | [4 · Inkcap Choir](drafts/d_inkcap_choir.png) | Built for the level 2, 4 and 6 encounters. The existing quest and summoning IDs remain in use. |
| 2 · Forest study | [3 · White Hunt](drafts/c_white_hunt.png) | Tentative. Pale manes against dark trunks would suit the Cinderwood. The hounds need ground movement. Keep the existing flying encounters until their roles are settled. |
| 3 · Coliseum | [1 · Hollow Legion](drafts/a_hollow_legion.png) | Frame a sunken arena with terraces and a broken processional arch. The bell on the boss echoes the entrance. Reserve the current temple encounters until the map changes. |

The Amber Brood is available for a later zone. The second and third directions are art references. They leave the current world graph, levels and progression intact.

## The first three models

See the [playable Ashen Road](../../terrain/ashen_road/README.md) for the finished terrain, a camera tour and a live boss encounter.

![The Jackal and the Spartan flank a Cap Stalker, Gillblade and Cathedral Morel at game scale.](inkcap_lineup.png)

[Watch the Godot motion study](inkcap_choir.mp4) · [See the Earthshatter warning from the game camera](earthshatter.png)

The motion study plays the imported rigs in a studio. The Earthshatter still stages the same
models on the Ashen Road with the game's camera and warning ring. The [monster catalog](../../../data/monsters.toml)
keeps the encounter names and connects each one to its new rig.

| Level and encounter | Model and four views | Blender source | Game model | Basic contact / return to run |
|---|---|---|---|---|
| 2 · Grovekin | [Cap Stalker](../../characters/cap_stalker/cap_stalker_3d_preview.png) | [Source](../../characters/cap_stalker/cap_stalker.blend) | [GLB](../../../client-godot/assets/models/characters/rig_cap_stalker.glb) | 8 / 12 |
| 4 · Ashblight Grovekin | [Gillblade](../../characters/gillblade/gillblade_3d_preview.png) | [Source](../../characters/gillblade/gillblade.blend) | [GLB](../../../client-godot/assets/models/characters/rig_gillblade.glb) | 9 / 14 |
| 6 · Mossback Golem | [Cathedral Morel](../../characters/cathedral_morel/cathedral_morel_3d_preview.png) | [Source](../../characters/cathedral_morel/cathedral_morel.blend) | [GLB](../../../client-godot/assets/models/characters/rig_cathedral_morel.glb) | 10 / 17 |

Frame numbers start at zero and use 30 fps. All three have idle, run, one basic strike,
hit and death clips. The boss plants both fists on frame 28 of Ground Slam, releases its
stone on frame 32 of Boulder Toss and spreads its canopy on frame 31 of Roar for Rootquake.
The client stretches or shortens these wind-ups to match the server. Each Earthshatter
warning starts a separate Ground Slam.

## A · [The Hollow Legion](drafts/a_hollow_legion.png)

**Roadbound → Keywarden → The Gate That Walks.** The broken arch ties the boss to the ruined waystones.
The common has one low blade. The elite plants its shield and brings the axe over it. The boss lifts both
fists for Ground Slam and swings its bell before Rootquake.

For the coliseum, repeat the arch over the arena entrance. Refit the
[Spartan’s](../../characters/spartan_warlord/character.py) planted cut and forearm shield.
Keep the helmet, shield, blade and rear cloth separate for later guards. Use the
[Morel’s](../../characters/cathedral_morel/character.py) planted fist targets for the gate and the
[Echo Warden](../../characters/echo_warden/character.py) as a source for the bell.
Keep the hollow helmets distinct from the hero’s red crest.

## B · [The Amber Brood](drafts/b_amber_brood.png)

**Sap Thief → Amber Reaper → Resin Regent.** A bead of amber on the thief’s back hints at the
resin players can loot. A low pincer snap, a single high sickle cut and two enormous knuckles give each
rank a different attack shape. The Regent can scoop a rock with one claw and spread its shell before Rootquake.

Use the [Jackal’s](../../characters/assassin/character.py) alternating hand timing as a reference for the
Reaper. Its sickle joints and stance need their own poses. Start the Regent from Mossback’s weight shifts.
Keep shells, horns and resin sacs separate so later broods can grow charcoal plates and ember sacs.
Reserve the forked horn for bosses.

## C · [The White Hunt](drafts/c_white_hunt.png)

**Cinder Hound → Masked Alpha → The Old Hart.** The hound coils low to bite. The alpha raises
its pale mane and strikes with a paw. The bear rears up for Ground Slam and tips its antlers back to roar.

For a forest, use one four-legged rig for the hound and alpha. Vary the ears, mane,
muzzle guard and harness. Fit the bear's paws and weight shift separately. The
[Morel's](../../characters/cathedral_morel/character.py) two-hand lift and impact timing
can guide a rearing strike. The Cinderwood's current flying enemies still need their
own takeoffs, dives and landings.

## D · [The Inkcap Choir](drafts/d_inkcap_choir.png)

**Cap Stalker → Gillblade → Cathedral Morel.** A drooping cap, a pair of raised fans and a
tiered canopy mark the ranks. The stalker hooks forward. The elite turns one shoulder back for its
sickle cut. The giant opens its gills before Rootquake and folds them during recovery.

The [Cap Stalker](../../characters/cap_stalker/character.py) defines the mask, gills, spore chains,
root bundles and shared motion controls. The stalker and [Gillblade](../../characters/gillblade/character.py)
use the [Jackal's torso motion](../../characters/assassin/refs/motion.csv). The elite's petals follow
the same four hem controls as the casters. The [Cathedral Morel](../../characters/cathedral_morel/character.py)
uses [Spartan motion](../../characters/spartan_warlord/refs/motion.csv) with a heavier 26-frame gait.
Its moving fans take their cue from the Blight Keeper's opening bloom.

For a later colony, inherit the closest body and replace the cap, gills or sickle.
Keep the existing impact and recovery cues for the same reach. Recheck contact against
the monster's attack range if the proportions change. The three Blender builds used
local geometry, pigment and motion with no paid mesh or animation jobs.

## Animation checks

- Refit compatible source motions to each body with the [character kit](../../characters/README.md).
  The [Cinderling](../../characters/cinderling/character.py) is an existing example of reuse in the next zone.
- Compare the chosen shapes with the Spartan and Jackal at both game camera angles. Check the first
  quick shapes before a full build. Keep red warning circles visible, including when summons crowd the boss.
- Give each basic attack a single contact. Check the shorter wind-ups at 50% and 25% health
  and the three separate impacts of Earthshatter against the [encounter timings](../../../data/monsters.toml#L151).

[Image generation prompts](drafts/README.md) · Built-in Imagegen · 1774 × 887 PNG per lineup
