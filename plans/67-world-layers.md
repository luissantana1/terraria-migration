# Plan 67: world layers and framing (platform step 5)

`PLATFORM_ARCHITECTURE.md` §6.2 and §11 step 5: walls, tiles and liquid drawn by the native client from GPU layers,
with frames from the ported `WorldGen.TileFrame` / `Framing.WallFrame`, not a reimplementation.

**Done when** (§11): frame comparison against vanilla at matched states (tiles, walls, liquid). The on-screen
comparison needs vanilla's client, so it waits for the user's quiet machine (`VALIDATION_RULES.md`); everything
before it is checked headlessly, the framing by data.

## How vanilla gets its frames (measured in the source)

- A world file stores frames only for frame-important tiles (`WorldFile.LoadWorldTiles`: `importance[type]`); every
  other tile loads with frame (-1, -1).
- The client frames lazily: each draw calls `WorldGen.SectionTileFrameWithCheck` for the visible area
  (`Main.cs`, before the tile draw), which runs `Reframe(i, j, resetFrame: true)` over each loaded, unframed
  200×150 section plus a one-tile border.
- Framing is `WorldGen.TileFrame` → `TileFrameCosmetic` (about 3,450 lines: block frames, merges with dirt, stone,
  grass and the rest, blend frames, slopes) and `TileFrameImportant` (multi-tile objects; checks and breaks),
  `GetTileMergeCulling`, and `Framing.WallFrame` (440 lines). Variants are random (`genRand`), stored in the tile
  (`frameNumber`, `wallFrameNumber`), so re-framing never flickers.
- Drawing is `TileDrawing` (9,860 lines) and `WallDrawing` (445): it selects texture, source rectangle, offsets,
  slope and half-brick slices, paint and special cases per tile. Per §6.2 that selection is ported as data the shaders
  read; the SpriteBatch calls disappear.

## Sub-steps

| | What | Check |
|---|---|---|
| 5a | `trs_world` crate: `Tile` with vanilla's exact field and bit layout (`Tile.cs` accessors), `World`, the `.wld` reader (format header, world header, tiles), read-only | synthetic files; the sandbox world loads with the right size and tile counts |
| 5b | Content tables framing reads (`Main.tile*`, `Main.wall*`, `tileMerge`, `TileID.Sets`, `WallID.Sets`): dumped from the running C# server into generated Rust, with a sweep that compares every value | dump = sweep, 0 mismatches |
| 5c | The framing port: `TileFrameCosmetic`, `GetTileMergeCulling`, `Framing.WallFrame`, `Reframe`, section framing | the C# server frames the same world; frames compared tile by tile (variants either seeded the same or compared up to the variant) |
| 5d | Draw selection (`TileDrawing` / `WallDrawing` for blocks, walls, slopes, half bricks, liquid), emitted as sprites each frame (see the 5d decision) | unit tests of the passes; headless snapshots of real worlds; frame time in the window; validation clean |
| 5e | The client's world view: load a world, camera, pan and zoom; frame timing | smoke run; the frame comparison against vanilla waits for the quiet machine |

Rules:
- The sandbox world is read, never written; the real saves are never opened.
- Framing lives in `trs_world`, a plain library: `terraria_rs` can use it later for edits on the simulation side.
- Paint shaders, trees, waterfalls, liquid surfaces and frame-important special drawing (`TileDrawing`'s special
  tiles) are listed as they come up; anything not done in step 5 is named here as open.

## Results

**5a (`1468c73`).** `trs_world`: `Tile` with vanilla's layout, `World`, the `.wld` reader. The sandbox world
(version 326, 4200×1200) reads in 26-35 ms with every section boundary matching; spawn (2095, 235), surface 337 and
rock layer 487 are parsed from the header (the spawn matches the census).

**5b (`bc5b6aa`).** `WORLD_TABLES_DUMP` (`csharp/server/PortDiag/WorldTablesDump.cs`) writes every `Main.tile*` /
`Main.wall*` array, `Main.tileMerge` and every `TileID.Sets` / `WallID.Sets` table at the first oracle tick, found by
reflection; `tools/gen-world-tables.py` makes `trs_world/src/tables.rs` (232 sparse tables, 12 merge pairs). The
sweep test matches all 159,585 values.

**5c.** The framing port, `trs_world::frame`:
- `mod.rs`: `Framer` (vanilla's `mergeUp`/`mergeDown`/`mergeLeft`/`mergeRight` and `tileReframeCount` statics),
  `TileFrame` on the display path, `GetTileMergeCulling`, `Reframe`, section framing.
- `cosmetic.rs` (3,527 lines, ported by a subagent, mostly with a line translator then checked by hand): 
  `TileFrameCosmetic`, the `TileMergeAttempt*` overloads, `CactusFrame`, `IsRope` / `GetRopeEnds`. Counts checked
  against the C#: 375 rectangle assignments, 123 variant switches, 106 merge attempts, 5 culls.
- `wall.rs`: `Framing` (`SelfFrame8Way`, `WallFrame`, their lookup tables, `WillItBlend`).
- `rng.rs`: `UnifiedRandom`, matching .NET's `Random`.

**The check:** `WORLD_FRAMES_DUMP` (`WorldFramesDump.cs`) resets the server's tiles to the world file with vanilla's
own `WorldFile.LoadWorldTiles`, reseeds `Main.rand`, runs vanilla's `WorldGen.Reframe` over every section in the same
order as `Framer::frame_all`, and writes every tile's frames; `examples/frame_compare.rs` frames the same file with
the same seed and compares every tile.

| World | Seed | Tiles | Walls | Differences |
|---|---|---|---|---|
| Kingdom_of_Hoodlums | 12345 | 2,685,890 | 1,284,791 | **0** |
| The_Dope_Base | 99 | 2,665,493 | 1,167,712 | **0** |

Frame shapes, merges, slopes, stored variants and wall frames all equal vanilla's. The port frames a whole
4200×1200 world in 1.0 s (release build); vanilla's own code took 6.35 s for the same work on the server.

```
WORLD_FRAMES_DUMP=$PWD/reports/world-tables/frames.bin tools/run-oracle-server.sh Kingdom_of_Hoodlums out.txt 2
cd rust && cargo run --release -p trs_world --example frame_compare -- ~/.cache/ref-sandbox-1/Worlds/Kingdom_of_Hoodlums.wld ../reports/world-tables/frames.bin
```

**Engine-design difference** (recorded in `VALIDATION_RULES.md`): the client picks variants from its own seeded
stream, not `Main.rand`, and skips vanilla's break checks in `TileFrame`. Both worlds show no tile vanilla's checks
would have broken (type/active differences 0).

**Open for later sub-steps:** `TileFrameImportant` (multi-tile objects keep their stored frames; needed for edits),
liquid (no framing; drawn in 5d). Kingdom_of_Hoodlums is dry (20 liquid cells), but the sandbox's The_Dope_Base and
The_Stormy_Forge_of_Gossip hold 288k and 295k liquid cells, so 5d tests liquid on those; the real saves stay unopened.

**5d.** Draw selection, `trs_world::draw` (4 files, about 3,900 lines):
- `walls.rs`: `WallDrawing.DrawWalls` with `FullTile` (a wall behind a block with an inner frame is hidden).
- `tiles.rs`: `TileDrawing.Draw` / `DrawSingleTile` / `DrawBasicTile`: layers (behind, tiles, over), the per-type
  position and colour cases, slopes in 2 px slices, half bricks and the half-brick borders, platforms' stair pieces,
  cactus biome rows (`GetCactusType`), glow masks, `GetFinalLight` with `actColor` and `Main.shine`.
- `tile_data.rs` (1,865 lines, ported by a subagent): `GetTileDrawData`: every type's size, offsets, flips, frame
  adjustments and glow, with the tree, palm and cage helpers.
- `liquid.rs` (1,131 lines, ported by a subagent): `LiquidRenderer.InternalPrepareDraw` / `DrawNormalLiquids` /
  `DrawShimmer`, `DrawTile_LiquidBehindTile` / `DrawPartialLiquid`, lily pads. Sheets: `Images/Misc/water_{n}` for
  the liquid pass (water style n, lava 1, honey 11, shimmer 14), `Liquid_{n}` / `LiquidSlope_{n}` behind tiles.
- The client's `world_view.rs` draws in Main's order: background liquid, walls, non-solid tiles, solid tiles (liquid
  behind them first), liquid; sections are framed lazily as they come into view, as vanilla does.

**Decision (5d): sprites built on the CPU each frame, not GPU-resident chunk buffers.** §6.2 planned per-chunk GPU
buffers with one instanced draw per layer, which the donor engine needed because it zoomed out to 0.25×. Vanilla
never zooms out past 1×, so a 1408×792 view needs about 6,000 sprites; building them from the ported selection code
each frame is cheap and keeps the port close to vanilla's code. Measured in the window (release, The_Dope_Base,
panning 12 px per frame): 60 fps, CPU for framing + selection + sprites **1.18 ms mean**, **14.8 ms worst** (the frame
that frames a new 200×150 section, as vanilla's lazy framing also does), validation clean. If a profile later shows
the CPU path matters, chunk buffers can come back behind the same `DrawCmd` interface.

**Looked at** (`trs_client/examples/world_snapshot.rs`, PNGs kept outside the repository): Kingdom_of_Hoodlums at the
spawn (grass edges, dirt, stone merges, clay, tree trunks, tombstones, a sign, plants) and underground (a cabin with
walls, platforms, chandeliers, pots, a chest, cobwebs, moss, gemspark); The_Stormy_Forge_of_Gossip's spawn (vines,
mushrooms, rubble, ore); The_Dope_Base's ocean, a lava cave, a honey pool in a hive, a shimmer pool. All 0 validation
messages. These are my own looks; the frame comparison against vanilla is still the quiet-machine gate.

**Not drawn yet / differs (open):**
- Lighting (step 6): everything is lit white; vanilla skips dark walls and tiles and lights corners.
- Animation: `Main.tileFrame`, wall frames, cage critters, liquid scrolling and waves stay at their first frame
  (`DrawEnv` holds them; the update drives them later). Disco colours, the text pulse and similar sit at vanilla's
  start values.
- Special passes: tree tops and branches are missing; wind-swayed grass, vines and multi-tile plants draw through the
  normal path (vanilla's position with no wind); flames, minecart tracks (314), the Christmas tree (171), cage lids,
  rope behind platforms, pylons, trophies and void lenses are not drawn.
- Paint (`TilePaintSystemV2`) and the dye/shader effects; tile cracks; backgrounds and the sky (the clear colour shows
  where vanilla draws background art; step 7).
- Liquid: the biome's water style is fixed at 0; shimmer's four corner colours are averaged into one (`DrawCmd` has
  one colour), which shows as vertical banding; the wave shader and lava bubbles are not drawn.
- The worst-case section framing (14.8 ms) is the number to watch.
