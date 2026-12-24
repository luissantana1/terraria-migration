# Plan 74: step 15, world generation in Rust

**Decision (user, 2026-12-23): port everything to Rust first, threads after.** Order: 15 (this plan), 13 (netcode), 15b (no C# left), 12 (scheduler and threads), 14 (mod loader).
Each sub-step waits for the user's go. **15-0 and 15-1 are done (2026-12-23, status at the end); 15-2 is next.** The sub-steps are numbered 15-0 to 15-9; "15b" stays the name of the last C# step.

**Goal** (`PLATFORM_ARCHITECTURE.md` §11): a faithful port. The same seed gives the same world, tile for tile. The pass list stays a list, so a mod can add, remove or move a pass.
Saving the `.wld` stays in C# until 15b: the native generator fills the native tile grid and the host saves it.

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
- Static fields get their starting values from vanilla's state. A run without a dump needs `Reset`, `clearWorld` and the content tables: part of 15-2/15-3.

**Trial on the other passes (not kept):** 22 more passes already translate as they are. With them in the list all 27 were the same on all 8 worlds: Ocean Sand, Sand Patches, Mount Caves, Dirt Wall Backgrounds, Rocks In
Dirt, Dirt In Rocks, Rock Layer Caves, Generate Ice Biome, Dirt To Mud, Silt, Shinies, Slush, Mountain Caves, Gems, Clean Up Dirt, Dirt Rock Wall Runner, Wood Tree Walls, Wet Jungle, Remove Water From Sand, Oasis (no tile changed in
the two worlds looked at), Mushrooms, Muds Walls In Jungle. Turning them on is adding their names to `passes.txt`.

**What the translator still refuses** (all passes at once: 101 places; more will show behind them): `try`/`catch` 13, generic methods 12, types 12, classes with a base class 10, `genRand` passed as a value 9, `new` of a class 8, `lock` 5,
`out var` 5, object initializers 5, switch expressions 3, `goto` 3, dictionaries, list methods, arrays with two dimensions; and pass classes (`TerrainPass`, `JunglePass`), which are not lambdas.
