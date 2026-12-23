# Hero effects

[Try the Cleric](https://blackroad.brokenbutfine.xyz/playground?class=cleric) · [Pause a skill in Heroes](https://blackroad.brokenbutfine.xyz/heroes?class=cleric&animation=q) · [Clip and cue index](../characters/ANIMATIONS.md)

The 24 active skills share one set of editable effects across the six heroes and their evolutions. The [Godot client](../../client-godot/scripts/world/hero_effects.gd) and the [Heroes viewer](../../crates/control-plane/resources/js/codex/heroEffects.ts) read the same shapes, colors and timing. The gallery uses a compact stage and a sample target. Check actual reach, interactions, boss tells and damage in the playground.

## Start with the action

1. Watch the weapon, hand or staff at gameplay zoom with effects off. Find the contact or release frame in the rig’s `extras.impact_seconds`. Look at both forms and at the moment the player can move again.
2. Decide what the player needs to see first. Use one dominant shape, a short bright core and a quieter tail. Draw a heal upward from the recipient, a cut across the contact point, a line along its aim. A player should be able to tell them apart without relying on color.
3. Keep hands, faces, foot placement, target health and the next attack readable. Check both pale and dark ground. Leave continuous warning circles to dangerous mechanics. Use a broken edge, a few rays or a sparse field to show a friendly area. Avoid full-screen flashes and permanent ornaments over the head.
4. Start with the existing motion, sockets and shapes. A different width, tint, density or fade rarely needs a model or animation. Compare one change at a time on the same replay. Follow [Before spending credits](../characters/README.md#before-spending-credits) if a source is genuinely missing.

| Hero | What distinguishes the four skills, in Q W E R order |
| --- | --- |
| Spartan | Bronze shield chips, a broad descending crescent, a broken wave of flame, a shield bearing the lambda |
| Cleric | Eight gold rays with mint lifts for allies and gold sparks at enemies, a narrow healing spiral, a focused sunbeam, unfolding ivory wings |
| Assassin | A violet step, crossed crimson cuts, a spread of knives, low purple wisps that leave both blades visible |
| Mage | Blue crystals, a falling ember and cracked ground, a narrow ice spear, a twisting violet aura |
| Archer | A straight green streak, targeting chevrons, falling barbs, a charged red shot |
| Warlock | Three violet hooks, a thorn blossom, threads of green light, a hooked scythe |

## Event and timing contract

- Give each active skill a stable `vfx_id` in [abilities.toml](../../data/abilities.toml). Use its hook for the art and its ability ID for clip lookup. Keep display names translatable. The server owns target selection, area, line, hit list, resources, damage, healing, statuses, cooldowns and attack cadence.
- `AbilityCastStarted` can open a wind-up. Its age runs from 0 to 1 over the actual cast. For a direct spell, follow the target instance with `WorldEntity.spell_focus` until release. A ground cast stays at the chosen point if the target moves. `CastInterrupted` removes the wind-up. Never show a hit, heal, refund, resurrection or damage number from that anticipation alone.
- `AbilityResolved` supplies the caster, origin, position, radius and targets. [MainClient](../../client-godot/scripts/main.gd) aligns presentation with the clip. Instant skills may need to wait for the pose. A completed cast already spent time winding up. Use one clock for a skill's art, popup and meter. Keep unrelated periodic ticks independent. Ignore stale callbacks after a room reset or target replacement.
- With a mixed area skill, show one field and place small accents only on the server-confirmed recipients. Dawn Sanctuary has a ground sun, a mint lift per living hero and a gold hit per enemy. Never pick extra targets by checking a local radius.
- For basics, use one visible impact per confirmed event. A ranged marker launches the projectile. Arrival presents the hit even with VFX off. Follow the [active weapon socket and tip](../characters/README.md#basic-attacks-at-different-speeds) for a melee trail. The Spartan hits at frames 10/9/9, the Jackal at 8/8/9, right–left–right at 30 fps. Clip names alone cannot identify the active hand.
- An instant buff may overlap an already confirmed basic. Shadow Dance keeps the dagger animation and reduces the purple burst to 40% at the peak of the short left cut. The status tint follows server state. Avoid giving a decorative tail its own combat meaning.
- Keep essential warnings on their own layer. **VFX** hides optional effects. **Shift+C** hides cosmetic rings, including Shadow Dance rings. **C** toggles the HUD and overhead markers. A boss warning must remain visible with all three off.

## Author and bake

From the repository root, edit [hero_spells.py](hero_spells.py). Reuse [motifs.py](motifs.py) for flares, lifts, trails and fields. Put new reusable geometry in [geometry.py](geometry.py). Seed any scatter so a repeated bake and a scrub back to the same frame are deterministic.

Each `spell(stage, windup=…, …)` assigns one mesh to each anchor it uses. The stage selects framing in the gallery. The anchors drive placement in Godot. Keep the two phases separate. A wind-up uses normalized cast time, while the second phase uses seconds from the cue. Each vertex has a start, peak and end position plus an optional hold at peak. Ease toward these poses and taper both edges of ribbons. Let the effect fade into the next readable pose.

| Anchor | Coordinates and use |
| --- | --- |
| `body` | Caster origin at the start of the effect, in metres |
| `point` | Resolved point in metres. Direct hostile hits and wind-ups place the one-metre focus at the visible surface of the target |
| `field` | Ground centre, with one horizontal unit per radius and vertical distances in metres |
| `fan` | Caster origin with local +Z aimed down the cone. Horizontal size scales with reach |
| `ray` | Local +Z from release socket to destination, normalized from 0 to 1. Self casts skip a zero-length beam |
| `hit` | One per confirmed hostile on the visible board or torso, using `weapon_contact` |
| `ally` | One per confirmed friendly recipient of `ally_heal`, at the feet |

```sh
python3 assets/vfx/bake.py
python3 assets/vfx/bake.py --check
python3 scripts/bake-hero-animations.py --check
```

Keep both baked files in [client-godot/assets/vfx](../../client-godot/assets/vfx/) with their source. The checker verifies coverage, phase, placement, mesh budget and byte-for-byte reproducibility. If a skill name, roster or source clip changes, also [refresh the animation index and client data](../characters/README.md#refresh-the-gallery).

### Performance and portability

- Budget up to four distinct anchors per phase, 2,000 triangles per mesh and 1.7 seconds of post-contact art. Wind-ups stretch to the cast. A per-recipient layer draws once per target, so keep bursts small and put the expensive shape on a single anchor. Watch transparent overdraw in a pack.
- Cache immutable meshes. Share one shader material per cast. Only age and intensity should change each frame. No dynamic lights or shadows for these additive layers. Free the effect and its tween on completion, interruption or reset.
- Format v1 stores little-endian attribute planes in the order peak position (3 floats), peak interval (2 floats), start and end poses with times (4 floats each), display-space RGBA (4 bytes), then unsigned 32-bit indices. The per-vertex cost is 56 bytes before indices. Keep the [Godot shader](../../client-godot/assets/shaders/hero_effect.gdshader) and Three.js shader in step. Check mesh bounds over the whole motion, especially overhead wind-ups.
- The web viewer loads the binary when the animation dialog opens. If it fails, the raw clips remain playable. Keep the Vite, Docker and Godot export paths in sync. Test an actual WebGL 2 export for packed files, vertex attributes, depth and blending.

## Review before merging

1. In **Heroes**, compare both forms with **V**, scrub backward through the marked pose and toggle **VFX** on the same frame. Check the studio, 44° camera, profile, phone width and reduced motion. Leave the playhead and camera alone when toggling art.
2. In **Playground**, start at level 10 with a dummy. Check a single target, two targets on the edge, a miss, a pack and a large boss. For support spells also use **Allies** with wounded, fallen and hostile actors. Interrupt long casts by moving. Confirm a reset clears effects.
3. Check both forms at normal and high attack speed. Include 30, 60 and 144 Hz presentation, a slow frame crossing contact, stopping, movement, target changes, a mid-swing swap, the 3→1 loop and buffs starting or ending near contact. Recheck with effects and rings off. Count each confirmed basic once.
4. Check a moving ally and a large enemy at 40% and 65% through a charge. An aim point at the model origin can bury markers in a shield or board. Move the target out of a ground cast and verify that the ground effect stays put.
5. Verify gameplay independently of the art. Run `mise exec -- cargo test --workspace`, the [Godot regression and live playground tests](../../client-godot/README.md) with JSON and MessagePack, and the control-plane type check, build and Node tests. Check the exported web game and browser console. Record any missing coverage, the build tested and whether it is local or live.
