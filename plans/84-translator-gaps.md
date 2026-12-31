# Plan 84: what the mod translator still leaves out

Measured on Calamity 2.2.4 (2026-12-28) by comparing its C# with what came out. The translator is `mod-translator/` (a repository of its own);
most stages need places in the port too, so they are planned here.

**How it goes (corrected by the user, 2026-12-29):** stages 2 to 6 are built in one go, without stopping between them. Each change gets a compile and a
tiny mod of our own that is compared with its C#, nothing more. Calamity is translated and played **once, when all changes are in**; what that shows is
fixed together, then one last test with everything, the commit and the report. (Stage 1 wrongly had this whole round for itself.)

| Stage | What | State |
|---|---|---|
| 1 | Biomes that code decides, mounts, words (prefixes), townspeople, shops, buttons in talks | built and checked 2026-12-29; the user still has to play it |
| 2 | Bosses' damage reduction, Rage and Adrenaline, dodges; drops that ask code (first kills) | built and checked 2026-12-29; the user still has to play it |
| 3 | Vanilla's bosses in Revengeance and Death (77 `VanillaAIOverride` classes) | built and checked 2026-12-29; the user still has to play it |
| 4 | World generation: Abyss, Sunken Sea, Crags, laboratories, ores (26 steps) | built and checked 2026-12-29; the user still has to play it |
| 5 | Weapons and upgrades whose code is refused (`Shoot`, `CanUseItem`, `UseItem`, `Colliding`), right clicks, `placeStyle`, tiles, changes to vanilla's items and creatures, multiplayer | built and checked 2026-12-29; the user still has to play it |
| 6 | Drawing of its own (`PreDraw`), trails, particles, shaders, windows, music | built and checked 2026-12-29, without shaders, windows and music; the user still has to play it |

## Stage 1

**In the port**
- `[[biome]] code = true`: the mod's code says who is in it (`player_around(p)`, once a second for each player, with `tiles_around(kind)` and `set_biome`).
- `[[mount]]` without `like`: all of vanilla's numbers of a mount, eight pictures, and `mount_NAME_tick`, `_frame`, `_ability`, `_on`, `_off`.
- `[[prefix]]`: `for` also takes `"weapon"` and a kind of damage of a mod; words now come by themselves on what they are for; `never`; `prefix_NAME_equip`.
- `[[npc]] attack = { … }`: how a townsperson fights. `[[sell]] asks = N`: `npc_NAME_sells(npc, N)` decides.

**In the translator:** `src/Land.cs`, `rt/src/land.rs`, `shape/Land.cs`.

**Tiny mod:** `mod-translator/test/LandTest`; `rust/crates/trs_game/tests/mods_land.rs` asks the game for what the C# says (`TRS_LAND` = the folder with the
translated mod). It found two mistakes in the port that the build did not: how a townsperson fights never arrived, and words for a mod's kind of
damage were not on the list that is really drawn from.

**Left for later:** happiness of townspeople (their own likes), what a `GlobalNPC` changes at vanilla's townspeople (talk, buttons, names); things put
between vanilla's in a shop stand behind them; a biome's music, water and background (stage 6); mounts that keep data of their own (`_mountSpecificData`:
Calamity's Exo Tank rides, but does not shoot) or draw themselves (stage 6).

**Result (Calamity 2.2.4, 2026-12-29):** 20 biomes, 10 mounts, 21 words, 6 townspeople, 138 things that are sold; from scratch in 277 s, 180 s with what the first try
had refused already known; the port's check finds the same 3 mistakes as before the stage. Seen in the game: six mounts ridden, talk, help and shop of two
townspeople, a reforged rogue weapon, and a world without mods as before. Not seen in the game: Calamity's biomes at work (only the tiny mod's), and
townspeople moving in or fighting. The run also showed that the sheets of 37 creatures that move like one of vanilla were cut by that one's number of
pictures; fixed. Seen in passing, not part of this: item icons in a mod's chat line (`[i:…]`) show the item's name.

## Stages 2 to 6 (one go, 2026-12-29)

**In the port**
- Blows (`mods/blows.rs`): what changes a hit before armor (`player_struck`, `player_hurts`), avoids it (`player_dodges`), follows it, and what a weapon's
  damage and critical chance become. `mods/uses.rs`: who may use, right-click and shoot what.
- `[[change]]` reaches single numbers of vanilla's items and projectiles by `add`, `times`, `least`; `sets` puts any kind into vanilla's lists.
- Drops with `when = "asks:N"` ask the mod (`world_holds`). A minion that hurts by touch: `NAME_contact`.
- World making: `build(…)` does what vanilla's generator does at a place; `world_step(n)` goes step by step, so one that fails costs only itself.
- Pictures: items of several frames, where a weapon is held, tiles that glow and shine, what a mod draws of itself, trails, particles.
- A modded shot or creature has room for as many old places as it says itself (it had those of the vanilla one it is like).

**In the translator:** `src/{Blows,Tweaks,Family,World,Houses,Shown,Sets}.cs`, `rt/src/{shown,build,houses}.rs`; `made` is 7.

**Tiny mod:** `mod-translator/test/FullTest` with `tests/mods_full.rs` (`TRS_FULL`): changed items and shots, fixed parts of damage, a trail, a building with its
chest, rules behind an interface, lists, a step that fails between two that do not.

**Found while the whole of Calamity was tried (all fixed in the same go):**
- The decompiler writes names that only the compiler may use (`<G>$…`, `<X>k__BackingField`, `<>z__ReadOnlyArray`): one of them made all that follows in its
  file unknown to the compiler, among it what chooses the harder bosses. `World.cs`, `Plain`. `TMOD_ERRORS=FILE` writes down what the compiler does not understand.
- A piece was counted as decoration and left out although its result was still asked for (the noise all caves are made of; homing shots). `Reach.cs`, `Matters`.
- A boss of which more than 25 steps are missing runs by vanilla's own code (Moon Lord, some flying and worm enemies in Revengeance).
- A mod's functions have 16 MB of stack (half a megabyte before). A mistake in what is asked for every creature or shot costs only the kind it happened with.
- The trial without a window gives each step of the world's making 3 seconds, as it has next to no world. What failed is named with its functions.
- What a value is worked out with must be known, or all that hangs on it falls: `TileID.Count` and `TileID.Sets.Conversion.*` cost the Abyss and the laboratories
  until they were taught. After a change to what may be left out, look at the picture of a new world, not only at the number of mistakes.
- A mod's bosses had 35% of their life in Expert and Master: `_scaled` was given vanilla's `boost` where tModLoader gives 1 (0.85 in Master); and
  `NPCID.Sets.NeedsExpertScaling` of a mod's own NPC was not asked. Measured now as tModLoader's formula says (Desert Scourge 4000 / 6400 / 8160).

**The final check (2026-12-29):** Calamity 2.2.4 whole in 337 s, nothing refused by the compiler, 13,560 methods with code; 22 mistakes in the trial without a window
(one step of its start, some holdouts and pets that find no ammunition or owner there, steps of the world's making cut short on purpose). A new small world in 52 s with the
Sulphurous Sea, the Abyss with its chasm and shrine, the Sunken Sea, the Crags, the laboratories and shrines. All vanilla bosses but Moon Lord run Calamity's own
script in Revengeance, without a mistake in 900 ticks each. 51 mod tests, `test/run.sh`, and runs in the game with and without Calamity are clean. Not played by hand.

**Still left out:** Moon Lord and some flying and worm enemies in Revengeance (vanilla's own runs), shaders and other blending, the mod's windows and life bars, music and scenes,
changed tooltips, the bestiary's texts, extra AI values over the network, the mod's jungle temple and Giant Hive's tree, the astral meteor and its ores in hard mode,
machines (tile entities) in its buildings, the happiness of its townspeople.

**After the user's first try (2026-12-29):** a new large world with Calamity seemed to hang when it was opened: the mods' steps ran there, over a minute, with nothing to
see. They now run at the end of the world's creation (`trs_host --finish-world`, `new_world.rs`) with the bar and each step's number; Escape stops it and leaves
nothing. Opened, such a world takes a second. If it fails there, the steps come when the world is first opened, as before (so does a server's world).

**Pylons and summon weapons (translator 14, 2026-12-30):** a `ModPylon` is a tile now (`Pylons.cs`: `pylon = { npcs = 2 }`, crystal, map sign, drop, light, rows in the
townspeople's shops). The host keeps them in vanilla's list of pylons with kinds from 11 on (`trs_game/src/mods/pylons.rs`: one of a kind, found again after loading, its own
teleport check); there is no tile entity behind them. Left out: the biome a pylon asks for, so it works anywhere. Not tried in multiplayer. Whole-number floats (`10.0`) are
accepted where the game wants a whole number, which gives 22 of Calamity's summon weapons their `StaffMinionSlotsRequired` back.

**Functions that failed (translator 17, 2026-12-30, asked for by the user):** six of Calamity's functions were switched off in the stress run (200 NPCs, 1,000 shots of all kinds). The mod's
own code is not touched; the causes were ours:
- *Order of the set-up:* every `Load` now comes before the first `OnModLoad`, as in tModLoader; Calamity's list of small bosses was missing. (`_on_mod_load(` has `_load(` in it.)
- *A picture at a place that is no number* (0 / 0) is not drawn. One such spark had switched off `player_draw`, all of Calamity's extra drawing.
- *`NPC.type = …`* and `Projectile.type = …` change the number, as in C# (the Eater of Worlds in its harder form, the medium Perforator, the pet Chibii Doggo).
- *Exceptions of the mod itself:* `throw`, null, an index outside of a list, a missing key, a slot such as `npc[-1]` go to the game (`game::throw`), which takes that one creature or shot away as
  vanilla's loop does, and the function goes on for the others. The game puts the module's stack back (`__stack_pointer`, shown by a link argument in `translate.sh`).
After it: no function left out in 600 ticks of the stress run and of a usual fight; vanilla the same as before. A gap of the translation that ends in a null now also takes the creature away,
where it stood still before: the log says `threw in`.

**Magic Storage, and Calamity's own windows (translator 22, 2026-12-31, asked for by the user):**
- *Both ways for one mod* (`AsBoth`): Magic Storage's items, tiles and recipes go piece by piece, its windows, stores and tile entities run as its whole program (`kit/Tiles.cs`, `kit/More.cs`).
- *Things at tiles that keep something* (`src/Things.cs`, `rt/src/things.rs`): `ModTileEntity` with its place, its turns, saving and loading; written beside the world.
- *Windows drawn by hand:* layers of the interface, values with functions in them (`Func`, `Action`), tuples, `yield`, patterns such as `Desk { Lit: false } d`, and `PostDrawTiles` (drawn into the world).
- *Used up by its use:* `UseItem` that says `true` begins the time of use, and `ConsumeItem` and `OnConsumeItem` are asked once a use (`item_NAME_uses_up`). Before, no item of a mod with only a use of its own was
  taken from the stack, and the parts of Calamity's Codebreaker could not be put in.
- *A setting only written to* is kept; it had been left out, and with it Calamity's code of each tick was switched off in the real game.
- *Seen only in the real game* (the tests without a window had passed): Magic Storage took the keyboard from the first tick on, because it always listens for what is typed (now only while a field
  is written into); and its heart did not open, because the mod was told the vanilla tile its own one wears while vanilla handles a click (`own_kind`; a mod now always reads its own number).
- Checks: `tools/capture/mods-storage.script` (heart and unit put, wood stored by click, torches by shift, a search), `mods_table.rs` (our own `TableTest`), `mods_storage.rs` (Magic Storage), and a look in the game with Calamity.
Left out and reported: Calamity's Charge UI, Charging Station UI and enchanting window (values kept with each item), its dialogue window, the pylon's thing at its tile, and the messages between computers (what is
put into a thing at a tile is not told to other players). The ring of the potion's waiting time comes only with Calamity's own setting for it, which is off at first.
