# The Ashen Road

First combat map · Levels 1–12 · [Godot scene](../../../client-godot/scenes/zones/ashen_road.tscn) · [Overhead view](../../../crates/control-plane/resources/images/maps/ashen-road/overhead.webp) · [Watch the 21-second tour](../../../crates/control-plane/resources/images/maps/ashen-road/tour.mp4)

![The Spartan at the crossroads, with the blue waypoint to the left and the two watchfires beyond it.](../../../crates/control-plane/resources/images/maps/ashen-road/crossroads.webp)

## Play the map

Open the [control-plane wiki](https://blackroad.brokenbutfine.xyz/maps/ashen-road) to inspect the 17 landmarks, view the enemies and check quest requirements. [Play solo](https://blackroad.brokenbutfine.xyz/maps/ashen-road/play) opens a temporary room with the same terrain and combat. Choose a hero and level before entering. Leaving the room ends the run.

[Connect Godot to the game server](../../../client-godot/README.md#with-layer-2-cratesgame-server) through the standard `/ws` guest session. With the default zone, the hero arrives at the crossroads. **M** opens the map. Click a destination to walk to it and press **S** to stop. **T** walks back to the blue stone and opens the travel menu. The [outpost](../sanctuary_town/README.md) is one waypoint away.

- The valley measures 160 × 160 m. Fourteen camps occupy distinct clearings, from the Cinder Watch in the top left to the Last Vigil in the lower right. Camp centres are at least 29 m apart. A group can be pulled without engaging its neighbours.
- Start with the west ruins and the fallen bell. Each has three Cap Stalkers. Clear both for the Grovekin kills in Thin the Grove.
- Six camps include a Gillblade. Two are along the inner eastern trail and four guard the outer circuit. Follow the kilns or the bone garden to reach the upper half of the valley.
- Follow the paving toward the bottom of the map to the two watchfires and eight choir stones. The circular floor leaves an eight-metre radius clear around the boss spawn.

The [Inkcap Choir](../../concepts/ashen_road/README.md) supplies the models. Their in-game names remain Grovekin, Ashblight Grovekin and Mossback Golem. The tour stages the hero and enemies in Godot. The [seven-second dodge](../../../crates/control-plane/resources/images/maps/ashen-road/dodge.mp4) shows a level-six Spartan stepping clear of Ground Slam and returning to attack during the golem’s recovery. Both the clip and the warning below come from live game sessions.

![The server's red Ground Slam warning on the brass inlay, with the player inside its radius.](../../../crates/control-plane/resources/images/maps/ashen-road/ground-slam.webp)

## Change the layout

[The zone catalog](../../../data/zones.toml) owns the spawns, waypoint, solid obstacles, scatter seeds and clear lanes. Rust expands the scatter and handles navigation. The [zone script](../../../client-godot/scripts/world/ashen_road_props.gd) builds one prop per obstacle in the server's `Welcome`. The editor reads the same layout from the offline catalog when available. Choosing **Local Mock** in the client still starts in town.

For art changes, use Godot 4.7 and Python 3.11 or later. From the repository root run the following commands. The first updates the editor's obstacle preview and other generated client data. The second writes the terrain assets. Players only need the built game.

```sh
python3 scripts/bake-client-data.py
godot --headless --path client-godot --script ../assets/terrain/ashen_road/bake.gd
godot --headless --path client-godot --import
mise exec -- cargo test -p rpg-core ashen_
mise exec -- cargo test -p game-server each_ashen_camp_can_be_pulled_on_its_own
godot --headless --path client-godot --script res://tests/run_tests.gd
```

Keep the four outputs in [the client terrain directory](../../../client-godot/assets/terrain/ashen_road/) with the source swatches `earth.webp`, `grass.webp` and `slate.webp`.

| Output | Where to edit |
|---|---|
| `field.png` and `chart.png` | [field.gd](field.gd) follows the waypoint, lanes, camps and boss. The ground shader reads soil, blight, light and ash from RGBA. Both maps place live markers over the chart. |
| `landscape.scn` | [paving.gd](paving.gd) builds the road and choir floor. [rim.gd](rim.gd) closes the valley beyond the playable edge. [verge.gd](verge.gd) plants [undergrowth](undergrowth.gd) in 10 m patches. |
| `relics.res` | The mesh library combines [ruins, banners, watchfires and the waypoint](relics.gd) with [trees, fungi, rocks and standing stones](grove.gd). [Kilns, spires, ribs and other landmarks](landmarks.gd) distinguish the camps. Each mesh records its base dimensions for scaling to server footprints. |

Keep the paving below the warning rings and leave only the ground collider clickable for movement. When moving the boss, move the spore emitter in the scene too. The straight causeway and gate run along X = 0. A route change that bends the paving also needs edits to [the bake](bake.gd).

## Reuse in later zones

[The geometry helpers](../sculpt.gd) build meshes from contours, spines and painted faces. The shared [surface shader](../../../client-godot/assets/shaders/ashen_surface.gdshaderinc) uses UV.x for light emission and UV.y for wind. The [shared bake](../terrain_bake.gd) reads the zone catalog and writes packed scenes. The [scenery base](../../../client-godot/scripts/world/sculpted_zone.gd) places collidable props, matches shadows to their footprints and configures the waypoint. Each zone can supply its own `map_texture` metadata and implement `style_waypoint` and `reveal_hero`. The latter fades tall scenery where it would hide the local hero. Existing zones keep their default map and stone until they opt in.
