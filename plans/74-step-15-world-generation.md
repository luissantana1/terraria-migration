# Plan 74: step 15, world generation in Rust

**Decision (user, 2026-12-23): port everything to Rust first, threads after.** Order: 15 (this plan), 13 (netcode), 15b (no C# left), 12 (scheduler and threads), 14 (mod loader).
Each sub-step waits for the user's go. **15-0 to 15-9 are done (2026-12-24, status at the end): step 15 is closed.** The sub-steps are numbered 15-0 to 15-9; "15b" stays the name of the last C# step.

**Goal** (`PLATFORM_ARCHITECTURE.md` §11): a faithful port. The same seed gives the same world, tile for tile. The pass list stays a list, so a mod can add, remove or move a pass.
A new world's `.wld` is written by the native generator itself (15-9). Loading a world, and saving one that is being played, stay in C# until 15b.

## What there is to port

Counted with `tools/worldgen-graph/run.sh` (a Roslyn call graph from `WorldGen.AddPasses`, following every call; hooked methods count as native): 1,989 methods and 87,500 lines of
decompiled C#, plus 11,100 lines of the passes themselves. Upper bounds: every override and every special seed counts, and many lines are only braces.

| Part | C# lines | |
|---|---:|---|
| The 112 passes in `AddPasses` | 11,100 | step 15 |
| Generators in `WorldGen` (tunnels, temple, houses, traps, chests) | 18,000 | step 15 |
| Dungeon (`GameContent/Generation/Dungeon`) | 16,800 | step 15 |
| Tile checks (`Check2x1` ... ), run by framing during generation | 8,500 | step 15, used in play too |
| Special worlds, floating islands and secret seeds | 7,800 | step 15 |
| Biomes (desert, hive, granite, marble, cave houses) | 5,100 | step 15 |
| Trees and plants (`Grow*`) | 4,500 | step 15, used in play too |
| The runner, shapes and actions (`WorldBuilding`) | 2,300 | step 15 |
| `Place*` helpers, tracks, teleporters, small parts | 4,000 | step 15 |
| **To port in step 15** | **about 78,000** | |
| Item drops of tiles, hardmode, doors, wiring, tile entities | 13,000 | mostly play, not generation: 15b |
| Framing, tile objects, liquids, `KillTile`, `PlaceTile`, collision | | native already |

## How it is ported: a translator, not by hand

78,000 lines are too many to write by hand. 10b-10a showed the way: `tools/gen-npc-hit-parts.py` translated 6,600 lines of `HitEffect` statement by statement and stopped at anything it did not
know. For step 15 it becomes a general C#-to-Rust translator on Roslyn (the real type of every expression, as `tools/rewriter` uses it), run on `pristine/`. It must cover classes, lambdas, `List`, `Dictionary`
and overrides, which the first one did not. Hand-written Rust is only the support layer: tiles, `genRand`, chests, signs, configuration, collections.

**Known traps:** the draw order when arguments have side effects; C#'s float and double conversions; the iteration order of `Dictionary` and `HashSet`; `List.Sort` and `Array.Sort`, which are not
stable (Mono's own algorithm has to be copied); `Math` functions (the same C library as Mono); `static` state in `GenVars`; `try`/`catch` around tile reads out of the world.

## How it is checked: every pass against vanilla

Vanilla records a fingerprint of the random stream after every pass (`GenPassResult.RandNext`) and a hash of the whole world (`WorldGenerator.HashWorld`), and saves both in the `.wld`.

**Tried 2026-12-23** with the original `TerrariaServer.exe` in a scratch folder (small world, seed 1234567, two runs at the same time): 106 of 106 passes with the same fingerprint, the same final hash, the
file the same size; 17 s of generation, about 20 s with start and save. So a difference is always the port's, and the harness names the first pass that differs.

15-0 adds to the original server (planned: the pristine build) a dump of the state after each pass (tiles, `GenVars`, chests, the random stream). A native pass starts from vanilla's state before it and must end in vanilla's state after it, so passes
are checked on their own, in parallel and in any order. At the end whole worlds run natively: 3 sizes, both evils, all difficulties, each special seed.

## Sub-steps

"Lines" are C# lines covered; what is written by hand is in the last column. Times are Claude's work with builds and checks. They are rough: the basis is 10b-10a3 to a8 (6,600 lines generated and checked in
about 50 minutes, 2026-12-23), and the translator's cost is the least certain.

| Step | What | C# lines | Time | By hand |
|---|---|---:|---|---|
| 15-0 | The check: state dump per pass from the pristine build, compare tool, the native runner with its pass list and seed | 2,300 | 1-1.5 h | 800-1,200 |
| 15-1 | The translator and its support layer, proven on 5 easy passes (Tunnels, Clay, Small Holes, Dirt Layer Caves, Webs) | 400 | 2-3 h | 3,000-5,000 |
| 15-2 | Shared tile layer: `Check*`, `Place*`, the small parts | 12,500 | 1-1.5 h | 200-400 |
| 15-3 | Passes 1-23: terrain, caves, ice, jungle, desert, mushrooms | 4,000 | 0.5-1 h | 100-300 |
| 15-4 | Passes 24-52: marble, granite, islands, ores, underworld, evil biomes, lakes, ocean, shimmer, pyramids, living trees, temple, hives, first liquid settling | 13,000 | 1-2 h | 200-500 |
| 15-5 | The dungeon | 16,800 | 1.5-2.5 h | 300-600 |
| 15-6 | Passes 53-84: oasis, smoothing, statues, chests, houses, spider and gem caves, traps, piles, spawn point, starter NPCs | 10,000 | 1-1.5 h | 200-400 |
| 15-7 | Passes 85-112: trees, herbs, vines, flowers, micro biomes, cactus and coral, final cleanup | 11,200 | 1-1.5 h | 200-400 |
| 15-8 | Special seeds: drunk, not the bees, remix, no traps, skyblock, the secret seeds, dual dungeons | 7,800 | 1-2 h | 200-400 |
| 15-9 | Cutover: new worlds in the client and the server use it; a test pass inserted as a mod would; whole-world matrix; docs | | 1 h | 400-800 |
| **Total** | | **78,000** | **11-17 h** | **5,600-10,000** |

- **After 15-7 a normal world is fully native.** 15-8 can wait; those seeds then still use the C# generator.
- **Stop rule for 15-1:** if the translator does not carry the 5 passes with equal results in about 3 hours, stop and ask the user. The way out is to keep the C# generator as a separate tool for
  1.0 (`NETCODE_AND_WORLDGEN_GUIDE.md`, option 1).
- The translator pays twice: 15b (saving, wiring, drops, the server) is the same kind of code. It is also a start for the mod translator planned after step 14.
- No snapshot, input or link change is expected before 15-9 (the world creation command). Ask then.

## 15-0 and 15-1 status (2026-12-23): done

**Result:** the 5 passes (Tunnels, Clay, Small Holes, Dirt Layer Caves, Webs) run natively and end in exactly vanilla's state on 8 worlds: small seeds 1234567 and 987654, medium 424242, and small "for the worthy",
"dont dig up", "celebrationmk10", "get fixed boi", 05162020. Compared: every field of every tile, every static field and object, the random fingerprint. The stop rule was not needed. They are not used by the game yet (15-9).

**The check (15-0)**
- `tools/worldgen-dump.sh NAME SEED SIZE` runs the **original, unpatched `TerrariaServer.exe`** under `csharp/worldgen/WorldGenDump.cs` and writes the state after each of the 106 passes. The way in: the game's public
  `WorldGen.Hooks.OnWorldGenConfigProcess` runs on the generating thread, and there the driver runs the whole generation itself with a `WorldGenerator.Controller` whose `OnPassesLoaded` wraps every pass. The raw server
  decompile was the first idea; it does not compile. All 106 fingerprints and the world hash equal a plain run of the server (seed 1234567).
- A state file holds the tile columns, static fields and objects that changed. Content tables (`Terraria.ID`, `Terraria.ObjectData`) are read at the start and the end only. A small world: 80-130 s, 0.7 GB; medium: 194 s, 1.7 GB.
- `rust/crates/trs_worldgen` (new): `dump.rs` reads the states, `check.rs` compares, `run.rs` is the pass list (find, insert before/after, remove by name) and the runner (fresh random stream per pass; an exception ends
  only its pass, as in vanilla), `bin/worldgen_check` checks one world. What vanilla changed and the native state does not have is reported too. The only thing left out is vanilla's own list of pass results (`WorldGen.Manifest`).
- `tools/worldgen-check.sh` is the gate: generated files up to date, then every world in `~/.cache/trs-worldgen`; `--make` makes the standard small worlds. `worldgen_check DIR --changes` lists what each vanilla pass changes.
  `--break tile|rand|field` spoils the result on purpose; all three were caught.

**The translator (15-1)**
- `tools/worldgen-translate/run.sh` (`--check`) translates the passes named in `passes.txt`, with everything they reach, into `trs_worldgen/src/generated/`: 5 passes, 34 methods, 1,380 lines. It works on Roslyn's operation tree
  and stops with the place in the source at anything it does not know. Never edit the generated files.
- The whole state is `&Gen`, never `&mut`: every C# variable that is not a local is a `Var` (rt.rs), so reads and writes happen where the C# text has them. Tiles are 14 bytes in one flat grid.
- `given.rs` answers questions to the running game (one so far: echo-coated blocks are not visible, nobody is in the world).
- Progress texts are kept as localisation keys. `passes::ORDER` lists all of `AddPasses` with weights and conditions.
- Static fields get their starting values from vanilla's state. A run without a dump starts from `data/base.bin` and the translated `Reset` (15-3).

**Trial on the other passes (not kept):** 22 more passes already translate as they are. With them in the list all 27 were the same on all 8 worlds: Ocean Sand, Sand Patches, Mount Caves, Dirt Wall Backgrounds, Rocks In
Dirt, Dirt In Rocks, Rock Layer Caves, Generate Ice Biome, Dirt To Mud, Silt, Shinies, Slush, Mountain Caves, Gems, Clean Up Dirt, Dirt Rock Wall Runner, Wood Tree Walls, Wet Jungle, Remove Water From Sand, Oasis (no tile changed in
the two worlds looked at), Mushrooms, Muds Walls In Jungle. Turning them on is adding their names to `passes.txt`.

**What the translator still refuses** (all passes at once: 101 places; more will show behind them): `try`/`catch` 13, generic methods 12, types 12, classes with a base class 10, `genRand` passed as a value 9, `new` of a class 8, `lock` 5,
`out var` 5, object initializers 5, switch expressions 3, `goto` 3, dictionaries, list methods, arrays with two dimensions; and pass classes (`TerrainPass`, `JunglePass`), which are not lambdas.

## 15-2 status (2026-12-23): done

**Result:** the shared tile layer is native: 122 named `WorldGen` methods (`Check*`, `Place*`, `TileFrame`, `KillTile`, `PlaceTile`, `PlaceObject`, `SpreadGrass`, slopes, wires...) and the five hooks of `TileObjectData`, with everything
below them (`TileObject`, `TileObjectData`, `Chest`, `Framing`, `Minecart`...): 494 methods, 34,300 lines in `generated/`. It is translated, not connected to `terraria_rs`: the native versions there belong to the live game's data and hooks.
Nothing in the game uses it yet (15-9).

**How it was checked**
- **Single calls against the original server** (`csharp/worldgen/Probe.cs`, `trs_worldgen/src/probe.rs`): behind a finished world, one extra pass per method calls it 200 times (3,000 for `TileFrame`, `SquareTileFrame`, `KillTile`,
  `PlaceTile`, `PlaceObject`) with made-up places and arguments, half of them next to a tile just removed. After each call: result, `out` values, random stream, hash of 31 x 31 tiles; after each pass the whole state. 130 methods, 40,000
  calls a world, two worlds (`probe1`, `probe2`): **no difference.** Five method runs stop early because they reach something the generator does not have: `KillTile` at call 1,407 of 3,000 in probe1 (a creature falling out of a tree;
  all 3,000 the same in probe2), `PlaceObject` at 946 in both (pylons), `SquareTileFrame` at 1,150 and `TileFrame` at 328 in probe2 (endless recursion, see below; all 3,000 the same in probe1).
- **The 5 passes** still end in vanilla's state on all 8 worlds. The gate `tools/worldgen-check.sh` covers passes and probes (about a minute). `worldgen_check` now also compares the translator's fixed values with vanilla's after every pass.
- **Trial with real passes (not kept):** 71 of the 106 passes now translate without more work and **all 71 are the same on all 8 worlds** (list below). One small world: 1.7 s for the 71 together.

**New in the translator**
- `Facts`: during generation some flags never change (`generatingWorld`, `gameMenu`, `dedServ`, `netMode` = 2 as on the reference server). Conditions on them are decided while translating and the dead branches drop out.
- **The engine boundary:** players, NPCs, projectiles, tile entities, events and so on are the empty type `Cut`; code that would use one becomes `cut("name")`. Reaching it ends the pass with that name (no translated `catch` holds it), so a gap
  is always reported, never silent. Known answers are in `given.rs` (dust, gore, items on the ground, projectiles, no tile entities, no players, `EmptyTile` with the places of the townsfolk).
- `try`/`catch`, `goto`, `goto case`, `switch` expressions and patterns, `out var`, `ref` to fields, `??`, `?.`, object initializers, class constructors, delegates to static methods (vanilla's tables hold them; the dump writes them by
  name), two-dimensional arrays, `HashSet` types, `Dictionary`, `Queue`, more list methods, indexers, `lock`, `genRand` as a value.
- `passes.txt` also takes `method CLASS.NAME` and `delegate CLASS.NAME`.

**Found on the way**
- `Dust.NewDustDirect(... random ...).velocity = x` lost the random draws on its left side. The probes caught it; no pass had shown it.
- `Main.netMode` is 2 in the reference, not 0 as first assumed. The probes caught that too (tree leaves draw random numbers only with 0).
- **Vanilla has endless recursion** when a large object's tile stands with a frame that belongs to no object (`Check2x2` and others call `TileFrame` on the same tile). The reference server survives it, most likely because Mono turns a full
  stack into an exception that the `catch` in `TileFrame` takes. The native side stops at 10,000 levels with `not ported: endless recursion`. No pass in the 8 worlds gets there.
- Run native generation on a thread with a large stack (the checker uses 1 GB of address space).

**Ready to turn on** (names for `passes.txt`; belongs to 15-3 to 15-7): Ocean Sand; Sand Patches; Tunnels; Mount Caves; Dirt Wall Backgrounds; Rocks In Dirt; Dirt In Rocks; Clay; Small Holes; Dirt Layer Caves; Rock Layer Caves; Surface Caves; Wavy Caves; Generate Ice Biome; Grass; Mud Caves To Grass; Mushroom Patches; Floating Islands; Dirt To Mud; Silt; Shinies; Webs; Corruption; Lakes; Slush; Mountain Caves; Beaches; Gems; Gravitating Sand; Create Ocean Caves; Shimmer; Clean Up Dirt; Dirt Rock Wall Runner; Wood Tree Walls; Altars; Wet Jungle; Jungle Chests; Remove Water From Sand; Oasis; Waterfalls; Ice; Life Crystals; Statues; Jungle Trees; Quick Cleanup; Hellforge; Surface Ore and Stone; Piles; Spawn Point; Sunflowers; Planting Trees; Herbs; Dye Plants; Webs And Honey; Weeds; Glowing Mushrooms and Jungle Plants; Jungle Plants; Vines; Flowers; Mushrooms; Gems In Ice Biome; Random Gems; Moss Grass; Muds Walls In Jungle; Larva; Cactus, Palm Trees, & Coral; Tile Cleanup; Lihzahrd Altars; Water Plants; Stalac; Remove Broken Traps.

**The 35 passes left and why:** biome classes with a base class (Dunes, Full Desert, Marble, Hives, Shell Piles, Buried Chests, Micro Biomes); pass classes (Terrain, Jungle); `Utils.SelectRandom` and chest contents (Pyramids, Living Trees,
Surface Chests, Jungle Chests Placement, Water Chests, Temple, Floating Island Houses); a `List` passed as `IEnumerable` (Spider Caves, Gem Caves, Moss, Cave Walls, Grass Wall, Final Cleanup); progress texts put together (Underworld, Settle
Liquids, Spreading Grass, Place Fallen Log, Settle Liquids Again); `TeleporterGenerator` (Smooth World, Pots); shapes (Wall Variety); one missing call each (Granite, Jungle Temple, Traps); the Dungeon; Guide (NPCs). More will show behind the first
reason. **So 15-3, 15-4, 15-6 and 15-7 are mostly these 35 passes now**; the lines in the table above count code that is already translated.

**Still open for later steps:** what an item is (15-6: `Item.SetDefaults`, prefixes), NPCs that stand in the world (15-6), starting values without a dump (`Reset`, `clearWorld`, content tables; 15-3), a client's `netMode` 0 (15-9: whole worlds
made by the client must equal the server's).

## 15-3 status (2026-12-23): done

**Result:** 75 of the 106 passes are native and equal to vanilla on all 8 worlds: the 71 of the 15-2 trial are turned on, and Terrain, Dunes, Jungle and Full Desert are new. A world now starts without a dump. 787 methods; `generated/` has
61,800 lines. Of the range "passes 1-23" only 22 Marble and 23 Granite are open; they belong to 15-4 by the table.

**Starting a world without vanilla** (`trs_worldgen/src/start.rs`)
- `data/base.bin` (45 KB, deflated) holds the static fields the generator uses, content tables included, as they are after vanilla's `clearWorld`. One file serves every seed, size and special seed. It is written from a dump
  (`worldgen_check --write-base ~/.cache/trs-worldgen/small1/cleared.bin rust/crates/trs_worldgen/data/base.bin`) and must be written again when a newly translated pass reads a static field that is not in it (the start then says which).
- `start(base, choices, secret)` sets size, seed, evil, game mode, special seeds and the day (Christmas, Halloween), then runs the translated `WorldGen.Reset`. `secret` is the place to switch secret seeds on.
- **Checked:** all 8 worlds start from small1's base file with their own choices and equal vanilla's state before the first pass. Fields that vanilla's `Reset` changes and the native side does not have are reported; none are left. (`numStars`
  and the two wind counters are set by `clearWorld` from the clock and are left out.)
- **The chain:** from that start the 21 passes up to Marble run in a row, without vanilla's state in between, and end in vanilla's state on all 8 worlds.
- Not covered: the reference worlds are all classic mode, random evil, without secret seeds. The text of a seed to its number and special seeds (`GetOptionFromSeedText`), and the list of passes with weights and those a special seed switches off
  (`AddPasses`, `DisablePassesForSpecialSeeds`) still come from the caller or the dump: 15-7.

**New in the translator:** class families (one object for a base class and all that derive from it, virtual calls, checked casts), lambdas with captured variables, `HashSet`, `IEnumerable` as a list, pass classes, biomes and settings from
`Configuration.json` (read while translating), primary constructors, `DateTime.Now` as the day given to `start`. `passes.txt` also takes `function CLASS.NAME`.

**Found on the way:** the JSON library fills an object that a setting already holds, so reading the dunes' settings overwrites the shared `WorldGenRange.Empty` with 150-250. The native side does the same.

**The gate** `tools/worldgen-check.sh` also checks the start and the chain. The dump program learned `cleared.bin`, the extra spawn points, the desert background and the party; worlds made before 15-3 must be made again (`--make`, done here).

**The 31 passes left:** Marble, Granite, Underworld, Pyramids, Living Trees, Jungle Temple, Hives, Settle Liquids (15-4); Dungeon (15-5); Shell Piles, Smooth World, Wall Variety, Buried Chests, Surface Chests, Jungle Chests Placement, Water
Chests, Spider Caves, Gem Caves, Moss, Temple, Cave Walls, Floating Island Houses, Pots, Spreading Grass, Place Fallen Log, Traps, Grass Wall, Guide, Micro Biomes, Settle Liquids Again, Final Cleanup (15-6, 15-7).

## 15-4 status (2026-12-24): done

**Result:** Marble, Granite, Underworld, Pyramids, Living Trees, Jungle Temple, Hives and Settle Liquids are native: **83 of the 106 passes equal vanilla on all 8 worlds.** The chain (native start, then passes in a row without vanilla's state
in between) now has 32 passes and ends at the Dungeon. 944 methods, 74,200 lines in `generated/`.

**Items** (`trs_worldgen/src/items.rs`), taken forward from 15-6 because pyramids and living trees fill chests: `Item.SetDefaults` and `Item.Prefix` are the game's own native versions in `terraria_rs`, with the world's variants (remix, for the
worthy, skyblock) and the generator's random stream. Every plain field of every item in a chest is compared with vanilla. The dye colours are 0, as on a server; a world file does not keep them.

**New in the translator:** `Terraria.Ref<T>`, `Utils.SelectRandom`, `float.IsNaN`, delegates that know their method's name (`Fun::Method`: two delegates of one method are equal, which Marble's slabs rely on), the three style methods of
`TileObjectData`. `Main.statusText` (the loading screen) is left to the caller.

**The check:** the dump writes all delegate fields; the ten worlds were made again. The checker keeps read objects between passes (14 s a small world; it was 25 s with all item fields).
- Worlds from a special seed's name (`for the worthy`, `05162020`...) get a random number each time they are made, as in vanilla: they are different worlds after every `--make`, and their hashes are not comparable between runs.

**The 23 passes left:** Dungeon (15-5); Shell Piles, Smooth World, Wall Variety, Buried Chests, Surface Chests, Jungle Chests Placement, Water Chests, Spider Caves, Gem Caves, Moss, Temple, Cave Walls, Floating Island Houses, Pots, Spreading
Grass, Place Fallen Log, Traps, Grass Wall, Guide, Micro Biomes, Settle Liquids Again, Final Cleanup (15-6, 15-7). Surface Chests, Water Chests and Moss already translate without more work (not compared yet).

## 15-5 status (2026-12-24): done

**Result:** the Dungeon is native and equals vanilla on all 8 worlds: **84 of the 106 passes.** The chain from the native start has 52 passes and ends at Shell Piles. 1,432 methods, 100,300 lines in `generated/`.

**Dual dungeons.** The largest part of the dungeon code (`DualDungeonLayoutProvider`, the biome rooms, the entrances) runs only with the secret seed of that name, which also has a pass of its own, "Dual Dungeons Dither Snake"
(native too). Two worlds were added for it, `dual1` and `dual2`: both are equal, 45 passes in a row. The seed's text is scrambled in the source, so the dump switches it on by the name of its field (`WORLDGEN_SECRET=dualDungeons`,
written to `secret.txt`; natively `given::enable_secret_seed`, 27 seeds by name). The other secret seeds and their mixtures have not been compared.

**The Old Man** is the first person of a new world: `given::new_npc`, `Gen::townsfolk` (kind, name, home) and `Gen::npc_boxes`. Other kinds stop as "not ported"; the Guide pass (15-7) needs them, with names drawn from the
language files.

**New in the translator:** queries (`System.Linq`; made at once), an interface as the base of two class families, class primary constructors, `Tuple`, enumerators, delegates of an object's method, nullable comparisons, one variable passed
for two `ref` parameters (`Aliased`: shared cells). Two methods that would get one Rust name are now an error (`ToRotation(Vector2D)` and `ToRotationVector2D` did).
- **ILSpy writes the instruction `neg` of a float as `0 - x`.** The true result for 0 is -0.0. The translator now makes a negation of it. Code ported by hand from `pristine/` may have the same small difference; it matters only for
  `atan2`, a division by zero or a comparison of bits.

**The check** now loads and compares classes that are lists themselves (`DitherSnake : List<T>`); before, it skipped their contents. `WORLDGEN_TRACE=1` prints where a C# exception came from.

**The 22 passes left:** the list of 15-4 without the Dungeon.

## 15-6 status (2026-12-24): done

**Result:** 19 more passes are native and equal vanilla on all 10 worlds: **103 of the 106 passes.** The chain from the native start now has 97 passes in a row and ends at Micro Biomes (87 with dual dungeons). 1,596 methods, 109,300 lines in
`generated/`. The passes: Shell Piles, Smooth World, Wall Variety, Buried Chests (with the cave houses), Surface Chests, Jungle Chests Placement, Water Chests, Spider Caves, Gem Caves, Moss, Temple, Cave Walls, Floating Island Houses, Pots,
Spreading Grass, Place Fallen Log, Traps, Grass Wall, Guide.

**The first people.** `given::new_npc` makes everyone the Guide pass can place. A name is not a text but where the text is: a key of the language files (`GuideNames.Andrew`) or `<category>:<index>` for a drawn one; `generated/names.txt` has the
number of names per category (from the English files, as in vanilla: other languages make no categories). 15-9 must turn it into the text when the world is written. Kinds that no choice of the menu places here stop as "not ported"
(critters from tiles that break).

**The check of the people:** the dump writes `people.txt` (kind, variation, homeless, home, every place that has this name, the size of each name category) and the check compares it after the chain. `tools/worldgen-check.sh --people` makes only
these files again. The text of a special seed ("for the worthy") draws another number each time: `WORLDGEN_NUMBER` fixes it, so a world can be made again exactly.

**.NET's `List.Sort` moves equal elements** (`rt.rs`, `sort`): three elements have a rule of their own, up to 16 are sorted by insertion. More than 16 stop as "not ported"; only the rooms of a cave house are sorted so far.

**The 3 passes left (15-7):** Micro Biomes, Settle Liquids Again, Final Cleanup.

## 15-7 status (2026-12-24): done

**Result: every pass is native, and whole worlds are equal to vanilla.** From `data/base.bin` and the player's choices alone, all 106 passes run in a row (95 with dual dungeons) and end in vanilla's finished world: every field of every tile, every
static field and object, the random stream, the people, vanilla's own world hash. On the 10 reference
worlds of `tools/worldgen-check.sh`. A blind test with two seeds never used before (20261224 small, 8675309 medium) was equal at the first try. 1,774 methods, 120,700 lines in `generated/`.

**Micro Biomes, Settle Liquids Again, Final Cleanup:** dead man's chests, thin ice, sword shrines, campsites, mine tracks and explosives, mahogany trees, spike pits, the finishing touches of the special seeds. Written by hand:
`given::town_npc_positions_cleanup`. An object that holds a tile keeps a `HeldTile`; `KeyValue` is an entry of a dictionary.

**Reference worlds made again** (same hashes): the dump now has `PrefixLegacy`, `UnbreakableWallScan` and `Main.anglerWhoFinishedToday`. The world list of the script has the number a special seed's text stood for (`#N`), so `--make` gives the same
worlds each time. Not compared: `Collision`'s static by-products, an item's sound and tooltip objects.

**Still open**
- 15-8: the other secret seeds and their mixtures, skyblock, "not the bees" and "no traps" alone, "don't starve". Some of their branches stop as "not ported" (`Item.stack` of tile entities, `paintColor`, random spawn).
- 15-9: the list of passes with their weights and which are on comes from vanilla's `passes.txt` in the check; the game needs a native one (`WorldGen.GenerateWorld`'s list and its conditions). The names of the people become text. Writing the world file.
- Large worlds have not been compared.

## 15-8 status (2026-12-24): done

**Result: every special seed and all 37 secret seeds make vanilla's world.** `tools/worldgen-seeds.sh [--make] [NAME]...` has 67 whole worlds: the 8 special seeds and the 37 secret seeds one by one, 15 mixtures, skyblock, "not the bees"
and a mixture at medium size, a **large** normal world, and expert, master and journey worlds. Each starts from `data/base.bin`, runs all passes and is compared with vanilla's finished world (tiles, state, people, hash); vanilla's random
fingerprints name the first pass that goes another way. 67 of 67 are equal, and so are 12 random mixtures made afterwards as a blind test. It takes 3 minutes; `--make` about 25 (5.9 GB in `~/.cache/trs-worldgen-seeds`).
The Skyblock pass is new (108 passes now). The gate `tools/worldgen-check.sh` stays the pass-by-pass check of the reference worlds.

**Dump program:** `WORLDGEN_ENDS=1` (start and finished world only), `WORLDGEN_SPECIAL`, `WORLDGEN_MODE`, `texts.txt`. A new world for the matrix goes at the **end** of the script's list: the seeds count up along it.

**Written by hand** (`given.rs`, `rt.rs`, `items.rs`): people replaced by Old Men or Santa Claus, small animals out of broken plants, the ghost out of a tombstone, the draws of paint dust, .NET's introspective sort (equal to .NET on 401 lists),
the numbers of dyes, the words on tombstones (kept as `Epitaph:N`; 15-9 turns them into text, like the names).

**Not covered by a comparison:** no small or large world of the matrix ever drew for a small animal (the medium ones were not counted), so that code is only read against the C# and unit-tested. Eight tombstone ghosts were rolled; vanilla has
none in those finished worlds. About 40 calls still stop as "not ported": what needs a player or an open game (`Player.GetClosestRollLuck`, `Player.HasItem`, boots and staff bonuses), items in display furniture (`Item.stack`, `TEHatRack`,
`TEDisplayDoll`), the placement hook of pylons. No world of the matrix reached one; the random calls of the gate's two probe worlds reach the first and the last.

## 15-9 status (2026-12-24): done, step 15 closed

**15-9a, the server.** `create.rs` makes a world from the choices of the menu (`run::Choices`), with the native pass list (`data/passes.txt` and its conditions), progress and a stop between passes; `wld.rs`
writes the file (names and tombstone words in the server's language). Mods' passes go into the list by name (`List`; `worldgen_check --with-a-mod`: a pass that draws random numbers leaves the rest of the world as it was).
The C# server starts the program `trs_worldgen` beside it (`csharp/common/PortDiag/WorldGenBridge.cs`, rewriter mode `worldgen-native`, 3 edits). `NATIVE_WORLDGEN=0` uses the old generator, `TRS_WORLDGEN=<path>`
names another program; a missing or failing program falls back to the old generator. `tools/build-server.sh` copies the program into `runtime/`.

**15-9b, the client.** `trs_client/src/new_world.rs`: Create makes the world on a thread in the client itself, with vanilla's progress screen and tips; Escape stops it and leaves no file; the world list then shows it as new.
The seed box takes copied, special and secret seeds; the advanced screen's options follow vanilla's rules (zenith and its parts). Play of a world the host does not have open saves the character, ends the host and starts it with the picked
world ("Loading world data:"); if that fails the list comes back. No link message, input or snapshot change. The title menu needs `TRS_MENU=1`, as before.
Found and fixed on the way: the title menu's screens had no fonts (a click on Single Player ended the client), pictures and texts missing on the creation and list screens, the tips' shadow, and a host crash when a world
says something at its first tick (`LinkedLocal.End`).

**Checked.** World files byte for byte: all 67 seed worlds (`tools/worldgen-seeds.sh`); the real server, native against its own generator, with a plain, a copied and a text seed (`tools/worldgen-host-check.sh`). Gate `tools/worldgen-check.sh`: 12 worlds,
0 differences. The client by scripted clicks (`tools/new-world-check.sh`): create, play, walk; its file equals vanilla's apart from ids, dates and the time each pass took (`tools/world-file-compare.py`). By hand scripts: Escape, a secret seed,
a special seed through the advanced screen, the world that is already open, a damaged world. A small world takes about 7 seconds in the client. Workspace tests: 5,963 passed, 0 failed.

**Open.** Saving a played world came the same day (next section). The creation of a character writes no file yet (10a). Visual gaps: the tips on "Loading world data:", its percentage,
the sparkles of a newly entered secret seed. Not checked: medium and large worlds through the client's menu, languages other than English in the client.

## World saving status (2026-12-24, asked for by the user): done

**What is saved.** The world, the character and the explored map, together: on Save & Exit, on closing the game and by the autosave (every 10 minutes when Autosave is on, vanilla's rule; `TRS_AUTOSAVE_S` for checks).
- Host: the link's existing action `SaveCharacter` now saves the world too (`ProfileActions.SaveWorld`: vanilla's `SaveWorld` with the temporary times, on a thread, behind the write guard; `[PROFILE] world saved`). No link, input or snapshot change.
  The server's own 10-minute autosave stays off in the linked host (`LinkedLocal.Begin`). `HostTransport.Die` waits for the save before the process ends; the client gives an ending host up to 60 s before it stops it.
- Client: `map_save.rs` reads and writes vanilla's `.map` file (`<character>/<world id>.map`; one that cannot be read is kept as `.map.bad`). Save & Exit ends the host and starts another behind the title menu; Play always opens the world
  from its file. What runs behind the title menu is never saved. The angler's "already done today" is read when a character enters.
- `tools/run-native-preview.sh` still starts from a fresh copy of the sandbox; `KEEP=1` goes on with what the last run saved.

**Found and fixed on the way** (Save & Exit could not be reached): the inventory stopped drawing at the first animated item (a fallen star, food); the Settings button never showed with the inventory open; the options window, its Controls page
and its Achievements page drew nothing (no batch was begun).

**Checked** with `tools/capture/saveworld.script` through `tools/new-world-check.sh`, native and `NATIVE_SIM=0`: dig, Save & Exit, Play again: the hole is there and the map is loaded. Also Play right after Save & Exit, autosave, closing the
game, and a session without the title menu; the time of day goes on. A small world takes 0.7-1.5 s to save.

**Open.** Medium and large worlds were not timed. The creation of a character still writes no file. Visual gaps: the Controls page shows the keys but not the names of the actions; the Achievements page lists no achievements in the game, and the hotbar and minimap stay drawn beside it.
