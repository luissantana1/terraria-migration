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
| 5d | Draw selection (`TileDrawing` / `WallDrawing` for blocks, walls, slopes, half bricks, liquid) and the GPU layers: per-chunk buffers, one instanced draw per layer and page | headless renders of synthetic worlds read back pixel by pixel; validation clean |
| 5e | The client's world view: load a world, camera, pan and zoom; frame timing | smoke run; the frame comparison against vanilla waits for the quiet machine |

Rules:
- The sandbox world is read, never written; the real saves are never opened.
- Framing lives in `trs_world`, a plain library: `terraria_rs` can use it later for edits on the simulation side.
- Paint shaders, trees, waterfalls, liquid surfaces and frame-important special drawing (`TileDrawing`'s special
  tiles) are listed as they come up; anything not done in step 5 is named here as open.
