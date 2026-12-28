# Plan 82: step 14, the mod loader (written 2026-12-27, asked by the user; 14-0 done the same day)

Goal, unchanged: a mod can change the whole game, as with tModLoader (`PLATFORM_ARCHITECTURE.md` §10). tModLoader's own mods do not run; their
translator is a separate project after this step (§13, decision 8). With no mods the game stays vanilla (`VALIDATION_RULES.md`).

**Where this plan and §10 differ, this plan holds.** §10 was written for the old Rust code.

## What changed since §10

| §10 says | Now |
|---|---|
| Step 0b prepared the hooks (`plans/62`) | Removed in the clean-up of 2026-12-25: nothing called them. To be made anew |
| Hooks are written into the ported modules | The rules are in `trs_game/src/state/`, written by the translator and never edited by hand. Hooks come from translator rules |
| Defaults are data tables | Items: yes (`terraria_rs`). NPCs and projectiles: translated code (`set_defaults`) |
| Baked first, WASM second | WASM by default, baked by choice (decision 7, 2026-12-21). The packaged game has no compiler, so its players can only use WASM |
| Gate: `mybase` hash unchanged | No hashes. The scripted comparisons (`tools/game-calls.sh`, `play-ticks.sh`, `pair-check.sh`, captures) with no mods, before and after |
| Mods only emit commands | Open, see "How a mod reaches the game" |

## What the code offers (measured 2026-12-27)

- **Hook points are few.** `NPC.AI`, `Projectile.AI`, `ApplyEquipFunctional`, `UpdateArmorSets`, `SpawnNPC`, `SetupRecipes` and the drop database's
  `Populate` have one caller each, `SetupShop`, `UpdateBuffs` and `UpdateBiomes` two. A hook at the start and end of the method itself catches every caller.
- **The way to put them in exists:** `tools/worldgen-translate/NetSource.cs` rewrites places in vanilla's text before it is translated and stops when a
  rule no longer fits. The mod hooks get their own file of such rules.
- **The game's content numbers are fields** (`g.item_id.count` and so on, 8 of them, about 236 uses) set at the start, before the arrays that
  use them. Setting them higher makes the arrays larger by itself.
- **The client's are constants:** about 18 (`ITEM_COUNT`, `NPC_TYPE_COUNT`, `TILE_COUNT`, ...) in `trs_client`, `trs_present`, `trs_ui`, `trs_world`.
- **The client is another program** than the game and has its own item table, recipes and sets. A change made by a mod must reach both.
- **Ready:** passes of the world generator by name (tested), interface layers, player draw layers, screens, sounds and music by name, gamepad pages.
- **Network:** numbers have room (16 bits; one byte only for prefix, hair, hair dye, moon, invasion), a mod's data can follow a message, abilities by
  name in the greeting. The comparison of mod lists is not built.
- **Art is found by path** (`Images/Item_1`): replacing it or adding a name is one place, `trs_assets`/`content.rs`.
- **Tools on this machine:** the `wasm32-unknown-unknown` target is installed and `wasmtime` 49.0.3 is in cargo's cache. Whether all it needs is
  there too is seen in 14-0; anything to download is asked first.

## Design

**One mod, two halves.** The game's half (rules, content) runs in the host, the client's half (drawing, interface, settings) in the client. Both are in one
package: a folder in `mods/` with `mod.toml` (name, version, needs), the code, art, sounds and texts.

**The game tells the client.** After loading, the game sends the tables that differ from vanilla (items, recipes, sets, names, numbers of the new content) over
the link, once. So there is one source, and the optional 14h (players without the server's mods) later uses the same message.

**Loading, in this order:** find mods, sort by need; vanilla's start; each mod registers its content; numbers and arrays grow; mods change anything;
recipes and drops; freeze. After that nothing changes during play.

**Hooks.** Per hook a list by kind, made at the freeze. `pre` may say "not vanilla's", `post` runs after. With no mods a hook costs one question.
Names and order as in tModLoader (`ModItem`, `GlobalNPC`, `PreAI`, `AI`, `PostAI`), so the later translator stays mechanical.

**How a mod reaches the game (settled by 14-0: calls; see its result).** §10 wants copies in, commands out. tModLoader's shape needs answers at once: `NewProjectile`
returns the slot, `Main.rand` is drawn in order, a tile is read in the middle of the AI. The state belongs to one thread, so a call back into the game is
safe. Proposal: the NPC or projectile itself is copied in and out, the rest are calls. 14-0 measures both.

**NPC and projectile numbers:** a mod changes them after vanilla's `SetDefaults` has run (a `post` hook that holds plain data), so no table is needed.

**Saves.** Vanilla's files stay readable without mods: only vanilla's numbers and counts go into them (the world file stores lists as long as the
number of kinds). What is a mod's goes into a file beside it, by `mod:name`. When the mod is missing, its things are kept there and come back with it.

**Errors.** A WASM mod that fails or runs too long is switched off with a message; a baked one ends the game with the mod's name.

**The four levels** stay: data, hooks, whole systems replaced (baked only), patches to the engine (the source, or a translator rule).

## Sub-steps

Lines are rough. Each ends with a test mod that does what is written there, and with the no-mods comparison. Stop and report after each.

| Step | What | Lines | Done when |
|---|---|---|---|
| **14-0** | **Trial.** A rule file for hooks; `PreAI`/`PostAI` of NPCs; one test AI baked and in WASM, with copies and with calls | 400-600 | done: see "14-0 result" |
| **14a** | Registry, loading order, `mods/` with its list, load report, growing the content numbers (client's constants too), tables to the client, files beside the saves | 1,200-1,700 (was about 1,100) | done: see "14a result" |
| **14b** | Data: numbers of items, NPCs, projectiles; recipes, drops, shops, sets, texts | 600-900 (was about 1,150 with tests) | done: see "14b result" |
| **14c-1** | Items, projectiles, buffs with code; art and sounds by path, replacing vanilla's too | 1,000-1,400 (was about 1,800 with the writers' library and tests) | done: see "14c-1 result" |
| **14c-2** | NPCs: AI, drawing, hits, death, drops, spawning, shops, bestiary; bosses and events with their "beaten" marks | 900-1,300 (was about 1,700) | done: see "14c-2 result" |
| **14c-3a** | Blocks, ore, walls, furniture, places to make things at | (1,200-1,700 with 14c-3b) | done: see "14c-3a result" |
| **14c-3b** | Equipment with its looks, set bonuses, damage classes, prefixes, mounts, player data | about 1,000 | done: see "14c-3b result" |
| **14c-3c** | Chests, signs, doors, block entities, banners, biomes | 500-800 | a chest of a mod keeps its things without the mod |
| **14d** | Whole systems replaced: spawning, music, an interface layer, a draw layer, a generator pass; the engine's own interface for baked mods | 600-900 | a mod replaces each of the five |
| **14e-1** | The Mods menu, and saves of their own for games with mods (asked by the user, before 14c-3c) | 1509 | done: see "14e-1 result" |
| **14e** | Settings, keys, chat commands, own windows, skies and shaders | 1,000-1,500 | a mod with a settings page, a key and a sky shader |
| **14f** | Multiplayer: compare lists, agree on numbers by name, a mod's own messages and data; the Mods menu with Single Player, Multiplayer and Mod Settings (below) | 700-1,100 | two games with the mods play together, joined and hosted from the Mods menu; a player with another list is told what is missing; the settings of a mod are changed from the menu |
| **14g** | WASM finished: limits, cache, a template to start a mod; the check of a set of mods without a window (quick part) | 700-1,000 | baked and WASM give the same ticks; a broken set is reported before the game opens |
| **14i** | Gate: a heavy load, the comparisons, both packages, the guide for mod writers | 300-500 | see below |
| 14h | Optional (user, 2026-12-24): players join without the server's mods. Only when asked | 2,000-3,000 | as in `PLATFORM_ARCHITECTURE.md` §10 |

Without 14h: **8,600 to 12,600 lines**. WASM is not left to the end: from 14c on every hook is made for both kinds. The deep part of the check of mod
sets (each mod alone against all together) and the translator come after this step.

**Time (Claude's, a guess):** one to two working days, 14-0 about an hour. Basis: step 13 was of the same kind and took from 9:21 to 17:04 on
2026-12-25, pauses included; every change of a rule needs a new build of `trs_game` (about 4 minutes).

**The Mods menu in 14f (user, 2026-12-27; for consistency with the main menu):** its rows become *Single Player* (today's *Play*), *Multiplayer* (join, host and play, the server list, all with the modded characters and
worlds), *Manage Mods*, *Mod Settings*, *Back*. *Mod Settings* has only the settings of the mods, one page for each mod that is on and has any; the game's own settings stay in the main menu. The pages themselves and how a mod
declares its settings come with 14e. The main menu's Single Player and Multiplayer stay vanilla.

**Order:** 14-0, 14a and 14b come first, in this order. After 14c-1 the others can change places; 14f and 14g need 14c, 14i is last.

## 14-0 in detail

1. `ModSource.cs` beside `NetSource.cs`: a rule at the start and end of `NPC.AI`. `run-state.sh`; only `npc.rs` may differ.
2. `trs_game/src/mods.rs`: the list by kind, empty by default.
3. The same AI (a walker that reads tiles, draws random numbers and shoots) baked, in WASM with copies, in WASM with calls.
4. Measure with the crowds of plan 77 (`trs_host --ticks 900 --crowd NPCS,SHOTS`), three runs each:

## 14-0 result (2026-12-27)

(The trial's code, `tools/mod-trial.sh` and `rust/mods/walker`, was taken out in 14c-1: `wasm.rs` holds the chosen way now.)
`tools/mod-trial.sh` (about a minute), i7-1255U, mean of three runs. The test AI (`rust/mods/walker/src/ai.rs`, one source for all kinds) looks at 24 tiles, draws a
random number now and then, shoots. "AI" is the time in the mod for all 200 NPCs of a tick.

| | 200 NPCs: tick / AI | 200 NPCs, 1,000 shots: tick / AI |
|---|---|---|
| Before the hooks | 0.58 ms | 3.10 ms |
| Hooks in, no mods | 0.60 (six more runs each: 0.57 and 0.58) | 3.11 |
| Baked | 0.60 / 0.036 | 2.98 / 0.047 |
| WASM, copies | 0.64 / 0.067 | 3.01 / 0.079 |
| WASM, calls | 0.65 / 0.074 | 3.02 / 0.087 |

- **Go on:** hooks without mods cost nothing that can be measured; WASM is 25 times under the limit of 2 ms. All three kinds send the same bytes over the whole run.
- **Chosen: calls.** Copies save 10 % and bring a fault: what the game changes on the NPC while the mod runs is overwritten by the old copy. A call and back costs about 6 ns.
  Copies stay possible for a hook that reads very much.
- **The test AI is small.** What a mod calculates itself, and how much slower that is in WASM, is not measured here; 14i does it with a heavy load.
- **Hook in the translated code:** `ModSource.cs` (rules), `ModHooks.cs` (what they call), `trs_game/src/mods.rs`. One place of `npc.rs` changed. `NPC.AI` leaves in 143 places, so the hook stands
  around its one caller, not inside. The same is to be checked for each new hook: how many callers, how many ways out.
- **A mod called while it waits for the game** (its AI hits an NPC whose hook is its own) works, tested with calls and copies.
- **A mod that fails or hangs** is switched off, vanilla's code goes on (`tests/mods_wasm.rs`). A hang is noticed after 1 second; for the game that is one long stop. 14g decides the time.
- **Price of WASM:** the host grows from 40 to 55 MB; making a small module ready takes 17 ms at the start. Everything needed was in cargo's cache. It is a feature of `trs_game` (`wasm`), off until a mod can bring code (14c-1).
- **No mods, nothing changed:** the bytes sent over 900 ticks are those from before the hooks (quiet, 200 NPCs, and with 1,000 shots). A new recording of the original (NPCs, items, movement): all 12,786
  ticks the same. `tools/pair-check.sh`: all equal. Ten older recordings: the same output with and without the hook, 285,000 ticks.
- **Old recordings are out of date** (`~/.cache/trs-state/play`, 24 and 25 December: before the network's fields). Record anew for each group of hooks: `PARTS=npcs,items,move SIZE=3 tools/play-ticks.sh`, two
  minutes. **Open:** the scene of clicks (`PARTS=clicks`) stops being equal at a click, also without the hook: since 0acd904f the client sends `Main.stackSplit` with the click and other
  clicks set it to 0, the recorder still played the old form. **Settled in 14a:** the recorder follows; recorded anew, all 555 ticks are the same, so nothing else was behind it.
- **Building:** a change in `trs_game` costs 3.6 minutes, a new translator output as much again. So hooks are added in groups; tests go into `tests/`, which only links; what a mod's
  module does needs no build of the game.

## 14a result (2026-12-27)

**The folder.** `Mods` in the folder of the saves (in the beta: `Terraria-port-data/Saves/Mods`). Example: `rust/mods/sample`, to be copied there. Since 14e-1 it is read only for games started from the Mods menu.

| File | What |
|---|---|
| `Mods/<any folder>/mod.toml` | `name`, `version`, `needs = [names]` |
| `.../items.toml` | `[[item]]`: `name`, `like` (an item of vanilla by its name in the code), `title`, `tooltip`, and any of 42 values (`field` in `mods/load.rs`) |
| `.../Images/NAME.png` | its picture, one still frame, at most 1,024 wide and high; without one it looks like the item it is like |
| `Mods/disabled.txt` | names of mods that stay out, one a line (Manage Mods writes it) |
| `Mods/last-load.txt` | written at each start: what was loaded, and why something was not |

- **A mistake keeps the whole mod out**, with the reason, and the game goes on: a bad file, a word nobody knows, a missing need, needs in a circle, a name taken.
- **The folder is read once per program.** Changes count from the next start on.
- **Numbers** start at 6196, in the order of loading (needs first, then by name). They are never saved: the name is `mod:item`. Only items grow so far; the other kinds grow with their content (14c).
- **An item starts as the one it is `like`** (`item_set_defaults`), and stands in the same lists for prefixes. In vanilla's other lists (`ItemID.Sets`), and wherever the code asks for one number, it is
  nobody: 14b (sets) and 14c-1 (code).
- **Saves** (`mods/saves.rs`): the `.plr` and `.wld` stay files of vanilla. While one is written, the places with a mod's item are empty; name, place, stack, prefix and favourite go into `FILE.mods`
  beside it, with backups like the save's own. Covered: everything a character carries, wears or stores, the hand and the windows, chests, frames, racks, mannequins, hat racks, platters, jars, leashed critters.
- **Without the mod** a yellow line in the chat says what is kept. It is written again with every save and comes back with the mod: to its place, for a character else to a free one, else it waits.
  A `.mods` file that cannot be read is put aside (`.bad1`), not overwritten.
- **Link:** down kind **0x9A** (`terraria_rs/src/item/modded.rs`): records, names, tooltips, picture files. Sent once, first of all, and only when there are items. **Kept by the client:** that list,
  with the pictures (`trs_assets::root::set_instead`) and texts. No snapshot change.
- **Rule for the translator:** `ContentSamples` takes an item's name from `mods::item_key`.
- **New dependencies:** `toml`, `png` (both were in cargo's cache).

**Checked.** No mods, and a mod without content: the same bytes sent as before 14a (900 ticks, 200 NPCs, 1,000 shots). Against the original: 12,786 ticks of NPCs, items and movement and 555 of clicks, all the
same; `tools/pair-check.sh` all equal. `trs_game/tests/mods_items.rs` (`TRS_MOD_WORLD=` a copy of a world for its last part): a character and a world with the mod, without it, and with it again among other mods.
In the window (`tools/capture/mods.script` with `TRS_CAPTURE_MODS`): held, swung, on the ground, eaten, tooltip; and through the menus with a character whose mod is missing, then back.

**Places that go over all items** (the risk below): nothing draws at random from all of them by number. What goes over all: samples, the lists of sorting and research, emergency stacking of the world's items.
The item a slime or a statue's mimic carries is accepted up to the new count.

**Left open:** in multiplayer a mod's item becomes nothing on a server without the mod (14f compares the lists). Journey's research did not know mods' items (14b: now it does).

## 14b result (2026-12-27)

A mod's folder can hold these files too; every row is checked when the mod is read, and a mistake keeps the whole mod out with file, row and reason. Names are those of vanilla's code, a mod's
item is `mod:name` (its own, or that of a mod in `needs`). Example of each: `rust/mods/sample`. The words in full: the head of `trs_game/src/mods/content.rs`.

| File | Rows |
|---|---|
| `items.toml` | `[[change]] item`: any value of `[[item]]`, title, tooltip. For both: `groups` (recipe groups), `sets = { Torches = true }` (`ItemID.Sets`), `research` (Journey; 0: never) |
| `npcs.toml` | `[[change]] npc`: title and 11 values, put in before the world's difficulty. The slimes with a number of their own can be changed; those that are only a size of another kind not |
| `projectiles.toml` | `[[change]] projectile`: title and 13 values; damage and speed are the weapon's |
| `recipes.toml` | `[[recipe]]`, `[[remove]]` (all of a result, or those `with` an ingredient). Station: the item that puts it up, or `DemonAltar`; only the 35 tiles vanilla crafts at |
| `drops.toml` | `[[drop]]`, `[[remove]]`; `npc = "all"`; `when` = hardmode, before_hardmode, expert, not_expert, master, after_plantera |
| `shops.toml` | `[[sell]]`, `[[remove]]`; price in copper; `PainterDecor` is the painter's second shop |
| `texts.toml` | any text by its key |

- **Hooks:** 6 places (`ModSource.cs`): the numbers of NPCs (twice) and projectiles, recipes, drops, a shop. The rest is in `Game::start`, `initialize` and `given::item_set_defaults`.
- **A new item stands in vanilla's lists** where the one it is `like` stands, but for shimmer, banners, quest fish and what is made from recipes. Its research count is that one's too, else 1.
- **Link:** kind 0x9A grew: changed items, all recipes and recipe groups (only when a mod touches them), texts. **Kept by the client:** those. No new kind, no snapshot change.
- **Room for recipes** grows with the mods (vanilla's is 3,700).
- **A removal that finds nothing** is told in `last-load.txt`; the mod still loads.

**Checked.** Without mods: 21,828 ticks of moving, items, gear and NPCs recorded anew from the original, all the same; `tools/pair-check.sh` all equal. `tests/mods_items.rs`: one change of each kind
against a game without mods, and 14 mistakes. In the window (`tools/capture/mods-changes.script`): the changed sword and its tooltip, the ration made by hand, the merchant without torches and with rations,
the slime's name (the arena gives its NPCs 5,000 life, so the 60 is seen by the test only).

**Left open:** the bestiary page shows vanilla's numbers and drops (its table is the client's; 14c-2). A drop that is one choice among several cannot be removed by itself (as with tModLoader's
`RemoveWhere`). The client's own lists of kinds do not know `sets` (animated, pulsing, trap signs: 14c-3, with the drawing of items).

## 14c-1 result (2026-12-27)

**New things by files** (example of each: `rust/mods/sample`; the words: the head of `trs_game/src/mods/load.rs`)

| File | What |
|---|---|
| `projectiles.toml` | `[[projectile]] name, like, title`, the values of `[[change]]`, `frames`, `frame_time` (the frames go by themselves), `glow` (as bright as it is, also in the dark) |
| `buffs.toml` | `[[buff]] name, like` (its lists, and its picture without an own one), `title, tooltip, debuff, no_save, no_time` |
| `items.toml` | also `shoot`, `buff` (with `buff_time`), `use_sound`: names of a mod's things (`mod:name`) or of vanilla's |
| `Images/NAME.png`, `Sounds/NAME.wav` | the picture of the item, projectile or buff; a sound (16-bit PCM) |
| `Replace/Images/KEY.png`, `Replace/Sounds/KEY.wav` | in the place of vanilla's file `KEY` (`Item_1`), from the menu on |
| `mod.wasm` | the mod's code |

**Code.** A mod's functions are found by their names: `item_NAME_shoot`, `projectile_NAME_ai`, `buff_NAME_npc`, `npc_NAME_pre_ai`; NAME is its own thing, one of vanilla's, or `all`. 17 of them, listed in
`rust/mods/api/src/lib.rs`, the library mods are written with. `tools/build-mod.sh FOLDER` builds `FOLDER/code` into `FOLDER/mod.wasm` in about a second; the game is not built again.
What a mod reaches of the game: `trs_game/src/mods/reach.rs` (values by number, tiles, random numbers, shots, hits, buffs, dust, light, sounds, drops).
A name nobody knows, a function called with the wrong values, or a module that asks for what the game has not: the mod stays out, with the reason. Code that fails or hangs during play: that mod's code is off
until the next start, and the chat says so. Baked mods use the same `Hooks` (`mods/baked.rs`, none yet).

- **A new projectile is made as its `like` and behaves like it.** Vanilla's code asks for the number in thousands of places, so it sees the number of `like` while its AI, movement, end and effects on
  those it hits run (`enter_projectile`, `leave_projectile`), and the mod's code always the own one. Between them it has its own number: counts of a player's shots, saves of places, messages.
- **Hooks:** 23 places more in `ModSource.cs`. `Kill` and five others leave in many places, so vanilla's became `…OfVanilla` with a method of the old name around it.
- **Buffs of mods and the saves:** they are taken out while the character is written and kept in `FILE.mods` by name with their time, as the items are.
- **Link:** kind 0x9A grew by the projectiles, buffs and files of sounds; in 0x99 the kinds of sound from 1000 on are the mods'. **Kept by the client:** those. No new kind, no snapshot change.
- **`wasm` is on by default.** Its clock starts with the first mod that has code.

**Checked.** Without mods: 12,786 ticks of moving, items and NPCs recorded anew from the original, all the same; `tools/pair-check.sh` all equal. `tests/mods_wasm.rs`: new things with their numbers and
lists; code of an item, a projectile and buffs in play; code that fails or hangs is switched off; wrong code stays out. `tests/mods_items.rs`: buffs through a save without and with the mod. In the window
(`tools/capture/mods-weapon.script`): the Ember Staff in the hand with its own picture, its shots (one, every third time three), hits, the burning, the buff with picture and text, the tooltip, and vanilla's
item 5 with a replaced picture. All suites of the client, drawing, sound and game pass. The Windows version compiles with WASM in it (checked only, not linked or started). **Not heard:** the sound of the staff
(a test covers the player of sounds, no ear did). `trs_host` is 59 MB with WASM.

**Left open:** a sound that goes on (`PlayTrackedSound`) cannot be a mod's; ogg files are not read. A projectile without an own picture is drawn whole as its `like`, one with a picture in vanilla's plain way
(no trail, no afterimage). In multiplayer the other side does not know the numbers (14f). A replaced picture should have the size of vanilla's: parts are cut out of it where vanilla has them.

## 14c-2 result (2026-12-27)

**New NPCs by files** (`npcs.toml`, `[[npc]]`; example: `rust/mods/sample`; the words: the head of `read_npc` in `trs_game/src/mods/load.rs`)

| Word | What |
|---|---|
| `name, like, title`, the values of `[[change]]` | made as `like` and then changed; `width`, `height` and `boss` are new among the values |
| `Images/NAME.png` with `frames`, `frame_time`, `glow` | own frames that go by themselves, drawn plainly; without `frames` the picture is laid out as that of `like` and is drawn like it |
| `Images/NAME_head.png` | the head on the map, in the housing window and (a boss) at its bar |
| `spawn = { chance = [1, 8], where = ["forest", "night"], when = "…" }` | in the place of what vanilla would let appear; 24 places (`load::PLACES`) |
| `boss = true` | when it has died, the mark `MOD:NAME` is set in the world |
| `arrives = "always"` or a `when`, `names`, `chat` | a townsperson: when he may move in, his names, what he says; `like` has to be one |

In `drops.toml` and `shops.toml` the names of mods' NPCs work too. `when` everywhere also takes `after:MOD:NAME`: that mark is set. The shops of townspeople get numbers from 26 on.

**Code.** 7 functions more: `npc_NAME_spawn_chance`, `_hit`, `_hit_player`, `_kill`, `_can_arrive`, `_chat`, and `world_tick` for events; all of `npc_…` also for vanilla's (`npc_DemonEye_ai` in the sample).
New to reach: make NPCs, call a boss, shots of NPCs, count and target, marks (read and set), a line in the chat, values of the world. **Events** are marks and `world_tick`: the sample's rain of cinders.

- **Same way as projectiles:** vanilla's code sees `like` while it updates, strikes, shows hits and talks (`enter_npc`, `leave_npc`), the mod's code always the own number. **It dies as itself**: so it has only
  its own drops, and vanilla's marks, achievements and invasion counts of `like` are not touched. The mark comes after its drops are chosen.
- **Hooks:** 15 places more in `ModSource.cs`, a class of condition for drops (`Mark` in `ModHooks.cs`).
- **Saves:** townspeople of mods, their rooms, whether they shimmered, and all marks are in `FILE.mods` beside the world; the `.wld` stays vanilla's. Without the mod they wait there. Kills and talks for the
  bestiary are texts in vanilla's file already and stay in it.
- **Link:** kind 0x9A grew by the NPCs and the pages of the bestiary that are not vanilla's. In NPC rows of the snapshot `visual_index` (until now only a projectile's) is the own number and `type_` that of `like`. The
  progress feed's bestiary rows are as many as there are kinds. **Kept by the client:** the list. No new kind, no larger snapshot.
- **The bestiary's pages** show the mods' NPCs, and changed numbers and drops of vanilla's (left open in 14b).

**Checked.** All 3,971 tests, the new ones among them: a new enemy, a boss with its mark, a townsperson with a shop and a house, a vanilla AI replaced, saving and loading. In the window with the sample
(`tools/capture/mods-npcs.script`, the pictures looked at): the Stoker's talk, name and shop; Cinders; the Demon Eye with other code; the Heart by its bell, its bar, head, fire, death and drops; its page in the
bestiary. Not seen in the window, only in tests: the spawning by night, the moving in by itself, the rain of cinders. Without mods nothing changed: `tools/play-ticks.sh` (NPCs, items, moving) 12,786 ticks the same as
vanilla's, `tools/pair-check.sh` all equal.

**Left open:** own buttons in the talk (a mod's townsperson has those of vanilla: shop, happiness, home, close; 14e, with own windows). His happiness is that of `like`. An own picture of a townsperson needs all of vanilla's
frames. When it dies, an NPC bursts into the pieces of `like` (the sample's Heart into those of the Eye); there are no own pieces yet. A boss of several parts (a worm) needs code that makes and joins its parts. A mod's NPC gives no banner (14c-3, with the tiles). Players without the mod online: 14f.

## 14c-3a result (2026-12-27)

**Blocks, furniture and walls by files** (`tiles.toml`, `[[tile]]` and `[[wall]]`; example: `rust/mods/sample`; the words: `read_tile` and `read_wall` in `trs_game/src/mods/load.rs`)

| Word | What |
|---|---|
| `name, like, title` | behaves as `like` of vanilla: solid or not, its frames, how it joins its neighbours, its size as furniture |
| `Images/NAME_tile.png`, `Images/NAME_wall.png` | laid out as the picture of `like`; without one it looks like it |
| `min_pick`, `hardness` | the pickaxe it needs, how many times as long it takes |
| `light = [r, g, b]` | its light |
| `drop` | what it leaves; without it the item that places it; `"none"` |
| `ore = { veins, depth, size, length, old_worlds }` | veins in new worlds, with `old_worlds` once in every world that has none yet |

An item puts it down with `places = "MOD:NAME"`. In recipes `station = "MOD:NAME"` works; a mod's anvil also counts as an anvil. At most 29 such stations are shown in the window.

**Code:** `tile_NAME_tick`, `_use`, `_break`, also for vanilla's (`tile_Dirt_break`); to reach: look at, put and break tiles and walls.

- **Numbers:** tiles from 754, walls from 367, in the world itself. What vanilla decides by one tile's number sees `like` (`enter_tile`, `leave_tile`); its lists have the new number where they have `like`.
- **Hooks:** 15 rules more in `ModSource.cs`. `tile_id::search_id` and `wall_id::search_id` are translated now.
- **Furniture** falls when a part of it is missing or vanilla would not let it be put there any more (`frame_tile`).
- **Saves:** the `.wld` is written with `like` in the place of each, and stays one vanilla can open; where the own ones are is in `FILE.mods`. Without the mod they wait there, and come back where `like` still stands.
- **Ore** comes when a world is loaded, not in the generator: the generator stays vanilla's, and a world made by any program gets it. The same world gets the same veins. `new` and `ore` rows in `FILE.mods` say what is done.
- **Link:** no new kind. 0x9A grew by tiles, walls and stations; tile records carry the new numbers; free bits of the nearby stations are used. **Kept by the client:** the own numbers beside its tiles.

**Checked.** All 3,973 tests; new ones: blocks, furniture and walls put, hit, broken, with what they leave and their code; a world saved with the mod, opened and saved without it, and opened with it again (its numbers
others by then); ore in a world made new, once and always the same, and none in a played one without `old_worlds`. In the window with the sample (`tools/capture/mods-tiles.script`, the pictures looked at): ore, anvil and wall
put by hand, the anvil's buff, a copper pickaxe that cannot and a gold one that can break the ore, its item, the Ember Blade offered at the new anvil, the light of ore and anvil in the dark. Not seen in the window: the veins
in the ground, a new world from the menu. The Windows check is clean. Without mods nothing changed: `tools/play-ticks.sh` 12,786 ticks the same as vanilla's, `tools/pair-check.sh` all equal.

**Left open:** the map shows the colour and name of `like`, and dust and sound are those of `like`. A mod's sand does not fall. Chests, signs, doors and what holds items are refused as `like` (14c-3c). A tile has no `sets` of its own.
Before furniture is put down there is no picture of where it will stand; the port does not have it for vanilla's either (a job of its own). Players without the mod online: 14f.

## 14c-3b result (2026-12-27)

**What is worn, by files** (all words: the head of `trs_game/src/mods/gear.rs`; example: `rust/mods/sample`)

| File | Word | What |
|---|---|---|
| `items.toml` | `worn = "picture"` or `{ hand_on = "…", hand_off = "…" }` | its own look on the body, laid out as the picture `like` has there |
| | `equip = { defense, life, mana, damage, crit, move_speed, minions, … }` | what it gives to who wears it; `works_like = ["HermesBoots"]` gives what an item of vanilla gives |
| | `class`, `mount`, `wing_time` | its kind of damage, what it calls, how long its wings carry |
| `equipment.toml` | `[[class]]` | a kind of damage; its weapons are also melee, ranged, magic or summon (`like`), whose bonuses count for them |
| | `[[prefix]]` | a word for swords, magic, accessories, …, with its values; it comes by itself and at the smith |
| | `[[set]]` | the parts (several items for a part are allowed), the bonus text, what it gives |
| `mounts.toml` | `[[mount]]` | behaves as the mount `like` calls, with its own speeds, buff and pictures |

**Code:** `item_NAME_equip`, `set_NAME_equip`, `player_tick`, `player_hurt` (the damage, or none), `player_die`; to reach: `Player::add_class`, `value` and `set_value` (kept with the character), ten more values of players.

- **Numbers:** a piece with its own picture has its own number (heads from 293, bodies 262, legs 254, …), so what vanilla does for one piece by its number does not happen; its lists have the new number where they have `like`.
  At the places with one-byte numbers there is room for 76 to 123 new pictures in all. Prefixes from 98: 158 in all (the byte stays). Mounts from 66: vanilla sees `like`, the own one is known by its buff.
- **Hooks:** 17 rules more in `ModSource.cs`. Rolling a prefix is one piece of code for vanilla and mods (`terraria_rs::item::prefix`).
- **Saves:** a prefix of a mod on an item of vanilla goes to `FILE.mods` (`word/PLACE`), by name; without its mod it waits, and finds its item again also in another place. Values of code are `value` rows.
- **Link:** new down kind 0x9B: how much more of each kind of damage the local player has, for the tooltip, sent when it changes. 0x9A grew by looks, mounts, prefixes and kinds of damage. **Kept by the client:** both.

**Checked.** All 3,977 tests. New tests: looks, what a piece, a set, a kind of damage, a prefix and `works_like` give, the mount by its buff, being hurt and dying by code; a character saved with the mod, and read without
what is kept beside him; twelve mistakes in the files, each with its reason. In the window with the sample (`tools/capture/mods-armour.script`, the pictures looked at): helmet, mail and greaves put on by clicks, standing, walking,
jumping and casting; 27 ember damage where the staff has 22; the names and lines of both prefixes; the set in green as (3/3); the saddle, riding and jumping. Not seen in the window: rolling a mod's prefix at the
smith, the fifth blow in smoke, wings and accessories with a picture of their own (only tested or built). The Windows check is clean. Without mods nothing changed: `tools/play-ticks.sh` 12,786 ticks the same as vanilla's, `tools/pair-check.sh` all equal.

**Found on the way:** the window never marked an item as worn, so vanilla's sets stayed grey in their text too, and items in slots for looks did not say that they give nothing. Both are as in vanilla now (`ItemSlot.MouseHover`).

**Left open:** what vanilla draws or does for one piece by its number (a robe's skirt, a glow, wings that move in their own way) comes from `like` in the window only. A mount has the size and the frames of `like`.
Values of code are known only in the game of the one who plays; the others online see what comes of them. A mod's prefix has no list of its own at the smith. Hair, hair dyes and dyes of mods are not there.

## 14e-1 result (2026-12-27): the Mods menu and separate saves

**The user's idea:** worlds and characters with mods are reached from the Mods menu, so nothing has to be switched and the two never mix. Single Player and Multiplayer are always vanilla.

- **Main menu, Mods:** *Play* (characters, then worlds, both titled "(Modded)", then the game), *Manage Mods* (each mod with its state; turn on or off, details, delete, all on, all off, open the folder), *Back*.
- **Folders:** vanilla's stay `Saves/Players` and `Saves/Worlds`. With mods: `Saves/Modded/Players` and `Saves/Modded/Worlds`, with their own achievements. The mods: `Saves/Mods`.
  **The name decides:** the game part reads mods only if its save folder is called `Modded`, and takes them from `Mods` beside it (`mods/manage.rs`, `mods_of`). `trs_server` follows the same rule.
- **Copy, never move:** a button under each list copies a character or a world of vanilla. Vanilla's own is not touched. After a copy the list is back, with the new row (asked by the user).
- **Delete** moves the mod to `Mods/removed`.
- **Changes count at the next Play.** The window stays open: another game part is started, and pictures, sounds, names and texts of the mods are dropped on the way back.
- **A mod that cannot be loaded:** Play names it with the reason, and offers to play without it.
- **The game part ends by itself:** the window goes to the Mods menu with the reason and the mods that were on. What was played since the last save is lost.
- **Other mods than the last time** (`Modded/played-with.txt`): a warning before the world opens when one is off, gone or of another version. One more mod is no question.
- `mod.toml` can also have `title`, `author` and `description`.
- **Link:** no new number, no snapshot change.

**Checked.** All 3,985 tests, the Windows check. Without mods nothing changed: `tools/play-ticks.sh` 12,786 ticks the same as vanilla's, `tools/pair-check.sh` all equal, `tools/join-check.sh` (joining and hosting by the menu) as before. In the window (`tools/capture/mods-menu.script`): every page; off, on, delete; a character and a world copied; the world with a replaced picture and name, and vanilla's world after it in the same window without
them; the game part killed on purpose in a world and behind the menu, the page with the reason, and playing again; one mod off, the warning, and playing on.

**A mod for trying things:** `rust/mods/frost`, the Frost Test Kit (asked by the user). Everything is made by hand from one block of dirt, and each tooltip says what must happen: weapons, a drink, an accessory, a block, a mount, a
townsperson with a shop, a slime and a boss. Seen in the window; not seen: Frosty's other line after the boss, and digging with the changed pickaxe.

**Left open then:** multiplayer and settings of mods (built with 14f, below). Not seen: Open Folder.

## 14c-3c to 14i result (2026-12-27; built in one go on the user's word, one full check at the end)

The example for all of it is `rust/mods/hearth` (own drawings and music); `docs/MODS.md` is the guide for mod writers.

**14c-3c, what holds something or opens.** A mod's tile may be `like` a chest, dresser, sign, tombstone, door, gate, trapdoor, item frame, rack, mannequin or banner. While vanilla's code uses one,
the whole object stands as the one it is like and gets its own number back afterwards (`objects.rs`, `enter_object`/`leave_object`; rules in `ModSource.cs`), so vanilla's code did not have to learn new
numbers. A door is two tiles, the shut one names the other (`open`). Banners: `banner = "item"` of an NPC. Biomes: `biomes.toml`, counted as vanilla counts its own. Without the mod a chest is
vanilla's with everything in it, and a mod's items in it wait in `.mods` (`tests/mods_whole.rs`).

**14d, whole parts replaced.** Spawning (`world_spawn`, `player_spawn_rate`, `player_spawn_most`), music (`Music/*.wav`, of a biome or by code), a layer of the interface (`hide`, and own drawings),
a layer of drawing (in the world, behind it, the sky's color), passes of the generator (`no_passes`, `world_generate`). Built-in code uses the same trait `Hooks` (`baked.rs`).

**14e, settings, keys, commands, windows, skies, shaders.** `settings.toml` (switch, number, choice; keys that can be changed), `command_NAME`, `talks.toml` and `talk_NAME`, `player_draw` and
`player_click`. Shaders are GLSL, compiled in the game (crate `trs_shader`, naga; one new pipeline for each). What a mod shows is said anew each tick and sent when it changes.

**14f, with others.** Both sides compare the game's version and the list of mods with their files' sums before anything else; who does not fit is told what is missing, what is too much and what is another version.
Then both have the same files and so the same numbers; nothing has to be translated. Own messages of mods: net module 15. The server's value counts for `shared` settings.
The Mods menu has the rows the user asked for: Single Player, Multiplayer, Manage Mods, Mod Settings, Back; the main menu's own stay vanilla's.

**14g, WASM finished.** A call may take 1 second (`world_generate`: 60), a mod may use 256 MB. Compiled modules are kept in `Saves/ModCache` and used only when the module's sum, wasmtime's version and the computer fit.
`tools/new-mod.sh` starts a mod, `tools/check-mods.sh` (`trs_host --check-mods`) looks at a set without a window: loads it, makes one of each new thing, runs it 240 ticks, and ends with 1 when
something is wrong. Baked and WASM play the same 600 ticks bit by bit (`tests/mods_same.rs`).

**Numbers of the link:** down kind 0x9C (what mods show); client actions 11 (keys of mods) and 12 (a click on something of a mod); net module 15 (between games). Snapshot unchanged. Still free: up 0x94, command kind 31, down 0x9D.

**14i, the heavy load.** `trs_host … --ticks 900 --crowd 200,1000` with the three example mods: 200 of their NPCs and 1,000 of their shots at once. A tick takes
4.6 ms on average, 99 of 100 under 7.2 ms (16.7 are there). Of it the mods: sample 1.09 ms (1,766 calls), frost 0.26 (1,005), hearth 0.03 (70); two runs gave the same state.
The game says each mod's share itself (`[MOD]` lines).
At first the sample's homing shots alone took 14 ms: each looked at all 200 NPCs by single calls (about half a million calls a tick). `Npc::nearest` asks once and lets the game look. The lesson is in
`docs/MODS.md`: loops over many things belong into one call.

**Checked at the end:** 3,994 tests, none failing, and the check of the Windows build. Without mods: `play-ticks.sh` 12,786 ticks the same, `pair-check.sh` all equal,
`join-check.sh`, `server-check.sh`. With mods: `mods-join-check.sh` (join, Host & Play, a visitor without mods and a window with too few are refused and told what is missing),
`check-mods.sh`, WASM and built in the same over 600 ticks, and pictures of the menu pages, the chest, sign, land, sky, music and window of the hearth. (`server-check.sh` and
`mods-join-check.sh` use the same ports: one after the other.)

**Left open:** the user has to play it. 14h (players without the server's mods) stays optional.

## Heavy mods

The user's goal is speed with mods like Calamity. Today 200 NPCs with 1,000 shots take 3.1 ms for the tick and 1.2 ms for packing, of the 16.7 ms there are (measured in 14-0; the
11.8 and 5.1 ms of plan 77 are from before step 12's changes). So there is room for a mod's code. 14i measures that scene with modded kinds and names each mod's share.
AI stays on one thread: it is not the cost (plan 77).

## Risks

- **Loops over all kinds.** Vanilla picks at random among "all items" in places; with more kinds the same input gives other results. Without mods nothing changes;
  with mods it is expected. 14a lists those places.
- **Tests on numbers.** About 8,000 comparisons with a kind's number stay as they are: new kinds pass them by. What vanilla gives by range (`type >= 0 && type < N`) is found by 14a.
- **The one-byte numbers** (prefix, hair, hair dye, moon, invasion): the prefix stays one byte (14c-3b: room for 158 of mods); the others would need state, message and file to grow together.
- **The client's pictures by kind** (`trs_present`, 72,000 lines) know vanilla's cases only. A new kind gets vanilla's general way, or its own hook.
- **New translator output** touches every rule. Hooks are added in groups, one build and one comparison for each group.

## Decided by the user (2026-12-27)

1. **Numbers of the link:** one yes for all of step 14: new message kinds, a larger snapshot, new values kept by the client. Each is listed here. So far: down kind 0x9A (14a, larger in 14b, 14c-1, 14c-2, 14c-3a and 14c-3b); down kind 0x9B (14c-3b); the meaning of `visual_index` for NPC rows (14c-2); tile records carry numbers from 754 and 367 on, and the bits 35 to 63 of the nearby stations are those of mods (14c-3a); down kind 0x9C, client actions 11 and 12, net module 15 (14d to 14f).
2. **Missing mod:** the character or world opens with a warning; the mod's items are kept in a file beside the save and come back with the mod.

## To decide by the user

1. **Patches to the engine (level 4)** need the source and a build of one's own. Proposal: leave it at that, no tool for it now.
