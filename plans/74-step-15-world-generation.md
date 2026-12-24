# Plan 74: step 15, world generation in Rust

**Decision (user, 2026-12-23): port everything to Rust first, threads after.** Order: 15 (this plan), 13 (netcode), 15b (no C# left), 12 (scheduler and threads), 14 (mod loader).
Each sub-step waits for the user's go. Nothing of this plan is built yet. The sub-steps are numbered 15-0 to 15-9; "15b" stays the name of the last C# step.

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

15-0 adds to the pristine build a dump of the state after each pass (tiles, `GenVars`, chests, the random stream). A native pass starts from vanilla's state before it and must end in vanilla's state after it, so passes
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
