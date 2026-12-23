# Black Road inventory and hero windows

[Open the interactive review](index.html) · [Read the illustrated guide](views/design-guide.pdf) · [Watch the one-minute walkthrough](views/walkthrough.mp4)

**Start with Lion Court for the inventory and hero sheet, and Wayfinder for combat notifications.** In the bag, the player needs to see what a drop replaces. During Ground Slam, they need to see the ground. Keep the painted items in both places so the hood in a notification is recognizable in the backpack. Borrow Wayfinder’s placement and grouping, then check the painted silhouette at 24 px before choosing the smallest icons.

These are offline design proposals. No account, live match or server is involved. Open the HTML in a browser with the checkout intact, or use the [self-contained export](../../../target/inventory-study/Black-Road-inventory.html) after packaging. The four choices keep the same item, loadout and pending points when switching designs.

## Four directions

| Direction | What it makes easy | Cost | What I would keep |
| --- | --- | --- | --- |
| [A · Lion Court](views/lion-court.webp) | Inspect eight equipped pieces, a 30-slot grid and one proposed change in the same window. | A large centered window obscures combat. | The hero on the left, the bag in the middle and one focused action area on the right. |
| [B · Wayfinder](views/wayfinder.webp) | See the center of the battlefield while inspecting a drop in a 454 px drawer. | Two-tone symbols are harder to distinguish within a family of rings or boots. | A compact, temporary card with a separate, recoverable log. Show an item name on focus. |
| [C · Road Journal](views/road-journal.webp) | Read full names beside ink drawings and trace a missing recipe material to its source. | Seven entries per page make a full bank slower to scan. | The recipe book, named ingredient rows and the link back to the exact stack. |
| [D · Starfall](views/starfall.webp) | See which pieces are worn and what the next set tier unlocks. | The orbit takes up the whole view and is less efficient for ordinary supplies. | The explicit active and pending tiers. Save the complete orbit for a set or collection view. |

### Try these decisions

1. Open **Current UI** on Inventory or Loot to see the [current Character window](field/current-hero.webp) or [current notification](field/current-loot.webp). These are native Godot captures with an offline fixture. At 1440 × 900 the Character window extends past the bottom of the screen.
2. In **Inventory**, select **Details** beside the Plumed Pyre Crown. The Grovewarden Hood finishes a four-piece set. It adds 20 attack power while costing 10 armor, 60 maximum rage and 7 spell power. The item and attribute changes alone cost 27 spell power. The new tier restores 20, taking the hero from 148 to 141.
3. Select **Review binding** and cancel. Confirm on a second attempt to see the old item return to its storage slot. The example freezes a fresh 15-minute party window. Equipping closes it. Higher-level equipment shows its requirements.
4. Open **Hero stats**, stage three points, change class or direction, then undo or apply. The table changes from base, gear and total to current, pending change and total. One point of agility is enough to see the 0.004 attack-speed change in this example.
5. In **Loot**, enable **Four kills** and **Ground Slam** and press **Replay**. Four personal rolls arrive 760 ms apart. Repeated materials share a count. After the last roll the card holds for 5.5 seconds, then fades over 0.5 seconds. Open **Recent loot** and select a reward. The danger ring is a fixed visibility test, independent of the loot sequence.
6. In **Crafting**, inspect the missing Titan Core Shard for the Adamantium Greatsword. The fixture has one of the two required shards, in the bank. Inspecting the owned copy of a result shows the existing item, whose binding can differ from a newly crafted output.
7. In **Icons**, switch among 24, 36, 48 and 64 px and try grayscale. Compare the two red draughts, the three rings and the different chest pieces. A and D share the painted sheets. B uses custom SVGs. C uses a separate ink drawing for every item. The guide puts all three treatments side by side on pages 9 and 10.

**Controls.** Use 1–4 to switch designs, I for inventory or the highlighted drop, H for hero stats, L for loot, C for crafting, O for icons, R to replay loot and Escape to dismiss. These are review shortcuts. **Compare** shows the same moment four ways. **1:1** allows panning on small screens. **Reset** restores the example. **Solo run** starts a separate, temporary fixture with an unlimited belt and no bank or crafting.

## What the study models

The [scenario](scenario.json) has one example of every current template across eight worn slots, 18 backpack stacks and 11 bank stacks. It is a fixed example made for the review. The [Rust exporter](../../../crates/rpg-core/examples/inventory_study.rs) reads the workspace catalog, validates equipped slots and requirements, and calls the existing stat, binding, progression, belt, equipment and loot functions. The [generated data](catalog.js) contains all six classes, 16 equipment combinations and 20 ways to leave or spend three points. Each of the 1,920 cases has a matching calculation with set tiers disabled so the comparison can explain their contribution.

The hero art and ability icons come from the project’s existing codex. [The Godot capture script](capture.gd) uses the zone, rigs, camera and warning ring from the client. The hero illustration stays in its original outfit when equipment changes. The battle images are stills. Health and resource fractions are illustrative. The notification replay never duplicates drops in the bag. The review covers inspection, valid swaps, transfers, staged points and recipe requirements. It does not simulate destroying, trading or crafting items, network failures, or persistent saves.

## Moving the selected design into Godot

1. **Share the artwork.** [The icon pack](../../../target/inventory-study/Black-Road-icons.zip) contains 40 resources per style, including gold, backpack and bank. The [atlas keys](atlas.json) and [measured regions](regions.json) map stable template IDs to transparent sheets. Leave rarity shapes, selection, new-item marks, quantities, locks and binding in separate controls. Fall back to a named placeholder for a new template. The [art record](ART.md) includes the ImageGen prompts.
2. **Keep the identity of each item.** Use the saved instance UUID or the sandbox bag UID for selection, focus, moves and equip requests. Use the template ID only for shared presentation. Two party-window drops can have the same name and different eligibility or expiry. Grouping notifications must never merge their underlying instances. Keep escrow visible and unavailable for ordinary moves.
3. **Replace the crowded layout incrementally.** Start in [CharacterWindow](../../../client-godot/scripts/ui/character_window.gd), reusing [UiKit](../../../client-godot/scripts/ui/ui_kit.gd). Split the sheet from storage, carry the focused item across tabs and put destructive actions behind a separate confirmation. Keep the inventory, sandbox, quests, trades, merchant and commissions entry points. Reuse the named ingredient row for offers, quest rewards and work-order escrow.
4. **Keep comparisons authoritative.** Use the saved [inventory response](../../../crates/control-plane/src/actions/inventory.rs), live point updates and sandbox bag events as appropriate. A live what-if comparison would need a server-provided projection using [equipment bonuses](../../../crates/rpg-core/src/items.rs) and the [shared stat functions](../../../crates/rpg-core/src/stats.rs). Until then show item facts and current totals. Revalidate on submission and invalidate stale previews after a loadout or point change.
5. **Preserve the event before formatting.** [MainClient](../../../client-godot/scripts/main.gd) already filters personal loot by recipient. Keep the structured entries before `loot_lines` reduces them to display strings. In [GameHUD](../../../client-godot/scripts/ui/hud.gd), keep waypoint messages separate from item grouping. Ignore pointer input on passive notifications. Only the explicit history control should accept clicks. A saved-character [loot event](../../../crates/game-server/src/sim/loot.rs) identifies the recipient type. Wait for the inventory refresh before offering actions on a specific persisted item.
6. **Playtest the decision.** Ask a player to find the newest hood, predict the spell-power change, decline the bind, recover a faded material and find the missing shard. Watch for accidental equips, missed warnings and confusion between equipment bonuses and temporary effects. Test the actual HUD scale, long names, a full bag and bank, duplicate drops, expiry during confirmation, controller focus and reduced motion.

## Applying the same design to the remaining windows

These extensions are design recommendations. The interactive study uses the recipe browser as the companion window in all four directions.

| Existing window | First thing the player should see | What stays separate |
| --- | --- | --- |
| Merchant | The selected item, stack quantity, unit price and balance after the purchase or sale. | Buying stock and selling from the backpack use clearly labeled actions. Keep worn and banked items out of the sale list. |
| Direct trade | Partner name, both sides of the offer, gold totals and item bindings. | Distinguish proposing a trade from accepting an incoming one. Surface expired eligibility and changed offers before the next action. |
| Craft commission | The named crafter or open order, finished item, tip, and each material committed to escrow. | Show who can fulfill or cancel. Exclude escrow quantities from the player's available supply. |
| Quest log | Current objective, progress, reward icons and full names. | Keep reward previews distinct from items already in the backpack. On completion, lead to the same Recent Loot history. |

## Rebuild and check

From the workspace root, after a catalog or fixture change, regenerate the snapshot and package the review with the following commands.

```sh
mise exec -- cargo run -q -p rpg-core --example inventory_study > assets/concepts/inventory/catalog.js
node assets/concepts/inventory/package.mjs
mise exec -- cargo test -p rpg-core
mise exec -- cargo clippy -p rpg-core --all-targets
```

The browser check requires Playwright and Chromium only for development. The command below uses this host’s installed tools. It checks the interactions, twelve viewport widths, 812 layouts and the offline package. The capture option refreshes the four inventory images and writes 24 full-size review frames under `target/inventory-study`.

```sh
NODE_PATH="$(dirname "$(command -v playwright)")/.." CHROME_BIN=/usr/bin/chromium \
  node assets/concepts/inventory/check.cjs --sweep --capture
```

The icon import check uses an isolated, generated Godot project. It loads all 120 textures and writes the archive. Recapture the battlefield only when art, camera or scene data changes. This final command requires a render-capable display and the imported client assets.

```sh
godot --headless --path target/inventory-study/icon-check --import
godot --headless --path target/inventory-study/icon-check --script "$PWD/assets/concepts/inventory/check_icons.gd"
godot --path client-godot --resolution 1440x900 --fixed-fps 10 --audio-driver Dummy \
  --rendering-method gl_compatibility --script ../assets/concepts/inventory/capture.gd
```

The illustrated guide and walkthrough are fixed exports of this review. Rebuild the portable HTML after recapturing any scenes.
