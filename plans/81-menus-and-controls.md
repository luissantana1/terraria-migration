# Plan 81: menus, settings, scrolls and the map (2026-12-26, asked by the user)

Every menu, page, setting, slider, scroll bar and the map gone through and compared with the original's code; what did nothing or did the wrong thing is fixed.

## What was wrong

- **Keybindings page:** the page was never given to its interface (`UserInterface::set_state`), so it got no hover, wheel or click; besides, the page
  and the game read two different key profiles. Now one profile, taken over at once and saved (`controls_client.rs`, `input_harness.rs`).
- **Wheel:** every page got `scroll: 0`. `wheel.rs` holds the frame's wheel; all `FrameInput`s read it. On the full map it zooms and leaves the hotbar alone.
- **Settings:** most were only stored, some with wrong defaults. What the look needs is read from `look_settings.rs`; what the game needs goes up in the
  client actions, sub-kind 6 (approved by the user 2026-12-26). The game pauses as `Main.CanPauseGame` says.
- **Map:** keys and the buttons of its frame; markers of deaths say how long ago and how much was lost.
- **Slots** (`slot_clicks.rs`; command kind 30, approved the same day): clicks with Shift, Ctrl and the favourite key, holding the right button, the pointer
  that shows what a click will do; the Journey grid (tabs, search, scroll, taking items) and the research slot (context 30, was sent as 23).
- **Drawn or connected now:** hotbar lock, eyes beside the equipment, loadouts, defense, builder icons, reforge and guide windows, portraits of townspeople.
- **Hints:** an item with a prefix had none (its plain item was not given); armour of a set had none when the first tick was missed (the texts come again
  when the armour changes and once a second); prices in Defender Medals.
- **Keys the game never read:** quick buff, loadouts 1 to 3, next and previous loadout came up as asks (`REQ_*`) that nothing took (`host.rs`, `ASKS`).
- **What is sent only when it changed** (research counts, bestiary, achievements, set texts) was lost when it came while a world was still opening;
  the link keeps the newest and shows it again then (`SimLink::say_again`).
- `Lang.inter[n]` and `Lang.misc[n]` in the title's pages read the legacy tables ("Highlight New Items").

Looks-only additions to the link: the defense number (looks frame) and the order of the items (Journey frame).

## Left

- Not sent to the game: a wormhole potion by the map.
- Stored only: placement preview (see "Every setting" below), frame skip (nothing to connect: the game's clock does not depend on the frames).
- Rebinding the left mouse button changes the game's use, not the interface's. No windows for mannequins and hat racks; no gamepad radial menus.

- **Journey grid:** opening it with something in it stopped the client (`slot.rs` refused slot kinds 29 and 34); shop items say "Buy price".
- **Camera on slopes and steps** (user): the view did not follow `gfxOffY`, so it jumped up to 16 pixels a step. `world_view::camera_point` is now
  `Main.PlayerFocusedScreenPosition` without the pan, also right on a mount. Checked per tick on the arena's ramp and stairs with `TRS_TICK_LOG`, which has
  the camera now: at most 5 pixels a tick. Not there: `cameraX` (the small sideways glide when a rope is grabbed).

- **Signs, chest names, builder and info icons** (user's OK 2026-12-26): `game_text.rs` holds the text while it is written and draws the sign's Close and
  Edit/Save; the game takes it in `commands.rs` (`write_sign`, `name_chest`, `set_builder`, `hide_info`). Played in the arena: two lines on a sign, saved
  and read again, Escape keeps the old text; a chest named by Enter; a wire icon, the block swap and the clock line.

- **Resolution in full screen** (user's report 2026-12-27): a resolution picked in full screen keeps the full screen and changes the picture's
  size, as `Main.SetResolution` (`Platform::set_full_size`; before, it became a window of that size). It is kept apart from the window's size
  (`FullscreenWidth`, `FullscreenHeight` in config.json; the original has one size for both), so turning full screen on uses the screen's own.
  A window is never larger than the screen has room for (`fitting`): its corner with "Settings" could lie outside. Checked in hidden KWin
  desktops at 100, 110 (Wayland) and 125 % (X11) with `TRS_TEST_RESIZE=1`; not on Windows.
- **Window size and world list** (user's report 2026-12-27): sizes are pixels everywhere (`trs_platform`, `follow_density`; before, a desktop scaled by
  110 % made 1920x1080 into 2112x1188), and both settings pages share `pending_display`. A world that is refused (Journey and not Journey) says why
  (page 1000000), and a world's Delete asks first (page 9). Real windows: `cargo run -p trs_platform --example window_sizes`; input scripts draw without a
  window and cannot show such faults.

## Checked by scripted play (copies of the user's test saves, and the arena)

Keys: rebinding, wheel, use in a world. Title: every settings page. In a world: settings pages, zoom, interface scale, background off, Save & Exit; the big
map (wheel, drag, close, styles, +/-); slots with left, right held, Shift, Ctrl, Alt; chest; shop (buy, held right button, Ctrl sells); reforge; the Guide's
window; portrait; loadouts; eyes; Journey research and grid. Not every on/off row was clicked one by one, and nothing was compared side by side with vanilla.

## Held torch, uneven ground, world list by touchpad (2026-12-27)

- **Held torch invisible:** the reader's `PlayerSnap` had `wet` and the three zone flags before `town_npcs`; the host writes `town_npcs` first. With a town NPC near, the character read as wet and the torch was hidden (the zone flags were read wrong too). Only the reader changed: no snapshot bump. The other fields were compared one by one: all in the writer's order.
- **Uneven ground:** the camera had `gfxOffY` since the slope fix, the body did not, so it jumped 8 to 16 pixels at each step. The body is drawn at `position + gfxOffY` (`DrawPlayerFull`). Position, `gfxOffY` and camera equal vanilla on natural ground until an enemy hit; frames compared with vanilla over a drop, a half block and a ramp. The vanilla probe's `ticks.csv` has `gfx_off_y`, `step_speed`, `screen_x`, `screen_y`, `vel_y`.
- **World list:** a touchpad's double tap sends release, press and release at once; only the state at the end of a frame was read, so the second click was lost. `RawInputCollector` now gives each change its own frame (also in game). Reproduced with a script; not tried on a real touchpad.

## Splash screen option (2026-12-27, user)

Settings > General on the title menu has a seventh row, "Splash Screen On/Off" (`MenuSettings::skip_splash`, key `SkipSplash` in
`config.json`, default on = vanilla). It is not on the in-game settings window.

- `Loader` with the timings `SKIP`: the splash pictures are not read, the menu does not fade in.
- The splash had been hiding the loading: without it the menu still took 7 s, most of it the 797 font pages (4 MB a frame). Now the menu
  opens with the 46 pages that hold Latin, Greek, Cyrillic and punctuation; the others follow behind it, two a frame
  (`ui_bridge.rs`, `behind` and `later`). With the splash on nothing changed.
- Measured at 60 frames a second: menu after 11.7 s with the splash, 3.2 s without. What is left is the fonts' decoding (1.4 s) and
  the pictures' upload.

## Volume sliders in the world (2026-12-27, user)

The three sliders of the in-game settings window changed and saved the settings, but the sound driver and the title menu's page never got
the values. `main.rs` now compares `OptionsClient::volumes()` with the sound's each frame and hands a change on. Checked by a scripted
drag with the sound recorded (SDL's `disk` driver): the music's loudness follows the slider down and up, and the title page shows the same
three values after leaving the world.

## Crafting with a held button (2026-12-27, user)

The recipe list crafted once a press. It now follows `HoverOverCraftingItemButton`: a held left or right button crafts each time the split
cooldown is over, faster and then more at a time (the clocks and the amount were there already, `StackSplitClocks` and command kind 11).

- The press that selects a recipe does not craft (`stackSplit` 15 and `CraftHold::prevent`); a hold crafts only the recipe it began with;
  an item that does not stack is made once a press; nothing while an item is in use. The crafting window shares this, and its grid cell of
  the selected recipe crafts too, as vanilla's `HandleCraftSlot`.
- `PipsState::refocus`: the selection stays on its recipe when the list changes (`Recipe.TryRefocusingRecipe`); only the row was kept.
- Checked: platforms after 2, 40, 70, 110 and 150 frames of holding: 2, 6, 20, 60, 232; vanilla's clocks calculated: 2, 6, 20, 62, 242 (the
  picture is a tick or two behind). 184 wood gave 368 platforms.
- The game refuses a craft while an item is in use or items fly to the chests (`UsingOrReusingItem`, `IsStackingItems`).

## The other held buttons (2026-12-27, user)

Every place where vanilla reads a held mouse button in a window was compared. Right as they were: the slots' right button, the Journey grid,
buying in a shop, the hotbar, all sliders and scroll bars, the secret seeds list, the map. Fixed:

- Banners: a claim did not start the split cooldown, so a held button claimed on every frame (`RefreshStackSplitCooldown`).
- A shop that opens sets `stackSplit` 9999 and a chest that opens or closes 600 (`LiveRoute::note_windows`), a sale 9999
  (`slot_clicks::clicks`): the button that did it buys or takes nothing until it is let go. Before, a held sale bought the item back.
- The minimap's zoom buttons and the chat's Up and Down worked once a frame; now 60 times a second, whatever the frame rate.
- Checked live in the arena: a chest opened with the button held gives nothing, then 1, 3, 13, 50 after 2, 40, 80, 130 frames of a new hold;
  the same in the Merchant's shop; a sale with the button held stays sold. Banners, the minimap and the chat were not tried live.

## Every setting (2026-12-27, user: "the video options don't change the visuals")

Every row of the window's General, Interface and Video pages was clicked by script (`config.json` before and after compared) and each setting's
reader compared with vanilla's. Changed:

- Lighting did nothing. White, Retro and Trippy are vanilla's older engine, now `trs_world/src/light/legacy.rs` (`LegacyLighting` modes 1 to 3;
  the scan is the colour engine's). Retro and Trippy also light a tile in one colour, draw the simple water (`oldDrawWater`), use no screen
  filters, and all three have their own rule for the map's brightness. The title page's row works too.
- Quality did not reach the blocks and walls: how finely they are lit and from which light on walls get their edges (`DrawEnv::quality`).
- Map Scale did nothing: the minimap was always full size.
- Background Off missed the sunset's tints, the sky's creatures and the underworld. There vanilla draws the lava's picture down to the bottom,
  the port now too.
- That picture takes 70,000 sprites in a full window; the renderer dropped all beyond 65,536, which were the player and the interface. The limit is
  262,144 now (`MAX_SPRITES`).

Seen in pictures: the four light modes by day, with a torch and in the underworld (Trippy with a torch only), Low quality, backgrounds off in a
forest and the underworld, the map scale, the minimap's frame, life numbers, tile grid. By code only: storm, heat, waves, wind, screen shake,
thunder, gore, sunlight, parallax. The simple water was not seen (the test world is dry).

Left:

- Placement preview: the game knows what would be placed, the client does not; it needs a new link message (user's OK).
- Night owl, blindness, blackout and obstructed (`LightEnv::night_vision` and the others) are never set by the client: no such effect changes the light.
- Underground with backgrounds off, `OldDrawBackground` tints and picks the cave's pictures a little differently.
- Quality "Auto" is High; vanilla lowers it when the frame rate drops. Shift+F9 (next light mode) is not read.

## Achievements page, and the General, Interface and Cursor settings (2026-12-27, user)

- Achievements and crafting window: titles, descriptions, categories and the "owned" counts were drawn as a shadow only, in the text's own
  colour (`draw_colored_string_shadow`); now shadow and text.

Every row was switched and its effect played in the arena, both ways. Wrong and changed:

- Smart Cursor Priority and Smart Block Placement never reached the game: the client built its input without `light_bits` (`main.rs`; no new bit).
- Lock On Priority did nothing and was not saved (`LockOnPriority`). The lock-on itself is for gamepads only.
- Boss Bar Numbers Off left the numbers. The Close-up and Full Body portraits were drawn outside their box.
- The zoom row's second number (the zoom in use) was always 100 %.
- The pointer's colour and the texts' pulse stood still while the settings window was open; the smart cursor had no pointer shape of its own.
- Flashy interface effects: the crafted item on the pointer now glows (`ShaderId::ITEM_GLOW`, `item_glow.frag`: vanilla's `MouseItem` pass for a sprite).
- In someone else's or a hosted world the character is saved every 5 minutes whatever Autosave says, as vanilla.

Seen to work: zoom and interface scale by dragging, autosave (the interval shortened), autopause, pause without focus, set bonus key, smart doors,
hover, autofire, pickup text, building grid, tooltip boxes, new items' highlight, quick trash, event bar, portraits off, both smart
cursor modes, all seven colour sliders. Left: placement preview (above); the older portraits appear a moment late; the lock-on with a real
gamepad and the save while online were not played.

## Jagged interface icons (2026-12-27, user)

The inventory, hotbar, info icons, builder switches, event, boss and health bars, hover text, sign bubble and the icons on both maps were drawn with
the nearest texel (`SpriteSampler::Point`), so icons shrunk to 85 % had uneven pixels. A vanilla interface layer begins with a null sampler, which is
LinearClamp (`GameInterfaceLayer.Draw`): they are `Linear` now. Sharp in vanilla too, so kept: breath, buffs (inventory closed), the map's picture, the minimap's frame,
the coins at a revenge marker. `UiBatch::set_sampler` changes it within a batch. The scale rules (`UIScaleMax`, the first start's
height / 1080 * 1.1) were already vanilla's. Not compared side by side with vanilla; the full-screen map was not pictured.

## Reforging and equipment (2026-12-27, user's question)

Played in the arena at the Goblin Tinkerer: item in, price, hammer, 30 rolls, coins taken, floating names, tooltip, item back. Changed to vanilla's:
no hammer with an empty slot; "Reforge" and the sound when pointing at it; the hammer starts at 0.8 and grows; after a best modifier it rests for 60 ticks
(`Main.reforgeCooldown`, cleared when the pointer leaves), set from the popup's context 6, no new message. Best modifier seen: rainbow name, sparks. Not listened to.

Equipment: the calculations were compared with vanilla in the 10b gate (all 170 armour sets, random gear; plan 75). Modifiers on worn
accessories were not in those recordings (the recorder wears everything plain); that code was only read side by side. Seen in the window now: defence 0, 5, 4
while pieces are swapped, the tooltips, an accessory by right click.

**2026-12-27, found by the user:** a new world's name was `World N`; it is random from the start now, as in vanilla (`UIWorldCreation.SetDefaultOptions`, `AssignRandomWorldName`).

## The crafting window and icons without a text (2026-12-30, found by the user)

The crafting window (`NewCraftingUI`) had no way back to the list: its own hammer button was not drawn, and Escape closed the inventory but left the window open. Built now
(`trs_client/src/crafting_window.rs`): the panel, the search box, the eleven categories, the two buttons over it, the Guide's slot in it, closing with the inventory, with a chest and with the
Journey menu. Escape while typing ends only the typing. The search text and the categories are client-kept, part of the window's state.

Texts added: hammer, nearby chests, categories, banners and their button, camera, housing and equipment icons, bestiary, emotes, the super cart's eye, quick stack, sort, life and mana numbers, and why a
recipe cannot be made. Texts that name a key (`{InputTrigger_...}`) said the braces; they say the keys as set now (`controls_client::name_keys`). Kept in the settings now: classic list, nearby chests, smart stack.

Seen in the arena: opening, category, search, back by the hammer and by Escape, the texts of hammer, chests, category, quick stack, sort, bestiary, emotes, page icons, life. Not seen: the Guide's
slot, banners, the cart's eye, the missing-requirement line, Journey's position. Left: right click on a crafting station opens the window with its filter in vanilla (needs a new link signal);
the camera icon opens nothing. No side by side with vanilla.

## Shop, difficulty and chest lids (2026-12-30, found by the user)

- **The shop stayed open** after Escape or walking away. Vanilla closes it while it draws the inventory, and nothing in the native game did that: `close_windows` in `trs_game/src/host.rs`
  does it after each tick, for the shop, the reforging, the Guide's window and the open chest. The crafting window closes with the Guide's.
- **The difficulty seemed not to change.** Calamity's selector did change the world, but the inventory took expert and master from the character's difficulty; it reads the world's now
  (`player_facts`, `InventoryGate.difficulty`): the master slot, the demon heart slot, the defence shield. Left: with "for the worthy" the levels above master are not told apart on the shield.
  In a Journey world Calamity's selector still does nothing (the translator cannot say `AlignJourneyDifficultySlider`; the step stops).
- **Chest lids** (`trs_client/src/chest_lids.rs`, `DrawAnim.chest_lids`): `Chest.UpdateChestFrames` counted by the window from the open chest, and the lid for an item that flies in, with its
  sound. Left: online, chests that other players open stay shut (their place is not in the snapshot).

Seen in the arena: shop closed by Escape and by distance, lid in all three frames both ways, Calamity's selector to Master in a copy of the user's world with all mods (sixth slot, shield, saved).
Not seen: the Guide's and reforging windows closing, the item flying into a chest.

## Cobwhip's tooltip, chest to shop, vanilla's difficulty menus (2026-12-30, found by the user; not yet played)

- **The Cobwhip said nothing under the pointer** (crafting and everywhere the client works out an item by its number): the table of hooks in `item_defaults.rs` ended at projectile 1024 and it shoots
  1028. It is as long as `ProjectileID.Count` now; the test `every_vanilla_item_has_a_record` goes through all items.
- **Chest to shop:** the user's AppImage was older than `d06b5fb0` (the shop that closes). Left of it here: the crafting grid stayed on when the inventory shut and would have covered the shop; vanilla
  turns it off (`DrawInterface_Resources_Buffs`). Seen: chest, grid over it, Merchant, shop, chest again.
- **Vanilla's difficulty menus work, nothing had to change:** world creation (Expert and Master made, `GameMode` 1 and 2 in the files) and Journey's slider (Master, Expert, Classic by click, x2.45 by
  dragging; shield and extra slot follow since `d06b5fb0`). Not looked at: the strength of the enemies themselves, and the slider after saving and loading.
- For scripts: `cmd 103 3 3 0` makes world and character Journey (`scene.rs`: `cmd` from 98 on are the scene's).

**The crafting window as in `NewCraftingUI` (2026-12-30):**

- Opening it closes shop and talk (player command 32); a chest closes it. Escape closes it with the inventory.
- A right click on a crafting station opens it for that station (`station.rs` in host and client, frame 0x9D): its name in the title, its recipes and those that need no station;
  a second click or walking out of reach closes it.
- Without the generated `map_legend.tsv` the stations' names come from the game's texts (`map_legend::name_stations`), no longer "(station)".
- The pylons' signs on the large map are bright within 60 tiles of a pylon; they were always grey.
- **The Guide's crafting** (found by the user): with an item in his slot the list shows what uses that item (`RecipeBook::that_use`, `CollectGuideRecipes`), no longer what the player can
  make; the line "Showing recipes that use ..." is there, in the list and in the window; the window is empty without an item and starts anew with another one.
