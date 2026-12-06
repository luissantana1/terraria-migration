# Plan 68: lighting (platform step 6)

`PLATFORM_ARCHITECTURE.md` §6.5 and §11 step 6. Decided (user, 2026-12-01): vanilla's lighting algorithm, on GPU
compute, with a single-threaded CPU copy of the same algorithm as the test reference; no multithreaded CPU path.

**Done when** (§11): the vanilla-algorithm compute passes frame comparison. The on-screen comparison against vanilla's
client needs the user's quiet machine; before it, the algorithm is checked by data, as framing was in step 5: vanilla's
own engine runs headless in the oracle and its light map is compared cell by cell with the port's.

## Vanilla's engine (measured in the source)

- `Lighting` (596 lines): mode (Color is the default; White/Retro/Trippy are the legacy engine and are not ported),
  `GlobalBrightness` 1.2, `GetColor` (light × 1.2 × 255, clamped), `GetColor9Slice`, `GetCornerColors`.
- `LightingEngine` (284): a four-frame cycle (minimap export, scene metrics, **scan**, **blur + present**). The scan
  inflates the screen area by 28 tiles; the map has an 18-tile non-visible padding. Blur first sets the decay rates
  (air 0.91, solid 0.56, water and honey per water style; player night vision, blindness, blackout, head covering;
  `Main.SceneState` air/solid decay), applies the per-frame lights (`AddLight`, max per cell), then blurs.
- `TileLightScanner` (3,339): per cell, the mask (solid, cracked bricks, water, honey, none) and the emitted light:
  surface light above `worldSurface` from `Main.tileColor`, hell light below the underworld layer, wall light, tile
  light (a 2,800-line switch on type and frame), liquid light (lava, shimmer). Flicker draws from a `FastRandom`
  seeded at random, advanced each scan.
- `LightMap` (271): two blur passes, each a forward and a backward sweep down every column, then along every row:
  the running maximum decays by the cell's mask, stopping below 0.0185. Water decay jitters by a `FastRandom` draw
  per cell.
- `Main.tileColor` comes from `Main.SetBackColor` (time of day, biome influences, blood moon, lantern night; about
  475 lines) through `ApplyColorOfTheSkiesToTiles`.

## Sub-steps

| | What | Check |
|---|---|---|
| 6a | `trs_world::light`: `FastRandom`, `LightMap` (masks, decay, blur), `TileLightScanner` (masks, surface, hell, wall, tile, liquid light), the engine's scan / blur / present and decay rates, `Lighting`'s colour helpers. CPU, single-threaded: the reference | unit tests; 6c |
| 6b | Sky and tile colour: `Main.SetBackColor` and `ApplyColorOfTheSkiesToTiles` | 6c compares the colours for a sweep of times |
| 6c | The data check: `WORLD_LIGHT_DUMP` makes vanilla's engine light set areas of the framed sandbox worlds with set seeds and inputs; the port does the same; every cell compared | 0 differences beyond float noise (report the largest) |
| 6d | Drawing with light: walls and tiles skip darkness and use corner colours (`GetCornerColors`, the 9-slice block draw) as vanilla does; sprites gain per-corner colours in the renderer | headless snapshots; validation clean |
| 6e | The GPU path: the blur (with decay and per-frame lights) as compute shaders on the scan's light and mask buffers, against the CPU reference | GPU = CPU reference within float tolerance; frame time |

Decisions to record as they are made:
- Where the scan runs. Its per-tile logic is a 2,800-line switch over tile type, frame and world state; the blur is
  the parallel-friendly, per-frame-expensive part. Expected: scan on the CPU into light and mask buffers, blur on the
  GPU, unless measurement says otherwise.
- Random streams: flicker and water jitter use their own seeded `FastRandom`s, as vanilla's do (seeded at random in
  vanilla, so no two vanilla sessions flicker alike); the check seeds both sides the same.

No gameplay test (user, 2026-12-05): lighting here is presentation; the simulation's reads of light (a handful of
gameplay `Lighting.GetColor` uses) stay on the C# host until the engine owns them.

## Results (2026-12-05)

About 5,000 lines: `trs_world/src/light/` (`fast_random.rs`, `map.rs`, `scanner.rs`, `engine.rs`, plus `tile_light.rs`
(3,185 lines, `ApplyWallLight` / `ApplyTileLight`, ported by a subagent, all 499 tile cases in vanilla's order) and
`sky.rs` (757 lines, `SetBackColor` and what it calls, ported by a subagent)), `trs_render_vk/src/light.rs` and
`shaders/light_blur.comp`, and the lit drawing in `draw/` and the client.

**6a/6c, the engine against vanilla's.** `WORLD_LIGHT_DUMP` (`csharp/server/PortDiag/WorldLightDump.cs`) runs vanilla's
own `LightingEngine` headless through its private `ProcessScan` / `ProcessBlur` / `Present` with seeded `FastRandom`s and
fixed scene inputs; `trs_world/examples/light_compare.rs` lights the same areas and compares every cell.

| World | Areas | Seeds | Daylight | Cells | Differences |
|---|---|---|---|---|---|
| Kingdom_of_Hoodlums | surface, the underground cabin, hell | 1,2,3 | 255,255,255 | 45,792 | **0** (largest 0) |
| The_Dope_Base | ocean, lava, honey hive, shimmer pool | 7,8,9 | 40,45,70 | 61,056 | **0** (largest 0) |

Bit-exact: masks, surface, hell, wall, tile and liquid light, the flicker draws, decay rates, the water jitter and
both blur passes. The port lights a screen (144×106 cells) in 0.3-0.8 ms on the CPU.

**6b, sky colours.** `LIGHT_SKY_DUMP` sweeps vanilla's `SetBackColor` + `ApplyColorOfTheSkiesToTiles` (every 300 ticks
of day and night, all eight moon phases at night); `examples/sky_compare.rs`: 1,044 times, **0 differences** with
`SKY_ATMO=0` (the server never updates `Main.atmo`, so it stays 0 there; with the client's surface value 1 the dawn
horizon blend changes 44 dawn rows, as it does in vanilla's client).

**6d, drawing with light.** Walls: black strips for unlit cells (`DrawBlackHelper`; `DrawOwnBlacks` is true), corner
colours (`GetCornerColors`) for walls that are not light walls or behind a solid tile, `Wall_Outline` edges where
neighbouring walls do not blend. Tiles: black strips for visible unlit tiles, the nine-slice (bright) and four-slice
(dim) block draw (`DrawSingleTile_SlicedBlock`, gfxQuality 1 thresholds), `GetFinalLight` in both forms. Sprites carry
per-corner colours (the renderer's instance holds four; the vertex shader picks each corner's), checked by a smoke
test. The client lights with vanilla's four-frame cadence, takes the daylight colour from the ported `SetBackColor`
(`TRS_TIME=hh:mm`), and clears to the sky colour. Snapshots: the spawn at noon (daylight fading into the dirt), the
underground cabin (dark, as vanilla's own light map says), a lava cave glowing onto its walls.

**6e, the GPU blur.** `shaders/light_blur.comp` (one invocation per line, column pass then row pass, twice) over
storage buffers of the colours and per-cell decay factors (`LightMap::decay_factors`, the water jitter drawn on the
CPU as vanilla draws it). `trs_render_vk/tests/light.rs`: **bit-for-bit equal** to the CPU reference on three
synthetic maps with every mask kind, validation clean. The client uses it by default (`TRS_LIGHT_GPU=0` for the CPU).

**Measured (window, release, 1408×792, validation on):** 60 fps either way. World draw CPU time, panning: GPU blur
2.32 ms mean, CPU blur 1.40 ms mean; standing: 1.94 vs 1.11 ms. The worst frame (40-48 ms) is the first, which frames
every visible section at once.

**Decided (user, 2026-12-05): keep the GPU blur as the default.** The measurement below was shown first; the cost
was accepted. The background: It runs synchronously (upload, wait,
read back) because vanilla's draw selection reads the light on the CPU (black strips, corner colours, slices); the blur
itself is about 0.3 ms of CPU for a screen. The GPU path pays off only if drawing samples the light map on the GPU
instead, which moves vanilla's slice and corner logic into shaders. Options: keep the GPU blur (as decided; about
0.8 ms per frame), make it asynchronous (the light map would present one frame later than vanilla's cadence), or use
the CPU blur by default (one switch).

**Stand-ins and open items:**
- Below the surface line the client draws black where vanilla shows the underground background art under the same
  lighting (backgrounds are step 7); above it, the sky colour stands in for the sky art.
- Scene inputs at fixed values until the update drives them: time of day for the tile lights' own day checks
  (`tile_light.rs` `SCENE_DEFAULTS`: time 13500, day), rain, the demon torch, cage animations, net mode; per-frame
  lights (`AddLight` from projectiles, NPCs, dust, items) come with the entities (step 7); the perspective player's
  night vision / blindness flags are off.
- `Main.liquidAlpha[13] > 0` (water style 13's tint) draws `Main.rand` in vanilla's surface light; the port uses the
  draw's midpoint (recorded in `VALIDATION_RULES.md`).
- Retro, White and Trippy light modes (the legacy engine) are not ported; Color mode is vanilla's default.

## Handoff (2026-12-05)

- **Run:** `TRS_WORLD=$HOME/.cache/ref-sandbox-1/Worlds/The_Dope_Base.wld TRS_TIME=20:00 ./target/release/trs_client`
  (`TRS_LIGHTING=0` unlit, `TRS_LIGHT_GPU=0` CPU blur); `cargo run --release -p trs_client --example world_snapshot --
  <world> out.png x,y 960x540 1 hh:mm`.
- **Checks to rerun after any change to `light/` or the tables:**
  `LIGHT_AREAS="2051,210,88,50;2051,535,88,50;2051,1100,88,50" WORLD_LIGHT_DUMP=$PWD/reports/world-tables/light-kingdom.bin tools/run-oracle-server.sh Kingdom_of_Hoodlums out.txt 2`
  then `cargo run --release -p trs_world --example light_compare -- <world> ../reports/world-tables/light-kingdom.bin`
  (0 differences); `LIGHT_SKY_DUMP=...` and `SKY_ATMO=0 ... --example sky_compare`; `cargo test -p trs_render_vk --test light`.
- **Next:** step 7 (entities, dust, backgrounds, shaders), which also
  brings the per-frame lights and the background art behind the stand-ins. The on-screen comparison against vanilla's
  client (steps 5 and 6 gates) waits for the user's quiet machine.
