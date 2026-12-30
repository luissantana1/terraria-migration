# 80 - Visual parity (planned and built 2026-12-26, V-1 to V-11; waits for the user to play it)

**Goal:** the port shows what the original shows, for the same world, moment and actions, except where the user decided otherwise (`VALIDATION_RULES.md`).

**How the list was made:** the original's drawing order (`Main.DoDraw`, Main.cs 63055, and what it calls) went step by step against the client's code
(`trs_client/src/main.rs`, the interface's `mark_wired` list, `*-sweep-status.json`, the `unported` notes). "Seen" = shown by a picture pair on 2026-12-26
(`tools/capture/parity1.script`); all other rows come from reading the code and are confirmed by the pictures of their own step.

**Already equal, not repeated:** backgrounds at noon and night, sunrise and sunset colours, tiles, walls, paint, flames, tile dust, 692 of 696 NPC types and 1,106 of 1,135
projectile types (checked draw by draw, plan 69), dyes, most of the player, inventory, map, menus.

## Steps

Lines are a rough guess of new Rust, taken from the size of the original's code. Each step ends with a report and waits for the user's go.

| Step | What | Lines |
|---|---|---|
| **V-1** | **Missing everywhere in normal play.** Dropped items (seen: not drawn; `DrawItem`, 260 lines). Waterfalls and lavafalls (only their sound and light exist; `WaterfallManager.DrawWaterfall`, 660). Animated tiles stand still (`AnimateTiles`, 790), and liquids too. Which NPCs and projectiles are drawn behind tiles or over players (`CacheNPCDraws`, `CacheProjDraws`; now one fixed order) | 1,800 |
| **V-2** | **Bosses and events.** Moon Lord (396, 397, 398, 400; seen: not drawn) and his death. Wall of Flesh: body, ropes to the Hungry, tongue. Boss and event skies: built and checked in plan 69, but nothing switches them on (seen for the Moon Lord): pillars, Martians, blizzard, sandstorm, party, lanterns, slime rain, aurora | 1,000 |
| **V-3** | **The other projectiles and effects around players.** The 29 types without a checked draw (Last Prism, portal gun, Medusa head, charged blaster, vortex lightning, sandnados, rainbow phaseblades, minions 966, 1093, 1112, 1118 and others). Inferno rings, Paladin's Shield links, Potion of Return gates | 1,000 |
| **V-4** | **Tiles with their own draw.** Grass, vines, banners, chandeliers and plants moving in the wind and when walked through; pylon crystals, relics, void vault, Christmas tree, ropes behind platforms; Spelunker, Dangersense and Biome Sight colours; graveyard flames, sundial and moondial glow, tile 717's light | 1,500 |
| **V-5** | **Things put on furniture, and leashed critters.** Item frames, weapon racks, plates, display jars, mannequins, hat racks; kites and critters on anchors (the game runs them, the client never draws them) | 900 |
| **V-6** | **Particles.** The original's particle system and its 82 effects (`ParticleOrchestrator`, 3,840 lines): hit sparkles, Excalibur and Terra Blade flashes, shimmer, item transfer into chests, flies. The game already announces them; the client drops them. The largest step: may be split in two | 4,500 |
| **V-7** | **Water.** Waves and ripples (`WaterShaderData`, 470; the filter runs with empty images now), lava bubbles, the fade between water colours, per-corner colours (visible bands today), lava seen with the right accessory | 700 |
| **V-8** | **Player details.** The about 25 notes in `trs_present/src/player_*.rs`: wings 11, 38, 40, 44, 45, 47, 51; animated held items and glows (3476, 3779, 4049, 5670, 5671, 5462); mounts 50 and 54; balloons; held backpacks; heads of the special list | 700 |
| **V-9** | **Interface.** Drawn in `trs_ui` but not connected: rulers, building grid, smart cursor target, wire menu, radial menus, NPC markers. Texts with colours or glow per letter, Journey sliders and tooltips, emote window art, bestiary leftovers, player pictures in the character list, interact icon details (plan 72, round 10 "Still open") | 1,300 |
| **V-10** | **Sky and screen.** Sun flare and light on leaves, glow over the background, screen shake, the darkening and white-out of boss fights, stars in shimmer, first seconds of a world darker than the original | 800 |
| **V-11** | **Final comparison.** Every scene in `tools/capture/`, both programs, day and night, all biomes, one boss from start to end; remaining differences fixed in one go; then the packages for Linux and Windows are rebuilt | - |

Sum: about 14,000 lines. V-1 to V-3 come first because they are what a player notices at once. V-6 and V-7 stand alone; V-5 needs V-1's item draw.

## Status

**V-1, V-2, V-3: built and checked 2026-12-26** (in one go). Pairs: `parity1` (items, Moon Lord), `parity2` (Solar Pillar's sky, Inferno ring, Rainbow Crystal, Last Prism,
Wall of Flesh), `parity3` (rain and snow falls, cages, furnace, campfire), and the arena scene to tick 2130 because the drawing order changed. Unit tests of `trs_world`, `trs_present`,
`trs_client`, `trs_game` pass. New files: `trs_client/src/{items,looks,moon_lord,player_effects,tile_anim,wof}.rs`, `trs_present/src/{item_world,npc_draw_moon,proj_draw_late}.rs`, `trs_game/src/looks.rs`.

**The looks message (kind 0x98, `trs_game/src/looks.rs`):** the Wall of Flesh's index and top and bottom; the invasion's type; slime rain, lantern night, sandstorm and its strength;
per item: shimmered, on a conveyor, shimmer time, age; per projectile with a layer or a key: both; the NPCs behind tiles; per player: tongued, Inferno, the two sides of Paladin's Shield, seated
or asleep, the two places of the return gate. **New with V-4, two bytes at its end:** (1) the local player's Dangersense, Spelunker and Biome Sight, ice skates and
lava walking (what counts as a danger), and the two world seeds that change it; (2) sundial and moondial ready. Nothing in play reads it.

**V-4: built and checked 2026-12-26.** Pair: `parity4` (plants, vines, banners, chandeliers and lanterns still and with the player walking through; altar, pylon, relic, dials, void vault,
Christmas tree, a rope behind a platform; night with the three potions). New files: `trs_world/src/draw/{sight,specials}.rs`. The tiles that move and the trees are now drawn right after the
tiles one can walk through, before the solid ones, as in the original (trees came after the solid ones before). World draw in the arena: mean 1.6 to 2.0 ms a frame (2.0 before).
Nothing to port for the graveyard flames: in this version the original never draws them (`Main.tileFlame[85]` is not set).

**Fixed on the way, a fault in play (not only looks):** the game did not notice what is around the player while he walks: biomes, campfires, sunflowers, banners, candles, water and music
boxes counted only after a teleport. In the original the light engine asks for this scan while drawing (`LightingEngine.ProcessArea`, every fourth frame), and our game never draws. `trs_game/src/host.rs`
now makes the scan every fourth tick. Checked: the Happy! and banner buffs of the arena come and go as in the original. Not checked: enemies and music by biome, in long play.

**V-5, V-7 and V-8: built and checked 2026-12-26** (in one go, asked by the user). Pair: `parity5` (two rooms with item frames, weapon racks, plates, a display jar, a dressed and dyed mannequin and a
hat rack; a kite, a bunny, a firefly and a goldfish on anchors; somebody falling into the water and swimming; the lava from the lava shark; beard, wings 38 and 45, the Queen Slime mount; ten buffs).
World draw: 1.5 ms a frame in `parity4` (1.6 with V-4), 1.8 ms in `parity5`; the waves take about 1.2 ms more a frame while water is in view.
New files: `trs_client/src/{furniture,water}.rs`, `trs_game/src/furniture.rs`, `trs_present/src/player_buffs.rs`. New capture events: `put X Y SLOT TYPE` (an item on furniture), `anchor X Y TILE ITEM`; `house` now
works in the original's capture too.
**New parts of the looks message:** what is on furniture (items with colour, transparency and glow; the mannequins' and leashed things' rows; kite lines; the jar's bubbles), how much of the lava the local player sees through,
and per player: beard, the buffs that show, the three nebula rings, and where he was, for wings 38 and 45. No snapshot version changed.

**Faults in play fixed with them, none in the list above:**
- **Dyes were never drawn on players:** they were ported and checked in plan 69, but still waited for the switch `TRS_DYES=1`. Now on by default (`TRS_DYES=0` turns them off).
- **Nothing of a buff was seen on a player:** flames, frost, poison, honey, dripping, bleeding, hearts, stink, nebula rings, and the tint of the body (`PlayerDrawSet.cs` 980-1486).
- **Beards were not drawn**, on the body and on the map's head.
- **Held projectiles were not drawn since V-1** (spears, drills, Last Prism: draw layers 7 and 8); they are drawn inside the holder's body again.

**Built from the code, not seen in a picture pair:** the sway by wind (the arena has none; unit tests only), the lights on the Christmas tree, tile 717's light, the lacewing jar, the lens tiles; water, lava and honey falls (the world is dry; the falls of the clouds were seen), the Moon Lord's death, the tongue, the other three pillars and the event skies (Martians,
party, lanterns, slime rain, blizzard, sandstorm, aurora), the Stardust Dragon, Paladin's Shield, the return gate, most of the 29 projectile types; of V-5, V-7 and V-8: held projectiles, the fade between water colours, the other
wings (11, 40, 44, 47, 51), mount 54, the animated held items, stealth and the ghost costume, held backpacks, and the buffs `parity5` does not use. V-11 shows them.

**V-6, V-9, V-10 and V-11: built 2026-12-26** (in one go, asked by the user). Pairs: `parity6` (sword slashes, ruler, wire tool, Deerclops, Duke Fishron), `parity7` (low sun, seven townspeople against
zombies), and `parity1` to `parity5` again with the new programs. What differs in them is chance (clouds, stars, sparks, who shoots when) or the
sandbox's saved map, which the original loads.
- **Particles (V-6):** `trs_present/src/particles/`, `trs_client/src/particles.rs`. The game's announcements are now drawn. `TRS_PARTICLES=first,ticks` shows them one after the other for a test.
- **Interface (V-9):** rulers, building grid, smart cursor outline, wire menu (its choice goes back to the game), NPC markers, interact icons, the Journey page (pictures, sliders, tooltips, sacrifice slot), the emote window:
  `trs_client/src/{world_marks,creative_sliders,ui_panels}.rs`. The command `slots` accepts context 23 (the sacrifice slot) in Journey worlds.
- **Sky and screen (V-10):** sun flare hidden by hills and clouds, light on leaves, screen shake, darkening and white-out, shimmer stars: `trs_client/src/{sun,shake}.rs`.
- **Townspeople:** hats, party clothes, weapons, casting and shown items in play (`town_extras.rs`, `npcs.rs`).
- **Monoliths**, placed and carried, switch sky and filter. **Moon:** the world's own style, and those of the event moons. **Titanium Storm:** its shards go through their shader.
- **New parts of the looks message (0x98):** two downed bosses, head covered, curse, sun scorch, the particles, and `carried` (carried monoliths, and two facts of the world: Don't Starve and only Don't Starve). No snapshot version changed.

**Faults in play fixed with them:**
- **The game's global brightness was 0**, so every light check in the rules read darkness (among them the damage of the dark in Don't Starve worlds). `host.rs` sets it every tick now.
- **The rainbow colour stopped after its first round** (Last Prism, rainbow items, rainbow torches): the translator dropped `DiscoStyle = 0` as a field of the window. Corrected in `Translate.cs`; one line of `state/main.rs`.
- **The Journey menu could only be opened with its key** and lay under the inventory as a page of its own: it is now part of the open inventory, with its button, as in the original.
- **The emote window and the bestiary drew nothing** (outside a batch).
- **The Journey strips had no pictures on their buttons,** and the emote, bestiary and achievement pages lay under the inventory, the map and the bars: a page now covers all but the life bars, the pointer and its text.
- **The bestiary's grid was empty:** slots, numbers, locks and the NPCs themselves are drawn (`trs_game/src/dummies.rs` poses them in a game that runs aside, `trs_client/src/bestiary_pictures.rs` draws them). `TRS_BESTIARY_ALL=1` shows every entry for a test. The description's panel grows with its text.
- The info lines (clock, depth and others) lay over the map instead of below it; the label beside a thick pointer was 6 pixels off; Deerclops had no name under the pointer; drops made no sound.

**Known and left (V-6, V-9, V-10):**
- **Not only looks, needs the user's word:** Shift, Ctrl and Alt with a click on a slot (quick trash, sell, move to a chest, unequip, favourite) are not connected, and the Journey grid of unlimited items gives nothing.
- Particles over the inventory while crafting and those of the room check; the First Fractal's copies (the item cannot be had in the original).
- Bestiary: the background and the stars of the large picture, the vine or chain of hanging NPCs. Mouse wheel in the emote list, colour and glow per letter in chat and tooltips, the pet beside a menu character, Radial Hotbars (gamepad only).
- The first seconds of a world are darker in the original; sun flare on the title; the storm branch of the lightning; info lines when the window is under 820 high and the housing page is open.

## Rules for each step

1. **One read, one change, one build, one check** (user, 2026-12-25). Small differences found on the way are collected below and fixed in V-11.
2. **Check:** the step's scene as `tools/capture/parityN.script`, original and port side by side (two captures at once at most, about a minute), pictures compared by
   us before the user is asked; then the unit tests of the changed crates. Random things (clouds, sparks) are compared by kind and place, not by pixel.
3. **Code:** translated statement by statement from `pristine/`, in `trs_present` (what to draw) and `trs_client` (when). Random choices of the look never use the game's own
   random numbers (decision 2026-12-03).
4. **Speed:** time per frame before and after with `TRS_FRAME_CSV`; V-1, V-4 and V-6 can cost some.

## Needs the user's OK

- **A new message from the game to the client, for looks only** (no new snapshot version): what a dropped item's picture needs beyond its row, what is on furniture, leashed critters, particle effects,
  screen shake, which event is on. V-1 uses the first part if the item row is not enough; every later step adds its part and names it in its report.

**Left out unless the user wants them** (seldom used, about 5,000 lines of the original): photo mode (2,440), "background off" (1,050), the light modes Retro, White and Trippy (1,520).

## Differences found on the way

- The skies' colour reaches the tiles one tick late.
- Frame time before and after (rule 4) was not compared for V-1 to V-3.
- Simplified in V-5, V-7 and V-8: lily pads do not count as water for the waves; lava bubbles read the tile's liquid, not the prepared list; behind tiles the liquid is drawn once during a colour fade; the Last Prism's
  ripple skips one distance test; the rainbow wings and the Queen Slime mount take no dye; the sparks of the lightning buffs come with V-6; hearts and ogre spit are not turned with a lying player.
- `trs_present`'s example `proj_sweep_check` did not compile since V-3; repaired.
- `parity4`, night: around the pylon and the relic the original's light is a little whiter (ours stays yellowish from the pylon), in three runs of three. The light values of the pylon and of the
  glitter are the same in the code; the cause is not found.

## The title menu, the user's list (DONE 2026-12-26)

- **Empty pages** (achievements, keybindings, the text box): they were drawn outside a batch. The keybindings page also had no labels, in the game neither; the achievements of the title are read from the save folder.
- **Way back:** Escape leaves every page and screen (`screen_back`, as `FancyExit`); "No, keep editing" goes back to the new character.
- **Credits:** the names at the original's times (`trs_ui/src/credits_roll.rs`); the scenes between them since the same day: below.
- **Hills:** the sheets of four frames counted at their whole width (`LoadBackground` halves it), so half of it stayed empty, in the world too. All sheets of a choice are asked for when it is made; one tick with every frame at 60 a second.
- **Start:** the menu's pictures and letters are prepared under the splash, then the original's fade from black. Without the splash there is no fade: the menu's first frame, which has no rows in the original either, is then not shown (`MenuClient::tick_shown`).
- **Music:** as the original: the credits play 89, afterwards 51.
- `TRS_MENU_HILLS=day,night` picks the hills (forest and corruption styles) for a test. Open: the character's picture in the list of characters is empty.

## The scenes of the credits (2026-12-26)

- **What happens when** (`trs_game/src/credits_scenes.rs`): written by a recorder that ran the original's `CreditsRollComposer.FillSegments` with every action noted down: 15 scenes, 182 parts. Its block times are those of `credits_roll.rs`.
- **Who plays** (`trs_game/src/credits.rs`): the townspeople and the player are the game's own (`set_defaults`, `find_frame`, `player_frame`), played once on a thread when the page opens.
- **Drawing** (`trs_client/src/credits_stage.rs`): the names before a scene lie behind it, those after it in front; the drawings go through `MaskedFade`. The player is the character chosen last, else who a new game has.
- Test switch: `TRS_CREDITS_AT=tick` starts the roll there.

## Naming page, menu characters, world music, sounds (2026-12-26, reported by the user)

- **Naming page** (`trs_ui/src/text_box_panel.rs`): the original's page without a gamepad (label, text, Submit, Cancel). It takes the place of the screen that opened it, as `MenuUI.SetState` does; before, a box lay over that screen. A rename starts from the name there is.
- **Characters in the menu** (`trs_game/src/figures.rs`, `trs_client/src/menu_figures.rs`): list, creation screen, cloth styles and hair styles. A game on a thread of its own says what each wears and ends when nobody asks for 20 s; the colours and the hair of a new character are put over it by the client. Left: the pet beside him.
- **Pictures in game windows:** the dresser's figure and the stylist's heads were drawn with the ids of another texture set (`trs_ui::draw::from_renderer`).
- **Music in the world** (`trs_client/src/audio_scene.rs`): the scene had no world size, depths, time, events or NPCs, so every place counted as the Underworld (track 36). All of them are filled now, with the windy-day state once per tick. Left: the credits roll inside a world (`credits_event_ongoing`).
- **Sounds:** the listener stood at (0, 0); the menus' and the inventory's sounds were never queued; and the game dropped what it noted. The sounds go over in the new **kind 0x99** (approved by the user the same day; `trs_game/src/heard.rs`, `trs_client/src/heard.rs`), with the target wind and the Moon Lord's countdown. The rainbow boulder's music needs nothing sent: the client sees the boulder.
- **Sounds that go on** (fuses, motors, sizzling): the game cannot know whether one still plays and asks again every tick; the client keeps one going per place and ends it when the asking stops (`audio.rs`, `Kept`). The original fades or bends some of them (`ActiveSound.Volume`, `Pitch`); that is left.
- **Found while checking it:** the sound of a struck or broken tile was cut by the translator (`Main.dedServ` counted as true in `WorldGen.KillTile`; now an exception in `Translate.cs`, three lines of `state/world_gen.rs`); a window's sound could play twice (the client's at the click and the game's answer: `ClientAudio::own`); the hair styles of a new character were empty (`creation_hairstyles`, as `RebuildList`); the hints of the creation screen showed their keys, in black; Escape on the full map or in the chat also opened the inventory.
- Checked with scripted runs on a copy of the user's save: the pages by picture, music 18 by day, and the sounds in the log (`TRS_DEBUG_LOG=1` names each). Not listened to.

## Opening and closing a world (2026-12-26, reported by the user)

- **The character's box was empty at first:** his figure was asked for when the list opened, and the first draw built the list anew without it. The figures the next pages begin with are now made ready while another page is up (`Figures::ahead`).
- **Closing** (`WorldGen.SaveAndQuit`): the page "Saving world data" stands until the world is written, then sound 10 and the title (`MenuClient::saving`, `saved`). The game is saved on the thread that ends the host; a window closed meanwhile waits for it. The rows of a page opened from outside the chain had scale 0 (`menuItemScale` starts at 0.8).
- **Tips:** the pages that wait show `Main.gameTips` (`new_world::Tips`; the text was ported, not wired).
- **Black ground on entering:** the original loads a sheet the moment it needs it, the client on a thread. The loading page now stands until the sheets of the first view (tiles, background, NPCs, the map's frame) are there, at most 3 s (`Arriving`, `WorldView::sheets_ready`). It costs one more tick before the world is shown.
- Left: the percentage beside "Loading world data" and "Saving world data" (the host would have to tell it).

## Townspeople slid without walking (2026-12-26, reported by the user)

- `FindFrame`'s town block: an `ai[0]` without a branch of its own takes the idle and walk tail. The client's list of known values lacked 1, which is the walk itself, so townspeople, pets and town slimes kept their frame while they walked (`npc_frame.rs`, `plain_ai0_handled`).

## Trees swelled when chopped (2026-12-29, reported by the user)

- `HitTile.DrawFreshAnimations` leaves out what is not in `Main.tileSolid`, and it only runs for tiles: `draw_fresh` (`trs_world/src/draw/cracks.rs`) took trees and walls too. They show
  their cracks only.
- The menu: the list of characters stayed open under the list of worlds, so a click on a world within half a second of the double click on a character chose the character again and made the
  list of worlds anew. One list at a time now (`close_lists_for`, `menu_client.rs`).
- The Mods menu: *Settings* on the card of a mod that has some (`Seen.settings`), and the tModLoader list says what is translated already and asks before doing it again.

## Freezes in the menu, and what a mod lacks (2026-12-29, reported by the user)

- With Calamity installed, Manage Mods, Mod Settings, Controls and Play of the Mods menu each read all mods on the window's thread: 1.7 to 3.4 s of standstill. `load::kept` keeps
  what was read until a file of a mod (place, size, time) or `disabled.txt` changes; the reading runs aside (`MenuClient::mods_ready`), begun when the Mods menu opens. A page that
  is asked for sooner says "Reading the mods...". Now at most about 0.1 s.
- Create on the character screen started a game on the window's thread to write the file (0.4 s, with Calamity 0.7 s): `new_character::Writing` does it aside.
- Still there: about 0.6 s once while the game with mods starts, behind the loading page.
- The first two rows of the Mods menu are "Modded Single Player" and "Modded Multiplayer".
- `trs_tmods::lacks` reads `report.md`: a mod whose windows, settings, keys or needed mod were left out says so in the result ("Translated in part"), in Manage Mods and in Details.

## Purple caves, a chest without slots, hair styles, the pause at Create (2026-12-29, reported by the user)

- **Flat purple in dark caves:** the layers of the underground leave out cells without any light, and the sky showed there (tinted in the Corruption). `DrawBackgroundBlackFill` was missing: black from the surface to the underworld, before those layers (`bg_layers::black_fill`).
- **A chest opened and no slots came:** with the crafting grid open. `Player.OpenChest` closes the grid and the crafting window, which hide the slots; the host did so in its own state, but both flags are the client's (`InventoryState::follow_chest`).
- **Hair styles on the creation screen** were drawn with hard pixels, uneven at a UI scale that is not whole (1.2 at 1080 lines). Only `UICharacter` asks for `PointClamp`; `UIHairStyleButton` takes the sampler of its list.
- **Create** started a game to write the file: half a second without an answer and a slow frame. The game that shows the figures writes it now (`figures::Asked::Character`); it is kept from going home while the screen is open. Without it one is started as before (`new_character::Writing`).

## Show FPS (2026-12-29, asked for by the user)

- `Main.DrawFPS` (`trs_client/src/fps.rs`): the frames of the last second, top left on the title, bottom left in the game. Vanilla has it on F10 only, does not keep it, and writes updates, liquids and quality beside
  it. Here it is a row of ours in the video settings (title page 1111 and the window in the game) and F10, kept as `ShowFps` in the settings file.

## 55 frames a second in the corruption's caves (2026-12-29, reported by the user)

- Found with samples of the drawing thread. The background under the ground is thousands of pieces (nine a cell where the light changes), and each cost far too much: what hides the sun asked every
  piece for each of its 64 points (`sun::free` asks those near it, and stops once nothing is left), each piece made its sheet's name and looked it up (`push_sprite` keeps the last), and the
  200 pixels around the view were drawn. The threads share the step of the waves (1.7 to 0.9 ms), and the achievements' list is made
  again only when it changes (0.1 ms). Tried and left out: reusing the pixel before in the step of the waves (slower), and joining a cell's pieces of one colour (no gain).
- The picture is the same.
- Fights with Calamity's bosses keep 60 (the script's event `npc`, 697 and the place in `npcs.toml`), but one frame a second took 20 to 27 ms: the texts of the armour sets
  (`host_write::hover`) looked up all that a text can name for each of them. `given::many_texts` does it once; what is sent is the same (`[PRINT]` of `trs_host --ticks`).

## What mods draw themselves in the world (2026-12-29, found with Supreme Calamitas)

- **Place:** `mod_show::world` took the origin off, and the renderer again: every picture with an origin lay up and to the left by it.
- **Round shields:** `flip` 4 of `draw_sprite` draws a round shield of the picture's size (`projectiles::shield_quad`, the pillars' `ForceField`). The translator uses it where
  `CalamityMod:SupremeShield` runs; it is like that shader, not the same. Other shaders of mods are still left out, and their pictures are drawn without them.
- **Pictures given in `SetStaticDefaults`, `Load` or `PostSetupContent`** were never there: a variable now begins with its picture (`PictureAtStart`, 321 in Calamity).
- **A picture's number that runs on through the columns** is the number again for the mod's own drawing (`one_number`).
- `made` is 10: mods translated before have to be translated again for the last three.

## A forest behind the character, stray pixels at the feet, a "0" in a chest (2026-12-30, reported by the user)

- **A box with trees behind the character** (long coat, the fifth style), pixels beside the feet of other styles: the sleeve sheets `Player_N_8` are 40 wide, and the composite arm's frames lie further
  right. Vanilla reads the texture's edge there; here textures share a page, and the neighbour showed (`Background_92`). The plain sprite passes (point, linear, anisotropic) now keep to their texture
  (`v_bounds` in `sprite.vert`), as the dye passes did. Test: `trs_render_vk/tests/outside_gpu.rs`.
- **A coin with the number 0 that stayed in its slot:** the fade of a coin that is gone. `CoinSlot.UpdateSlotAnims` was never called, so no coin animation ended. It runs with the frame's ticks now, and
  a click on a slot, Loot All, Deposit All and another chest reset the slots (`CoinSlot.ForceSlotState`; the client does it itself for 30 frames after the click, `CoinEntry::quiet`).

## The character creation (2026-12-30, reported by the user)

- **The colour bars did not move, nor the voice's pitch:** the menu told its pages that the mouse button is not held (`DrawInput::trigger_left`).
- **The small figures of the styles** are drawn smooth, as the hair styles: the user's choice. Vanilla's `UICharacter` asks for `PointClamp`, which gives uneven pixels at a menu scale that is not whole. The large
  figure above, and those of the character list, stay as vanilla's.
- **The hair styles come up together:** their sheets are loaded from the character list on, in the order of the page (`Figures::want_hairs`), and none is shown before the first 40 are there. Vanilla shows one more each
  frame (`SkipRenderingContent`); that is left out (the user's choice).
- **Found while checking:** the tips at the bottom (`CharacterCreationTipsProvider`) were missing; a new name stood too far to the right until the page was laid out again.
- Gone through by script at 1920x1080: every tab, bar and button, the scrolled hair styles, name, Create, Back (`tools/capture/creation-colours.script`, `creation-style.script`). Not by script: the sound of the voices.
