# Mod translator

Turns a mod of tModLoader (`NAME.tmod`) into a mod of the port: `mod.toml` and its lists, pictures, sounds, and the mod's code as a WebAssembly module (`mod.wasm`). It lies in the port's repository and needs its mod API (`rust/mods/api`).

**From the game:** Mods, Manage Mods, *Translate tModLoader Mods*. It lists the mods that Steam and tModLoader have on this computer (or those of a folder you choose); mark one or more and press Translate. They are put into the game's `Saves/Mods` while the game goes on. `terraria-rs --translate` shows a page for the same before the game starts.

**By hand:**

```bash
./translate.sh MyMod.tmod
```

- The mod's folder is then `work/mods/my_mod/`; `./translate.sh MyMod.tmod FOLDER` puts it elsewhere, for example into `Saves/Mods`.
- `report.md` in the mod's folder says what was **not** taken over, with class and method, and what is a little different.
- `work/MyMod/MyMod.cs` is its C# as read from the file.
- `./translate.sh --look MyMod.tmod` only says what is in the file.

It needs the .NET SDK with `ilspycmd`, Rust with the target `wasm32-unknown-unknown`, `python3` and, for `.ogg` and `.mp3`, `ffmpeg`.

**For another computer:** `./pack.sh` makes one zip (about 300 MB) with the game, the translator, .NET's runtime and Rust's compiler: nothing has to be installed there but `python3` and `ffmpeg`.

A small mod takes some seconds; Calamity takes about eight minutes (12 cores) and up to 5 GB of memory. While it works it says `progress: WHOLE STEP` (0 to 1) and `doing: ...` once a second; the game shows that as the bar of the world creation, with the words over and under it.

**Mods that need other mods** (`modReferences`): before anything else the ones it needs, and those they need, are looked for in Steam's and tModLoader's folders and beside the file (`TRS_TMODS`: other folders, one in a line). When one is missing or too old, it says which, nothing is translated, and it ends with 4. Otherwise they are translated first, once each; one that was done by this translator from the same version is taken as it is. Then the mod itself can name their items, projectiles, NPCs and buffs (`calamity_mod:…`), and its `mod.toml` says `needs`, so the game loads it only with them. What calls the *code* of another mod, or is built on its classes, is left out and reported: each mod's code runs in a module of its own.

**tModLoader's own folder** (with `tModLoader.dll`) should be known: the launcher finds Steam's; by hand link it as `refs/` or name it in `TRS_TML`. Without it only the names in `shape/tModLoader.cs` are known, and a mod that uses others loses the methods that do.

## How it works

1. `src/Needs.cs`: the mods it needs. `src/TmodFile.cs`, `src/Media.cs`: the `.tmod` file, `.rawimg` pictures, texts (`.hjson`), sounds (through `ffmpeg`).
2. The mod's `.dll` becomes C# (library of ILSpy) and is read with Roslyn.
3. `src/Content.cs`: `SetDefaults`, `SetStaticDefaults`, `AddRecipes`, `ModifyNPCLoot` and simple `SpawnChance` become `items.toml`, `npcs.toml` and so on.
   `src/Loot.cs` goes through what says what falls and what is in bags step by step, as it would run (helpers of the mod, `switch`, `if`), and writes the rules it finds.
   A condition that has no word becomes a question to the mod's code (`world_drops`). What only falls in worlds with a secret seed asks for that world. A dictionary of changes to vanilla's recipes becomes `[[change]]` rows.
4. `src/Code.cs`, `src/More.cs`: the other methods become Rust in `code/src/lib.rs` (a big mod's in many `part_*.rs`: in one file of 22 MB the compiler needs six minutes for its check of brackets alone), on top of `rt/` (vectors, random numbers, the classes' variables; `rt/src/more.rs`: texts, lists, sets, packets; `rt/src/wide.rs`: boxes, colors, the item in hand, changes of a hit). `src/Reach.cs`: every plain value of vanilla by its name, `ref` variables, kinds of damage, decoration. `src/Calls.cs`: methods of vanilla and tModLoader. `src/Tiles.cs`: tiles, walls, drops, what is saved. `src/Hooks.cs`: what the port calls for classes that stand over everything (`ModSystem`, `GlobalTile`, …). `src/Blows.cs`: what changes, avoids and follows a hit. `src/Tweaks.cs`: tables of small rules for vanilla's items and projectiles become `[[change]]`. `src/Family.cs`: classes of the mod that build on each other or stand behind one interface. `src/World.cs`, `src/Houses.cs`: world making and `.csch` buildings (`rt/src/build.rs`, `houses.rs`). `src/Shown.cs`: what a mod draws of itself, trails and particles (`rt/src/shown.rs`, `drawn.rs`). `src/Sets.cs`: vanilla's lists of kinds.
5. `cargo` builds that to `mod.wasm`.
6. The port's own check (`trs_host --check-mods`) and the Rust compiler look at it. What they refuse is left out and reported, and it is tried again (`settle.py`): one value or method does not cost the whole mod.

**What is not known is left out and reported; nothing is guessed.** A method that gives a value back is translated whole or not at all. In the others (what a creature does, what an accessory gives) a single statement can be left out, with all that hangs on it, so one line about a picture does not cost a boss its behaviour: the report says "a part of it is left out". So a mod can load while a part of it does nothing yet: read the report.

## Mods that are mostly windows (the whole program is run)

A mod that is built on a library named in `Translation.InKit` (`src/Glue.cs`; now only `SilkyUIFramework`, which Point Shop needs), or on the game's own window parts (`Terraria.UI`: it has a `UIState` and no items, NPCs, projectiles, tiles, buffs or prefixes of its own, like Recipe Browser), or that puts windows of its own classes among the game's layers (Cheat Sheet; `AsWhole`, `dotnet bin/tmod.dll way LIBRARY.dll` tells), goes another way, because nearly all of it calls windows: the mod's own program runs whole, in a small machine inside its `mod.wasm`.

- `src/Whole.cs` turns the `.dll`'s instructions into that machine's (`program.bin`); `rt/src/whole.rs` runs them. `src/Real.cs` writes the same program as Rust (`real.rs`, with `rt/src/whole/real.rs`), and that is what runs; only what cannot be written so is run step by step. The feature `interpreted` of `rt` runs all of it step by step, to compare. `src/Glue.cs` writes `lib.rs`: which of the game's hooks reach the program.
- `kit/` is **our own writing** of what such a program asks for: `Core.cs` (of .NET), `Game.cs` (of tModLoader and the game), `Window.cs` (SilkyUI's windows), `Vanilla.cs` (the game's own window parts, chat marks, recipes, drops, bestiary, …), `Tools.cs` (files and JSON, both kept with the character; the mouse, blows, projectiles, dust, `T[,]`; what they ask of the game comes as lists of numbers from `trs_game/src/mods/facts.rs`). What tModLoader has as a variable must not be a `const` in the kit: it is reported as missing. `[Is("…")]` and `[Has("…")]` say what a class stands for; an `extern` method is one of `rt/src/whole_game.rs`. The library itself is never translated, and nothing of it may be copied here. The windows do the same but may look a little different.
- What the kit lacks is in `report.md` with who asks for it; reaching it ends that one call and says `MISTAKE`. `dotnet bin/tmod.dll whole LIBRARY.dll OUT` lists what is missing without the rest.
- Objects nobody knows any more go away a little after each call (`Vm::tidy`). Whatever writes into an object must go through `slots_mut`, `cells_mut` or `changed`, else one that is still known could go; the profile build proves each round (`TIDY … lost` must be 0).
- A hook marked `[Never]` in the kit is one the port does not call; the report names the mod's methods behind it.
- An open window goes through all its parts several times each tick: Recipe Browser's costs about 8 ms a tick alone (closed 0.2), and choosing its filter for nearby chests stops the game for about a second. What takes the most steps is said by a mod built with `--features tmod_rt/profile` (in its `code/`; lines with `BUSY` in the log).
- The game may call the program while the program asks it for something (it kills an NPC): such natives go through `inside`.
- A mod with windows of vanilla's parts **and** things of its own (Magic Storage; `AsBoth`) goes both ways: its items, tiles and recipes piece by piece, and its code runs whole (`BothCode`), with its things at tiles, what they keep with the world, and its windows.
- A mod that draws its windows itself with `SpriteBatch` (Calamity) goes piece by piece; `src/Things.cs` and `rt/src/things.rs` have what such windows need: things at tiles (`ModTileEntity`), classes there is one of each (`ModType`), classes found by reflection, items that lie nowhere, `TagCompound`, own fonts, cut out parts, rings. With several players what lies in a thing at a tile is not told to the others.
- To look for a mistake: `TMOD_WATCH=NAME` (when the code is built) says each step into methods with that name; `TMOD_ONLY=Class,Class` translates only these and what they need, in half a minute instead of six.
- What `SaveData` puts into its `TagCompound` is kept with the character. World data (`SaveWorldData`), packets and NPCs or projectiles of its own are not connected in this way yet.

`test/WindowTest` is its own small mod (with the names it needs of the library in `library/`), the port's test is `mods_window` (`TRS_WINDOW`; with `TRS_SHOP` also a translated Point Shop). `test/PartsTest` is the same for the game's own window parts (`TRS_PARTS`); `test/TableTest` is a desk that keeps an item, translated piece by piece (`TRS_TABLE`, the port's test `mods_table`); `mods_storage` with `TRS_STORAGE` plays a translated Magic Storage: storing, crafting, saving, taking out. `tools/capture/mods-recipes.script` clicks through a translated Recipe Browser, `mods-cheats.script` through Cheat Sheet.

**When the main part of a mod is missing** (more of its classes and methods left out than taken over), its report says so at the top. The game reads that (`trs_tmods::lacks`), with windows, settings and keys that are left out, and shows one line: "Translated in part" after the translation, and on the mod's card in Manage Mods.

## Baking a mod into the game

The same `code/` is also built as a plain Rust library (`rlib`) and reaches the game only through `trs_mod`. The game cannot take such a library in yet: how it will is in `../plans/83-baked-mods.md` (written anew 2026-12-31: a native library a mod, beside `mod.wasm`). The mod's folder does not have to be translated again for it.

## What it knows, and what not

| Taken over | Not yet |
|---|---|
| items, projectiles, NPCs, buffs, recipes, drops, treasure bags and other bags, what a mod changes of vanilla's drops and bags, what a new character has, potions of bosses, worn pictures, sets of armor, kinds of damage, banners | rarities of its own (shown as vanilla's highest) |
| biomes (`IsBiomeActive`, `TileCountsAvailable`), mounts (all of `MountData` that vanilla's code reads, `UpdateEffects`, `UpdateFrame`, `UseAbility`, `SetMount`, `Dismount`), words (`ModPrefix`: values, on what they come, their tooltip when it is made of fixed numbers, `ApplyAccessoryEffects`) | a biome's music, water and background; mounts that draw themselves or keep data of their own; `ModPrefix.Apply` |
| townspeople: arrival, names, talk (`GetChat`, `WeightedRandom`), a second button, how they fight; shops (`NPCShop`, `ModifyShop`) with their conditions, `() => …` included | happiness, what a `GlobalNPC` changes at vanilla's townspeople; things put between vanilla's stand behind them |
| tiles and walls: blocks, ores, furniture, crafting stations, each as the one of vanilla it is nearest to; their light, glow, wires and right button | their own framing and moving pictures, the kind of their dust |
| `CanUseItem`, `UseItem`, `AltFunctionUse`, `HoldItem`, `Shoot`, `ModifyHit…`, `OnHitNPC`, `UpdateAccessory`, `UpdateEquip`, `UpdateArmorSet`, `UseStyle`, `CanRightClick`, `RightClick`, `HoldoutOffset`, pictures of several frames | `ModifyTooltips`, what an item draws of itself on the ground or in a slot |
| `PreAI`, `AI`, `PostAI`, `OnKill`, `OnTileCollide`, `OnHitPlayer`, `HitEffect`, `SpawnChance`, `OnSpawn`, `Colliding`, `CanDamage`, `CanHit…`, `CheckActive`, `CheckDead`, `FindFrame` (NPCs), `UpdateLifeRegen`, `MinionContactDamage`, drawing of its own (`PreDraw`, `PostDraw`, trails, particles), and what `SetDefaults` does besides fixed values | shaders and other ways of blending, `TileCollideStyle`, `SendExtraAI` (in a game with others such values are each one's own) |
| `ModPlayer`: variables, `ResetEffects`, `UpdateBadLifeRegen`, `UpdateLifeRegen`, `NaturalLifeRegen`, `PreUpdate`, `PostUpdate…`, `OnEnterWorld`, `ProcessTriggers`, `ModifyHurt`, `FreeDodge`, `ConsumableDodge`, `OnHurt`, `Kill`, `ModifyWeaponDamage`, `ModifyWeaponCrit` | saved data other than switches and whole numbers (`TagCompound`) |
| `GlobalTile` (`KillTile`, `NearbyEffects`, `RandomUpdate`, `RightClick`), `GlobalItem` (use, `Shoot`, `Update…`), `GlobalNPC`, `GlobalProjectile`: the same methods as above, their `SetDefaults`, `Modify…`, `OnSpawn`, `EditSpawnRate`; `GlobalBuff.Update` | `CanDrop`; `GlobalWall` |
| `ModSystem`: world and tick methods, `PostWorldGen`, own steps of world making (after vanilla's; shapes, conditions and actions of `WorldUtils.Gen`, chests, buildings), layers of the interface that draw with `SpriteBatch` (`ModifyInterfaceLayers`: pictures, `DrawInvBG`, `MouseText`, texts in the usual letters; they lie over all of vanilla's) ; also with own fonts, cut out parts and rings (cooldowns) | layers with most shaders, `UIState` in a mod that goes piece by piece, packets |
| keys (`ModKeybind`), settings (`ModConfig`: switches, numbers, choices, lists of items, tiles, NPCs, projectiles or buffs; what the code changes in such a list is saved, which tModLoader does not do), chat commands, packets | settings that are lists of numbers or texts, colors, or pages of their own: they begin as the mod says, each time |
| numbers, vectors, loops, `switch`, patterns, texts, lists, sets, dictionaries, LINQ, lambdas, own classes and structures, own `ModType` classes of which there is one each | threads (`Task`), files, reflection, IL edits and hooks (`On_…`, `IL_…`), classes that come from others |

Of a `ModConfig` its texts come too: the headers over its parts, labels, tooltips, the names of choices, and what it begins with (attribute, constructor or `=`). The mod's own description is what the game shows under *About this mod*.

`made` counts the translator: raise it by one when mods should be translated again, and the game says so in Manage Mods for those an older one made.

Settings and keys that nothing taken over asks for are left out, so the menu shows none without an effect. A mod of which nothing is left says so instead of becoming an empty one.

**What is only decoration** (dust, gore, sounds, particles, light) is left out alone where it is not known; the rest of the method stays. Switches and whole numbers that `SaveWorldData` or `SaveData` writes down (beaten bosses) are kept in the world or with the character.

**What fills a mod's lists** (`Load`, `OnModLoad`, static constructors, `SetStaticDefaults`, `PostSetupContent`, `PostAddRecipes`) becomes the steps of one function, `awake`, in tModLoader's order. The port calls it before anything else of the mod; a step that stops with a mistake costs only itself. A function inside a function is written out where it is called.

**Calamity** (2.2.4) is the big mod this was tried on: about 13,500 of its methods come over, also its world (Abyss, Sulphurous Sea, Sunken Sea, Crags, laboratories, shrines), its harder bosses (`VanillaAIOverride`), Rage, Adrenaline, damage reduction, dodges, and what 1,700 things draw of themselves. In the trial some functions of projectiles stop and are left out alone: most only because the trial has no target or no ammunition for them, but Black Hawk, Cosmic Viper and Tactical Plague Jet really do not shoot (they use a hidden weapon made with `new Item()`), and the Chibii Doggo pet stands still (it changes its kind). One start-up step stops too (life bars of the Acid Rain's mini-bosses). Still missing: shaders and other ways of blending, its windows and life bars, happiness of townspeople, dust of its tiles in its own colour, moving tiles, tooltips that change, the music of its scenes, and what its AI sends to other players. Vanilla's temple stays, and the Giant Hive has no living tree. Fargo's and Thorium live from the right column too.

`test/run.sh` takes our own small mods the whole way and lets the port check them: `test/EmberTest` (things), `test/NeedTest` (needs EmberTest; also tried without it and with an old one) and `test/LandTest` (a biome, a mount, words and a townsperson; the port's test `mods_land` asks the game whether they do what the C# says) and `test/CodeTest` (code only; its class `Checks` compares lists, texts and numbers with what C# gives). Where tModLoader is on the computer `test/FullTest` comes too (rules, hits, trails, world making, interfaces; the port's test `mods_full`).

**Never commit or pass on other people's mods, their code or pictures, nor `tModLoader.dll`:** `work/`, `refs/`, `*.tmod` and `*.dll` are in `.gitignore`. A translated mod belongs to its author as the mod does.
