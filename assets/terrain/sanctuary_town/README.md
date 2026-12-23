# Sanctuary Outpost

Safe town · [Guide](https://blackroad.brokenbutfine.xyz/maps/sanctuary-outpost) · [Play solo](https://blackroad.brokenbutfine.xyz/maps/sanctuary-outpost/play) · [Overhead view](../../../crates/control-plane/resources/images/maps/sanctuary-outpost/overhead.webp) · [18-second tour](../../../crates/control-plane/resources/images/maps/sanctuary-outpost/tour.mp4)

![Lantern Court, the market awning and the training yard](../../../crates/control-plane/resources/images/maps/sanctuary-outpost/cover.webp)

## A first visit

Heroes arrive on the sun mosaic at the centre of the 48 × 48 m island. Open **M** and choose a numbered destination to walk to it. Use **F** at the counter or select its on-screen button. Solo visitors can inspect the five counters and practise in the yard. Saved heroes open the same tabs they can reach with **I**.

| Stop | Action |
| --- | --- |
| Wayfarers’ Hall | Review quests and claim rewards. |
| Lantern Market | Buy supplies and sell gear. |
| Treasury | Move items between the backpack and bank. |
| Sunforge | Learn a profession or craft a recipe. |
| Commission board | Arrange commissions and browse work orders. |
| Training yard | Target and attack the practice dummy. |

Press **T** to walk to the blue crystal near the striped stall and choose [The Ashen Road](../ashen_road/README.md). The four bridges frame the town. Zone changes use the waypoint.

## Layout and artwork

[The zone catalog](../../../data/zones.toml) owns the boundary, waypoint, six service positions, walking lanes and solid footprints. The practice site sets the dummy's spawn. The [scene](../../../client-godot/scenes/zones/sanctuary_town.tscn) loads packed scenery, and the [zone script](../../../client-godot/scripts/world/sanctuary_town_props.gd) lights the lamps and forge and displays service names. Keep counter positions in front of their buildings so the hero can reach them. The service names, hints and map locations also feed the control-plane guide and offline client.

| Output | Sources |
| --- | --- |
| `field.png`, `chart.png` | [Field](field.gd) follows the paths and the yard. The client overlays live markers. |
| `landscape.scn` | [Paving](paving.gd), [gardens](garden.gd) and [ramparts](ramparts.gd) shape Lantern Court, the training circle, four gates and the riverbank. |
| `outpost.res` | [Buildings](buildings.gd), [trades](trades.gd), [square](square.gd) and [town kit](town_kit.gd) supply roof variants, shop furniture, trees, the fountain and lamps. |

The [offline bake](../terrain_bake.gd) and [client scenery](../../../client-godot/scripts/world/sculpted_zone.gd) are shared with the road. Keep the ground as the only input surface. Leave room between roofs and signs when checking the gameplay camera.

## Rebuild and test

Use Godot 4.7 and Python 3.11 or later from the repository root. Keep the four generated resources in [the client terrain directory](../../../client-godot/assets/terrain/sanctuary_town/).

```sh
python3 scripts/bake-client-data.py
godot --headless --path client-godot --script ../assets/terrain/sanctuary_town/bake.gd
godot --headless --path client-godot --import
mise exec -- cargo test -p rpg-core town_services_and_bounds_must_be_valid_even_without_scenery
godot --headless --path client-godot --script res://tests/run_tests.gd
```

The [live map test](../../../client-godot/tests/e2e_map_run.gd) travels from the road, walks to the training yard and Lantern Market, and checks the way back.
