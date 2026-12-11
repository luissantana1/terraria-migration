# Plan 69: entities, dust, backgrounds, shaders (platform step 7)

`PLATFORM_ARCHITECTURE.md` §6.3, §6.4 (atlas, already done), §10 (mod-readiness) and §11 step 7. Rule for all of it
(`VALIDATION_RULES.md`): the same input gives the same visuals as vanilla, except the user's decisions and the announced
engine-design differences. Vanilla's look is kept (user, 2026-12-01): presentation logic is ported as it is, and the
vanilla shaders are rewritten in GLSL one by one.

**Done when** (§11): frame comparison per category (entities, dust, backgrounds). The on-screen comparison against
vanilla's client waits for the user's quiet machine, so every sub-step is first checked by data: vanilla's own code runs
headless, its output is dumped, and the port's output is compared item by item. Nothing in this plan runs the client or
an on-screen comparison.

Inputs already in place:
- The simulation snapshot (`sim/snapshot.rs`, `EntitySnap`): one row per active player, NPC, projectile and item, with
  previous position, position, velocity, size, direction, rotation, frame, `ai[0..4]`, alpha, scale, life. The C# host
  packs it (`SimHost.cs`); the native side reads it.
- The deferred presentation effects (`sim/effect.rs`, plan 63): dust, gore, sound, light and combat text leave the
  pumps as `Effect { source, entity, kind, ints[8], floats[16] }` and play after the update on their own random stream.
- Vanilla's lighting (plan 68): the light map and the sky colours. `Lighting.GetColor` is what entity draws read.
- The window, Vulkan sprite pipeline and the atlas (plans 65, 66), and the world drawing (plans 67, 68).

## Vanilla, measured in the source (`pristine/Terraria`, read only)

Sizes are lines of C# unless stated.

**Player drawing**
- `DataStructures/PlayerDrawLayers.cs`: 4,440 lines, 65 `DrawPlayer_*` layer functions (the body parts, armour, dyes,
  held items, wings, mounts, shader-coloured layers).
- `DataStructures/PlayerDrawSet.cs`: 2,282 lines, 125 fields (the draw info built per player each frame). The layer
  files read 120 distinct `drawinfo.*` and 127 distinct `drawPlayer.*` fields.
- `DataStructures/PlayerDrawHeadLayers.cs` (486) and the other `PlayerDraw*` files: 7,462 lines in the four files.

**NPC drawing and frames**
- `NPC.FindFrame` (`NPC.cs` 67,547-78,322): **10,776 lines**, 626 `case` labels, 4 helper methods, 152 distinct
  identifiers. It is called from `NPC.UpdateNPC` (line 91,791), so it runs **in the simulation**, not in drawing.
  - It writes `frame.Y` as `num * k`, where `num` is the texture height divided by `Main.npcFrameCount[type]` on a
    client, and **1 on a dedicated server** (`Main.dedServ`). So the stored frame is pixels on a client and an index on
    a server. The same code reads `frame.Y / num` back (AI branches like `frame.Y / num == num60 - 1`).
  - It returns early when `TextureAssets.Npc[type].IsLoaded` is false: a client skips frame updates until the texture is
    loaded. The simulation must not depend on textures.
  - It draws 21 times from `Main.rand`, and it spawns dust and gore directly (`Dust.NewDustDirect`, `Main.dust[n]`
    read-backs such as `dust.velocity /= 2f`, `Gore.NewGore`): 16 and 5 references in the function.
- `Main.DrawNPCDirect` (22,742-26,717): 3,976 lines, with 48 distinct `npc` fields read. Its helpers:
  `DrawNPCDirect_QueenSlimeWings`, `_Deerclops`, `_DeerclopsLeg`, `_Faeling`, `_HallowBoss`, `_GetHallowBossArmFrame`,
  `DrawNPC_SlimeItem` (7 methods), and `DrawNPCExtras` (27,405-27,947, 543 lines).

**Projectile drawing**
- `Main.DrawProjDirect` (28,421-35,770): **7,350 lines**, 47 distinct `proj` fields; 22 `DrawProj_*` special-case methods
  in `Main.cs` (e.g. `DrawProj_FishingLine`, `_FlailChains`, `_Flamethrower`, `_TerraBlade2`), plus
  `DrawProjWithStarryTrail`. `Projectile.cs` has no draw code (0 `PreDraw`/`PostDraw`).

**Dust and gore**
- `Dust.cs`: 2,864 lines. `Dust.UpdateDust` (423-~2,496): ~2,075 lines, 132 `type ==` tests, called from `Main.cs`
  line 18,254 in the update. It reads `Lighting` 96 times, `Collision` 13 times, `Main.rand` 51 times, `Main.player` 7.
- `Main.DrawDust` (39,679-39,897): 219 lines, 15 dust fields read.
- `Main.dust` has 6,001 slots (`Main.cs` 1,692); `DustID.cs` 420 lines.
- `Gore.cs`: 1,580 lines. `Gore.Update` (313-1,156): 844 lines; it reads `Main.tile` 29 times and `Main.WindForVisuals` 5
  times. `Main.gore` has 601 slots (`Main.cs` 1,702); `GoreID.cs` 792 constant ids.
- Callers: 2,504 `Dust.NewDust*` call sites in 24 files (NPC.cs 927, Projectile.cs 1,195, Player.cs 215), 1,591
  `Gore.NewGore*` sites.
- Per-frame lights: `AddLight` appears 107 times in `Projectile.cs`, 80 in `NPC.cs`, 94 in `Dust.cs`, 46 in `Player.cs`.

**Backgrounds, sky and weather**
- `Main.DrawBackground` (53,912-53,969, 58 lines) and its helpers `DrawBackground_*` and `DrawSurfaceBG_*` (20 methods).
  The whole background block is `Main.cs` 53,912-62,608 (about 8,700 lines, 122 method starts). `DrawSurfaceBG`
  itself is 60,628-60,967 (340 lines).
- `DrawStarsInBackground` (64,408), `DrawSunAndMoon` (64,225), `DrawRain` (39,651).
- `GameContent/Skies`: 15 top-level files, **4,211 lines** (5,832 with the `CreditsRoll` folder); largest `AmbientSky.cs`
  1,538. 14 `CustomSky` subclasses. `SkyManager` keys: 19 used. `Graphics/Effects` 808 lines (15 files; `Filters`,
  `Overlays`, `SkyManager`), `Filters.Scene` keys: 27 used.

**Shaders**
- The effects are in the user's install, `Content/` (not in the repo): `PixelShader.xnb` 13,842 bytes (102,990 bytes
  decompressed; one `fx_2_0` effect, 64 passes in `Technique1`, 3,170 lines of disassembly, per the notes in
  `~/.cache/xnb-shaders/NOTES.md`), `ScreenShader.xnb` 7,524 bytes, `TileShader.xnb` 2,388 bytes. The pass counts of the
  last two are not measured yet (7g does it with the same extraction tool).
- C# that sets them up: `GameContent/Shaders` 764 lines (7 files), `Graphics/Shaders` 1,224 (9 files: `ArmorShaderData` 182,
  `ArmorShaderDataSet` 71, `MiscShaderData` 316, `ScreenShaderData` 307, `HairShaderDataSet` 65),
  `GameContent/Dyes` 220 (5 files; 10 files in all register dye or screen shaders).

## What the port has now, and what is missing

- `EntitySnap` holds the fields listed above. What draw reads and it lacks (known so far; 7a lists the exact set by
  grep and checks each): NPC `localAI[]`, frame size (`frame.Width/Height`), `hide`, colour and hurt/debuff tints
  (`buffType`, `wet` flags, shimmer), `gfxOffY`, the old position and rotation used by trails; projectile `localAI[]`
  and trail history (`oldPos`, `oldRot`); item colour and rotation; the whole player draw info (`PlayerDrawSet` is not
  in the snapshot: only `bodyFrame.Y`).
- `frame` is `frame.Y` in pixels on a client and in index units on a server (see above). The snapshot needs one meaning:
  **the index** (the C# host packs `frame.Y / num`; on the client the port multiplies by the frame height).
- The native NPC record already has `frame_x`, `frame_y`, `frame_width` (`terraria_rs/src/npc.rs`), but there is no
  Rust `FindFrame`. Native NPC AI (`npc/ai_000.rs` to `ai_117.rs`) already emits its dust as commands.
- `trs_render` `Sprite` has `texture`, `src`, `dst`, `color`, `corners`. It has **no rotation, origin, flip or blend
  mode**. The sprite pipeline (`sprite.vert` 31 lines, `sprite.frag` 14) is one premultiplied-alpha blend. Vanilla's
  entity draws use `SpriteEffects`, rotation origins and additive blending.
- No dust, gore, entity draw or sky code exists in Rust. The native client draws the world only; the entity source is the
  C# host until step 10, so the on-screen gate of this step needs snapshot dumps, not a running native sim.

## Sub-steps

| | What | Headless check (data) | On-screen gate |
|---|---|---|---|
| 7a | **Plumbing.** (i) Snapshot: the fields draw needs, `frame` as an index; the exact field list by grep from the draw code. (ii) `Sprite` gains rotation, origin, flip and a blend mode (one pipeline per mode: premultiplied alpha, additive). (iii) A draw-list module (`trs_present`, see below) that turns a snapshot into `Sprite`s, with stand-in rectangles for every entity. (iv) **Spike:** can vanilla's draw code run headless (FNA with no window, recording SpriteBatch)? Result decides how 7c-7g are checked. | `SimSnapshotSweep` extended to the new fields: 0 mismatches. Pipeline test per blend mode; validation clean. Spike result written into the plan | done (2026-12-06): spike result below; the projectile path records (9, 408, 982); 466 records nothing (DelegateMethods, outside the shim) |
| 7b | **Dust and gore.** Native pools (6,001 dust, 601 gore, as vanilla). `UpdateDust` and `UpdateGore` as ported functions run at the tick rate on the presentation side, with their light read from the light map and their collision from the tile grid. Spawns from the effect queue (every dust and gore effect kind). Extension slot on each record (§10 rule 5). Draw: `DrawDust` / gore draw as `Sprite`s, additive where vanilla is. | Dump vanilla's `UpdateDust` / `UpdateGore` on seeded dust and gore sets with fixed light, tile and wind inputs (`DUST_DUMP`, the same method as `WORLD_LIGHT_DUMP`); the port runs the same; every field of every slot per tick compared. Target: 0 differences beyond float noise, with the random stream seeded the same on both sides | after 7b, with 7c-7e (dust is in every scene) |
| 7c | **NPC frames and draw.** (i) Frame selection (`FindFrame`'s logic, index units, the `IsLoaded` gate removed from the simulation) ported into the native NPC module, because the AI reads the frame. (ii) `DrawNPCDirect`, `DrawNPCExtras` and the 7 special draws as draw-command code, with a per-type dispatch table (pre, post and instead hooks, §10). (iii) `FindFrame`'s dust and gore go through the effect queue; the `dust.velocity /= 2` read-backs become effect payload fields. | (i) Dump vanilla's `FindFrame` per tick for every NPC type over the gameplay test's runs (plan 64 trace), frame index and `frameCounter` compared: 0 differences. Also the gameplay trace: the frame-driven events must be identical. (ii) Draw commands (source rectangle, origin, colour, effects, position) for a fixture set of NPCs, dumped from vanilla with the recording shim (if 7a's spike passes) and compared | after 7c, on the NPC scenes |
| 7d | **Projectiles.** `DrawProjDirect` and the 22 `DrawProj_*` special draws, the trail history, `DrawProjWithStarryTrail`, as draw-command code with the per-type dispatch table. | Draw commands from vanilla for a fixture set of projectiles (every special case at least once), compared field by field | done (7d1-7d7, 2026-12-08: the sweep 1092 PASS, "7d7 status"); the on-screen gate after 7d, on the projectile scenes, waits for the user |
| 7e | **Player draw layers.** `PlayerDrawSet` built from the native player record (125 fields; some are client-only, e.g. the glow colours), `PlayerDrawLayers` (65 layers + head layers) as an **ordered layer list** that mods can read and insert into (§10: draw layer list exposed). | (i) The layer order equal to vanilla's (generated table, as for the 233 world tables). (ii) Draw commands per layer for fixtures: armour and dye combinations, wings, mounts, held items, hair and head variants. Depends on the player module's state (paused, `memory`); the fixtures must come from its records | after 7e, on the player scenes |
| 7f | **Backgrounds, sky, sun, moon, stars, rain.** `DrawBackground` and helpers, `DrawSurfaceBG` and helpers, `DrawStarsInBackground`, `DrawSunAndMoon`, `DrawRain`, `SkyManager` with the 14 `CustomSky` classes as a registry (§10 rule 4). Can start before 7c (it needs no entities). | Draw commands over a sweep of times and camera positions (the sweep of plan 68's 6b: 1,044 times) compared field by field; sky colours already equal (plan 68). Art: the atlas must hold the background sheets (plan 66 already streams them) | after 7f, at dawn, noon, dusk and night, in a surface and an underground view |
| 7g | **Shaders and per-frame lights.** (i) GLSL rewrite of the vanilla effects, pass by pass: `PixelShader` (64 passes: dyes, horizon clouds, water and others), `TileShader`, `ScreenShader`; the dye and screen-filter classes select them. Built with `naga` (§6.1). (ii) The per-frame lights: `AddLight` calls from projectiles, NPCs, dust, items and players, fed into the light map (plan 68's scan takes them now as fixed values). | (i) Per pass: the GPU output of the port's shader equals a reference on the same input image (a CPU reference of the ps_2_0 pass, or vanilla's effect run headless if the 7a spike passes), within a float tolerance written into the plan. (ii) The `AddLight` call list (position, colour, radius) recorded from vanilla per matched state, compared; the light map from plan 68's `light_compare`, with the lights, 0 differences beyond float noise | after 7g, per shader family (dye, screen filter, sky, tile) |

Order and flexibility:
- 7a first (plumbing, and the spike that decides how every later check runs).
- 7b next: dust and gore touch no entity type, and their check is the cleanest.
- 7c, 7d, 7e in that order: NPC, projectile, player (the player last: it has the most layers and draw-set fields).
- 7f can move before 7c (no entities needed). Its art comes from the atlas.
- 7g: the shader rewrites can start earlier, one pass at a time (tiles and walls first, since they are on every screen).
  The per-frame lights need 7b-7d, because they are emitted by their objects.

## Mod-readiness (§10)

- Draw layer list exposed (7e): one ordered list for the player, and one dispatch table per entity type (7c, 7d), with
  pre, post and instead hooks. Subsystems stay separate: entity draw, dust, backgrounds, skies, shaders each have their
  own entry point, not one function (rule 4).
- Extension slots on dust, gore, entity draw records (rule 5). No compile-time counts for dust or gore: the 6,001 and 601
  come from a registry-sized pool (rule 1).
- Skies and filters are registries (7f, 7g); shader sources are GLSL in the mod package (§10 layer 14e).
- `frame` as an index in the snapshot (7a) is what makes a mod's animation data content-sized, not pixel-sized.

## Expected engine-design differences (to announce when they happen)

1. **Dust and gore update on the presentation side.** Their spawns already play after the update (plan 63). Their motion,
   their collision and their light now run on the presentation side at the tick rate, read from the light map and the
   tile grid after the tick. A dust particle may sit one tick's movement away from vanilla's on fast-moving frames. Who
   can notice: nobody at 60 ticks per second if the update runs at the tick, which is the plan; the random draws are on
   the presentation stream, as already recorded.
2. **Shaders in GLSL.** The ps_2_0 passes ran at vanilla's precision; GLSL on Vulkan can differ in the last bits and
   in premultiplied-alpha rounding. Each pass has a tolerance; any visible difference is announced with its pass name.
3. **Lights from the frame's objects** are evaluated at the presentation's time, not during the update. Same tick, same
   values, unless the player moves between update and draw (the draw sees the snapshot of the same tick).
4. **Entity interpolation (`mix(prev, cur, alpha)`, §6.3) is not vanilla's look.** Vanilla draws each entity at its
   tick position. Interpolation would show positions one tick behind and differ at any frame rate. Recommended: `alpha = 1`
   (no interpolation) for 1.0; it is a user decision (below).

## Risks

1. **Headless draw recording (7a spike).** Vanilla's draw code needs a graphics device and loaded textures. Whether FNA
   can run it with no window (and how to get the texture sizes without the client's loader) is not measured yet. Fallback:
   the port checks the data vanilla's non-draw code computes (frames, source rectangles from the dumped texture tables,
   alpha and scale), and the draw order is checked by reading the code.
2. **`FindFrame` is the simulation, not presentation** (`PLATFORM_ARCHITECTURE.md` §6.3 says the frame code is "a pure
   function of the snapshot"; the code shows it writes the AI's frame state every tick). Its port belongs in the NPC
   module (7c), and the user's document needs that correction (the user edits it; this plan does not).
3. **Texture dependence in the simulation.** `FindFrame` reads texture heights and the `IsLoaded` flag. The index
   semantics (7a) remove the height dependence; the `IsLoaded` gate is a client-only first-frames effect. Not a player
   visible change after the first second, but it is a difference: announced if kept.
4. **Dust read-backs in simulation code.** `Main.dust[n]` read after a spawn (4,288 textual uses in 17 files; `FindFrame`
   has some) must be presentation-only or become effect payload. 7b lists each one; a missed one changes gameplay.
5. **Player draw needs fields the player record may not carry.** The player module is gated (ABIs 32–42, plans 58 and
   61), but `PlayerDrawSet` reads about 125 fields, some client-only (glow colours, dye shaders). 7e lists which come
   from the native record and which must be added to the snapshot.
6. **Shader pass count and precision.** Three effect files, 64 passes in one of them; the other two are not counted.
   The GLSL rewrite is the largest single piece of work here, and the tolerance is the risk.
7. **Blend modes and the sprite format.** Additive and other XNA blend states are missing from `trs_render`; `Sprite`
   changes touch every existing draw (world, text, UI). Regression: the world snapshots of plans 67-68 must stay equal.
8. **No live entity source on the native side until the simulation is native** (steps 10-11). The on-screen gates use
   dumps until then.
9. **Scale.** Presentation code to port, for scale: `DrawNPCDirect` 3,976 lines, `DrawProjDirect` 7,350, `PlayerDrawLayers`
   4,440, `PlayerDrawSet` 2,282, `Dust.UpdateDust` 2,075, `FindFrame` 10,776, the background block ~8,700, skies 4,211,
   shader sets ~2,300, and the three effect files. Vanilla's `GameContent/Drawing` is 15,900 lines in all.

## Decisions for the user

1. **Interpolation off (recommended).** Vanilla draws tick positions; `alpha = 1` keeps that look (§6.3's `mix` becomes
   an option). Yes or no?
2. **Headless draw recording.** Checking 7c-7g by data needs vanilla's draw code to run without a window (FNA, no
   on-screen output, no screenshots). That touches the client's code path, though it is not the on-screen comparison
   the user has reserved. Approve the spike (7a)? If not, the fallback in Risk 1 applies, and the draw checks become
   weaker.
3. **`FindFrame` is simulation.** Its frame selection moves to the native NPC module (index units); its drawing and its
   dust are presentation. The §6.3 wording in `PLATFORM_ARCHITECTURE.md` should follow (the user's document).
4. **Dust at tick rate** (recommended) rather than render rate: the dust motion matches vanilla's 60 updates per second on
   any display.
5. **A new crate `trs_present`** (proposed name) for the draw-list code, dust, gore, skies and the layer list, kept as a
   plain library so that the headless checks run without a window, as `trs_world` does for framing and lighting.
6. **Tolerance for shader passes and the perceptual metric** (`VALIDATION_RULES.md` says perceptual, with a threshold).
   The metric and its threshold are a choice; this plan proposes the threshold be set per pass family in 7g, shown to the
   user before use.

### The user's answers (2026-12-06)

1. **Interpolation: on.** Entities are drawn blended between the previous and the current tick (`mix(prev, cur,
   alpha)`, §6.3). This is a game-design decision (recorded in `VALIDATION_RULES.md`): entities show one tick behind
   their simulated position at most, smoother on high-refresh displays; the visual comparison expects it.
2. **Headless draw recording: approved** (the 7a spike; FNA with no window, nothing on screen).
3. **`FindFrame` stays presentation**, as §6.3 says: the frame is computed from the snapshot at draw time, not in the
   NPC simulation. This is a game-design decision (recorded in `VALIDATION_RULES.md`): where vanilla's AI or other
   simulation code reads `npc.frame` / `frameCounter`, the port's simulation no longer sees the drawn frame. 7c lists
   every such read and how it is handled, and each gameplay difference it causes is shown to the user.
4. **Dust and gore at tick rate** (60 updates per second).
5, 6. Not answered yet: the crate name (`trs_present` is used as a working name) and the shader thresholds (set per pass
   family in 7g, shown to the user first).

## 7a status (2026-12-06)

| Part | State | Commit |
|---|---|---|
| (i) `Sprite`: rotation, origin, flips, blend (`Alpha`, `Additive`) | done | `8fda0e4` |
| (ii) snapshot fields: `EntitySnap` additions, version bump, layout check | done (2026-12-06): snapshot version 2 (`SNAP_VERSION`, `trs_sim_snapshot_version`, checked at start-up with the sizes). Added: `frame` as the NPC's index (`frame.Y / num`, `num` = 1 on a server), `frame_x/width/height` (NPC `frame` rectangle), `frame_counter` (f64: NPC `frameCounter` is a double), `local_ai[4]`, `gfx_offset_y`, `hide`, `color` (RGBA: NPC and item `color`). Prev and cur positions were already there. No shader id: vanilla's NPC and projectile have none (the dye lives in the player record, 7e). Not added yet (7c-7e): projectile `oldPos`/`oldRot` trails, player draw info | see the 7a part (ii) commit below |
| (iii) `trs_present` skeleton: draw list, interpolation, dispatch with pre/instead/post; stand-ins behind `TRS_ENTITIES=1` | done | `c4cb94b` |
| (iv) headless draw-recording spike | **done** (2026-12-06): (1) works, (2) works, (3) works for NPC, projectile and dust draws (the projectile null was `Extra[91]`, see the spike result). Known gap: draws through `DelegateMethods` are not in the shim (projectile 466) | `1dc7ba0`, `e51c738` (rewriter mode, recorder); `1f4a938` (probe); `6305578` (the null fixed); `048d86f` (the cases, marks); result below |

**Checks (part i).** The world snapshots (`world_snapshot`, The_Dope_Base at dusk, Kingdom_of_Hoodlums at noon, the
sprite `snapshot` example) are byte-identical to a clean export of HEAD built on its own (same PNG hash). `light_compare`:
0 differences (3 areas). `sky_compare` with `SKY_ATMO=0`: 1044 times, 0 differ (without the flag: 44 differ at HEAD
too; the atmosphere flag is the state plan 68 left). `frame_compare`: 0 differences. `cargo test`: `trs_render_vk`
(incl. the new headless test for flips, a quarter turn and additive blending, validation clean), `trs_render`,
`trs_world`, `trs_client`, `trs_present` (9 unit tests) all pass. The Vulkan light test (`--test light`) passes.

**Checks (part iii).** `cargo run -p trs_client --example entities`: the stand-in box lands at the interpolated x for
alphas 0, 0.5 and 1, an invisible entity draws nothing, validation 0 and 0. The client binary is built but not run
(it opens a window; the on-screen check waits for the user's quiet machine).

**Sprite contract (for 7b-7g).** `Sprite.dst` is where the origin lands; with origin (0, 0) and rot 0 it is the top
left, as before. `origin` is in source pixels; the Vulkan side scales it by dst/src. Flips mirror the texture
coordinates and keep the geometry and its corner tints. Blend is one pipeline per mode in `trs_render_vk`; vanilla's
`NonPremultiplied` is not added yet (no caller in the 7a scope needs it; add it with the first caller).

**Checks (part ii).** `cargo test --release -p terraria_rs -p trs_client -p trs_present`: all pass (the new dump decoder
test included). `tools/build-server.sh` and `tools/build-host.sh`: errors=0. Oracle run, The_Dope_Base, 600 ticks,
`SIM_LIVE=1 SIM_EFFECTS=1 SIM_SNAPSHOT_SWEEP=1 SIM_SNAPSHOT_DUMP=<file>` plus the module flags (`reports/run-server-13049.log`):
`[SIM] layout ok ... entity=124/124`, `ticks=718 unhandled=0`, `snapshot sweep: rows 13348, mismatches 0`. The
`[PROJECTILE] ... mismatches=161` line is the same count as at `fdd31e3` (projectile census, not the snapshot; not new).
`SIM_SNAPSHOT_DUMP` writes the latest tick's snapshot (format: `terraria_rs::sim::snapshot::decode_dump`);
`TRS_SNAPSHOT_DUMP=<file>` makes the client's entity stand-ins read it (`trs_client::entities::source`): the dump of
that run decodes to 23 entities, and `cargo run -p trs_client --example entities` passes with it.
`terraria_rs` now also builds as an rlib (`crate-type = ["cdylib", "rlib"]`) so `trs_client` can read the snapshot types.

**Snapshot note for part (ii).** Current `EntitySnap` (Rust, `sim/snapshot.rs`) has no `localAI`, frame size, `hide`,
`gfxOffY`, colour or shimmer fields, and the player draw info is missing: plan 69's list above still stands for 7c-7e.

### 7a spike result (2026-12-06): (1) works, (2) works, (3) works (projectile path included)

Run with the user's approval (2026-12-06). Nothing was shown on screen: every run used `SDL_VIDEODRIVER=offscreen` with no
`DISPLAY`, one process at a time, each run under 2 minutes. Probes: `csharp/spike/headless/` (not in the game build).

1. **Headless GraphicsDevice: works** (`DeviceProbe.cs`, FNA3D on Vulkan, offscreen; `LD_LIBRARY_PATH` must name the real `lib64`).
2. **Content loader: works** (`TextureProbe.cs`): `Images/NPC_1` 32x52, `Images/Projectile_9` 22x24, `Images/Dust` 1000x120. Needs
   `Content` as the root, `MONO_IOMAP=all`, and the embedded libraries beside the exe under their assembly names.
3. **Draw recording: works** for NPC, projectile and dust draws.
   - (a) **Shim:** `tools/rewriter --mode draw-record` rewrote 336 `SpriteBatch.Draw` sites in Main's `DrawNPC*`, `DrawProj*`,
     `DrawDust`, `EntitySpriteDraw` and `DrawData.Draw` (`DataStructures/DrawData.cs`) into `DrawRecorder.Draw`, which forwards to the
     same overload. With `DRAW_RECORD` unset it only forwards.
   - (b) **The projectile null, found (`6305578`).** `DrawProjDirect` threw at IL `0x0f19b`. `tools/` has no disassembler, so the
     portable PDB's sequence points were read (`System.Reflection.Metadata`, a scratch tool outside the repo): `0x0f19b` is
     `Main.cs` line 32098, `Rectangle value34 = value33.Frame();`, where `value33 = TextureAssets.Extra[91].Value`. The probe never
     loaded `TextureAssets.Extra` (vanilla's `AssetInitializer` loads `Images\Extra_0..ExtrasID.Count-1`), so the texture was null.
     Not a bug in vanilla's draw code. Fixed in the probe: it loads the `Extra` textures with vanilla's names, and calls
     `Initialize_TileAndNPCData1` (the `projFrames` and `tileGlowMask` fills) by reflection.
   - (c) **Cases (`048d86f`).** Each case is drawn in its own Begin/End, preceded by a mark line. Setup in the probe (not vanilla's
     draw code): NPC at `(6400 + 96 i, 4800)`, projectile at `(6400 + 96 i, 4900)`, the window of air, `Lighting.Initialize()`
     with no lights, the dust from `Dust.NewDust` with a seeded `UnifiedRandom`. Results:

| Case | Draw path | Needs (what the probe sets) | Records | Result |
|---|---|---|---|---|
| NPC 1 (blue slime) | `DrawNPCDirect` | its texture | 2 | works |
| NPC 2 (Demon Eye, multi-frame) | `DrawNPCDirect` | `FindFrame()` on the seed (frame 0 of 2: `src` `[0,0,38,24]` of `38x48`) | 1 | works |
| NPC 668 (Deerclops) | `DrawNPCDirect_Deerclops` (special) | nothing beyond its texture | 1 | works (one draw in this state) |
| NPC 677 (Faeling) | `DrawNPCDirect_Faeling` (special) | nothing beyond its texture | 22 | works; the positions come out far off screen (`dst` near `(-6009, -4466)`), not investigated: treat as a state fixture, not a picture |
| Projectile 9 | `EntitySpriteDraw` via `DrawProjDirect` (type 9 branch) | `Extra` textures (`Extra_91`), `projFrames` (`Initialize_TileAndNPCData1`) | 6 | works |
| Projectile 408 (MiniSharkron, trail) | `EntitySpriteDraw` via `DrawProjDirect` (oldPos trail) | `oldPos` filled (a straight trail in the seed) | 5 | works |
| Projectile 982 (Excalibur, special) | `DrawProj_Excalibur` | swing state: `ai[1]` (length) and `localAI[0]` (time); with 0/0 the geometry is NaN | 60 | works (no NaN with the seeded state) |
| Projectile 466 (CultistBossLightningOrbArc, trail) | `DrawProjDirect` branch, drawn through `DelegateMethods` and `Utils` | n/a | 0 | **not recorded**: the draw calls are outside the shim's scope |

   - (d) **Determinism:** two runs of the full probe give identical records (`cmp` equal: `record-f`, `record-g`, run with the
     seeded Excalibur state; same for `record-d`/`record-e` before it).
   - (e) **Server setup, not used:** `Initialize_AlmostEverything` fails in `BestiaryDatabaseNPCsPopulator.AddTownNPCs_Manual`
     (a missing dictionary key). The probe keeps the piecewise setup.

**Record format** (`DRAW_RECORD=<path>`, JSON lines; `DrawRecorder.cs`). Two kinds of line:
- a mark, `{"mark":"<case>"}` (`npc 2`, `proj 408`, ...), written by `DrawRecorder.Mark` before the case's draws; marks take no seq;
- a draw, one per `SpriteBatch.Draw` call in call order: `seq`, `caller` (the method that holds the `Draw` call: for projectile
  and most entity draws `EntitySpriteDraw`, for NPC special draws the `DrawNPCDirect_*` method; the case's entity comes from the
  mark), `shape` (`pos+src+rot+origin+fscale` for the float-scale overload, `pos+src+rot+origin+vscale` for the Vector2-scale one,
  `dstrect+src+rot+origin` for the rectangle destination), `tex` (asset name, e.g. `Images/NPC_1`), `tex_size`, `src` (or null), `dst`
  (position, or the rectangle `[x,y,w,h]`), `rot`, `origin`, `scale` (`[sx,sy]`), `color` `[r,g,b,a]`, `fx` (SpriteEffects int),
  `depth`. Sample (projectile 9, the glow `Extra_91`, the first of its six):

```
{"seq":27,"caller":"EntitySpriteDraw","shape":"pos+src+rot+origin+vscale","tex":"Images/Extra_91","tex_size":[34,90],"src":[0,0,34,90],"dst":[409.5,409.5],"rot":1.57079637,"origin":[17,10],"scale":[0.9,0.9],"color":[40,4,57,57],"fx":0,"depth":0}
```

**Exact setup steps** (what the spike runs):
1. `tools/build-draw-probe.sh` writes `reports/draw-probe/Terraria.exe` and `.pdb` (gitignored).
2. Scratch run folder (`<scratchpad>/probe7a`, never the game's runtime): a real copy of `Terraria.exe`, `Terraria.pdb` and
   `Terraria.bin.x86_64` (copies, not symlinks: the launcher resolves the assembly folder from a symlinked binary, which is how the
   first attempt ran the normal client); symlinks to `runtime/` and to the reference's `work/embedded` libraries (as in the first
   run folder); a `lib64` link to `runtime/lib64`.
3. Run, from the run folder, one process at a time, killed by PID if needed:
   `env -u DISPLAY SDL_VIDEODRIVER=offscreen MONO_IOMAP=all LD_LIBRARY_PATH=<run>/lib64 XDG_DATA_HOME=<run>/xdg/data XDG_CONFIG_HOME=<run>/xdg/config XDG_CACHE_HOME=<run>/xdg/cache DRAW_RECORD=<run>/record.jsonl timeout 150 ./Terraria.bin.x86_64 Terraria.exe`
   The probe sets `Program.SavePath` to `<run>/save` before the game object exists; the XDG variables keep the run out of
   `~/.local/share/Terraria` and `~/.cache`. Expected output: `[draw-probe] done` and no `draw failed` line (case 466 records
   nothing but does not fail).
4. Repeat with `record-2.jsonl`, `cmp` must be equal.

**What 7c-7g get from this.** NPC and projectile draw lists for the cases above can be compared against the record now, under
the same lighting stub on both sides (no lights, no world). Cases not in the table (other NPC types, other projectiles, the player
dye draws, `DelegateMethods` draws) use the fallback below: the data vanilla's non-draw code computes plus the draw order read
from the code (Risk 1). Adding a case is a `npcTypes`/`projTypes` entry plus its needs; adding `DelegateMethods` to the shim is a
rewriter change (it is the one known gap).

**Fallback (7c-7g), in force only for what the probe does not reach** (see the list above).

## Handoff (2026-12-06, after 7a part v)

- **Done in 7a:** part (i) `8fda0e4` (Sprite fields and blend), part (ii) `c34bbc5` (snapshot v2 drawing fields, the
  `SIM_SNAPSHOT_DUMP` dump, `TRS_SNAPSHOT_DUMP`), part (iii) `c4cb94b` (`trs_present`, stand-ins behind `TRS_ENTITIES=1`), spike
  questions (1), (2) and (3) (`d3ae4a6`, `1dc7ba0`, `e51c738`, `1f4a938`, then this part: the null fixed `6305578`, the cases and
  the record marks `048d86f`). The spike result above says what works and what each case needs.
- **7a is done.** The projectile path records (9, 408, 982) and is deterministic. One known gap goes to 7c-7e: projectile 466's draws
  go through `DelegateMethods` and `Utils`, which the shim does not rewrite, so it records nothing. Fix it when a 7c-7e check needs
  those draws (a rewriter change to the `DelegateMethods` draw helpers, or the fallback for that projectile).
- **Not done in 7a (for 7c-7e, not blockers for 7b):** projectile `oldPos`/`oldRot` in the snapshot (trails), the player draw info
  (`PlayerDrawSet`, 7e), `NonPremultiplied` blend (added with its first caller).
- **Oracle smoke:** the server was not touched (the probe and the recorder are client-side), so no oracle run was needed.
  `tools/build-host.sh` errors=0 after `DrawRecorder.Mark`. `tools/build-server.sh` not run (server not touched). No Rust crate
  was touched (no `cargo test` needed).
- **Checks to rerun after any change to `Sprite`, the Vulkan path or `trs_present`:** `cargo test --release -p
  trs_render_vk -p trs_render -p trs_present -p trs_client -p trs_world`; the world snapshots and the plan 68 checks
  (`light_compare` 0 differences, `sky_compare` with `SKY_ATMO=0`, `trs_render_vk --test light`) and plan 67's
  `frame_compare` (0 differences). Their commands are in plans 67 and 68.
- **Rules that held:** no window was opened (offscreen only). One process at a time. Every probe run used a scratch run folder
  with a copy of the binary and the XDG variables pointing into the run folder; the real saves and the sandbox were not touched.
  The first attempt (before the spike result) ran the normal client; its save folder was checked afterwards (none changed).
- **Decisions for the user:** none open for 7a. Open for later steps: whether 7c-7e may use the draw record as the gate for the
  cases in the table (the record is vanilla's own draw calls under the lighting stub, so it is one; the stub must be the same
  on both sides).

## 7b status (2026-12-06): read-back audit done; the port, data check, draw and client are not started

**Done:** part 5 (the dust read-back audit, plan 69 Risk 4), by reading the vanilla source (`pristine/Terraria`, read only).
No code was changed for 7b and no Rust crate was touched, so no smoke test or oracle run was needed for this commit.

**State of dust and gore today.** The C# host (`host/Terraria/Dust.cs`, `Gore.cs`) still runs vanilla's `NewDust`,
`UpdateDust` (`Main.cs` 18,254, in the update) and `Gore.Update` on `Main.dust` / `Main.gore`. Inline spawns in the NPC,
projectile, player and item code are not yet routed through the effect queue. Only the effects that are already deferred
(plan 63) spawn dust on the presentation side. So 7b's port moves the spawns and the update, not just the draw.

**Read-back audit (`Main.dust[...]` in vanilla: 4,289 textual uses in 18 files).** Counted with a regex over the
simulation files (`NPC.cs`, `Projectile.cs`, `Player.cs`, `WorldItem.cs`, `Mount.cs`, `WorldGen.cs`, `DelegateMethods.cs`,
`Main.cs`): the field reads, by kind. Not every site was read by hand. The classification below rests on the sampled
sites and on the field-level grep; the site-by-site pass is still to do with the port.

| Kind | Where (examples) | Class | Handling for 7b |
|---|---|---|---|
| Spawn tweaks right after `NewDust` (`dust.noGravity = true`, `scale`, `fadeIn`, `shader`, `customData`) | almost all sites in `NPC.cs`, `Projectile.cs`, `Player.cs`, `WorldItem.cs`, `WorldGen.cs` | presentation-only | becomes the effect payload (the spawn record carries these fields) |
| Read-modify-write of dust fields (`velocity.X = velocity.X * 0.2f`, `position += velocity`, `velocity *= ...`, `velocity /= scale`) | `Player.cs` 20376-20420, `TileDrawing.cs` 6876, `ParticleOrchestrator.cs` 828-837 | presentation-only | move into the spawn's payload or the presentation update |
| Read of a dust field that decides a dust-only branch (`if (Main.dust[n].scale > 1f) noGravity = true`) | `NPC.cs` 20935, 21012; `WorldItem.cs` 1232; `Projectile.cs` 26260 (`noGravity`) | presentation-only | the branch runs in the presentation spawn with the same inputs (the spawn's scale is in the payload) |
| Copy of a freshly spawned dust's random velocity, then written back to that dust | `Projectile.cs` 35232-35262 (`vector137`), 78170-78190, 78282-78550 | presentation-only (the value only feeds dust state) | the random draw moves to the presentation stream (announced); the copy becomes the payload's velocity |
| Read of a dust position to pick a tile, then a dust flag | `Projectile.cs` 43646 (`WorldGen.SolidTile` then `noLight`) | presentation-only (writes only `noLight`) | runs in the presentation spawn; reads the tile grid after the tick |
| Dust `customData` read at update (`Player` / `Projectile` `position - oldPosition`) | `Dust.cs` 511-520, 573-580, 592-594, 632-640 | presentation-only (reads entity state, writes dust position; `customData = null` clears dust only) | the presentation update reads the entity snapshot (`EntitySnap` already has `position` and `old` position) |
| Dummy index 6000 (pool full, gamemenu, `netMode 2`) | every `NewDust` caller | presentation-only | the effect queue drops the spawn when the pool is full, as vanilla does |

**Gameplay findings: none.** No sampled site writes to an NPC, projectile, player, item or tile from a dust value, and no
code reads `dust.active` (grep: 0). The `Dust.cs` and `Gore.cs` updates write gameplay state only through `customData`
reads (read-only on the entity). Gore reads `Main.tile` (29 reads) and `Main.player` (write-free) for its collision:
presentation-side reads of the tile grid after the tick.

**The one sim-side effect that does change: random draws.** `NewDust` draws `Main.rand` 3-8 times per spawn (the
pool-density rolls, the offsets, the velocity, the frame, the scale). Once the spawns move to the presentation stream, the
simulation's random sequence changes. That is already announced for the presentation effects (VALIDATION_RULES.md,
2026-12-03), and this step adds no new row for it. The random draws in the update (`UpdateDust` has 51 `Main.rand`
reads) also move to the presentation stream, under the same entry.

**What remains for 7b (in order; each part gets its own commit):**
1. Port `NewDust` / `NewDustPerfect` / `NewDustDirect` / `CloneDust` and the per-type spawn tweaks (the lists at
   `Dust.cs` 75-258) into `trs_present`; port `UpdateDust` (`Dust.cs` 423-~2,496, type by type; `Lighting` 96 reads,
   `Collision` 13, `Main.player` 7) and `Gore.NewGore` / `Gore.Update` (`Gore.cs` 313-1,156); pools sized from the
   registry (6,001 / 601 as the vanilla default). Extension slot on each record. Spawns from `sim/effect.rs` (every dust and
   gore kind the 1d-1f effects use: the `Dust.NewDust*` and `Gore.NewGore*` call sites in NPC, Projectile, Player, Mount,
   WorldItem, WorldGen, DelegateMethods, ParticleOrchestrator).
2. Headless data check: the 7a probe (`csharp/spike/headless/`, `tools/build-draw-probe.sh`) gets a dust-update mode
   (`DUST_DUMP`, the same method as `WORLD_LIGHT_DUMP`): seeded sets of several types (noGravity, noLight, the switch
   types), a few gores, N ticks, fixed light, tile and wind inputs; dump position, velocity, scale, alpha and active per
   tick; the port fed the same seed and state; compare. Expect exact equality for the integer and the single-precision
   steps; if a tolerance is needed, state it and why.
3. Draw: `Main.DrawDust` (`Main.cs` 39,679-39,897) and the gore draw as `Sprite`s; compare with the 7a record (the
   `Images/Dust` draws of the seeded set, same lighting stub).
4. Client: `TRS_DUST=1` draws the pools; checked by headless frame readback only.
5. Also before part 1: the effect queue must carry the dust/gore spawn payload (fields that are read after spawn: noGravity,
   scale, fadeIn, alpha, color, shader, customData, velocity, position, frame, noLight, firstFrame) and the dummy-index rule.

**Not in 7b (for later):** `FindFrame`'s dust and gore (7c), the projectile draw's dust (7d), the light from dust
(`Lighting.AddLight` inside `UpdateDust`: 94 `AddLight` calls in `Dust.cs`, which feed the light map; these are read by
plan 68's scan as fixed values, and move with 7g).

## 7b part 1 status (2026-12-06): NewDust and the collision helper ported; UpdateDust, the data check and the draw are not

**Done (commits `ab7cfb8`, `e4ffc38`, in `rust/crates/trs_present/src/dust.rs`; `cargo test -p trs_present`: 15 passed):**
- `Dust` record: every field vanilla uses (`kind` for `type`, `shader` as `Option<u32>`, `custom_data` as `CustomData`),
  plus the extension slot `DustExt` (rule 5, four `i64`, never read by vanilla logic, copied by clone is not yet written).
- `DustPool::new(capacity)`: `capacity` usable slots plus the dummy at `capacity` (6,000 + dummy); the capacity is a
  parameter from the registry (rule 1), not a constant.
- `DustWorld` trait (tiles, `Lighting.GetColor`, `WetCollision`, `Main.player` / `projectile` / `npc` reads, the two
  `AddLight` forms) and `DustEnv` (the scalar `Main` state). The random draws come from `trs_world::rng::UnifiedRandom`
  (the same algorithm as vanilla's, `Next(max)`/`Next(min, max)` as `next_max`/`next_range`).
- `new_dust` (vanilla `NewDust`, `Dust.cs` 75-258): pool-density rolls, offsets, velocity, frame, scale, the per-type
  spawn tweaks (including type 34's `WetCollision` deactivation, through the world).
- `solid_collision` (vanilla `Collision.SolidCollision`, `Collision.cs` 2713): the three-argument overload, with the
  half-brick rule. Two tests (full block, half block).

**Not done, in this order (the rest of 7b part 1):**
1. `UpdateDust` (`Dust.cs` 423-~2,496): the head (`dCount`, the `scale > 10` kill, the child-safety block, the 299-305 and
   35 cases, `position += velocity`), then the type blocks in vanilla's order. Read so far (by hand, not yet ported):
   lines 423-1200 (types 258, 309, 325, 86-92, 286, 262, 240, 329, 259/6/158/135, 263/264, 230, 154/218, 172, 182, 261,
   254, 255, 211, 284, 213/260, 157, 206, 163, 205, 170, 156, 234, 175, 174, 235, the "gravity" group 228/279/229/6/242/
   135/127/187/75/169/29/59-65/158/293-298/302/307/310 with their lights, 306, 269, 159, 164, 173 ...). Lines 1200-~2,380
   (types from 173 on, and the generic movement at ~1904) and the tail (~2,380-2,496: the `dCount` banding and the
   fade-out rules) are not read in detail yet.
2. `CloneDust` and `QuickDust` / `QuickDustSmall` / `QuickDustLine` (`Dust.cs` 260-404): small; not written.
3. The ChildSafety path (`Dust.cs` 191-212 and in `UpdateDust`): off in vanilla by default (`ChildSafety.Disabled = true`);
   `new_dust` asserts it is off until the path is ported.
4. `DUST_DUMP` in the 7a probe (`csharp/spike/headless`, `tools/build-draw-probe.sh`): not built. Needs: a tile fixture
   (dirt blocks; the Rust `solid_collision` mirrors vanilla's three-argument overload), a light fixture (`GetColor`
   constant; `AddLight` writes do not change what `GetColor` returns within one update, but the probe cannot record
   the `AddLight` calls, so their arguments are not compared by this check), and the seeded `Main.rand`.
5. The draw (`Main.DrawDust`, `Main.cs` 39,679-39,897) and the client switch (`TRS_DUST=1`): not started.

**Numbers:** none yet. No data check has run, so no mismatch counts exist for any type. The only checks are the unit
tests above (they test the port against the C# logic by reading, not against vanilla output).

**Checks:** `cargo test -p trs_present`: 15 passed. No C# changed; `tools/build-host.sh` and the probe were not run (the
probe is unchanged). No oracle run, no smoke run.

**Handoff:** resume at 1 above: read `Dust.cs` 1200-2,496 in blocks, port each block into `dust.rs` with its own test,
commit per block. The `UpdateDust` port needs `CustomData::Npc` and `NpcView` (already in the trait), `wet_collision`
(in the trait; the implementation for the native world does not exist yet), and `Sandstorm.ShowSandstormVisuals` (a
`DustEnv` input, not yet used). Then 2-4.

### 7b part 1 status, update (2026-12-06, after `ff433b0`): UpdateDust partly ported

- **Done since the status above:** `UpdateDust` head and the type blocks 258, 309, 325, 86-92/286, 262, 240, 329,
  259/6/158/135, 263/264, 230, 154/218 and 172 (`Dust.cs` 423-684), in vanilla's order, with 8 block tests
  (`update_dust_blocks_partial`, `cargo test -p trs_present`: 23 passed). Commit `ff433b0`.
- **Resume point:** `Dust.cs` line 685 (the type block `if (dust.type == 182)`), then the rest of the type blocks to
  about 1,904 (generic movement), then the tail to about 2,496. The `i >= maxDustToDraw` branch and the dCount tail
  (~2,380-2,496) are not read yet. `update_dust_blocks_partial` is `#[cfg_attr(not(test), allow(dead_code))]`: no
  public `update_dust` exists yet, and nothing calls the dust update.
- **Not done:** `CloneDust`, `QuickDust*` (Dust.cs 260-404); `DUST_DUMP` and the data check (no numbers yet); the
  draw and `TRS_DUST=1`.
- **WetCollision:** the `DustWorld::wet_collision` implementation for the native world is not written yet; the block
  for type 34 in `new_dust` already calls it through the trait.
- **Checks:** `cargo test -p trs_present`: 23 passed. No C# changed; no smoke or oracle run (nothing in the game calls
  the new code).

### 7b data check (2026-12-06): the port's NewDust and UpdateDust equal vanilla's on the dust fixture

**Done:** the data check of the dust port against vanilla, headless (`DUST_DUMP`, the same probe as 7a). Its numbers:

| Run (env) | maxDustToDraw | dCount at start | NewDust calls (types) | Ticks | Slot-ticks compared | Mismatches (port) |
|---|---|---|---|---|---|---|
| a (default) | 6000 | 0 | 664 (332 types) | 120 | 79,440 | **0** spawn, **0** update |
| b (`DUST_MAX=300`) | 300 | 0 | 664 (332) | 120 | 40,440 | **0** spawn, **0** update |
| c (`DUST_MAX=300 DUST_DCOUNT=0.7`) | 300 | 0.7 | 664 (332) | 120 | 40,440 | **0** spawn, **0** update |

- **Mismatches before and after fixes:** no port code changed (`dust.rs` untouched); the port had 0 mismatches on its first
  real run of each scenario. The first runs of scenario b reported 511 spawn and 43,916 update mismatches, all from the probe's
  own setup: the spawn phase set `maxDustToDraw = 6000` while the update read `DUST_MAX`, so vanilla skipped the threshold
  draw that the port took at slot 151. The probe is fixed (`maxDustToDraw = maxDraw`); the harness, not the port, was wrong.
- **Checker sanity:** one planted alpha difference (tick 5, slot 0) is reported as `tick 5 slot 0 ... alpha: vanilla 1 port 0`.
- **Exact comparison:** every float is compared by its IEEE bits (`dust_check.rs`, `f32::to_bits`), so the target is exact and
  no tolerance is used. The spawn path compares the return index and the slot after each call (before the post-spawn tweaks),
  with the same seed (20261206); the update compares every listed slot, the statics (dCount, lavaBubbles, snowDust,
  sandstormCount) and the active count after each tick, with seed 20261207, and requires every unlisted slot to be inactive.
- **Types covered:** all 332 (`DustID.Count`) in the spawn path; 331 of 332 have live dust in scenario a (type 34 is spawned
  and dies before any tick is dumped); 214 in b and c (the 300-slot cap switches the rest off, as vanilla does).
- **What the fixture exercises:** the tile window (dirt floor, ledge, half brick, slope, water, lava, honey and shimmer pools,
  sand; tile flags are vanilla's own values); the player's position, velocity and wet flag; the light (see gaps);
  the post-spawn tweaks (noGravity, noLight, noLightEmittance, fullBright, fadeIn 0.5 on some slots); type 235 with fadeIn 1,
  which runs the `Vector2.Normalize` path of Dust.cs 2155-2168 with `Main.player[0].Center`.
- **Open differences from the update 5 list, resolved by data:**
  - `Vector2.Normalize` (type 235): the XNA-form normalize in the port gives vanilla's bits for every type 235 slot-tick with
    `fadeIn` in (0, 100) (120 per run), so the form is right for these values; the port's form stays.
  - honey and shimmer statics: dust does not read `Collision.honey` or `Collision.shimmer` (the only readers are `Player.cs`
    and `WorldItem.cs`), so nothing is to port here.
  - `dCount`: vanilla resets it at each pass's end (its `num` is never incremented), so the per-pass branches (`dCount` 0.5-0.9)
    are reached only from a start value. Scenario c covers that; the port matches.

**Probe and check (how to run):** `csharp/spike/headless/DrawRecordProbe.cs` (`ProbeDust`, entered when `DUST_DUMP=<dir>` is set)
writes `fixture.jsonl`, `spawn.jsonl` and `update.jsonl` (JSON lines; env `DUST_MAX`, `DUST_TICKS`, `DUST_DCOUNT` optional).
Build `tools/build-draw-probe.sh`; run in the 7a scratch run folder (the 7a steps, with `DUST_DUMP=<dir>` added and the same
XDG and `SDL_VIDEODRIVER=offscreen` settings). Check: `cd rust && cargo run -p trs_present --example dust_check -- <dir>`.
Run 2026-12-06: no run touched `~/.local/share/Terraria` or `~/.cache/ref-sandbox-1` (the XDG variables point into the run folder).

**Gaps that remain (not in this check, each with its plan step):**
1. **Light is one colour in every run.** `Lighting.GetColor` returns `Color.White` on the menu flag (vanilla's own path); the
   port's `light_color` is the constant white. Dark and partly lit light branches are not covered. Next: a light grid from
   vanilla's engine (a per-tile dump) for a run with the menu flag off, or the native world adapter's light.
2. **`customData` is always null.** Types that read a Player, NPC, Projectile, Vector2, Color or float (e.g. 228, 229, 279
   follow an NPC or player; 325; 226) are not covered. Next: a second fixture with entities set up and `customData` on the
   dust (the port's `CustomData` variants).
3. **Draw-time colour and the spawn helper are not ported:** `Dust.GetAlpha` and `GetColor` (Dust.cs 2497-2800, which read
   `Main.mouseTextColor`, `Main.dayTime` and the disco values) belong to the draw (7b draw part); `Dust.dustWater()` (reads
   `Main.waterStyle`) is used by `Rain.cs`, `WorldItem.cs` and `DelegateMethods.cs`, so it goes with those callers.
4. **Not covered by the fixture:** `ChildSafety` (off by default, the port refuses it), `Main.NoPooling`, a second player
   (`Main.player[1..]` stays null in the probe), projectiles and NPCs as dust sources.
5. **Native adapter:** the world (`DustWorld` over the native tile grid and light map), `Dust` in the snapshot and the effect
   queue are not written yet. This check runs the port on test values, not on the client's world.

### 7b gore (2026-12-06): NewGore and the cloud, spark and water helpers ported; Update, the probe and the check not started

**Done (`rust/crates/trs_present/src/gore.rs`, `b62d9c2` and `1cf397b`):**
- The `Gore` record (`GoreFrame` = `SpriteFrame`, with its padding of 2), `GoreExt` (rule 5), `GorePool` sized by a
  parameter (600 usable + the dummy at 600, rule 1), `GoreEnv` (`goreTime`, server, paused, generating, ChildSafety
  refused as in dust).
- `GoreWorld` is a separate trait, not an extension of `DustWorld`: the gore reads are tiles, `AddLight(i, j, r, g, b)`,
  the gore texture sizes (`TextureAssets.Gore[type]`) and `Main.WindForVisuals`. Dust's entity reads (players,
  projectiles, NPCs) are not needed by gore, so they stay out. Both traits share `TileFlags` and `Vec2`/`Color` from
  `dust.rs`.
- `new_gore` (Gore.cs 1360-1580, every branch of the type table: the sticky and timer cases, drips, 16/17, 375-377,
  570-572, 1201/1208, 1217/1218, 1225, SpecialAI 1-7, 411-430, 907-909), `new_gore_perfect`, `new_gore_direct`,
  `get_alpha` (1380-1460), `deactivate_if_outside_of_world`, `width`/`height`.
- The tables `special_ai`, `disappear_speed`, `is_drip` (GoreID.cs 5-15), `solid_tile` (WorldGen.cs 70732).
- `update_ambient_floor_cloud`, `update_ambient_airborne_cloud`, `update_fog_machine_cloud`,
  `update_lightning_bunny_sparks`, `chum_floating_chunk_get_water_line` (Gore.cs 111-295).
- `UnifiedRandom::next_double` and `next_float` (`trs_world/src/rng.rs`; `Utils.NextFloat` is `(float)NextDouble`).
- Tests: 26 gore unit tests (spawn refusals draw nothing, first free slot, full pool, every spawn branch's range, the
  texture-dependent branches with and without a texture, the clouds and sparks, water line, GetAlpha, tables). `cargo test
  -p trs_present`: 87 pass. Clippy: no warnings in gore.rs. `build-draw-probe.sh` and `build-host.sh`: errors=0.

**Not done (remaining, in order):**
1. `Gore.Update()` (Gore.cs 313-1156): the per-type blocks, the sticky and drip logic, the light and liquid reads. Not
   started. The helpers it calls (`UpdateAmbient*`, `UpdateLightningBunnySparks`, `DeactivateIfOutsideOfWorld`) are ported.
2. `Gore_UpdateLeaf` (Gore.cs 1158-1284) and `Gore_UpdateSail` (1285-1346). Not started.
3. Gore.cs `Update` also needs `GoreID.Sets.DisappearSpeedAlpha` (not transcribed yet; add it with its first caller).
4. Probe `GORE_DUMP` (in `csharp/spike/headless/DrawRecordProbe.cs`, same fixture as `DUST_DUMP`, plus a NewGore spawn
   set and vanilla's `Main.UpdateGores` per tick) and `examples/gore_check.rs`: not started.
5. Commit note: block 1 (`b62d9c2`) was committed without the attribution trailer; block 2 (`1cf397b`) has it.

### 7b part 1 status, update 5 (2026-12-06, after `3311718`): UpdateDust complete, `update_dust` written

- **Done:** `Dust.cs` 1904-2496 (the 308/33 group, the 35/152/67/92/185/107/34 chain, 68, 70, the 41/44 chain, 322,
  the spin, the `fadeIn` block with 235's pull, the 130-272 chain and its `noGravity` tail, the screen kill and the
  dCount threshold steps) in `update_dust_blocks_308_to_70`, `update_dust_blocks_41_to_fade`,
  `update_dust_blocks_130_to_272` and `update_dust_tail` (commit `3d3045e`). The public per-pass
  `update_dust(pool, env, world, rng)` (`Dust.cs` 423-2496): `Main.netMode == 2` returns, `begin_update`, the slot loop
  (inactive skipped and `dCount` counted below `maxDustToDraw`; the slots at or above it switched off; the dummy slot
  never visited), then the `dCount` tail. `update_dust_slot` runs one slot. Tests: 62 at this commit.
- **Items 3 and 4 (commits `e092087`, `3311718`):** `clone_dust` (index form; returns `source` when
  `dust_index == maxDustToDraw`, fills the dummy slot when full; copies vanilla's fields and `DustExt`), `quick_dust`
  (type 267), `quick_dust_tile` (`ToWorldCoordinates`), `quick_dust_small` (with the floor), `quick_dust_line`
  (`Vector2.Lerp`, float-accumulated `t`). `wet_collision_on_tiles`: a faithful port of `Collision.WetCollision`
  (`Collision.cs` 1575), now the default `DustWorld::wet_collision`. It is **ported, not shared**:
  `trs_present` does not depend on `terraria_rs`, so `terraria_rs::tile_grid::wet_collision` was not reused.
  `TileFlags` gained `slope` and `liquid`. Tests: `cargo test -p trs_present`: 70 passed.
- **Resume point:** none for UpdateDust. The next open item is the client caller of `update_dust` (the native world
  adapter that implements `DustWorld`, which does not exist yet: the only implementers are test worlds), then the
  smoke test. Nothing calls the new code yet.
- **Differences from vanilla (to check, not yet gated):**
  - `Vector2.Normalize` (used by type 235's pull) is written in the XNA form, `1f / sqrt(...)` then multiply per
    component. Vanilla's FNA source is not in the repo; the form is from XNA 4 and needs a check against FNA.
  - `WetCollision`'s honey and shimmer statics are not tracked (dust only reads the bool).
  - `CloneDust(Dust rf)` for a detached `Dust` object is not ported (only the pool-index form).
  - `DustExt` is copied by `clone_dust` (a design choice: the mod slot, per rule 5; vanilla has no such field).
  - `ChildSafety` stays off (vanilla's default); `update_dust` and `new_dust` panic if it is on.
  - `num` in vanilla's `UpdateDust` is never incremented, so `dCount` is 0 after every pass (ported as is).
  - No C# changed; no smoke or oracle run.

### 7b part 1 status, update 4 (2026-12-06, after `29dac19`): UpdateDust ported to `Dust.cs` 1903

- **Done since update 3:** the type blocks 43, 15/57/58/274/292, 204, 110-114, 311-313 (`f495d11`, Dust.cs 1472-1636);
  66, 267, 20/21/231, 27/45, 55/56/73/74 (`4643cb0`, 1636-1790); 71/72, 76, 270, 271, 268, the chain's final gravity
  `else if`, and the 5/273 `if` (`64fdf82`, 1805-1903). Tests: `cargo test -p trs_present`: 51 passed.
- **Chain structure (checked against vanilla):** `if (dust.type == 235)` (line 883) starts the chain that holds the
  gravity group, 306, 269, 159 ... 268 and the final `else if (!dust.noGravity && type != 41/44/309)`. The types
  258-174 before it are independent `if`s, so a dust of those types with gravity also gets the final `velocity.Y += 0.1`
  (type 230 and type 300 in the tests). `in_chain_from_235` lists the types that have a branch in that chain, so the
  final `else if` does not run for them.
- **Sandstorm and head counters:** vanilla's head (`Dust.cs` 432-433) resets `lavaBubbles`, `Main.snowDust` and
  `SandStormCount` and reads `flag = Sandstorm.ShowSandstormVisuals()` once per pass. The flag is
  `DustEnv::sandstorm_visuals` (type 268 reads it, with its SandStormCount++). `begin_update` resets the three counters;
  no pass calls it yet (the per-pass `update_dust` is not written).
- **Resume point:** `Dust.cs` line 1904 (`if (dust.type == 308 || dust.type == 33 || ...)`, the group that calls
  `SolidCollision` and `WetCollision` for the sand/grass/dust bits), then the tail to ~2,496 (the rest of the per-dust
  block, the `i >= maxDustToDraw` branch and the dCount tail). `update_dust_blocks_partial` still runs the blocks
  up to 1903 only.
- **Known differences and gaps:** unchanged from update 3 (`cs_sign` for NaN; `ChildSafety` off). No C# changed; no
  smoke or oracle run (nothing in the game calls the new code).

### 7b part 1 status, update 3 (2026-12-06, after `2cbaf3b`): UpdateDust ported to `Dust.cs` 1471

- **Refactor (`510f3f9`):** the per-dust update takes `(pool, i, env, world, rng)`. `update_dust_blocks_partial` runs
  `update_dust_blocks_to_269` (the head and 258-269, on `pool.dust[i]` and `pool.statics`) and then
  `update_dust_blocks_from_159`. Block tests go through a one-slot pool (`run_block`). No behaviour change.
- **Done since update 2:** 159, 164, 173, 304, 184, 160/162 (`e30d1a8`, Dust.cs 1139-1304); 168, 139-143, the 326 group
  (31 with its float and NPC branches, 303), 32, 244-247 (`2cbaf3b`, Dust.cs 1304-1471). Spawns (`spawn_child`) go
  through `new_dust` with the pool; after a spawn the block reads `pool.dust[i]` again, so a spawn into the dust's own
  slot is seen as vanilla's `Main.dust[i]` alias shows it. `NpcView` gained `old_position` (`npc.oldPosition`, which
  type 31 reads; `old_position_1` is `oldPos[1]`, used by 229/228/279). `cargo test -p trs_present`: 37 passed.
- **Resume point:** `Dust.cs` line 1472 (`else if (dust.type == 43)`), then 15/57/58/274/292, 204, and on to ~1903.
- **Known differences and gaps:** `cs_sign` (type 269) returns 0 for NaN where `Math.Sign` throws (no test depends on
  it). The 160/162 spawn and the 164/159/173 spawns read the dust's scale after `NewDust`, as vanilla does. The
  `ChildSafety` path is still off (the default), so its block is not run. No C# changed; no smoke or oracle run.

### 7b part 1 status, update 2 (2026-12-06, after `28dc26a`): UpdateDust ported to `Dust.cs` 1138

- **Done since update 1:** the type blocks 182, 261, 254, 255, 211, 284, 213/260, 157, 206, 163, 205, 170, 156, 234,
  175, 174, the 235 draws (two `Next(-100, 101)` from the injected `rng`, the vector unused), the gravity group (228,
  279, 229, 6, 242, 135, 127, 187, 75, 169, 29, 59-65, 158, 293-298, 302, 307, 310: velocity, customData follow, lights),
  306 and 269 (`Dust.cs` 685-1138), in vanilla's `if / else if` order, in `update_dust_blocks_182_to_269`. Commit
  `28dc26a`. `cargo test -p trs_present`: 29 passed (7 new block tests).
- **Resume point:** `Dust.cs` line 1139 (`else if (dust.type == 159)`, the gravity-off branch with `Main.rand.Next(2)`,
  `Main.rand.Next(5)` and `NewDust` inside it). The `else if` chain that began at the 235 block continues there.
- **Blocker for 159 onward:** types 159, 164, 173 and the 160/162 branch call `NewDust` (or write `Main.dust[n]` after
  it). `update_dust_blocks_partial` takes one `&mut Dust`, so it cannot spawn. Vanilla's spawn takes the first free
  pool slot, which can be a slot the same loop updates later, so the spawn must happen in place, not be deferred. The
  next increment must first change the per-dust update to take the pool and the index (`&mut DustPool`, the dust's
  index, `DustEnv`, `&mut impl DustWorld`, `&mut UnifiedRandom`), then port 159 onward. Decide that signature before
  writing the 159 block; it touches the tests.
- **Known difference (flag):** `cs_sign` (type 269) returns 0 for NaN where `Math.Sign` throws. No test depends on it.
- **Checks:** `cargo test -p trs_present`: 29 passed. No C# changed; no smoke or oracle run.

### 7b gore update 1 (2026-12-06): Gore.Update blocks 313-594 ported; resume at Gore.cs 595

- **Done (`gore.rs`, commits `57d4f5b`, `f402747`; the first two gore blocks are `b62d9c2`, `1cf397b`):**
  `update_gore_slot(pool, i, env, world, rng)` (Gore.cs 313-334 head and sticky clamp, the cloud/spark AIs 4-7 with
  return, 1217/1218 row pick, 276-282, 570-572), `update_drip_gore` (357-534, the whole drip branch with its frame
  spawn at frame 5 through `new_gore`), the 11-group, 16/17 (535-556) and `update_bubble_1201` (557-594).
  `GoreWorld` gained `world_surface()` (`Main.worldSurface`). `tile_active` reads a null tile as inactive.
  Tests: `cargo test -p trs_present`: 95 pass (`update_tests` module: 9 tests).
- **Resume point:** `Gore.cs` line 595 (`else if (type == 1208)`), then 331, the SpecialAI 3 frame cycle, the 907-909
  and 1218 branches, the 1225-1232 chain tail, 580-582, the SpecialAI 2 alpha tail (line ~690 on), through 1156.
  In `update_gore_slot`, the chain is an `if`/`else if` ladder ending at the `// The rest of the chain` comment; add the
  next branches as `else if` arms there, in vanilla order. Vanilla's `flag` (1024-1026) is read at 1062/1071: add it
  with that branch (the port has `let flag` with an `_ =` placeholder; delete the placeholder when it is used).
- **Needed later in the block (not in the trait yet):** `Random.NextFloatDirection()` (used by 1201's sibling 1208 at
  ~608, not present in `trs_world::rng`; the vanilla source is not in pristine, so its formula needs a check first) and
  `Lighting.GetColor`-style light reads (the 1208 and 1225 paths). `Dust.NewDust` for the 1218 dust goes through the
  existing `dust::new_dust` with the dust pool (the update will take `DustPool` then).
- **Differences noted so far:** `Main.tile[x,y] == null` writes in vanilla (1208 creates `new Tile()`) are not
  reproduced (the port reads a null tile as absent); the drip's `active()` on a null tile is read as inactive.
  No C# changed; no smoke or oracle run.


### 7b gore update 2 (2026-12-06): Gore.Update 595-725, 726-928, 770-774 ported; resume at Gore.cs 929

- **Done (`gore.rs`, commits `5b7bae0` (`UnifiedRandom::next_float_direction`, Utils.cs 1238, with a test),
  `94cfb9e` (1208 bubble, 331, the SpecialAI 3 frame cycle), `385e5ee` (907-909 rising smoke, 580-582), `2387c85`
  (comment line references)):** `update_bubble_1208` (Gore.cs 595-679, the liquid push to the water line and the 1201
  spawn with its two draws, in liquid only), 331 (680-686), SpecialAI 3 (687-699), 907-909 (701-725), 580-582 (770-774).
  `cargo test -p trs_present`: 102 pass (`update_tests`: 15).
- **Done since (2026-12-06, commits `5d7f258` widening, `0480c5b` block 2a):** `GoreWorld: DustWorld` (one world object
  for gore and dust; `update_gore_slot(pool, dust_pool, dust_env, i, env, world, rng)`); `PlayerView` has `active`,
  `dead`, `width`, `height`; Gore.cs 726-759 (1218 arm, `new_dust` at `position + (6, 4)`, alpha 255, scale 0.8, zero
  velocity), 760-768 (411-430 rotation, the SpecialAI != 3 rotation), 775-855 (SpecialAI 2 with the player box, the
  wind and `Next` sway, the fade and the dust burst), 856-928 (411-430 AI with the player box and `solid_collision`).
  `cargo test -p trs_present`: 104 pass.
- **Resume point:** `Gore.cs` line 929 (`else if (SpecialAI != 3 && != 1)`, the else of the 411-430 block): its body
  (929-1097) holds the second drip branch (shimmer colours for 716/1383 with `Lighting.AddLight`, then
  `Collision.TileCollision` for drips, the splash sound and `WaterShaderData.QueueRipple`), the sticky branch with
  `TileCollision` and the dust bursts, and the alpha tail; then the 907-909 slope block (1098-1115, needs
  `Collision.SlopeCollision`), the SpecialAI 1/3 dispatch to Leaf/Sail (1116-1127, block 4), the `alpha >= 255` kill and
  the gore light (1128-1155, `Lighting.AddLight` through `GoreWorld`). The `flag` (`type` in 1024-1026, Gore.cs 351) is
  read at 1062 and 1071 (the sticky branch).
- **Blocked before 929 (not ported):** `Collision.TileCollision` and `Collision.SlopeCollision` (the gore needs the
  vanilla versions with `fallThrough`/`fall` semantics; `terraria_rs` has NPC and player variants only), and the sound
  and ripple sinks (`SoundEngine.PlaySound(39, ...)`, `Filters.Scene["WaterDistortion"].QueueRipple`), which need a
  presentation hook on the world (no port yet). Options: add `tile_collision` and `slope_collision` to `trs_present`
  as ports of `Collision.cs` with their own tests; add `GoreWorld::play_sound` and `queue_ripple` (no-ops in tests).
- **Lighting.GetColor (item 3):** `DustWorld::light_color` already exists and `GoreWorld` inherits it; no gore arm in
  the port so far reads it (the draw path does, via `get_alpha`).
- **Not done:** the 929-1156 tail above, Gore_UpdateLeaf and Gore_UpdateSail (Gore.cs 1158-1346), the public
  `update_gores` loop (Main.UpdateGores, pristine Main.cs), the GORE_DUMP probe and `examples/gore_check`.
- **Differences noted:** the 1208 null-tile creation (`Main.tile[x, y] = new Tile()`, vanilla's gore update writes
  to the world) is not reproduced, because `GoreWorld::tile` is read-only; reads treat a null tile as an empty tile.
  Consequence: `deactivate_if_outside_of_world` on that tile later reads it as null (vanilla: it exists). Tiles are
  not null after a world loads, so this should not show; to be checked with the world adapter. Decided (coordinator,
  2026-12-06): vanilla's fresh `new Tile()` is inactive with no liquid, so reading a missing tile as empty gives the same
  result, and the trait stays read-only.
- **Superseded:** the "not done" list of the earlier block is replaced by the resume point above.


### 7b gore update 3 (2026-12-06): Gore.Update 929-1155, Gore_UpdateLeaf, Gore_UpdateSail and `update_gores` ported

- **Commits:** `85d66f3` (block 1: `GoreWorld::tile_collision` and `slope_collision`), `3648aea` (block 2: Gore.cs
  929-1155 and the sound, ripple and shimmer hooks), `214e907` (block 3: Leaf, Sail, `TileFlags` gains `honey` and
  `lava`), `3aed5ff` (block 4: `update_gores`, the `Main.UpdateWorld_Gores` pass). `cargo test -p trs_present`: 115 pass.
- **The update is now the whole of `Gore.Update` (Gore.cs 313-1156).** The 929 arm is `update_gore_929` (drip collision,
  sticky collision, plain fade); the 907-909 slope, the SpecialAI 1 and 3 dispatch, the kill at `alpha >= 255` and the
  gore light are `update_gore_tail`. `update_gores` loops the 600 usable slots in order and returns on a server, as
  `UpdateWorld_Gores` does. Vanilla's `try`/`catch` with `ignoreErrors` has no port (the update does not throw).
- **GoreWorld hooks the native world adapter must implement** (all in `gore.rs`, the tests use fakes that record them):
  - `tile_collision(pos, vel, w, h, fall_through, fall2, grav_dir) -> vel` (`Collision.TileCollision`, Collision.cs 2299,
    with the default `ignoreDoors`, `ignoreAetheriumPlatforms`, `hoik`).
  - `slope_collision(pos, vel, w, h, gravity, fall) -> (pos, vel)` (`Collision.SlopeCollision`, Collision.cs 1796).
  - `play_sound(sound, x, y, style)` (`SoundEngine.PlaySound`; gore uses sound 39, style 0 or 1 from `Main.rand` or 2).
  - `queue_ripple(pos)` (`Filters.Scene["WaterDistortion"]`, `QueueRipple`).
  - `shimmer_base_color(x, y) -> [f32; 4]` (`LiquidRenderer.GetShimmerBaseColor`; used by 716 and 1383 only).
  - Also `DustWorld::wet_collision` (already a trait method; the default is the `trs_present` port).
- **Native functions the adapter will call (not wired; no adapter yet):**
  - `tile_collision` and `slope_collision`: `rust/crates/terraria_rs/src/tile_grid.rs` (`tile_collision` at 2896,
    `slope_collision` at 3327), and `wet_collision` at 2358. These are `pub(crate)` and take the grid and a mode, not a
    box, so the adapter needs an exported wrapper in `terraria_rs` (a gore/box entry point). The `npc.rs` (1129, 1135)
    and `player.rs` (2357, 2377) variants take entity records, so they do not fit gore directly.
  - `shimmer_base_color`: no native port was found (grep for `GetShimmerBaseColor` finds only the pristine sources),
    so it is a new port to write with the adapter.
  - `play_sound` and `queue_ripple`: presentation-side, not ported; the presentation plays them.
- **Differences noted:** the null tile in 1208 (see the update 2 section) is still read as empty. The `Gore.cs` leaf's
  `Tile.honey()` and `Tile.lava()` come in as `TileFlags::honey` and `::lava` (`Tile.cs` 347, 364: liquid types 1 and 2).
- **Tests added (block 2 to 4):** sticky fade and kill, the 907 slope shift, the gore light position and tint, the splash
  sound and ripple (style 2, on the water line), the shimmer light, the frame table, the leaf falling, rising and in lava
  (five dust), the sail falling, and `update_gores` order and the server return.
- **Not done (next, in order):** the native world adapter (the `GoreWorld` impl over the live tile grid, with the
  collision and shimmer wrappers above); the `GORE_DUMP` probe and `examples/gore_check` (vanilla's `Gore.Update` on
  seeded gore sets, every field per tick, as `DUST_DUMP`); the draw path (7b draw part). The `Gore.cs` 929 "resume
  point" in the update 2 section above is superseded by this section.


### 7b gore data check (2026-12-06): the port's spawn and update equal vanilla's on the gore fixture

**Commits:** `a6cd4c8` (the box wrappers `tile_collision_box` and `slope_collision_box` in `terraria_rs` `tile_grid.rs`, over the
held grid with the gore defaults, with a test against the grid functions), `e5bfbb8` (GetShimmerBaseColor ported as
`gore::shimmer_base_color` (LiquidRenderer.cs 761-807, with `GetShimmerWave`'s sine at `Main.timeForVisualEffects`); the
`shimmer_base_color` hook's default is the port, so `GoreWorld` gains `time_for_visual_effects`), `ac19273`, `09f8202`
(the probe: `GORE_DUMP`), `5fa1cf3` (`examples/gore_check.rs`, `terraria_rs` as a dev-dependency of `trs_present`).

**Result (run 2026-12-06, `GORE_DUMP` then `gore_check`, default settings):**

| Part | Count | Mismatches (port) |
|---|---|---|
| Spawn calls (`NewGore` 753, `NewGoreDirect` 375, `NewGorePerfect` 282; all 1407 `GoreID.Count` types; 3 into the full pool, which return the dummy 600) | 1410 | **0** (return index and every slot field) |
| Gore slot-ticks (120 ticks of `Gore.Update` over the 600 slots; 1381 types with live gore) | 64,087 | **0** (every field, bit-exact) |
| Dust spawned by gore (slot-ticks) | 5 | **0**; active-dust count 0 mismatches |
| Unlisted slots that the port left active | - | **0** |
| Vanilla exceptions in `Gore.Update` | 0 | - |

- **Mismatches before and after fixes:** no port code changed. The first full run reported 653 spawn calls and 63,487 slot-ticks
  mismatched, all from the harness: the dump had no tick markers, so the replay never ran the update. With the marker fixed,
  the port had 0 mismatches. Vanilla-side setup was also fixed in the probe (not the port): the gore textures are loaded as the
  game loads them (mode 1, then mode 0 for the missing ones), the element arrays (`player`, `npc`, `projectile`) are filled
  (the sheet gores 411-430 loop over all 255 players, Gore.cs 856), the water filter `WaterDistortion` is registered as
  `ScreenEffectInitializer.cs` 41 does (a gore falling in water calls `QueueRipple`, Gore.cs 1040, which NRE'd without it), and
  the window is wider (340..459 x 240..339, air outside the dust window) so no gore reaches a null tile.
- **Checker sanity:** `GORE_CHECK_PLANT=5:0` adds 1 to the port's alpha of slot 0 after tick 5; the run reports
  `tick 5 slot 0 type 0 field alpha: vanilla 0 port 1`.
- **Determinism:** two dumps are byte-identical (`cmp` of `run.jsonl` and `fixture.jsonl`). `dust_check` still passes after
  the probe's tile setup was moved into `SetupDustWindow` (0 mismatches).
- **Coverage:** every `GoreID` type 0..1406 is spawned once (waves: types 0-599 at tick 0; 600-1199 at tick 60; 1200-1406 at
  tick 100, each after clearing the active gores, which both sides do). Spawn kinds cover `NewGorePerfect`, `NewGoreDirect` and
  `NewGore`. The drip types, the sheet types (411-430), 907-909, 1201, 1208, 1218, 570-572, 276-282 and the leaf and sail
  types are all in the spawn set (the `special_ai` and `is_drip` tables decide their branch).
- **Tests:** `cargo test -p trs_present`: 118 pass (incl. 4 shimmer). `cargo test -p terraria_rs`: 1511 pass (incl. the box
  wrappers). `tools/build-draw-probe.sh` and `tools/build-host.sh`: errors=0.
- **How to run:** `csharp/spike/headless/DrawRecordProbe.cs` (`ProbeGore`, entered when `GORE_DUMP=<dir>` is set; env
  `GORE_TICKS`, `GORE_MAX_DUST`, `GORE_MENU`) writes `fixture.jsonl` and `run.jsonl`. Build `tools/build-draw-probe.sh`; run in a
  scratch copy of the 7a run folder (the 7a steps, with `GORE_DUMP=<dir>` and the same XDG and `SDL_VIDEODRIVER=offscreen`).
  Check: `cd rust && cargo run -p trs_present --example gore_check -- <dir>` (`GORE_CHECK_VERBOSE=1` prints the first
  mismatches; `GORE_CHECK_TRACE=1` prints every collision call). Run 2026-12-06 in a scratch folder under the scratchpad; no run
  touched `~/.local/share/Terraria` or `~/.cache/ref-sandbox-1`.

**Gaps that remain (not in this check):**
1. **Light is black in every run.** `Lighting.GetColor` (menu off) returns the engine's state after `Initialize` with no light
   sources: `(0,0,0,255)` on all 12,000 window tiles. The gore's light, alpha and tint branches that read a lit tile are not
   covered. `GORE_MENU=1` gives vanilla's constant white instead (dust spawns are then skipped on both sides); not run.
2. **Sound and ripple are not compared.** The port records `play_sound` (1 call) and `queue_ripple` (1 call); vanilla's
   `SoundEngine.PlaySound` and the water filter are not hooked by the probe.
3. **Little gore dust:** 5 slot-ticks (type 244, sheet gore). The gore dust paths (Gore.cs 726-759 and 843-851) are only
   lightly covered; a shimmer or lava fixture with the drips 716, 1383, 1201 and 1208 would widen it.
4. **Shimmer:** no shimmer liquid sits under the shimmer drips (716, 1383), so `shimmer_base_color` is checked by the unit tests
   against the closed form only, not against vanilla's bits in a data run. `time_for_visual_effects` is 0 in both (the probe
   does not run `Main.Update`).
5. **Native adapter not yet:** the `GoreWorld` impl over the live tile grid, and the wrappers over the window only: no platform,
   door, conveyor or attach tiles in the fixture (their rules are zero), and no `ChildSafety`, second player or NPC or
   projectile sources.
6. **Null tiles:** the port reads a missing tile as solid (`solid_tile(None)`), vanilla dereferences it. The fixture has none
   (the window covers every tile a gore reads), so this difference is not exercised.

## 7b status (2026-12-06, after `ac2c69f`): native world adapter done; dust and gore draw, client and their checks not started

**Done (part 1, `ac2c69f`):** `rust/crates/trs_client/src/native_world.rs`, one `NativeWorld` that implements `DustWorld`
and `GoreWorld`.
- **Tiles:** `tile()` reads the client's `trs_world::World` as loaded (flags from the tile, `Main.tileSolid` and
  `tileSolidTop` by type). `None` outside the world.
- **Light:** `light_color()` reads the presented map (`trs_world::light::LightView`, plan 68), as bytes with alpha 255.
- **Collision:** the `terraria_rs` box wrappers over the native grid. `load_collision_grid(&World)` fills the grid and
  its rule tables (solid, solid top, no-attach, platforms with frame width 18, closed doors) once per world load. Nothing
  in `trs_world` does collision yet, so the adapter uses the native grid, which is what the gore check already runs on.
- **Entities:** `snapshot_views(rows)` maps the snapshot rows to player, NPC and projectile views by slot.
- **Presentation:** `play_sound` and `queue_ripple` are recorded in `presentation` (no audio yet). `add_light` and
  `add_light_torch` are recorded in `light_calls`; the caller must forward them to `Engine::add_light` (not wired yet).
- **Tests:** 6 in `trs_client` (`cargo test -p trs_client`: 7 + 6 pass). Each test builds a small world in code; no
  `.wld` is loaded in a test yet.

**Gaps in part 1 (to close with part 3, the client wiring):**
1. The snapshot has no wet flag or dead flag for players: `wet` and `dead` read as false. Dust and gore read `wet` for
   the splash and wet-collision branches, so a wet player near water would differ until the snapshot carries it.
2. `light_to_color` maps 0..1 to bytes by truncation after clamping. That is an assumption about XNA's `Color(Vector3)`;
   it is not checked against vanilla yet (the dust and gore light checks run with a constant light).
3. The light calls are not forwarded to the engine, and the gore texture sizes (`gore_sizes`) are not filled from the
   content loader; both are the client's job in part 3.
4. The collision scan covers rows up to `max_tiles_y - 40`, as vanilla does (`tile_collision` in `tile_grid.rs`); a
   test world must keep its floors above that row.

**Remaining for 7b, in order (unchanged from the 7b list above):**
- Part 2, dust draw: port `Main.DrawDust` (`Main.cs` 39,679-39,897) and `Dust.GetAlpha` / `GetColor` (`Dust.cs`
  2497-2800) into `trs_present` as draw-list `Sprite`s (texture `Images/Dust`; src from the frame; rotation, origin,
  scale, colour, flip and blend as vanilla). Gore draw (`DrawGore` / `DrawGoreBehind`) the same way. Add a gore case to
  the 7a probe if none is recorded, run the DrawDust case and the gore case under the same lighting stub (no lights, as
  in 7a), and compare the draw lists field by field (texture, src, dst, rotation, origin, scale, colour, effects, order).
  Report the mismatch counts; fix real ones in the port.
- Part 3, client: `trs_client` updates the dust and gore pools at tick rate and draws them behind `TRS_DUST=1`, spawning
  from the snapshot's deferred effects if they exist (else a fixed test emitter behind the flag); call `load_collision_grid`
  on load; forward the light calls; fill the gore sizes. Checked by the headless frame readback only. Plan 68's lighting
  checks and plan 67's framing checks must keep passing.

**Handoff.** The adapter is the only part of 7b that is in the client; the port's dust and gore data checks (above)
still run on the probe's fixtures, not on the client's world. Start part 2 from `Main.cs` 39,679 (`DrawDust`).

## 7b part 2 status (2026-12-06, after `6036df4`): dust and gore draw ported and checked against the draw record

**Done.**
- **Port.** `trs_present::dust_draw`: `Main.DrawDust` (pristine `Main.cs` 39679-39897), `Dust.GetAlpha` and `GetColor`
  as `DustSprite { sprite, shader }` in vanilla's order (the dye of each dust is recorded for 7g; `DrawDust`'s batch
  switches are not modelled, only the draws). Dust outside the budget rectangle, and black ones, are deactivated as
  vanilla does (`pool.dust[i].active`). `trs_present::gore_draw`: `Main.DrawGore` and `DrawGoreBehind` (Main.cs 22249-22330),
  with `drawBackGore` returned. A dust's position is `dst` (where the origin lands) and its size is the source size times
  the scale, as the `Sprite` contract says.
- **Recorder.** `tools/rewriter --mode draw-record` now also covers `DrawGore` and `DrawGoreBehind` (4 sites, applied to
  `host/`, which is not committed; `build-host.sh` errors=0). Without `DRAW_RECORD` the recorder only forwards.
- **Probe.** `DRAW_CHECK=<dir>` (`csharp/spike/headless/DrawRecordProbe.cs`, `ProbeDrawCheck`): two dust per type (all 332
  types, the second with alpha 100 and scale 1.7), one gore per gore type whose sheet loaded (1,407 types; the 600
  slots fill with the drip types first, and the even drips are moved to row 0 so that `DrawGoreBehind` draws 18).
  `DRAW_LIGHT=1` keeps vanilla's engine light and writes `light.jsonl` (x 360-419, y 270-344) for the port to read;
  without it the constant white of `Main.gameMenu` is used. Marks: `dust`, `gore`, `gore behind`.
- **Check.** `cargo run -p trs_present --example dust_draw_check -- <check dir> <record.jsonl>`: the state dump is read
  into the pools, the port draws, and the draw list is compared with the record field by field: texture, source,
  position, size (source times scale, exact), rotation, origin, colour (bytes), effects, and the order (index).

**Numbers** (`Images/Dust`, `Images/Gore_N`; record from `DRAW_RECORD`, probe run in `<scratchpad>/probe7b`):

| Light | Dust draws (record / port) | Dust mismatches | Active flags after the draw | Gore draws (DrawGore / DrawGoreBehind) | Gore mismatches |
|---|---|---|---|---|---|
| white (gameMenu) | 1533 / 1533 | 0 | 662 / 662, 0 differ | 582 / 0 and 18 / 18 (`drawBackGore` true) | 0 |
| engine (`DRAW_LIGHT`) | 1503 / 1503 | 0 | 462 / 462, 0 differ | 582 / 582 and 18 / 18 | 0 |

The gore light lookups outside the dump are reported as 0 (the window was widened to y 344 after a first run had 5).
Dust with a dye (`shader`): 0 in these runs (the probe does not set one; 7g needs its own case).

**Colour conversions, decided by the record** (mutation tests, engine light, the fixture above):
- XNA's `Color(int, int, int, int)` **clamps** to 0..255: wrapping to the low byte gives 531 mismatches (type 264:
  G + 127 = 343).
- `Color.Lerp` **truncates** (`(int)(a + (b - a) * t)`): rounding gives 85 mismatches (types 219-223, 226, 228, 229, 269, 272, 279).
- `Color * float` **truncates** each channel: rounding gives 38 mismatches (types 264, 279, 324 and others).
- `Color(Vector3)` / `Color(Vector4)` (types 278 and 284): rounding and truncation both give 0 mismatches on this
  fixture, so **not decided**. The port truncates and clamps (`unit_byte`); the check that decides it needs a dust of
  type 278 or 284 whose product lies on a rounding boundary, with a non-white light.

**Not covered, and what remains:**
- The dye (shader) path: no dust with a shader in the probe. 7g adds a case (a dye on a dust, `DrawDust`'s immediate
  batch) and compares the `shader` field.
- Type 327 at night draws from `Main.rand` (the presentation stream in the port, injected as `rng`); the probe runs by
  day (`Main.dayTime` true), so it is unchecked.
- `Color(Vector3)` rounding (above).
- Gore sheets that did not load are skipped in the probe and in the port (`sizes` is `None`); vanilla's `LoadGore` loads
  them on demand. No such gore is drawn in the probe.
- The draws are not yet called from the client: `trs_client` does not emit the dust and gore lists, and the light comes
  from the snapshot's map only in the check. That is 7b part 3 (client), next.

**Rules that held.** One probe process at a time, offscreen, in `<scratchpad>/probe7b` with the XDG paths in the run
folder (the probe sets `SavePath` to the run folder too). `cargo test -p trs_present` 118 passed. `build-draw-probe.sh`
and `build-host.sh` errors=0. No oracle run (the server is not touched) and no visible window.

## 7b part 3 status (2026-12-06, after `b4e969a`): client wiring done; 7b done, with the gaps listed

**Done (`b4e969a`).**
- **Client.** `trs_client::effects` (`Effects`, behind `TRS_DUST=1`): one `DustPool` (6,000 + dummy) and one `GorePool`
  (600 + dummy), a presentation `UnifiedRandom` (seed 1, fixed so headless runs repeat), and a fixed-step accumulator at
  60 ticks per second (at most 8 ticks a frame). Each tick builds a `NativeWorld` over the loaded `World` and the presented
  light, runs `update_dust` and `update_gores`, and forwards the recorded `AddLight` calls to `Engine::add_light` before the
  frame's light update. `load_collision_grid` runs once per world load (`Effects::load_world`).
- **AddLight.** `trs_world::light::torch_light(env, id, amount)` gives the torch colour times the amount (vanilla's
  `Lighting.AddLight(i, j, torchID, amount)`, `Lighting.cs` 149-153), with the same `TorchColor` table the scanner uses. The
  forwarding is `forward_lights` (the test checks both call kinds reach `Engine::per_frame_lights`).
- **Draw order.** `WorldView.behind` (new): the sprites drawn after the walls and before the tiles. `DrawBackGore` fills it
  with the behind gore, one frame behind the front gore pass that sets the flag, as vanilla's `drawBackGore` works. The front
  gore (`DrawGore`) and the dust (`DrawDust`) are appended after the world, before the entity stand-ins and the text. The
  dust and gore sprites are drawn at 1x about the floored top left and scaled by the zoom, as the world's sprites are.
- **Spawns.** The snapshot has no presentation-effect rows (`sim/snapshot.rs`), so there is no effect source in the native
  client yet. The test emitters are the only spawns: `TRS_DUST_EMITTER=x,y,type` (one dust every 4 ticks at the tile) and
  `TRS_GORE_EMITTER=x,y,type` (one gore a second, only once its sheet is loaded).
- **Textures.** `Images/Dust` is requested when the front pass first runs. `Images/Gore_<type>` is requested when a gore of
  that type is in the pool or the emitter names it (vanilla's `LoadGore` loads on demand); the gore sizes are the loaded
  textures' sizes (`Renderer` via `VulkanRenderer::texture_size`), not placeholders. A gore spawn waits until its sheet is
  loaded, which vanilla does not do (it loads synchronously); that difference only shows while a sheet is still streaming.
- **Example.** `world_snapshot` honours `TRS_DUST` and the emitters: 180 ticks before the frame.

**Checks (run on this commit's tree, headless, offscreen; no visible window was opened).**
- With `TRS_DUST` unset, the frame of `world_snapshot` on `The_Dope_Base.wld` (default time) is **byte-identical** to the
  frame before the change (`cmp` on the PNG; the baseline was rendered from `43cc441`).
- With `TRS_DUST=1 TRS_DUST_EMITTER=2095,271,6`, 11,230 pixels differ from the baseline, all inside x 400-547, y 278-477:
  the screen position of the emitter (tile 2095, 271 at the view's centre, screen ~480,270) and the area its dust covers.
  With `TRS_GORE_EMITTER=2095,271,61` added, the frame changes further and the gore sheet `Images/Gore_61` loads (12/12
  sheets arrived, 0 failed).
- Plan 68 (`light_compare`, `Kingdom_of_Hoodlums` with `reports/world-tables/light-kingdom.bin`): 2 areas, 0 cells differ,
  RESULT PASS. `sky_compare` (`SKY_ATMO=0`, `reports/world-tables/sky.txt`): 1,044 times, 0 differ, PASS.
  `cargo test -p trs_render_vk --test light`: ok.
- Plan 67 (`frame_compare`, `Kingdom_of_Hoodlums.wld` with `reports/world-tables/frames.bin`): walls 1,284,791, 0 differ;
  type/active differences 0; frame differences by type none.
- `cargo test -p trs_client -p trs_world`: all pass (trs_client 10, trs_world 47).

**Gaps, still open (not blocking 7b's checks, but they change what a player would see once a live client feeds them):**
1. **Players' wet and dead flags.** The snapshot has no wet or dead flag for players, so `wet` and `dead` read as false
   (dust and gore use `wet` for the splash and the wet-collision branches). No player is fed to dust yet (the client has
   only snapshot dumps), so this is inert until the live snapshot carries the flags.
2. **`Color(Vector3)` rounding** (7b part 2, the open question): still not decided by any check; the port truncates.
3. **Unlit mode.** With `TRS_LIGHTING=0` there is no presented light, so the dust layer does not tick or draw. Vanilla
   draws unlit dust, so this is a client gap, to close with an all-white light view before any unlit check.
4. **Gore sheets are not synchronous** (above), and the RNG seed is fixed (1), not the session's random seed.
5. **Visible-window check** (the on-screen comparison against vanilla) waits for the user's quiet machine.

**Handoff.** 7b is done for its scope (the port, its draw records, the native wiring and the headless frame checks). Next:
7c (NPC frames and draw), which needs the entity snapshot; the open gaps 1-3 above belong with the snapshot and the
lighting work. Start 7c from `plans/69` "Sub-steps" 7c (`FindFrame` and the `npc.frame` reads list in step 7c).

## 7c audit (frame reads) (2026-12-06): what the simulation reads from FindFrame

**The user's answer (2026-12-07): option 2, the minimal simulation frame update.** Drawing keeps computing frames at
draw time. The parts of `FindFrame` that gameplay reads run in the simulation: direction for the 6 types it alone
turns (B1, B2), the hit frame (`frame.Y`) and `frame.Width` for 576, 577 and 668 (B4), the armed zombies' facing for
the melee box (B3), the aiStyle 39 tail (B6), and the localAI writes of the B5 types that the audit's per-tick dump
shows are read by their AI. The decision row in `VALIDATION_RULES.md` is updated to match.


Analysis only; no code and no decision changed. Source: `pristine/Terraria/Terraria/NPC.cs`, `FindFrame` at 67547-78323,
called once in `UpdateNPC` (91791), after AI, collision and the trails, before `UpdateNetworkCode`. Counts are from
regex scans (scripts in the scratchpad, `writes2.py`, `encl.py`); "~" marks approximate counts. Done in one pass; the
per-site table for the remaining AI reads is the open part (see "Not classified yet").

### 1. What FindFrame writes (NPC)

| Field | Where | Notes |
|---|---|---|
| `frame` X/Y/Width/Height | all 602 cases of `switch (type)` | `frame.Y` in every case; `frame.Width` in 6 cases (Deerclops 668 sets 180) |
| `frameCounter` | 568 cases | the animation counter; AI also writes it in a few types |
| `spriteDirection` | 468 cases | mostly `spriteDirection = direction` |
| `rotation` | 104 cases | also the aiStyle 39 tail (ShadowFlame 153, IceTortoise 154; SolarSroller 417 is excluded) |
| `direction` | 6 cases: 620 GoblinShark, 472 ShadowFlameApparition, 521 AncientCultistSquidhead, 461 CreatureFromTheDeep, 586 ZombieMerman, 469 ThePossessed | from `velocity.X`; 620, 461, 586 only `if (wet)`; 469 only `ai[2] == 1` |
| `localAI[0..3]` | 15 types (below) | the rest of the 25 cases that touch `localAI` are type-gated and write nothing for their type |
| `position` | only `position += / -= netOffset` | net zero; no real position write |
| `ai[]`, `velocity`, `scale`, `noGravity` | none on the NPC | the `velocity`/`scale`/`noGravity` writes are on `Main.dust[...]` and `Main.gore[...]` entries |
| Dust and gore | 123 cases spawn or edit `Main.dust[...]`; one gore read-back (`gore.velocity /= 2`) | presentation (7b read-back rule) |

`localAI` writes that take effect: 516 SolarFlare (`localAI[1] = 1` once); 488 TargetDummy (`localAI[0]` timer,
clamped 0-24, decremented); 374 TruffleWorm, 357 Worm, 448 GoldWorm, 484 EnchantedNightcrawler, 606 Maggot, 485 Grubby,
486 Sluggy, 487 Buggy (`localAI[0] = -2`, and 0 on slopes with a `rotation`); 390 ScutlixRider (`localAI[3]` frame cycle);
144 MisterStabby (`localAI[3]` cycle); 221 Squid (`localAI[0]` reset to 0 when `localAI[2] == 1`); 121 Slimer and
660 QueenSlimeMinionPurple (`localAI[0] = 1` once).

Client-only gate: on a client FindFrame returns early while the texture is not loaded. On a server (`Main.dedServ`)
`num = 1`, so `frame.Y` is the frame index; on a client it is `index * height`. See the open question below.

### 2. Reads outside FindFrame, by class

The counts are for the field names FindFrame writes (`frame`, `frameCounter`, `spriteDirection`, `rotation`,
`direction`, `localAI[0..3]`), reads only. NPC.cs has ~961 such references outside FindFrame.

**(a) presentation (no gameplay effect): about 370 references** (Main.cs draw code ~340, NPC.cs draw-like methods 27, plus the dummy callers and the sim-side sites below).
- Draw code: `Main.DrawNPCDirect` and its helpers (`DrawNPCDirect_HallowBoss`, `_Deerclops`, `_QueenSlimeWings`,
  `_Faeling`, `_DeerclopsLeg`), `DrawNPC_SlimeItem`, `DrawNPCPortrait`, `GetAlpha`, `WaterShaderData.DrawWaves`,
  `LegacyLighting`, `TileDrawing`. About 340 references in `Main.cs` and 27 in NPC.cs draw-like methods (`HitEffect` 11,
  `GetBossHeadRotation`, others).
- Presentation callers of FindFrame on dummy NPCs (`Segments.cs:253`, the portrait dummies in `Main.cs:41260/41303`,
  the leashed critters, the bestiary icon): these only draw.
- `AI_026_Unicorns` (63168-63173) reads `frame.Y / frame.Height` for a dust-only branch (`num6` 4-7). It is in the
  simulation, but it spawns dust only (the 7b rule: dust is presentation).
- Writes only, no read: `AI_001_Slimes` (61745), `AI_045_Golem` (19726), `AI` (35488), `AI_007_TownEntities` (six
  `frameCounter = 0.0` resets). They reset the animation for presentation.

**(b) gameplay (the list in section 3).**
- Melee hit boxes (`NPC.GetMeleeCollisionData`, 96614-96782, called from `Player.cs` 21243, 21306, 21373, 31662).
- AI reads in NPC.cs AI methods: ~934 references in total (includes implicit-`this` reads). Of those: `spriteDirection`
  ~100 (19 read before any AI write in their method), `rotation` ~93 (21), `direction` ~654 (83), and `frame` /
  `frameCounter` ~20 (none of them is a counter FindFrame writes for the type that AI reads; see "frame-driven AI").
- `Main.cs` `HoverOverNPCs` (43907-43918): the mouse hover and click box uses `frame.Width/Height/Y`. Gameplay in
  the UI sense (b-ui).
- `Projectile.cs` 27322 (a hit pushes the projectile by `nPC.direction`) and `Projectile.cs` 69885 (Betsy's breath starts
  at `nPC.spriteDirection`/`rotation`): Betsy (551) writes only `frame` and `frameCounter` in FindFrame, so these
  read AI values only: no effect. The 27322 push only matters for the 6 direction types.
- No effect found: `Player.cs` 22454-22475 (Wall of Flesh tongue reads WoF's `direction`; WoF 113 is not a FindFrame
  direction writer); `Main.UpdateWorld_NPCs` (party-of-doom knockback reads `direction` of townNPCs, not writers);
  `WorldItem.cs` 720-753 (voodoo doll reads `direction`, not writers); `WorldGen.cs` (writes `direction` on spawn; the
  bait-kill velocity reads it, not a writer type).

**(c) network: 1 packet, 2 fields.** `SendData 23` (`NetMessage.cs` 689-740; bits at 705-711) sends
`direction > 0` (bit 0) and `spriteDirection > 0` (bit 6), plus `ai[0..3]`, position, velocity, life and netID.
`MessageBuffer.cs` 1650-1656 sets both on receipt. Not sent: `frame`, `frameCounter`, `rotation`, `localAI`.
- `direction` is on the wire for the 6 direction types: the server would send the AI's value, not FindFrame's.
- `spriteDirection` is on the wire for the 468 writer types: the server would send the AI's last facing.
- Clients: if draw-time FindFrame recomputes `spriteDirection = direction` from the received values, the drawn facing
  matches vanilla for every type whose `direction` is AI-owned (most types). The difference is confined to the 6 direction
  types and to any code that reads the packet's `spriteDirection` without FindFrame.

**Counts, summary.** (a) about 370 references (draw and dummies; 4 writes-only sim sites; 1 dust-only read). (b) about
950 references in NPC.cs AI and collision code plus the few sites above; the gameplay-visible ones are the mechanisms in
section 3 (B1-B6), and the rest are AI reads whose value comes from FindFrame only for the types listed. (c) 2 fields, 1 packet.

### 3. Gameplay (b): what changes if FindFrame does not run in the simulation

Plain words: what a player would notice, for the listed types.

- **B1. Lunge and dash direction, ShadowFlameApparition (472) and AncientCultistSquidhead (521), aiStyle 86.** FindFrame
  is the only writer of their `direction` (from `velocity.X` each tick). The AI reads `direction` at the start of the
  lunge (37668, 37728: a ±2 velocity push) and stores `ai[1] = direction` for the dash (37753, 37828, 37861). Without
  FindFrame, the lunge and the dash go the way the NPC was facing at spawn or the last value AI set: after it turns, it
  lunges the wrong way. Visible; high.
- **B2. Turns of four swimming and walking types, GoblinShark (620, aiStyle 107), CreatureFromTheDeep (461),
  ZombieMerman (586, aiStyle 3), ThePossessed (469, aiStyle 3).** FindFrame sets `direction` from `velocity.X` only in
  water (620, 461, 586) or when `ai[2] == 1` (469). AI_107 (6 writes) and AI_003 (15 writes) set `direction` in most turn
  branches, so the change should be small: a fish or zombie may turn a tick late, or not in one branch where AI leaves
  the facing alone. Needs a per-tick dump to confirm. Low to medium.
- **B3. Melee hit box side, the armed zombies: ArmedZombie 430-436 and ArmedTorchZombie 591 (aiStyle 3).** `GetMeleeCollisionData`
  (96614-96628) widens the box to the side the NPC faces while `ai[2] > 5` (its swing). The facing comes from FindFrame's
  `spriteDirection = direction`. Without it, the reach stays on the side the AI last set (often the same, but not on a turn).
  A player would see a hit on the far side of a turning zombie miss or land a tick late. Medium, to check per tick.
- **B4. Melee hit boxes that follow the swing frame, DD2 ogres (576 DD2OgreT2, 577 DD2OgreT3, aiStyle 107) and Deerclops
  (668, aiStyle 123).** `GetMeleeCollisionData` (96686, 96760) switches on `frame.Y` (cases 15, 16, ...) to choose the
  swing's hit box and its timing. Without FindFrame in the simulation, `frame.Y` stays at the spawn value, so the swing
  would not connect at the frame where the animation shows the blow (or would connect at the wrong frame). Deerclops also
  sets `frame.Width = 180`, which changes the hover and click box (HoverOverNPCs). High for these three types.
- **B5. Localized frame-driven state (verify each in the per-tick dump):**
  - 390 ScutlixRider: FindFrame cycles `localAI[3]` (wraps at the Scutlix frame count). The aiStyle 75 block (35872-36456)
    reads `localAI[0..3]` as NPC indices (36336-36348). If 390 reaches that code, a frame value is read as an index. Check
    the guard first.
  - 488 TargetDummy: FindFrame decrements and clamps `localAI[0]`. Its aiStyle 92 block does not read it; the reads (if
    any) are in `StrikeNPC_Inner` / `HitEffect`. Unknown.
  - 221 Squid: FindFrame clears `localAI[0]` (set by AI at 24452) when `localAI[2] == 1`. Reads not found in its block.
  - 144 MisterStabby: FindFrame wraps `localAI[3]`; its block reads only `localAI[2]`. Probably none.
  - 374, 357, 448, 484, 606, 485, 486, 487 (the worm critters and worms, aiStyle 66): FindFrame sets `localAI[0] = -2`
    and 0; the aiStyle 66 block reads `localAI[1]` only. Probably none.
  - 516 SolarFlare, 121 Slimer, 660 QueenSlimeMinionPurple: one-time flags; their blocks read none. Probably none.
- **B6. Other FindFrame writes that AI may read:** the aiStyle 39 tail (ShadowFlame 153, IceTortoise 154) writes
  `rotation`, `spriteDirection` and `frameCounter`. Not checked yet.

**Frame-driven AI.** No NPC's AI reads `frameCounter` in a way FindFrame changes:
`AI_006_Worms` (aiStyle 6 worms) and `AI_078_MoonLordHands` (397, FindFrame writes `frame` only) read a counter that
FindFrame does not write for their types. The Moon Lord head (396) is written by FindFrame, but `AI_079` does not read
it. The non-frame state that FindFrame writes and the AI reads: `direction` (B1, B2), `localAI` (B5), `spriteDirection`
and `rotation` (B3 and the reads in section 2). `frame.Y` and `frame.Width` reads outside draw: B4 and the hover box.

**Open question for the vanilla trace (not a port decision):** `GetMeleeCollisionData` compares `frame.Y` with small
integers (15, 16). That works only with the index form (`frame.Y / num`, the server's form). Vanilla's client writes
pixels (`index * height`). Check on a vanilla singleplayer trace whether those cases ever match; if they do not, the
port must copy vanilla's values as they are, not the server's.

### 4. Options for the user

1. **Keep the decision and accept the (b) differences.** Shown to the user: B1 (lunge direction, 2 types), B3 (zombie
   reach on a turn), B4 (ogres and Deerclops: melee timing and shape, and Deerclops' hover box), the B2 turns, and the
   network facing for the 6 direction types. Draw-time frame counters also advance once per draw, not once per tick,
   unless the presentation state persists per entity: a separate design point for 7c (i).
2. **Minimal frame update in the simulation for the listed types (recommended).** The native NPC module computes only
   what the AI reads: `direction` for the 6 types, `frame.Y` for 576, 577 and 668 (and the `frame.Width` of 668),
   `localAI` for the types in B5 once checked, and the aiStyle 39 tail. Drawing stays at draw time from the snapshot,
   the dust and gore stay presentation, and the rest of the 602 cases stay draw-only. This restores vanilla for every
   gameplay read found in this audit, at the cost of about 15 switch cases moving into the simulation.
3. **Revisit the decision.** Run all of FindFrame in the simulation (7c(i) as planned before the 2026-12-06 answers). Matches vanilla for every read, including the ~100 `spriteDirection` and ~93 `rotation` reads that are
   not yet classified. The cost is the simulation's per-tick frame code for all 602 types.

Recommendation: option 2, with the B5 items checked by the per-tick dump first. Option 1 gives visible differences in two
melee hit boxes (DD2 ogres, Deerclops) and in the turns of the four direction types; option 3 gives back the
simulation's full frame code that the decision moved out.

### 5. Not classified yet (exact counts for the next pass)

- `spriteDirection` reads in NPC.cs AI methods: ~100 total; 19 read before any AI write in their method (the candidates
  for a one-tick difference), 81 after an AI write (probably unaffected). Per-site check needed.
- `rotation` reads: ~93; 21 candidates, 72 after an AI write.
- `direction` reads: ~654, but only the 6 direction-writer types matter. Their AI methods are AI_003 (~112 reads), AI_107
  (~25), and the aiStyle 86 block (37618-37877, four reads, all covered by B1).
- `localAI` reads for the B5 types: all of them to be checked by block (not started beyond the block view above).
- `frame.Width` reads outside draw: `HoverOverNPCs` only, counted.
- The aiStyle 39 tail (B6): AI reads for 153 and 154, not checked.
- 89 types with an aiStyle that have no case in the `switch (type)` (FindFrame writes nothing for them beyond the aiStyle 39
  tail): not checked. Their frame stays at the spawn value; a possible gap for the draw side too.

## 7c part 2 status (2026-12-07): part 1 started (the dump hook and a first census fixture); parts 2-4 not started

Stopped at a committed, building state. The minimal simulation frame update (parts 2 to 4 of the user's 2026-12-07
request) is not implemented; the flag `NPC_FRAME_SIM` does not exist yet.

**Done in this step**
- `csharp/common/PortDiag/NpcFrameDump.cs` (new): with `NPC_FRAME_DUMP=<path>`, one JSON line per type in
  `NPC_FRAME_DUMP_TYPES` (default: the audit's B1-B6 types) before and after `FindFrame`: tick, who, type, direction,
  spriteDirection, rotation, frame X/Y/Width/Height, frameCounter, localAI[0..3], ai[0..3], position, velocity. Harness
  only; it writes no game state.
- `csharp/common/PortDiag/NpcUpdateBridge.cs`: the `NpcCall.FindFrame` arm runs through `RunFindFrameDumped`.
  With the variable unset it is a plain call.
- Smoke: `tools/build-server.sh` errors=0; `tools/build-host.sh` errors=0; `cargo test` 1511 passed, 0 failed.
- Oracle run: `ORACLE_SLOT=1 NPC_LIVE=1 NPC_AI_CENSUS=1 NPC_FRAME_DUMP=... ORACLE_WAIT_CAP=900
  tools/run-oracle-server.sh Kingdom_of_Hoodlums <out> 400` (slot 1, so the sandbox original is not written): finished,
  400 ticks, `[NPC] update: managed=0 failures=0`, no exception lines, 1274 dump lines. Run config: build
  `dd1e0b9c56ba`, `NPC_LIVE=1`, the rest unset.

**Fixture limits (why this is not yet the decision data).** The census spawns each type through `NPC.NewNPC` and
removes it after 20 ticks. The NPCs stand idle: no player contact, no aggro. So the dump shows what `FindFrame` writes
on an idle NPC, not what the AI reads later. It cannot yet decide "AI reads a FindFrame-written value in a later tick"
for B2 (turns), B3 (zombie reach), B5 (localAI) or the 19 spriteDirection / 21 rotation candidates, which the audit
counted but did not list by type. A fixture with a player near the NPCs (or the census with a player fixture) is
needed before the per-type decision.

**What the idle census dump shows (fields FindFrame changed, per type, over the 20 census ticks; "n" = pairs)**

| Type(s) | Fields FindFrame changed on an idle NPC |
|---|---|
| 430-436, 390, 461, 469, 576, 577, 591, 620, 668 | `frame.Y` (once, the first tick); 576/577/668 also `frame.Width` (80 / 180) |
| 586 | `frame.Y`, `frameCounter` |
| 472, 521 | `frame.Y`, `frameCounter`, `rotation`, `spriteDirection` (once) |
| 153, 154 | `frame.Y`, `frameCounter` |
| 221, 144 | `frame.Y`, `frameCounter` (once) |
| 374, 484, 485, 486, 487, 606 | `frame.Y`, `localAI` (once), `rotation`; 485-487 `spriteDirection` (twice) |
| 448 | `frame.Y`, `localAI`, `rotation` (13 pairs) |
| 121, 660 | `frame.Y`, `frameCounter`, `rotation`, `localAI`; 660 `spriteDirection` (twice) |
| 516 | `frame.Y`, `frameCounter`, `localAI` (22 pairs) |
| 357, 488 | one pair only (the census removed them after one tick) |

`direction` was never changed by FindFrame on these idle fixtures (the 6 direction types are idle here). So this table
says nothing yet about B1 or B2.

**The open question (partial answer, from the decompiled source and the dump).**
- The dump shows the server's `frame.Y` for 576 as the index (43 while idle; 576's FindFrame writes `frame.Y = num145`,
  NPC.cs 68585, an index, with no multiplication by the frame height). On a server `num` is 1 (NPC.cs 67551), so the
  `num *` forms and the index are the same values there.
- For 576/577 the attack branch (`ai[0] > 0`) writes the index on the client too (68585). So the 15 and 16 cases of
  `GetMeleeCollisionData` (96686-96698) compare the same kind of value on a client and a server, for these two types.
- For 668 (Deerclops) the attack helper writes the index (67719); the other branch writes `num * k` (67755), which on a
  client is a pixel offset. Whether a 15/16 comparison reads that branch is not checked yet.
- So the answer is "yes for 576/577 in the attack branch, on both server and client; 668 not yet checked". No gameplay
  difference from vanilla was observed in this run, because the census NPCs were idle.

**Remaining (exact)**
1. Fixture with interaction: a player near the NPCs for the types B1-B6 and the 19 spriteDirection / 21 rotation
   candidates (the candidate list is not written in the audit: derive it by scan, "read before any AI write"). Per-tick
   dump, then decide per type (in the minimal set or draw-only).
2. Check 668's pixel branch (67755) against the 15/16 cases; record the table in this plan.
3. Part 2: `npc/frame_sim.rs` with the minimal set; `NPC_FRAME_SIM=1` skips the managed `FindFrame` call in
   `u1_body.rs` (`L_FIND_FRAME`, `NPC_CALL_FIND_FRAME` 19) and calls the native function instead. Note: the DD2 ogre
   state machine (576/577, NPC.cs 68460-68586) advances `frame.Y` from its own value, so the minimal update must keep
   that state, not only the swing frame.
4. Part 3: the checks in VALIDATION_RULES, including the gameplay test with `NPC_FRAME_SIM=1` and `TILE_GRID_SHADOW=1`
   against `reports/gameplay-vanilla/` (plan 64 how-to).
5. The user is not told yet of any engine-design difference: none is expected while the flag is off, and none has been
   observed.

### 7c part 2, step 1: candidate table by source scan (2026-12-07)

Scope: the frame fields FindFrame writes (`direction`, `spriteDirection`, `rotation`, `localAI`, `frame.Y`,
`frame.Width`) and the simulation's reads of them. Pristine `NPC.cs`. Scripts in the scratchpad (`ff_scan.py`,
`reads.py`, `block_lai.py`); aiStyle per type from SetDefaults (`aistyle.py`). Status: **partial**. The per-site
"read before any AI write in the same tick" check is done for the rows marked with a source line; rows marked "needs
dump" are the step 2 work. The scan's case labels are not all `switch (type)`: `case 22:` (69426, 69737) is inside an
aiStyle-level switch and houses the type 656 branch, so label-keyed rows for numbers other than the types named here
are not reliable.

| Type(s) | aiStyle | FindFrame writes (line) | Simulation reads (line) | Verdict |
|---|---|---|---|---|
| 576, 577 DD2 ogres | 107 | `frame.Y` index in every branch (68585; state `num145 = frame.Y` at 68463, advanced from its own value); `frame.Width = 80` (68464) | `GetMeleeCollisionData` switch on `frame.Y` 15-… (96686-96723); `direction` for the box (96723-96724, AI-owned type) | **sim needed**: `frame.Y` and its state machine. `frame.Width` is draw-only (no sim read found) |
| 668 Deerclops | 123 | `frame.Y = y` index in every branch (67719; `y` from the attack helpers or the walk state); `frame.Width = 180` (67653) | `GetMeleeCollisionData` 96760 (`frame.Y` == 15 box); `HoverOverNPCs` (43907-43918) reads `frame.Width/Height/Y` (UI click box) | **sim needed**: `frame.Y`, and `frame.Width` for the hover box (b-ui) |
| 430-436, 591 armed zombies | 3 | `spriteDirection = direction` when grounded (71825, 71829) | `GetMeleeCollisionData` 96614 (side of the swing box while `ai[2] > 5`) | **sim needed (provisional)**: AI_003 also writes `spriteDirection` (56692, 56700, 56822, ...), so only a per-tick dump can say whether a turn leaves it stale |
| 494, 495 | 3 | `spriteDirection = direction` when grounded (70593, 70597) | `GetMeleeCollisionData` 96628 (same box rule, `ai[2] > 5`) | same as above (provisional) |
| 620 GoblinShark | 107 | `direction` only when `wet` (69330, 69334); `spriteDirection`, `rotation` (69353, 69377) | AI_107 reads `direction` (31 reads, 63674-) | **needs dump** (B2) |
| 461 CreatureFromTheDeep | 3 | `direction` only when `wet` (76271, 76275) | AI_003 (56495-61034) | **needs dump** (B2) |
| 586 ZombieMerman | 3 | `direction` only when `wet` (76368, 76372); `spriteDirection` (76374) | AI_003 | **needs dump** (B2) |
| 469 ThePossessed | 3 | `direction` only when `ai[2] == 1` (76622, 76626); `spriteDirection`, `rotation` (76619, 76645) | AI_003 | **needs dump** (B2) |
| 472 ShadowFlameApparition, 521 AncientCultistSquidhead | 86 | `direction` always (72289, 72293; 73051, 73055); `spriteDirection` (72297, 73059); `rotation` (72303, 73061) | aiStyle 86 block (37618-37877): `direction` at 37668 (inside the `localAI[0] == 0` branch that calls `TargetClosest()` first, which sets `direction`: AI-written first) and 37728 (not checked whether a `TargetClosest` precedes it); `spriteDirection` and `rotation`: no reads in the block | `direction`: **needs dump** (B1). `spriteDirection`, `rotation`: draw-only |
| 390 ScutlixRider | 75 | `localAI[3]` only inside `IsABestiaryIconDummy` (72706, 72709) | none (AI reads `localAI[0..3]` as NPC indices, 36336-36356, but those are AI-written) | **draw-only** (bestiary icon) |
| 516 SolarFlare | 9 | `localAI[1] = 1` once (71657) | aiStyle 9 block (21467-21670): no `localAI` reads | **draw-only** |
| 121, 660 Slimer, QueenSlimeMinionPurple | 14 | `localAI[0] = 1` once (74963-74966) | aiStyle 14 block (22975-23625): no `localAI` reads | **draw-only** |
| 221 Squid | 18 | `localAI[0] = 0` when `localAI[2] == 1` (74914) | aiStyle 18 block (24292-24546): `localAI[0]` only written (24452) | **draw-only** |
| 144 MisterStabby | 38 | `localAI[3]` cycle (74248, 74259) | aiStyle 38 block (29197-29355): reads `localAI[2]` only | **draw-only** |
| 357, 374, 448, 484, 485, 486, 487, 606 (worms, critters) | 66 | `localAI[0]` (72039, 73724, 73765, 73770, 73780, 73821, 73826); `rotation` (72042, 73727, 73764, 73769, 73783, 73820, 73825) | aiStyle 66 block (34606-34701): reads `localAI[1]` only | `localAI`: **draw-only**. `rotation`: not checked (AI_006 reads `rotation` 4 times; not yet matched to these types) |
| 488 TargetDummy | 92 | `localAI[0]` timer (71770-71778) | no aiStyle 92 block in `AI()` and no AI_092 method in the scan. `StrikeNPC_Inner` 82272 writes `localAI[0]` of another NPC for types 438/379 only | **probably draw-only**; to confirm |
| 153, 154 aiStyle 39 tail (ShadowFlame, IceTortoise) | 39 | `rotation`, `spriteDirection`, `frameCounter` (writer lines not listed here) | aiStyle 39 block (29356-29882): no `localAI` reads; `rotation` reads not checked | **not checked** (B6) |
| 656 (in the `case 22:` switch) | (aiStyle 22 switch) | cross-NPC write: `Main.npc[ai[2]].localAI[2 or 3]++` (70340-70347) | parent's AI reads `localAI[2..3]` in the idle-pet code (AI_007 `AttemptToPlayIdleAnimationsForPets` 56389-; 56421 reads `localAI`) | **new candidate, not in the audit**: a write into another NPC's AI state; check whether the parent reads it (dump) |

Answers to the open questions:
- **668's pixel branch:** the `frame.Y = num289 * num` branch at 67755 belongs to case 657 (the other Deerclops-like
  type), not 668. Case 668 writes the index in every branch (67719), with no `num` factor. So 668 and 576/577 use the
  index form on the client too: `GetMeleeCollisionData`'s 15/16 comparisons compare the same kind of value as the
  server. The audit's client-pixel concern does not apply to these three types.
- **B1 and B2 are not settled by the scan.** The per-tick dump (step 2) decides them.

Rows that are "sim needed" so far (for step 3, before the dump): 576, 577 (`frame.Y` state machine), 668 (`frame.Y`,
`frame.Width`), and provisionally 430-436, 591, 494, 495 (`spriteDirection`). The direction rows (620, 461, 586, 469,
472, 521) and the 656 cross-write wait for step 2.

Step 2 (active fixture) and step 3 (`npc/frame_sim.rs`) are not started in this step.

### 7c part 2 status (2026-12-07, after `f967c81`): frame_sim part 1 done; the rest of the set and the flag are not

**Done**
- `npc/frame_sim.rs` (new, `f967c81`): `apply(&mut NpcRecord)` is the one dispatch point; ported with the vanilla
  control flow: facing and direction for 430-436, 591, 494, 495 (armed zombies: the `ai[2] > 0` branch keeps facing),
  469 (ThePossessed), 620 and 461 (the wet turn and the grounded facing), 586 (wet and grounded), 472 and 521 (aiStyle 86
  direction, with the `spriteDirection` and `rotation` they set from it), and the aiStyle 39 tail for every aiStyle 39
  type except 417 (`rotation` and `spriteDirection` only). 14 Rust tests, hand-traced; `cargo test -p terraria_rs` 1525
  passed.
- Inclusive choices beyond the coordinator's list: the `spriteDirection` and `rotation` writes that sit in the same
  branch as a direction write (620, 461, 469, 472, 521) are ported too.

**Not done (exact)**
1. 576, 577 (DD2 ogres, pristine 68460-68587): the `frame.Y` state machine advancing from its own value, and
   `frame.Y` at the attack frames. The hit box reads `frame.Y` (`GetMeleeCollisionData` 96686-96723).
2. 668 Deerclops (67649-67721): `frame.Y`, `frame.Width = 180` (read by `HoverOverNPCs`), and the attack helpers
   `FindFrame_Deerclops_GetAttack1/2/3Frame` and the state branches.
3. 656 (69502-): the cross-NPC write `Main.npc[ai[2]].localAI[2 or 3]++` (70340-70347).
4. Not ported on purpose (draw-only in the audit): the frame and `frameCounter` writes of all the types above, the
   620/461 out-of-water rotation decay (the `rotation` writes outside the wet branch: 620 at 69371-69381, 461 at
   76312-76322; not a direction write; the dump step should say whether AI reads that `rotation`).
5. The `NPC_FRAME_SIM` flag is not wired: `npc/update/u1_body.rs` `L_FIND_FRAME` still yields `NPC_CALL_FIND_FRAME`.
   Wiring must wait for items 1-3, or flag-on would drop their frames.
6. Checks (part 3) not run: the server and host builds, the oracle run with the flag, the per-type `NPC_FRAME_DUMP`
   comparison, the gameplay test against `reports/gameplay-vanilla/`.

**Handoff.** Next: port 576/577, 668 and 656 into `frame_sim.rs` (same pattern, one arm each in `apply`), with their tests.
Then wire the flag in `L_FIND_FRAME` (no yield when `NPC_FRAME_SIM=1`; `apply(&mut state.record)`; flag off unchanged),
then run the checks in item 6 and record the results here. Source for the cases: `pristine/Terraria/NPC.cs`.

### 7c part 2 status (2026-12-07, after `b99cc66`): 576/577, 668 and the flag are in; 656, 620/461 rotation and the dump comparison are not

**Done**
- `ca1eff3` `npc/frame_sim.rs`: 576/577 (DD2 ogres, NPC.cs 68460-68587): the `frame.Y` state machine advancing from its
  own value, index form, `frameCounter` as vanilla. `frame.Width = 80` is not written (draw-only; see caveat). 668
  (Deerclops, 67649-67721): `frame.Y` with the three attack helpers (`_deerclopsAttack1/2/3Frames`, 6617-6633) and the
  walk; `frame.Width = 180`. `apply` now returns `true` for a 668 walk step to frame 4 or 9 (vanilla's
  `SoundID.DeerclopsStep`, 67715). `covers(type, aiStyle)` and `enabled()` (`NPC_FRAME_SIM=1`). 9 new tests;
  `cargo test -p terraria_rs frame_sim`: 23 passed.
- `b99cc66` wiring: `npc/update/u1_body.rs` `L_FIND_FRAME`: with `NPC_FRAME_SIM=1` and `covers(...)`, `apply` runs
  natively (the managed `FindFrame` call is skipped); the 668 step yields presentation `npc_family_id(123, 7)` = 12307,
  played by `csharp/common/PortDiag/NpcStyle123.cs` (`SoundID.DeerclopsStep` at `npc.Bottom`). Every other type, and
  656, keeps the managed call. Flag off: unchanged.

**Items not done (exact reasons)**
- **656 (item 3): not ported.** The write `Main.npc[(int)ai[2]].localAI[3]++` / `[2]++` (NPC.cs 70340-70347) is inside
  the 656 idle-pet branch of `FindFrame` (`ai[0] == 22`, roughly 70280-70360). That branch reads `Main.rand` (the
  `num106` pick, 70326), reads the parent's `localAI[2/3]` (70299-70300), and makes `EmoteBubble` presentation
  (70180-70195). `frame_sim::apply` is a pure record function; a cross-NPC write needs a service yield in the
  state machine (the pattern is `ai_051`'s service 5105). So 656 keeps the managed `FindFrame` call under the flag
  (`covers` is false for 656), and the parent's localAI counts are unchanged.
- **620/461 out-of-water rotation decay (item 4): not in the sim set.** The decay (NPC.cs 69371-69381 for 620,
  76312-76322 for 461) is read by no gameplay code: AI_107 (620) and the aiStyle 3 block for 461 do not read
  `rotation` (`rotation +=` at 63669 is type 546; 59507-59523 are types 185/428; 57152-57169 are type 471); the hit box
  (`GetMeleeCollisionData`) does not read it for these types; `GetBossHeadRotation` reads it for 68/262 only; the trail
  code (`UpdateNPC_UpdateTrails`, 92081) is gated by `NPCID.Sets.TrailingMode`, where 620 is mode 7 (no branch) and 461
  is not listed. So it stays out.
  **Caveat (visual, to decide):** the snapshot carries the un-decayed `rotation` to draw under the flag. Draw-time
  `FindFrame` must apply the decay itself for the picture to match vanilla; this is not checked yet (see the dump item).
- **Dump comparison (item 6, `NPC_FRAME_DUMP` on vs off): not run.** `RunFindFrameDumped` wraps only the managed
  `FindFrame` call, so with the flag on the "after" line is never written for the covered types. The on-side dump
  needs native emission (a presentation carrying the after values, or a dump in `finish`). No spawn-near-player hook
  was added either.
- **Other gaps the flag does not change:** `frame.Width = 80` of 576/577 (draw-only in the audit), but
  `HoverOverNPCs` reads `frame.Width/Height/Y` for every NPC (43907-43918): the 576/577 hover box differs under the flag
  until `frame.Width` is ported. Native AIs that read `frame_y`/`frame_counter` (`npc/ai_001.rs`, `ai_006.rs`,
  `ai_007/states.rs`, `ai_078.rs`) are not covered, so their types keep the managed call.
- The contact `S_FRAME_Y` (`NpcUnit8Contact.cs` 75-79) reads the managed `frame.Y`; the record is written back to the
  managed NPC after the update (`NpcBridge.cs` 383), so the flag-on value reaches it at the end of each NPC update.

**Checks (2026-12-07, after `b99cc66`)**
- `cargo test -p terraria_rs`: 1534 passed, 0 failed (1525 before, +9).
- `tools/build-server.sh`: errors=0 (`csc exit=0 errors=0 warnings=709`); `tools/build-host.sh`: errors=0.
- Short oracle, slot 1, census, 400 requested (ran 518 ticks), `NPC_LIVE=1 NPC_FRAME_SIM=1` + the module flags
  (`reports/run-server-117804.log`): no exception lines, `[SIM] unhandled=0`, `[NPC] managed=0 failures=0`.
  Caveat: `run-oracle-server.sh` does not print `NPC_FRAME_SIM` in `[run-config]`, so the flag is confirmed only from
  the environment, not from the run-config line.
- Gameplay test, port with `TILE_GRID_SHADOW=1 NPC_FRAME_SIM=1` + the module flags, 7000 ticks, slot 1, wall 315 s,
  not capped (`reports/run-server-117981.log`; traces `reports/gameplay-port/port-7c2.{jsonl,txt,runlog}`):
  path PASS 6998/6998 (worst 0.00 px); item use PASS 6998/6998; deaths PASS 2 and 2; tiles PASS 111/111; damage PASS
  1877 and 1877; npcSpawn PASS 35 (36..57); npcDeath PASS 34 (35..56); projSpawn PASS 38 (38..46); itemSpawn PASS 578
  (515..1177). **RESULT: PASS.** The scripted run has no DD2 ogre or Deerclops, so this shows no regression for the
  scripted path, not that 576/577/668 were exercised.

**Remaining (exact), in order**
1. Native dump for the covered types (so `NPC_FRAME_DUMP` on vs off can be compared on `frame_y`, `frame_counter`,
   `frame_width`, `sprite_direction`, `direction`, `rotation`). Needed before the flag is the default.
2. Draw-time decay of `rotation` for 620/461 out of water (or put the decay in `apply`): decide with the dump.
3. `frame.Width` of 576/577 (the hover box) and the `HoverOverNPCs` check.
4. 656 idle-pet branch and its cross-NPC write (service yield + `Main.rand` + `EmoteBubble`), then remove 656 from the
   managed-call exception.
5. Coverage of the scripted scenario does not reach 576/577/668: an interaction fixture (player near them) is needed
   for a real gameplay check of those types.

**Handoff.** Start at item 1. The dump hook is `csharp/common/PortDiag/NpcFrameDump.cs`; the native path needs an
emission point in `L_FIND_FRAME` (`u1_body.rs`) that reads the record after `apply`. Keep the flag-off path unchanged.

## 7c part 2 status (2026-12-07, after `a1aa951`): steps 1, 3, 5 and 6 done; 656 (step 2) and the on/off fixture (step 4) not

**Done**
- **Step 1, 576/577 `frame.Width` (`a6c2042`):** `dd2_ogre` writes `frame.Width = 80` first, as vanilla (NPC.cs 68464),
  so `HoverOverNPCs` (43907-43918) reads the same box under the flag. Test `ogre_sets_frame_width_80_on_every_state`.
- **Step 3, native dump (`a1aa951`):** with `NPC_FRAME_DUMP=<path>` the native path (`frame_sim::dump`, called from
  `L_FIND_FRAME` in `u1_body.rs` around `apply`) writes the same JSON line as `NpcFrameDump.cs` (`before` and `after`,
  same fields, same default type list and `NPC_FRAME_DUMP_TYPES`). Tick = `ctx.input.game_update_count`. So on and off
  can be compared line by line. The managed "before"/"after" lines are not written for covered types under the flag.
- **Step 5, 620/461 draw-time rotation decay (7c drawing to-do):** the sim does not apply the out-of-water decay of
  `rotation` for 620 (NPC.cs 69371-69381) and 461 (76312-76322), because no gameplay code reads it. **The 7c drawing
  must apply that decay itself**: draw-time `FindFrame` works from the snapshot's un-decayed `rotation`, in water and
  out of it as vanilla does. Without it the picture of these two types differs from vanilla.
- **Step 6, checks:** `cargo test -p terraria_rs`: 1535 passed, 0 failed. `tools/build-server.sh` errors=0
  (`csc exit=0 errors=0 warnings=709`); `tools/build-host.sh` errors=0. `tools/run-oracle-server.sh` now prints
  `NPC_FRAME_SIM` in `[run-config]` (`cd5f861`, new file + mv).

**Not done (exact)**
- **Step 2, 656 (not ported; stopped on scope, no pump change needed).** The idle-pet write sits in the `CanTalk &&
  ai[0] == 16/17` branch (NPC.cs 70194-70360) of the shared town-NPC frame block (case list 637, 638, 656, 663, 670,
  678-684, from 69515). Dropping 656's managed fallback needs more than the write: every 656 branch of that block that
  moves `frameCounter`, `frame.Y` or the parent's counters must run natively, or the emote timing changes. The cross-NPC
  part is doable with the existing pattern: a service pair (read `Main.npc[ai[2]].localAI[2]` and `[3]`, and increment
  one of them) with host handlers in `csharp/common/PortDiag`, the draws by `rng.next_max` (the same draw order as
  vanilla: the loop, then `SelectRandom(38, 37, 36)`), and `EmoteBubble` as a presentation. This is a new service
  family, which is why it is not done in this step. Decision for the next step: port the whole 656 branch of the
  shared block (it also covers 663 and 670 if they are added later), or keep 656 on the managed call.
- **Step 4, interaction fixture and on/off comparison (not run).** The census fixture has no player contact, so the
  fixture hook (spawn each covered type next to the scripted player for a few hundred ticks, on the oracle slot copy),
  the per-tick comparison of the sim-set fields and the gameplay outcome on vs off are still to do. The native dump
  from step 3 is the on-side data for it.
- **`frame.Width` for 668 and the hover box:** already `180` in `deerclops`; no change needed.

**Checks (after `a1aa951`)**
- **Gameplay test (plan 64): PASS with `NPC_FRAME_SIM=1`** (corrected 2026-12-07). The earlier FAIL (`port-7c3on`,
  `port-7c2off`) was a harness error: those runs left out `PLAYER_CENSUS=1`, so the scripted scenario never ran (their
  server logs have no `PLAYER-CENSUS` lines). Rerun with the census, slot 1, build 73946628b382, `TILE_GRID_SHADOW=1
  NPC_FRAME_SIM=1` + the module flags (`reports/gameplay-port/port-7c3fix.jsonl`, server log `run-server-127654.log`):
  path 6998/6998 (worst 0.00 px), item use 6998/6998, deaths 2/2, tiles 111/111, damage 1877/1877, npcSpawn 35,
  npcDeath 34, projSpawn 38, itemSpawn 603: RESULT PASS. The scripted run does not reach 576/577/668, so those need the
  interaction fixture (step 4).

**Handoff.** Step 2 (decide: whole 656 block natively, or 656 on the managed call with the note above). Then
step 4: the interaction fixture (a PortDiag hook behind `NPC_FRAME_DUMP`, a spawn next to the scripted player), two
oracle runs on slot 1 with and without `NPC_FRAME_SIM=1`, same seed, comparing the sim-set fields per tick and the
gameplay outcome. Step 7's 7c drawing to-do must carry the 620/461 decay (above).

## 7c part 2 status (2026-12-07, after step 4): the minimal simulation frame update is done

**Decision on 656 (coordinator, 2026-12-07).** Type 656 stays on the managed `FindFrame` call even under `NPC_FRAME_SIM=1`.
Its write (`Main.npc[ai[2]].localAI[2 or 3]++`, NPC.cs 70340-70347) sits inside the shared town-NPC block (case list 637,
638, 656, 663, 670, 678-684, from 69515); porting it needs the whole block native, so it is not ported now. Keeping the
managed call is exactly vanilla. `frame_sim::covers` stays false for 656.

**Done**
- **Step 4, interaction fixture (`NPC_FRAME_FIXTURE=1`, `csharp/common/PortDiag/NpcFrameFixture.cs`, called from
  `NpcBridge.AiCensusTick`):** from tick 200 (`NPC_FRAME_FIXTURE_START`) it spawns the covered types next to the
  scripted player, 6 per batch, each batch 300 ticks (`NPC_FRAME_FIXTURE_LIFE`), then despawns everything it spawned
  and any NPC created meanwhile (worm and boss children). Covered set: 23 types (430-436, 591, 494, 495, 469, 620, 461,
  586, 472, 521, 576, 577, 668, and the aiStyle 39 types 153, 154, 496, 497). It logs the player and every active NPC per
  tick to `NPC_FRAME_FIXTURE_LOG`. No types were blocked: all 23 spawned. 494 and 495 were alive for 186 and 179 ticks
  (they died in the window); the other 21 for the full 300.
- **Step 4, comparison (`tools/frame-fixture-compare.py`):** NPC_FRAME_DUMP "after" lines, keyed by tick, who and type:
  direction, spriteDirection, rotation for the 20 types, and frame.Y, frameCounter, frame.Width for 576, 577, 668.
  Gameplay from the fixture log: player path and life per tick, NPC set and each NPC's position, velocity, life and
  direction. Both runs slot 1, `PLAYER_CENSUS=1 TILE_GRID_SHADOW=1` + the module flags, 1800 ticks, same world and
  scripted run, absolute paths in `scratchpad`.
- **Bug found by the first on/off comparison, and fixed in `frame_sim` (not vanilla):** 27 mismatches of `rotation` for
  461, from the out-of-water decay. Vanilla decays `rotation` for 620 and 461 out of water (NPC.cs 69371-69381 and
  76312-76322: wrap above 3.14, zero inside 0.01, else x0.9); the port did not. The next wet turn blends from that value,
  so the error persisted. Fixed by `out_of_water_decay` in `frame_sim.rs`, called for 620 and 461 out of water, with a
  unit test. The 7c drawing no longer needs its own decay: the snapshot's `rotation` is already vanilla's.
- **Result (final ON run `reports/run-server-130505.log`, OFF run `reports/run-server-129683.log`):**
  frame fields: 19,995 values over 6,665 (tick, who, type) keys, **0 mismatches**, 0 keys only on one side.
  Gameplay: 1,201 ticks, player path 0 bad (0 px), player life 0 bad (life lost 180 on both), NPC set 0 bad ticks,
  NPC state 0 bad. **RESULT: PASS.**
- **Checks:** `tools/build-server.sh` errors=0 (`csc exit=0 errors=0 warnings=709`); `tools/build-host.sh` errors=0;
  `cargo test -p terraria_rs` 1536 passed, 0 failed (frame_sim 25 passed).
- **Not rerun:** the 7000-tick scripted gameplay test after the decay fix (the fixture covers 620/461 with flag on and
  off; the scripted run does not reach them). The last full scripted PASS with the flag is `reports/run-server-127654.log`
  (before the decay fix).

**Handoff.** 7c part 2 is done (the flag, the frame update, the dump, the fixture, the on/off check). Next: 7c drawing,
NPC draw at draw time from the snapshot (plan 69, 7c audit): the frames and `frameCounter` of the covered and draw-only
types are computed at draw time, with the rotation already decayed by the sim as above. 656 remains a managed exception
until its town-NPC block is ported (the decision above).

**frame_sim note (2026-12-07, the `ai[0]` 16/17 counters): what must move into frame_sim when managed FindFrame is
retired for the town types** (NPC_FRAME_SIM extended, or step 10). The 16/17 branch (NPC.cs 70297-70347, `talk_pair` in
`npc_frame.rs`) writes the neighbour's `localAI[2]` or `localAI[3]` (`Main.npc[ai[2]]`, never this NPC's), and its side
draws (`Main.rand.Next(2)` in the loop) pick which one. Those counters are simulation state: AI_007 reads them for gameplay
(so the bumps, with their side draws on the simulation stream, belong in frame_sim, not in the presentation):
- 54247-54249: `localAI[3]` countdown;
- 54390 and 54404: `localAI[3] == 0` checks (the wander and idle choices);
- 54599-54662: the walk, drown and position timers (`localAI[3]` reads and writes);
- 54851-54857: the `localAI[2]` stuck counter (`>= 30`);
- 55907-55915: AI_007 seeds the counters (`Main.rand` draws).
Until then the simulation keeps running the managed FindFrame for the town types (they are not in NPC_FRAME_SIM), so the
bumps happen in the sim, and the presentation only reads the counters from the snapshot (7c part 4, the overlay removal
below). The emote ids (`SelectRandom`, `PickNPCEmote`) are presentation draws; only the side draws change the counters.

## 7c part 3 status (2026-12-07): design and the first frame batch; the draw path, the probe checks and the rest not done

**Design (decided here; no decision of the user changes).**
- **Where draw-time `FindFrame` lives:** `trs_present::npc_frame` (presentation), one `advance(input, state)` with a case
  group per arm, the vanilla type lists as the keys (mod-readiness rule 3). Groups not yet ported return `false`, so the
  caller keeps the old path for them. The frame counts come from `trs_present::npc_frame_count`, generated from pristine
  `Main.cs` `npcFrameCount` by `tools/gen-npc-frame-count.py` (697 types, `--check` mode).
- **Presentation state per NPC:** `FrameState { frame (index), frame_counter }` in a table keyed by NPC slot; it is reset
  when the slot's NPC changes (spawn, or another type in the slot). Index units (`num` = 1), as in `frame_sim`.
- **Snapshot reads:** `velocity` (v2, present) and `ai_action` for the walk group. `ai_action` is **not** in
  `EntitySnap` v2: `AI_001_Slimes` sets it (NPC.cs 61035-, `aiAction = 1` at 62419), so the slime's frame needs it. Adding
  it is a snapshot layout change: version 3 in `sim/snapshot.rs` and the C# packer (`SimHost` in `host/`, through
  `tools/rewriter`). **Not done in this step**; the check below passes it from the record instead.
- **Frame_sim fields:** the gameplay-read fields (the audited 6 direction types, 576/577/668 hit frame and width, the
  aiStyle 39 tail) keep coming from the snapshot's simulated values; the draw-time code does not recompute them. Draw-only
  fields (`frame`, `frame_counter` of the types in `advance`) are computed here.

**Done**
- `tools/gen-npc-frame-count.py` and `trs_present/src/npc_frame_count.rs` (697 entries; `--check` up to date).
- `trs_present/src/npc_frame.rs`: the walk group of `case 1:` (21 types: 1, 16, 59, 71, 81, 138, 147, 183, 184, 204, 225,
  333-336, 535, 537, 658, 659, 667, 676) and the flyer frame of `case 2:` (9 types: 2, 169, 190-194, 317, 318). Four unit
  tests (slime wrap at 8 ticks, walk and jump step counts, flyer step, unlisted type and unloaded sheet).
- `cargo test -p trs_present`: 122 passed, 0 failed.

**Not done (the rest of 7c part 3), in order**
1. `EntitySnap` v3 with `ai_action` (and the frame-count check of the layout), `SimHost` packer through the rewriter; the
   version check in `sim/snapshot.rs`.
2. Draw path: `DrawNPCDirect`'s general path into `trs_present` (texture `Images/NPC_<type>`, source rect from the frame,
   origin, scale, rotation, `spriteDirection` flip, colour from `Lighting.GetColor`, `GetAlpha`/`GetColor`, `gfxOffY`).
   The vanilla path is per type inside one `switch` (Main.cs 23228-26700): the generic draw is `default:` of the big
   switch at 24380-; NPC 1 is in the `GetAlpha` + `GetColor` double draw (25840-25843). Not mapped beyond that.
3. The record check: NPC 1, 2, 668, 677 are recorded in `DRAW_RECORD` (7a); the port's draw list is not produced yet, so
   no comparison exists. The probe needs a state dump for NPCs (as `DRAW_CHECK` does for dust), and the aiStyle 1/2/3
   cases added to `npcTypes`.
4. The frame-sequence check: vanilla's `FindFrame` for N ticks from a seeded state in the probe, the port's `advance` on
   the same sequence (frame index, `frameCounter`), per type. Not run.
5. 668 (Deerclops) and 677 (Faeling) special draws; the fighter (case 3) group and the other aiStyle groups.

**Numbers:** unit tests only. Draw-list mismatches: not measured (no draw list). Frame-sequence mismatches: not measured.

## 7c part 3 status (2026-12-07, after step 3b): snapshot v3, the generic NPC draw and two checks; Deerclops and the type batches not done

| Step | State | Commit |
|---|---|---|
| 1. Snapshot v3: `EntitySnap.ai_action` (NPC `aiAction`), `SNAP_VERSION` 3, the C# packer (`SimHost.NpcRow`) and its version check | done | `3fde73c` |
| 2. Generic NPC draw (`trs_present::npc_draw`): the `default:` branch of `Main.DrawNPCDirect` for common NPCs, `GetAlpha`/`GetColor` (generic and type 1), `NPCAddHeight` | done | `c1ccc71`, `7bcae3e` |
| 3a. Draw list vs `DRAW_RECORD` (probe dumps the state each draw reads) | done for 1, 2, 16, 169 | `7bcae3e` |
| 3b. Frame sequence vs vanilla `FindFrame` (types 1 and 2, 120 ticks each) | done | `2f36ea0` |
| 4. This status, the Handoff, the CLAUDE.md pointer | done | (this commit) |

**Checks and numbers (2026-12-07).**
- Snapshot: `cargo test --release -p terraria_rs`: 1536 passed. `trs_present` 126 passed (incl. the new NPC draw and `NPCAddHeight` tests); `trs_client` passes. `tools/build-server.sh` and `tools/build-host.sh`: errors=0 (warnings unchanged in kind). Layout `[SIM] layout ok: ... entity=128/128` (was 124). Oracle run, The_Dope_Base, 600 ticks, slot 1 (`ORACLE_SLOT=1`, the sandbox copy; the real save's checksum was unchanged before and after): `ticks=718 unhandled=0`, `snapshot sweep: ticks 718, rows 13348, mismatches 0`. The run-config line shows `SIM_LIVE=1 SIM_EFFECTS=1` only (the module flags were unset, as the sweep needs only the interface).
- Draw list (`tools/npc-draw-compare.py` on the probe's `DRAW_RECORD` and `examples/npc_draw_check`): npc 1 (aiStyle 1, two draws), npc 2 (aiStyle 2, one), npc 16 (aiStyle 1, scale 1.25, two), npc 169 (aiStyle 22, one): **5 draws, 0 mismatches** in texture, source, position, rotation, origin, scale, colour and effects. Not compared: 668 (Deerclops, 1 record draw) and 677 (Faeling, 22 record draws): their draw functions are not ported (count shows as 23 missing draws). The first run's 169 mismatch (8 px in y) was the check passing `num47 = 0`; `npc_add_height` (vanilla `NPCAddHeight`, which gives 169 a height of 8) fixed it in the check, not in the port's draw.
- Frame sequence (`examples/npc_frame_check` on the probe's `[frame-seq]` lines): type 1 (walk group) and type 2 (flyer group), 120 ticks each, velocity and `aiAction` scripted per tick: **240 ticks, 0 index mismatches, 0 frameCounter mismatches, 0 not handled**. The index does change within the run (the jump at ticks 30-37 for type 1), so the check is not vacuous.
- Probe: the 7a probe (`csharp/spike/headless/DrawRecordProbe.cs`) now also dumps `[draw-state]` (the state each NPC draw reads, read after `SetFrameSize`), adds cases 16 and 169 (their `npcTypes` entries), and prints `[frame-seq]`. Built with `tools/build-draw-probe.sh`; run offscreen in `<scratchpad>/probe7c3` (a copy of the 7a run folder with its own XDG paths; the real save and the sandbox untouched).
- Lighting stub: no lights, so `Lighting.GetColor` at the NPC centre is `(0,0,0,255)` for every case; the port takes the same value as input.

**What the generic path covers (`npc_draw::generic_draw`).** Position (`position27`, the same float operation order), `halfSize`, the frame rectangle, `spriteDirection` flip, `GetAlpha(light)` and, when `color` is set, `GetColor(light)`, in vanilla's call order. Inputs, not read from the snapshot yet: `light` (the lighting at the centre), `num45`-`num47` (`num47` from `npc_add_height` plus the per-type `num46`/`num47` switch), `shimmer`, the buff tint (`GetNPCColorTintedByBuffs`: identity for these NPCs; no buff flags in the snapshot). `GetAlpha` and `GetColor` have type-specific returns (25, 30, 59, 60, 402, 484, 542-545, 681, 694, and the type 1 `ai[1]` cases); the covered types do not reach them with the seeded state, but that is not proved for every state.

**Not done (the rest of 7c part 3), in order.**
1. **Deerclops (668)**: `DrawNPCDirect_Deerclops` (pristine `Main.cs` 26736-26822) and `DrawNPCDirect_DeerclopsLeg` (26823-). Called from the `case 668:` of the big type switch (Main.cs 24480, next to `case 677:`). Needs the snapshot's `localAI` and the leg state; the 668 record draw (1) is the check.
2. **Faeling (677)**: `DrawNPCDirect_Faeling`: 22 record draws; positions in the probe come out far off screen (7a note), so the check needs a better fixture first.
3. **Other special draws in `DrawNPCDirect`** (each is a batch of its own; names and line ranges from pristine `Main.cs` 22742-26736): the `aiStyle` 13 chains (`DrawNPC`'s chain sprites, 23228-23400 area, e.g. types 56, 175, 259, 260), `type == 327` (Pumpking cloak), `type == 371 || 454-459 || 621-623` (a separate generic position), `549`, `636` (`DrawNPCDirect_HallowBoss`), `416`, `399`, `94`, `125-131`, `417`, `419`, `418`, `516`, `420/421/423/424`, `662`, `518`, `676/681` (the portrait and bestiary branch), the `aiStyle` 7 extras (`DrawNPCExtras`), the `aiStyle` 25 sparkle (`DrawPrettyStarSparkle`), the `after` chain (types 247/248, 24, 639-652, 134-136, 125, 139, 127, 131, 120, 137/138, 327, 325, 345, 355, 358, 654, 653, 82, 253, 245, 246, 249, 383, 381, 382, 520, 386-389, 4, 437, 471, 477, 479, 472, `aiStyle` 87), the glow-mask switch (`GlowMask[...]` for about 40 types, 26184-26700), `GetAlpha`/`GetColor` special returns, the `confused` draw, the `NPC_SlimeItem` draw (`DrawNPC_SlimeItem`, for `SlimeCanContainItems`), and the `nameOver` state update at the top of `DrawNPCDirect` (presentation state, not drawn).
4. **Frame sequence for the other groups**: case 3 (fighter) and the other `aiStyle` groups of `FindFrame` (the 7c audit's list); the flyer group's rotation and `spriteDirection` writes (drawn at draw time too, per the step 2 note).
5. **Inputs to read from the snapshot**: `shimmer` (`shimmerTransparency` is not in v3), `light` (lighting at the centre comes from `trs_world::light` at draw time, not from the snapshot), the NPC buff flags (for `GetNPCColorTintedByBuffs`), `aiStyle` and the town flags (`npc_add_height`'s tail).

**Next batches (for the user's order).** The generic path covers the common NPCs with no type-specific draw; the next useful batch is the glow-mask group (the biggest share of the NPCs that the generic path does not cover; about 40 types in the `GlowMask` switch), then Deerclops and Faeling (the user's named cases), then the `aiStyle` 13 chains, then the rest of the list above. Record each batch's types in the table above and check it with `DRAW_RECORD` as in 3a.

## Handoff (2026-12-07, after 7c part 3 step 3b)

- **Done:** snapshot v3 (`3fde73c`), generic NPC draw and `NPCAddHeight` (`c1ccc71`), the draw-list check for 1, 2, 16, 169 (`7bcae3e`, 0 mismatches), the frame-sequence check for types 1 and 2 (`2f36ea0`, 0 mismatches over 240 ticks), this status.
- **Commands:** `tools/build-server.sh`, `tools/build-host.sh`, `tools/build-draw-probe.sh`; `cargo test --release -p terraria_rs -p trs_present -p trs_client`; the draw check: `cargo run --release -p trs_present --example npc_draw_check -- <probe run log>` then `tools/npc-draw-compare.py <DRAW_RECORD jsonl> <its stdout> "npc 1" ...`; the frame check: `cargo run --release -p trs_present --example npc_frame_check -- <probe run log>`. The probe run: the run folder as above, offscreen, `DRAW_RECORD=<run>/record.jsonl`; the run log holds the `[draw-state]` and `[frame-seq]` lines.
- **Rules that held:** offscreen only, one process at a time, scratch run folder with its own XDG paths, oracle on a slot copy (`ORACLE_SLOT=1`), the real save checked by checksum before and after (unchanged). Killed nothing by name. No push. Nothing staged from `server/`, `host/`, `pristine/`, `terraria-reference`, `reports/`.
- **Open:** Deerclops and Faeling (the draws are not ported), the type batches listed above, the snapshot inputs listed in "Not done" item 5, and the check for `GetAlpha`/`GetColor` type exceptions in a state that reaches them.
- **Decisions for the user:** none new. The 7c audit's split (the frame's gameplay-read part stays in the simulation) is unchanged.

## 7c part 3 status (2026-12-07, after step 5c): Deerclops, the fighter frame group and the GetAlpha exceptions done; Faeling and the batches not

| Step | State | Commit |
|---|---|---|
| 5a. Deerclops (668): `DrawNPCDirect_Deerclops` (pristine Main.cs 26736-26822) in `npc_draw::deerclops_draw`; `DrawNPCDirect_DeerclopsLeg` (26823-26830) in `deerclops_leg` (no caller in pristine: dead code, no visible effect); the probe dumps `ai0`, `ai1`, `localAI3` in `[draw-state]` | done | `0e28b0e` |
| 5b. Fighter frame group (FindFrame `case 3:`, NPC.cs 77275-77320): frame index and `frameCounter` (draw-only), and `spriteDirection` (draw-only in this group, from `direction` while grounded). Types 3, 52, 53, 132, 161, 186, 187-189, 200, 223, 251, 254, 255, 319-321, 331, 332, 342, 536, 590, 691 | done (4 types checked) | `18420e8` |
| 5c. GetAlpha type exceptions 25, 30 (and 665, the same branch), 59, 60, 402, 484, 542-545, 681, 694 | done, unit tests only | `3399d28` |
| 5d. This status, the Handoff, the CLAUDE.md pointer | done | (this commit) |

**Numbers (2026-12-07, probe runs 5 and 6 in `<scratchpad>/probe7c3`, offscreen, one process at a time).**
- Draw list (`npc_draw_check` vs `DRAW_RECORD`, `tools/npc-draw-compare.py`): npc 1, 2, 16, 169 (5 draws, as before), 668 (1 draw), 3, 52, 132, 186 (1 draw each): **11 draws, 0 mismatches**. Skipped: 677 (Faeling, not ported).
- Frame sequence (`npc_frame_check` on `[frame-seq]`): types 1, 2 (walk and flyer, as before) and 3, 52, 132, 186 (fighter), 120 ticks each with scripted velocity (airborne, standing, moving), `aiAction` and `direction` (flipped every 25 ticks, so the walk turns against its velocity): **720 ticks, 0 index, 0 frameCounter, 0 spriteDirection mismatches, 0 not handled**. The index varies within the runs (0, 1, 2), so the check is not vacuous.
- Unit tests: `cargo test -p trs_present`: 137 passed, 0 failed (the Deerclops hit and attack branches, the fighter cycle and turn rules, the GetAlpha exceptions).
- Builds: `tools/build-draw-probe.sh` errors=0; `tools/build-host.sh` errors=0.
- Not run this step: the oracle and the snapshot sweep (no server or snapshot change in this step).

**What the checks do not show.**
- **Deerclops (668):** the record and the check cover the seeded idle state only (`ai[0]` 0, `localAI[3]` 0, frame index 0). The hit flash (`localAI[3] > 0`: the echoes, the `Extra_245` glow), the attack echoes (`ai[0]` 7, 8) and the frame index other than 0 are checked by unit tests only, not against vanilla. A probe fixture with those states would add them (a second 668 mark).
- **Fighter group:** the frame and `spriteDirection` come from the port's own state, seeded from the probe's NPC once per slot. Whether any AI reads this group's `spriteDirection` is not classified (the 7c audit's "spriteDirection reads, unclassified" list); this step keeps the group's facing draw-only as the 2026-12-07 decision says. The types checked are 3, 52, 132 and 186; the others of the group are ported with the same code but not checked.
- **Fighter examples not in this batch:** 21, 31 and 73 sit in another FindFrame block (NPC.cs 69425-69700, the `case 17:`-to-`case 470:` group with its own `num137` body); 430 (armed zombies, and 591) is in the `ai[2]` swing block at 71793-71830, whose facing `frame_sim` owns. Both are the next group.
- **GetAlpha:** the listed exceptions are ported. Other exceptions still missing (the list is in the `get_alpha` doc): type 1's `ai[1]` cases, 147/184, 454-459, 521, 636, 440, 583-585, 516, 522, 523, 395, 519, 370, 658-660, 662, 683, 687, 360, 655, 352, 72, 288, 289, 254-261, 374, 375, 634, 635 and the rest of the function (to NPC.cs 94995). The generic draw must not be used for those types yet. `GetColor` has no exception except type 1 (already in).

**Remaining (in order).**
1. Faeling (677): `DrawNPCDirect_Faeling` (22 record draws; the probe's positions are off screen, 7a note: fix the fixture first).
2. Fighter group, types 21, 31, 73 (the 69425 block, frame part only) and the armed zombies 430-436, 591 (the `ai[2]` swing frames; facing from the snapshot, as `frame_sim` owns it).
3. Deerclops fixture for the hit and attack states (a second 668 mark with `localAI[3]` and `ai[0]` set).
4. The other special draws and GetAlpha exceptions listed in "7c part 3 status (after step 3b)", and the glow-mask group (about 40 types, the next biggest batch).
5. Snapshot inputs still not read: `shimmer`, `light` (lighting at the centre from `trs_world::light`), the buff flags (`GetNPCColorTintedByBuffs`), the town flags of `npc_add_height`.

**Expected engine-design differences and decisions.** None new. The draw-time frame of the fighter group is the 2026-12-07 decision (draw-only fields), and its `spriteDirection` is covered by that decision as well; the open question (any AI read of it) is recorded above.

## Handoff (2026-12-07, after 7c part 3 step 5c)

- **Done:** Deerclops draw and its leg (`0e28b0e`), the fighter frame group and the probe's fighter cases (`18420e8`), the GetAlpha exceptions with tests (`3399d28`), this status.
- **Commands:** as in the previous Handoff, plus `tools/build-draw-probe.sh` after any probe change (`csharp/spike/headless/DrawRecordProbe.cs`). The probe run: copy `reports/draw-probe/Terraria.exe` and `Terraria.pdb` into the scratch run folder, then the run as in plan 69 (7a), with `DRAW_RECORD=<run>/record-N.jsonl`. Checks: `npc_draw_check <run log>` piped to `tools/npc-draw-compare.py <record> <output> "npc 1" ... "npc 186"`; `npc_frame_check <run log>`.
- **Rules that held:** offscreen only, one process at a time, the scratch run folder with its own XDG paths, no real save or sandbox touched. No push. Staging by explicit path (`rust/crates/trs_present`, `csharp/spike/headless/DrawRecordProbe.cs`, this plan, CLAUDE.md).
- **Open:** Faeling, the fighter types 21/31/73 and the armed zombies, the Deerclops hit and attack fixture, the other special draws and GetAlpha exceptions, the snapshot inputs (see the status above).
- **Decisions for the user:** none new.

## 7c part 3 status (2026-12-07, after the batch: Faeling, the second Deerclops, the armed zombies)

| Step | State | Commit |
|---|---|---|
| 1. Faeling (677): the probe's trail fixture fixed (oldPos was zero, so the draws landed far off screen; now a straight trail behind the NPC); `faeling_draw` (DrawNPCDirect_Faeling, Main.cs 26831-26880) with `hsl_to_rgb`; the frame part (`case 677`, NPC.cs 73655-73666, cell row every 3 ticks, draw-only) | done | `3f6c512` |
| 2. Armed zombies 430-436, 591: the swing frames (`ai[2]` > 0, frame 3-6) and then the fighter's walk code (NPC.cs 71793-71865); facing from the snapshot as `frame_sim` owns it. Probe: drawn (430, 591) and frame-sequenced (all 8, `ai[2]` 1-20 scripted) | done for the zombies; **types 21, 31, 73 not done** | `24bc724` |
| 3. Second Deerclops fixture `668h`: hit flash (`localAI[3]` 10), attack with echoes (`ai[0]` 7, `ai[1]` 40), frame index 7 | done | `24bc724` |
| 4. This status, the Handoff, the CLAUDE.md pointer | done | (this commit) |

(The commit subjects say "step 6" for Faeling and "checks 2-3" for the rest; this table is the batch's numbering.)

**Numbers (2026-12-07, probe runs 7-9 in `<scratchpad>/probe7c3`, offscreen, one process at a time; each run `[draw-probe] done`, no draw failure).**
- Draw list (`npc_draw_check` vs `DRAW_RECORD`, `tools/npc-draw-compare.py`): npc 1, 2, 16, 169, 3, 52, 132, 186, 668 (as before), **677 (22 draws), 668h (10 draws), 430 and 591 (1 each): 0 mismatches over 38 draws**. The earlier run's count was 11 draws; the Faeling trail and the Deerclops fixture add the rest.
- Frame sequence (`npc_frame_check`): types 1, 2, 3, 52, 132, 186 (as before), **677 and the zombies 430-436, 591 (120 ticks each): 1800 ticks, 0 index, 0 frameCounter, 0 spriteDirection mismatches, 0 not handled**. The zombies' index changes in the swing (ticks 60-79) and the Faeling's cell row cycles 0-4.
- Unit tests: `cargo test -p trs_present`: 139 passed, 0 failed (the Faeling and zombie groups, the hsl helper is covered by the draw check).
- Builds: `tools/build-draw-probe.sh` errors=0 after each probe change. `tools/build-host.sh` not run (no host or server change).
- Not run: the oracle and the snapshot sweep (no server or snapshot change).

**What the checks do not show.**
- **Faeling's trail (`oldPos`, 60 entries, `TrailingMode` 7):** the port's draw takes it as an input. The simulation keeps `oldPos` (NPC.cs 92076-, the trail update), and the snapshot does not carry it, so the live client cannot draw Faeling through `faeling_draw` yet. The probe's trail is a straight line (the AI's real trail is not in the fixture). Client wiring of 677 needs an `oldPos` snapshot field (variable length, 60 for 677) or a presentation-side history per slot; that is a layout decision, not made here.
- **Faeling's frame index** is checked at its seed (cell row 0) in the draw list and over 120 ticks in the frame sequence; no draw fixture at another row.
- **Deerclops 668h:** the state is one fixture (hit and attack both set, frame 7). A hit-only or attack-only fixture is not separately recorded.
- **Zombies:** the swing is checked at the seeded `ai[2]` 7 in the draw list, and over 1-20 in the frame sequence. The live path needs `ai[2]` in the snapshot (it is not in `EntitySnap` v3); until then the group is not wired.

**Not done (in order).**
1. **Types 21, 31, 73 (and the other types of the NPC.cs 69425-69800 block: the town NPCs, `isLikeATownNPC`).** This block is not a fighter group. It has ai-dependent frames (`ai[0]` 2, 5, 6, 7/19, 11, 20-23, the per-type `num64` switch for 637, 638, 656 and others, `ai[1]` > 30 and > 40 thresholds) and it spawns presentation inside FindFrame: `Dust.NewDust` and `Gore.NewGore` with `Main.rand` (`ai[0]` 6 and 11), `EmoteBubble.NewBubble` (`ai[0]` 11). Those spawns use the simulation's random stream if FindFrame stays in the simulation, and they are visual effects that would need the presentation stream if they move to draw time. A design decision is needed before the port: either the spawns move to the presentation stream with the frame at draw time, or the block stays in the simulation for the types that spawn. Not decided here; no change made to 21/31/73.
2. The snapshot inputs for the zombie group (`ai[2]`) and for the Faeling trail (`oldPos`): layout changes, version bump in `sim/snapshot.rs` and the C# packer through `tools/rewriter`.
3. The remaining special draws and GetAlpha exceptions (the list in "7c part 3 status (after step 3b)"), the glow-mask group (about 40 types), the `aiStyle` 13 chains, and the snapshot inputs (`shimmer`, `light`, buff flags, town flags).

**Expected engine-design differences and decisions.** None new. The draw-time frames of the new groups (the Faeling cell row, the zombie swing and walk, the spriteDirection of the first two) are the 2026-12-07 decision (draw-only fields); the open question about whether any AI reads the zombies' or the Faeling's `spriteDirection` or frame is still not classified (the 7c audit's "spriteDirection reads, unclassified" list).

## Handoff (2026-12-07, after the 7c part 3 batch: Faeling, Deerclops 668h, zombies)

- **Done:** Faeling draw and frame (`3f6c512`), the zombie swing group, the 668h fixture and the zombie cases (`24bc724`), this status.
- **Commands:** `tools/build-draw-probe.sh` after any probe change; `cargo test -p trs_present` (139 passed); the probe run: copy `reports/draw-probe/Terraria.exe` and `Terraria.pdb` into the scratch run folder, then the offscreen run as in plan 69 (7a) with `DRAW_RECORD=<run>/record-N.jsonl`; checks: `cargo run --release -p trs_present --example npc_draw_check -- <run log>` piped to `tools/npc-draw-compare.py <record> <output> "npc 1" ... "npc 430" "npc 591" "npc 668h" "npc 677"`; `cargo run --release -p trs_present --example npc_frame_check -- <run log>`.
- **Rules that held:** offscreen only, one process at a time, the scratch run folder with its own XDG paths and `save`, no real save or sandbox touched, the game processes listed by PID before and after (none left). No push. Staging by explicit path.
- **Open:** types 21, 31, 73 and the town-NPC block (a design decision first: the FindFrame spawns); the snapshot fields `ai[2]` and `oldPos`; the client wiring of 677 and the zombies; the remaining special draws, GetAlpha exceptions and glow-mask batch (see the status above).
- **Decisions for the user:** none taken in this batch. The question for the user is the one in "Not done" 1 (where the town block's presentation spawns run).

## 7c part 3 status (2026-12-07, after the coordinator's decision): the town block is scoped; no code change this step

**Decision (binding, from the user's existing decisions; no new user decision).** Dust, gore and emotes spawned inside NPC
`FindFrame` (draw time) run on the presentation side at draw time, from the presentation stream (the dust and gore pools
in `trs_present`). Covered by the 2026-12-03 expected-difference row in `VALIDATION_RULES.md`, which now names them.

**Scope measured (pristine `NPC.cs` 69425-70570).** The town block is one `case` group of about 1150 lines with about 100
case labels (21, 31, 73 and the other town types, plus the `case 494`/`495`/`541`/`612`/`613` tail at 70571-70748). It is
not one batch: it has per-type `ai[0]` state machines (values 2, 5, 6, 7/19, 11, 20-23 and others, with `ai[1]` > 30 and
> 40 thresholds), per-type `num64` switches (637, 638, 656 and more), `Main.netMode` checks, reads of another NPC (`nPC`,
70181-70185, `EmoteBubble.NewBubbleNPC(..., new WorldUIAnchor(nPC))`), random draws (`Main.rand`, 69822-69832, 69883-69890)
and spawns (`Dust.NewDust`, `Gore.NewGore`, `EmoteBubble.NewBubble`/`NewBubbleNPC`). About 91 lines of it read `nPC`,
`netMode`, `ai[]` or `localAI`.

**Snapshot check (part 2 of the plan's batch).** `EntitySnap.ai` is `[f32; 4]` already (`ai[0..4]`, NPC) and `ai_action` is
in v3, so `ai[2]` needs **no layout change**. The trail side table for Faeling's `oldPos` (and any other trail-drawing
NPC) is still open: no change made.

**Not done, and why.** Stopped before any port: the town block needs the other-NPC read (`nPC`) and the NPC state of
neighbours in the snapshot, and the random spawns need the presentation rng wired into `npc_frame`. That is a design step
with its own probe fixtures (town NPC states from vanilla, offscreen), not one batch. No frames, no checks, no snapshot
change, no builds were run in this step.

**Remaining, in order.**
1. Town block, split by the `ai[0]` branch: first the simple states (the `ai[0] == 23` walk, the `ai[0]` 20-22 table for
   637/638/656 with its `ai[1]` threshold, the `ai[0] == 2` branch), each with its own probe fixture and frame-sequence
   check; types 21, 31, 73 with the `ai[0]` they reach in the fixture. Spawns: presentation rng, drawn in `trs_present`
   at draw time, checked by counts and types (the probe cannot seed `Main.rand` identically on the presentation side).
2. The other-NPC read (`nPC`, 70181-70185): needs the neighbour's position and type from the snapshot (already in
   `EntitySnap` rows; the lookup is the port's job).
3. Snapshot trail table (Faeling `oldPos`, 60 entries for 677): a separate side table, only for NPC types whose draw
   reads `oldPos`/`oldRot`, version bump to 4 in `sim/snapshot.rs` and the `SimHost` packer (`csharp/common/PortDiag/SimHost.cs`,
   project code), layout checks both sides, the snapshot sweep on a short slot-copy oracle run, `tools/build-server.sh` and
   `tools/build-host.sh` at errors=0.
4. The rest of the list in "7c part 3 status (after the batch: Faeling, the second Deerclops, the armed zombies)".

**Numbers.** None this step (no check was run).

## Handoff (2026-12-07, after the town-block scoping)

- **Done:** the VALIDATION_RULES row sentence (dust, gore and emotes in `FindFrame` at draw time), the scoping above, the CLAUDE.md pointer.
- **Open:** the town block (21, 31, 73 and the others, about 1150 lines), the `nPC` read, the trail side table (`oldPos`, snapshot v4). `ai[2]` is already in the snapshot.
- **Commands:** as in the previous Handoff.
- **Rules that held:** no code change, no probe, no oracle run, no process started, no push.
- **Decisions for the user:** none new.

## 7c part 3 status (2026-12-07, parts 1-2): the trail table (snapshot v4) and types 21, 31, 73

| Step | State | Commit |
|---|---|---|
| 1. Snapshot v4 trail side table: `TrailRow` (slot, type, len) and `TrailPoint` (oldPos x, y and oldRot) in one pool, rows in slot order; FFI `trs_sim_snapshot_push_trails`, `trs_sim_snapshot_read_trails`, `trs_sim_trail_layout`; the C# packer (`SimHost.PackTrails`) with the set `TrailReaderTypes`; the layout check covers the two trail structs; the sweep (`SimSnapshotSweep.CheckTrails`) compares every row and point | done | `57e4a19` |
| 2. Faeling (677) draw: its trail comes from the table (`snapshot::trail_of`, the draw check packs the probe's `oldPos` as rows and reads it back by slot); the draw check still passes | done (check only) | `57e4a19` |
| 3. Types 21, 31, 73: the town block's branch they take (NPC.cs 69527-69534 facing, 70089-70093 the `ai[0] == 1001` hold, 70403-70499 idle and walk, 70502-70561 the airborne tail: frame 0 for 21 and 31, 1 for 73); `skeleton_group` in `npc_frame.rs`; the probe's draw and frame-sequence cases; `ai[0]` is an input of the frame group | done | `abcf3fc` |

**Trail table, what it holds.** A row per active NPC whose type is in `SimHost.TrailReaderTypes` (4, 94, 125-131, 137-140, 370,
372, 373, 402, 417-419, 426-428, 439, 440, 471-477, 479, 516, 519, 521-523, 541-546, 551-563, 566-575, 578, 581, 583-585, 618,
620, 657, 661, 677, 685). The list is a hand audit of the draw readers of pristine `Main.DrawNPCDirect` (22742-26718) and
`DrawNPCDirect_Faeling` (26831-26888): each reader's enclosing condition was read, and the aiStyle 87 branch (26451) covers
473-476. Row length: `NPCID.Sets.TrailCacheLength[type]` (402: 36, 519/522/620: 20, 677: 60, 685: 10, the rest 10: the default for
an unlisted type, `NPC.SetDefaults` 8491). The list must follow vanilla's draw code if that changes; a type missing from it has no
trail on the client.

**Numbers (2026-12-07).**
- Trail sweep, 600-tick slot-1 run on `The_Dope_Base` (`reports/run-server-162555.log`): `layout ok ... trailRow=12/12 trailPoint=12/12`,
  `snapshot sweep: ticks 718, rows 13348, trail rows 0, trail points 0, mismatches 0`. The world has no trail NPC, so this run
  checks no trail row.
- Same run with `PLAYER_CENSUS=1 NPC_FRAME_FIXTURE=1 NPC_FRAME_FIXTURE_START=100` (the census fixture spawns the frame-covered
  types, which include 677, 620, 472, 521): `reports/run-server-162772.log`: `ticks 718, rows 5784, trail rows 199, trail points
  1990, mismatches 0`; `unhandled=0`, no exception lines. Build: `rust/target/release/libterraria_rs.so` after `cargo build --release
  -p terraria_rs`; `tools/build-server.sh` and `tools/build-host.sh` errors=0.
- Draw check, Faeling through the table (probe 9 log, `record-c9.jsonl`): `npc 677: 22 draws, 0 mismatches`; the whole list
  (1, 2, 16, 169, 3, 52, 132, 186, 668, 677, 668h, 430, 591) has no mismatch.
- Types 21, 31, 73 (probe 11, `record-c11.jsonl`, `run11.log`): draw list 1 draw each, 0 mismatches. Frame sequence (120 ticks
  each, scripted velocity, `aiAction`, `direction`, and `ai[0]` 0 then 1000-1002 cycling from tick 60 to 99, so the 1001 hold falls
  on grounded ticks 82, 85, 88): index, frameCounter and spriteDirection 0 mismatches, not handled 0 (the hold shows index 14 of
  15 at tick 82).
- Tests: `cargo test -p terraria_rs` (1537 passed, including `a_tick_through_the_ffi` with the trail round trip and
  `trail_tests`), `cargo test -p trs_present` (140 passed, `skeleton_hold_airborne_and_walk_follow_the_town_block`), `cargo test -p
  trs_client` passes.

**The branch of 21, 31, 73, and what it does not do.** The three types are aiStyle 3 (fighters) with `townNPC` false, so
`CanTalk`, `IsTownSlime`, `IsTownPet` are false and `num59`, `AttackFrameCount` and `ExtraFramesCount` are 0. The fighter AI
(`AI_003_Fighters`) sets `ai[0]` only to 0 and to 1000-1299 (the attack hold), so only the grounded `ai[0] == 1001` hold, the
idle and walk branches (grounded, `velocity.X` 0 or not), and the airborne tail run for them. None of these branches spawns dust,
gore or an emote (those are the `ai[0]` 6 and 11 branches). `skeleton_group` returns "not handled" for the other `ai[0]` values
that have their own branch, so a state the fighter AI never sets shows up as a count, not a silent frame. The draw check draws
the seed frame only (frame 0); the frame index is checked in the sequence.

**Expected engine-design differences and decisions.** None new. The draw-time frame of 21, 31 and 73 is the 2026-12-06 decision
(draw-only). The trail table adds no visible change (the trail is read from the same snapshot tick).

## Handoff (2026-12-07, after 7c part 3 parts 1-2: trail table, types 21, 31, 73)

- **Done:** the snapshot v4 trail table with its sweep (`57e4a19`), Faeling's trail read through the table in the draw check,
  types 21, 31, 73 drawn and frame-sequenced at 0 mismatches (`abcf3fc`), this status.
- **Commands:** `tools/build-server.sh`, `tools/build-host.sh`, `tools/build-draw-probe.sh`, `cargo build --release -p terraria_rs`
  (the oracle loads `rust/target/release/libterraria_rs.so`; the build scripts do not run cargo). Oracle: `env SIM_LIVE=1
  SIM_EFFECTS=1 SIM_SNAPSHOT_SWEEP=1 PLAYER_CENSUS=1 NPC_FRAME_FIXTURE=1 NPC_FRAME_FIXTURE_START=100 ORACLE_SLOT=1
  tools/run-oracle-server.sh The_Dope_Base <out> 600` (slot 1 only; `[run-config]` does not print the sweep flag, the
  `[SIM] snapshot sweep:` line does). Probe: copy `reports/draw-probe/Terraria.exe` and `.pdb` into the scratch run folder, run
  offscreen with `DRAW_RECORD=<run>/record-N.jsonl`; checks: `npc_draw_check` and `npc_frame_check` as in the 7c part 3 batch.
- **Rules that held:** offscreen only, one process at a time, the scratch run folder with its own XDG paths, the sandbox read only
  (slot copies), no real save, no push, staging by explicit path. No `server/`, `host/` or `pristine/` file changed (the
  `csharp/common/PortDiag` and `csharp/spike` project code only).
- **Open:**
  1. The live client does not read the trail table yet: a presentation-side consumer (`trs_client`) must build the Faeling
     state from the snapshot's trail rows (the draw itself reads the table through `trail_of` in the check only). 677 on screen
     waits for that and for the user's quiet machine.
  2. The snapshot dump (`SIM_SNAPSHOT_DUMP`) does not carry the trail rows; the sweep reads them through the FFI.
  3. `TrailReaderTypes` is a hand list (see above); a check that it matches the draw readers would catch a drift.
  4. The rest of the town block, by `ai[0]` branch (the ai values 2, 5, 6, 7/19, 9, 10/13, 11, 12, 14/24, 15, 18, 20-23, 25; the
     `CanTalk` branches 3/4/16/17; `ai[0]` 1001 for the town types; `IsTownSlime`; the other-NPC read `nPC`; the `num64` switches
     for 637, 638, 656). Their spawns (dust and gore at `ai[0]` 6 and 11, the emote at 11) need the presentation rng at draw time.
  5. The `spriteDirection` of 21, 31, 73 is written at draw time; the audit's open list ("spriteDirection reads, unclassified") still
     holds for them.
- **Decisions for the user:** none taken in this part.

## 7c part 3 status (2026-12-07, step 1 and the town-block scope): the trail table is generated; the town block is not ported yet

| Step | State | Commit |
|---|---|---|
| 1. Trail-reader table generated (`tools/gen-npc-trail-readers.py --check`): `csharp/common/PortDiag/NpcTrailReaders.g.cs` (the packer's set, `SimHost.PackTrails`) and `rust/crates/trs_present/src/npc_trail_readers.rs` (`is_trail_reader`, with a test). The generator follows the `if` / `else if` / `else` chains and the `switch (type)` case groups of pristine Main.cs `DrawNPCDirect` and `DrawNPCDirect_Faeling` (through its call site at 24466), resolves `rCurrentNPC.aiStyle == K` from pristine NPC.cs `SetDefaults`, and fails on a reader that no type condition restricts | done | `83f8c69` |
| 2. Town block (NPC.cs 69425-70570) | not ported: scoped below | - |

**Numbers (step 1).** 78 types from 63 readers. Against the hand list it was wrong in two places, now fixed by the generator:
- **120 (Chaos) was missing.** Its trail reader is the `else if (type == 120)` branch at Main.cs 26019-26030 (the plan's old note put the 131/137/138 readers at 26026-26045 and did not list 120). With no row, a client would have no trail for it. The snapshot now carries its row (no draw check for 120 yet).
- **472 was extra.** Its `aiStyle` is 86 (NPC.cs 15777-15784), not 87, so the `aiStyle == 87` branch (Main.cs 26445-26452) does not draw it.
- The rest of the list is the same 77 types.

**Sweep after step 1 (slot 1, the census fixture, `The_Dope_Base`, 600 ticks, `reports/run-server-171620.log`):** `layout ok ... trailRow=12/12 trailPoint=12/12`, `ticks 718, rows 5784, trail rows 0, trail points 0, mismatches 0`. The earlier 199 trail rows (`162772`) were all type 472 (ten points each); with 472 gone, no table type is active in the census run, so this run checks no trail row. The trail rows of the census are therefore not a coverage test any more; the draw probe is the check for trail draws.

**Town block, scoped (what the next step has to do).** The block is one `case` group of about 130 types (NPC.cs 69425-69684, the labels 21 ... 684), whose body branches on `ai[0]` and on `CanTalk` / `IsTownSlime` / `IsTownPet`:
- grounded (`velocity.Y == 0`): facing (69527-69534; `IsTownSlime` flips it), `num60` = `npcFrameCount - AttackFrameCount`, then the `ai[0]` branches in this order: 23 (69540), 20-22 (69558, the sitting frame sets with `num64` and the 637/638/656 switches), 2 (69796, the `frame 0` / `num60 - 1` cycle), 11 (69815, the emote at `frameCounter` 20 and 50 and the dust and gore at 50: presentation draws), 5 (69857, hold frame `num60 - 3`; 637 uses 19), 6 (69866, the dust and gore branch), 7/19 (69899, not `IsTownPet`), 9 (69940), 18 (69962), 10/13 (69996), 15 (70017), 25 (70043), 12 (70047), 14/24 (70060), 1001 (70089, done for 21/31/73), `CanTalk` 3/4 (70094, the emote exchange with `nPC`, 70178-70185, a read of another NPC's snapshot row), `CanTalk` 16/17 (70194), and the idle and walk tail (70403-70499) and the airborne tail (70502-70561, `type == 462`, `type == 489/21/31/...`, `flag4`, `type == 638`).
- Needed before any branch can be ported: a generated per-type table for `NPCID.Sets.AttackFrameCount`, `ExtraFramesCount`, `IsTownSlime`, `IsTownPet` (the same pattern as `gen-npc-trail-readers.py`, from `NPCID.cs`), `CanTalk` (town NPC state from the snapshot), and the presentation pool calls for the dust, gore and emote spawns (2026-12-03 row) on the presentation stream.
- Probe: the 11 branch and the 2 and 5 branches are the first candidates (short, and 11 covers the spawns). Each needs scripted `ai[0]`, `ai[1]`, `velocity` and `frameCounter` per tick in the frame-sequence case.

## Handoff (2026-12-07, after 7c part 3 step 1: the generated trail table)

- **Done:** the generated trail-reader table (`83f8c69`), its Rust twin and the test. The hand list and its drift are gone.
- **Commands:** `python3 tools/gen-npc-trail-readers.py --check` (the generator writes both files; run it after a pristine change). Build and sweep as in the 2026-12-07 handoff above.
- **Open:**
  1. The town block (scoped above): the table of per-type sets and the presentation-side spawns come first; then the 11, 2 and 5 branches with probe cases; then the rest by `ai[0]`.
  2. The live client still does not read the trail table (the item from the parts 1-2 handoff).
  3. The census run has no active trail reader now (see the numbers); a trail draw check for 120 is not in the probe.
- **Decisions for the user:** none taken in this part.

## 7c part 3 status (2026-12-07, town steps 1-3): the town-block table, types 22, 38, 107 (ai[0] 0, 2, 5); branch 11 and CanTalk not ported

| Step | State | Commit |
|---|---|---|
| 1. Town table (`tools/gen-npc-town-sets.py --check`, `rust/crates/trs_present/src/npc_town_sets.rs`): one row per type the town block draws (91 types, from the case labels before `int num59 = ...`), with `AttackFrameCount`, `ExtraFramesCount`, `IsTownSlime`, `IsTownPet` from pristine `ID/NPCID.cs` | done | `7f2ca82`, `27d3a00` |
| 2. Snapshot / CanTalk | **not changed.** `CanTalk` = `isLikeATownNPC && aiStyle == 7 && velocity.Y == 0 && !IsTownPet`. `townNPC` and `aiStyle` are per-type constants set in `SetDefaults` (not in the snapshot, which has neither), so the state is derivable from the type with a generated table, or needs a snapshot field (version bump). Only the branches `ai[0]` 3/4 and 16/17 read it; step 3 does not need it. Not done: the choice is for the next CanTalk step | - |
| 3. Town branches: `ai[0]` 0 (idle, walk), 2, 5 and the airborne tail for types 22 (Guide), 38 (Demolitionist), 107 (Goblin Tinkerer) in `npc_frame::advance` (`TOWN_PLAIN_GROUP`) | done for these three types; `ai[0]` 11 not ported | `27d3a00` |

**What is in the port.** `town_plain_group` (npc_frame.rs): facing (`direction`); `ai[0] == 2`: the counter, the hold at the last frame (`num60 - 1`, back to 0 at 5 ticks), the 40-tick wait on frame 0; `ai[0] == 5`: frame `num60 - 3`; `ai[0] == 0`: idle (frame 0) or walk (counter `+2|vx| + 1`, step above 6, wrap at `npcFrameCount - ExtraFramesCount`); airborne: frame 1. `num60` = `npcFrameCount - AttackFrameCount`. Any other `ai[0]` returns "not handled" and leaves the state alone. These three types have no `type ==` test in those branches (checked against pristine NPC.cs 69513-70572; the tests on 637, 638, 656, 489, 140, 534, 632 and 462 are the ones that exclude a type).

**Why 22, 38, 107 and not 17, 18.** The whitelist is the set whose code paths were checked. 17 and 18 are in the block too (their rows exist), but they were not put in the probe; a type joins `TOWN_PLAIN_GROUP` only after the same check.

**Not ported, and why.**
- `ai[0] == 11` (NPC.cs 69815-69856): its dust (`Dust.NewDust` 3 to 6 at `frameCounter` 50), its gore (1 in 30, `Gore.NewGore`) and the emote bubble (`EmoteBubble.NewBubble(89, ...)` at `frameCounter` 20). The dust and gore pools exist in `trs_present`; **there is no emote pool**, so the branch would drop a visible emote. It also draws `Main.rand` for the frame reset at `frameCounter` 100 (1 in 20), so the frame after 100 is random, not exact. Needs: an emote presentation pool, the presentation rng for the reset, and the spawn counts checked by counts and types.
- `ai[0]` 3/4 and 16/17 (`CanTalk`), 6, 7/19, 9, 10/13, 12, 14/24, 15, 18, 25, 1001 (the 1001 hold is the skeleton group's for 21, 31, 73 only): not in this step.
- The idle and walk tail for the other block types (the 489/140/534/632/638/656/462 special cases and `flag4` slimes).

**Checks (2026-12-07).**
- `cargo test -p trs_present`: 145 passed, 0 failed (the new town tests: known values from `NPCID.Sets`, the ai[0] 2 hold, the ai[0] 5 frame, idle, walk, the unported states).
- `tools/gen-npc-town-sets.py --check`: up to date (91 types). `tools/gen-content-sets.py --check`: same (unchanged).
- `tools/build-draw-probe.sh`: errors=0 (after the probe change).
- Probe (`csharp/spike/headless/DrawRecordProbe.cs`, frame-seq for 22, 38, 107 with a town script: walk on the ground 0-29, idle 30-49, `ai[0]` 2 on the ground 50-99, `ai[0]` 5 at 100-109, airborne at 110-119; 120 ticks each). Run offscreen in `<scratchpad>/probe7c4`: XDG paths and `SavePath` in the run folder; the real saves and the sandbox untouched; one process. `npc_frame_check` on the 2520 `[frame-seq]` lines (21 types): **0 index, 0 frameCounter, 0 spriteDirection mismatches, 0 not handled.** The 22 column covers the walk wrap (index 2 to 16, then 2), the idle, the `ai[0]` 2 hold (index 20, then 0), `ai[0]` 5 (index 18) and the airborne frame 1. Negative control: one planted index error (22, tick 89) gives 1 mismatch.
- The earlier town types (21, 31, 73), the walk, flyer, fighter, zombie and Faeling sequences: unchanged, 0 mismatches.
- Not run: the draw list (no draw changed) and the oracle / snapshot sweep (no snapshot change, no server change).

**What this changes on screen.** Nothing yet: `npc_frame::advance` has no caller outside the example (the live client does not call it), so the frames of 22, 38 and 107 are not changed in the running client.

**Remaining, in order.**
1. Emote presentation pool (`EmoteBubble` 89 and the other emotes the town block spawns), then `ai[0]` 11 with its dust and gore on the presentation rng, and the `Main.rand` frame reset for 100+ ticks (counts and types checked). Until then 11 is "not handled".
2. CanTalk: decide the source (a generated per-type flag from `SetDefaults` like the trail table, or a snapshot field with a version bump and an oracle sweep), then `ai[0]` 3/4 (the emote exchange, reads another NPC: needs the neighbour lookup) and 16/17.
3. The rest of the block by `ai[0]`: 6, 7/19, 9, 10/13, 12, 14/24, 15, 18, 25, 1001 for the other types; then the special types (637, 638, 656, 633, 670+ slimes and pets).
4. Wire `advance` into the client's draw path (behind its flag), then the live check.
5. The trail side table's probe for 120 (from the part 1 handoff) and the live client's trail table read (still open).

## Handoff (2026-12-07, after 7c part 3 town steps 1-3)

- **Done:** the town-block row table (`7f2ca82`, `27d3a00`); `ai[0]` 0, 2, 5 and the airborne tail for 22, 38, 107 (`27d3a00`); the probe script and the frame check (0 mismatches on 2520 ticks; negative control caught).
- **Commands:** `python3 tools/gen-npc-town-sets.py --check`; `tools/build-draw-probe.sh`; the probe in a scratch run folder as in 7a (new folder `probe7c4`: copies of `Terraria.exe`/`.pdb` from `reports/draw-probe`, the launcher copied from `probe7c3`, symlinks as there); `cargo run --release -p trs_present --example npc_frame_check -- <run.out>`.
- **Open:** item 1 to 5 of "Remaining" above.
- **Decisions for the user:** none taken. The emote for `ai[0]` 11 is a new presentation effect that is not yet covered by the 2026-12-03 row by name; if the emote is spawned on the presentation side, the row already covers it (presentation effects at draw time), so no new decision is needed. Worth a check when step 1 of "Remaining" lands.

## 7c part 3 status (2026-12-07, steps 1-3 of the town block: emotes, CanTalk table, branch 11 and types 17, 18)

| Step | State | Commit |
|---|---|---|
| 1. Emote pool: `EmoteBubble` (NewBubble, OnBubbleChange, UpdateAll, GetPosition, Draw) as `trs_present::emote` (`EmotePool`, `Anchor`, `EntityPose`, `draw_all` into the draw list). Sheet rows from `EmoteID.Count` (39 for 151). The extension slot is zero. Not ported: `NewBubbleNPC` / `PickNPCEmote` (the random emote pick reads the world), the net sends | done | `35af503` |
| 2. CanTalk constants: `tools/gen-npc-cantalk.py` (`--check`) writes `npc_cantalk.rs`: the 40 town-like types (townNPC, or type 453) with their SetDefaults `aiStyle` and `IsTownPet`. `cantalk::can_talk` takes the instance's `aiStyle` and `velocity.Y` | done | `9ffc1ca` |
| 3. Branch `ai[0]` 11 (`advance_fx`: the frame counter, emote at 20, dust and gore at 50, reset at 100+ on the presentation rng); types 17 (Merchant) and 18 (Nurse) join the plain group | done for 17, 18, 22, 38, 107 | `5101ba4` |
| 4. Plan status, handoff, CLAUDE.md pointer | this section | this commit |

**What is checked (2026-12-07).**
- **Emotes (step 1).** `EMOTE_CHECK` in `csharp/spike/headless/DrawRecordProbe.cs` runs vanilla's `NewBubble`, `UpdateAll` and `DrawAll` on seven bubbles (NPC 22 facing right and left, the player, a point, a tile box; emotes 89, 3, 16, 87, 5, 2, 89; one bubble resets another player's to 6 ticks), 200 ticks, with the state per tick and each draw under the `emote <t>` marks (the `EmoteBubble.Draw` sites are in the draw-record rewrite, `tools/rewriter`, applied to the gitignored `host/`). `examples/emote_check.rs` mirrors the fixture: **621 bubble states, 1176 draws, 0 state, 0 count, 0 field mismatches**, with gravity normal (`EMOTE_GRAV` unset) and reversed (`EMOTE_GRAV=1`). Negative control (gravity flipped on the port side): every draw differs. **Found and fixed:** vanilla's `Vector2.Floor` (`Utils.cs` 1790) is an `(int)` cast, so it truncates toward zero; the port floored at first.
- **CanTalk (step 2).** The generated table is checked against vanilla's live `SetDefaults`: probe mode `NPC_DEFAULTS` runs it for all 697 types; `isLikeATownNPC`, `aiStyle` and `IsTownPet` match for every type (**0 mismatches**; 40 town-like types). The table is from the static walk of SetDefaults (the trail generator's evaluator); the live dump is the check.
- **Branch 11 and types 17, 18 (step 3).** Default probe mode: `[town11]` lines for 17, 18, 22, 38, 107, 120 ticks each (600 lines), with the spawns counted from the world (new dust of type 216, new gores 580-582, new emote bubbles). `examples/town11_check.rs`: **frame counts 0 mismatches; index and counter 0 mismatches (outside the reset zone); emotes 5 of 5 and dust bursts 5 of 5 agree; dust 3 to 6 in all.** One reset-zone tick differs in the random reset alone (vanilla reset, the port did not): the reset is `Main.rand` in vanilla and the presentation stream in the port, so it is random by design. Gore: 0 vanilla, 1 port in 600 ticks, too few draws to compare (1 in 30 per dust burst); not claimed. Planted control (counter +1): 595 state mismatches. The frame-seq lines (`npc_frame_check`, now with 17 and 18 in the 22/38/107 scripts) pass: **2760 lines, 0 index, 0 counter, 0 spriteDirection, 0 not handled.**
- **Tests:** `cargo test -p trs_present`: 160 passed, 0 failed. `tools/build-draw-probe.sh` errors=0; `tools/build-host.sh` errors=0 (after the EmoteBubble rewrite).
- **Types 17 and 18:** no type test in the `ai[0]` 0, 2, 5, 11 branches or in the airborne tail (NPC.cs 69513-70572: the `type ==` tests are for 140, 489, 462, 534, 632, 637, 638, 656, 633 only); both have rows in `npc_town_sets` and frame counts in `npc_frame_count`. Their CanTalk: aiStyle 7, not a pet, so `ai[0]` 3/4 and 16/17 would apply to them too.

**What is not done, and why.**
- **`ai[0]` 3/4 and 16/17 (CanTalk).** Their frame part is portable, but they spawn emotes through `EmoteBubble.NewBubbleNPC`, whose emote is always picked by `PickNPCEmote` (`EmoteBubble.cs` `PickNPCEmote`: the nearby town NPCs, the biome, the events, the critters, the items, the bosses, the debuffs, the weather). That pick is the next port before these branches. 3/4 also reads the neighbour `Main.npc[ai[2]]` (its `CanTalk`, so its velocity and aiStyle; the snapshot has the velocity and the table has the rest).
- **Other `ai[0]` values of the block:** 6, 7/19, 9, 10/13, 12, 14/24, 15, 18 and 25 are not checked for 17, 18 or the plain types; the frame-seq scripts cover 0, 2 and 5 (and 11 now). The special types (637, 638, 656, 633, the slimes and pets 670+) and the `ai[0]` 1001 hold are not in the plain group.
- **Per-instance `aiStyle` for type 369.** NPC.cs 54024 writes `aiStyle = 3` in type 369's AI when `ai[3] != 0` and `homeless && wet`. The table gives 369 `aiStyle` 7 (SetDefaults). A branch that reads CanTalk for 369 needs that value, so it needs a snapshot field (or the instance's `aiStyle` passed in). No snapshot change in this part.
- **Wiring.** `npc_frame::advance` and `advance_fx` still have no caller in the live client, and the emote pool is not yet created or drawn by the client. The effects (dust, gore, emote) are returned for the caller to spawn; nothing spawns them yet.
- **Draw check for the town types.** The draw lists of 17, 18 and the town types are not compared (only frames); the existing draw cases are the earlier NPC types.

**Decisions for the user:** none taken. The emote, dust and gore from `ai[0]` 11 are the 2026-12-07 presentation row (spawned at draw time from the presentation stream). `PickNPCEmote` will be a new port with the same row.

## Handoff (2026-12-07, after 7c part 3 steps 1-4: emotes, CanTalk table, branch 11, types 17 and 18)

- **Done:** `35af503` (emote pool and `EMOTE_CHECK`), `9ffc1ca` (CanTalk table, `NPC_DEFAULTS`, `cantalk::can_talk`), `5101ba4` (`ai[0]` 11 via `advance_fx`, types 17 and 18, `[town11]` probe, `town11_check`). The rewriter's draw-record scope now includes `EmoteBubble.Draw` (applied to `host/`, which is gitignored).
- **Commands** (from `terraria-migration/`, with `DOTNET_ROOT=$HOME/.dotnet`): `python3 tools/gen-npc-cantalk.py --check`; `bash tools/build-draw-probe.sh`; `bash tools/build-host.sh`; in `rust/`: `cargo test -p trs_present`, then `cargo run -p trs_present --example emote_check -- <dir with emote.jsonl> <record.jsonl>`, `... --example town11_check -- <run.out>`, `... --example npc_frame_check -- <run.out>`. The probe runs as in 7a, in a scratch run folder (`probe7c5` in the session scratchpad): `EMOTE_CHECK=<run>/emote`, `EMOTE_GRAV=1` for reversed gravity, `NPC_DEFAULTS=<file>`, and no mode variable for the frame-seq and `[town11]` lines (default mode), with the XDG paths and `DRAW_RECORD` in the run folder.
- **Open, in order:** (1) port `PickNPCEmote` (the world-driven emote choice, `EmoteBubble.cs`), then `NewBubbleNPC`, then `ai[0]` 3/4 and 16/17 (the neighbour's CanTalk from the snapshot's velocity and the table's aiStyle); (2) the instance `aiStyle` for type 369 (a snapshot field, if a branch needs it); (3) the rest of the block's `ai[0]` values for the plain types, then the special types; (4) wire `advance_fx` and the emote pool into the client's draw path behind its flag, then a live check; (5) the draw comparison for the town types.

## 7c part 3 status (2026-12-07, town batch: the plain group's branches and types)

| Step | State | Commit |
|---|---|---|
| 1. `ai[0]` 6, 9, 10/13, 12, 14/24, 15, 18, 25 and 1001 for types 17, 18, 22, 38, 107 (`npc_frame::town_plain_group`; `FrameEffects` carries the burst and the emote id and time; `FrameInput` carries `ai1`; `npc_town_sets` carries `attack_time`) | done | `1c866ca` |
| 2. The same branches and the grounded tails for the other 54 block types with no type test on the shared path (`TOWN_PLAIN_GROUP`, 59 types now) | done | `395e7c6` |
| 3. Probe, check, plan status, handoff, CLAUDE.md pointer | this section | this commit |

**Branches covered.** On the plain group (59 types): `ai[0]` 0, 2, 5, 6, 9, 10/13, 11, 12, 14/24, 15, 18, 25 and 1001, with the
grounded idle and walk tail, the airborne tail (frame 1) and the facing (`spriteDirection` from `direction` while grounded).
The types: 17, 18, 22, 38, 107, 19, 20, 26, 27, 28, 37, 54, 78, 79, 80, 104, 108, 124, 142, 160, 162, 178, 181, 185, 196, 198,
203, 207, 208, 209, 212, 213, 227, 228, 229, 287, 310-314, 322-324, 338-340, 353, 368, 369, 441, 453, 460, 463, 550, 588, 630,
635, 663. `GetShootingFrame` (`ai[0]` 12) tests types 22, 209, 228, 229 and 368 and is ported with the type.

**Not in the plain group, and why.**
- Types with a `type ==` test on the shared path, not ported here: 21, 31 and 73 are the skeleton group (its own `ai[0]` rules,
  unchanged); 44, 77, 120, 140, 159, 167, 197, 201, 202, 294-296, 326 (the airborne list zeroes the frame), 462, 489, 534, 632,
  633, 637, 638, 656 (their own chains). The `IsTownSlime` types (670, 678-684) take `flag4`.
- `ai[0]` 7/19 (`NewBubbleNPC` at frameCounter 16 and 160), 3/4 and 16/17 (`CanTalk`: `NewBubbleNPC` with the neighbour
  `Main.npc[ai[2]]`): they need `PickNPCEmote`. They leave the frame alone and are reported as not handled.
- `ai[0]` 20 to 23 (the 20-22 type branches and 23): not in this batch.

**What is checked (2026-12-07).** `tools/build-draw-probe.sh` (errors=0) and the scratch run `probe7c6` (offscreen, one
process, `XDG_*` and `SavePath` in the run folder). The probe runs each of the 59 types through 14 scenarios on a fresh NPC,
grounded, with scripted `velocity.X`, `ai[1]` (a ramp 0 to 44), `ai[2]` (-0.5 to 0.475), `direction` and `ai[0]`: `tail` (the
airborne ticks too), `a2` `a5` `a6` `a9` `a10` `a11` `a12` `a14` `a15` `a18` `a24` `a25` `a1001` (120 ticks; 320 for 6 and 24).
Each line is `[frame-seq] npc <type> scen=<s>` with vanilla's index, counter, `spriteDirection` and the call's effects
(`fxdust`, `fxgore`, `fxemote`). `examples/npc_frame_check` runs `advance_fx` on the same inputs.

- **Numbers:** 849 keys (59 types, 14 scenarios, the earlier scripts), 125,480 ticks: **0 index, 0 counter, 0 spriteDirection,
  0 not handled, 0 emote mismatches**; dust 0 (bounds below). The 17, 18, 22, 38, 107 rows are the same run.
- **Effects, compared with a bound, not exactly:** vanilla's `NewDust` drops some dust of a burst at random when the pool is
  more than half full (`Main.rand`, the `maxDustToDraw` ladder; 165 candidates dropped in this run), so vanilla spawns at most
  the candidates (8 for `ai[0]` 6, 3 to 6 for 11), and only on the ticks the port spawns on. `ai[0]` 11's dust count, gore
  (1 in 30 per burst) and its random reset (3 ticks, `Main.rand` in vanilla, the presentation stream in the port) draw
  their own stream and are reported, not compared (gore: vanilla 1, port 4 of 59 bursts). The emote (`ai[0]` 11: 89, 90;
  24: 87, 60 and 3, 90) is exact: 177 of 177.
- **Control:** a planted index and a planted counter in the log are counted (1 and 1).
- **Earlier check:** `town11_check` on the same run: 600 lines, 0 frame-count mismatches, 5 of 5 emotes, 5 of 5 dust bursts.
- **Tests:** `cargo test -p trs_present`: 161 passed. `tools/gen-npc-town-sets.py --check` up to date.
- **Plan decisions:** none new. The effects are the 2026-12-07 presentation row in `VALIDATION_RULES.md` (dust, gore and emotes
  spawned inside `FindFrame` run on the presentation side); the culling and the random resets are the same row.

**Left, in order.**
1. The deferred emote batch (its own step, not started): port `EmoteBubble.PickNPCEmote` (the world-driven choice: nearby town
   NPCs, biome, events, critters, items, bosses, debuffs, weather) and `NewBubbleNPC`, then `ai[0]` 7/19, 3/4 and 16/17. The
   previous agent's plan for it still holds: an input struct and a gate trait for the world reads, `Probe*` methods ported
   alongside, a probe hook that dumps the candidate `list`, forced gate outcomes to check each branch; 369's per-instance
   `aiStyle` (NPC.cs 54024) as its own snapshot commit first.
2. `ai[0]` 20 to 23 for the plain types (the type-agnostic 20-22 branches and 23), and the skeleton group's remaining states.
3. Wiring: `advance_fx` has no caller in the live client, and the snapshot does not carry `ai[1]` or `ai[2]` for generic NPCs
   yet (the caller passes them; the `ai_action` layout note above applies too). The effects' dust burst is for the caller to
   spawn through `NewDust` with vanilla's per-dust steps (`DustBurst`).
4. The draw comparison of the town types (their draw lists are not compared, only frames).

## Handoff (2026-12-07, after the town batch: plain group for 59 types)

- **Done:** `1c866ca` (the five types, the `attack_time` column, the probe scenarios), `395e7c6` (the other 54 types). Probe:
  `DrawRecordProbe.cs` (the `[frame-seq] ... scen=` sweep), checker `examples/npc_frame_check.rs` (per key; effects with
  bounds; reset ticks and culled candidates reported).
- **Commands** (from `terraria-migration/`, `DOTNET_ROOT=$HOME/.dotnet`): `python3 tools/gen-npc-town-sets.py --check`;
  `bash tools/build-draw-probe.sh`; in `rust/`: `cargo test -p trs_present`, then `cargo run -p trs_present --example
  npc_frame_check -- <run.out>`. The probe run as in 7a, from a scratch folder with `XDG_*` in it and no mode variable.
- **Open, in order:** the emote batch (`PickNPCEmote`, `NewBubbleNPC`, 7/19, 3/4, 16/17; the 369 `aiStyle` snapshot commit
  first if a branch reads it); `ai[0]` 20 to 23; the wiring of `advance_fx` and the snapshot's `ai[1]`/`ai[2]`; the draw check
  of the town types.

## 7c part 3 status (2026-12-07, town steps 1-3: `ai[0]` 20-23, the pets and slimes, the excluded types)

| Step | State | Commit |
|---|---|---|
| 1. `ai[0]` 20-23 for the plain group (20-22: no change for a plain type; 23: the sway between `num60` - 5 and `num60` - 4) | done | `ae5af52` |
| 2. Town pets and slimes: 637, 638, 656 and 670, 678-684 (`TOWN_PET_SLIME_GROUP`, `TOWN_SLIME_GROUP`): their `ai[0]` 20-22 cycles, 637's `ai[0]` 5 (frame 19), 638's idle cycle, the walk steps, the slimes' facing flip and airborne cycles, 638's airborne frame 8 | done | `515bb3e` |
| 3. The excluded types with type tests: 44, 77, 120, 140, 159, 167, 197, 201, 202, 294-296, 326, 462, 489, 534, 632, 633 (`TOWN_EXTRA_GROUP`) | done | `2c0046a` |
| 4. Probe, check, plan status, handoff, CLAUDE.md pointer | this section | this commit |

**Branches now covered.** On the plain group (59 types): `ai[0]` 0, 2, 5, 6, 9, 10/13, 11, 12, 14/24, 15, 18, 20-23, 25 and 1001. On the
pets and slimes (11 types: 637, 638, 656, 670, 678-684): all of those, with 637's `ai[0]` 5 hold, 638's own idle cycle, and
`ai[0]` 3, 4, 7, 16, 17 and 19 on the grounded tail (their `CanTalk` is false and the 7/19 branch skips `IsTownPet`, so they
spawn no emote). On the 18 excluded types: the same, with their type's tail and airborne rules; 633 (the only town-like one)
has its `ai[0]` 10/13 with the shorter cycle (0 and 2), and its `ai[0]` 3, 4, 16, 17 and 7, 19 remain with the emote batch.

**What is still not handled (the deferred emote batch, unchanged).** `ai[0]` 7/19 for every type that is not an `IsTownPet`
type (`NewBubbleNPC`, `PickNPCEmote`), and `ai[0]` 3/4/16/17 for the `CanTalk` types (the plain group, and 633). These leave
the frame alone and report as not handled. `ai[0]` 8 and other values with no branch in the block are not handled either
(the plain and extra groups stay conservative there; vanilla takes the tail for them).

**What is checked (2026-12-07).** `tools/build-draw-probe.sh` (errors=0, after each probe change). `cargo test -p trs_present`:
161 passed after each step. The probe runs (`probe7c7`, scratch folder with its own `XDG_*` and `SavePath`; offscreen; one
process at a time; the real save and the sandbox listing unchanged each time; each run `[draw-probe] done`, no draw failure):

- **Step 1 (run 1):** 1,085 keys, 153,800 ticks: **0 index, 0 frameCounter, 0 spriteDirection, 0 not handled**, 0 effects. The
  planted control (one index error, `22/a23`, tick 60) gives 1.
- **Step 2 (run 2):** 1,349 keys, 189,880 ticks: **0 / 0 / 0 / 0 / 0 effects**. Control: one planted slime index error (670,
  airborne) gives 1.
- **Step 3 (run 3):** 1,742 keys, 244,240 ticks: **0 / 0 / 0 / 0 / 0 effects**. Control: one planted index error on 462's
  airborne frame gives 1. The 633 `ai[0]` 13 cycle covers only its first 8 ticks (vanilla holds frame 0 after it), which
  the port matches.

Scenarios: `tail` (grounded walk and idle, airborne ticks at -2 and +2), `a<n>` (each `ai[0]` value on a fresh NPC, 120 ticks;
320 for 6 and 24), `direction` turning every 25 ticks (so the slimes' facing flip and the airborne `-direction` are tested), and
`ai[1]` ramping 0 to 44 (the thresholds 6, 10, 16, 30 and 40 are crossed). Effects are as in the earlier batch: dust and gore
bounds, and the emote exact.

**Decisions.** None new. The town block's frame part stays in the 2026-12-07 presentation row of `VALIDATION_RULES.md`
(dust, gore and emotes spawned inside `FindFrame` run on the presentation side). The slime facing flip and the 637 hold are
read from vanilla's code; they are draw-only (`spriteDirection`, `frame`), so no gameplay reads them.

**Left, in order.**
1. The deferred emote batch (its own step, not started): port `EmoteBubble.PickNPCEmote` (the world-driven choice) and
   `NewBubbleNPC`, then `ai[0]` 7/19, 3/4 and 16/17 for the plain types and 633. The previous plan for it still holds: an input
   struct and a gate trait for the world reads, `Probe*` methods ported alongside, a probe hook that dumps the candidate list,
   forced gate outcomes to check each branch; 369's per-instance `aiStyle` (NPC.cs 54024) as its own snapshot commit first.
2. The skeleton group's remaining states (`ai[0]` 1001 and the fighter AI's values are in; any other `ai[0]` for 21, 31, 73
   takes the tail in vanilla and is not checked yet).
3. Wiring: `advance_fx` has no caller in the live client, and the snapshot does not carry `ai[1]` or `ai[2]` for generic NPCs
   yet (the caller passes them). The effects' dust burst is for the caller to spawn through `NewDust` with vanilla's per-dust
   steps (`DustBurst`).
4. The draw comparison of the town types (their draw lists are not compared, only frames).

## Handoff (2026-12-07, after town steps 1-3: `ai[0]` 20-23, pets and slimes, the excluded types)

- **Done:** `ae5af52` (ai[0] 20-23 plain), `515bb3e` (pets and slimes), `2c0046a` (the 18 excluded types). Probe:
  `DrawRecordProbe.cs` (`petSlimeTypes`, `extraTypes`, the scenario lists per type group; the `ai[0]` value is parsed from the
  scenario name); checker `examples/npc_frame_check.rs` (unchanged).
- **Commands** (from `terraria-migration/`, `DOTNET_ROOT=$HOME/.dotnet`): `bash tools/build-draw-probe.sh`; in `rust/`:
  `cargo test -p trs_present`, then `cargo run --release -p trs_present --example npc_frame_check -- <run.out>`. The probe run as
  in 7a, from a scratch folder with `XDG_*` and `SavePath` in it, no mode variable.
- **Open, in order:** the emote batch (`PickNPCEmote`, `NewBubbleNPC`, 7/19 and 3/4 and 16/17 for the plain types and 633; the
  369 `aiStyle` snapshot commit first if a branch reads it); the skeleton group's remaining `ai[0]` values (tail in vanilla); the
  wiring of `advance_fx` and the snapshot's `ai[1]`/`ai[2]`; the draw check of the town types.

## 7c part 3 status (2026-12-07, step 1: the snapshot's `ai` fields): checked, no code change

- **Finding.** The C# packer (`csharp/common/PortDiag/SimHost.cs`, `NpcRow`) already copies `ai[0..3]` and `localAI[0..3]` for
  every NPC row, and the Rust `EntitySnap.ai` carries them (version 3 and later). The Handoff's note that `ai[1]`/`ai[2]` are
  missing for generic NPCs is wrong: the snapshot carries them; what was missing is the live client's use of them (the
  client has no live snapshot yet, so `advance` callers pass `ai1`/`ai2` from their own record). No packer change was needed.
- **Check.** `tools/build-server.sh` and `tools/build-host.sh`: errors=0 both. `cargo build --release -p terraria_rs`: ok.
  Oracle on slot 1 (`SIM_LIVE=1 SIM_EFFECTS=1 SIM_SNAPSHOT_SWEEP=1 ORACLE_SLOT=1 tools/run-oracle-server.sh The_Dope_Base <out> 600`,
  `reports/run-server-210883.log`): `layout ok`, `snapshot sweep: ticks 718, rows 13348, trail rows 0, trail points 0, mismatches 0`.
  The sweep compares every field of every row, `ai` included.
- **Not done (steps 2-4).** The client wiring (`TRS_NPCS`), the town draw check and the headless NPC checks were not started in
  this step. They need the per-slot frame table, the snapshot-to-`NpcDraw` mapping (light, textures, interpolation), the
  effect spawns into the presentation pools and the draw-list integration; that is the next step's work.

## 7c part 3 status (2026-12-07, client NPC layer, part 1 `810c383`): NPCs drawn in the native client behind `TRS_NPCS=1`; the town draw check not started

**Done (`810c383`).** `trs_client::npcs` (new), behind `TRS_NPCS=1`:
- **Source.** The NPC rows of `TRS_SNAPSHOT_DUMP` (one held tick: a dump holds the latest tick only, so no sequence is
  available). No dump: no rows, nothing drawn by the layer.
- **Frame.** Per fixed tick (60 a second, the effects' accumulator rule, at most 8 a frame), each row of a ported type runs
  `npc_frame::advance_fx` with `FrameState` kept per slot. The state resets when the slot's type changes (a spawn that keeps
  the type cannot be seen in one held tick). `texture_loaded` gates the advance, as vanilla's `FindFrame` returns first.
- **Ported types: 1, 2, 16, 169** (`PORTED_DRAW`): the types checked against vanilla in steps 3a and 3b. Type 1 with
  `ai[1]` 364-366, 1104-1106 or 8 (`GetAlpha` returns the colour as it is) is not in the generic draw and keeps the box.
- **Draw.** `npc_draw::generic_draw` at `mix(prev, cur, alpha)` (`TRS_ENTITY_ALPHA`, default 0.5), `num47` from
  `npc_add_height`, the light at the NPC centre's tile from the presented light map (white when unlit), the frame rectangle
  from the state (`frame * texture height / frame count`), `Images/NPC_<type>` requested on first use and sized from the
  loaded texture. Rows are drawn in row order, after the world and before the front effects; zoom as the dust (`zoomed`).
- **Stand-ins.** Every NPC row the layer does not draw keeps the entity box, drawn with `TRS_NPCS=1` even without
  `TRS_ENTITIES` (the NPC rows leave the `TRS_ENTITIES` list while the layer has rows, so no box is drawn twice).
- **Effects.** The frame's dust (`FrameEffects.dust`: kind 216, size 3x6, placed at `centre + (-dir*8 - 5, 3)`, speed
  `-dir` halved, scale 0.8) goes to the dust pool (`Effects::spawn_npc_effects`, needs `TRS_DUST=1`). Gore, emotes and the
  dust burst are counted as not spawned ("effect spawns not made"); no ported type makes them.
- **Counts.** Per frame and in total: drawn, waiting for a texture, hidden, stand-in boxes, effect spawns not made. Printed at
  exit; `TRS_NPCS_LOG=1` prints one line per NPC drawn (slot, type, frame, the screen box).
- **Flags.** `TRS_NPCS` and `TRS_NPCS_LOG` are in `main.rs`'s header; `world_snapshot` takes the same layer.

**Checks (2026-12-07, headless, offscreen, `world_snapshot` on `The_Dope_Base.wld`, default view; no visible window).**
- **Unset flag.** `TRS_NPCS` unset (and `TRS_DUST` unset): the PNG is **byte-identical** to HEAD `6ed9d0a` (`cmp`; 2,074,363
  bytes, 3,415 sprites). The HEAD build was a worktree in the scratchpad (removed after).
- **Dump.** `SIM_SNAPSHOT_DUMP` from a 600-tick slot-1 oracle run (`ORACLE_SLOT=1 SIM_LIVE=1 SIM_EFFECTS=1`; the `[run-config]`
  line shows only those two flags set). 23 rows, 6 NPCs: type 1 at slots 2 and 3 (positions (33113.7, 4334.0) and
  (33161.1, 4334.0), alpha 175, ai[1] -1, ported); types 37, 22, 3, 3 (stand-in boxes; off the view).
- **NPC on** (`TRS_NPCS=1 TRS_NPCS_LOG=1`, the dump): 1,104 pixels differ from the unset frame, in two areas of 552 pixels
  each (the same sprite twice): slot 2 at x 72-99, y 264-287; slot 3 at x 119-146, y 264-287. The logged `dst` of slot 2 is
  (85.69, 277) with origin (16, 13), so the quad lands at x 69.7-101.7, y 264-290 (the origin lands on `dst`, as the
  renderer's contract says); the bounding boxes lie inside those quads. The formula's x for slot 2 (33113.7 - 33040 + 12 - 16
  + 16) gives the logged 85.7, with the view's top left at (33040, 4066) (the camera of the spawn tile).
- **Counts** (the run of 199 ticks, NPC on): drawn 20 (2 per frame once the texture is in), waiting for a texture 378
  (row-frames, while `Images/NPC_1` streams in), stand-in boxes 796 (4 per frame, all off the view), effect spawns not made 0.
- **No dump** (`TRS_NPCS=1`, no `TRS_SNAPSHOT_DUMP`): 0 rows, nothing drawn, no error.
- **With dust** (`TRS_DUST=1 TRS_DUST_EMITTER=2095,271,6 TRS_NPCS=1` and the dump): drawn 102 row-frames, stand-in boxes 720,
  waiting 258 (texture), no effect spawns not made, validation 0 errors 0 warnings.
- **Plan 68**: `light_compare` (`Kingdom_of_Hoodlums`, `reports/world-tables/light-kingdom.bin`): 3 areas, 0 cells differ,
  RESULT PASS (the plan's text says 2 areas; the tool runs 3). `sky_compare` (`SKY_ATMO=0`): 1,044 times, 0 differ, PASS.
  `cargo test --release -p trs_render_vk --test light`: ok.
- **Plan 67**: `frame_compare` (`Kingdom_of_Hoodlums.wld`, `reports/world-tables/frames.bin`): tiles 2,685,890 and walls
  1,284,791, 0 frames differ; type/active differences 0; frame differences by type none.
- **Tests.** `cargo test --release -p trs_client`: 15 passed (5 new: the ported set and type 1's `ai[1]` cases, the slot
  reset, the stand-in split, the loaded-texture gate, the unwired count).
- **Not run:** `trs_client` itself (the window binary): no visible window was opened; the play test waits for the quiet machine.

**Not done, in order.**
1. The town draw check (the user's next batch): the town types with `CanTalk` and the emote, and the ported types beyond
   1, 2, 16, 169 (the glow masks, the `aiStyle` 13 chains and the other special draws of "Not done" item 3 in the 7c part 3
   step 3b status).
2. Gore, emote and burst spawns of the frame effects (`spawn_npc_effects` counts them; a gore needs its position, which the
   frame batch does not give; the emote needs `EmoteBubble`).
3. A live snapshot (the layer holds one dumped tick): spawn detection for the slot state, and the per-tick sequence.
4. The `TRS_NPCS` path against vanilla on screen (the visual validation, the quiet machine).

**Handoff (2026-12-07, after the client NPC layer, part 1).**
- **Done:** `810c383` (the layer, the flag, the effects hook, the tests); the checks above (no new commit for them).
- **Commands:** `cargo test --release -p trs_client`; `cargo build --release -p trs_client --examples`; the headless check:
  `TRS_NPCS=1 TRS_NPCS_LOG=1 TRS_SNAPSHOT_DUMP=<dump> cargo run --release -p trs_client --example world_snapshot -- <world.wld> <out.png>`,
  compared with the unset frame by `cmp` (identical) or by a per-pixel diff (the diff script lives in the scratchpad only).
  The dump: `ORACLE_SLOT=1 SIM_LIVE=1 SIM_EFFECTS=1 SIM_SNAPSHOT_DUMP=<file> tools/run-oracle-server.sh The_Dope_Base <out> 600`.
- **Rules that held:** one process at a time, offscreen only, the oracle on slot 1 (the sandbox copy), the real save and the
  sandbox originals untouched, no push, nothing staged from `server/`, `host/`, `pristine/`, `terraria-reference`, `reports/`.
- **Decisions:** none new. The NPC draw at draw time and the interpolation are the recorded 2026-12-06 and 2026-12-07 rows of
  `VALIDATION_RULES.md`; the frame's dust at draw time is the 2026-12-07 row. The type 1 stand-in is a not-yet-ported state,
  not a difference to record (the layer is off by default).

## 7c part 4 status (2026-12-07): draw record for 69 more types; the client draws 38 of them

| Step | State | Commit |
|---|---|---|
| 1. Probe batch: 53 types (the fighter group, the armed zombies 431-436, the town block's plain, pet, slime and type-test samples, 681, 683) in three frames each (frame 0 facing right, the middle frame facing left, the last frame facing right); the draw state dumps `townNPC` and `townSlime`; the frame sequence covers the whole fighter group. Fix: GetAlpha floors for 254-261 (NPC.cs 94940-94946), with a unit test | done | `e6b79d6` |
| 2. Client dispatch: `PORTED_DRAW` (trs_client::npcs) lists the 38 types that pass; a test checks each has a frame group, no effect at idle, and is not a town-block type (the skeletons excepted: their ai[0] 1001 hold has no effect) | done | `0bb5d71` |
| 3. Headless client checks (below) | done, no code change | - |
| 4. This status, the Handoff, the CLAUDE.md pointer | this section | this commit |

**Draw check (probe run 2, `npc_draw_check` vs `DRAW_RECORD`, `tools/npc-draw-compare.py`; the record of 244 states, 3 frames each).**
- **Clean, the record complete (85 types, 0 mismatches):** 1, 2, 16, 169 (earlier); the fighter group 3, 52, 53, 132, 161, 186, 187, 188, 189, 200, 223, 251, 254, 255, 319, 320, 321, 331, 332, 342, 536, 590, 691; the armed zombies 430-436, 591; the skeletons 21, 31, 73; the special draws 668 (Deerclops) and 677 (Faeling, trail from the probe's fixture); the town types 17, 18, 19, 20, 22, 26, 27, 28, 37, 38, 54, 107, 142, 159, 167, 178, 197, 201, 202, 228, 229, 294, 295, 296, 326, 353, 368, 462, 489, 534, 550, 588, 632, 633; the pets 637, 638, 656; the slimes 670, 678, 679, 680, 682, 684; 44, 77.
- **Fixed:** 254 and 255 (the colour: GetAlpha floors, now in `get_alpha`; the record gave (100, 150, 255, 255) for light 0).
- **Not drawable yet (mismatch or no complete record):**
  - 124 (a town NPC): vanilla draws the headgear (Projectile 582, or Extra 263 for variation 1, at `OffsetsPlayerHeadgear`, Main.cs 23377-) before the body, and `num46` 2 (the per-type chain from Main.cs 23241). The port's generic draw has no headgear and `num46` is an input the layer passes as 0: 1 extra record draw and a 2 px y offset in every frame.
  - 140: five afterimage draws (`oldPos` 9, 7, 5, 3, 1 at alpha 1/20 steps, Main.cs 25501-25520) before the body. Same family as 125-131, 139, 417 (not in this batch).
  - 683 (and 687): `GetAlpha` depends on `Main.timeForVisualEffects` (NPC.cs 94801-94811); the draw input does not carry it yet. Colour mismatch in every frame (the record's (89, 89, 35)).
  - 681 (and 676): the portrait and bestiary branch draws through `GameShaders.Misc["RainbowTownSlime"]`; the probe has no such shader, so vanilla's draw throws (the record has 0 draws). Not ported.
  - 120 and 160: vanilla's draw throws in the probe (120: its trail draw's textures are not loaded; 160: `GlowMask[166]`/`[352]` not loaded), so the record is one draw short and says nothing. Both need their second draw ported (120 the trail, Main.cs 26030-; 160 the glow mask, Main.cs 26671-) before a check.
- **Limits of the check.** The probe lights every NPC with `Lighting.GetColor` = (0, 0, 0, 255) (no lights), so the light path of `GetAlpha` and `GetColor` is checked at 0 only; the tint and shimmer inputs are 0 (no buffs, no shimmer in the rows). The three frames per type are the seeded frames, not a walk.

**Frame sequence (`npc_frame_check`, 1761 keys, 246,520 ticks).** 0 index, 0 frameCounter, 0 spriteDirection, 0 not-handled over all keys, including the fighter types added to the sequence (53, 161, 187-189, 200, 223, 251, 254, 255, 319-321, 331, 332, 342, 536, 590, 691). The effect bounds are unchanged (the town block's dust bursts are counted, not compared; the emote for `ai[0]` 11 and 24 is exact).

**Which types are on in the client, and why the rest are not.**
- **On (`PORTED_DRAW`, 38):** 1, 2, 16, 169; the fighter group (23 types); the armed zombies (8); the skeletons 21, 31, 73. None of them spawns an effect the layer does not make: the fighter, zombie and skeleton frames run with no dust, gore or emote in any state their AI sets (the skeletons' `ai[0]` 1001 hold included).
- **Off, the town block (every other type that passed):** every town-block type spawns something in some state of its frame: `ai[0]` 6 (a dust burst), 11 (a dust burst, gore and an emote), 24 (an emote), and 7/19, 3/4, 16/17 (emotes, not handled yet). The layer does not make the bursts, the gore or the emotes yet (`effect spawns not made` counts them), so enabling the draw would drop them. These types stay stand-ins until those spawns are wired. This is the one place the enable list is narrower than the draw check: it is a gap in the presentation spawns, not in the draw.
- **Off, 668 and 677:** the draws pass, but the layer does not call `deerclops_draw` or `faeling_draw`, and 668's frame is not in the layer's advance. 677 needs its trail rows, which the snapshot dump does not carry (the live trail table is still unread by the client).
- **Off, 120, 124, 140, 160, 681, 683:** the list above.

**Headless client checks (2026-12-07; offscreen, `world_snapshot`; one process at a time; a copy of The_Dope_Base and Kingdom_of_Hoodlums in the scratchpad).**
- **Unset flag:** `TRS_NPCS` unset: the PNG of HEAD `e6b79d6` (baseline built in a scratch worktree, removed after) and of `0bb5d71` are **byte-identical** (2,074,363 bytes, 3,415 sprites).
- **Dump with newly enabled types:** an oracle run on slot 1 (`ORACLE_SLOT=1 SIM_LIVE=1 SIM_EFFECTS=1 SIM_SNAPSHOT_DUMP=... PLAYER_CENSUS=1 NPC_FRAME_FIXTURE=1 NPC_FRAME_FIXTURE_START=100`, 600 ticks, `[run-config]` as expected, `layout ok ... entity=128/128`). The dump holds 8 NPC rows: the armed zombies 434, 435, 436 (ported) and five stand-in types. `TRS_NPCS=1 TRS_NPCS_LOG=1` at the view `2202,224` (960x540): the three zombies are drawn (`[npc]` lines at screen (471.9, 271.1), (519.9, 256.0) and (567.9, 256.0), 88x68 quads); against the same view with the flag unset, 2,740 pixels differ, in one region x 460-597, y 240-302 (the three sprites, plus the stand-in boxes of the five other rows at x 504-511, y 242-252). The PNG shows the three armed zombies. Counts: 277 ticks, drawn 4, waiting for a texture 827 (row-frames while the sheets stream in), stand-in boxes 1,385, effect spawns not made 0.
- **Lighting and framing:** `trs_render_vk --test light`: ok. `light_compare` (Kingdom_of_Hoodlums, `light-kingdom.bin`): 0 cells differ, RESULT PASS. `frame_compare` (Kingdom_of_Hoodlums, `frames.bin`): 0 type/active differences, no frame differences by type.
- **Tests:** `cargo test --release -p trs_present` (161 passed, with the GetAlpha test), `cargo test --release -p trs_client` (16 passed, with the enabled-type test), `cargo test --release -p trs_render_vk --test light` ok. `tools/build-draw-probe.sh`: errors=0 (both probe changes).
- **Not run:** the other 35 enabled types on screen (the dump has zombies only); the server and host builds (no server or host change; the probe is the only C# change and it builds with errors=0).

**Expected engine-design differences and decisions.** None new. The draw inputs are the 2026-12-06 and 2026-12-07 rows (the draw at draw time from the snapshot, the frames draw-only, the presentation spawns at draw time); the enable list is the same rows.

## Handoff (2026-12-07, after 7c part 4)

- **Done:** the probe batch and the three-frame draw record (`e6b79d6`), the GetAlpha floors for 254-261 with a test, the client's 38-type dispatch with its test (`0bb5d71`), the headless checks above, this status.
- **Commands:** `bash tools/build-draw-probe.sh`; in `rust/`: `cargo test --release -p trs_present -p trs_client`, `cargo run --release -p trs_present --example npc_draw_check -- <run.out>` piped to `python3 tools/npc-draw-compare.py <DRAW_RECORD jsonl> <output>` (no marks: all `npc *` marks), `cargo run --release -p trs_present --example npc_frame_check -- <run.out>`. Probe run as in 7a from a scratch folder with `XDG_*` and `SavePath` in it (`probe7c8`: `cp -a` of the previous folder, the new `Terraria.exe`/`.pdb`, `record-N.jsonl`). Headless: `world_snapshot <world.wld> <out.png> <x,y> [WxH]` with `TRS_NPCS=1 TRS_NPCS_LOG=1 TRS_SNAPSHOT_DUMP=<dump>` (the zsh rule: each variable on its own `env` assignment, no `$VAR` holding several).
- **Open, in order:**
  1. The town block's presentation spawns in the client: the dust burst (`ai[0]` 6, 11), gore (11) and emotes (11, 24, and the `PickNPCEmote` batch for 3/4, 7/19, 16/17). Then the town types can join `PORTED_DRAW`. The emote pool exists in `trs_present`; the layer does not create it.
  2. The draws not ported: 124 (headgear and `num46`), 140 and the afterimage family (125-131, 139, 417: `oldPos` draws), 120 (trail) and 160 (glow mask), 681 and 676 (the shader portrait), 683 and 687 (`Main.timeForVisualEffects` in `GetAlpha`: a draw input). Each needs its check first; 120 and 160 need the probe to load their textures so vanilla's record completes.
  3. 668 and 677 in the client: call `deerclops_draw` and `faeling_draw`, which needs 668's frame in the layer and the trail rows of 677 in the dump (the trail table is in the snapshot but not in `SIM_SNAPSHOT_DUMP`).
  4. The light path of the draw (`GetAlpha` and `GetColor` with a non-zero light) is checked only at light 0; a probe with lights would cover it.
  5. The skeleton hold (`ai[0]` 1001) and the other fighter types are checked in the sequence but only zombies are on screen in the headless dump; a dump with fighters would show them.
- **Decisions for the user:** none taken in this part. The question the enable list raises is the one in item 1: the town block's emotes and bursts must be made before those types are drawn, or the user may decide that the stand-ins stay for them.

## 7c part 4 status (2026-12-07, steps 1-5): the town block's effects, 668 and 677, the engine light; 85 types enabled

| Step | State | Commit |
|---|---|---|
| 1. Client effect spawns: dust, gore, the dust burst and the emote (`EmotePool` on `Images/Extra_48`, drawn after the NPCs); the 45 town types enabled | done | `7b83cec` |
| 2. 668 (`deerclops_draw`) and 677 (`faeling_draw`) in the layer; the dump carries the trail table (C# writer, Rust reader, dump test) | done | `c5e59ea` |
| 3. The draw record with the engine light (`DRAW_LIGHT=1`), compared | done, no code change needed | `f3f110a` |
| 4. Headless checks | done (below) | - |
| 5. This section, the Handoff, the VALIDATION_RULES row, the CLAUDE.md pointer | this commit | this commit |

**What the client does now (`PORTED_DRAW`, 85 types).** 38 as before, plus the town plain group and its pets and slimes
(the 45 types of the 7c part 3 draw check that passed: 17-20, 22, 26-28, 37, 38, 54, 107, 142, 159, 167, 178, 197, 201,
202, 228, 229, 294-296, 326, 353, 368, 462, 489, 534, 550, 588, 632, 633, 637, 638, 656, 670, 678-680, 682, 684, 44, 77),
plus 668 and 677.
- **Effects (`effects.rs`, `npcs.rs`).** `FrameEffects` reach the presentation pools: the dust (`ai[0]` 11, now with the
  speed `(-direction, 1)` that vanilla's `NewDust` call gives; the port had 0 for the y speed), the gore (`ai[0]` 11:
  `NewGore` at the centre minus `direction * 8`, velocity halved, `Y = |Y|`, `X = -|X| * direction`), the eight-dust
  burst (`ai[0]` 6, `burst_dust`), and the emote (`EmotePool::new_bubble`, anchored to the NPC index, `Anchor::Entity`).
  The emote sheet `Images/Extra_48` is drawn after the NPCs by `Effects::bubbles`. Effects of frames before the first
  presented light wait in a queue. `TRS_NPCS=1` now turns the effects layer on by itself (`TRS_DUST` is not needed).
- **Not made yet (open, a bug to fix, not a design difference):** the emotes that need `PickNPCEmote` (`ai[0]` 3/4, 7/19,
  16/17). Those states are not handled by the frame (`town_ai0_handled`), so a town NPC in those states keeps its last
  frame and shows no bubble. Listed in the enable notes of `npcs.rs`. These are the only states where an enabled type
  differs from vanilla in the client, and the 7c part 4 draw check does not cover them.
- **668 and 677.** 668's frame is the snapshot's `frame` (`frame_sim` keeps it), so the layer has no frame group for it;
  its glow is `Images/Extra_245`. 677's cell row comes from the layer's frame group; its trail comes from the dump's
  trail table. A 677 with no trail row (an older dump) keeps its stand-in box.
- **The dump's trail table (`SimHost.WriteDump`, `decode_dump`).** After the rows: a u32 row count, a u32 point count, the
  packed trail rows and points. A dump without the table (written before) still reads, with empty trails. The version
  stays 4.
- **Clocks.** The glows of 668 (`GlobalTimeWrappedHourly`) and 677 (`timeForVisualEffects`) used the client's tick count
  (a recorded difference, since removed: fixed 2026-12-07, see "7c part 4 status (2026-12-07, the clocks)").

**Draw check with the engine light (step 3).** The NPC probe (`DRAW_LIGHT=1`, `DrawRecordProbe.cs`) lights the window with
vanilla's own path: `AddLight` at each case's centre (four levels, the colour from its slot), `LightTiles` once per frame
for 400 frames, one `GameUpdateCount` step per frame (the engine swaps its per-frame lights on that count; without the
steps every light is cleared before it is used, which gave 0 lit cells the first time). Result: 244 of 244 centres lit,
244 distinct light values in the state rows. The port's check (`npc_draw_check`, `tools/npc-draw-compare.py`) reads each
state's light: **232 of 245 record cases match exactly, 0 mismatches for the 85 enabled types** (668, 668h and 677
included). The 12 non-matching cases are the known unported ones: 124 (headgear: 3 cases, 1 draw short), 140 (the
afterimage draws: 3 cases), 681 (the shader portrait: the record has no draws, 3 cases), 683 (`GetAlpha` reads
`timeForVisualEffects`: colour, 3 cases). With the white stub (step 3 of 7c part 4, earlier) the same types match too.
**Mismatches fixed by this step: none.** The light path (GetAlpha, GetColor and the centre sample) needed no change.
Probe run folder `<scratchpad>/probe7c9` (the XDG paths inside it); `build-draw-probe.sh` errors=0.

**Headless checks (step 4; offscreen, `world_snapshot`, one process at a time; no visible window).**
- **Flag off:** `TRS_NPCS` unset: PNG **byte-identical** to the baseline build of `90054ea` (a scratch worktree, removed),
  for The_Dope_Base at 2090,236 and Kingdom_of_Hoodlums at 2202,224 (960x540).
- **Flag on, town effects** (`npc-dump-v4.bin` with two scratch edits: slot 1, the Guide, `ai[0]` 11; slot 0, type 37,
  `ai[0]` 6 with `vy` 0 and at tile 2140; a synthetic fixture): `effects: made dust 5, burst dust 32, emotes 2`; the
  picture shows the burst, the dust and the Guide's emote bubble (viewed).
- **Flag on, real census dump** (`NPC_AI_CENSUS=1`, `SIM_SNAPSHOT_DUMP`, The_Dope_Base, 330 ticks, slot 1 of the sandbox
  copy; census types 668, 677 and the town slimes): 42 NPC rows, 9 ported; the Deerclops and the slimes are drawn (viewed).
  The real dump has trail rows 657 (10 points), 661 (10) and 677 (60), so the C# writer's table is checked end to end.
- **Synthetic 677 with a 60-point trail** (scratch dump): the Faeling draws; the pixel diff against the same view without it
  is in its region only (41 pixels).
- **Lighting and framing:** `light_compare` (Kingdom_of_Hoodlums, `light-kingdom.bin`): 0 cells differ, RESULT PASS;
  `frame_compare` (Kingdom_of_Hoodlums, `frames.bin`): 0 type/active differences, no frame differences by type;
  `cargo test -p trs_render_vk --test light`: ok.
- **Tests:** `cargo test --release -p trs_present -p trs_client -p terraria_rs`: all pass (163, 18 and 1538 tests).
- **Builds:** `build-host.sh` and `build-server.sh`: errors=0 (the dump writer changed); `build-draw-probe.sh`: errors=0
  (twice).

**Not done, and what remains.**
- The emotes of `ai[0]` 3/4, 7/19, 16/17 (`PickNPCEmote`), above: a gap, the states keep their frame.
- 120, 124, 140, 160 (trail, headgear, afterimage and glow-mask draws) and 681, 676 (the portrait shader), 683 and 687
  (`timeForVisualEffects` as a draw input): not ported, not enabled, stand-ins as before.
- The gore spawn (`ai[0]` 11, 1 in 30 at frame counter 50) was not seen in the headless runs (a rare event in a few
  hundred ticks); its velocity code is the same path as the dust and is not unit-tested.
- The dye path (7g) and the time-dependent glows' inputs (a visual clock in the snapshot).
- The visual validation on the quiet machine: not run (the user's call).

**Decisions for the user.** None taken in this part. The glow clock (668 and 677) is recorded as an expected
engine-design difference (the client's tick count), as the coordinator's scope allows; the user can object, and then the
clock moves into the snapshot.

## Handoff (2026-12-07, after 7c part 4 steps 1-5)

- **Done:** the town block's effects in the client, 45 town types and 668/677 enabled (85 in all), the dump's trail table,
  the engine-light draw check (0 new mismatches), the headless checks above. Commits: `7b83cec`, `c5e59ea`, `f3f110a`,
  and this one.
- **Commands:** `bash tools/build-draw-probe.sh` (the probe, with `DRAW_LIGHT=1` for the engine light); in `rust/`:
  `cargo test --release -p trs_present -p trs_client -p terraria_rs`, `cargo run --release -p trs_present --example npc_draw_check -- <run.out>`
  piped into `python3 tools/npc-draw-compare.py <DRAW_RECORD jsonl> <output>`. Headless: `world_snapshot <world.wld> <out.png> <x,y> [WxH]`
  with `TRS_NPCS=1 TRS_NPCS_LOG=1 TRS_SNAPSHOT_DUMP=<dump>` (one `env` assignment per variable, as before). A census dump:
  `env ORACLE_SLOT=1 SIM_LIVE=1 SIM_SNAPSHOT_DUMP=<dump> NPC_AI_CENSUS=1 tools/run-oracle-server.sh The_Dope_Base <out> 330`.
- **Open, in order:**
  1. The emotes of `ai[0]` 3/4, 7/19 and 16/17 (`PickNPCEmote`, the deferred batch). Until it is made, those town states
     show no bubble and keep their frame. This is the next thing that changes what the client shows.
  2. 120, 124, 140, 160 (their second draws), 681 and 676 (the shader portrait), 683 and 687 (`timeForVisualEffects` in
     `GetAlpha`, a draw input the snapshot does not carry).
  3. The visual clock: the glows follow the client's tick count (recorded in VALIDATION_RULES). Carrying
     `Main.timeForVisualEffects` and `GlobalTimeWrappedHourly` in the snapshot would make them vanilla's.
  4. The visual validation on the quiet machine (waits for the user).
- **Decisions for the user:** the glow clock row (the user may object: then it is a bug to fix, step 3 above).

## 7c part 4 status (2026-12-07, the clocks): the glows follow vanilla's visual clocks; the VALIDATION_RULES row is removed

The user decided (2026-12-07) to fix the glow clock, not to keep it as a recorded difference.

| Step | State | Commit |
|---|---|---|
| 1. Snapshot version 5: `WorldSnap` carries `timeForVisualEffects` (f64) and `GlobalTimeWrappedHourly` (f32). `SimHost.PublishSnapshot` packs them at the end of the tick; the sweep compares them bit for bit; the dump writer is unchanged (it writes the struct); `decode_dump` reads version 4 dumps too (`has_clocks` false) | done | `76707a3` |
| 2. Client: the held dump's clocks advance by the layer's ticks (see below); 668 and 677 read them; 683's `GetAlpha` reads `timeForVisualEffects` (`NpcDraw::visual_time`), so 683 is in the draw check | done | `c796e11` |
| 3. Probe: each NPC case drawn at four clock sets, `gt` in the state line; the draw check; negative controls; headless renders | done (numbers below) | `298cb92` |
| 4. This section, the Handoff, the VALIDATION_RULES row removed, the CLAUDE.md pointer | this commit | this commit |

**The clocks and where vanilla reads them.**
- `Main.timeForVisualEffects` (double): one `++` per `DoUpdate` (Main.cs 17356), wrapped to 0 at 216000. Read by the Faeling's
  hue and sine terms (`DrawNPCDirect_Faeling`, 26837-26880) and by `GetAlpha` of 683 and 687 (NPC.cs 94961-94970 region).
- `Main.GlobalTimeWrappedHourly` (float): set in `DoUpdate` from `gameTime.TotalGameTime % 3600` (Main.cs 17024, 17033), not in
  `Draw`. Read by the Deerclops' glow (26778, 26804-26818) and by many other draws (not ported yet).
- Both change once per update, never per draw frame, so a draw reads the value of the last update.

**How the client derives the per-frame value.** The dump holds one tick, with the clocks after that tick's update (`v0`,
`g0`). The layer adds one step for each fixed tick it counts from its start: `tfve = (v0 + ticks) mod 216000` and
`gt = (g0 + ticks / 60) mod 3600`, cast to f32 for `gt`. Between ticks the value is held, as vanilla's is. At every tick
boundary this equals vanilla's value at that simulation tick: exactly for `tfve`; for `gt` within one float step (vanilla
computes the float from the TimeSpan, the port adds 1/60 in f64 and casts). A version 4 dump has no clocks, and the layer
keeps its own tick count (the pre-fix behaviour, only for those dumps). Known limit: vanilla's `GlobalTimerPaused` freezes
`gt`; the layer does not see the pause (no native client path pauses the global timer).

**Checks (2026-12-07).**
- **Snapshot sweep:** oracle slot 1 (`ORACLE_SLOT=1`, `SIM_LIVE=1 SIM_EFFECTS=1 SIM_SNAPSHOT_SWEEP=1`, 600 ticks,
  `reports/run-server-243490.log`): `snapshot sweep: ticks 718, rows 5784, trail rows 0, trail points 0, mismatches 0`;
  `layout ok: ... world=34/34`. **The server build never runs `DoUpdate` (dedicated-server loop), so its clocks are 0 and
  frozen in this run:** the sweep compares zeros. The non-zero round trip is checked by `sim::tests::a_tick_through_the_ffi`
  (1234.0 and 7.5 through the FFI) and by the dump tests (`the_visual_clocks_are_carried_...`).
- **Builds and tests:** `build-server.sh` and `build-host.sh`: errors=0; `cargo test --release -p terraria_rs`: 1539 passed;
  `cargo test --release -p trs_present -p trs_client`: 163 and 19 passed (the npc tests included).
- **Draw check (step 3):** `tools/build-draw-probe.sh` (errors=0); the probe run in `<scratchpad>/probe7c10` (a copy of
  `probe7c9`, the new `Terraria.exe`/`.pdb`, offscreen, `DRAW_LIGHT=1`, `DRAW_RECORD=<run>/record-1.jsonl`), `[draw-probe] done`.
  Clock sets: tfve 0, 1234, 215999, 77777 with gt 0, 45.5, 3599.75, 1800.25. `npc_draw_check` piped to
  `tools/npc-draw-compare.py`: **940 of 976 lines match exactly (0 mismatches, 0 count differences).** 668 (4 sets, 1 draw),
  668h (4 sets, 10 draws, the glow on), 677 (4 sets, 22 draws) and 683 (3 cases, 4 sets, 1 draw each): **0 mismatches**,
  glow colour and alpha included. The 36 non-matching lines are the known unported types: 124 (headgear), 140 (afterimage)
  and 681 (portrait shader), 12 each. 120 and 160 fail inside vanilla's draw in the probe (as before) and match at 0 draws.
- **Negative controls** (the same probe log with the clocks shifted in the port's input only). Control 1 (`gt` +1.0,
  `tfve` +1 at set 1): 677@1 gets 17 `dst`, 2 `scale` and 9 `colour` mismatches. Control 2 (`tfve` +66, `gt` +854.75 at set
  1): 668h@1 gets 9 `dst` mismatches; 683f0@1 and 683fm@1 get a `colour` mismatch each. The check is sensitive to both clocks.
- **Headless (offscreen, `world_snapshot`, one process at a time):** flag off (`TRS_NPCS` unset) PNG **byte-identical** to a
  baseline build of `2b0f36d` (own target directory, worktree removed) for The_Dope_Base at 2090,236 and Kingdom_of_Hoodlums
  at 2202,224 (960x540). Flag on: `TRS_NPCS=1 TRS_NPCS_LOG=1` with a scratch dump (the v5 dump of the oracle run, with a
  Deerclops row (668, `localAI[3]` 10) and three clock sets) renders the Deerclops at 740,231 (viewed). The pictures are not
  reproducible at the pixel level: the example advances one tick per loop pass until its textures arrive, so the held clock
  plus the ticks varies between runs (repeating one render changes 224 pixels); the clock is checked by the probe, not by these
  pictures.

**Not done, and open.**
- The emotes of `ai[0]` 3/4, 7/19, 16/17 (`PickNPCEmote`): still open (step 1 of the 7c part 4 Handoff).
- 120, 124, 140, 160 (their second draws), 681 and 676 (the shader portrait), 687: not ported, not enabled. 683 is checked
  but not enabled (the client's `PORTED_DRAW` does not list it, so it is still a stand-in box).
- The headless tick loop (`world_snapshot`) advances one tick per pass until the textures arrive: a fixed tick count would make
  the flag-on pictures reproducible. Not changed here.
- The visual validation on the quiet machine: not run (the user's call).

**Decisions for the user.** None new. The 2026-12-07 decision (fix the glow clock, remove the row) is carried out.

## Handoff (2026-12-07, after the glow clock)

- **Done:** `76707a3` (snapshot v5, sweep, dump), `c796e11` (client clocks, 683 `GetAlpha`, the draw check's inputs),
  `298cb92` (probe at four clock sets), and this commit (the VALIDATION_RULES row removed, the CLAUDE.md pointer).
- **Commands:** from `terraria-migration/`, with `DOTNET_ROOT=$HOME/.dotnet`: `bash tools/build-server.sh`, `bash tools/build-host.sh`,
  `bash tools/build-draw-probe.sh`; in `rust/`: `cargo build --release -p terraria_rs` (the oracle's library),
  `cargo test --release -p terraria_rs -p trs_present -p trs_client`. Probe: a scratch copy of the last run folder, the new
  `reports/draw-probe/Terraria.exe` and `.pdb`, offscreen with `DRAW_LIGHT=1 DRAW_RECORD=<run>/record-N.jsonl` (the XDG
  paths in the run folder). Check: `cargo run --release -p trs_present --example npc_draw_check -- <run.out> > <port.jsonl>`,
  then `python3 tools/npc-draw-compare.py <record.jsonl> <port.jsonl>`.
- **Lesson (cost time):** a baseline build in a git worktree must not share the `CARGO_TARGET_DIR` of the main tree: cargo
  reused stale `terraria_rs`/`trs_client` artifacts and the current build failed until the changed crates were cleaned
  (`cargo clean -p terraria_rs -p trs_client -p trs_present --release`). Give the baseline its own target directory.
- **Open, in order:**
  1. The emotes of `ai[0]` 3/4, 7/19 and 16/17 (`PickNPCEmote`): still the next change that alters what the client shows.
  2. 120, 124, 140, 160, 681, 676 and 687 (not ported; 683 is checked but not enabled).
  3. The headless `world_snapshot` tick count (fixed, to make the flag-on pictures reproducible).
  4. The visual validation on the quiet machine (waits for the user).
- **Rules that held:** offscreen only, one process at a time; the scratch folder under the scratchpad with its own XDG paths; the
  real saves and the sandbox not touched (worlds copied from the oracle's slot copy into the scratchpad; the slot's runs
  ran on slot 1); no push; staging by explicit path; nothing from `server/`, `host/`, `pristine/`, `terraria-reference` or
  `reports/` staged.
- **Decisions for the user:** none new.

## 7c part 4 status (2026-12-07, emote batch steps 1-2): PickNPCEmote ported and checked; NewBubbleNPC, `ai[0]` 7/19, 3/4, 16/17 and the client not done

| Step | State | Commit |
|---|---|---|
| 1. `PickNPCEmote` as `trs_present::emote_pick`: `EmoteContext` (the player, the anchored NPC, the other anchor's type, the world flags, the active NPC types, the boss flag), `EmoteGate` (`Next(k)` and `NextFloat`, implemented by `UnifiedRandom`), the `Probe*` methods in vanilla's order with their short-circuits, `ProbeExceptions` with its dead duplicate branch (19 with a type-22 neighbour) and the early return of 124 with a 107 neighbour | done | `0935285` |
| 2. Check: `EMOTE_PICK=<spec>` in `DrawRecordProbe.cs` runs vanilla's `NewBubbleNPC` on 52 fixtures (`csharp/spike/headless/emote_pick_fixtures.txt`) with `Main.rand = new UnifiedRandom(seed)` for seeds 1-300; `rust/crates/trs_present/examples/emote_pick_check.rs` runs the port on the same spec | done: **0 mismatches of 15,600** (emote and the random stream's position after the call); control (meteor flag dropped on the port side): 59 mismatches, all in `tier2` | `fd27053` |
| 3. `NewBubbleNPC`, `ai[0]` 7/19 (`NPC.cs` 69898-69932: frame counter 16 gives `NewBubbleNPC(112)`, 160 gives `NewBubbleNPC(60)`), 3/4 (the exchange, `NPC.cs` ~70100-70190: `flag5` and `Main.npc[ai[2]]`, `num94`/`num95` with `nPC.CanTalk`), 16/17 (`CanTalk`), and 633 | not started | |
| 4. Client: the NPC layer fills `EmoteContext` and spawns the bubbles; world flags (day, blood moon, events, downed bosses, weather, hard mode, meteor, crimson) need `WorldSnap` fields and a version bump; headless check | not started | |
| 5. Plan status, handoff, the CLAUDE.md pointer (unchanged: emotes are still not drawn), VALIDATION_RULES unchanged (no new difference yet) | this section | |

**Checks.** `tools/build-draw-probe.sh` errors=0. `cargo test -p trs_present emote_pick`: 6 passed. The probe run: `[draw-probe] done`,
15,600 lines, run folder `scratchpad/probe7p` (scratch XDG and save paths; offscreen; one process). The emote variety is real (32-47
distinct emotes per fixture; the boss fixture has 6 candidates).

**Limits of the check.** It compares the final pick and the stream position, not the candidate list itself (the vanilla
`list` is local to `PickNPCEmote`; dumping it needs a rewriter hook). A list difference that keeps the pick and the
stream position is not caught; the control shows a dropped flag is caught. The party flag (`BirthdayParty.PartyIsUp`) is
not forced (it is false on both sides here), and `expert` is not set (`Main.expertMode` is a computed property).

**Open, in order (the next agent).**
1. `NewBubbleNPC` on the presentation side (`EmotePool::new_bubble` with `pick_npc_emote` over an `EmoteContext`), with the other-anchor argument.
2. The `ai[0]` 7/19 branch in `npc_frame::advance_fx` (the frame counter, the 112 and 60 emotes), which needs the `EmoteContext` from the caller.
3. The 3/4 exchange and 16/17: they read the neighbour `Main.npc[ai[2]]` (the snapshot does not carry `ai[2]` for generic NPCs yet) and `CanTalk` of both NPCs (`npc_cantalk::can_talk`, which needs the instance `aiStyle`). Type 369's runtime `aiStyle` (NPC.cs 54024) is read by `CanTalk`, so it needs its per-instance snapshot field first (version bump, layout on both sides, sweep, builds).
4. Client wiring and the WorldSnap world flags (version bump), then the headless check that a talking town NPC shows a bubble, and the flag-off PNG byte check.

## 7c part 4 status (2026-12-07, emote batch steps 3.1-3.2, partial): snapshot v6 ai_style and `ai[0]` 7/19 done; 3/4, 16/17, 633, WorldSnap flags and the client not done

| Step | State | Commit |
|---|---|---|
| 3.1. Snapshot v6: `EntitySnap.ai_style` (per-instance `aiStyle`, packed by `SimHost.NpcRow`; entity 128 -> 132 bytes; version 4 and 5 dumps no longer decode) | done. Checks: build-server and build-host errors=0; oracle slot 1, The_Dope_Base 600 ticks: `layout ok entity=132/132`, `snapshot sweep: ticks 718, rows 13348, mismatches 0`; terraria_rs 1539 and trs_present 169 passed | `69ed58d` |
| 3.2. `ai[0]` 7/19 on non-pet town types (NPC.cs 69898-69932): the frame cycle with or without effects; the bubbles at frameCounter 16 (112) and 160 (60) are `FrameEffects::pick_bubble`; `emote::new_bubble_npc` picks the emote (`PickNPCEmote`, no other anchor) and adds the bubble | done in Rust, unit-tested (bubbles at ticks 16, 160, 236, 380; the gate advances as the pick does). **No vanilla probe run for this branch yet** | `74a8e9c` |
| 3.3. `ai[0]` 3/4 (exchange: `CanTalk` of this NPC, `Main.npc[ai[2]]` from the snapshot's neighbour row, `CanTalk` of the neighbour, `PickNPCEmote` with the other anchor; NPC.cs ~70100-70190) | not started | |
| 3.4. `ai[0]` 16/17 (NPC.cs 70195-70400): fixed emotes 36-38 (`SelectRandom`) with times 45/75; draws `Main.rand.Next(2)` in a loop; **writes the neighbour's and its own `localAI[2]`/`localAI[3]` counters** (AI-side state written from FindFrame: they need a presentation-side overlay per slot, and a check that no gameplay code reads them for these types) | not started | |
| 3.5. 633's variants (its `ai[0]` 3/4/16/17 need the emote; its 7/19 is now covered by 3.2 and it is town-like) | not started | |
| 4. `WorldSnap` world flags for `EmoteContext` (day/time are in the snapshot; blood moon, events, downed bosses, hard mode, meteor, crimson, zones, the nearest player's state need fields or the client's own data), the client's NPC layer filling `EmoteContext` and calling `new_bubble_npc` for `pick_bubble`, and the headless check (a talking town NPC shows a bubble; flag-off PNG byte-identical) | not started | |
| 5. Probe emote and frame checks with mismatch counts (extend `EMOTE_PICK` / the town frame fixtures to 7/19 first); CLAUDE.md pointer; VALIDATION_RULES unchanged so far (no new difference) | not started | |

**Decision recorded for the emote batch (netMode).** Vanilla's `NewBubbleNPC` returns at once on a client (`Main.netMode == 1`), and the FindFrame emote branches test `Main.netMode != 1`. The port's presentation is the single-player view, so it takes the netMode 0 branches (the bubble appears once, on the client that draws the NPC). If that counts as a difference from a multiplayer client, it is a new row for the expected-differences table; not added yet.

**Handoff (2026-12-07, after 3.2).** Next: 3.3 (needs `ai[2]` of the NPC: the snapshot's `ai` carries it for every NPC row, so the neighbour is found by slot in the snapshot; `can_talk` takes the instance's `ai_style` from the row), then 3.4 (decide the `localAI` overlay first), 3.5, 4, 5. The 7/19 frame branch is the first real use of `emote_pick` on the presentation side; the client does not call `pick_bubble` yet, so no bubble is shown in the game.

## 7c part 4 status (2026-12-07, emote batch continuation, step 1): 7/19 probe check done; steps 2-6 not done

| Step | State | Commit |
|---|---|---|
| 1. Probe check of the done states: the 7/19 cycle (320 ticks) for the 59 plain types is in the probe (`[frame-seq]` `scen=a7` / `a19`); `npc_frame_check` compares the bubble's presence and time (112 at frameCounter 16, 160 at 160 -> 60). | done: **0 index, 0 counter, 0 spriteDirection, 0 bubble mismatches** over 1879 keys and 288,680 ticks; 354 vanilla bubbles compared. No code change was needed. Limit: the emote id of a 7/19 bubble is not compared here (PickNPCEmote's random pick; `emote_pick_check` covers it, 0 of 15,600) | `f22c68f` |
| 2. 3/4 exchange (NPC.cs 70095-70190: `CanTalk` gate, `Main.npc[ai[2]]`, neighbour `CanTalk`) | not started | |
| 3. 16/17 with the `localAI[2]`/`[3]` overlay | not started | |
| 4. 633 variants | not started | |
| 5. Client: WorldSnap flags for `EmoteContext`, the NPC layer's `new_bubble_npc`, headless check | not started | |
| 6. Status, Handoff, CLAUDE.md pointer | this section (step 1 only) | |

**Open for step 13 (netcode, not a VALIDATION_RULES row now).** Vanilla's `NewBubbleNPC` returns at once on a client
(`Main.netMode == 1`, EmoteBubble.cs 136-139), and the FindFrame emote branches test `Main.netMode != 1` (NPC.cs 70068,
70117, 70152ff). The port takes the netMode 0 path, so a multiplayer client would see the bubble where vanilla's client
shows none. Decide in step 13 how the port's client shows the bubble (the server's `SendData(91)` path or the local draw).

**Handoff (2026-12-07, after step 1).** Next: step 2 (the 3/4 exchange). It needs: a `can_talk` input for this NPC (the
probe's `ai_style` on the scenario NPC), the neighbour's `ai[2]` slot and its `can_talk` (a neighbour fixture in the
probe, slot k with `ai[2] = k`), and the port's `town_plain_group` to take the `CanTalk` branch for the plain types
(today `town_ai0_handled` returns false for 3/4 on the plain group). Then the same probe/checker pattern as step 1.

## 7c part 4 status (2026-12-07, emote batch: steps 1, 2 done; 3, 4 not)

| Step | State | Commit |
|---|---|---|
| 1. Snapshot v7 and the `EmoteContext` fields. Source per field: **player** (nearest, from the player rows): position and centre from the row (`x`, `y`, `width`/2, `height`/2), zones, `onFire`, `onFire2`, `poisoned`, `dead` from `EntitySnap.status` (v7 bits `SNAP_STATUS_*`), `selectedItem` type from `held_type` (v7), `statLife` from `life`, `statLifeMax2` from `life_max` (v7). **NPC** (anchored): type, centre, `position.Y`, fire and poison from the row and `status`. **World**: `day_time`, `time` and the clouds from `WorldSnap` (clouds are v7); the flags (expert, blood moon, eclipse, hard mode, pumpkin and snow moon, crimson, spawn meteor, party, DD2 ongoing and downed, the 24 `NPC.downedX`) from `WorldSnap.event_flags` (v7, bits `SNAP_EVENT_*`); max tiles, world surface and rock layer from the loaded `World` (`WorldGeo`). **Active NPC types** and **boss flag**: from the NPC rows (`status` bit 9). **other anchor**: not from the client yet (caller passes `None`; the 3/4 exchange needs it). Sweep: `SimSnapshotSweep` compares the world's new fields bit for bit and every row byte for byte. | done | `f3cabe2`, `031769a` |
| 2. The client's NPC layer: `pick_bubble` (ai[0] 7/19) builds the context (`Npcs::attach_emote_contexts`) and calls `emote::new_bubble_npc` with the presentation stream; the fixed emote of ai[0] 11 (`fx.emote`) was already drawn by `Effects` (no change). Checks: see the commit message (the headless run, flag-off byte identity, light, sky, framing, tests). | done | `e3bcba5`, `7ab47a8` |
| 3.1. 3/4 exchange (NPC.cs ~70095-70190): `CanTalk` of this NPC (`ai_style`, v6), `Main.npc[ai[2]]` (the neighbour's row, by slot from the rows), `CanTalk` of the neighbour, `PickNPCEmote` with the other anchor (`EmoteContext.other_type`, which step 1 leaves `None`) | not started | |
| 3.2. 16/17 (NPC.cs 70195-70400): the fixed emotes 36-38 with times 45/75; `localAI[2]`/`[3]` written on the neighbour and on itself: needs a presentation-side overlay keyed by slot first (decide before coding) | not started | |
| 3.3. 633's `ai[0]` 3/4/16/17 variants (same as 3.1 and 3.2) | not started | |
| 4. Plan status (this section), Handoff, CLAUDE.md pointer | this section (partial) | this commit |

**Limits of what is checked.** The sweep proves the packing is the same on both sides (same bytes, the sweep's
`Same()` is bytewise), not that each bit means what the name says: the bits were checked by reading the code, and the
headless bubble check used a scripted dump, not a live zone or event state. The emote ids of the client's bubbles are
picked by `PickNPCEmote` and are not compared in the headless run (`emote_pick_check` covers the pick).

**Found on the way (not fixed here, out of scope):** the `trs_client` test target did not compile at 2c1c057
(`FrameEffects.pick_bubble` missing in a test literal), fixed in `031769a`; the `PendingEffect` test literal was fixed in `7ab47a8`. The snapshot
decoder still accepts version 4 dumps with the current row size, which is wrong since v6 (row size changed); no
caller uses them.

**Decision still open (netcode, step 13).** The `netMode` question from the 2026-12-07 status above is unchanged: the
client takes the netMode 0 branch (one bubble, on the client that draws the NPC).

**Handoff (2026-12-07, after emote steps 1-2).** Next: 3.1 (the exchange). Needs: `other_type` from the neighbour row
(`ai[2]` of this NPC's row is in the snapshot for every NPC row, see step 1 of 7c part 3), `can_talk` of both with their
`ai_style` (rows carry it), the probe fixture with a neighbour (`csharp/spike/headless/DrawRecordProbe.cs`, the same
pattern as the 7/19 check: `[frame-seq]` lines and `npc_frame_check`), and the `town_plain_group` branch for 3/4 (today
`town_ai0_handled` returns false for 3/4 on the plain group). Then 3.2 with the overlay decided first. 633 last.
Commands and the fixture: the headless bubble check is in the commit message of `7ab47a8`; the scripted dump was made
from an oracle run (`SIM_SNAPSHOT_DUMP`, `NPC_FRAME_FIXTURE=1`, `ORACLE_SLOT=1`) and patched (ai[0], direction, velocity).

## 7c part 4 status (2026-12-07, emote batch steps 3.1-3.3 and 4-5 partly): the emote exchange, 16/17 and 633 in the frame and the client; probes 0 mismatches; headless and flag-off checks open

| Step | State | Commit |
|---|---|---|
| 3.1. `ai[0]` 3/4 exchange (NPC.cs 70095-70190): this NPC's bubbles at frameCounter 216 (time 70) and 320 (time 100), the neighbour's at 70 (time 90, only if its CanTalk); 4 spawns none; `Main.npc[ai[2]]` from the snapshot rows; `other_type` of `EmoteContext` from the other anchor | done | `e0e1f73` |
| 3.2. `ai[0]` 16/17 (NPC.cs 70195-70400): fixed emotes 36-38 (33-35 at the third counter) with times 45 and 75, one on each NPC; the picks draw `Main.rand.Next(2)` until a side is free, then `SelectRandom`, on the presentation stream. **Correction to the plan's 3.4 note:** vanilla writes only the neighbour's `localAI[2]`/`[3]` (never this NPC's); the bump goes to the neighbour's overlay (`FrameEffects::neighbour_bump`) | done | `17de867` |
| 3.3. 633's variants: the same branches (no type test in 3/4/16/17); its ai[0] 10/13 cycle was ported before | done | `17de867` |
| 3.4. Overlay: `Slot::local_ai` (reset with the slot), read as `Talk::local_ai` and the neighbour's; the simulation's own `localAI` is not written by the presentation side (coordinator decision) | done | `e0e1f73`, `17de867` |
| 4. Client: `Npcs::advance` builds `Talk` (CanTalk of both via `cantalk::can_talk`, the neighbour row by slot, the overlay); `attach_emote_contexts` takes the other anchor; `Effects` spawns the picked bubble on the right NPC and the pair (two `new_bubble`s) | done | `e0e1f73`, `17de867` |
| 5. Status, Handoff, CLAUDE.md pointer | this section | this commit |

**Checks.**
- Probe (`csharp/spike/headless/DrawRecordProbe.cs`, run folder `scratchpad/probe7c4s1`, offscreen, one process, scratch XDG and save paths): neighbour scenarios `a3n22`, `a4n22`, `a3n1` (step 1) and `a16n22`, `a17n22`, `a16n1` (step 2) for the 59 plain types, the pets, the slimes and the extra types (633 included). `npc_frame_check`:
  - step 1 run: 2,143 keys, 373,160 ticks: 0 index, 0 counter, 0 spriteDirection, 0 bubble-time and 0 anchor mismatches; 29 neighbour bubbles and 116 own bubbles compared;
  - steps 2-3 run: 2,407 keys, 457,640 ticks: 0 index, 0 counter, 0 spriteDirection, 0 bubble mismatches (time and anchor of every bubble, pairs included: 87 vanilla pairs), 0 pair emote ids outside 33-38, 0 writes to the NPC's own counters; `a17n22` spawns nothing on both sides.
- Limits: the pick's emote ids are not compared (`emote_pick_check` covers the pick); the pair's ids are checked for the set only. With both counters at 0 vanilla always picks 2 (no bump), so the fixture never moves the counters; the bump path is a unit test (`talk_pair_bumps_only_the_neighbours_counter_and_only_when_the_counters_allow`).
- Unit and layer tests: `cargo test -p trs_present -p trs_client` passes, including `talk_exchange_3_...`, `talk_pair_16_...`, `a_talking_pair_makes_the_exchange_on_both_sides_and_counts_the_neighbour`, `the_neighbour_counter_of_the_pair_is_the_overlay_and_resets_with_the_slot`.
- Builds: `tools/build-draw-probe.sh` errors=0 (probe only; no game C# changed in this batch).

**Found on the way (open, not explained).** In the probe, the neighbour's `Main.npc` slot is replaced by an empty `NPC` between ticks of the same scenario (the slot's `whoAmI` and `type` change; `NewNPCInstanceInSlot` is the one writer that makes such objects, and the probe does not call it). The fixture now re-places the two objects before each `FindFrame` call. Vanilla's `Main.npc[ai[2]]` read gives no neighbour bubble without the re-placement. The writer is not identified; it does not change the frame sequence, only which object the neighbour read sees.

**Not done in this batch (the next agent).**
1. Headless check of the talking pair: a v7 snapshot dump with a Guide pair (slot 1 `ai[0]` 3, `ai[2]` 2; slot 2 Guide) on `The_Dope_Base` (`scratchpad/worlds`, view 2145,274, 960x540), `TRS_NPCS=1 TRS_NPCS_LOG=1 TRS_SNAPSHOT_DUMP=<dump>`, expecting a bubble on both NPCs (one at 70 on the neighbour, one at 216 on the speaker) and a flag-off PNG byte check. No v7 dump with a pair exists on disk (the dumps there are older layouts); making one needs the oracle run (`SIM_SNAPSHOT_DUMP`, `NPC_FRAME_FIXTURE=1`, `ORACLE_SLOT=1`, on a slot copy) or a v7 encoder.
2. Flag-off PNG byte-identical against 00ba2fc (a scratch worktree build of `world_snapshot`): not run. The change is inert with `TRS_NPCS` unset (`Npcs::from_env` returns `None`), but the byte check is the gate.
3. The netMode question (step 13, unchanged): the client takes the netMode 0 branches, so a multiplayer client would see the 3/4 and 16/17 bubbles where vanilla's client shows none (`NewBubbleNPC` returns on netMode 1). Not a new VALIDATION_RULES row yet.
4. Gameplay reads of `localAI[2]`/`[3]` in the other AI routines that set `ai[0]` 3/4/16/17: not scanned (AI_007 does not read them; FindFrame's emote branch is the only town frame reader). The overlay is presentation-only, so it cannot change gameplay; it can only differ from vanilla's presentation if vanilla's counters are non-zero from other code.

**Handoff (2026-12-07, after the emote batch steps 3-4).** The emote batch is in the frame and the client for every town branch: 7/19, 3/4, 16/17 and 633 (plus 11 and 24 from before). Next: item 1 above (the headless check), then item 2 (the byte check), then the netMode row. Commits: `e0e1f73` (3.1), `17de867` (3.2-3.3). The NPC emote bug can be marked fixed only after item 1 shows the bubbles in the client.

## 7c part 4 status (2026-12-07, the overlay removed; the NPC emote bug fixed): the counters are the snapshot's, the headless pair check passes

The presentation no longer keeps `localAI[2]`/`[3]` of its own (`Slot::local_ai` and the bump of the neighbour's overlay are
gone). `npc_frame::Talk` and `Neighbour` take the counters from the snapshot rows (`EntitySnap.local_ai[2]`/`[3]`, the
simulation's values); `FrameEffects::neighbour_bump` is removed; the 16 branch keeps its in-call increments for the side
rule (vanilla does the same within one call). The presentation writes no counter.

| Step | State | Check |
|---|---|---|
| 1. Overlay removal: `npcs.rs` reads `counters_of(row)` for this NPC and the neighbour; `npc_frame::talk_pair` has no bump output; `npc_frame_check` feeds the counters of each probe line (`sl`, `nbl`: vanilla's localAI after the call, which is what the sim's row carries for that tick) | done | build and tests below |
| 2. Probe: `npc_frame_check` on the existing run (`scratchpad/probe7c4s1/run5.out`, the scenarios `a3n*` and `a16n*`, 2,407 keys, 457,640 ticks) | done: **0 index, 0 counter, 0 spriteDirection, 0 bubble-time, 0 anchor, 0 pair-id-out-of-set, 0 own-counter writes** (1,111 bubbles compared) | `cargo run --release -p trs_present --example npc_frame_check -- <run5.out>` |
| 3. Headless pair: a v7 dump built from `dump-7.bin` by a temporary encoder (removed; the dump is `scratchpad/pair/pair.bin`; The_Dope_Base slot copy, view 2145,274): a Guide at slot 1 with `ai[0]` 16 and `ai[2]` 2, a second Guide at slot 2 (`ai[0]` 0) 40 px to the right, the player row kept; `TRS_NPCS=1 TRS_DUST=1 TRS_NPCS_LOG=1 TRS_SNAPSHOT_DUMP=<dump> world_snapshot` (960x540) | done: `[client] effects: ... emote bubbles 2; made: ... emotes 6` (three pairs, at 40, 100 and 160: a bubble over each Guide each time); both Guides show a bubble in the picture (viewed) | scratch files in `scratchpad/pair/` |
| 4. Flag off (`TRS_NPCS`, `TRS_DUST` unset): PNG **byte-identical** to the `00ba2fc` build (a scratch worktree, removed) at 2145,274 and 2202,224 (960x540) | done | `cmp` |
| 5. `light_compare` (Kingdom_of_Hoodlums slot copy, `light-kingdom.bin`): 0 differ, PASS; `sky_compare` with `SKY_ATMO=0` (`sky.txt`): 1,044 times, 0 differ, PASS; `cargo test -p trs_render_vk --test light`: ok; `frame_compare` (Kingdom slot copy, `frames.bin`): 0 frames differ, 0 walls differ, 0 type/active differences | done | as listed |
| 6. Tests: `cargo test --release -p terraria_rs -p trs_present -p trs_client`: 1539, 25 and 176 passed | done | |

**Limits (open, recorded).**
- **The counters are one snapshot tick.** The client holds one dump (`TRS_SNAPSHOT_DUMP`), so in the client the counters
  stay as the dump has them: the side rule of a pair does not see the bumps of earlier pairs. The counters move only with a
  live per-tick snapshot (the netcode step). The overlay had let the client's counters move; that is given up on purpose
  (the coordinator's decision), and the emote ids of the client's pairs follow the dump's counters until the live feed.
- **Post-tick, not pre-tick, counters (resolved 2026-12-07: snapshot v8 carries the entry counters; see the pre-call counters section).** The row carried the counters after the sim's tick, so the side rule read one
  bump ahead of vanilla's in-call input (vanilla reads the counters before the call). The effect is on the emote ids
  only (which of 36-38 or 33-35 is said, and the presentation stream's draws): the time, the anchor, the frame and the
  bubble count do not change, and the probe checks those, not the ids. Decide before the live feed: keep it (a random
  presentation choice, in the same distribution class as the emote draws), or have the snapshot carry the pre-call values.
- The probe's neighbour-slot oddity (the slot's `NPC` object is replaced between ticks; the probe re-places it before each
  call) is still unexplained: an open probe item. It does not change the frame sequence, only which object the neighbour
  read sees.
- The netMode question (step 13, unchanged): the client takes the netMode 0 branches (one bubble per pair, on the client
  that draws the NPC); vanilla's client shows none of the `NewBubbleNPC` bubbles (`EmoteBubble.cs` 136-139). Netcode item
  on the step-13 list; not a VALIDATION_RULES row.

**Result.** The NPC emote bug (the ai[0] 3/4 and 16/17 bubbles missing from the client's NPC layer, and the headless check
open) is **fixed** on the single-player view: the speaker and its neighbour both show their bubbles in the headless run,
the probe has 0 mismatches, and the flag-off pictures and the light, sky and frame checks are unchanged.

**Handoff (2026-12-07, after the overlay removal).** The emote batch is closed for the single-player view. Next, in
order: the step-13 items (netMode of the bubbles, the pre-call counter question, the static-dump limit above); the
managed FindFrame retirement for the town types moves the 16/17 bumps into frame_sim (the note above) before NPC_FRAME_SIM
covers them; the neighbour-slot probe oddity stays open. Commits: this one (the overlay removal, the probe checker, the
plan and the CLAUDE.md pointer).

## 7c part 4 status (2026-12-07, the pre-call counters): the 16/17 side reads vanilla's counters on entry; the one-bump-ahead difference is fixed

**Option (a), as a per-row capture.** The side rule of `ai[0]` 16 reads the counters before the branch's own increments
(NPC.cs 70297-70300). Between `FindFrame`'s entry (NPC.cs 67547) and that branch nothing writes `localAI[2]`/`[3]` of this
NPC or of `Main.npc[ai[2]]` (checked by grep over 67547-70420: the only other `localAI` write there is `[0]`, at 67693). So
the values on entry are the values the branch reads. The sim records them in `NpcUpdateBridge` just before each
`FindFrame` (`SimHost.CaptureEmotePre`: this NPC's `localAI[2]`, `[3]`, then the neighbour's, for `ai[0]` 16 and 17), the
rows carry them as `EntitySnap.emote_pre` (snapshot version 8), and the buffer is cleared after each publish.

Why (a) and not the others: (b) (a side fact per row) is not enough, because the 33-35 check reads the in-call counters too,
so the counters would still have to be carried. (c) is not exact: a post-tick value `k` can come from `k-1` plus a bump or
from `k` with no bump, and the own counters can also move with another speaker's bump, so the entry values cannot be
derived from the post-tick ones.

**Change.** `snapshot.rs` (`emote_pre`, `SNAP_VERSION` 8); `SimHost.cs` (`SnapVersion` 8, `NativeEntitySnap.EmotePre`, the
capture and the clear); `NpcUpdateBridge.cs` (the capture before `FindFrame`); `npcs.rs` (the speaker's counters and the
neighbour's come from `emote_pre`, nothing is written); `npc_frame.rs` (`EmotePair.side`, the side the call took, a
diagnostic for the probe); `DrawRecordProbe.cs` (`slp`/`nblp`, the entry counters on each `[frame-seq]` line; scenarios
`k16n22` and `m16n22`: the speaker starts with `localAI[2]` = 1 or `[3]` = 1, so the side rule has a side each way);
`npc_frame_check.rs` (the pair check below; the own-counter check now compares with the entry values).

| Step | State | Check |
|---|---|---|
| 1. Snapshot v8 and the sim capture (`emote_pre`, `CaptureEmotePre`, the clear per publish) | done | `build-server.sh` and `build-host.sh`: errors=0; `cargo test --release -p terraria_rs -p trs_present -p trs_client`: 1539, 25 and 176 passed |
| 2. Presentation reads the entry counters (`npcs.rs`), the side on `EmotePair` | done | the `trs_client` test `the_pair_reads_the_snapshot_counters_and_never_writes_them` (updated to `emote_pre`) |
| 3. Probe pair check: vanilla's side (from the counter delta) and its id ranges (33-35 or 36-38 for each bubble) must be among the port's outcomes from the same entry counters over 64 streams | done: **0 of 348 pairs mismatch** with the entry counters; control (`PAIR_CONTROL=post`, the after-call counters, the old behaviour): **6 of 348** | `scratchpad/probe7c12` (the run), `check-pre.txt`, `check-post.txt`; `npc_frame_check` TOTAL: 0 index, 0 counter, 0 spriteDirection, 0 emote, 0 pair-id out of set, 0 own-counter writes |
| 4. Snapshot sweep on slot 1 (`ORACLE_SLOT=1 SIM_LIVE=1 SIM_EFFECTS=1 SIM_SNAPSHOT_SWEEP=1`, 600 ticks, The_Dope_Base, `SIM_SNAPSHOT_DUMP`) | done: layout ok (entity 160/160), `snapshot sweep: ticks 718, rows 13348, mismatches 0` (the first run used the stale cdylib and reported v7: rerun after `cargo build --release -p terraria_rs`) | `reports/run-server-*.log`; the dump `scratchpad/sweep8/dump8.bin` |
| 5. Headless pair: the v8 dump with slot 1 a Guide (`ai[0]` 16, `ai[2]` 2, `ai_style` 7), slot 2 a Guide 40 px to the right, the player row kept (a temporary Python edit of the dump, not kept; `scratchpad/pair8/pair8.bin`); `TRS_NPCS=1 TRS_DUST=1 TRS_NPCS_LOG=1 TRS_SNAPSHOT_DUMP=<dump> world_snapshot` (960x540) | done: `emotes 6` (three pairs at 40, 100, 160), both Guides show a bubble (viewed) | `scratchpad/pair8/on8.png` |
| 6. Flag off: PNG byte-identical to the 42691b0 build (a scratch worktree with its own target, removed) at 2145,274 and 2202,224 | done | `cmp` |
| 7. Light and frame checks: `light_compare` (Kingdom copy, `light-kingdom.bin`): PASS, 0 differ; `sky_compare` with `SKY_ATMO=0` on the 7a sky dump (`sky-7a.txt`, not regenerated; the sky code is unchanged): 1,044 times, 0 differ; `cargo test -p trs_render_vk --test light`: ok; `frame_compare` (Kingdom copy, `frames.bin`): 0 frames, 0 walls, 0 type/active differences | done | as listed |

**Result.** The one-bump-ahead side rule is fixed: the probe's pairs take the side and id ranges vanilla's pairs took, given
the same entry counters (0 of 348; the old rule gives 6 of 348 on the same run). VALIDATION_RULES is unchanged: this removes a
difference from vanilla, and no expected-difference row is added.

**Limits (open, recorded).**
1. The sim's capture is not exercised live. The 600-tick slot run has no `ai[0]` 16/17 NPC, and `NPC_FRAME_FIXTURE` spawns no
   town talkers, so the sweep checks the packing of `emote_pre`, not that the sim's capture equals vanilla's entry counters.
   Next: a sim run with a Guide pair (a census or a fixture with a town talker), comparing the rows' `emote_pre` with the
   probe's `slp`/`nblp` for the same tick.
2. The slot run's `[RUST] liquid` shadow line reports 2,122 mismatches (C# live). Not investigated here and not checked against
   the 42691b0 baseline; it is outside the NPC path.
3. The netMode row (step 13) and the probe's neighbour-slot oddity are unchanged.

**Handoff (2026-12-07, after the pre-call counters).** Next: limit 1 (a live pair in the sim), then limit 2 (the liquid shadow
line against the baseline). The client's counters are one dump until the live feed (the earlier limit, unchanged).


## 7c part 5 status (2026-12-07): the census; the ports not started

**Census (step 1, done).** `tools/gen-npc-port-status.py` (read only; `--groups` lists the type ids, `--list` one row per
type). Vanilla side: `npcFrameCount` gives 697 types; the type conditions (`type ==`, `typeCache ==`, `case N:`) inside
`FindFrame` (NPC.cs 67547-78323) and `DrawNPCDirect` (Main.cs 22742-26719). Port side: the frame groups in `npc_frame.rs`
(154 with 668), `PORTED_DRAW` in `npcs.rs` (85).

| Count | Value |
|---|---|
| Types in the game (`npcFrameCount`) | 697 |
| Drawn by the client (`PORTED_DRAW`) | 85 |
| Not drawn (stand-in) | 612 |
| Frame path ported | 154 (85 drawn, **69 not drawn**) |
| Not drawn, no frame path | 543 (453 with a FindFrame condition, candidates) |
| Not drawn, a DrawNPCDirect condition (candidates) | 216 |

The condition counts are upper bounds: `type ==` also appears in shared code (a generic branch such as `type == 1`), so
the candidate sets overlap the generic draw. The 69 frame-ported-not-drawn types are exact (they come from the port's
own group tables). The groups, ordered by types unlocked:

1. **69 frame-ported, not drawn** (quick wins: each needs its draw record and frame sequence check, then `PORTED_DRAW`):
   59, 71, 78, 79, 80, 81, 104, 108, 120, 124, 138, 140, 147, 160, 162, 181, 183, 184, 185, 190, 191, 192, 193, 194, 196,
   198, 203, 204, 207, 208, 209, 212, 213, 225, 227, 287, 310-314, 317, 318, 322-324, 333-336, 338-340, 369, 441, 453,
   460, 463, 535, 537, 630, 635, 658, 659, 663, 667, 676, 681, 683. Of these, 120, 124, 140, 160, 676, 681 and 683 are the
   ones the plan already lists as their own draw (trail, headgear, afterimage, glow mask, shader portrait, time).
2. **453 candidates with a FindFrame case and no frame path** (the largest group; the frame families come first). Not
   sorted into families yet: a family list needs the aiStyle grouping, which the census does not read.
3. **216 candidates with a DrawNPCDirect case** (glow masks, headgear, afterimages, trails, the special draws). Not
   sorted either.
4. **543 types with no frame path**, including 0-type ids that are unused in vanilla.

**Ports (steps 2-3): not started in this part.** The census is the only change. Each quick win needs a probe case
(`DrawRecordProbe.cs` `npcTypes` plus its needs, `tools/build-draw-probe.sh`), a draw-record check
(`npc_draw_check` with `tools/npc-draw-compare.py`) and the frame sequence check (`npc_frame_check`) before its type goes
in `PORTED_DRAW`. The glow-mask draw, 124's headgear and 140's afterimages are the next work, after the quick wins.

**Handoff (2026-12-07, after the census).** Next: the quick wins in order of their frame group (the walk and flyer types
190-194 first, then the town types with no effects), each with its probe case and its two checks. Commands: `python3
tools/gen-npc-port-status.py --groups`.

## 7c part 5 status (2026-12-07, the all-types sweep and the generated draw list): steps 1-3 done; step 4 not started

**Sweep (step 1, `9e0ecbb`).** `NPC_SWEEP_ALL=1` in `csharp/spike/headless/DrawRecordProbe.cs` (`ProbeNpcSweepAll`): every NPC
type `0 .. NPCID.Count-1` (697 entries; 0 is not an NPC type). Each type is drawn by vanilla's `DrawNPCDirect` in three states,
`<t>f0` (frame 0 facing right), `<t>fm` (middle frame, left) and `<t>fl` (last frame, right), under the no-lights stub and
fixed clocks, and its `FindFrame` runs for 120 ticks with the walk and airborne script (velocity, facing flips every 25 ticks,
`ai[1]`/`ai[2]` at 0). The probe loads vanilla's texture table through `AssetInitializer.LoadTextures` (reflection, mode 1, as
`Load(false)`); its minimap step (Main's managers) stops that method after the texture assignments. Draw randomness is reseeded
per draw. Run: one process, offscreen, scratch run folder (`<scratchpad>/probe-sweep`, XDG paths inside it), two runs, `cmp`
equal except the `[RUST]` counter line; the record of type 696 differs between runs (see UNSTABLE).

**Checker (step 2, `9ea6ede`).** `rust/crates/trs_present/examples/npc_sweep_check.rs` runs the port on the sweep's inputs:
`generic_draw` (668 `deerclops_draw`, 677 `faeling_draw`) for the draw states, `advance_fx` for the frame ticks. The comparer
`tools/npc-sweep-compare.py <sweep log> <record> <port output> --second-log <log> --second-record <record> --json <out>`
reuses `tools/npc-draw-compare.py`'s field compare and reads the frame rows. Statuses per type: PASS; DRAW (a port draw path
differs); FRAME (a ticked frame or effect count differs where the port handled the tick); NO_PORT_PATH (a draw differs for a
type outside the port's draw tables, or a tick the port did not handle differs); THROWS (vanilla threw; listed with the
exception); UNSTABLE (vanilla differs between the two runs). 668's frame is the simulation's (`frame_sim`), so the sweep does
not compare it (`SIM_FRAME`). The committed result is `tools/npc-sweep-status.json`.

**The flyers' facing (found by the sweep, `9ea6ede`).** Vanilla's `case 2` sets `spriteDirection` from the velocity for 2, 190-194,
317 and 318 (NPC.cs 75001-75006). The frame layer did not, so 2, 190-194 and 317-318 mismatched on facing at every tick. `flyer_group`
now does it (`flyer_turns`), and the client draws those types' facing from the frame state (`95d32bf`). Rotation of the flyers
is still the snapshot's (not compared by the sweep: the draw states carry vanilla's rotation).

**Generated list (step 3, `95d32bf`).** `tools/gen-npc-ported-draw.py` writes `rust/crates/trs_client/src/npc_ported_draw.rs`
(`PORTED_DRAW`, `is_ported`) from the PASS types; `--check` fails when stale. The hand list is gone from `npcs.rs`.

| Measure | Before (census, 7c part 5 status) | After |
|---|---|---|
| Types swept | 697 (census) | 697: 206 PASS (incl. type 0), 456 NO_PORT_PATH, 35 THROWS, 1 UNSTABLE (696) |
| Frame mismatches (sweep, draw-time frames) | 2, 190-194, 317, 318 (facing) | 0 |
| Enabled draw types (`PORTED_DRAW`) | 85 (hand list) | **205** (generated; type 0 excluded from the 206 PASS). All 85 old types are still enabled, 120 are new |
| Not drawn, frame-ported (the census's 69) | 69 | the flyers 190-194, 317, 318 and the other PASS ones are drawn now; the rest are NO_PORT_PATH (see below) |

Per-type primary statuses after step 3: PASS 206, NO_PORT_PATH 456, THROWS 35 (types 23, 36, 43, 50, 56, 60, 69, 70, 101, 120,
125, 127-131, 139, 151, 175, 246-249, 259, 260, 327, 328, 422, 493, 507, 517, 636, 657, 676, 681: their draw or FindFrame throws
in vanilla under this setup, so they are not compared; the exception is in the sweep log, `[sweep-throw]`).

Limits of the sweep (say these before enabling more): (a) the frame is swept at `ai[0]` 0 only, so states with an AI value
(the town block's `ai[0]`, the fighter's attack hold, the skeleton holds) are checked by the earlier probes, not by the sweep; the
sweep's effect counts (dust, gore, bubbles) are zero in vanilla for these scripts, so the port's effect checks there are vacuous;
(b) three draw states per type, one clock set, the no-lights stub only; (c) 35 types are not compared at all; (d) the TextureAssets
table is loaded through `LoadTextures` up to its minimap step, so a texture that loads after it may be missing for some types (that
is what the throws are, as far as the probe can tell); (e) 120 of the 205 enabled types have not been run in the client (the play
test waits for the quiet machine).

**Not done (step 4), in order by the NO_PORT_PATH aiStyle groups (sweep, non-throwing types):** aiStyle 3 (111 types: the fighter
and town families' frames and draws), 7 (46), 107 (20), 5 (16), 14 (15), 6 (14), 8 (13), 16 (13), 1 (12), 24 (11). Also the
glow-mask draw (second sprite from `TextureAssets.GlowMask`), 124's headgear, 140's afterimages and 120/160's trails (the
batch probe's 124, 140 and 160 still mismatch: `npc_draw_check` with `tools/npc-draw-compare.py` on the base probe, and 160's
base draw throws). 696 (PalworldFoxsparksDistressed) is UNSTABLE: its draw reads a source the probe does not seed; find it before
it is ported.

**Handoff (2026-12-07, after step 3).** Next: pick one aiStyle group from the sweep's NO_PORT_PATH list, port its frame and draw
in `npc_frame.rs` / `npc_draw.rs`, rerun the sweep (commands: `DRAW` `NPC_SWEEP_ALL=1` with `DRAW_RECORD`, then
`cargo run -p trs_present --example npc_sweep_check -- <sweep.out>` and `tools/npc-sweep-compare.py`, with `--second-log` from a
second run), write `tools/npc-sweep-status.json` from `--json`, and regenerate with `tools/gen-npc-ported-draw.py`. Commit each
group with its numbers. Check the flag-off world snapshot (cmp with the earlier frame) when the client changes.

## 7c part 5 status (2026-12-07, aiStyle 3, the armored bones 269-280): 12 types ported; the aiStyle 3 batch continues

**Sweep (rerun).** The vanilla probe (`NPC_SWEEP_ALL=1`, scratch run folder `scratchpad/probe-sweep`) ran twice (`c1`, `c2`): the
two DRAW_RECORDs differ only at type 696 (the UNSTABLE type), so the sweep's vanilla side is the same for the batch. Each
group then reruns the port side only (`npc_sweep_check` on the `c1` log, `npc-sweep-compare.py --second-log c2`). The baseline
before this group reproduces the committed `tools/npc-sweep-status.json` exactly.

**Port.** `npc_frame.rs`: `ARMORED_BONES_GROUP` (269-280) and `armored_bones_group` (NPC.cs 76776-76813: grounded walk from frame
2 with `frameCounter` += 2|vx| + 1 and a step above 6, wrap to 2 at the last frame; standing frame 0; airborne frame 0).
`npc_draw.rs` `generic_draw`: 277-280 take at least red 255 and green 175 from the light (Main.cs 23123-23131: the hell armored
bones' lava tint), before `GetAlpha` and `GetColor`.

| Measure | Before (`2df3cb7`) | After |
|---|---|---|
| PASS | 206 | **218** (+269-280) |
| NO_PORT_PATH (incl. with THROWS / UNSTABLE) | 468 | 456 |
| THROWS | 23 (+12 NO_PORT_PATH+THROWS) | 23 (+12) |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 205 | 217 (generated from the 218 PASS, type 0 excluded) |

Smoke: `cargo test --release -p trs_present -p trs_client` passes (25 and 176); headless `world_snapshot` flag-off PNG is
byte-identical to `scratchpad/flagoff-base.png` (`TRS_NPCS` unset). Probe unchanged, so no `build-draw-probe.sh` run.

**Handoff (after the armored bones).** The aiStyle 3 NO_PORT_PATH list still has 99 types. The next families, by FindFrame
block (NPC.cs line of the `case`, body length): Salamanders 498-506 (70763, 50 lines), desert ghouls 524-527 and 528-529
(70822, 70860), 508/532/580/582 (70981), scarecrows 305-309 (73527, 22), 449-452 (72315), 379-391 (72495-72663), the
vortex and stardust group 409-429 (71034-71598), and the singles 243, 163-164, 236, 239, 530, 166, 199, 214-220, 290-293, 343,
351, 348-350, 257-258, 110-111, 206, 461, 466, 469, 471, 480-482, 586, 624, 631, 635. Commands: `scratchpad/sweep7c/check.sh`
(port side only) after `scratchpad/sweep7c/run-probe.sh <label>` (vanilla side, two runs for UNSTABLE).

## 7c part 5 status (2026-12-07, aiStyle 3, batch 2: salamanders, desert, walkers, the ghoul glow): 237 PASS

**Port.** `npc_frame.rs`: `SALAMANDER_GROUP` (498-506, NPC.cs 70763-70800; `ai[2]` above 0 holds frames 8/9 by `ai[1]`), `DESERT_GHOUL_GROUP`
(524-527, 70826-70859), `DESERT_LAMIA_GROUP` (528-529, 70860-70890), `WALKER_GROUP` (508, 532, 580, 582, 70981-71015). `npc_draw.rs`:
`ghoul_glow_draw` (types 525-527: after the body, `GlowMask[169 + type - 525]` at the body's place, colour (200, 200, 200, 100), Main.cs
26640-26655); the body's placement is factored into `body_place`. Client: `npcs.rs` loads `Images/Glow_169`-`171` for those types
and waits for them (as the Deerclops' glow); the sweep checker names them `Images/Glow_N`.

**Not covered by the sweep.** The sweep runs `ai[0]` 0 with `ai[1]`/`ai[2]` at 0: the salamanders' attack frames (`ai[2]` above 0)
are ported from the code but not compared. Stated, not verified.

| Measure | Before (armored bones commit `ac7f69b`) | After |
|---|---|---|
| PASS | 218 | **237** (+498-506, 524, 528, 529, 508, 532, 525-527, 580, 582) |
| NO_PORT_PATH (incl. with THROWS / UNSTABLE) | 456 | 437 |
| THROWS | 23 (+12) | 23 (+12) |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 217 | 236 |

Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` byte-identical to `flagoff-base.png`.

**Handoff (2026-12-07, after the aiStyle 3 batch 2, `32b7e3d`).** Done in 7c part 5 step 4: aiStyle 3 armored bones (269-280), salamanders
(498-506), desert ghouls and lamias (524-529), walkers (508, 532, 580, 582), the ghouls' glow (525-527). Sweep: 237 PASS, 437 NO_PORT_PATH.
Remaining aiStyle 3 (80 NO_PORT_PATH types): 47, 67, 109, 110, 111, 140, 163, 164, 166, 168, 199, 206, 214-220, 236, 239, 243, 257, 258,
290-293, 305-309 (scarecrows, FindFrame block at NPC.cs 73527), 343, 348-351, 379-391, 409-429, 449-452, 461, 464, 466, 468-471, 480-482,
494-495, 520, 530, 586, 624, 631, 635 (the sweep status file lists them). Then aiStyle
7 (46), 107 (20), 5 (16), 14 (15), 6 (14), 8 (13), 16 (13), 1 (12), 24 (11). Not yet: the sweep frame script at `ai[]` values other than 0
(the salamanders' attack frames are ported but not swept). The vanilla side is `scratchpad/sweep7c/run-probe.sh` (two runs; the two DRAW_RECORDs
differ only at 696); the port side `scratchpad/sweep7c/check.sh <label>`; the status goes to `tools/npc-sweep-status.json` and the list is
regenerated with `tools/gen-npc-ported-draw.py`.

## 7c part 5 status (2026-12-07, aiStyle 3, batch 3: scarecrows, crawdads, bone throwers): 248 PASS

**Port.** `npc_frame.rs`: `SCARECROW_GROUP` (305-309, NPC.cs 73527-73550: facing from `direction` while standing; frame 5, 0, 3 or 1 by
`velocity.Y`), `CRAWDAD_GROUP` (494-495, 70571-70648: `ai[2]` attack frames 5/6/7, else the walk cycle), `BONE_THROWER_GROUP` (449-452,
72315-72381: `ai[2]` throw frames from `ai[1]`, else the walk cycle). No draw change (the generic draw matches vanilla for them).

| Measure | Before (`32b7e3d`) | After |
|---|---|---|
| PASS | 237 | **248** (+305-309, 494, 495, 449-452) |
| NO_PORT_PATH | 437 | 426 |
| THROWS | 23 (+12) | 23 (+12) |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 236 | 247 (generated from the 248 PASS, type 0 excluded) |

The sweep runs `ai[1]`/`ai[2]` at 0, so the crawdads' attack frames and the bone throwers' throw frames are ported from the code and not
compared (stated, as for the salamanders). Smoke: `cargo test --release -p trs_present -p trs_client` passes (25, 176); flag-off
`world_snapshot` (default args `2145,274`) byte-identical to `scratchpad/flagoff-base.png`. Probe unchanged.

**Next (7c part 5, aiStyle 3 remaining):** vortex and stardust 409-429 (block 71034-71672; 416 reads another NPC's frame, 422 THROWS, 518 in
its own block), then 379-391, the singles.

**Handoff (2026-12-07, after aiStyle 3 batch 3, `28e42d6`).** Done: 305-309, 494, 495, 449-452 (sweep 248 PASS, 426 NO_PORT_PATH,
`PORTED_DRAW` 247). The vortex and stardust block was read but not ported (the next group). Notes for it, from NPC.cs 71034-71672:
- 417 reads `ai[0]` (0: walk frames from `|vx| * 1.1` per tick over 6 with a reset at 48; 1: `9 + ai[1]/6`; 5: `13 - ai[1]/6`; else 14);
  the sweep covers `ai[0]` 0 only.
- 419 and 415 have an `ai[2] < 0` branch that reads the current frame (`frame.Y / num`) and uses `frameCounter` as a running counter;
  the state (`frame`, `frameCounter`) is per slot, so the port keeps it.
- 416 reads another NPC's frame (`Main.npc[ai[0]]`, type 415) and needs a snapshot input: not ported; the sweep will list it as NO_PORT_PATH.
- 422 THROWS in vanilla's setup (the sweep); 518 has its own block (71145) and is not in 409-429.
- 425, 426, 427, 429 and 428 are the velocity-driven walk cycles with clamps (`frame > 9 || < 2` style checks); port them literally.
Procedure unchanged: port in `npc_frame.rs` (a const group and a `fn`, dispatched in `advance_with`), `scratchpad/sweep7c/check.sh <label>`
(the vanilla sweep logs in `scratchpad/probe-sweep` are reused), then `cp` the `status-<label>.json` to `tools/npc-sweep-status.json`,
`tools/gen-npc-ported-draw.py --check`, the flag-off `world_snapshot` cmp (default args `2145,274`), `cargo test -p trs_present -p trs_client`.

## 7c part 5 status (2026-12-07, aiStyle 3, the vortex and stardust group 409-429): FindFrame ported for 17 types; 7 more types PASS

**Port.** `npc_frame.rs`: `VORTEX_GROUP` (409, 410, 411, 415-421, 423-429; 412-414 have no FindFrame case and 422 throws in vanilla's
setup), `vortex_group` (NPC.cs 71034-71672, each `case` literally; `frame` as an index, `return` for `break`). 416 takes the frame of
`Main.npc[ai[0]]` (415) through `FrameInput.host` (`Host`: its type, its sheet's `IsLoaded`, its draw-time frame), filled by
`Npcs::host_of` in `trs_client/src/npcs.rs` from the slot of the row at index `ai[0]`. `frame_rotation`: 417 at `ai[0]` 0 is upright
(NPC.cs 71113, `rotation = 0`), applied where the client builds the draw. `npc_draw.rs`: `glow_mask_of` and `mask_glow_draw` (the
single glow mask after the body, at the body's place with its frame; colour rules `Full`, `Dim`, `Plain` from Main.cs 26480-26570):
409 (138), 410 (137), 411 (136), 412 (157), 413 (158), 420 (147), 421 (146), 423 (145), 424 (144), 429 (151). The client loads these
sheets (`mask_glow`) and waits for them, as for the ghouls. The sweep checker names glow sheets `Images/Glow_N` for any `1_000_100..999`.

| Measure | Before (`28e42d6`/`162c02d`, sweep 248 PASS) | After |
|---|---|---|
| PASS | 248 | **255** (+409, 410, 411, 412, 413, 428, 429) |
| NO_PORT_PATH | 426 | 419 |
| THROWS | 35 | 35 (422 is one of them) |
| UNSTABLE | 1 (696) | 1 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 247 | **254** (generated from the 255 PASS, type 0 excluded) |

Frame ticks of the ported but not passing types (415-421, 423-427) match vanilla in the sweep (no FRAME note); their draws still
mismatch (below). Smoke: `cargo test --release -p trs_present -p trs_client` passes (177 and 176, incl. the new
`vortex_crystal_takes_the_vortexian_frame_and_stardust_branches_follow_ai0`); flag-off `world_snapshot` (2145,274) byte-identical to
`scratchpad/flagoff-base.png`; flag-on `world_snapshot` (`TRS_NPCS=1`) runs with 0 errors (this world has no NPC rows, so the layer
draws nothing there). The probe is unchanged (no `build-draw-probe.sh` run). Vanilla side: the two-run logs in `scratchpad/probe-sweep`.

**Not passing, and why (the group's remaining list, for the next step):**
- 414: the glow's colour tint from `localAI[2]` (Main.cs 26530-26570 `type == 414` branch).
- 415, 416, 417, 418, 419: several glow sprites, some in loops with `GetAlpha`-dependent offsets and alpha (415: 1 + 4; 417: 1 + 4; 419:
  1 + 4 or the `ai[2] < -6` branch; 418: 1 + 4 with a 64-grey pass and one 161 pass; 416: see Main.cs 26578-26586 and the 416 case).
- 420, 421, 423, 424: the body is drawn 3 times in vanilla (echo draws, colour (0, 51, 51, 50) in the record) before the glow; not read.
- 425: the glow plus `DrawPrettyStarSparkle` (`ai[3]`), not ported.
- 426, 427: their glows (GlowMask 153, 152) are drawn outside the switch (Main.cs ~23679-23682 area: to confirm when read).
- 422: THROWS in vanilla's setup (the sweep does not compare it).

**Limits and open points (say these before enabling):**
- The sweep runs `ai[0]` 0 with `ai[1]`/`ai[2]` 0, so the branches with `ai[2] < 0` (415, 419), `ai[2] > 0` (424), `ai[2] == 1` (423, 425),
  `ai[1]` gates (409, 411, 423, 426), the 417 states `ai[0]` 1/5/else, 418's `ai[0]` 2/-2, and 421's `ai[0] == 5` are ported from the code,
  not compared.
- Facing: the group writes `spriteDirection` (draw-only). As for the fighter and zombie groups, the client draws a non-flyer's facing
  from the snapshot, not from the frame state (`flyer_turns` only). If the snapshot's facing is stale for these types, the sprite flips
  wrongly in the client. Not checked in the client (no play test): open point for the user's client run.
- 416's `IsABestiaryIconDummy` branch (the bestiary icon's own counter) is not ported: the layer never draws bestiary dummies.
- 416 reads 415's slot frame in row order: a vortexian drawn after its crystal shows its previous tick's frame. Vanilla reads the live
  frame in draw order, so a one-tick offset is possible when both move in the same tick.

**Handoff (2026-12-07, after the vortex group).** Commits: this group's commit (see git log). Sweep 255 PASS, 419 NO_PORT_PATH,
`PORTED_DRAW` 254. Remaining in 409-429: 414, 415-421 (glows, echoes), 422 (throws), 423-427 (draws as listed), 425 (sparkle). Remaining
aiStyle 3 singles and blocks (from the list in the batch 2 handoff): 379-391 (72495-72663), 243, 163-164, 236, 239, 530, 166, 199,
214-220, 290-293, 343, 351, 348-350, 257-258, 110-111, 206, 461, 466, 469, 471, 480-482, 586, 624, 631, 635; and 47, 67, 109, 140,
168, 464, 468, 520 (listed in the sweep status file). Procedure unchanged (`scratchpad/sweep7c/check.sh <label>`, then the status copy,
`tools/gen-npc-ported-draw.py --check`, the flag-off cmp, `cargo test`).

## 7c part 5 status (2026-12-07, aiStyle 3 singles, the thrower walks 468 and 481): 257 PASS

**Port.** `npc_frame.rs`: `THROWER_WALK_GROUP` (468, 481) and `thrower_walk_group` (NPC.cs 72371-72495): the grounded walk
(frame at least 2, `frameCounter` += 2 |vx| a tick, step past 6, wrap to 2 at 15), the throw frame `15 + k` from `ai[1]` while
`ai[2]` is above 0 (not swept: the sweep runs `ai[2]` at 0). Standing still is frame 1 for 481 and 0 for 468; airborne is frame 0
for 481 and 1 for 468. No draw change (the generic draw matches vanilla for them).

| Measure | Before (`d6a4f06`, sweep 255 PASS) | After |
|---|---|---|
| PASS | 255 | **257** (+468, 481) |
| NO_PORT_PATH | 419 | 417 |
| THROWS / UNSTABLE | 35 / 1 | 35 / 1 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 254 | 256 (generated from the 257 PASS, type 0 excluded) |

Smoke: `cargo test --release -p trs_present -p trs_client` passes (25, 177); flag-off `world_snapshot` (2145,274) byte-identical to
`scratchpad/flagoff-base.png`. Probe unchanged (no `build-draw-probe.sh` run). Vanilla side reused: `scratchpad/probe-sweep/sweep-c1.out`
and `sweep-c2.out` (the port side was rerun first: 255 PASS reproduced).

**Handoff (2026-12-07, after 468/481).** Still in the aiStyle 3 singles list: 379-391 (72495-72663), 243, 163-164, 236, 239, 530, 166,
199, 214-220, 290-293, 343, 351, 348-350, 257-258, 110-111, 206, 461, 466, 469, 471, 480, 482, 586, 624, 631, 635, 47, 67, 109, 140,
168, 464, 520. Procedure: `scratchpad/sweep7c/check.sh <label>`, then `cp scratchpad/probe-sweep/status-<label>.json
tools/npc-sweep-status.json`, `tools/gen-npc-ported-draw.py`, the flag-off `world_snapshot` cmp (default args `2145,274`, world
`scratchpad/ws-world.wld`), `cargo test -p trs_present -p trs_client`.

## 7c part 5 status (2026-12-07, aiStyle 3 singles, 520): frame ported, draw not (257 PASS)

**Port.** `npc_frame.rs`: `LAND_WALK_520_GROUP` and `land_walk_520_group` (NPC.cs 72830-72858): the grounded walk (counter += |vx|,
past 6 the frame steps, or resets to 0 under |vx| 0.2; wrap to 1 at the last frame; still is frame 0), airborne frame 1. The sweep's
frame ticks for 520 now match (the "frame ticks without a port path 115" note is gone).

**Not passing:** 520 stays NO_PORT_PATH with 9 draw mismatches. Vanilla's draw (Main.cs 26327-26345, `type == 520`) adds
`GlowMask[164]` (colour (255, 255, 255, 0) with the body's place) and a sparkle (`Extra[56]`, `localAI[3]` as its angle, Main.cs
26340-26350): not a small special draw, so it is listed, not ported. The type is not in `PORTED_DRAW`.

Sweep: 257 PASS, 417 NO_PORT_PATH, 35 THROWS, 1 UNSTABLE, DRAW / FRAME mismatches 0 / 0 (unchanged: 520 was not passing before).
Smoke: the flag-off `world_snapshot` and `cargo test` are as in the 468/481 section (the code change is in a draw-time path that
only runs for types in `PORTED_DRAW`; the flag-off cmp is repeated in the commit).

## 7c part 5 status (2026-12-07, aiStyle 3 singles and the `case 46:` critters): 308 PASS

**Port.** New module `trs_present/src/npc_frame_singles.rs` (`SINGLES`, `advance`; dispatched first in `npc_frame::advance_with`):
the FindFrame blocks of 379-383, 385-389, 391 (NPC.cs 72495-72700), 243, 164/236/239/530, 163, 67/217-220, 109, 199, 480, 482, 631, 466,
471, 166, 351, 343, 290, 110/214-216/293, 206, 350, 111/291/292, 257, 258, 348, 349, 168/470, the shared `case 46:` block (46, 47, 303, 337,
443, 464, 540, 614, 646-652; aiStyle 3 and 7) and 624, each literally in index units. `FrameInput` gains `ai3` (471) and `local_ai0`
(168/470), filled by the client from the snapshot row (`ai[3]`, `local_ai[0]`); the sweep checker reads them as `ai3`/`lai0` when the
log has them (the current sweep does not: 0, as in vanilla's `SetDefaults`). 631 with `ai[2]` in (0, 100) reads the target player and
`Collision.CanHit`: not handled (the client keeps its fallback). Draw unchanged.

| Measure | Before (`0b401c7`) | After |
|---|---|---|
| PASS | 257 | **308** (+51: 46, 47, 67, 109-111, 163, 164, 166, 168, 199, 206, 214-220, 236, 239, 243, 257, 258, 290-293, 303, 337, 343, 348-351, 379, 380, 385, 391, 443, 464, 466, 470, 471, 480, 482, 530, 540, 614, 624, 631) |
| NO_PORT_PATH | 417 | 366 |
| THROWS / UNSTABLE | 35 / 1 | 35 / 1 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 256 | **307** |

Frame ticks now match but the draw does not (own draws, not ported): 381-383, 386-389, 646-652. Not ported: 461 and 586 (their `wet`
branch writes `direction` and reads `wet`, which the snapshot does not carry; the 7c audit's B2 types) and 469 (`ai[2] == 1` writes
`direction`). The sweep runs `ai[0..3]` and `localAI[0]` at 0, so the `ai[2]` attack frames (379/380, 386, 110 group, 206, 350, 111 group,
290, 480/482's `ai[2] < 0`), 466's `ai[2] < 0`, 471's `ai[3]`, 387's `ai[0]` and 168/470's `localAI[0]` rows are ported from the code and
not compared yet. Smoke: `cargo test --release -p trs_present -p trs_client` (25, 178); flag-off `world_snapshot` (2145,274)
byte-identical to `scratchpad/flagoff-base.png`; `gen-npc-ported-draw.py --check` ok. Probe unchanged.

## 7c part 5 status (2026-12-07, frame-only blocks of the other aiStyles, batch 2): 360 PASS

**Port.** `npc_frame_singles.rs` takes 52 more types, each block literally: 604/605, 669, 619, 566/567, 496/497, 509, 377/446, 378, 376,
473-476 (the mimics, all `ai[0]` states), 479, 390, 438, 359, 347, 263, 244, 595-601, 444, 250, 141, 222 (`localAI[0]`), 165/237/238/240/531,
174, 177, 143, 145, 170/171/180, 148/149 (the 168 block), 469 (its `ai[2] == 1` `direction` write and `rotation` are `frame_sim`'s; the
draw side uses the snapshot's `direction`, which is the one after that write), and the aiStyle 39 tail after the switch (NPC.cs 78244-78320)
for 153, 154, 496, 497 (vanilla runs it after the `case`, so 496/497 count their walk twice while falling; found by the sweep).
`npc_frame::frame_rotation` now takes `ai` and `velocity`: 473-476 `rotation = 0` in their states, 444 `velocity.X * 0.3f` (the client passes
the row's). 263's `frame.Y < 2` is in pixels in vanilla's client (only the first row): ported as `frame <= 0`.

Not ported (frame-only list): 357, 448, 485-487 (tile slope reads, `localAI[0]` writes and an accumulating `rotation`), 144 (a
`localAI[3]` counter), 589 (`Main.rand` frame waits and dust), 461 and 586 (`wet`), 302/304 (walk group with facing), 121 (flyer with a
`localAI` write), and the rest of the list below.

| Measure | Before (`508420e`) | After |
|---|---|---|
| PASS | 308 | **360** (+52) |
| NO_PORT_PATH | 366 | 314 |
| THROWS / UNSTABLE | 35 / 1 | 35 / 1 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 307 | **359** |

Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` (2145,274) byte-identical; generated list checked.
Probe unchanged. The sweep's `ai[]` at 0 limit applies (the mimics' states 1-8, 145's `ai[1] >= 3`, 390/438's `ai[]` reads are not compared).

## 7c part 5 status (2026-12-07, frame-only blocks batch 3: flyers, fish-free swimmers, bats, critters): 409 PASS

**Port.** `npc_frame_singles.rs` takes 52 more: 113/114, 61, 252/301, 122 (`ai[3]`), 74/297/298/442, 671-675, 362/364/608, 602, 62/66, 156,
the 63 block (63, 64, 103, 242, 256; its `ai[1] == 1` branch `return`s), 75, 155, 329, 86, 152/158/226, the bat block 48/49/51/93/210/211/316/664,
330, 42/231-235, 205, 176, 115. `frame_rotation` gains their unconditional `rotation = velocity.X * k` writes (k 0.1, 0.2 for 210/211,
0.05 for 122, 0.15 for 330). 86: its facing write also runs when `wet`, which the snapshot does not carry; the client draws 86's
facing from the snapshot, so only the sweep's facing state is affected (the sweep runs dry).

Not ported, with the reason: `wet` (not in the snapshot): 55, 57, 58, 65, 102, 157, 241, 363, 365, 465, 592, 603, 607, 609, 615 (and
461, 586); `rotation` written only when `velocity.X != 0` (the last write must persist, which the stateless `frame_rotation` cannot
give): 116, 133 (also `life`), 224, 587; `localAI` writes or tile reads: 221, 357, 448, 485-487, 144; `Main.rand` in the frame: 589, 611,
689, 150 (dust), 151 (dust); 63/64/103 frames match but their draws do not.

| Measure | Before (`71ad3f2`) | After |
|---|---|---|
| PASS | 360 | **409** (+49) |
| NO_PORT_PATH | 314 | 265 |
| THROWS / UNSTABLE | 35 / 1 | 35 / 1 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 359 | **408** |

Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` (2145,274) byte-identical; generated list checked.
Probe unchanged.

## 7c part 5 status (2026-12-07, frame-only blocks batch 4: critters, aiStyle 5 and 8): 432 PASS

**Port.** `npc_frame_singles.rs`: the 299 block (299, 538, 539, 639-645; its `aiStyle == 3` turn branch never runs for these aiStyle 7
types), 300/447/610, 366/367, 5, 6/173, 94, the caster block (29, 32, 45, 172, 281-286, 693; 32 reads `localAI[3]`: `FrameInput.local_ai3`,
the client passes the row's), and 302/304 (the `case 1:` walk with their facing; they share 244's arm). The client tests that used type 5
as the unported example use 589 now.

Not ported (critters): 230, 593 (an accumulating `rotation` while falling), 361/445/687 and 616/617 (`wet`), 628 (`Main.WindForVisuals`),
121 (a `localAI` write in the flyer case). Frames match but draws do not: 94, 639-645, 693.

| Measure | Before (`5b10645`) | After |
|---|---|---|
| PASS | 409 | **432** (+23) |
| NO_PORT_PATH | 265 | 242 |
| THROWS / UNSTABLE | 35 / 1 | 35 / 1 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 408 | **431** |

Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` (2145,274) byte-identical; generated list checked.

## 7c part 5 status (2026-12-07, the THROWS fix in the sweep probe): 35 -> 4 THROWS, 696 stable

**Cause.** The probe's `LoadTextures` call stopped at `Main.instance.waterfallManager.LoadContent()` (AssetInitializer.cs 771; the
manager is created by `Main.Initialize`, which the probe does not run), so BoneArm, Chain(s), Golem, Probe, PumpkingArm and the other
tables after it were never set; `GameShaders.Misc` was empty (`DyeInitializer.Load`, also in `Main.Initialize`); and `Main.dust` had
null slots, so FindFrame's `Dust.NewDust` (23, 60, 151) threw. **Fix** (`DrawRecordProbe.cs`, sweep setup only): the dust slots, a
`WaterfallManager` before `LoadTextures` (it now runs to its last manager step, after every texture assignment), and `DyeInitializer.Load()`.
No vanilla code changed. `build-draw-probe.sh`: errors 0.

**Check.** Two vanilla runs (`sweep-d1`, `sweep-d2`, scratch run folder as before): their records are identical, 696 included (it is no
longer UNSTABLE). Against the old `c1` record, ignoring the global `seq` counter, only the 29 formerly throwing types and 696 differ: no
passing type's draw changed. The frame rows are identical except 23, 60, 151 (they now run). The port side is
`scratchpad/sweep7c/check-d.sh` (the d1/d2 logs).

| Measure | Before (`8d6a9c1`) | After |
|---|---|---|
| PASS | 432 | **433** (+676) |
| NO_PORT_PATH | 242 | 260 (+30 formerly throwing or unstable types, now compared) |
| THROWS | 35 | **4** (422, 493, 507, 517: the pillars' shield draw reads `Filters.Scene[key].GetShader()` and `GameShaders.Misc["ForceField"]` with an immediate-mode batch; not set up in the probe) |
| UNSTABLE | 1 (696) | **0** |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 431 | **432** |

Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` (2145,274) byte-identical.

## 7c part 5 status (2026-12-07, the GetAlpha glow masks: gem critters and 24): 448 PASS

**Port.** `npc_draw.rs`: `GlowColor::Alpha` (`GetAlpha(Color.White)`) and `glow_mask_of` entries for 24 (`GlowMask[360]`), 639-645 (286)
and 646-652 (287) (Main.cs 25949-25960; same place, frame, origin and rotation as the body). The client loads and draws them through the
existing `mask_glow` path. `npc_frame_singles.rs`: the frame blocks of 24 (NPC.cs 77930), 533 (70892) and 490 (73466; `rotation =
velocity.X * 0.15f` in `frame_rotation`); 533 and 490 still have their own draws.

| Measure | Before (`d4fa853`) | After |
|---|---|---|
| PASS | 433 | **448** (+24, 639-652) |
| NO_PORT_PATH | 260 | 245 |
| THROWS / UNSTABLE | 4 / 0 | 4 / 0 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 432 | **447** |

Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` (2145,274) byte-identical. Probe unchanged
(the vanilla side is `sweep-d1`/`d2`; port side `scratchpad/sweep7c/check-d.sh`).

## 7c part 5 status (2026-12-07, single glow masks batch 2): 459 PASS

**Port.** `npc_draw.rs`: `GlowColor::Fixed` and `glow_mask_of` entries for 386, 388, 389 (`Color(255, 255, 255, 0)`), 405/406 (dim),
407 (full), 344 (`Color(200, 200, 200, 100) * 0.5f`), 533 (`Color(255, 255, 255, 100)`), 472 (plain), 653, 654 (`Color(255, 255, 255, 0)`);
472, 653 and 654 place the glow without `num46`/`gfxOffY`, 653 one pixel higher (Main.cs 26449, 26098-26102). `npc_frame_singles.rs`: frames
of 405/406, 407, 472 (its `direction`/`rotation` are `frame_sim`'s), 344, 653 (444's block, with its rotation), 355/358/654 (`localAI[2]`:
`FrameInput.local_ai2`, from the row). The sweep checker names every `1_000_000..999` texture `Images/Glow_N` (indices under 100 were
named as the body). Not ported: 387's glow (it reads `ai[0]`, which `NpcDraw` does not carry), 383 (its second draw reads another NPC),
355/358 (Firefly/LightningBug textures), 160/209 (`townNpcVariationIndex` picks the glow).

| Measure | Before (`cf03076`) | After |
|---|---|---|
| PASS | 448 | **459** (+344, 386, 388, 389, 405, 406, 407, 472, 533, 653, 654) |
| NO_PORT_PATH | 245 | 234 |
| THROWS / UNSTABLE | 4 / 0 | 4 / 0 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 447 | **458** |

Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` (2145,274) byte-identical.

## 7c part 5 status (2026-12-07, the per-type draw offsets): 466 PASS

**Port.** `npc_draw.rs`: `type_offsets` (`num45`, `num46`, `num47` from `NPCAddHeight`, Main.cs 23237-23370: 108/124/625, 357
(`localAI[0]`), 467, 537, 581, 490, 484, 483, 477, 478, 606, 612/613, 469 at `ai[2] == 1`, 262, 264, 266, 268, 288, 694 (`direction`,
`ai[3]`, `frame.Y`), 688) and `half_size` (4/125/126, 63/64/103, 69, 262, 264), used by `generic_draw` and the glow masks. The client
fills `num45`-`num47` from the row (it passed 0 before, so 469 at `ai[2] == 1` and 108, 124, 537, 625 were drawn 2-14 px off; 469 and
537 were already enabled). The checker fills them the same way. 626, 627 and 692 read `wet` (not in the snapshot) and are left out.

| Measure | Before (`5058426`) | After |
|---|---|---|
| PASS | 459 | **466** (+63, 64, 103, 108, 478, 490, 537) |
| NO_PORT_PATH | 234 | 227 |
| THROWS / UNSTABLE | 4 / 0 | 4 / 0 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 458 | **465** |

Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` (2145,274) byte-identical.

## 7c part 5 status (2026-12-07, frames of the offset types): 472 PASS

**Port.** `npc_frame_singles.rs`: 4/125/126 (NPC.cs 77856, `ai[0] > 1` second phase rows), 266 (`ai[0]`, `localAI[2]`), 264/268 (250's block),
467 (`ai[0] == 1` opening), 477 (`velocity.Length() / 4f`). Not ported: 262 (reads `life`), 612/613 (`Main.rand`), 625, 688, 692, 626/627
(`wet`), 483 (an accumulating `rotation` at `ai[0] == -1`), 484/606 (the slope block), 694 (not read yet).

| Measure | Before (`a910d5b`) | After |
|---|---|---|
| PASS | 466 | **472** (+4, 264, 266, 268, 467, 477) |
| NO_PORT_PATH | 227 | 221 |
| THROWS / UNSTABLE | 4 / 0 | 4 / 0 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 465 | **471** |

Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` (2145,274) byte-identical.

## 7c part 5 status (2026-12-07, GetAlpha in full and the aiStyle 10 white light): 475 PASS

**Port.** `npc_draw.rs` `get_alpha` is now vanilla's whole method in its order (NPC.cs 94730-95007): type 1's `ai[1]` cases, 147/184 at
`ai[1]` 1103/593, 402, 484, the 542-545 doubling, 681, 683/687, 658-660, 662, 454-459/521, 636, 583-585, 516, 522/523, 395/519, 370
(`ai[0]`), 30/665, 25/59/60, 360, 655, 352, 72, 288, 289, 254-261 and 374/375/634/635, 549, 63/64/75/103/400. `NpcDraw` gains `ai0`/`ai1`
(the client passes the row's; 147 and 184 were enabled without their `ai[1]` cases before). Not ported: type 1's `ai[1] == 8 &&
Main.getGoodWorld` and 440's `Main.expertMode` (world flags; 440 is not enabled). `generic_draw` draws 34, 289 (aiStyle 10) and 72 with
white light (Main.cs 23368).

| Measure | Before (`6b82749`) | After |
|---|---|---|
| PASS | 472 | **475** (+635, 658, 659) |
| NO_PORT_PATH | 221 | 218 |
| THROWS / UNSTABLE | 4 / 0 | 4 / 0 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 471 | **474** |

Their draws now match but their frames are not ported: 34, 72, 288, 352, 360, 374, 375, 634, 660, 687 (next). Smoke: `cargo test
--release -p trs_present -p trs_client` passes; flag-off `world_snapshot` (2145,274) byte-identical.

## 7c part 5 status (2026-12-07, frames of the GetAlpha types): 481 PASS

**Port.** `npc_frame_singles.rs`: 34, 72, 288, 352, 360 (359's block), 375, 289 (`ai[3]`), 83/84/179 (`ai[0] == 2`), 583-585 (`rotation =
velocity.X * 0.1f` in `frame_rotation`). Not ported: 374 (a `localAI[0]` write and an accumulating `rotation`), 660 (a `localAI[0]` write),
687 (`wet`), 634 (dust from `Main.rand`). 83, 84, 179, 289, 583-585 still have their own draws.

| Measure | Before (`54a1755`) | After |
|---|---|---|
| PASS | 475 | **481** (+34, 72, 288, 352, 360, 375) |
| NO_PORT_PATH | 218 | 212 |
| THROWS / UNSTABLE | 4 / 0 | 4 / 0 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 474 | **480** |

Smoke: `cargo test --release -p trs_present -p trs_client` passes (25, 178); flag-off `world_snapshot` (2145,274) byte-identical.

## 7c part 5 status (2026-12-07, the sweep's AI-state phase): 481 PASS, 94 of them with AI-state gaps

**Probe (`DrawRecordProbe.cs`, sweep only).** After the 120 walk ticks each type runs 240 more `FindFrame` ticks (`ph=ai`, ticks 120-359):
eight 30-tick segments, one AI field set per tick and the rest 0, mostly grounded (`vx` 1.5 for 14 of 20 ticks, `vy` -2 in the last 10 of each
segment, facing flips every 15): 0 `ai[2]` = 1..30; 1 `ai[2]` = -1..-30; 2 `ai[2]` = 5 with `ai[1]` = 0, 2, .. 58; 3, 4, 5 `ai[0]` = 1, 2, 5
with `ai[1]` = 0..29; 6 `ai[3]` = 1 then -1; 7 `localAI[0]` = 2, 3, 4 with `localAI[2]` = `localAI[3]` = 1. The rows carry the inputs as set
before the call (`ai0`-`ai3`, `lai0`, `lai2`, `lai3`); a throw is `[sweep-throw-ai]` and ends the phase (none in this run). `build-draw-probe.sh`
errors 0. The checker passes the row's `ai1`, `ai3`, `lai0`, `lai2`, `lai3` into `FrameInput`.

**Compare (`tools/npc-sweep-compare.py`).** A handled AI-state tick that differs is FRAME, as before; an unhandled one is noted ("AI-state ticks
without a port path") and does not change the status, so the PASS list keeps its meaning for the walk script and the AI phase is a work list.
The default `--ported-draw` is now `npc_ported_draw.rs` (it still named `npcs.rs`, which lost the list in `95d32bf`).

**Result** (two vanilla runs `e1`/`e2`, records identical; scratch run folder `reports/tmp-7c/probe-sweep`): PASS 481, NO_PORT_PATH 212,
THROWS 4, UNSTABLE 0, DRAW/FRAME 0/0, the same statuses as the committed `tools/npc-sweep-status.json`. Every handled AI-state tick matches
vanilla. 94 PASS types have AI-state ticks the port does not handle (the town types at `ai[0]` 1, the fighter holds of 21/31/73, 35, 85,
135, 341, 492, 629, 695 ...: the compare output lists them).

## 7c part 5 status (2026-12-07, the wet group): 508 PASS

**Snapshot.** `SNAP_STATUS_WET` (bit 11 of `EntitySnap::status`, an NPC's `wet`; `SimHost.NpcStatus` sets it). No layout or version
change (the status word is version 7's). `FrameInput.wet`, `NpcDraw.wet` and `OffsetInput.wet` carry it; the client reads it from the row.

**Port.** `npc_frame_singles.rs`, each block literally: 363/365/609 and 603 (their `rotation` in `frame_rotation`, which takes `wet`), 157,
55/57/58/102/241/465/592/607, 615 (`ai[2]`), 688 (`ai[2]`), 65, 692 (`ai[0]`; `spriteDirection = -direction`), 461 and 586 (their wet `direction`
write is `frame_sim`'s; the frame layer's facing takes the same velocity rule, so it equals the snapshot's), 361/445/687, 616/617, 625,
626/627 (facing from the velocity: `flyer_turns` now includes them, so the client draws their facing from the frame state); 86's facing
write now also runs while `wet`. `npc_draw.rs`: `type_offsets` 626/627 (`num46` -2 wet, 2 dry) and 692 (6 / 10); `half_size` 626/627 while
wet (`frame.Size() * 0.5 + (0, -4)`).

**Probe and compare.** A fourth draw state `<t>fw` (frame 0, facing right, `wet`) and a ninth AI segment (ticks 360-389, `wet`, `ai[]` 0); the
rows carry `wet=`. The compare reads the `fw` marks. Two vanilla runs `f1`/`f2`: the records differ only at type 696 (a 1-px jitter in its
`f0` draw; it is NO_PORT_PATH anyway and is listed UNSTABLE again). `build-draw-probe.sh` errors 0.

| Measure | Before (`e292326`) | After |
|---|---|---|
| PASS | 481 | **508** (+55, 57, 58, 65, 102, 157, 241, 361, 363, 365, 445, 461, 465, 586, 592, 603, 607, 609, 615, 616, 617, 625, 626, 627, 687, 688, 692) |
| NO_PORT_PATH | 212 | 185 |
| THROWS / UNSTABLE | 4 / 0 | 4 / 1 (696, also NO_PORT_PATH) |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 480 | **507** |

Smoke: `cargo test --release -p trs_present -p trs_client` passes (25, 178); `build-host.sh` and `build-server.sh` errors 0; flag-off
`world_snapshot` (The_Dope_Base, 2145,274) byte-identical to the one built at `e292326`.

## 7c part 5 status (2026-12-07, the DD2 ground troops and the echo block): 524 PASS

**Draw.** `npc_draw_echo.rs` (new): the echo block of `DrawNPCDirect` (Main.cs 23415-23808) for 552-557, 561-563, 566-573 and 578: the
per-type `num47`, the 568/569 and 570/571 flip, the spawn fade ring (`localAI[3] < 60`: three copies at `8 * num58`, the body lerped from
transparent), 568/569's pink ring, their `GlowMask[224]` ring and the 16 `Extra_89` circles (`localAI[0] > 0`), 566/567's `Extra_80` flame
(`localAI[3] >= 115`), the body at the centre. `NpcDraw` gains `ai2`, `local_ai`, `velocity`, `global_time`; `textures_of` lists the extra
sheets, which the client loads by name (`Npcs::named`). The other types of the block (426-428, 521, 523, 541-546, 558-560, 574, 575, 581,
583-585, 618, 620, 661: afterimages from `oldPos`, glows) are not ported yet.

**Frames.** `npc_frame_singles.rs`: 552-554, 555-557, 561-563, 568/569 (the 27-step attack cascade), 570/571, 572/573 (the attack frame and
its emote bubble 3 for 60 ticks: `singles::advance` now takes the effects), 578 (`rotation` in `frame_rotation`), with the shared walk
tail `dd2_walk`.

**Probe and compare.** Two AI draw states per type: `fa` (middle frame, left, `ai[]` 2/30/30/0, `localAI[0]` 30, `localAI[3]` 30) and `fb`
(last frame, right, `ai[]` 1/10/0/0, `localAI[0]` 90, `localAI[3]` 120); the draw-state lines carry `ai2`, `ai3`, `localAI0`-`localAI2`;
`[tex-size]` lines give the extra and glow sheet sizes. As the AI-state frame ticks, the AI draw states' mismatches are noted ("AI-state
draw mismatches") without a status. `tools/npc-draw-compare.py` reads a null `src` as the whole texture. Two vanilla runs `g1`/`g2`: the
records differ only at 696, as before.

| Measure | Before (`d14c0ad`) | After |
|---|---|---|
| PASS | 508 | **524** (+552-557, 561-563, 568-573, 578) |
| NO_PORT_PATH | 185 | 169 |
| THROWS / UNSTABLE | 4 / 1 | 4 / 1 (696) |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 507 | **523** |

The DD2 types handle every AI-state frame tick and match both AI draw states. Six older PASS types differ in the AI draw states: 1, 59,
147, 184, 537 (the slimes' held item, `DrawNPC_SlimeItem` at `ai[1] > 0`, not ported) and 695 (2 draws); 94 older PASS types have
AI-state frame ticks without a port path (the town `ai[0]` 1 and others).

Smoke: `cargo test --release -p trs_present -p trs_client` passes (25, 178); flag-off `world_snapshot` byte-identical to `e292326`'s;
`build-draw-probe.sh` errors 0.

## 7c part 5 status (2026-12-07, the echo block's afterimage types): 536 PASS

**Draw.** `npc_draw_echo.rs` takes 426, 427, 428, 541, 542-545, 546, 581, 583-585: the afterimages (`oldPos[k]` for `k` = 1, 1 + `num53`, ..
below `num52`, fading by `(num52 - k) / num55`; the trail comes from the snapshot's trail table in the client and from the probe's `oldpos`
in the checker), 426's turquoise ring, 541's gold ring and its `GlowMask[216]` ring and glow, the 427/426 glow masks (152, 153, placed from
`Bottom`), 546's `Extra_76` (rotation from `velocity.X`). `echo_draw` takes the trail. Frames (`npc_frame_singles.rs`): 541 (its `ai[0]`
attack rows), 542-545, 581. Not ported in the block: 521, 523, 558-560, 574, 575, 618, 620, 661 (their frames read `rotation`
accumulation, `Main.rand` dust or the `ai[0]` 2 trails; next).

| Measure | Before (`007d6c7`) | After |
|---|---|---|
| PASS | 524 | **536** (+426, 427, 541-546, 581, 583-585) |
| NO_PORT_PATH | 169 | 157 |
| THROWS / UNSTABLE | 4 / 1 | 4 / 1 (696) |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 523 | **535** |

The new types match both AI draw states and handle every AI-state frame tick. Probe unchanged (vanilla side `g1`/`g2`). Smoke: `cargo test
--release -p trs_present -p trs_client` passes; flag-off `world_snapshot` byte-identical.

## 7c part 5 status (2026-12-07, the worm segments' centre draw and 414's glow): 546 PASS

**Draw.** `npc_draw_echo.rs`: the branch after the echo block (Main.cs 24384-24391), the body alone at the centre, for 371, 454-459 and
621-623 (the generic draw placed them from the bottom: 19-32 px off). `npc_draw.rs`: 414's glow (`GlowMask[159]`, (255 - alpha) with alpha 0,
tinted from `localAI[2]` when it is not 0, Main.cs 26556-26568). 371's frame and 402's draw (324 draws) are not ported.

| Measure | Before (`d7b387d`) | After |
|---|---|---|
| PASS | 536 | **546** (+414, 454-459, 621-623) |
| NO_PORT_PATH | 157 | 147 |
| THROWS / UNSTABLE | 4 / 1 | 4 / 1 (696) |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 535 | **545** |

Probe unchanged (`g1`/`g2`). Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` byte-identical.

## 7c part 5 status (2026-12-07, the stardust teal ring, `frame6` and the bat block's other types): 552 PASS

**Port.** `npc_draw.rs` `generic_draw`: 420, 421, 423, 424's four teal copies before the body (Main.cs 25620-25633, `9 + 3 cos(2 pi t)` px
out, `Teal * (r / 12) * 0.8` with alpha halved); 182 and 289 draw the frame 2 px shorter (`frame6`, Main.cs 25614-25617).
`npc_frame_singles.rs`: the bat block (NPC.cs 75771) now also runs 82, 137, 182, 253, 662 (their `rotation` in `frame_rotation`); 82, 137,
253 and 662 still differ in their own draws (afterimages), so only 182 passes.

| Measure | Before (`dfb99a1`) | After |
|---|---|---|
| PASS | 546 | **552** (+182, 289, 420, 421, 423, 424) |
| NO_PORT_PATH | 147 | 141 |
| THROWS / UNSTABLE | 4 / 1 | 4 / 1 (696) |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 545 | **551** |

Probe unchanged (`g1`/`g2`). Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` byte-identical.

## 7c part 5 status (2026-12-07, the generic afterimages (140) and the post-body sheets): 557 PASS

**Port.** `npc_draw.rs`: `afterimage_draw` (Main.cs 25487-25515), called before `generic_draw` by the client and the checker with the trail
(the snapshot's trail table): 94 (`oldPos` 1, 3, 5, colour * (10 - k) / 15) and 125-131, 139 at `ai[3] == 0`, 140 (`oldPos` 9, 7, .. 1, / 20),
placed from the bottom without `num45`, `num46`, `gfxOffY`. `post_glow_name` / `post_glow_draw` (Main.cs 25961-25972): 125's `Eye_Laser`,
139's `Probe` and 134-136's `Dest1`-`Dest3` over the body (the client loads them by name). The Dest sheets are drawn only when the light is
not black, so the sweep (no-lights stub) does not exercise them: they are ported from the code (the fallback rule), 134-136 were already
enabled without them. 127-131's other draws (the Prime arms) are not ported.

| Measure | Before (`5596e13`) | After |
|---|---|---|
| PASS | 552 | **557** (+94, 125, 126, 139, 140) |
| NO_PORT_PATH | 141 | 136 |
| THROWS / UNSTABLE | 4 / 1 | 4 / 1 (696) |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 551 | **556** |

Probe unchanged (`g1`/`g2`). Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` byte-identical.

## Handoff (2026-12-07, after the 7c part 5 session: AI-state sweep, wet, DD2, echo block, worms, afterimages)

- **Numbers.** Sweep 481 -> **557 PASS**, NO_PORT_PATH 212 -> **136**, THROWS 4 (422, 493, 507, 517: the pillars' shield shaders), UNSTABLE 1
  (696, a 1-px jitter in vanilla's draw; also NO_PORT_PATH), DRAW / FRAME 0 / 0. `PORTED_DRAW` 480 -> **556**.
- **Sweep tooling now.** Probe (`NPC_SWEEP_ALL=1`): six draw states per type (`f0`, `fm`, `fl`, `fw` wet, `fa`/`fb` AI draw states), 390
  frame ticks (120 walk, then nine 30-tick AI segments incl. one `wet`), `[tex-size]` lines. Compare: the AI draw states and unhandled
  AI-state ticks are noted, not a status ("AI-state ..." lines; the summary counts PASS types with such gaps: 94 frame, 6 draw).
  Scratch (gitignored): `reports/tmp-7c/probe-sweep` (run folder: copies of the probe exe/pdb and `Terraria.bin.x86_64`, links to the
  reference runtime and to the embedded libraries under their assembly names, `xdg/`, `home/`, `save/`), `reports/tmp-7c/bin/run-probe.sh
  <label>` (vanilla side), `V1=g1 V2=g2 reports/tmp-7c/bin/check.sh <label>` (port side; then copy `status-<label>.json` to
  `tools/npc-sweep-status.json` and run `tools/gen-npc-ported-draw.py`). The current vanilla logs are `g1`/`g2`.
- **Checks at the end.** `cargo test --release -p trs_present -p trs_client` pass; flag-off `world_snapshot` (The_Dope_Base, 2145,274)
  byte-identical to `e292326`'s; `build-host.sh`, `build-server.sh`, `build-draw-probe.sh` errors 0; plan 67 `frame_compare` 0 differences,
  plan 68 `light_compare` PASS, `sky_compare` (`SKY_ATMO=0`) 1044 times 0 differ, `trs_render_vk --test light` passes (on a copy of
  Kingdom_of_Hoodlums in the scratch folder).
- **Remaining NO_PORT_PATH (136), by kind.** D = draw, F = frame.
  - Echo block rest: 521, 523, 558-560, 574, 575, 618, 620, 661 (DF); 576/577 (the ogres' own draw; frame is `frame_sim`'s), 564/565 (DF).
  - Ghost / afterimage draws: 82, 137, 138, 253, 662 (D; frames done), 127-131 (Prime: arms and the rest), 402 (worm head, 324 draws).
  - Held-item and arm draws: 381-384 (Martian gun arm `Extra_0` + `Glow_24`), the slimes' `DrawNPC_SlimeItem` at `ai[1] > 0` (1, 59, 147,
    184, 537: PASS, gap noted in the AI draw states).
  - Multi-glow / sparkle: 415-419, 425, 387 (reads `ai[0]`), 355/358 (Firefly textures), 160/209 (`townNpcVariationIndex` glow), 124
    (headgear), 120 and 160 (trails), 681 and 686 (special), 636.
  - Frames that read what the snapshot does not carry: tiles and slopes (357, 448, 484-487, 606), `Main.rand` (60, 150, 151, 589, 611, 612,
    613, 634, 689), accumulating `rotation` (116, 133, 224, 230, 483, 587, 593), `localAI` writes (121, 144, 221, 374, 660), `life` (133, 262),
    `Main.WindForVisuals` (628), 694.
  - Bosses and singles with own draws: 36, 43, 50, 56, 69, 70, 71, 83, 84, 101, 175, 179, 246-249, 259, 260, 267, 315, 325, 327, 328, 345,
    346, 356, 370-373, 392-400, 437, 439, 440, 488, 491, 516, 518-520, 522, 548, 549, 551, 594, 655, 657, 685, 690, 693, 696, 23 (F).
- **Next.** The echo block's rest (same module, `npc_draw_echo.rs`; frames in `npc_frame_singles.rs`), then the ghost draws (82, 137, 138,
  253, 662), the Martian arms (381-384), the slime item draw.

## 7c part 5 status (2026-12-07, the echo block's rest and the DD2 sheet draws): 571 PASS

**Draw.** `npc_draw_echo.rs` takes the rest of the echo block (Main.cs 23415-23808): 558-560, 574, 575 (afterimages at `ai[0]` 2
only), 521 (ten afterimages shrinking to 0.3), 523 (the hot-pink ring from `localAI[0]` / `localAI[1]`), 620 (`num47` -9, its own
origin, the gold ring and afterimages), 618 (the `ai[0]` 1 and 3 rings, the `Extra_59` rings drawn inside the switch with their
non-uniform scale, `Extra_129` over the body) and 661 (the ring from `ai[2]`, the hue ring and the faint white body). `sheet_draw`
(new) takes the two DD2 branches outside the block: the ogres 576/577 (Main.cs 24073, a 5 x 10 sheet) and the Dark Mage 564/565
(24180, 5 x 9, the breathing ring and `GlowMask[225]` with its ring). Their `frame.Y` is the raw cell index, not
`frame.Y / frame.Height`.

**Frames.** `npc_frame_singles.rs`: 618, 521, 523, 558-560, 574/575, 620, 564/565 (the three attack cascades), and 661 joins
444/653. `npc_frame::frame_rotation` gains 661 and 558-560 (along the velocity at `ai[0]` 2). 574/575 turn their rotation from
its own last value (`AngleTowards`, 0.02 a tick): `FrameState` gains `rotation` (seeded from the snapshot when the slot gets the
NPC), and the client draws it for `turns_rotation` types. 576/577's frame is `frame_sim`'s (the snapshot's, as the Deerclops).

**Compare.** `tools/npc-sweep-compare.py`: `SIM_FRAME` adds 576, 577 (frame from the simulation, not swept); `RAW_FRAME` (677,
564, 565) compares `fy`. The client passes the raw index as `frame.Y` for 564/565 (frame layer) and 576/577 (snapshot).

| Measure | Before (`eb7ec61`) | After |
|---|---|---|
| PASS | 557 | **571** (+521, 523, 558-560, 564, 565, 574-577, 618, 620, 661) |
| NO_PORT_PATH | 136 | 122 |
| THROWS / UNSTABLE | 4 / 1 | 4 / 1 (696) |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 556 | **570** |

The 14 types also match both AI draw states and every AI-state frame tick the probe checks. Probe unchanged (vanilla `g1`/`g2`).
Smoke: `cargo test --release -p trs_present -p trs_client` passes (two new frame tests); flag-off `world_snapshot` (The_Dope_Base,
2145,274) byte-identical to the base.

**Gap (open).** 574/575's own `FindFrame` dust is not ported: the 8 flame dust when the frame reaches 9 and the `Main.rand` pairs
after it (type 6, at `Center + (56 * dir, -30).RotatedBy(rotation)` and `oldPos[3]`). Those ticks advance the frame and return
`false` (not handled). The probe counts only dust 139-142 and 216, so the sweep cannot see this dust: it needs a frame effect kind
and its own check.

## Handoff (2026-12-07, after the echo block's rest)

- **Numbers.** Sweep **571 PASS**, NO_PORT_PATH **122**, THROWS 4 (422, 493, 507, 517), UNSTABLE 1 (696), DRAW / FRAME 0 / 0.
  `PORTED_DRAW` **570**. Status file `tools/npc-sweep-status.json` from the port run `e2`.
- **Remaining NO_PORT_PATH**, by kind (the echo block is done; the rest as in the previous Handoff):
  - Ghost / afterimage draws: 82, 137, 138, 253, 662 (D; frames done), 127-131 (Prime: arms and the rest), 402.
  - Held-item and arm draws: 381-384 (Martian gun arm), the slimes' `DrawNPC_SlimeItem` at `ai[1] > 0`.
  - Multi-glow / sparkle, frames that read what the snapshot does not carry, bosses and singles: unchanged.
- **Next.** The ghost draws (82, 137, 138, 253, 662), then the Martian arms (381-384), the slime item draw; also the 574/575
  flame dust above.

## 7c part 5 status (2026-12-07, the ghost draws: 82, 137, 138, 253, 662): 576 PASS

**Draw.** `npc_draw.rs`: 662's cyan copies before the body (Main.cs 25636-25652: eight back along `velocity * 10`, then four
on a `4 + 2 cos(2 pi t)` circle), next to the stardust teal ring; 82 and 253 in `post_glow_draw` (Main.cs 26104-26119:
`Wraith_Eyes` / `Reaper_Eyes` in white without `num46`, 253 three pixels higher, then 9 / 19 copies back along the velocity,
`110 - 10k` / `210 - 20k` clamped at 0); `post_trail_draw` (new) for 137 and 138 after the body (Main.cs 26045-26060: `oldPos`
1-9, `GetShimmerColor((150, 100, 150, 50) * (10 - k) / 15)`). The client loads the two eye sheets by name and calls
`post_trail_draw` after the generic draw; so does the checker (`POST_GLOW` gains the eye sheets). Frames were already done.

| Measure | Before (`1e9b427`) | After |
|---|---|---|
| PASS | 571 | **576** (+82, 137, 138, 253, 662) |
| NO_PORT_PATH | 122 | 117 |
| THROWS / UNSTABLE | 4 / 1 | 4 / 1 (696) |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 570 | **575** |

The five also match both AI draw states. Probe unchanged (`g1`/`g2`); status from the port run `e3`. Smoke: `cargo test
--release -p trs_present -p trs_client` passes; flag-off `world_snapshot` byte-identical to the base.

**Next.** The Martian gun arms (381-384: `Extra_0` and `Glow_24`), then the slimes' held item (`DrawNPC_SlimeItem` at
`ai[1] > 0`), then the 574/575 flame dust; the rest of NO_PORT_PATH as in the Handoff above (Prime 127-131, 402, the
multi-glow types, the frames that need snapshot data, the bosses and singles).

## 7c part 5 status (2026-12-07, the Martian gun arms and the officer: 381-384): 580 PASS

**Draw.** `npc_draw.rs` `martian_draw` (Main.cs 26163-26325), after the body: 381 and 382 draw the gun arm (`Extra_0` with its
`GlowMask[24]`; `Extra_1`) at the per-frame shoulder offset, the arm cell from `ai[2]` (3 while airborne), in the light colour; 383
draws `GlowMask[11]` and, when `Main.npc[ai[2] - 1]` is an active 384, the 384 sheet over it in (100, 100, 100, 0). 384 draws nothing
of its own (Main.cs 25415): the client skips it, and its sheet comes with the linked 383. The client loads the sheets by name
(`martian_textures`) and finds the linked 384 among the rows; the checker has no linked 384 (the probe's `ai[2]` states point at no
active 384), so the shield draw is ported from the code, not swept.

| Measure | Before (`9663015`) | After |
|---|---|---|
| PASS | 576 | **580** (+381-384) |
| NO_PORT_PATH | 117 | 113 |
| THROWS / UNSTABLE | 4 / 1 | 4 / 1 (696) |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 575 | **579** |

The four also match both AI draw states (381's arm cell from `ai[2]`). Probe unchanged (`g1`/`g2`); status from the port run `e4`.
Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` byte-identical to the base.

**Next.** The slimes' held item (`DrawNPC_SlimeItem` at `ai[1] > 0`: 1, 59, 147, 184, 537 pass but differ in the AI draw states),
then the 574/575 flame dust; the rest of NO_PORT_PATH (113) as in the Handoff above.

## 7c part 5 status (2026-12-07, the slimes' held item): 580 PASS, the AI-state draw gaps of 1, 59, 147, 184, 537 closed

**Draw.** `npc_draw.rs` `slime_item_draw` (`Main.DrawNPC_SlimeItem`, Main.cs 27302-27389), before the body of 1, 59, 147, 184 and
537 at `ai[1] > 0` (the item is `ai[1]`): fitted to 22 x 18 (14 x 14 at `ai[0] == -999`, with that branch's `addedRotation` rules),
placed and tilted by the slime's frame, white with alpha 0 for 75, flipped for 539 facing left, `GetShimmerColor`. The item's source
rectangle is `item_draw_frame` (`Main.GetItemDrawFrame`): the whole sheet, or for the `Main.itemAnimations` entries
(`item_animation`: 75 ping-pong, 3580, 3581, the souls, 3453-3455, 4068-4070 not animating, the 86 `IsFood` items) the cell of
`DrawAnimationVertical` after the client's ticks, two pixels short. 5644 (`DrawAnimationScryingOrb`, driven by `Main.rand`) is not
ported (drawn whole). The 594 balloon's call (the slime under it) is not ported (594 is not drawn yet).

**Check.** The checker reads the item sheets' sizes from the vanilla record (`tex_size` of `Images/Item_N`; the probe's `[tex-size]`
lines do not list items): `npc_sweep_check <log> [<record>]`, and `reports/tmp-7c/bin/check.sh` passes the record. The five slimes
had 17-19 AI-state draw mismatches each (the `fa`/`fb` states hold items 30 and 10); now 0. PASS types with AI-state draw
mismatches: 6 -> 1 (695).

| Measure | Before (`0771387`) | After |
|---|---|---|
| PASS | 580 | 580 |
| AI-state draw mismatches of the slimes | 87 | **0** |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |

The item animation's phase is the client's (counted from its start; vanilla's from the game's start): recorded in
`VALIDATION_RULES.md`. Smoke: `cargo test --release -p trs_present -p trs_client` passes (new `item_frames_follow_vanillas_draw_animations`);
flag-off `world_snapshot` byte-identical to the base.

**Next.** The 574/575 flame dust (a frame effect kind and its own check), then the rest of NO_PORT_PATH (113): Prime 127-131 and
402, the multi-glow and sparkle types (415-419, 425, 387, 355/358, 160/209, 124, 120, 681, 686, 636), the frames that need snapshot
data, the bosses and singles (list in the Handoff above).

## 7c part 5 status (2026-12-07, 574/575's flame dust): the gap of the echo block closed, from the code

**Port.** `npc_frame::FlameDust` (`FrameEffects::flame`), set by 574/575's frame block (NPC.cs 68790-68840) on the ticks that spawn
it: `offset` is `(56 * spriteDirection, -30).RotatedBy(rotation)` from the centre (the frame state's facing and rotation), `burst` the
8 dust when the frame reaches 9, `pair_max` the `Main.rand.Next(max)` bound of the two dust after it (5, then 4, 3, 2, 1 past
`frameCounter` 60, 180, 300, 600; only while `ai[0] < 3`). The client (`effects.rs`) spawns them through the ported `NewDust`: the
burst (kind 6, alpha 100, velocity * 3, scale 0.6, fadeIn 1.2, no gravity, no light), and the pairs (kind 6, alpha 50, scale 0.3,
fadeIn 1.5, no gravity, no light) at `Lerp(vector4 + (oldPos[3] - position), vector4, n / 10 + 0.1)`, `oldPos[3]` from the trail
table (574/575 are in it), each pair's `Next(max)` drawn from the presentation stream (the 2026-12-03 deferred-effects row).
The NPC layer's unwired count includes the flame.

**Check.** Not swept: the probe counts only dust 139-142 and 216, and the pairs' draws are the presentation stream's by design, so
those ticks keep returning `false` (noted, not compared). Unit test: 574 attacking reaches frame 9 at tick 44 with the burst, the
first pair bound 5 and the offset (56, -30). Sweep unchanged: 580 PASS, same list. Smoke: `cargo test --release -p trs_present -p
trs_client` passes; flag-off `world_snapshot` byte-identical to the base.

## Handoff (2026-12-07, after the echo block, ghosts, Martian arms, slime item, 574/575 flame)

- **Numbers.** Sweep **580 PASS**, NO_PORT_PATH **113**, THROWS 4 (422, 493, 507, 517), UNSTABLE 1 (696), DRAW / FRAME 0 / 0;
  PASS types with AI-state draw mismatches 1 (695). `PORTED_DRAW` **579**. Status from the port run `e6` (vanilla `g1`/`g2`).
- **Tooling change.** `npc_sweep_check <log> [<record>]` reads the item sheets' sizes from the vanilla record;
  `reports/tmp-7c/bin/check.sh` passes it (`V1=g1 V2=g2 reports/tmp-7c/bin/check.sh <label>`).
- **Remaining NO_PORT_PATH (113).** Prime 127-131 (arms and the rest), 402 (worm head, 324 draws); multi-glow and sparkle 415-419,
  425, 387, 355/358, 160/209, 124, 120 and 160 (trails), 681, 686, 636; the frames that read what the snapshot does not carry (tiles,
  `Main.rand`, accumulated `rotation`, `localAI` writes, `life`, wind: list in the earlier Handoff); the bosses and singles with own
  draws (36, 43, 50, 56, 69-71, 83, 84, 101, 175, 179, 246-249, 259, 260, 267, 315, 325, 327, 328, 345, 346, 356, 370-373, 392-400,
  437, 439, 440, 488, 491, 516, 518-520, 522, 548, 549, 551, 594, 655, 657, 685, 690, 693, 696, 23).
- **Next.** The multi-glow and sparkle group (one module, mostly glow masks), then Prime and 402, then the snapshot-data frames
  (each new snapshot field needs the C# host packing and `SIM_SNAPSHOT_SWEEP`), then the bosses.

## 7c part 5 status (2026-12-07, the multi-glow group, part 1: 355, 358, 415, 417, 418, 419, 425): 587 PASS

**Draw.** `npc_draw.rs`: 415, 417, 418, 419 and 425 join `glow_mask_of` (Main.cs 26532-26620); `mask_glow_draw` places them from
`Bottom` (`bottom_place`: no `num45`, no `num46`) and adds the four (64, 64, 64, 0) copies at `velocity.RotatedBy(i * pi / 2) * k`,
`k = b + |GetAlpha(npcColor).ToVector3() - 0.5| * b` (b 0.5 for 415 and 419, 0.25 for 417 and 418; 419 at `ai[2] < -6` uses `UnitX *
4`). `sparkle_425` ports `DrawPrettyStarSparkle` (`Extra_98`, four crossed flares, non-uniform scale) for 425's sparkle from `ai[3]`.
`pre_trail_draw` (new, before the body after the afterimages, Main.cs 25530-25581): 419's `GlowMask[154]` trail at `ai[2] <= -9` and
418's `Extra_55` flame trail at `ai[0]` 2 or 4, from `oldPos[6..0]` with `oldRot` (the client's trail table carries the rotations; the
probe's trail has none, 0). 355 and 358 draw `Firefly` / `LightningBug` over the body (post chain, no `num46`). The client loads the
new sheets by name; the checker's `POST_GLOW` gains the two bug sheets. Frames were already done. Not in this batch: 416 (drawn on
its host 415, Main.cs 25419-25445).

| Measure | Before (`bd7a35a`) | After |
|---|---|---|
| PASS | 580 | **587** (+355, 358, 415, 417, 418, 419, 425) |
| NO_PORT_PATH | 113 | 106 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 579 | **586** |

The seven match both AI draw states too (418's `ai[0]` 2 flame trail in `fa` included). Status from the port run `e8`. Smoke:
`cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot` byte-identical to the base.

**Next (the group's part 2).** 416 (on its host), 387 (reads `ai[0]`), 160/209 (`townNpcVariationIndex` glow), 124 (headgear), 120
(trail), 681, 686, 636.

## 7c part 5 status (2026-12-07, the multi-glow group, part 2: 120, 387, 416, 686): 591 PASS

**Draw.** `npc_draw.rs`: `crystal_416` (Main.cs 25419-25445), instead of the generic draw: the body (and tint) at its host's place
(`Main.npc[ai[0]]` an active 415: the host's `Bottom` and `gfxOffY`), `GlowMask[156]` from the bottom, four (64, 64, 64, 0) copies
along the host's velocity (`CrystalHost`; the client finds the host among the rows at the frame's interpolation, the checker has none:
the probe's `Main.npc[ai[0]]` is no active 415). 387 joins `glow_mask_of` (`GlowMask[32]`) with its own colour (0.75 white, towards
white with alpha 0 by `(ai[0] + 1) / 60`, times the opacity; Main.cs 26354-26364). `post_trail_draw` takes 120 with the `Chaos`
sheet (Main.cs 26030-26043). `top_draw_686` (Main.cs 24171-24179): the whole sheet from `Top`. Frames were already done.

| Measure | Before (`11726ff`) | After |
|---|---|---|
| PASS | 587 | **591** (+120, 387, 416, 686) |
| NO_PORT_PATH | 106 | 102 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 586 | **590** |

120 keeps 15 AI-state frame ticks without a port path (noted, as before). Status from the port run `e9`. Smoke: `cargo test --release
-p trs_present -p trs_client` passes; flag-off `world_snapshot` byte-identical to the base.

**Moved out of the group.** 160, 209 (their glow sheet from `townNpcVariationIndex` and `altTexture`) and 124 (the wrench,
`Projectile_582`, or `Extra_263` for `townNpcVariationIndex == 1`, Main.cs 23374-23410) need fields the snapshot does not carry:
they join the snapshot-data group. 681 draws through the `RainbowTownSlime` shader (7g); 636 (the Empress of Light) goes with the
bosses.

**Next.** Prime 127-131 and 402, then the snapshot-data group (`townNpcVariationIndex`, `altTexture`, tiles, `Main.rand`,
accumulated `rotation`, `localAI` writes, `life`, wind: each field needs the C# host packing and `SIM_SNAPSHOT_SWEEP`), then the
bosses and singles.

## 7c part 5 status (2026-12-07, the Skeletron Prime arms 128-131): 595 PASS

**Draw.** `npc_draw.rs` `prime_arm` / `prime_arm_draw` (Main.cs 23026-23066, aiStyle 33-36), first in the draw: the two
`Arm_Bone_2` bones from the arm towards its head `Main.npc[ai[1]]` (no `active` test in vanilla), cut and centred with `Arm_Bone`'s
size, each lit at its own place (`Lighting.GetColor((int)X / 16, (int)(Y / 16f))`). 131 adds `Bone_Laser` over the body in (200,
200, 200, 0) (post chain, Main.cs 26026). The second bone's dust (kind 6, 30 x 10, speed `num * 0.02`, scale 2.5, no gravity):
vanilla spawns it in the draw; the client spawns it once a tick from the tick's positions (`PendingEffect::arm_dust`), recorded in
`VALIDATION_RULES.md`. Frames: 129 and 130's blocks (NPC.cs 75486, 75502). The client finds the head among the rows (none: no
bones, no dust); the checker uses the probe's blank `Main.npc[ai[1]]` (position 0, size 0) and the stub light. The checker now reads
every sheet size missing from `[tex-size]` from the vanilla record (`Arm_Bone`, `Arm_Bone_2`).

| Measure | Before (`726e595`) | After |
|---|---|---|
| PASS | 591 | **595** (+128-131) |
| NO_PORT_PATH | 102 | 98 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 590 | **594** |

The four match both AI draw states too. Status from the port run `f3`. Smoke: `cargo test --release -p trs_present -p trs_client`
passes; flag-off `world_snapshot` byte-identical to the base.

**Not in this batch.** 127 (the head): its frame reads `NPC.IsMechQueenUp` (not in the snapshot) and its draws (`Bone_Eyes`, the
Mechdusa chain) are its own. 402 (324 draws) next.

## 7c part 5 status (2026-12-07, 402, the stardust worm): 596 PASS

**Draw.** `npc_draw.rs` `worm_402` (Main.cs 24600-24641), instead of the generic draw: from `oldPos[35]` down to `oldPos[1]` in
steps of 2, two segments each (`NPC_404` then `NPC_403` alternating, whole sheets; the second halfway to the next point with the
mean of the two `oldRot`s through `WrapAngle`), each with its glow (`GlowMask[134]` / `[133]`), faded along the trail and by the
`ai[2]` charge (600 ticks); then the head, `GlowMask[135]` and the cornflower `DrawPrettyStarSparkle` of the charge. The client
reads `oldPos` and `oldRot` from the trail table (402 is in it); the checker has the probe's trail (no `oldRot`: 0).

| Measure | Before (`0c23cb2`) | After |
|---|---|---|
| PASS | 595 | **596** (+402) |
| NO_PORT_PATH | 98 | 97 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 594 | **595** |

Both AI draw states match too. Status from the port run `f4`. Smoke: `cargo test --release -p trs_present -p trs_client` passes;
flag-off `world_snapshot` byte-identical to the base.

## Handoff (2026-12-07, after the Prime arms and 402)

- **Numbers.** Sweep **596 PASS**, NO_PORT_PATH **97**, THROWS 4 (422, 493, 507, 517), UNSTABLE 1 (696), DRAW / FRAME 0 / 0.
  `PORTED_DRAW` **595**. Status from the port run `f4` (vanilla `g1`/`g2`).
- **Remaining NO_PORT_PATH (97), by kind.**
  - Snapshot data: `townNpcVariationIndex` / `altTexture` (124, 160, 209), `NPC.IsMechQueenUp` (127, with its own draws), tiles and
    slopes (357, 448, 484-487, 606), `Main.rand` (60, 150, 151, 589, 611, 612, 613, 634, 689), accumulated `rotation` (116, 133, 224,
    230, 483, 587, 593), `localAI` writes (121, 144, 221, 374, 660), `life` (133, 262), `Main.WindForVisuals` (628), 694.
  - Shaders (7g): 681 (`RainbowTownSlime`), the pillars' shields (422, 493, 507, 517 throw in the probe).
  - Bosses and singles with own draws: 36, 43, 50, 56, 69-71, 83, 84, 101, 175, 179, 246-249, 259, 260, 267, 315, 325, 327, 328,
    345, 346, 356, 370-373, 392-400, 437, 439, 440, 488, 491, 516, 518-520, 522, 548, 549, 551, 594, 636, 655, 657, 685, 690, 693,
    696, 23 (F).
- **Next.** Either the bosses and singles (draw-only, each its own branch, checkable now), or the snapshot-data group (each field
  needs the C# host packing, a snapshot version and `SIM_SNAPSHOT_SWEEP`: the C# side).

## 7c part 5 status (2026-12-08, the bosses and singles, batch 1: chains, extra sheets, trails): 618 PASS

**Draw.** New module `npc_draw_boss.rs` (`boss_draw`, `covers`, `textures_of`, `BossCtx`: the trail, the named sheets, the light
at a tile and `Main.npc[i]`), drawn instead of the generic chain for its types:
- 83, 84, 179 (Main.cs 24982-24985): the body in white, without `gfxOffY`. 488 (26709): nothing. 267 (25849-25856): the body at
  the centre.
- 519 (24643-24665): the body at the centre and the pink trail (whole sheet, `oldRot`); 522 (24666-24688): the white trail and
  `Extra_57`, no body. 685 (25813-25848): the body squashed by `oldPos[9]` on the ground, snapped near the tile grid.
- 693 (23068-23101): `Extra_289` at `Top` from `localAI[]`, then the body. 71 (23207-23228): the golden key (`Item_327`) behind
  the body. 50 (23187-23206, 26472-26500): `Ninja` behind and the crown `Extra_39` over the body. 69 (23229-23232): `AntlionBody`.
- 520 (26327-26348): the body, `GlowMask[164]`, the gun `Extra_56` and `GlowMask[165]` at `Top + (0, 20)` by `localAI[3]` (the
  decompiled source loses the unflipped draws at `break`; the record shows both directions draw, as ported).
- Chains: 70 (aiStyle 20, 23102-23128: `Chain` to (`ai[1]`, `ai[2]`), `Spike_Base`; vanilla writes the chain angle into
  `rotation` in the draw, the port uses it for the body's draw only, which is the only reader), the aiStyle 13 vines 43, 56,
  175, 259, 260 (22818-22889: `Chain4`, `Chain5` cut with `Chain4`'s size, `Chain14`, `Chain24`, `Chain25` with 259/260's blue
  floor), 101 (22783-22817: `Chain11`/`Chain10` in turn at 0.75). 328 (22899-22932): the two `PumpkingArm`s towards
  `Main.npc[ai[1]]`. 345 (26078-26087): `IceQueen` in white and four copies back along the velocity.

**Frames** (`npc_frame_singles.rs`): 43/56/175 (NPC.cs 75919), 101 (75967), 50 (74327, with `num2`), 69 (75238).

The client draws them through `boss_draw` (`Main.npc[i]` is the row at that slot; the light is the native light per tile); the
checker gives the probe's blank `Main.npc[i]` and the stub light, and names the new sheets 7_000_000 + n.

| Measure | Before (`79adf2f`) | After |
|---|---|---|
| PASS | 596 | **618** (+43, 50, 56, 69, 70, 71, 83, 84, 101, 175, 179, 259, 260, 267, 328, 345, 488, 519, 520, 522, 685, 693) |
| NO_PORT_PATH | 97 | 75 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 595 | **617** |

Status from the port run `g11`. Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot`
byte-identical to the base.

## 7c part 5 status (2026-12-08, the bosses and singles, batch 2: 23, 36, 315, 346, 356, 655, 690): 625 PASS

**Draw** (`npc_draw_boss.rs`; `BossCtx` gains `direction` and `life`/`lifeMax`):
- 36 (Main.cs 22933-22979): the Skeletron hand's two bones towards `Main.npc[ai[1]]` (the Prime arm geometry, `prime_arm`),
  `Arm_Bone_3` while `localAI[3] == 1`, cut with `Arm_Bone`'s size; then the body. Its blood dust (kind 5, scale 2): the client
  spawns it once a tick as for the Prime arms (`PendingEffect::arm_dust`, now an `NpcDust` with kind, size, alpha, scale);
  `VALIDATION_RULES.md`'s Prime-arm row now names 36 too.
- 315 and 346 (26639-26658): the body, then `GlowMask[255]` / `[254]` four times at `UnitX.RotatedBy(i * pi / 2) * 2` (`* 4`) in
  (64, 64, 64, 0) and once in (200, 200, 200, 200) / (200, 200, 200, 100). 346 below half life draws `SantaTank` instead of
  the body (25659-25662; the client reads `life`/`lifeMax` from the snapshot; the probe's NPCs are at full life, so the sweep
  checks the body branch only).
- 356 (25663-25667): the body one pixel shorter. 360 and 655 (25668-25706): upside down at `ai[2] == 0` takes `num47 = 2`, on a
  wall one pixel towards it; 655 in `GetAlpha(Color.Orange)`. (360 was passing with the generic draw at the probe's states; it
  now takes this branch too, so its wall and ceiling states match vanilla as well.)
- 690 (23877-23906): the statue's six `Tiles_105` cells by `ai[1]` and `direction`, no body.

**Frames:** 36 (NPC.cs 67643, `RedHatSkeletronAdjustmentsEnabled()` is `localAI[3] == 1` for 36), 346 (73314), 655 (73185), 315
(75412), 356 (joins 444/653/661 at 73684, with its `ai[2]` row offset and `rotation = velocity.X * 0.3`), 23 (joins the flyer group
at 74942; its dust per call, `FrameEffects::meteor_dust`, is spawned by the client's effects layer: kind 6 at `position -
velocity`, alpha 100, scale 2, velocity * 0.3; the probe counts only the dust kinds 139-142 and 216, so the sweep does not
compare this one).

| Measure | Before (`5d93429`) | After |
|---|---|---|
| PASS | 618 | **625** (+23, 36, 315, 346, 356, 655, 690) |
| NO_PORT_PATH | 75 | 68 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 617 | **624** |

Status from the port run `g13`. Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot`
byte-identical to the base.

## 7c part 5 status (2026-12-08, the bosses and singles, batch 3: 437, 439, 440, 518): 629 PASS

**Draw** (`npc_draw_boss.rs`; `BossCtx` gains `expert`, `Main.expertMode`, from the snapshot's `SNAP_EVENT_EXPERT` in the client):
- 518 (Main.cs 25767-25776, 26625-26634): the body and tint with the origin 10 px left, `GlowMask[163]` in (255 - alpha) and four
  (64, 64, 64, 0) copies along the velocity, all with that origin.
- 437 (26387-26393): the body, `GlowMask[109]` (frame) and `GlowMask[108]` (whole sheet) in (255, 255, 255, 200).
- 439, 440 (24873-24952): the `Extra_30` afterimages at `ai[0]` -1 / 1, the four clones at `ai[0]` 5, the body at the centre;
  440's `GetAlpha` (NPC.cs 94833: 180, 210 in expert mode, times the opacity) in `alpha_of`.

**Frames:** 518 (NPC.cs 71145), 437 (72930), 439/440 (72962, by `localAI[2]`).

| Measure | Before (`112b019`) | After |
|---|---|---|
| PASS | 625 | **629** (+437, 439, 440, 518) |
| NO_PORT_PATH | 68 | 64 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 624 | **628** |

Status from the port run `g14`; the four match their AI draw states and AI frame ticks too. Smoke: `cargo test --release -p
trs_present -p trs_client` passes; flag-off `world_snapshot` byte-identical to the base.

## 7c part 5 status (2026-12-08, the bosses and singles, batch 4: 551, 370-373): 634 PASS

**Draw** (`npc_draw_boss.rs`):
- 551 (Main.cs 23809-23876, Betsy): the wings `Extra_82` (behind) and `Extra_81` (front), cells `Frame(2, 5)` by `localAI[0] / 4`,
  turned with the body around the pivot `(150.5, 78)` (mirrored), three afterimages from `oldPos`/`oldRot` 9, 6, 3, the body,
  `GlowMask[226]` (white-lerped light, alpha 66, times 1.3) and the front wing.
- 370, 372, 373 (24689-24872, Duke Fishron and the sharkrons): `buffColor` of the rage states, the afterimages from `oldPos` (blue at
  `ai[0]` 1), 370's six clones of the dash and spin states, the body at the centre; 370 at `ai[0] >= 4` adds the `DukeFishron`
  overlay with its own afterimages and clones.

**Frames:** 370 (NPC.cs 73088), 371-373 (73083: cell 1; 371 is drawn by the worm branch of the echo block).

| Measure | Before (`6a4beaf`) | After |
|---|---|---|
| PASS | 629 | **634** (+370, 371, 372, 373, 551) |
| NO_PORT_PATH | 64 | 59 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 628 | **633** |

Status from the port run `g16`. Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot`
byte-identical to the base.

## 7c part 5 status (2026-12-08, the bosses and singles, batch 5: 392-395, 399): 639 PASS

**Draw** (`npc_draw_boss.rs`):
- 392-395 (Main.cs 24954-24980, the Martian Saucer's parts): the body at the floored `Center + (0, gfxOffY)` (393's origin 8 px up),
  then 392, 394 and 395's glow (`GlowMask[48]`, `[50]`, `[49]`) in (200, 200, 200, 0).
- 399 (25452-25486): five `Extra_27` rings, each drawn twice, pulsing on `GlobalTimeWrappedHourly` (lime green; towards red by
  `ai[1]` at `ai[0]` 1, red at 2), the body, `GlowMask[100]`, the `Extra_20` light cell `ai[0] + 1` and `GlowMask[101]`.

**Frames:** 393 (NPC.cs 72726, by the aim `ai[2]` and `ai[3]`), 394 (72759), 395 (72784), 392 (72807), 399 (72826).

| Measure | Before (`086dcc7`) | After |
|---|---|---|
| PASS | 634 | **639** (+392, 393, 394, 395, 399) |
| NO_PORT_PATH | 59 | 54 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 633 | **638** |

Status from the port run `g18`. Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot`
byte-identical to the base.

## 7c part 5 status (2026-12-08, the bosses and singles, batch 6: 491, 549): 641 PASS

**Draw** (`npc_draw_boss.rs`; `OtherNpc` gains `frame_y`, the client's draw-time frame of that slot in pixels):
- 491 (Main.cs 25012-25071, the Flying Dutchman): the hull (origin (208, 460), mirrored), the animated parts `Extra_40`-`45` (cells
  by `localAI[3] / 8`) and the four cannons (`NPC_492` with `Main.npc[ai[i]].frame.Y`, for `ai[i] >= 0`), placed on the hull and
  turned by `rotation`.
- 549 (24396-24473, the Mysterious Portal): the portal growing in over `localAI[0]` 0-120, its pulse after it, the three spinning
  copies while it grows, and the elder eye (`DrawElderEye`, 22535-22543: `Extra_78`, three draws with its blink by `ai[0]`). The eye
  draws go to `Main.spriteBatch`, which the probe's record does not capture: the checker drops them (`Extra_78`), so they are
  ported but not compared.

**Frames:** 549 (NPC.cs 68858).

| Measure | Before (`84a58a4`) | After |
|---|---|---|
| PASS | 639 | **641** (+491, 549) |
| NO_PORT_PATH | 54 | 52 |
| DRAW / FRAME mismatches (passing types) | 0 / 0 | 0 / 0 |
| `PORTED_DRAW` | 638 | **640** |

Status from the port run `g20`. Smoke: `cargo test --release -p trs_present -p trs_client` passes; flag-off `world_snapshot`
byte-identical to the base.

## Handoff (2026-12-08, after the bosses and singles batches 1-6)

- **Numbers.** Sweep **641 PASS**, NO_PORT_PATH **52**, THROWS 4 (422, 493, 507, 517), UNSTABLE 1 (696), DRAW / FRAME 0 / 0.
  `PORTED_DRAW` **640**. Status from the port run `g20` (vanilla `g1`/`g2`, not rerun). Commits `5d93429`, `112b019`, `6a4beaf`,
  `086dcc7`, `84a58a4`, `81c0243`.
- **Where the code is.** `trs_present/src/npc_draw_boss.rs` (`boss_draw`, `covers`, `textures_of`, `BossCtx`, `OtherNpc`), drawn
  instead of the generic chain by the checker (`examples/npc_sweep_check.rs`, other sheets named 7_000_000 + n) and the client
  (`trs_client/src/npcs.rs`, the `npc_draw_boss::covers` arm). Frames in `npc_frame_singles.rs` (`SINGLES` 327), 23 in the flyer
  group of `npc_frame.rs` (`FrameEffects::meteor_dust`). The client's single NPC dust is `PendingEffect::arm_dust: NpcDust` (the
  Prime arms, 36's joint, 23's trail).
- **The group: 45 of 61 PASS.** Left, and why:
  - 246, 247, 248, 249 (Golem's head and fists): `Main.getGoodWorld` (247/248's chain, 246/249's lights; not in the snapshot) and
    246/249's `Main.mouseTextColor` (the UI pulse) for the light colour.
  - 325, 327 (Mourning Wood, Pumpking): `Main.rand` in the draw (the face copies' jitter).
  - 516: `FindFrame` draws `Main.rand` and writes `localAI[1]` (the start frame).
  - 396, 397, 398, 400 (Moon Lord's parts): `GetMoonLordColoring` reads `MoonLordScreenShaderData.LatestFilterStrength` (a
    shader filter's state, 7g); 396 and 400 also read `Main.player[target]`, and the hands/core read each other's state.
  - 548 (Eternia Crystal): the `CrystalWin` scene filter (7g) at `ai[1] == 2` and `dontTakeDamageFromHostiles` (not in the
    snapshot).
  - 594 (the windy balloon): its slave slime (`AI_113_WindyBalloon_GetSlaveNPC`: `Main.npc[ai[3]]`, a type 1 at `ai[0] == -999`)
    is drawn with the slave's `GetAlpha`/`GetColor`, scale and held item; the layer would need the slave's full draw state. Its
    `frame.Y` is the raw column `(int)ai[2]` (`Frame(8, 1, frame.Y)`): the sweep's `RAW_FRAME` would need it too.
  - 636 (Empress of Light): `GameShaders` and `NPC.ShouldEmpressBeEnraged()` (`DrawNPCDirect_HallowBoss`).
  - 657 (Queen Slime): `GameShaders` (its crystal and wings) and `DrawNPCDirect_QueenSlimeWings`.
  - 696: UNSTABLE in vanilla (draws from a source the probe does not seed) and `DrawTemporaryBubble`.
- **Checked but not compared by the sweep** (ported literally): 346's `SantaTank` below half life (the probe's NPCs are at full
  life), 549's elder eye (`DrawElderEye` draws on `Main.spriteBatch`, outside the probe's record), 23's dust (the probe counts only
  the dust kinds 139-142 and 216), 440 in expert mode (the probe's world is not expert).
- **Next.** The snapshot-data group (handoff of 2026-12-07: `townNpcVariationIndex`, `altTexture`, `IsMechQueenUp`, tiles,
  `Main.rand`, accumulated `rotation`, `localAI` writes, `life`, wind) plus `getGoodWorld` and `mouseTextColor` for the Golem;
  the shader types (636, 657, the Moon Lord's colouring, 548's filter, 681, the pillars) with 7g.

## 7c part 5 status (2026-12-08, the snapshot data: snapshot v9, 36 types): 677 PASS

**What the "snapshot data" types needed, checked against pristine.** The simulation still runs vanilla's managed `FindFrame`
on the server (`NpcUpdateBridge`, `NpcCall.FindFrame`), so the snapshot's `rotation`, `localAI` and the tile-slope writes are
already the post-`FindFrame` values the draw reads (as for type 2 today). What was missing was in the frame input and in the
snapshot for the values `FindFrame` reads *before* its own writes:
- **`localAI` on entry** (121/660's start frame, 144's idle counter, 221's flag set by the AI and cleared by `FindFrame` in the
  same tick, 516's random start, 628's state): the row's `localAI` is post-call, so it cannot give these. New per-row field.
- **NPC `lifeMax`** (133, 262; also 346's tank, which read 0 until now): `life_max` was packed for players only.
- **`townNpcVariationIndex`, `altTexture`** (124's wrench sheet, 160/209's glow sheets); **`NPC.IsMechQueenUp`** (127's frame
  and `Bone_Eyes`), **`Main.getGoodWorld`** (Golem, not ported yet): world bits.
- **Not snapshot data after all:** the "accumulated rotation" types (116, 133, 224, 230, 483, 587, 593) and the tile/slope
  types (357, 448, 484-487, 606, 374) write only `rotation` and `localAI[0]` from those inputs, both carried post-call; their
  frames are plain. `Main.WindForVisuals` is `windSpeedCurrent`, already the world's `wind_speed`. 694 was a plain state machine.
- **`Main.rand` frames** (589, 611, 612, 613, 689, 516) draw from the presentation stream (new `VALIDATION_RULES.md` row,
  2026-12-08); 60, 150, 151, 634 use the rand for their dust only.

**Snapshot version 9** (`snapshot.rs` `SNAP_VERSION` 9, `SimHost.SnapVersion` 9): `EntitySnap.local_ai_pre: [f32; 4]` (an
NPC's `localAI[0..3]` on entry to its `FindFrame` this tick; `SimHost.CaptureFramePre`, called next to `CaptureEmotePre` in
`NpcUpdateBridge`), `SNAP_STATUS_FRAME_PRE` (status bit 12: the call ran this tick), `town_variant`, `alt_texture`; NPC rows
fill `life_max` with `lifeMax`; `WorldSnap.event_flags` bits 35 (`getGoodWorld`) and 36 (`IsMechQueenUp`). Row size 160 -> 184
bytes. The pre-`FindFrame` buffers (`_emotePre` and the new ones) are now cleared after `SimSnapshotSweep.Check` instead of
right after the publish, so the sweep's read-back compares them too (before, a non-zero `emote_pre` would have read back as 0).
The capture runs only on the native NPC path (`NPC_LIVE=1`); with the managed `UpdateNPC` (`NPC_LIVE` unset) no row has bit 12
and the client falls back to the row's `localAI`.

**Frame input** (`npc_frame.rs`): `FrameInput.extra: FrameExtra` (`local_ai_pre`, `life`, `life_max`, `wind`,
`mech_queen_up`); `FrameEffects.npc_dust: Option<FrameDust>` (one `Dust.NewDust` call, `count` times; the client places it at
the row and spawns it in `effects.rs`). **Frames** (`npc_frame_singles.rs`, `snapshot_data_case`, ported literally): 116
(NPC.cs 75038), 133 (75008), 224/587 (75710), 230/593 (76834/76874), 483 (76117), 150/151 (75733, with their dust), 60/634
(75774, the bat block with one frame fewer, with their dust), 262 (73503), 357/448/484/606 (73719), 485-487 (73775), 374
(72038), 694 (78154), 628 (78054), 611/689 (74628), 612/613 (70687), 589 (71936, with its four kind 32 dust at frame 9), 516
(71654), 121/660 (74943), 144 (74245), 221 (74908), 127 (75445). `npc_frame_singles::advance_rng` passes the presentation
stream to these blocks. **Draws** (`npc_draw_boss.rs`, `npc_draw.rs`): 124's wrench (`mechanic_wrench_draw`, Main.cs
23377-23410, `Projectile_582` or `Extra_263`), 160/209's glow masks (`town_glow_draw`, 26671-26700, by variant and
`altTexture`), 127's `Bone_Eyes` (`post_glow_name`, 26023; the client skips it while `IsMechQueenUp`), 516's trail
(`solar_flare_trail`, 25582-25603) and its post-body copies (`mask_glow_draw` with its own sheet, 26615-26624). The client reads
all of these from the snapshot (`Row::local_ai_pre`, `snap.life_max`, `snap.town_variant`, `snap.alt_texture`, the world's
`wind_speed` and bit 36).

**Probe** (`DrawRecordProbe.cs`, `ProbeNpcSweepAll`): every `[frame-seq]` line adds `pa0..pa3` (`localAI` before the call),
`pl0..pl3` (after), `life`, `lifeMax`, `wind`, `rotOut`; `[draw-state]` adds `tnvi` and `alt`; one `[sweep] world` line gives
`getGoodWorld`, `mechQueenUp` and the wind (all 0 in the probe). New vanilla runs **`h1`, `h2`** (`reports/tmp-7c/bin/run-probe.sh`):
271,830 frame lines, 24 draw throws each, as before; the unchanged port on them (`h0`) gives the same **641 PASS** as on
`g1`/`g2`. The checker (`npc_sweep_check.rs`) fills `FrameExtra` from the line, reads the world line, and reseeds the frame
stream with `20261207 + type` before every tick, as the probe seeds `Main.rand` before every `FindFrame` call (no passing type
changed with it).

| Check | Result |
|---|---|
| Sweep (`V1=h1 V2=h2 check.sh h6`) | **677 PASS** (+36: 60, 116, 121, 124, 127, 133, 144, 150, 151, 160, 209, 221, 224, 230, 262, 357, 374, 448, 483-487, 516, 587, 589, 593, 606, 611, 612, 613, 628, 634, 660, 689, 694), NO_PORT_PATH 16, DRAW / FRAME 0 / 0, THROWS 4, UNSTABLE 1; none lost |
| `PORTED_DRAW` | **676** |
| Snapshot sweep, slot 1, `NPC_LIVE=1 SIM_LIVE=1 SIM_EFFECTS=1 SIM_SNAPSHOT_SWEEP=1`, The_Dope_Base, 600 ticks (`reports/run-server-32725.log`) | `layout ok ... entity=184/184 world=50/50`; `snapshot sweep: ticks 718, rows 13348, trail rows 0, trail points 0, mismatches 0`; the dump has bit 12 and `local_ai_pre` on every NPC row and NPC `lifeMax` (37: 94/250). Without `NPC_LIVE` (`run-server-28054.log`): also 0 mismatches (no bit 12) |
| Builds | `build-host.sh`, `build-server.sh`, `build-draw-probe.sh`: errors=0 |
| Tests | `cargo test --release -p terraria_rs`: 1539 passed; `-p trs_present -p trs_client`: 180 and 25 passed |
| Flag-off `world_snapshot` (2145,274 960x540) | byte-identical to `base.png` |

**Limits.** The live capture is checked for packing (the sweep) and on the slot run's types, not against vanilla for the 36 types
(no run spawns them; the probe's `pa*` values are what the port's frames were checked with). The shimmered town NPCs' bodies
(`TownNPCProfiles` textures for `townNpcVariationIndex == 1`) are still the default sheets for every town type; only 124's
wrench and 160/209's glows follow the variant. While the Mechdusa is up, 127's chain to the Twins (on `Main.spriteBatch`), 134's
sheet swap to 136 and the Twins' link skip (Main.cs 22565, 25889, 25975-26020) are not ported.

## Handoff (2026-12-08, after the snapshot data)

- **Numbers.** Sweep **677 PASS**, NO_PORT_PATH **16**, THROWS 4 (422, 493, 507, 517), UNSTABLE 1 (696), DRAW / FRAME 0 / 0.
  `PORTED_DRAW` **676**. Vanilla runs **`h1`/`h2`** from now on (`V1=h1 V2=h2 reports/tmp-7c/bin/check.sh <label>`); status
  from the port run `h6`. Snapshot version **9**.
- **Left, and why:**
  - 246-249 (Golem): `getGoodWorld` is in the snapshot now (bit 35), but the draws are not ported: 247/248's `Chain21` to
    `Main.npc[NPC.golemBoss]` (the body's slot), their `ai[0]` 1/2 flashes, 246/249's `GolemLights` and `Extra_106`/`107` in
    `Main.mouseTextColor` (a UI pulse clock the snapshot does not carry: the client would run its own, a phase difference that
    needs a `VALIDATION_RULES.md` row), and 246/249's `FindFrame` (NPC.cs 73878, 73910).
  - 325, 327 (Mourning Wood, Pumpking): `Main.rand` in the draw (the face copies' jitter). The probe seeds `Main.rand` per draw
    (`20261207 + type * 8 + state`), so the checker could feed the port the same stream, as it now does for the frames.
  - 396-398, 400 (Moon Lord), 548, 636, 657, 681: shaders and filters (7g); 594: the slave slime's full draw state; 696: unstable.
- **Next.** Golem (a mouse-text pulse decision for the user, then the chain and lights), 325/327 with the draw stream, then the
  shader types with 7g.

## 7c part 5 status (2026-12-08, Golem: 246-249 and the client's own mouse-text pulse): 681 PASS

**The user's decision (2026-12-08): "Yes, own pulse".** The native client runs its own `Main.mouseTextColor` for Golem's
overlays: `npc_draw_boss::MouseTextPulse`, vanilla's `DoUpdate_AnimateCursorColors` (Main.cs 18412-18423) ported literally
(`mouseTextColor += (byte)mouseTextColorChange`, turning at 255 and 190; it starts at 0, rising, as vanilla's statics do), stepped
once per tick in `Npcs::advance` from the layer's start. The pulse's phase can differ from a vanilla client's; its shape and speed
are vanilla's. New row in `VALIDATION_RULES.md` (the user's decisions, 2026-12-08). The world layers' `DrawAnim::mouse_text_color`
(tiles, light, dust 157) still holds 255 and does not pulse; only the NPC layer reads the new pulse.

**Draw** (`npc_draw_boss.rs`; `BossCtx` gains `golem_boss`, `mouse_text_color`, `good_world`, `frame_counter`):
- 247, 248 (the fists, aiStyle 47; Main.cs 22985-23021): `Chain21` from the fist towards `Main.npc[NPC.golemBoss].Center` (its own
  centre while -1), 70 px left (247) or 66 px right (248) of it and 7 px up, one link per 16 px times `scale`, each lit at its place,
  all turned by the first angle; from the second link `getGoodWorld` puts the target 8 px lower. Then the body, then (25913-25947)
  the `ai[0] == 1` copies (white, by `ai[1]` over 0-15, 5-20, 10-25, scale 2 down to 1.1-1.3) and the `ai[0] == 2` copies (three
  back along the velocity, three at 1.1-1.3 scale, fading over `ai[1]` 0-30).
- 246, 249 (the head; 26124-26164): the body, then, unless `getGoodWorld`, in `(mouseTextColor, .., 0)`: 246 the eyes
  (`GolemLights1`'s top half) and `Extra_107`'s first cell below `frame.Y` 222, the right light (`GolemLights2`'s first quarter) below
  444, else the left one (its third quarter); 249 the eyes, `Extra_106`'s cell (`frameCounter / 4` steps of two cells, plus
  `frame.Y`) and `Extra_107` at the frame.

**Frames** (`npc_frame_singles.rs`, `SINGLES` 362): 246 (NPC.cs 73878: `localAI[0]`, `ai[0]`, `localAI[1]` the laser side) and
249 (73910, with its 16-tick `frameCounter`), from the row's `local_ai_pre`.

**Client** (`npcs.rs`): `NPC.golemBoss` is the highest slot holding a 245 row (vanilla's body writes it in every update, so the
last 245 updated holds it), -1 with none; `getGoodWorld` is the snapshot's bit 35; `frame_counter` is the slot's draw-time
counter; `mouse_text_color` the layer's pulse.

**Probe** (`DrawRecordProbe.cs`, `ProbeNpcSweepAll`): it sets `Main.mouseTextColor = 222` before the sweep (it runs no update, so
the value read 0 before and the overlays were black, `[0, 0, 0, 0]`), and the `[sweep] world` line adds `mouseTextColor` and
`golemBoss` (-1: the probe spawns no Golem body). Only Golem's draws read `mouseTextColor` in `DrawNPCDirect` (the other readers
are `UpdateNPC_CastLights` and AI style 21, not swept). New vanilla runs **`i1`, `i2`** (`run-probe.sh`): 271,830 frame lines, 24
draw throws each; against `h1` the record differs only in the 246/249 overlay colours (and 696's unstable lines). The unchanged
port on them (`i0`) gives the same **677 PASS** as on `h1`/`h2`. The checker reads the world line's `mouseTextColor`, `golemBoss`
and `getGoodWorld`; the draw states' `frameCounter` is 0 (fresh NPCs; the draw-state line does not print it).

| Check | Result |
|---|---|
| Sweep (`V1=i1 V2=i2 check.sh i3`) | **681 PASS** (+246, 247, 248, 249, no notes), NO_PORT_PATH 12, DRAW / FRAME 0 / 0, THROWS 4, UNSTABLE 1; none lost |
| `PORTED_DRAW` | **680** |
| Build | `build-draw-probe.sh`: errors=0 |
| Tests | `cargo test --release -p trs_present -p trs_client`: 181 and 25 passed (new: the pulse's climb and 130-tick period) |
| Flag-off `world_snapshot` (2145,274 960x540) | byte-identical to `base.png` |

**Limits.** The sweep checks the draw with `NPC.golemBoss == -1` (the chain to the fist's own centre) and `getGoodWorld` off; the
index path and the `getGoodWorld` branches are ported literally but not compared. The client's `golemBoss` and pulse are not
checked against a vanilla client (no play test).

## Handoff (2026-12-08, after Golem)

- **Numbers.** Sweep **681 PASS**, NO_PORT_PATH **12**, THROWS 4 (422, 493, 507, 517), UNSTABLE 1 (696), DRAW / FRAME 0 / 0.
  `PORTED_DRAW` **680**. Vanilla runs **`i1`/`i2`** from now on (`V1=i1 V2=i2 reports/tmp-7c/bin/check.sh <label>`); status from
  the port run `i3`. Snapshot version 9.
- **Left:** 325, 327 (the face copies' `Main.rand` jitter: the probe seeds `Main.rand` per draw with `20261207 + type * 8 + state`,
  so the checker can feed the port the same stream); 396-398, 400, 548, 636, 657, 681 (shaders and filters, 7g); 594 (the slave
  slime's full draw state); 696 (unstable).
- **Next.** 325/327 with the draw stream, then the shader types with 7g.

## 7c part 5 status (2026-12-08, the last non-shader types): 685 PASS

325, 327, 594 and 696 pass; every type left (8 NO_PORT_PATH) waits for shaders and filters (7g).

**Probe** (`DrawRecordProbe.cs`, `ProbeNpcSweepAll`): before each draw state it sets `Main.TileFrameSeed = 20261207 + type * 8 + state`
and prints it on the `[draw-state]` line (`tileFrameSeed=`). `Main.rand` was already seeded per draw (`20261207 + type * 8 + state`).
New vanilla runs **`j1`, `j2`** (`run-probe.sh`): 271,830 frame lines, 24 draw throws each; their records are identical, and
against `i1` only the six 696 marks differ. 696 is no longer UNSTABLE. The unchanged port on them (`j0`) gives the same **681 PASS**.

**Frames** (`npc_frame_singles.rs`, `SINGLES` 366): 325 (NPC.cs 73436), 327 (73241, by `ai[3]`), 594 (68871: `frame.Y = (int)ai[2]`, a
raw column, `spriteDirection = 1`) and 696 (67591: raw cells 0-7, 45-52 or 9-16 by `ai[0]`). `tools/npc-sweep-compare.py` compares
594's and 696's raw `frame.Y` (`RAW_FRAME`).

**Draw** (`npc_draw_boss.rs`; `BossCtx` gains `rand`, `tile_frame_seed`, `slave`):
- 327's cloak (Main.cs 22891-22898: `PumpkingCloak`'s cell `localAI[1]` of 5 at `Center + (0, 80)`, lit there), then for 325/327 the
  body, the face sheet (`TreeFace`, `PumpkingFace`) in white and nine fading copies jittered by `Main.rand.Next(-10, 11) * 0.2`
  (26060-26077). The checker gives the probe's per-draw stream; the client its own draw stream (`Npcs::draw_rand`, seed 3).
- 594 (24156-24170): from `Top`, `Frame(8, 1, frame.Y)`. With a slave slime (`SlaveSlime`: the row at slot `(int)ai[3]` that is a
  type 1 at `ai[0] == -999`): its held item (`slime_item_draw` with the balloon's light and rotation), the sheet's first cell in the
  slime's `GetAlpha` and `GetColor`, at the slime's scale; then the balloon. The probe has no slave (`Main.npc[0]` is no such
  slime): the slave path is ported literally but not compared.
- 696 (24118-24145): from `Bottom`, the 6 x 27 sheet's cell (`frame.Y / 9`, `frame.Y % 9`), then the cell 18 rows down twice in
  `(255, 255, 255, 127) * Opacity`, the second jittered by `Utils.RandomInt(ref seed, -1, 2)` (ported with `RandomNextSeed`), and with
  `ai[0] == 2`, `ai[1] < 60` the temporary bubble (`emote::draw_temporary_bubble`, EmoteBubble.cs 189-197: vanilla's static bubble,
  frame 0, emote 0). The sweep's `fa` state draws that bubble and matches.
- `TileFrameSeed` (Main.cs 421, 63067-63071): vanilla starts it from a `Guid` hash per session and steps it once every fifth `DoDraw`.
  The client keeps its own (`npc_draw_boss::TileFrameSeed`, started at `START`, stepped at the start of `Npcs::draw`). New row in
  `VALIDATION_RULES.md` (expected engine-design differences, 2026-12-08, `TileFrameSeed`); the 2026-12-08 `Main.rand` row now also
  covers 325/327's draw-time jitter.

**Client** (`npcs.rs`): 594 and 696 draw their raw frame (`state.frame`); 594 takes its facing from the frame layer; a 594 loads
`NPC_1` and its slave's item sheet.

| Check | Result |
|---|---|
| Sweep (`V1=j1 V2=j2 check.sh j5`) | **685 PASS** (+325, 327, 594, 696, no notes), NO_PORT_PATH 8, DRAW / FRAME 0 / 0, THROWS 4, UNSTABLE 0; none lost |
| `PORTED_DRAW` | **684** |
| Build | `build-draw-probe.sh`: errors=0 |
| Tests | `cargo test --release -p trs_present -p trs_client`: 182 and 25 passed (new: `TileFrameSeed`'s step and `RandomInt` against the `j1` record; the four frame blocks) |
| Flag-off `world_snapshot` (2145,274 960x540) | byte-identical to `base.png` |

**Limits.** The sweep checks 594 without a slave slime only. The client's draw stream, `TileFrameSeed` and the slave lookup are
not checked against a vanilla client (no play test). Vanilla's tile drawing also reads `TileFrameSeed` (flames,
`TileDrawing.cs` 974, 1901, 2752; `FlameParticle`): the world layers could share the client's copy when they port those.

## Handoff (2026-12-08, 7c's final position)

- **Numbers.** Sweep **685 PASS** of 697, NO_PORT_PATH **8**, THROWS 4 (422, 493, 507, 517: vanilla throws in the probe's setup or
  draw; not compared), UNSTABLE 0, DRAW / FRAME 0 / 0. `PORTED_DRAW` **684** (685 minus type 0). Vanilla runs **`j1`/`j2`** from
  now on (`V1=j1 V2=j2 reports/tmp-7c/bin/check.sh <label>`); status from the port run `j5`. Snapshot version 9.
- **Waiting for 7g (shaders and filters), and why:** 396, 397, 398, 400 (Moon Lord), 548, 636, 657, 681: their draws go through
  shaders or screen filters (the census and the earlier handoffs), which the native renderer gets in 7g. In `compare-j5.txt` the
  frames of 397 and 548 already match; 396, 400 and 657 have frame ticks without a port path, and 398, 636 and 681 AI-state ticks
  without one: port those `FindFrame` blocks with the draws.
- **Not compared by the sweep (ported literally):** Golem with `NPC.golemBoss` set, `getGoodWorld`, 594's slave slime, 383's shield,
  the Mechdusa's chains. The client's own clocks and streams (the mouse-text pulse, the draw stream, `TileFrameSeed`, the frame
  stream) have `VALIDATION_RULES.md` rows.
- **Next.** 7d can start from here; the 8 shader types return with 7g. The client's NPC layer needs the user's quiet machine for a
  play test before its draws are called checked on screen.

## 7d sub-steps (2026-12-08): projectiles, in stops

Decided (user, 2026-12-08): 7d is done in sub-steps, each a stopping point. Each sub-step ends with its checks, a status
section, a Handoff and a local commit; the next one starts only when the user says so.

Vanilla (measured): `Main.DrawProjDirect` (Main.cs 28421-35770, 7,350 lines) and 22 `DrawProj_*` methods plus
`DrawProjWithStarryTrail` (about 1,500 lines); 1,136 projectile types (`ProjectileID.Count`). Unlike NPCs there is no
`FindFrame`: projectile frames are set by the projectile AI, which is already native. Four trails draw through vertex-strip
shaders (`MagicMissileDrawer`, `RainbowRodDrawer`, `FlameLashDrawer`, `LightDiscDrawer`): those parts wait for 7g. Estimate:
10-12k lines of Rust in all.

| | What | Vanilla | Rust (est.) | Check / gate |
|---|---|---|---|---|
| 7d1 | **Tooling and the generic draw.** The probe's `PROJ_SWEEP_ALL` (every projectile type in fixed draw states, two runs), the checker example, the compare script, a census (`tools/gen-proj-port-status.py`), the generic draw path, and the client's projectile layer behind `TRS_PROJ=1` with a generated draw list (only PASS types) | the generic path of 31748-35770 | 1.5-2k | two vanilla runs agree; the types the generic draw already matches PASS; census numbers recorded |
| 7d2 | **Snapshot for projectiles.** The fields the draws read that the snapshot lacks (by grep of the draw code: `localAI`, the `oldPos`/`oldRot` trail rows for projectiles, the owner's state the held projectiles read, others found); snapshot version bump | — | 0.5-1k (Rust + C#) | `SIM_SNAPSHOT_SWEEP` 0 mismatches; tests |
| 7d2b | **`GetAlpha`'s per-type cases and the `DespawnItemIcon` block.** Decided by the user (2026-12-08): before 7d3, a cheap batch: `Projectile.GetAlpha` in full (the 7d1 census: 117 types need only it) and the `DespawnItemIcon` block of `DrawProjDirect` (72 types first-blocked there); stop at its end, 7d3 waits for the user | Projectile.cs 80614-81540, Main.cs 28590-28597 | ~0.6k | sweep: the passing list only grows; the unlocked types PASS |
| 7d3a | **Generic branch, cases part 1** (Main.cs 31748-33040: 713, 754, 12/728/955, the 723-726/9 group, 674, 651, 586, 688-696, the 439 group, ...) | ~1.3k | ~1.3k | sweep: no regression, each batch's types PASS |
| 7d3b | **Generic branch, cases part 2** (33040-34400) | ~1.4k | ~1.4k | as 7d3a |
| 7d3c | **Generic branch, cases part 3** (34400-35770) | ~1.4k | ~1.4k | as 7d3a |
| 7d4 | **The afterimage and glow group** (30699-31748: 408, 435, 436, 438, 452, ... ) | ~1k | ~1k | as 7d3a |
| 7d5a | **Early special branches, part 1** (28421-29600: yoyo strings `aiStyle 99`, 475, ...) | ~1.2k | ~1.2k | as 7d3a; held types read the owner from the snapshot |
| 7d5b | **Early special branches, part 2** (29600-30699: the 372/383/396/403/404 group, 481, flails `aiStyle 13`) | ~1.1k | ~1.1k | as 7d5a |
| 7d6 | **The `DrawProj_*` methods**: the sword swings (Excalibur, Terra Blade, Night's Edge, ...), spears, flail chains, flamethrowers, fishing line, Piercing Starlight, Empress blade and lance, `DrawProjWithStarryTrail` | ~1.5k | ~1.5k | as 7d5a |
| 7d7 | **Close-out**: what is left (the four shader trails, types needing data or shaders) listed for 7g; the final Handoff | — | small | **done (2026-12-08, "7d7 status")**: sweep 1092 PASS; leftovers with reasons (44 types) |

Order notes: 7d1 and 7d2 come first (every later sub-step needs the sweep and the snapshot fields). 7d3-7d6 can swap order;
7d3 first because the generic branch covers the most common projectiles. The same rules as 7c: port literally (vanilla's
float order), draw-time `Main.rand` from the client's own stream with a `VALIDATION_RULES.md` row, never fake a PASS, the
flag-off world snapshot byte-identical, the passing list only grows.

## 7d1 status (2026-12-08): the projectile sweep, the generic draw, the census, the client layer: 379 PASS

**Probe** (`DrawRecordProbe.cs`, `ProbeProjSweepAll`, `PROJ_SWEEP_ALL=1`): every projectile type `0 .. ProjectileID.Count-1` (1,136),
the texture table as the NPC sweep loads it (`LoadTextures` up to its minimap step, `DyeInitializer`), `[tex-size]` lines for the
`Extra` and `GlowMask` sheets, one `[proj-type]` line per type (`projFrames`, SetDefaults `aiStyle`, `glowMask`, `bobber`,
`ownerHitCheck`, `usesOwnerLight`, alpha, scale, size, trail length, `IsAGolfBall`, `IsAPhaseblade`, `DespawnItemIcon`, sheet size),
and four draw states per type, each drawn by `DrawProjDirect` in its own Begin/End under the mark `proj <type><state>`:
`s0` frame 0, `spriteDirection` 1, rotation 0, velocity (3, -1.5), black light (the no-lights stub); `sm` the middle frame,
`spriteDirection` -1, rotation 0.75, velocity (-2, 1), white light (`Main.gameMenu` on around the draw: `Lighting.GetColor` returns
White; `DrawProjDirect` itself never reads `gameMenu`); `sl` the last frame, `spriteDirection` 1, rotation -0.5, velocity (0, 4),
alpha 100, white light; `sa` the AI state: as `sm` with `ai[]` = 1, 12, 0 and `localAI[]` = 20, 40, 3. `oldPos[q] = position - (3q, 0)`,
`oldRot[q] = rotation - 0.1q`, `oldSpriteDirection` = the facing. The projectile is `Main.projectile[0]` (owner 0, a fresh Player).
`Main.rand` and `Main.TileFrameSeed` are seeded per state (`20261208 + type * 8 + state`) and printed on the `[draw-state] proj` line
with every field the draw reads that the probe can name (position, size, velocity, scale, rotation, both directions, gfxOffY, alpha,
frame, frameCounter, projFrames, the light at the centre and at the owner's `MountedCenter`, sheet size, screen, `ai[]`, `localAI[]`,
owner, whoAmI, timeLeft, glowMask and the flags, hide, wet, numUpdates, extraUpdates, the owner's direction, gravDir and
MountedCenter, the clocks, `mouseTextColor`, oldPos, oldRot). Run: `reports/tmp-7c/bin/run-proj-probe.sh <label>` (the run folder
`reports/tmp-7c/probe-sweep`, offscreen, XDG paths inside it; about a minute). Runs **`p1`, `p2`**: 4,544 draw states each, 83 draw
throws (21 types), 0 setup throws; **the records and the logs are byte-identical** (`cmp`): UNSTABLE 0.

**Port** (`trs_present`):
- `proj_draw.rs`: `route` (the first per-type case a projectile can take), `offsets` (`num151`, `num152`, `num153`, Main.cs
  30167-30618, every line of them), `flip_of` (30619-30627, with 681), the `aiStyle` 1 `PhoenixQuivered` sparkle (30628-30645,
  `Extra_91`), the final branch's shared draws (the frame draw of `projFrames > 1`, 35048-35161; the single-sheet draw of a non-bobber
  with the `ownerHitCheck` facing under reversed gravity and the glow mask in `(250, 250, 250, alpha)`, 35567-35624) and
  `GetAlpha`'s generic part (the `aiStyle` 1 features, Projectile.cs 80624-80631, and the tail 81524-81539). Vanilla's float order.
- `proj_draw_tables.rs`, generated by `tools/gen-proj-draw-tables.py` from `pristine/Terraria` (`--check`): `PROJ_FRAMES`
  (`Initialize_TileAndNPCData1`), `IsAGolfBall`, `IsAPhaseblade`, `DespawnItemIcon`, and `draw_case` / `alpha_case`: every `if`,
  `else if` and `case` of `DrawProjDirect` (150) and `GetAlpha` (161) that names the type, a type set, `aiStyle` or `bobber`, at a level
  the generic path reaches (not inside another case, not inside `if (flag)`: the display-doll flag is false for the world's
  projectiles). The rest of a condition (state, owner, world) is read as "may be true", so a type goes to a case whenever vanilla
  could draw it there; a projectile with a case is not drawn by the port (no fake PASS).

**Checker**: `examples/proj_sweep_check.rs` (the draw states to JSON lines: mark, route, sprites with both scale components),
`tools/proj-sweep-compare.py` (statuses PASS / DRAW / NO_PORT_PATH / THROWS / UNSTABLE, `--json` with the route per type; a routed
type is NO_PORT_PATH even when vanilla draws what the port draws), `reports/tmp-7c/bin/proj-check.sh <label>` (V1/V2 default p1/p2).
Status file `tools/proj-sweep-status.json`; generated draw list `tools/gen-proj-ported-draw.py` → `trs_client/src/proj_ported_draw.rs`
(378 types: the PASS types without type 0).

| Check | Result |
|---|---|
| Two vanilla runs (p1, p2) | records and logs identical; UNSTABLE 0 |
| Sweep (`proj-check.sh q2`) | **types 1136; PASS 379** (incl. type 0), DRAW 0, NO_PORT_PATH 757, THROWS 21 (all also routed to a case), UNSTABLE 0 |
| PASS by path | 80 multi-frame, 6 with a glow mask (427-430, 609, 610), 26 `ownerHitCheck` types (at `gravDir` 1) |
| Every generic type passes | 379 of 379 (no type without a case fails) |
| Tests | `cargo test --release -q -p trs_present -p trs_client`: 184 and 26 passed (new: the arrow against `p1`, the routing; the client's defaults and owner hold-back) |
| Flag-off `world_snapshot` (2145,274 960x540 1 12:00) | `cmp` with `base.png`: identical |
| NPC sweep (`V1=j1 V2=j2 check.sh d1`) | 685 PASS, unchanged (no NPC code touched; the probe only gained a mode) |
| Generators | `gen-proj-draw-tables.py --check`, `gen-proj-ported-draw.py --check`: up to date |

**Census** (`tools/gen-proj-port-status.py <sweep log> [--status tools/proj-sweep-status.json] [--groups] [--list]`, read only; the same
parse as the generated dispatch, with each type's SetDefaults facts from the sweep log):

| Measure | Value |
|---|---|
| Types | 1,136 |
| Generic path only (no draw case, no GetAlpha case) | 379 (all PASS) |
| No draw case, a GetAlpha case only | **117** (port `GetAlpha`'s cases, 161 in all, and they pass: the cheapest next batch) |
| With a draw case | 640 |
| First draw case, by sub-step | 7d5a 235 (incl. `DespawnItemIcon` 72, `aiStyle` 99 28, the whips' 165 24, the fishing-line `bobber` 19, the hooks `aiStyle` 7), 7d5b 16, 7d4 72, 7d3a 48, 7d3b 184 (the two long type lists at 33276: 90 and 33808: 87), 7d3c 72, 7d6 13 (the `DrawProj_*` swings) |
| Types with any case in the sub-step | 7d5a 235, 7d5b 48, 7d4 90, 7d3a 51, 7d3b 235, 7d3c 108, 7d6 13, GetAlpha 336 |
| Cases in the source, by sub-step | 7d5a 45, 7d5b 8, 7d4 2 (the afterimage list 30699 and 672), 7d3a 29, 7d3b 7, 7d3c 46, 7d6 13 |

The plan's line split (7d3a/b/c) does not match where the types are: 33276 and 33808 (two lists, 177 types, inside 7d3b) block more
types than all of 7d3a and 7d3c. `DespawnItemIcon` (28590, 72 types) only calls `TryDespawningProjectile` and draws on: a small
port that unlocks many types.

**Client** (`trs_client/src/projectiles.rs`, `TRS_PROJ=1`, wired in `main.rs` like the NPC layer): the projectile rows of
`TRS_SNAPSHOT_DUMP`, drawn by `proj_draw::draw` when the type is in `PORTED_DRAW` and the row needs no owner state; the rest keep the
stand-in box. Per-type values the snapshot lacks come from the native defaults table (`terraria_rs::projectile::default_record`, a new
public accessor: `aiStyle`, `glowMask`, `bobber`, `usesOwnerLight`, `ownerHitCheck`). The 27 PASS types that read the owner
(`usesOwnerLight` or `ownerHitCheck`: the aiStyle 20 drills and chainsaws 57-62, 107, 213-224, 252, 369, 427-430, 509, 609, 610,
and 698, 1040, 1129) keep the box until 7d2: 351 types are drawn. Not run (the play test waits for the quiet machine); the flag-off
snapshot is unchanged.

**Limits.** Four states, one clock set, the owner a fresh Player at the origin, white or black light only. Not swept: the
`PhoenixQuivered` sparkle (`ai[2]` 0 in every state; ported literally), `ownerHitCheck` under reversed gravity (`gravDir` 1), a
projectile whose AI changes its `aiStyle` or flags (the client uses the defaults). The 21 throwing types (the whips' `DrawWhip` 18,
456, 908, 995) throw in the probe's setup and are routed to cases anyway.

## Handoff (after 7d1)

- **Numbers.** Sweep **379 PASS** of 1,136, DRAW 0, NO_PORT_PATH 757, THROWS 21, UNSTABLE 0. Vanilla runs **`p1`/`p2`**
  (`reports/tmp-7c/bin/run-proj-probe.sh`), port check `reports/tmp-7c/bin/proj-check.sh <label>` (status from `q2`). The client draws
  351 of the 378 listed types (27 wait for the owner fields).
- **7d2 must add to the snapshot (projectile rows), by name, from what the draw reads** (grep of `DrawProjDirect` and the
  `DrawProj_*` methods): `owner` (12 reads) and the owner's `MountedCenter`, `direction` (14), `gravDir` (4+2), `mount` (type 52 offset),
  `gfxOffY`, `velocity`, `itemAnimation`/`itemAnimationMax`, `inventory[selectedItem]` (`holdStyle`, the held type), `shirtColor`,
  `underShirtColor`/`body` (595), `stringColor` (aiStyle 99 and GetAlpha), `stealth`/`shroomiteStealth`/`ghostFade`, `petting`,
  `ownedProjectileCounts`, `maxMinions`, `dead`, `GetArmPosition`; the instance's `aiStyle` (14 reads; today only the defaults),
  `glowMask`, `bobber`, `ownerHitCheck`, `usesOwnerLight`, `isAPreviewDummy`/`isAPreviewDisplayDoll`, `hostile`, `damage`; the trail
  rows `oldPos` (62 reads), `oldRot` (3), `oldSpriteDirection` (2) for the types whose draw reads them; `timeLeft` is already `life`,
  `localAI[0..3]`, `frameCounter` and `gfxOffY` are there. `whoAmI`/`IndexForVisuals` (946) and the owner's `wet` (GetAlpha 47).
- **Sizes for 7d3-7d6** (census above): GetAlpha's 161 cases unlock 117 types on their own (do them first, with 7d3a); 7d3b's two
  lists (33276, 33808) 177 types; 7d5a 235 types first-blocked (`DespawnItemIcon` 72 of them is a few lines); 7d4 72; 7d3c 72;
  7d3a 48; 7d5b 16; 7d6 13. Each batch: port the case in `proj_draw.rs`, take its lines out of `draw_case` (the generator's
  `GENERIC_RANGES` or a per-case list), rerun `proj-check.sh`, write `tools/proj-sweep-status.json`, regenerate with
  `tools/gen-proj-ported-draw.py`.
- **Not done here**: no per-type case, no `GetAlpha` case, no snapshot change, no client run.

## 7d2 status (2026-12-08): snapshot version 10, the projectile fields, the owner side table, projectile trails; the owner types draw

**Audit (what the draws read, checked against pristine).** A grep of `proj.*`, `player.*`, `theOwner.*`, `Main.player[proj.owner].*`
over `DrawProjDirect` (Main.cs 28421-35770), the `DrawProj_*` methods (27949-28380, 35772-36797), `DrawProjWithStarryTrail`
(38398-38507), the helpers it calls with the projectile (`DrawWhip` via `Projectile.FillWhipControlPoints`, `DrawKite`,
`DrawTrail`/`DrawContinuousTrail`, `DrawMultisegmentPet`, `DrawTwinsPet`, `TryPetting`), `Projectile.GetAlpha` (80614-81540),
`GetLastPrismHue`, `GetFairyQueenWeaponsColorFull`, `AI_019_Spears_GetExtensionHitbox`, and the player accessors the draws call
(`MountedCenter`, `GetArmPosition`, `RotatedRelativePoint`, `ApplyItemPositionOffsetFromMount`, `GetSlowMagicUseRate`).
- **From the 7d1 list, kept:** `owner`, the instance's `aiStyle` (13 reads), `glowMask`, `bobber`, `ownerHitCheck`,
  `usesOwnerLight`, `isAPreviewDummy` / `isAPreviewDisplayDoll`, `damage` (one read, Main.cs 35309 `Math.Sqrt(proj.damage / 50)`),
  `IndexForVisuals` (`key.Index`; `whoAmI` is the row's slot), the trail (`oldPos` 62 reads, `oldRot`, `oldSpriteDirection`);
  the owner's `MountedCenter`, `direction`, `gravDir`, mount type, `gfxOffY`, velocity, `itemAnimation`/`itemAnimationMax`,
  the held item's `holdStyle` and type, `shirtColor`, `underShirtColor`/`body`, `stringColor`, `stealth`/`shroomiteStealth`,
  `ghostFade`, `petting`, `ownedProjectileCounts` (only 722 and 970 are read), `maxMinions`, `dead`, `wet` (GetAlpha), the
  `GetArmPosition` result.
- **Dropped:** `hostile` (no draw reads it); the owner's `netOffset` (a client's smoothing of remote players, 0 on a server: the
  native client keeps its own if it ever needs one).
- **Added (the 7d1 list missed them):** the projectile's `extraUpdates` (the whips' `MaxUpdates`); the owner's `fullRotation`,
  `mount.PlayerOffset`, the sleeping and sitting offsets (`RotatedRelativePoint`), `bodyFrame` width and height, the held item's
  `useStyle`, `ranged`, `fishingPole`, `ItemID.Sets.Yoyo` / `IsAKite` (`ApplyItemPositionOffsetFromMount`, the stealth tints) and
  its sample's `useAnimation` (`FillWhipControlPoints`), `head` (the head-12 check on the pet at 34967), `setVortex`, `slowMagicUse`,
  `meleeSpeed` (spears), `whipRangeMultiplier` (whips), `cPet` (the continuous trail's colour), `isDisplayDollOrInanimate`, and
  the owner's name as an index into the 52 developer names of `GetLastPrismHue` / `GetFairyQueenWeaponsColorFull`.
- **Not snapshot data:** the dye shaders of `GetProjectileDesiredShader` (`minion`, the owner's `cMinion`, `cGrapple`, `cLight`
  and the per-type dyes) are 7g; `drawLayer` comes from the defaults (the layer order is a later step); the local player's
  interaction checks (`TryPetting`, the void lens, the money trough, the golf prediction line) read the client's own player.

**Design decision: a player side table, not wider rows.** The owner state is ~140 bytes; on `EntitySnap` it would be paid by every
row (13-35k rows per run). It is a side table instead, one `PlayerSnap` row per active player in slot order (FFI
`trs_sim_snapshot_push_players`, `trs_sim_snapshot_read_players`, `trs_sim_player_layout`; the dump appends it after the trail
table; `player_of(table, slot)`). Fields the player's entity row already has (position, size, velocity, `direction`,
`bodyFrame.Y` as `frame`, the held type, `dead`) are not repeated. Pure accessors are packed as their results (`MountedCenter`,
`GetArmPosition()`, the sleeping and sitting offsets); `RotatedRelativePoint` and `ApplyItemPositionOffsetFromMount` (one
position-dependent case, mount 54 with type 186) are to be ported from the raw fields. The projectile's own fields are small and
go on the row: `owner`, `glow_mask`, `visual_index` (i16), `extra_updates` (u8), `damage` (i32); a projectile row's `ai_style` is
the instance's value and its `status` carries the flags in bits 16-20 (`SNAP_STATUS_PROJ_*`). Row size 184 -> 195 bytes.

**Trail table extended to projectiles.** `TrailRow` gains `kind` (NPC rows first, then projectile rows, each in slot order) and
`TrailPoint` gains `dir` (`oldSpriteDirection[k]`, 0 for NPCs): 12 -> 13 bytes each. `trail_of` keeps its NPC meaning;
`trail_of_kind` reads either kind. The projectile set is generated: `tools/gen-proj-trail-readers.py` (`--check`, `--report`)
scans `DrawProjDirect` with the NPC generator's block scan (imported from `gen-npc-trail-readers.py`), counts as a reader every
line that names the trail, calls a Main.cs method that reads it (to a fixed point: `DrawProj_TrueNightsEdge`,
`DrawProjWithStarryTrail`, `DrawKite`, `DrawTrail`, `DrawContinuousTrail`, `DrawMultisegmentPet`) or calls a vertex-strip
drawer (`.Draw(proj`), and evaluates each guard over (type, aiStyle) with the type sets expanded (`IsAGolfBall`, `IsAPhaseblade`,
`DespawnItemIcon`). The predicate uses the instance's `aiStyle` (some AIs change it): 76 readers -> 127 types + aiStyles 160
(kites) and 174 (multisegment pets). Outputs `csharp/common/PortDiag/ProjTrailReaders.g.cs` (`IsReader`, `DevNames`, `NameId`)
and `rust/crates/trs_present/src/proj_trail_readers.rs` (`is_trail_reader`, `DEV_NAMES`, `dev_name`, with a test). A row's
length is the projectile's own array length (`TrailCacheLength[type]`).

**Snapshot version 10** (`snapshot.rs` `SNAP_VERSION` 10, `SimHost.SnapVersion` 10); `SimHost.ProjectileRow`, `PlayerSnapOf`,
`PackTrails` (both kinds), `WriteDump`; the layout self-check adds the player row and prints the version; `SimSnapshotSweep`
compares every projectile row byte for byte (as before, now with the new fields), every trail row and point of both kinds, and
every player side-table row with `PlayerSnapOf`, and checks the player row count.

**Presentation inputs.** `trs_present::proj_draw`: `ProjDraw<'a>` gains `preview_dummy`, `preview_display_doll`, `owner_index`,
`who_am_i`, `visual_index`, `damage`, `extra_updates`, `owner: ProjOwner` (the owner state above; `ProjOwner::default()` is a
fresh `Player`, what `Main.player[255]` holds) and `trail: &[ProjTrailPoint]`; the old `owner_direction` / `owner_grav` are
`owner.direction` / `owner.grav_dir`. `proj_sweep_check` feeds the probe's owner and trail. `trs_client/src/projectiles.rs`:
the instance values come from the row (the native defaults table is no longer used), the owner from `owner_of` (the player row
plus the side-table row; a fresh `Player` when the slot has none, as vanilla's slot 255), `owner_light` at the owner's
`MountedCenter` for `usesOwnerLight`, the trail from `trail_for` for the reader types. **The layer now draws all 378 listed
types** (the 27 owner types 57-62, 107, 213-224, 252, 369, 427-430, 509, 609, 610, 698, 1040, 1129 included; was 351).

| Check | Result |
|---|---|
| Snapshot sweep, slot 1, `NPC_LIVE=1 PROJECTILE_LIVE=1 SIM_LIVE=1 SIM_EFFECTS=1 SIM_SNAPSHOT_SWEEP=1`, The_Dope_Base, 600 ticks (`reports/run-server-68588.log`) | `[SIM] layout ok: ... entity=195/195 world=50/50 trailRow=13/13 trailPoint=13/13 player=141/141 version=10`; `snapshot sweep: ticks 718, rows 13348, trail rows 0 (projectile 0), trail points 0, player rows 599, mismatches 0`; `unhandled=0` |
| Same with `PROJECTILE_AI_CENSUS=1` (1,129 types spawned; `run-server-68738.log`) | `snapshot sweep: ticks 718, rows 34594, trail rows 2117 (projectile 2117), trail points 38980, player rows 599, mismatches 0` |
| Dumps (`SIM_SNAPSHOT_DUMP`, census, 300 and 130 ticks: `run-server-69122.log`, `run-server-69407.log`) | 37 projectile rows with `owner` (255: the census owner), `ai_style`, `damage`, `visual_index` set on every row, `extra_updates` on 9; 23 projectile trail rows, 420 points (110 with `dir` 1); 312's `glow_mask` set; one player row. No census row had a status flag at the dumped tick (the owner types die without an active owner); the sweep compares the flags of every row of every tick |
| The one `[PROJECTILE] MISMATCH tick -1 Kill type=1080` line | pre-existing in `PROJECTILE_LIVE` runs (`run-server-117981.log` and older), not from this change |
| Builds | `build-server.sh`, `build-host.sh`, `build-draw-probe.sh`: errors=0 |
| Tests | `cargo test --release -q -p trs_present -p trs_client`: 186 and 27 passed; `-p terraria_rs`: 1539 passed (the FFI round trip with a projectile trail row and two player rows, the dump with the player table) |
| Projectile sweep (`proj-check.sh r7d2`) | types 1136; PASS 379; DRAW 0, NO_PORT_PATH 757, THROWS 21, UNSTABLE 0; the status file is identical to `tools/proj-sweep-status.json` |
| NPC sweep (`V1=j1 V2=j2 check.sh r7d2`) | 685 PASS, unchanged |
| Flag-off `world_snapshot` (2145,274 960x540 1 12:00) | `cmp` with `base.png`: identical |
| Generators | `gen-proj-trail-readers.py --check`, `gen-proj-ported-draw.py --check`, `gen-proj-draw-tables.py --check`, `gen-npc-trail-readers.py --check`: up to date |

**Limits.** The client run itself is not done (the play test waits for the quiet machine). No census projectile had an active
owner, so the dumps show owner 255 only; the player table's packing is checked on the run's player (599 rows). The trail set
is a superset by construction (an unknown condition admits the pair). `PlayerSnap` holds the values after the tick; vanilla's
draw reads the same values (nothing writes them between the update and the draw on a client).

## Handoff (after 7d2)

- **Numbers.** Snapshot **version 10**; the sweep 0 mismatches on both runs above. Projectile sweep 379 PASS (unchanged), NPC sweep
  685 PASS, flag-off snapshot identical. The client layer draws 378 types (all of `PORTED_DRAW`).
- **Where the fields are.** Projectile row: `owner`, `glow_mask`, `visual_index`, `extra_updates`, `damage`, `ai_style`, status
  bits 16-20. Player side table `PlayerSnap` (`snapshot.rs`; C# `NativePlayerSnap`, `SimHost.PlayerSnapOf`). Trail table:
  `kind`, `dir`; projectile rows by `ProjTrailReaders.IsReader(type, aiStyle)`. Presentation: `ProjDraw.owner` (`ProjOwner`),
  `ProjDraw.trail`, the client's `owner_of` / `trail_for`.
- **Still missing for 7d3-7d6:** ports of `Player.RotatedRelativePoint` and `ApplyItemPositionOffsetFromMount` from the
  `ProjOwner` fields (7d5/7d6: yoyo strings, fishing lines, spears, flails); `ItemID.Sets` the held projectiles name by type
  (golf clubs at 31553, the fishing-pole string colours at 36362-36392 read the held type, which is there); the `DEV_NAMES`
  colour tables (Last Prism, the Empress weapons) when those cases are ported; the probe feeds only a fresh owner and the
  4-state trail, so owner-dependent branches need probe states with a non-default owner when their cases are ported; the dye
  shaders (7g).
- **Not done here:** no per-type case, no client run.

## 7d2b status (2026-12-08): `GetAlpha` in full and the `DespawnItemIcon` block: 521 PASS

Decided by the user (2026-12-08): a cheap batch before 7d3 (sub-step table, row 7d2b); 7d3 is not started.

**`Projectile.GetAlpha`** (`proj_draw::get_alpha`, `get_alpha_with_alpha`): Projectile.cs 80614-81540 ported case by case in
vanilla's order and float order (`Color * float` and `Color.Lerp` as the NPC port's `cmul` / `clerp`, `(byte)` casts as
truncate-then-wrap, `new Color(int...)` clamped; the `r, g, b` that 650, 440/449/606, 207, 209, 9/15/..., 16/44/45 assign and
the tail overwrites are left as comments). Fixed on the way: 1130/1135 are tested before the `aiStyle` 1 features (vanilla's
order), and the tail's `aiStyle == 99 && stringColor == 29` white (81522) is there. New draw inputs on `ProjDraw`:
`time_left` (the snapshot's `life`: 254, 263, 270, 274, 575, 596, 659), `mouse_text_color` (226, 227), `disco` (1089),
`rand` (the draw-time `Main.rand` of 1099). Vanilla writes `proj.alpha` inside `GetAlpha` for 254, 575, 596 and 659 below 30
ticks left; the port returns the written value to the rest of the draw (the glow mask reads it) and does not write it back to
the projectile: on a vanilla server no draw runs, and of the readers of `alpha` outside the draw none concerns these types
(`ProjLight` reads it only for 209; AI 47 does not read it), so nothing observable differs.

**Left unported** (routed away by the generated `alpha_case`, `ALPHA_UNPORTED` in `tools/gen-proj-draw-tables.py`):
- 80800, 350/351: `WorldGen.SolidTile` at the centre tile (world tiles are not a projectile draw input). The only 2 of the
  117 GetAlpha-only types that stay NO_PORT_PATH.
- 80889 (601) and 80893 (602): `PortalHelper.GetPortalColor` branches on `Main.netMode` (single-player and multiplayer portal
  colours differ): which one the native client shows is a netcode question. Both types also have draw cases.

**`DespawnItemIcon`** (Main.cs 28590-28597, `DRAW_PORTED` in the generator): the block only calls
`TryDespawningProjectile` (Main.cs 38661-38735) and draws on unless the projectile died. That method draws nothing: it is the
local player's interaction (in range and hovering: `cursorItemIconEnabled` / `cursorItemIconID` = the item, `noThrow`; a
right click kills the projectile and asks for the item back, `DespawnItemGivesItemBack`). The item icon is the cursor's
(the cursor UI draws it), not a projectile draw; the probe never triggers it (the menu flag, the local player out of range),
so the sweep compares the draw that follows. The port drops the block from the dispatch; **the interaction itself is not
ported**: it belongs to the client's input and cursor UI (the local player's interaction checks, as `TryPetting` and the
void lens in the 7d2 audit).

**Generator** (`tools/gen-proj-draw-tables.py`): `all_draw_cases()` / `all_alpha_cases()` give every case, `draw_cases()` /
`alpha_cases()` the unported ones (149 draw cases, 3 GetAlpha cases), which the dispatch and the census use.

**Client** (`trs_client/src/projectiles.rs`): `time_left` from the row's `life`; `Main.mouseTextColor` from the layer's own
`MouseTextPulse`, stepped by `Projs::advance(elapsed)` (wired in `main.rs`) once per tick from the client's start, as the
NPC layer's (the 2026-12-08 decision row now names 226/227); `Main.DiscoR/G/B` from the world view's `anim.disco` (what
the dust layer reads; the client does not advance it yet, it holds vanilla's start (255, 0, 0): to fix when 1089 draws);
the draw-time `Main.rand` from the layer's own stream (`DRAW_SEED` 5; `VALIDATION_RULES.md`, the draw-time `Main.rand` row,
for 1099). No new sheets: the unlocked types draw with their own sheet and glow mask. The generated list has 520 types.

| Check | Result |
|---|---|
| Sweep (`proj-check.sh a1`, vanilla `p1`/`p2`) | **types 1136; PASS 521** (was 379), DRAW 0, NO_PORT_PATH 615, THROWS 21, UNSTABLE 0 |
| Passing list | grows by 142, loses none (diff with the old `tools/proj-sweep-status.json`): 115 by `GetAlpha` alone (all GetAlpha-only types but 350/351), 27 by the `DespawnItemIcon` block (24, 28, 29, 37, 50, 53, 155, 163, 196, 237, 238, 243, 244, 250, 251, 310, 470, 482, 515, 516, 519, 637, 1008-1011, 1077; 5 of them needed `GetAlpha` too) |
| Tests | `cargo test --release -q -p trs_present -p trs_client`: 187 and 27 passed (new: `get_alpha_cases_are_ported`) |
| NPC sweep (`V1=j1 V2=j2 check.sh a1`) | 685 PASS, unchanged |
| Flag-off `world_snapshot` (2145,274 960x540 1 12:00) | `cmp` with `base.png`: identical |
| Generators | `gen-proj-draw-tables.py --check`, `gen-proj-ported-draw.py --check` (520 types), `gen-proj-trail-readers.py --check`: up to date |

**Limits.** The sweep's states give `timeLeft` 3600 (SetDefaults) and `mouseTextColor` 222: the `timeLeft` branches below 30,
85 and 255 ticks, and other pulse values, are ported literally and covered by unit tests, not by the sweep. Of the ported cases
with state-dependent branches, only the states the sweep draws are compared (as in 7d1). 1089 and 1099 still wait for their draw
cases. No client run (the play test waits for the quiet machine).

## Handoff (after 7d2b)

- **Numbers.** Projectile sweep **521 PASS** of 1,136 (status `a1`, copied to `tools/proj-sweep-status.json`), DRAW 0,
  NO_PORT_PATH 615, THROWS 21, UNSTABLE 0. NPC sweep 685 PASS. Flag-off snapshot identical. Client draw list 520 types.
- **Census after 7d2b** (`tools/gen-proj-port-status.py`, the unported cases only): 613 types with a draw case; 2 with only a
  GetAlpha case (350, 351).

  | Sub-step | First draw case | Any case in it | Only cases in it (unlocked by it alone) | Cases left (source) |
  |---|---|---|---|---|
  | 7d3a | 51 | 51 | 51 | 29 |
  | 7d3b | 206 | 235 | 203 (and 602, which also needs its GetAlpha portal colour) | 7 |
  | 7d3c | 77 | 108 | 77 | 46 |
  | 7d4 | 87 | 90 | 86 (and 601, which also needs its GetAlpha portal colour) | 2 |
  | 7d5a | 163 | 163 | 86 | 44 |
  | 7d5b | 16 | 48 | 9 | 8 |
  | 7d6 | 13 | 13 | 12 | 13 |

  Types spread over two or more sub-steps: 7d3c+7d5a 28, 7d5a+7d5b 24, 7d3b+7d5a 14, 7d3b+7d5b 7, 7d3b+7d5a+7d5b 7,
  7d4+7d5a 3, 7d3b+7d3c 2, 7d3c+7d5a+7d5b 1, 7d3b+7d6 1. The largest single unlock is still 7d3b's two type lists (33276,
  33808).
- **Still open from this batch:** 350/351 (a centre-tile `SolidTile` input), 601/602 (`Main.netMode` for the portal colour),
  the client's `Main.DiscoR/G/B` clock (held at vanilla's start; needed when 1089 draws), and the `DespawnItemIcon`
  interaction (cursor icon and right-click despawn) for the client's input and cursor UI.
- **Not done here:** 7d3 (waits for the user), no client run.

## 7d3a status (2026-12-08): the final branch's cases, part 1 (Main.cs 31748-33039): 567 PASS

Started by the user (2026-12-08, "Yes, start 7d3a"). In the same answer the user confirmed the extension of the
2026-12-08 mouse-text pulse decision to the projectiles 226 and 227 (`VALIDATION_RULES.md`, the decision row now says
"(confirmed by the user, 2026-12-08)").

**Cases in the range** (from the source and the generated dispatch): 29 cases, 51 types (the 7d2b Handoff census). Ported in
`trs_present::proj_draw_cases_a` (new module, ~900 lines), case by case in vanilla's order and float order, called by
`proj_draw::draw_env` after the generic preamble (projectile colour, `num151`-`num153`, `dir`, the `PhoenixQuivered`
sparkle) where the final branch starts: 713 (draws nothing), 754 (the chain of `Frame(5, 2)` cells with `Lighting.GetColor`
per cell), 12/728/955 (`Extra_91` sparks on `timeForVisualEffects`, `tenthAnniversaryWorld`), 756, 961 (`Extra_98`), 1041,
723-726/9/1133 (the 1037/1049 block inside is unreachable: the case's condition excludes both), 674 (`Extra_60`, `Extra_59`),
440/449/606 (the screen-rectangle test, `num151`-`num153`), 85 and 1106 (`DrawProj_Flamethrower` and
`DrawProj_Flamethrower_Foxsparks`, Main.cs 35772-35960: their cases are in this range, so they are ported here, not in 7d6),
687 (`Utils.RandomFloat` on its fixed local seed 1: not `Main.rand`), 586 (light per sprite), 536/607, 591 (`NPC_139`, the
vertical flip), 688-690 (`Glow_228-230`, `Extra_86-88`), 694-696, 409 and 437 (the trail, `oldPos[1, 3, .. 9]`), 384/386, the
439 group but 460 and 600 (439 `Glow_35`, 615 `Glow_192`, 630 `Glow_200` and `Extra_65`, 633, 705, 714 `Item_3930` and
`hslToRgb`; the owner's reversed gravity, `shroomiteStealth`, `setVortex`), 442 (`Glow_37`), 447 (`Extra_4`), 455
(`Extra_21`, `Extra_22`), 461, 611. Helpers ported literally: `RotatedBy`, `ToRotation(Vector2)`, `Length`, `Normalize`,
`SafeNormalize`, `Floor`, `Remap`, `MathHelper.SmoothStep` (FNA), `Utils.RandomFloat`, `Frame`, `Color(float)`,
`MultiplyRGBA`. `Sprite.flip_y` carries `SpriteEffects.FlipVertically` (591, the 439 group under reversed gravity).

**Left unported** (still routed by the dispatch):
- 651 (32223, the multi-wire tool's preview): reads the local player's `WiresUI.Settings.ToolMode` and `myPlayer`, and the
  world's tiles (`WorldGen.InWorld`, `tile[x, y] != null`): the client has no wire UI. (Data / client UI.)
- 460 (the 439 group, 32697): draws projectile 461 inside its own draw (`DrawProj(proj2.whoAmI)` via
  `ProjectileKey.TryGetActive`): needs the projectile list in the draw input. (Data.)
- 600 (the 439 group): `PortalHelper.GetPortalColor` reads `Main.netMode` (as GetAlpha's 601/602). (Netcode question.)
- 632 (32928, Last Prism) and 642 (32957, the DD2 lightning aura): `Utils.DrawLaser` draws through `SpriteBatch.Draw` in
  Utils.cs, which the probe's recorder does not capture (vanilla records 0 sprites for both), so the sweep cannot check a
  port; 642 also reads `Main.time` (not a draw input). (Probe / data.) None of the ported cases draws through a vertex strip
  or `GameShaders`: nothing waits for 7g here.

**Draw-time `Main.rand`:** none of the ported cases calls `Main.rand` (687's sparks use `Utils.RandomFloat` on a local seed
fixed at 1, the same on every client), so the `VALIDATION_RULES.md` draw-time row needs no extension for 7d3a.

**Dispatch** (`tools/gen-proj-draw-tables.py`): `DRAW_PORTED_7D3A` (26 lines) joins `DRAW_PORTED`; `DRAW_PORTED_TERMINAL`
(every 7d3a case: its body always returns, so the dispatch answers `None` at its position even if a later case's condition
could match a type with a changed `aiStyle`); `DRAW_PORTED_EXCEPT = {32697: [460, 600]}` keeps those two routed to the line
(`draw_cases()` gives them as a case of only those types, for the census too). 124 unported draw cases remain.

**Inputs** (`proj_draw::ProjEnv`, new; `draw` keeps `NO_ENV`): the sheets by name, `Lighting.GetColor(x, y)` at a tile
(`None`: the centre's light, the sweep's uniform light), the screen size, `Main.timeForVisualEffects`,
`Main.tenthAnniversaryWorld`; `ProjDraw.frame_counter` (687). `Route::Waiting`: a ported case whose sheet is not loaded.
`trs_world::World.tenth_anniversary_world`, read from the world file's `LoadWorldFlags` (version >= 238, the third flag byte).
Checker: `proj_sweep_check` passes the probe's `tfve` and `frameCounter`, the `[tex-size]` sheets, and `NPC_` / `Item_`
sheet sizes from the game's files (`trs_assets`, a new dev-dependency of `trs_present`); `fx` now prints both flip bits. The
probe prints no screen size: 1920x1080 is passed, and the 440/449/606 test is true at the probe's position for any size.

**Client** (`trs_client/src/projectiles.rs`): a row requests `proj_draw_cases_a::textures_of(type)` with its own sheets;
`Lighting.GetColor` at a tile from the presented light map (white when unlit, as the centre's), the screen size the
drawable's pixels, `timeForVisualEffects` the dump's clock (held, as the NPC layer's), `tenthAnniversaryWorld` from the loaded
world, `frameCounter` from the row; `Route::Waiting` counts as waiting. The generated list has 566 types.

| Check | Result |
|---|---|
| Sweep (`proj-check.sh b1`, vanilla `p1`/`p2`) | **types 1136; PASS 567** (was 521), DRAW 0, NO_PORT_PATH 569, THROWS 21, UNSTABLE 0 |
| Passing list | grows by 46, loses none (diff with the old `tools/proj-sweep-status.json`): 9, 12, 85, 384, 386, 409, 437, 439, 440, 442, 447, 449, 455, 461, 536, 586, 591, 606, 607, 611, 615, 630, 633, 674, 687, 688, 689, 690, 694, 695, 696, 705, 713, 714, 723, 724, 725, 726, 728, 754, 756, 955, 961, 1041, 1106, 1133 |
| Still routed in the range | 651 (32223), 460 and 600 (32697), 632 (32928), 642 (32957) |
| Tests | `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 188, 27 and 47 passed (new: `final_branch_cases_part_1`; `per_type_cases_are_routed_out` now checks 9 drawn, 456 routed) |
| NPC sweep (`V1=j1 V2=j2 check.sh b1`) | 685 PASS, unchanged |
| Flag-off `world_snapshot` (2145,274 960x540 1 12:00) | `cmp` with `base.png`: identical |
| Generators | `gen-proj-draw-tables.py --check`, `gen-proj-ported-draw.py --check` (566 types), `gen-proj-trail-readers.py --check`, `gen-npc-trail-readers.py --check`: up to date |

**Limits.** The sweep's four states: uniform light (so the per-tile light of 754 and 586 is compared only as the uniform
value), a fresh owner (the 439 group's reversed gravity and stealth tints, 1106's owner distance at the origin are ported
literally but swept only at the defaults), `tenthAnniversaryWorld` false, `timeForVisualEffects` 1234, `frameCounter` 0
(687), `ai[1]` never 2 (754's short branch), `localAI[0]` 0 or 20. No client run (the play test waits for the quiet machine).

## Handoff (after 7d3a)

- **Numbers.** Projectile sweep **567 PASS** of 1,136 (status `b1`, copied to `tools/proj-sweep-status.json`), DRAW 0,
  NO_PORT_PATH 569, THROWS 21, UNSTABLE 0. NPC sweep 685 PASS. Flag-off snapshot identical. Client draw list 566 types.
- **Census after 7d3a** (`tools/gen-proj-port-status.py`, the unported cases only): 567 types with a draw case; 2 with only
  a GetAlpha case (350, 351).

  | Sub-step | First draw case | Any case in it | Only cases in it (unlocked by it alone) | Cases left (source) |
  |---|---|---|---|---|
  | 7d3a | 5 | 5 | 5 (651, 460, 600, 632, 642: the reasons above) | 4 (32223, 32697 for 460/600, 32928, 32957) |
  | 7d3b | 206 | 235 | 203 (and 602, which also needs its GetAlpha portal colour) | 7 |
  | 7d3c | 77 | 108 | 77 | 46 |
  | 7d4 | 87 | 90 | 86 (and 601, which also needs its GetAlpha portal colour) | 2 |
  | 7d5a | 163 | 163 | 86 | 44 |
  | 7d5b | 16 | 48 | 9 | 8 |
  | 7d6 | 13 | 13 | 12 | 13 |

  Types spread over two or more sub-steps: unchanged from 7d2b (7d3c+7d5a 28, 7d5a+7d5b 24, 7d3b+7d5a 14, 7d3b+7d5b 7,
  7d3b+7d5a+7d5b 7, 7d4+7d5a 3, 7d3b+7d3c 2, 7d3c+7d5a+7d5b 1, 7d3b+7d6 1). 7d3b's next case is 537 (33040: reads
  `npc[(int)ai[1]].gfxOffY`, an NPC's state: data the projectile draw input lacks) and the two long lists (33276, 33808).
- **For 7d3b and later:** add cases to a sibling module of `proj_draw_cases_a` (or to it), their lines to the generator's
  `DRAW_PORTED` (and `DRAW_PORTED_TERMINAL` when the body always returns), their extra sheets to a `textures_of`; extend
  `ProjEnv` for new inputs. A case drawn through `Utils.DrawLaser` (or any `SpriteBatch.Draw` outside Main.cs) needs the
  probe's recorder extended before it can be checked. 7d6 no longer has the two flamethrowers (85, 1106).
- **Still open:** the 5 types above; from 7d2b: 350/351 (centre-tile `SolidTile`), 601/602 (`Main.netMode`), the client's
  `Main.DiscoR/G/B` clock, the `DespawnItemIcon` interaction.
- **Not done here:** 7d3b (waits for the user), no client run.

## 7d3b status (2026-12-08): the final branch's cases, part 2 (Main.cs 33040-34736): 762 PASS

Started by the user (2026-12-08). The 7d3b range of the sub-step table (33040-34399) holds 7 cases; the last one (the type
list of 33808) runs on to its `return` at 34736, so its whole body is ported here.

**Ported** in `trs_present::proj_draw_cases_b` (new module, ~1,250 lines; called by `proj_draw::draw_env` after
`proj_draw_cases_a`, with the same `Ctx`), case by case in vanilla's order and float order:
- 443/1110 (33121, the two counter-rotating copies), 704 (33196, the swirl column; its `position21` is zeroed in vanilla
  before the point is added, ported as such);
- the type list of 33276 (90 types reached, incl. the rockets 776-810, the gem bolts 121-126/597/1120 with
  `GemStaffFeatures.BiggerHitbox` = bit 6 of `ai[0]`, the boulders 1047/1090 with their `Projectile_250` trail, the `Extra_55`
  flames and `Extra_283` rainbow, 1089's `MagicPixel` trail in `Main.DiscoR/G/B`, 502, 540, 578/579/641/813, 617, the 757
  group's afterimages, 79's rainbow, 1127's `Extra_98` jets, 464's `Extra_35` ring, 490, 1023 with `DrawPrettyStarSparkle`
  (Main.cs 36054-36071, ported), the glow masks of 616, 646-649, 699, 707/708, and 719, 16, 34; the owner's `gravDir`
  (699/708), `Center` (865) and `itemAnimation` (708));
- the type list of 33808 (107 types reached) but the six below: the frame rectangles (1130 on `NPC_4`, 963, 957, 962, 1092,
  1094/1113, 715-718's `Frame(3)` with the `GetCeleb2Color` trail of `oldPos`/`oldRot`/`timeLeft`), the vertical offsets
  (995's `AI_192_GetJuminoFall`, 1105, 957 and 895/896/898/963 on `Main.mouseTextColor`), 963's `Projectile_536` petals and
  its `rgbToHsl`/`hslToRgb` colour by the owner's `ownedProjectileCounts[970]` and `Lighting.GetColor(x, y, oldColor)`, 962,
  855, 539, the origin tweaks (773, 866, 759, 758, 951, 833-835, 663/665/667, 691-693 via `IsSentryBeingCarried`, 677-679 with
  `Extra_83-85`, 602, 589, 590, 836, the `origin.Y -= 4` group), 623/625-628 (`CurrentDrawnEntityShader`, the owner's
  `ghostFade`, `DrawProj_StardustGuardianPunching` Main.cs 36535-36569 ported here as 7d3a ported the flamethrowers), 658, the
  glow masks after the body (896, 1098/1123, 889, 663/665/667, 773, 539, 613, 614, 574, 691-693, 590), 889's and 885's extra
  cells, 1038/1116/1119 sparkles, 1115 (`GetSlowMagicUseRate`: 1 / 2.5 under `slowMagicUse`), 702 (`Flame_5`,
  `Utils.RandomInt` on `(ulong)(localAI[0] / 4f)`), 643, 650 (`Extra_66`, `Math.IEEERemainder`), 1092, and 1094/1113's
  `TileFrameSeed` glow copies; the emote bubbles of 1094/1113 and 1098/1123 (`EmoteBubble.DrawTemporaryBubble` through
  `emote::draw_temporary_bubble`, anchored at the projectile; 1098/1123 with `direction = -spriteDirection` as vanilla sets it
  around the call).

Skipped in the ported cases (not draws): `TryPetting` of 1094/1113/1098/1123 (the local player's petting interaction, for the
client's input UI, as 7d2b's `DespawnItemIcon`), 1047's `_rainbowBoulderMusicFramesCounter = 6` (the music system), the
`LoadProjectile`/`LoadNPC` calls (the sheets come from `textures_of`). Draw-time writes kept local: 590's `proj.frame = 3`,
1098/1123's `proj.direction`.

**Left unported** (still routed by the dispatch):
- 537 (33040: `npc[(int)ai[1]].gfxOffY`) and 456 (33076: `npc[|ai[0]| - 1].Center`; it also throws in the probe at
  `ai[0]` 0): an NPC slot's state, which the projectile draw input lacks (vanilla also reads inactive, stale slots). (Data.)
- 656/657 (33138): `Collision.ExpandVertically` over the world's tiles. (Data.)
- In 33808's list (`DRAW_PORTED_EXCEPT`): 535 (draws the owner's projectiles 536 inside its draw) and 644 (projectile 643 by
  `ProjectileKey`): the projectile list. (Data.) 764, 856, 857: `DrawProjWithStarryTrail` (7d6). 908: the owner's
  `PlayerTitaniumStormBuff` render target (the player's own rendering; it also throws in the probe). (Data / later.)
- 602: its case is ported, but its `GetAlpha` portal colour (`Main.netMode`) still routes it (as 601). (Netcode question.)
None of the ported cases draws through a vertex strip or `GameShaders`; `CurrentDrawnEntityShader` is 0 until the dye shaders
(7g).

**Draw-time `Main.rand` and `TileFrameSeed`:** 896's glow jitter, 623's shake and the punches draw from `ProjDraw::rand`
(the client's projectile draw stream, `DRAW_SEED`; the sweep feeds the probe's seeded stream); 1094/1113 read
`ProjEnv::tile_frame_seed` (the client layer's own `TileFrameSeed`, the sweep the probe's printed seed).
`VALIDATION_RULES.md`: the draw-time row (the 1099 sentence now says it draws, and a 7d3b sentence for 896/623) and the
`TileFrameSeed` row (1094/1113) are extended.

**Dispatch** (`tools/gen-proj-draw-tables.py`): `DRAW_PORTED_7D3B = {33121, 33196, 33276, 33808}` joins `DRAW_PORTED` and
`DRAW_PORTED_TERMINAL`; `DRAW_PORTED_EXCEPT[33808] = [535, 644, 764, 856, 857, 908]`. 121 unported draw cases remain.
114 and 921 draw since their 33276 case is terminal (their 7d3c cases, 35281 and 35144, are not reached).

**Inputs** (`ProjEnv`): `tile_frame_seed`, `game_paused` (false on the client), `entity_shader` (0 until 7g). Checker
(`proj_sweep_check`): sheets by any asset name (an id registry; sizes from `[tex-size]` or the game's files: `Projectile_250`,
`Projectile_536`, `Projectile_1047`, `MagicPixel`, `Flame_5`, `NPC_4`), the probe's `tileFrameSeed`.

**Client** (`trs_client/src/projectiles.rs`): requests `proj_draw_cases_b::textures_of` with the row's sheets, keeps its own
`TileFrameSeed` (stepped once per drawn frame, as `Main.DoDraw`), passes `game_paused` false and `entity_shader` 0. The owner's
fields (position, `itemAnimation`, `ghostFade`, `ownedProjectileCounts[970]`, `slowMagicUse`, `gravDir`) come from the 7d2 side
table. The generated list has 761 types.

| Check | Result |
|---|---|
| Sweep (`proj-check.sh c1`, vanilla `p1`/`p2`) | **types 1136; PASS 762** (was 567), DRAW 0, NO_PORT_PATH 374, THROWS 21, UNSTABLE 0 |
| Passing list | grows by 195, loses none (diff with the old `tools/proj-sweep-status.json`): every type whose first case is in 7d3b but the 11 above (456, 535, 537, 602, 644, 656, 657, 764, 856, 857, 908) |
| Tests | `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 190, 27 and 47 passed (new: `final_branch_cases_part_2`, `proj_draw_cases_b::tests::lists_and_helpers`) |
| NPC sweep (`V1=j1 V2=j2 check.sh c1`) | 685 PASS, unchanged |
| Flag-off `world_snapshot` (2145,274 960x540 1 12:00) | `cmp` with `base.png`: identical |
| Generators | `gen-proj-draw-tables.py --check`, `gen-proj-ported-draw.py --check` (761 types), `gen-proj-trail-readers.py --check`, `gen-npc-trail-readers.py --check`: up to date |

**Limits.** The sweep's four states: `ai[0]` 0 or 1 (623 never punches: its shake and `DrawProj_StardustGuardianPunching` are
ported literally but not swept; 1098/1123's `ai[0]` 4/5 bubbles, 704's late fade, 1090's `ai[0]` 1 boulder sheet, 589's frames
beyond `ai[1]` 0/12 likewise), a fresh owner (699/708 under reversed gravity, 963's `ownedProjectileCounts[970]`, 623's
`ghostFade`, 1115's `slowMagicUse`, 865's owner at the origin), the menu's uniform light (963's `GetColor(x, y, oldColor)` is
compared only at white and black), `Main.DiscoR/G/B` at their start (the client still holds them there: 1089's trail colour
waits for the client's disco clock), `mouseTextColor` 222. No client run (the play test waits for the quiet machine).

## Handoff (after 7d3b)

- **Numbers.** Projectile sweep **762 PASS** of 1,136 (status `c1`, copied to `tools/proj-sweep-status.json`), DRAW 0,
  NO_PORT_PATH 374, THROWS 21, UNSTABLE 0. NPC sweep 685 PASS. Flag-off snapshot identical. Client draw list 761 types.
- **Census after 7d3b** (`tools/gen-proj-port-status.py`, the unported cases only; it does not know terminal cases, so 114
  and 921, which PASS, still count under 7d3c): 373 types with a draw case; 3 with only a GetAlpha case (350, 351, 602).

  | Sub-step | First draw case | Any case in it | Cases left (source) |
  |---|---|---|---|
  | 7d3a | 5 | 5 | 4 (32223, 32697 for 460/600, 32928, 32957) |
  | 7d3b | 10 | 10 | 4 (33040 537, 33076 456, 33138 656/657, 33808 for 535/644/764/856/857/908) |
  | 7d3c | 79 (77 + 114, 921 which draw) | 108 | 46 |
  | 7d4 | 87 | 90 | 2 |
  | 7d5a | 163 | 163 | 44 |
  | 7d5b | 16 | 48 | 8 |
  | 7d6 | 13 | 13 | 13 |

  The 29 types with a 7d3b case whose first case is earlier (7d5a, 7d5b) keep that earlier case: they are not unlocked yet.
- **For 7d3c and later:** add cases to a sibling module (`proj_draw_cases_c`) or the existing ones, the same generator lists
  (`DRAW_PORTED_*`, `DRAW_PORTED_TERMINAL`, `DRAW_PORTED_EXCEPT`) and `textures_of`; the checker now resolves any asset name.
  `DrawProjWithStarryTrail` (764, 856, 857) is 7d6. An NPC lookup in `ProjEnv` would unlock 537 and 456 (needs a decision on
  inactive slots); a projectile lookup 460, 535, 644.
- **Still open:** the 10 types above, 602 (portal colour); from 7d3a 460, 600, 632, 642, 651; from 7d2b 350/351, 601, the
  client's `Main.DiscoR/G/B` clock (now drawn by 1089), the `DespawnItemIcon` and `TryPetting` interactions.
- **Not done here:** 7d3c (waits for the user), no client run.

## 7d3c status (2026-12-08): the final branch's cases, part 3 (Main.cs 34737-35770): 829 PASS

Started by the user (2026-12-08). The range runs from where 7d3b stops to the end of `DrawProjDirect`'s final branch. The
branch's shared draws (the frame draw of `projFrames > 1`, 35048-35258, and the single-sheet draw of a non-bobber,
35567-35646) are in it and many cases sit inside them or draw before and after them, so the whole rest of the branch moved
into the new module: `proj_draw::draw_env` now ends with `proj_draw_cases_c::draw` (its old generic frame and single-sheet
draws are gone; every generic type still passes).

**Ported** in `trs_present::proj_draw_cases_c` (new module, ~800 lines), case by case in vanilla's order and float order:
the type list of 34903 (398, 423 `Glow_0`, 450, 1022 `Glow_354`, 1036), 385 and 388 (`oldPos` afterimages), the frame
block with 308/377 (half-width sheet, `num153 /= 2`), 111 (`Lighting.GetColor(x, y, shirtColor)` of the owner), 211
(`CurrentDrawnEntityShader`), 344 and 920/921 (velocity afterimages), 335, 897/899 (`Glow_279/281`), 891 (`Glow_277`,
`WrappedLerp` on `timeForVisualEffects`), 595 (the owner's `underShirtColor` copies when `active` and `body == 208`), 387
(`Eye_Laser_Small`), 525/960 (the money-trough outline `Extra_94/244` with `Colors.GetSelectionGlowColor`); 383/399,
157/378, 306, 256, `aiStyle` 27, `aiStyle` 19 (`DrawProj_Spear`, Main.cs 35974-36052: its case line is in this range, so it
is ported here, not in 7d6, with `AI_019_Spears_GetExtensionHitbox` and `Player.RotatedRelativePoint` from the 7d2
`ProjOwner` fields), 451, 434 (`MagicPixel` beams, `damage`), 301, 94, 554 (`Extra_307`), 563 (`hslToRgb` and
`Lighting.GetColor` at each trail point's tile), 1114, 323, 117, the non-bobber body (the display-doll origins of
`aiStyle` 2/3/9 included) with its glow mask, 473, 511-513, 312 and 326-328 (`TileFrameSeed` jitter), 106 (`Light_Disc`),
554/603, 604, 553. Numbers as .NET computes them: `(int)` of a NaN or out-of-range float is `int.MinValue`
(`net_i32`) and `Rectangle` arithmetic wraps; with the probe's fresh owner (`itemAnimationMax` 0) a spear's extension box
is NaN, vanilla draws its `Extra_98` sprites with NaN and ~1e16 values (colour 0) and the port draws the same.

Skipped (not draws): `TryInteractingWithMoneyTrough` (the local player's hover and right click, for the client's input UI,
as `DespawnItemIcon`): its result is the input `ProjEnv::money_trough` (0 in the client and the probe); `DrawProj_Spear`'s
`spriteBatch.Draw(MagicPixel, rect, Color.White * 0f)` (fully transparent; vanilla's record has no sprite for it).

**Left unported** (still routed by the dispatch):
- 466 (34737) and 580 (34779): drawn only through `Utils.DrawLaser`, which the probe's recorder does not capture (as 7d3a's
  632, 642). (Probe.)
- 445 (34817, the laser drill): draws the owner's held item sheet at `inventory[selectedItem].scale` (prefixes change it;
  `PlayerSnap` does not carry it). (Data.)
- 1093, 1112, 1118 (34903's list, `DRAW_PORTED_EXCEPT`): `Utils.DrawNotificationIcon` (a `SpriteBatch.Draw` in Utils.cs the
  probe does not record; it also reads `Main.LocalPlayer.gravDir`). (Probe / data.)
- 1025 (35084): `LocalPlayer.miscCounter`; 1101/1102 (35621): `Item.GetPhaseColor` reads
  `LocalPlayer.miscCounterNormalized`. The local player's counter is not in the draw input (a client-kept copy would be a
  decision like the mouse-text pulse). (Data.)
- 966 (35153, 35174): `npc[(int)ai[1]].active` / `.Center` (an NPC slot, as 537 and 456). (Data.)
- The `bobber` block (35512): `polePosX/Y` are the locals the fishing-line draw (28905, 7d5a) computes; every bobber type
  takes that case first. (7d5a.)
Nothing here draws through a vertex strip, `GameShaders` or `DrawProjWithStarryTrail`.

**Draw-time `Main.rand`:** none in the range. `Main.TileFrameSeed` (312, 326-328): `ProjEnv::tile_frame_seed` (the client
layer's own copy; the sweep the probe's printed seed). `VALIDATION_RULES.md`: the `TileFrameSeed` row is extended (312,
326-328).

**Dispatch** (`tools/gen-proj-draw-tables.py`): `DRAW_PORTED_7D3C` (38 lines) joins `DRAW_PORTED`;
`DRAW_PORTED_TERMINAL_7D3C` (the 15 cases whose body always returns: 34903, 34998, 35019, 35121, 35238, 35251, 35260, 35266,
35271, 35276, 35281, 35286, 35291, 35296, 35315); `DRAW_PORTED_EXCEPT[34903] = [1093, 1112, 1118]`. 84 unported draw cases
remain. **Census** (`tools/gen-proj-port-status.py`): it now walks the cases as the generated dispatch does
(`reachable_draw_cases`: a ported terminal case ends the walk), so types drawn by a terminal case (114, 921) no longer count
under a later case.

**Comparer** (`tools/proj-sweep-compare.py`): two number fixes, needed by the spears and 434. Both sides print float32
values, vanilla with 9 digits and the port with the shortest round-trip form, and the checker's per-axis scale is
`dst / src`, which can be one float32 step off: numbers that differ by more than the absolute tolerance now still match
when their float32 values are within two float32 steps (2^-22 relative); NaN matches only NaN. On the 7d3b port output
(`c1`) the comparer still gives 762 PASS.

**Inputs**: `ProjEnv::money_trough` (new; 0 in the client, the checker and `NO_ENV`), `ProjOwner::active` (new; true for a
player-table owner, false for a fresh `Player`). **Client** (`trs_client/src/projectiles.rs`): requests
`proj_draw_cases_c::textures_of`, sets the owner's `active` and `money_trough` 0. The generated list has 828 types.

| Check | Result |
|---|---|
| Sweep (`proj-check.sh d3c1`, vanilla `p1`/`p2`) | **types 1136; PASS 829** (was 762), DRAW 0, NO_PORT_PATH 307, THROWS 21, UNSTABLE 0 |
| Passing list | grows by 67, loses none (diff with the old `tools/proj-sweep-status.json`): 46, 47, 49, 64, 66, 94, 97, 105, 111, 115, 116, 117, 130, 132, 153, 156, 157, 173, 211, 212, 215, 218, 222, 301, 306, 308, 312, 323, 326, 327, 328, 335, 342, 344, 367, 368, 377, 378, 385, 387, 388, 398, 399, 423, 434, 450, 451, 473, 511, 512, 513, 525, 595, 604, 730, 877, 878, 879, 891, 897, 899, 920, 960, 1022, 1036, 1103, 1114 (every type whose first case is in 7d3c but the 10 above) |
| Tests | `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 193, 27 and 47 passed (new: `final_branch_cases_part_3`, `proj_draw_cases_c::tests`) |
| NPC sweep (`V1=j1 V2=j2 check.sh d3c1`) | 685 PASS, unchanged |
| Flag-off `world_snapshot` (2145,274 960x540 1 12:00) | `cmp` with `base.png`: identical |
| Generators | `gen-proj-draw-tables.py --check`, `gen-proj-ported-draw.py --check` (828 types), `gen-proj-trail-readers.py --check`, `gen-npc-trail-readers.py --check`: up to date |

**Limits.** The sweep's four states: a fresh owner (`itemAnimation` 0, so the spears' extension sprites are compared only
in their NaN form; 111's shirt colour, 595's undershirt copies, 301/the body under reversed gravity, the display-doll
origins are ported literally but swept only at the defaults), uniform light (563's per-tile light compared as the uniform
value), `money_trough` 0 (525/960's outline not swept), `ai[0]` 0/1 and `ai[1]` 0/12 (388's long trail at `ai[0]` 2, 117's
at `ai[0]` > 3 not swept; 94/1114 at `ai[1]` 12 are), `CurrentDrawnEntityShader` 0 (211). No client run (the play test waits
for the quiet machine).

## Handoff (after 7d3c)

- **Numbers.** Projectile sweep **829 PASS** of 1,136 (status `d3c1`, copied to `tools/proj-sweep-status.json`), DRAW 0,
  NO_PORT_PATH 307, THROWS 21, UNSTABLE 0. NPC sweep 685 PASS. Flag-off snapshot identical. Client draw list 828 types.
- **Census after 7d3c** (`tools/gen-proj-port-status.py`, the unported cases only, walking terminal cases as the dispatch):
  304 types with a draw case; 3 with only a GetAlpha case (350, 351, 602).

  | Sub-step | First draw case | Any case in it | Cases left (source) |
  |---|---|---|---|
  | 7d3a | 5 | 5 | 4 (32223, 32697 for 460/600, 32928, 32957) |
  | 7d3b | 10 | 10 | 4 (33040 537, 33076 456, 33138 656/657, 33808 for 535/644/764/856/857/908) |
  | 7d3c | 10 | 29 | 9 (34737 466, 34779 580, 34817 445, 34903 for 1093/1112/1118, 35084 1025, 35153 and 35174 966, 35512 bobber, 35621 1101/1102) |
  | 7d4 | 87 | 90 | 2 |
  | 7d5a | 163 | 163 | 44 |
  | 7d5b | 16 | 48 | 8 |
  | 7d6 | 13 | 13 | 13 |

  The 19 types with a 7d3c case whose first case is earlier are all bobbers (`aiStyle` 61: 360-366, 381, 382, 760, 775,
  986-993): the 7d5a fishing-line case (28905) first, then the bobber block (35512).
- **For 7d4 and later:** the final branch is ported to its end (`proj_draw_cases_a/b/c`); later sub-steps port the earlier
  branches. The bobber block (35512) waits for 7d5a's `polePosX/Y`. A `LocalPlayer.miscCounter` input would unlock 1025 and
  1101/1102 (needs the user's decision on a client-kept counter); the held item's `scale` in `PlayerSnap` would unlock 445;
  an NPC lookup 966 (with 537, 456); recording `Utils.DrawLaser` / `DrawNotificationIcon` in the probe would let 466, 580
  (and 632, 642) and 1093/1112/1118 be checked.
- **Still open:** the 10 types above; from 7d3b 537, 456, 656/657, 535, 644, 764, 856, 857, 908, 602; from 7d3a 460, 600,
  632, 642, 651; from 7d2b 350/351, 601, the client's `Main.DiscoR/G/B` clock, the `DespawnItemIcon`, `TryPetting` and
  money-trough interactions.
- **Not done here:** 7d4 (waits for the user), no client run.

## 7d4 status (2026-12-08): the afterimage and glow group (Main.cs 30699-31747): 914 PASS

Started by the user (2026-12-08). The range holds two cases of the `if` / `else if` / `else` chain whose `else` is the final
branch: the type list of 30699 (89 types with the golf balls of `IsAGolfBall`) and 672 (31718). A projectile that takes either
never reaches the final branch, so both are terminal for the dispatch.

**Ported** in `trs_present::proj_draw_afterimage` (new module, ~900 lines), called by `proj_draw::draw_env` after the generic
preamble and before `proj_draw_cases_a` (where vanilla's chain sits), line by line in vanilla's order and float order: the
sheet rectangle and origin per type (the display-doll `flag` origins included), the trail's numbers (`num164`-`num169`) per
type, the afterimage loop over `oldPos` with its per-type colours, `TrailingMode` 2-4 (`oldRot`, `oldSpriteDirection` flipping
the horizontal bit; not for 1001), 916's trail on `Main._tempSeededRandom` (`SetSeed(timeLeft)`: a `UnifiedRandom` seeded with
`timeLeft` on every draw, not `Main.rand`), 976's light per trail point (`Lighting.GetColor(...).ToVector3().Length() / 1.74`),
686/711/1097's fades, 818's `OurFavoriteColor`; then 661 (`Extra_75`), 864's glow copies, 873/931/1039's `Extra_98` star, 755,
684, the golf balls' trail (`GolfHelper.IsGolfBallResting`, `Projectile.GetGolfTrailColor`), 964/965; the body (per-type colour
and scale) and 894 (`Glow_282`), 503 (`Extra_36`), 533 (`Glow_128`), 261 (`Glow_252`), 601's white copy; and 672 (`MagicPixel`
bars, `Main.DrawElderEye` on `Extra_78`). Helpers ported literally: `AI_156_GetColor`, `AI_171_GetColor`, `AI_173_GetColor`,
`GetConstellationColor`, `GetFairyQueenWeaponsColor` (`GetFairyQueenWeaponsColorFull` with its developer-name switch over
`proj_trail_readers::DEV_NAMES` and the owner's `active` / `name_id`), `GetFloatingDaggerMinionGlowColor`, `Utils.Turn01ToCyclic010`,
`PingPongFrom01To010`.

**Left unported** (`DRAW_PORTED_EXCEPT[30699] = [933, 1049, 1100]`):
- 933, 1100 (the Zenith and its clone): their `FinalFractalHelper` profile (`trailColor`, `trailWidth`) and the item sheet chosen
  by `ai[1]`; both are first stopped at 28759 by `FinalFractalHelper.Draw`, a vertex-strip trail. (7g.)
- 1049: `DrawProjWithStarryTrail`. (7d6.)
- 601 and 1026: their 7d4 parts are ported, but 601 is still routed by its `GetAlpha` portal colour (`Main.netMode`) and 1026 by
  its 7d5a case (28650, `DrawTrail`).

**Skipped** (not draws of the projectile): the golf balls' aiming block (the owner holding a club, `proj.owner == myPlayer`,
`MouseWorld`, `GolfHelper.ValidateShot`, `DrawPredictionLine`, and the `projectileColor = White` it sets) and the resting
ball's `GolfBallOutline` (`IsPlayerHoldingClub(LocalPlayer)`, `IsGolfShotValid`): the local player's aiming interaction, for
the client's input UI, as `DespawnItemIcon`. Their conditions are taken as false (the probe's owner and local player hold no
club either). 454's last branch ends with `&& 0 == 1` and never draws.

**Draw-time `Main.rand`:** none in the range (916's random is `_tempSeededRandom`, seeded from `timeLeft` per draw: the same on
every client). `VALIDATION_RULES.md` is unchanged.

**Dispatch** (`tools/gen-proj-draw-tables.py`): `DRAW_PORTED_7D4 = {30699, 31718}` joins `DRAW_PORTED` and
`DRAW_PORTED_TERMINAL`; `DRAW_PORTED_EXCEPT[30699] = [933, 1049, 1100]`. The generator now also emits
`ProjectileID.Sets.TrailCacheLength` and `TrailingMode` (`trail_cache_length`, `trailing_mode` in `proj_draw_tables.rs`; parsed
from pristine `ProjectileID.cs`; `trs_present` does not link `terraria_rs`). 83 unported draw cases remain. Every type of the list
is a trail reader in `tools/gen-proj-trail-readers.py`'s output (test `list_types_are_trail_readers`); no generator fix needed.

**Inputs** (`ProjEnv`): `empress_enraged` (`NPC.ShouldEmpressBeEnraged()`) and `world_time` (`Main.time`), read by
`AI_171_GetColor` / `AI_173_GetColor` (873's trail and star, 872's trail). Checker: the probe sets neither clock in the sweep
mode, so their start values (Main.cs 1254, 1256: `dayTime` true, `time` 13500; not a remix world): enraged true, 13500.
**Client** (`trs_client/src/projectiles.rs`): requests `proj_draw_afterimage::textures_of` (`textures_of_d`); `empress_enraged`
is the dump's `Main.dayTime` and `world_time` its `Main.time` (held). `ShouldEmpressBeEnraged` in a remix world reads the static
`NPC.empressRageMode` and the Empress NPC's height; the snapshot has neither the remix flag nor that state, so a remix world
takes the day/night rule (open, data). The generated list has 913 types.

| Check | Result |
|---|---|
| Sweep (`proj-check.sh d4a`, vanilla `p1`/`p2`) | **types 1136; PASS 914** (was 829), DRAW 0, NO_PORT_PATH 222, THROWS 21, UNSTABLE 0 |
| Passing list | grows by 85, loses none (diff with the old `tools/proj-sweep-status.json`): 261, 408, 424, 425, 426, 435, 436, 438, 452, 454, 459, 462, 503, 532, 533, 573, 582, 585, 592, 636, 638, 639, 640, 660, 661, 664, 666, 668, 671, 672, 675, 680, 682, 684, 686, 700, 706, 709, 710, 711, 721, 729, 731, 732, 739-752, 755, 811, 814, 818, 819, 833, 834, 835, 864, 872, 873, 894, 901, 902, 909, 916, 931, 964, 965, 976, 977, 1001, 1037, 1039, 1045, 1055, 1097 (every type with a 7d4 case but 601, 933, 1026, 1049, 1100) |
| Tests | `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 195, 27 and 47 passed (new: `proj_draw_afterimage::tests`) |
| NPC sweep (`V1=j1 V2=j2 check.sh d4a`) | 685 PASS, unchanged |
| Flag-off `world_snapshot` (2145,274 960x540 1 12:00) | `cmp` with `base.png`: identical |
| Generators | `gen-proj-draw-tables.py --check`, `gen-proj-ported-draw.py --check` (913 types), `gen-proj-trail-readers.py --check`, `gen-npc-trail-readers.py --check`: up to date |

No comparer change: every new type passes under the 7d3c rule.

**Limits.** The sweep's four states: `ai[2]` 0 (582/902's `Extra_263` sheet not swept), `ai[0]` 0/1 (533's trail at `ai[0]` 6-8,
818's fade, 1097's `ai[1]` 1 branch not swept), a fresh, inactive owner (931's developer-name colours ported literally but
swept only as the plain hue), enraged true at `Main.time` 13500 (873/872's day colour; the night hue only by unit test), uniform
light (976's per-point light as the uniform value), the golf balls resting in three states and moving in `sa`
(`localAI[1]` 40). No client run (the play test waits for the quiet machine).

## Handoff (after 7d4)

- **Numbers.** Projectile sweep **914 PASS** of 1,136 (status `d4a`, copied to `tools/proj-sweep-status.json`), DRAW 0,
  NO_PORT_PATH 222, THROWS 21, UNSTABLE 0. NPC sweep 685 PASS. Flag-off snapshot identical. Client draw list 913 types.
- **Census after 7d4** (`tools/gen-proj-port-status.py`, the unported cases only, walking terminal cases as the dispatch):
  218 types with a draw case; 4 with only a GetAlpha case (350, 351, 601, 602).

  | Sub-step | First draw case | Any case in it | Cases left (source) |
  |---|---|---|---|
  | 7d3a | 5 | 5 | 4 (32223, 32697 for 460/600, 32928, 32957) |
  | 7d3b | 10 | 10 | 4 (33040 537, 33076 456, 33138 656/657, 33808 for 535/644/764/856/857/908) |
  | 7d3c | 10 | 29 | 9 (34737 466, 34779 580, 34817 445, 34903 for 1093/1112/1118, 35084 1025, 35153 and 35174 966, 35512 bobber, 35621 1101/1102) |
  | 7d4 | 1 (1049) | 3 (933, 1049, 1100) | 1 (30699 for 933/1049/1100) |
  | 7d5a | 163 | 163 | 44 |
  | 7d5b | 16 | 48 | 8 |
  | 7d6 | 13 | 13 | 13 |

- **For 7d5a and later:** 7d5a's cases sit before 30699; types that also have a 7d4 case (933, 1026, 1100) reach
  `proj_draw_afterimage` once their earlier case is ported (1026's 7d4 part is ported; 933/1100 need their
  `FinalFractalHelper` parts and the 28759 strip, 7g). 1049 waits for `DrawProjWithStarryTrail` (7d6). The 221 block
  (30646-30698) is census-grouped under 7d5b.
- **Still open:** from 7d4: 933, 1049, 1100; the golf aiming block and outline (client input UI); `ShouldEmpressBeEnraged` in a
  remix world (the snapshot lacks the remix flag and `NPC.empressRageMode`). Earlier: the 10 types of 7d3c, 537, 456, 656/657,
  535, 644, 764, 856, 857, 908, 602; 460, 600, 632, 642, 651; 350/351, 601, the client's `Main.DiscoR/G/B` clock, the
  `DespawnItemIcon`, `TryPetting` and money-trough interactions.
- **Not done here:** 7d5a (waits for the user), no client run.

## 7d5a status (2026-12-08): the early special branches (Main.cs 28421-29746): 1034 PASS

Started by the user (2026-12-08). The census put 44 source cases and 163 first-blocked types here (28430-29591, the
`DrawProj_*` switch of 28655-28703 excluded: 7d6). The type list of 29591 is in the range (the sub-step table put the
"372/383/396/403/404 group" under 7d5b; its line is 29591, so the census and this sub-step took it).

**Probe** (`DrawRecordProbe.cs`, `ProbeProjSweepAll`): (1) the 18 whips threw `KeyNotFoundException` because the sweep never
built `ContentSamples` (`Projectile.FillWhipControlPoints` reads `ContentSamples.ItemsByType[owner.HeldItem.type]`); the
probe now calls `ContentSamples.Initialize()` as `Main.Initialize` does (Main.cs 6620). New vanilla runs **`w1`/`w2`**:
records and logs identical, THROWS 21 -> 3 (456, 908, 995 as before); the unchanged port (HEAD 5a0483c) on them:
`V1=w1 V2=w2 proj-check.sh w0`: **types 1136; PASS 914**, DRAW 0, NO_PORT_PATH 222, THROWS 3, UNSTABLE 0, the passing list
identical to `tools/proj-sweep-status.json`. (2) The `[draw-state] proj` line now also prints the owner's
`GetArmPosition()` (`ownerArm`, the kites' anchor) and `Main.WindForVisuals` (`wind`); runs **`x1`/`x2`**: identical to each
other, their records byte-identical to `w1`'s (only the log lines gained the two fields). Every check below uses
`V1=x1 V2=x2`. The whips still record nothing: see below.

**Ported** in `trs_present::proj_draw_early` (new module, ~1,500 lines), called first by `proj_draw::draw_env` (before the
generic preamble, where vanilla's early branches sit); it returns or goes on with `polePosX/Y` (`Ctx::pole_pos`), in
vanilla's order and float order:
- 229 (draws nothing), 734 (the void lens, `VoidLensHelper.DrawToDrawData`; `TryInteractingWithVoidLens` is the local
  player's hover: its result is the input `ProjEnv::void_lens`, 0 in the client and the probe, as the money trough's);
- `mountedCenter` with the mount 52 offset; the yoyo string of `aiStyle` 99 (28456) with `Player.ApplyItemPositionOffsetFromMount`
  (Player.cs 52105, from the `ProjOwner` fields: only mount 54 moves the point) and `Main.TryApplyingPlayerStringColor`
  (`WorldGen.paintColor`, dye 27 `Main.DiscoR/G/B`, dye 29 the mouse-text pulse and three `Main.rand` per link);
- `DrawKite` (`aiStyle` 160, Main.cs 37941-38396: the string from `GetArmPosition()`, the tail along `oldPos` / `oldRot` /
  `oldSpriteDirection`, `Main.WindForVisuals` as `ProjEnv::wind_for_visuals`, `netOffset` 0) and `DrawMultisegmentPet`
  (`aiStyle` 174, 37875-37939);
- 1020 `DrawContinuousTrail` (the owner's `cPet`), 1024 and 1026 `DrawTrail` (28391-28419), 1117 (28602), 923, 950, 888
  `DrawTwinsPet`, 874 `DrawMurderAurora`, 871 (the pellet storms, `AI_172_GetPelletStormInfo` inlined, `AI_171_GetColor`);
- the bobber's fishing line (28905, `DrawProj_FishingLine`, Main.cs 36294-36527: its case line is in this range, so it is
  ported here, not in 7d6) and the bobber block of the final branch (35512, in `proj_draw_cases_c`: the caught item
  `Item_<ai[1]>`, its first `IsFood` cell, by `polePosX/Y`);
- the hook, chain and rope draws of the `else if` chain 28909-29746: 32, 73, 186, 74 (`Chain9` with `Chain8`'s size, as
  vanilla), 171, 475, 505/506 (the hanging ropes), 165, 393-395, 230-235 (`GemChain_n`), 753, 865, 935, 256 (back toward the
  owner's centre), 322, 315, 331, 332 (four lit cells), and the type list of 29591 but 383.
Helpers: `Lighting.GetColor(x, y, oldColor)` is `ProjEnv::light_old` (`None`: the tile light times the colour, alpha 255, what
vanilla computes in a world; the checker passes the probe's own: under `Main.gameMenu`, its white states, vanilla returns
`oldColor` unchanged, alpha included); `Lighting.AddLight` inside the draw (332's links, 488's chain) is
`ProjEnv::add_light`: the client collects the calls (`Projs::take_lights`) and `main.rs` hands them to the light engine after
the projectile draw, before the next light frame, as vanilla's next lighting pass takes them (the sweep's recorder does not
see lights; a unit test covers the calls).

**Left unported** (still routed by the dispatch; 13 source cases, 43 types):
- the whips (`aiStyle` 165, 28578; 841, 847-849, 912-915, 952, 1028-1035, 1104): `DrawWhip` and its 16 `DrawWhip_*`
  helpers draw through `spriteBatch.Draw` in methods the probe's recorder does not rewrite (`tools/rewriter`'s
  `IsDrawRecordMethod`: `DrawNPC*`, `DrawProj`, `DrawProjDirect*`, `DrawDust`, `EntitySpriteDraw`, `DrawGore*`); vanilla's
  record holds 0 sprites for 17 of them (1034 only its `Extra_98` stars). Besides, the probe's fresh owner has
  `itemAnimationMax` 0, so `GetWhipSettings`' `timeToFlyOut` is 0 and every control point NaN. (Probe.)
- 917 (`DrawProj_CoolWhipMinion`) and 927 (`DrawProj_PiercingStarlight`): the same recorder gap (`spriteBatch.Draw` in a
  `DrawProj_*` method; vanilla records 0 sprites). (Probe.)
- the vertex-strip trails: 34 (`FlameLashDrawer`), 16 (`MagicMissileDrawer`), the gem staff shots 121-126, 597, 1120
  (`GemStaffShotDrawer`), 106 (`LightDiscDrawer`), 933/1100 (`FinalFractalHelper`), 79 (`RainbowRodDrawer`), 946
  (`EmpressBladeDrawer`, then `DrawProj_EmpressBlade`). (7g.)
- 1091 (28602): `Projectile.GetLightningColor` reads the world's `moreLightningSeed` and `noLightningSeed` (`WorldFile`
  header, version 323), which `trs_world`'s loader does not read. (Data.)
- 383 (29591's list): its draw writes `proj.localAI[1]` and `localAI[2]` (a running average of the velocity, read by the
  next frame's draw): a per-projectile value the client would have to keep across frames. (User decision.)
- 541, 545, 546, 551, 560, 564 (28456, `DRAW_PORTED_EXCEPT`): the port draws their strings as vanilla, but in one sweep
  state each the last link is `(int)num5 == 0` px high; the checker prints the scale as `dst / src` = 0 / 0 (NaN) where
  vanilla's record has `[1, 1]` (proof: `proj 546sl` link 849, `src [0, 0, 12, 0]`, every other field equal; same for 541s0,
  545sl, 551s0, 560s0, 564sm/sa). Not a precision artefact but an unobservable scale; routed until the user decides how the
  checker reports a zero-extent source (the comparer is unchanged). (User decision.)

**Draw-time `Main.rand`:** the string dye 29 (`TryApplyingPlayerStringColor`) draws from `ProjDraw::rand` (the client's
projectile draw stream); `VALIDATION_RULES.md`, the draw-time row, has a 7d5a sentence. No new client clock: dye 27 reads
`Main.DiscoR/G/B` (the world view's `anim.disco`, still held at vanilla's start: the 7d2b open item), dye 29 the 2026-12-08
mouse-text pulse.

**Dispatch** (`tools/gen-proj-draw-tables.py`): `DRAW_PORTED_7D5A` (the 33 lines above, 35512 included);
`DRAW_PORTED_TERMINAL_7D5A` (28430, 28434, 28573, 28584, 28602, 28792, 28825, 28849, 28854, 28859); `DRAW_PORTED_EXCEPT`
gains 29591: [383], 28456: [the six yoyos], 28602: [1091]. New: **`DRAW_CHAINS`** (`(28905, 30154)`): an `else if` chain; a
type that certainly takes a ported member (its condition evaluated with unknown atoms false) skips the chain's later
members (the hooks of `aiStyle` 7 at 29747, the flails 30051, 30154), in the generated `draw_case` (a `chain_28905` flag) and
in the census (`reachable_draw_cases`); `check_chains` verifies the members are `else if` lines. 51 unported draw cases
remain. **Generated code fix on the way:** an `EXCEPT` type inside a chain member is negated as `!(t == 383)`.

**Client** (`trs_client/src/projectiles.rs`): requests `proj_draw_early::textures_of` (`textures_of_e`), `Images/FishingLine`
for yoyos and bobbers, `Images/Item_<ai[1]>` for a bobber at `ai[0]` 1; `add_light` collected per frame, `light_old` `None`
(the light map), `wind_for_visuals` the world view's wind, `void_lens` 0. `main.rs` forwards the lights to the engine. The
generated list has 1033 types.

| Check | Result |
|---|---|
| Sweep (`V1=x1 V2=x2 proj-check.sh e5`) | **types 1136; PASS 1034** (was 914), DRAW 0, NO_PORT_PATH 102, THROWS 3, UNSTABLE 0 |
| Batches | chains `e1` 955; strings, fishing line, bobbers `e3` 996; kites, pets `e4` 1023; the rest `e5` 1034; each grows the list and loses none |
| Passing list | grows by 120, loses none: 32, 73, 74, 165, 171, 186, 229, 230-235, 256, 315, 322, 331, 332, 360-366, 372, 381, 382, 393-396, 403, 404, 446, 475, 486-489, 505, 506, 534, 542-544, 547-550, 552-559, 561-563, 603, 646-649, 652, 734, 753, 760, 766-771, 775, 822-824, 826-830, 838-840, 843-846, 850, 852, 853, 865, 871, 874, 883, 887, 888, 893, 923, 935, 950, 986-993, 999, 1020, 1024, 1026, 1058, 1079, 1117 |
| Tests | `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 200, 27 and 47 passed (new: `proj_draw_early::tests` hook chains, chain lights, string colour and mount offset, kites/pets/whips, singles and routes) |
| NPC sweep (`V1=j1 V2=j2 check.sh e5`) | 685 PASS, unchanged |
| Flag-off `world_snapshot` (2145,274 960x540 1 12:00) | `cmp` with `base.png`: identical |
| Generators | `gen-proj-draw-tables.py --check`, `gen-proj-ported-draw.py --check` (1033 types), `gen-proj-trail-readers.py --check`, `gen-npc-trail-readers.py --check`: up to date |

**Limits.** The sweep's four states: a fresh owner at the origin (no mount: `ApplyItemPositionOffsetFromMount` and the mount 52
offset swept only as no-ops; `holdStyle` 0, so the fishing line itself (28905) is not drawn in the sweep, only the bobber block
with `polePosX/Y` 0: the line is ported literally and shares the yoyo string's loop; no string dye; `cPet` 0), `ai[0]` 0/1
(393-395 draw their chain only at `ai[0]` 5; 1020's continuous trail at the probe's straight `oldPos`), uniform light (the
chains' per-tile light compared as the uniform value), wind 0, `timeForVisualEffects` 1234. No client run (the play test
waits for the quiet machine).

## Handoff (after 7d5a)

- **Numbers.** Projectile sweep **1034 PASS** of 1,136 (status `e5`, vanilla `x1`/`x2`, copied to
  `tools/proj-sweep-status.json`), DRAW 0, NO_PORT_PATH 102, THROWS 3, UNSTABLE 0. NPC sweep 685 PASS. Flag-off snapshot
  identical. Client draw list 1033 types. **Use `V1=x1 V2=x2 reports/tmp-7c/bin/proj-check.sh <label>`** from now on (the
  probe changed; `p1`/`p2` lack the whips' samples and the `ownerArm`/`wind` fields).
- **Census after 7d5a** (`tools/gen-proj-port-status.py reports/tmp-7c/probe-sweep/proj-sweep-x1.log --status
  tools/proj-sweep-status.json`, the unported cases only, walking terminal cases and the `else if` chain as the dispatch):
  98 types with a draw case; 4 with only a GetAlpha case (350, 351, 601, 602).

  | Sub-step | First draw case | Any case in it | Cases left (source) |
  |---|---|---|---|
  | 7d3a | 5 | 5 | 4 (32223, 32697 for 460/600, 32928, 32957) |
  | 7d3b | 10 | 10 | 4 (33040 537, 33076 456, 33138 656/657, 33808 for 535/644/764/856/857/908) |
  | 7d3c | 10 | 10 | 8 (34737 466, 34779 580, 34817 445, 34903 for 1093/1112/1118, 35084 1025, 35153 and 35174 966, 35621 1101/1102) |
  | 7d4 | 1 (1049) | 3 (933, 1049, 1100) | 1 (30699 for 933/1049/1100) |
  | 7d5a | 43 | 43 | 13 (28456 for 6 yoyos, 28578 whips, 28602 for 1091, 28705, 28709, 28713, 28755, 28759, 28763, 28767, 28782, 28787, 29591 for 383) |
  | 7d5b | 16 | 16 | 8 |
  | 7d6 | 13 | 13 | 13 |

  7d5b's 16: 13, 23, 25, 26, 35, 63, 154, 221, 247, 262, 271, 273, 481, 757, 947, 948 (the plain `aiStyle` 7 hooks at 29747,
  262, 273, 481, 271, the flails 30051, 30154, 221 at 30646); the 24 hook types that also had a 29747 case are drawn by their
  ported chain member.
- **Questions for the user (open):** (1) the checker's scale for a zero-height source (the six yoyos); (2) 383's draw-side
  `localAI[1]`/`localAI[2]` (a client-kept per-projectile value); (3) extend `tools/rewriter`'s draw-record method set to
  `DrawWhip*`, `DrawProj_*` (whips, 917, 927; also 7d6's swings if they draw through `spriteBatch.Draw`) and give the probe a
  state with a holding owner (`itemAnimationMax` > 0), or leave the whips unchecked; (4) whether `trs_world` should read the
  lightning seed flags (1091).
- **Still open:** the 43 types above; earlier: the 10 of 7d3c, 537, 456, 656/657, 535, 644, 764, 856, 857, 908, 602; 460,
  600, 632, 642, 651; 933, 1049, 1100; 350/351, 601, the client's `Main.DiscoR/G/B` clock (now also the string dye 27), the
  `DespawnItemIcon`, `TryPetting`, money-trough, void-lens and golf interactions.
- **Not done here:** 7d5b (waits for the user), no client run.

## 7d5a follow-up status (2026-12-08): the user's four decisions: 1062 PASS

The user answered the four questions of "Handoff (after 7d5a)" on 2026-12-08:
1. **Zero-size source rectangles: "Ignore scale there".** `tools/proj-sweep-compare.py` skips the `scale` field of a draw
   whose vanilla source rectangle has zero width or zero height (`zero_extent`); the source rectangle and every other field
   are still compared (`VALIDATION_RULES.md`, "What is not compared"). The NPC comparer (`tools/npc-draw-compare.py`,
   `npc-sweep-compare.py`) is unchanged: the NPC sweep never met a zero-extent source. **Proof:** the new comparer on the old
   port output `proj-port-e5.jsonl` (x1/x2) gives a status file byte-identical to `proj-status-e5.json` (the six yoyos were
   routed there); with the six unrouted (`f1`), the old comparer gives 1034 PASS + 6 DRAW (541, 545, 546, 551, 560, 564:
   draw mismatches 1, 1, 1, 1, 1, 2) and the new one 1040 PASS; old vs new on `f1` differ in exactly those six types
   (DRAW -> PASS), `e5` vs `f1` in exactly those six (NO_PORT_PATH -> PASS). `DRAW_PORTED_EXCEPT` loses 28456.
2. **383: "Yes, keep a copy".** `ProjEnv::draw_local_ai` (`Option<&Cell<[f32; 2]>>`): 383's chain (Main.cs 29678-29717)
   reads the copy, updates it as vanilla (`ai[0]` 0: `(0 - v + l) / 2`; else `(v + 4l) / 5`), writes it back and bends the
   links toward it. The client (`Projs::draw_local_ai`) keeps one per slot with its type, seeded from the snapshot row's
   `localAI[1..2]` when the slot's projectile appears (a new slot or another type), as the NPC layer's frame state; the
   sweep passes `None` (each state starts from the probe's row). The simulation never writes these (only the draw does).
   One guard: a zero copy makes vanilla's link loop step by NaN forever; the port stops there. `VALIDATION_RULES.md`: a row in
   the game-design decisions. Unit test `anchor_383_keeps_its_draw_local_ai`. 383 PASS (4 states, 1,098-2,908 links each).
3. **Whips, 917, 927: "Yes, extend the probe".**
   - **Recorder.** `tools/rewriter` `IsDrawRecordMethod` adds `DrawWhip`, `DrawWhip_*` (the 16 helpers DrawWhip calls,
     Main.cs 36996-37855) and the two `DrawProj_*` methods `DrawProjDirect` calls for them, `DrawProj_PiercingStarlight` (927)
     and `DrawProj_CoolWhipMinion` (917); no other `DrawProj_*` (they would add sprites to already-passing types). Dry run on
     `build-host/refs.rsp`: 26 edits, 0 manual; applied to `host/` (gitignored); a second run: 0 edits. `build-host.sh`,
     `build-draw-probe.sh`, `build-server.sh`: errors 0.
   - **Probe.** `DrawRecordProbe.cs`: every `[draw-state] proj` line prints the owner's held type, its sample's
     `useAnimation`, `itemAnimation`, `itemAnimationMax`, `whipRangeMultiplier`, `miscCounter`; the 18 whips get two more
     states with a fresh `Player` holding the whip (the first item whose sample shoots the type; `itemAnimationMax` = its
     `useAnimation`, `itemAnimation` half, `whipRangeMultiplier` 1, `miscCounter` 123): `sw` (`ai` 20, 0.8, 0; facing 1)
     and `sx` (`ai` 45, -0.6, 0; facing -1: the late swing, `num6 > 0`), velocity (4, -1), white light, `localAI[1]` 2.
     **New vanilla runs `y1`/`y2`**: logs and records identical; 4,580 states (1,136 x 4 + 18 x 2), THROWS as before (456,
     908, 995). Against `x1`: records identical (ignoring `seq`) except the 116 marks of the 20 target types (841, 847-849,
     912-915, 917, 927, 952, 1028-1035, 1104). **Re-baseline:** the unchanged port (HEAD 07e0cee) on `y1`/`y2`:
     `V1=y1 V2=y2 proj-check.sh fu4`: **1042 PASS**, status identical to `fu3` on x1/x2 (1034 before this follow-up plus the
     8 types of decisions 1, 2 and 4).
   - **Snapshot version 11.** `PlayerSnap::misc_counter` (`miscCounter`, read by `DrawWhip_RainbowWhip` as
     `miscCounterNormalized`); C# `NativePlayerSnap.MiscCounter`, `SimHost.SnapVersion` 11. Every other owner field the whips
     read was already in v10 (7d2 packed `itemAnimationMax`, the sample's `useAnimation`, `whipRangeMultiplier`,
     `GetArmPosition()`). Sweep on an oracle copy (slot 1, `NPC_LIVE=1 PROJECTILE_LIVE=1 SIM_LIVE=1 SIM_EFFECTS=1
     SIM_SNAPSHOT_SWEEP=1 PROJECTILE_AI_CENSUS=1`, The_Dope_Base, 600 ticks, `reports/run-server-135131.log`, `[run-config]
     build=129a3188b4bb ... slot=1 NPC_LIVE=1 PROJECTILE_LIVE=1 SIM_LIVE=1 SIM_EFFECTS=1`): `layout ok: ... player=145/145
     version=11`; `snapshot sweep: ticks 718, rows 34594, trail rows 2117 (projectile 2117), trail points 38980, player rows
     599, mismatches 0`; `unhandled=0` (the `[PROJECTILE] MISMATCH tick -1 Kill type=1080` line is the known pre-existing one).
   - **Port** (`trs_present::proj_draw_whips`, new): `GetWhipSettings`, `FillWhipControlPoints`, `DrawWhip` (the string and
     its colours) and its helpers (`SlimeWhip`, `GenericWhip`, `FlowerWhip`, `Constellation` with `DrawPrettyStarSparkle`,
     `MoonLordWhip`, `MeteorWhip`, `EelWhip` with `Glow_358`, `BoneWhip`, `CoolWhip`/`FireWhip` through `GetAlpha`,
     `RainbowWhip`, `ThornWhip`, `WhipSword`, `WhipMace`, `WhipScythe`, `WhipBland`), 917 and 927 (`_drawRand` seeded with
     `(int)localAI[0]` per draw, as vanilla: deterministic, no stream of the client's). Called from `proj_draw_early` at
     28578, 28782, 28787 (terminal). `ProjOwner::misc_counter`; `ProjOwner::default().held_use_animation` is 100 (a fresh
     Player's empty hand: `ContentSamples.ItemsByType[0].useAnimation`, as the probe prints). The fresh-owner states (s0-sa)
     draw NaN control points on both sides and match. All 20 PASS.
4. **1091: "Yes, read them".** `trs_world::wld` reads the rest of `LoadWorldFlags` after `rockLayer` for version 323+
   (WorldFile.cs 2099-2541 with `BannerSystem.Load`, `DD2Event.Load`, `TreeTopsInfo.Load` (at most 13 read),
   `ExtraSpawnPointManager.Read`, the manifest string) and checks the header ends at section 1, as `LoadWorld_Version2`;
   `World::more_lightning_seed` / `no_lightning_seed`. Both saves' copies (version >= 323) parse to the header's end (test
   `saves_parse_to_the_end_of_the_header`); a built v326 header for each flag pair, a one-byte-long header (corrupt) and a
   v322 file (flags false) are tested. The client passes them as `ProjEnv::more_lightning_seed` / `no_lightning_seed`;
   `GetLightningColor` is ported in full (1117, 1122, 1091 green with both flags). 1091 PASS (the probe's world has neither
   flag: the green branch is covered by a unit test).

| Check | Result |
|---|---|
| Sweep | `V1=x1 V2=x2`: `f1` 1040 (decision 1), `fu2` 1041 (1091), `fu3` 1042 (383); `V1=y1 V2=y2`: `fu4` 1042 (re-baseline), **`fu5`: types 1136; PASS 1062, DRAW 0, NO_PORT_PATH 74, THROWS 3, UNSTABLE 0**; the passing list only grows |
| Passing list | grows by 28: 383, 541, 545, 546, 551, 560, 564, 841, 847, 848, 849, 912, 913, 914, 915, 917, 927, 952, 1028-1035, 1091, 1104 |
| Tests | `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 204, 27 and 49 passed; `-p terraria_rs`: 1539 passed |
| NPC sweep (`V1=j1 V2=j2 check.sh fu5`) | 685 PASS, unchanged |
| Flag-off `world_snapshot` (2145,274 960x540 1 12:00) | `cmp` with `base.png`: identical (fu1, fu2, fu3, fu5) |
| Generators | `gen-proj-draw-tables.py --check` (45 unported draw cases), `gen-proj-ported-draw.py --check` (1061 types), `gen-proj-trail-readers.py --check`, `gen-npc-trail-readers.py --check`: up to date |
| Builds | rewriter, `build-host.sh`, `build-draw-probe.sh`, `build-server.sh`: errors 0 |

**Limits.** The whip states have one holding owner per whip at two swing points; the owner is a fresh Player at the origin
(no mount, uniform light), so per-tile light along the whip and `Lighting.GetColor(point, color)` in a world are compared
as the uniform value. 1035's `ai[2] >= 10` branch (the extra whips) and 927's display-doll branch are ported but not swept.
No client run (the play test waits for the quiet machine). Note: the NPC check label `f1` reused an old scratch label
(`compare-f1.txt` of 2026-12-07 overwritten; scratch only).

## Handoff (after the 7d5a follow-up)

- **Numbers.** Projectile sweep **1062 PASS** of 1,136 (status `fu5`, vanilla **`y1`/`y2`**, copied to
  `tools/proj-sweep-status.json`), DRAW 0, NO_PORT_PATH 74, THROWS 3, UNSTABLE 0. NPC sweep 685 PASS. Flag-off snapshot
  identical. Client draw list 1061 types. Snapshot **version 11**. **Use `V1=y1 V2=y2 reports/tmp-7c/bin/proj-check.sh
  <label>`** from now on (`x1`/`x2` lack the whip states and the owner's whip fields).
- **Census** (`tools/gen-proj-port-status.py reports/tmp-7c/probe-sweep/proj-sweep-y1.log --status tools/proj-sweep-status.json`):
  1062 generic types (all PASS), 4 with only a GetAlpha case (350, 351, 601, 602), 70 with a draw case; 45 unported draw
  cases.

  | Sub-step | First draw case | Any case in it | Cases left (source) |
  |---|---|---|---|
  | 7d3a | 5 | 5 | 4 |
  | 7d3b | 10 | 10 | 4 |
  | 7d3c | 10 | 10 | 8 |
  | 7d4 | 1 (1049) | 3 | 1 |
  | 7d5a | 15 | 15 | 7: the vertex-strip trails 28705, 28709, 28713, 28755, 28759, 28763, 28767 (34, 16, 121-126, 597, 1120, 106, 933/1100, 79, 946: 7g) |
  | 7d5b | 16 | 16 | 8 |
  | 7d6 | 13 | 13 | 13 |
- **Decisions recorded:** the four of 2026-12-08 above; `VALIDATION_RULES.md`: the 383 copy (game-design decisions) and
  the zero-extent scale ("What is not compared").
- **Still open:** the vertex strips (7g); 7d5b's 16 types; 7d6's 13; earlier: the 10 of 7d3c, 537, 456, 656/657, 535, 644,
  764, 856, 857, 908; 460, 600, 632, 642, 651; 1049; 350/351, 601, 602; the client's `Main.DiscoR/G/B` clock; the
  `DespawnItemIcon`, `TryPetting`, money-trough, void-lens and golf interactions.
- **Not done here:** 7d5b (waits for the user), no client run.

## 7d5b status (2026-12-08): the early special branches, part 2 (Main.cs 29747-30698): 1077 PASS

Started by the user (2026-12-08). The census put 8 source cases and 16 first-blocked types here: 29747 (the plain `aiStyle` 7
hook, type 13), 29778 (262), 29825 (273), 29885 (481), 30004 (271), 30051 (`aiStyle` 13: 23, and 262/271/273/481 after their own
case), 30154 (`aiStyle` 15: the flails 25, 26, 35, 63, 154, 247, 757, 947, 948, through `DrawProj_FlailChains`) and 30646 (221).
The 372/383/396/403/404 group (29591) was 7d5a's.

**Recorder (probe tooling, the same kind of change as 7d5a follow-up decision 3).** `DrawProj_FlailChains` (Main.cs 36072-36161,
called at 30156) draws through `spriteBatch.Draw`, which the probe's recorder did not rewrite (vanilla's record held 1 mark
line and no sprites for the flails). `tools/rewriter` `IsDrawRecordMethod` adds `DrawProj_FlailChains` (not `_Old`, never called);
dry run on `build-host/refs.rsp`: 1 edit, 0 manual; applied to `host/` (gitignored); a second run: 0 edits; `build-host.sh`,
`build-draw-probe.sh`: errors 0. New vanilla runs **`z1`/`z2`**: logs and records identical (`cmp`); `[sweep] proj types 1136
setup-throws 0 draw-throws 11` as `y1`; the old exe is kept as `Terraria.exe.pre7d5b` in the run folder.
**Re-baseline:** the unchanged port (HEAD bca5f91) on `y1`/`y2` was 1062 PASS; on `z1`/`z2` the flails now have their chains in the
record (948 s0: 1,034 sprites, 25: 837, 757: 693).

**Ported** (`trs_present::proj_draw_early`, in vanilla's order and float order; the chain members are in `chain()`):
- 29747: the plain hook (`Chain` every 12 px while >= 25 px from the owner, `hook_links`);
- 29778 / 30004: 262 and 271 (`Chain22`, `Chain18`; the start point 4 px behind or ahead of the centre along the velocity, `links_from`);
- 29825: 273 (`Chain23`; with `flag` = display doll the target is `GetArmPosition()` and the loop stops at 10 px);
- 29885: 481 (`Chain40`, 0.85 scale and spacing, the links bend with the owner's velocity: `ProjOwner::velocity`; `flag` caps it at 3 links);
- 30154: `DrawProj_FlailChains` with `Chain3` (default), `Chain2`, `Chain6`, `Chain7`, `Chain13`, `Chain19`, `Extra_99` (757: six
  frames, spacing height - 2), `Chain41`, and 948's three stages (`Chain43` white, `Chain42` lit to >= 140, `Chain41`); `MoveTowards`
  and `SafeNormalize` (zero or NaN gives zero) as `Utils.cs`; the chain runs from the centre toward the arm;
- 30646 (`proj_draw.rs`, after the `PhoenixQuivered` sparkle, before the 7d4 group): 221's nine fading copies of the body (`trail_221`).
The generic preamble already had the offsets of 25/26/35/63/154/947/948 (30342-30350).

**Left unported (1 source case, 1 type):** 30051 (`aiStyle` 13) for **23**: its draw writes `proj.localAI[1]` and `localAI[2]` (a
running average of the velocity, `(0 - v + l) / 2` at `ai[0]` 0 else `(v + 4l) / 5`, read by the next frame's draw), a
client-kept per-projectile value like 383's. The 7d5a follow-up decision covered 383 only, so this is the user's decision
(question 1 of the Handoff). 262, 271, 273 and 481 take their own cases first, so they never reach 30051.

**Draw-time `Main.rand`:** none in the range (grep); `VALIDATION_RULES.md`, the draw-time row, has a 7d5b sentence saying so.
No new client clock or local-player value: the owner's `GetArmPosition()`, `velocity` and the display-doll flag are in the snapshot
since v10.

**Dispatch** (`tools/gen-proj-draw-tables.py`): `DRAW_PORTED_7D5B` = {29747, 29778, 29825, 29885, 30004, 30154, 30646}; none is
terminal (the chain's skip logic covers 30051 for 262/271/273/481; 30646 continues to the 7d4 group and the body). The generated
`draw_case` gets `#[allow(unused_assignments)]` (the chain flag of its last member is not read). 38 unported draw cases remain.
**Client:** `textures_of_e` requests the new sheets; the generated list has 1076 types.

| Check | Result |
|---|---|
| Sweep (`V1=z1 V2=z2 proj-check.sh g5a`) | **types 1136; PASS 1077** (was 1062 on y1/y2), DRAW 0, NO_PORT_PATH 59, THROWS 3, UNSTABLE 0 |
| Passing list | grows by 15, loses none: 13, 25, 26, 35, 63, 154, 221, 247, 262, 271, 273, 481, 757, 947, 948 |
| Tests | `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 205, 27 and 49 passed (new: `seven_d5b_cases`) |
| NPC sweep (`V1=j1 V2=j2 check.sh g5a`) | 685 PASS, unchanged |
| Flag-off `world_snapshot` (2145,274 960x540 1 12:00) | `cmp` with `base.png`: identical |
| Generators | `gen-proj-draw-tables.py --check`, `gen-proj-ported-draw.py --check` (1076 types), `gen-proj-trail-readers.py --check`, `gen-npc-trail-readers.py --check`: up to date |

**Limits.** The sweep's four states per type; the flails' arm is the probe's fresh owner's `GetArmPosition()`, uniform light, so
the chain's per-tile light and 948's `Chain42` brightening are compared as the uniform value (the 140 floor has a unit test).
481's velocity bend (`player.velocity` nonzero) and the display-doll branches of 273 and 481 are ported but not swept (the probe's
owner stands still, not a doll). No client run.

## Handoff (after 7d5b)

- **Numbers.** Projectile sweep **1077 PASS** of 1,136 (status `g5a`, vanilla **`z1`/`z2`**, copied to `tools/proj-sweep-status.json`),
  DRAW 0, NO_PORT_PATH 59, THROWS 3, UNSTABLE 0. NPC sweep 685 PASS. Flag-off snapshot identical. Client draw list 1076 types.
  **Use `V1=z1 V2=z2 reports/tmp-7c/bin/proj-check.sh <label>`** from now on (`y1`/`y2` lack the flail chains' sprites).
- **Census** (`tools/gen-proj-port-status.py reports/tmp-7c/probe-sweep/proj-sweep-z1.log --status tools/proj-sweep-status.json`):
  1077 generic types (all PASS), 4 with only a GetAlpha case (350, 351, 601, 602), 55 with a draw case; 38 unported draw cases.

  | Sub-step | First draw case | Any case in it | Cases left (source) |
  |---|---|---|---|
  | 7d3a | 5 | 5 | 4 (32223, 32697 for 460/600, 32928, 32957) |
  | 7d3b | 10 | 10 | 4 (33040 537, 33076 456, 33138 656/657, 33808 for 535/644/764/856/857/908) |
  | 7d3c | 10 | 10 | 8 (34737 466, 34779 580, 34817 445, 34903 for 1093/1112/1118, 35084 1025, 35153 and 35174 966, 35621 1101/1102) |
  | 7d4 | 1 (1049) | 3 (933, 1049, 1100) | 1 (30699) |
  | 7d5a | 15 | 15 | 7: the vertex-strip trails 28705-28767 (34, 16, 121-126, 597, 1120, 106, 933/1100, 79, 946: 7g) |
  | 7d5b | 1 (23) | 1 | 1 (30051) |
  | 7d6 | 13 | 13 | 13 |
  7d6's 13 types: 919, 932, 972-974, 982-985, 995, 997, 1043, 1126. `DrawProj_FlailChains` was ported here, so 7d6 has no flail
  chains left (`_Old` is never called).
- **Questions for the user (open):** (1) 23's draw-side `localAI[1]`/`localAI[2]` (a client-kept per-projectile value, as 383's;
  the `ProjEnv::draw_local_ai` copy would do it: one more type in `writes_draw_local_ai`); (2) the recorder now also rewrites
  `DrawProj_FlailChains`: 7d6's `DrawProj_*` methods will need the same (the swords, spears, fishing line ... if they draw
  through `spriteBatch.Draw`), each a new vanilla pair; say if you want one change for all of 7d6 at once.
- **Still open:** the vertex strips (7g); 23; 7d6's 13; earlier: the 10 of 7d3c, 537, 456, 656/657, 535, 644, 764, 856, 857,
  908; 460, 600, 632, 642, 651; 1049; 350/351, 601, 602; the client's `Main.DiscoR/G/B` clock; the `DespawnItemIcon`,
  `TryPetting`, money-trough, void-lens and golf interactions.
- **Not done here:** 7d6 (waits for the user), no client run.

## 7d6 status (2026-12-08): the `DrawProj_*` swings, the fairy queen weapons, `DrawProjWithStarryTrail`: 1092 PASS

Started by the user's go (2026-12-08). The census put 13 first-case types here (919, 932, 972-974, 982-985, 995, 997, 1043,
1126) and 1049 (`DrawProjWithStarryTrail`, from 7d4); `DrawProj_PiercingStarlight` (927) and `DrawProj_FlailChains` were
done earlier.

**Recorder (probe tooling, decided with the user for all of 7d6 at once).** `tools/rewriter` `IsDrawRecordMethod` adds the
14 `DrawProj_*` methods of 7d6 and `DrawProjWithStarryTrail` (they draw through `spriteBatch.Draw` and `EntitySpriteDraw`).
Dry run: 82 edits, 0 manual; applied to `host/` (gitignored); a second run: 0 edits. `build.sh` (rewriter), `build-host.sh`
and `build-draw-probe.sh`: 0 errors. New vanilla runs **`a1x`/`a2x`** (the old exe kept as `Terraria.exe.pre7d6` in the run
folder): the records are identical (`cmp`), `[sweep] proj types 1136 setup-throws 0 draw-throws 11`, 4580 draw states.
**Re-baseline:** the unchanged port (HEAD 4f460df) on `a1x`/`a2x` gives **1077 PASS**, the same as on `z1`/`z2`.

**Ported** (`trs_present::proj_draw_methods`, vanilla's order and float order):
- the swings: `nights_edge` 972, `true_nights_edge` 973 (the trail copies from `oldPos`/`oldRot`), `excalibur` 982,
  `horsemans` 997 (both `plain_blade`), `true_excalibur` 983, `terra_blade2` 984, `terra_blade2_shot` 985, `dead_cells` 1043,
  `claymore` 1126 (`localAI[2]`), dispatched by `sword`; dispatch in `proj_draw_early` (the `switch` of 28655-28698);
- `fairy_queen_lance` 919 (`AI_171_GetColor`, 3600-wide bar and the chain of copies) and `fairy_queen_shot` 932; dispatched there;
- `empress_blade` (`DrawProj_EmpressBlade`, the hue of 946's `num22`): ported and unit-untested, **not dispatched** (946 draws
  its vertex strip first, `EmpressBladeDrawer`, 7g; `PrepareDrawnProjectileDrawing` is not ported: its state is the 7g dye);
- `starry_trail` (`DrawProjWithStarryTrail`): dispatched for 1049 (`proj_draw_afterimage::draw_list`, the chain's `else if`
  before the body) and for 764/856 (`proj_draw_cases_b::case_33808`), and 857 with its own state (`color106`, the
  `Frame(15, 1, frame)` origin) and its `DrawPrettyStarSparkle` (34049). 764, 856 and 857 leave the 33808 exception list.

**Not ported (2 first-case types, with reasons):**
- **974** (`DrawProj_LightsBane`, Main.cs 27949-27990): its draws use the multiply blend (`BlendState` with `ReverseSubtract`,
  source alpha, destination one). `trs_render::Blend` has only `Alpha` and `Additive`, and the sweep's comparer does not see
  the blend, so drawing it with another blend would look wrong and still PASS. Needs a subtractive blend in `trs_render` and a
  pipeline in `trs_render_vk`: a renderer change, a **question for the user** (question 1 below).
- **995** (`_stardewAnimation.Draw`, Main.cs 28693): `GameContent/Animations/StardewValleyAnimation` runs its first segment
  through `UseShaderEffect(MaskedFadeEffect)` (`Segments.cs` 305, shader key `MaskedFade`): a shader pass, 7g.
- 946's `DrawProj_EmpressBlade` (above): the vertex strip (7g).

**Draw-time `Main.rand`:** none in the 7d6 ranges (grep over 27949-28379, 36664-36767, 38398-38507); the `VALIDATION_RULES.md`
draw-time row has a 7d6 sentence saying so. **No new client clock or local-player value:** `GlobalTimeWrappedHourly`
(`global_time`), `timeForVisualEffects` (`ProjEnv`, already there), the owner's position, size and `GetFirstFractalColor` (from
`ai[1]`) are read; `localAI[1]` of 856/857 from the snapshot row.

**Dispatch and client:** `tools/gen-proj-draw-tables.py` (`DRAW_PORTED_7D6`, 11 switch lines 28660-28697 as terminal; 1049 and
764/856/857 out of `DRAW_PORTED_EXCEPT`; 27 unported draw cases left); `trs_present::proj_draw_methods::textures_of` added in
`trs_client/src/projectiles.rs`; `proj_ported_draw.rs` regenerated (1091 types). `IsDrawRecordMethod` change in
`tools/rewriter/Rewriter.cs` (the recorder, above).

| Check | Result |
|---|---|
| Sweep (`V1=a1x V2=a2x proj-check.sh a1p`) | **types 1136; PASS 1092** (was 1077 on z1/z2; the unchanged port on a1x/a2x was 1077), DRAW 0, NO_PORT_PATH 44, THROWS 3, UNSTABLE 0 |
| Passing list | grows by 15, loses none: 764, 856, 857, 919, 932, 972, 973, 982, 983, 984, 985, 997, 1043, 1049, 1126 |
| Tests | `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 27, 206 and 49 passed (the `final_branch_cases_part_2` test now lists 535, 644, 908 as the 33808 exceptions) |
| NPC sweep (`V1=j1 V2=j2 check.sh a1p`) | 685 PASS, unchanged |
| Flag-off `world_snapshot` (2145,274 960x540 1 12:00) | `cmp` with `base.png`: identical |
| Generators | `gen-proj-draw-tables.py --check`, `gen-proj-ported-draw.py --check` (1091 types), `gen-proj-trail-readers.py --check`, `gen-npc-trail-readers.py --check`: up to date |
| Census (`gen-proj-port-status.py a1x.log --status tools/proj-sweep-status.json`) | generic 1092 (all PASS); 4 with only a GetAlpha case; 40 with a draw case; 27 draw cases in the source; first draw case 7d6 2 (974, 995) |

**Limits.** The sweep's four states per type; the blend of 974 is not compared (no 974 here). `empress_blade` has no check (no
dispatch). The starry trail's item draw (`Images/Item_75`) and the Extra_91 glow are in the sweep's states. No client run (the
play test waits for the quiet machine).

## Handoff (after 7d6)

- **Numbers.** Projectile sweep **1092 PASS** of 1,136 (status `a1p`, vanilla **`a1x`/`a2x`**, copied to
  `tools/proj-sweep-status.json`), DRAW 0, NO_PORT_PATH 44, THROWS 3, UNSTABLE 0. NPC sweep 685 PASS. Flag-off snapshot identical.
  Client draw list 1091 types. **Use `V1=a1x V2=a2x reports/tmp-7c/bin/proj-check.sh <label>`** from now on (`z1`/`z2` lack the
  `DrawProj_*` method sprites).
- **The 44 unported types** (the route in brackets): 16, 34, 79, 106, 121-126, 597, 1120 (vertex strips, 7g); 933, 1100 (`FinalFractalHelper`,
  7g); 946 (`EmpressBlade`'s strip, 7g); 974 (LightsBane, the blend: question 1); 995 (the stardew animation's shader: 7g);
  23 (30051: question 2); 350, 351 (GetAlpha: `WorldGen.SolidTile`), 601, 602 (GetAlpha: `PortalHelper.GetPortalColor`); 445, 466,
  580, 966, 1025, 1093, 1112, 1118, 1101, 1102, 632, 642, 651, 460, 600, 537, 456, 656, 657, 535, 644, 908 (the owner's and
  world's state and the `Utils.DrawLaser` and render-target draws, as in the 7d3-7d5 handoffs).
- **Questions for the user (open):**
  1. **974 `DrawProj_LightsBane`:** its multiply draws need a subtractive blend (`ReverseSubtract`, source alpha) that
     `trs_render::Blend` lacks. Add it to `trs_render` (`Blend`) and `trs_render_vk` (a pipeline), or leave 974 out for now?
  2. **23's draw-side `localAI[1]`/`localAI[2]`** (a client-kept per-projectile value, as 383's; still open from 7d5b).
  3. **995** waits for 7g (the `MaskedFade` shader); no question unless you want its animation system ported before the shader.
- **Next.** 7d7 (close-out) is not started: the user says when.
- **Not done here:** no client run; `empress_blade` is not dispatched; `PrepareDrawnProjectileDrawing` is not ported (7g).

## 7d7 status (2026-12-08): the close-out of 7d: 1092 PASS, the blend gap checked, the 44 leftovers listed

No code changed. The checks below ran on HEAD 2de759e.

**The blend gap (projectile comparer).** The draw record does not carry the blend. A `DRAW_RECORD` row has the fields `seq`,
`caller`, `shape`, `tex`, `tex_size`, `src`, `dst`, `rot`, `origin`, `scale`, `color`, `fx`, `depth` (all 353,526 rows of
`proj-record-a1x.jsonl`). The recorder (`tools/rewriter`, `IsDrawRecordMethod` and `DrawRecordOverloads`) rewrites the
`SpriteBatch.Draw` calls only; the `Begin` that sets the blend is not hooked, so a draw cannot know its blend. Per the 7d7
rule (the record lacks it) the probe and `tools/proj-sweep-compare.py` are **not changed**; the checker prints no blend.
Counts: `V1=a1x V2=a2x proj-check.sh a7d7`: types 1136, **PASS 1092** (the same before and after: nothing changed), DRAW 0,
NO_PORT_PATH 44, THROWS 3, UNSTABLE 0. Nothing newly fails.

What the pristine source says (the closest thing to a blend record, grep over `pristine/Terraria`): `BlendState.AlphaBlend`
in 120 places; `BlendState.Additive` in 2 and the multiply (`_multiplyBlendState`, `ReverseSubtract`) in 1, all three in
`Main.DrawProj_LightsBane` (Main.cs 27949-27990, type 974). `DrawProjectiles` begins with `AlphaBlend` (Main.cs 22418), and
no `Begin`/`End` occurs in the projectile draw range (28421-38507). So every projectile draw except 974's is alpha in
vanilla; the port's `trs_present::proj_draw::sprite` sets `Blend::Alpha` for every sprite, and no port path sets `Additive`.
The gap is therefore latent: it can change a PASS only if a PASS type were drawn additively in vanilla, which the source
rules out. It becomes live for 974 (NO_PORT_PATH, the user's question 1) and for any later additive draw (7g's glows).

**What adding it would take (for 7g1, not done here).** (1) `tools/rewriter`: hook the `SpriteBatch.Begin`/`End` calls of
the draw methods (`Main.cs` projectile and NPC ranges) so the recorder knows the active blend; `Draw` alone cannot, because
the deferred batch sets the device state only at `End`. (2) The recorder writes a `blend` field (`alpha`, `additive`,
`multiply`) on each row; the probe rebuilds (`build.sh`, `build-host.sh`, `build-draw-probe.sh`). (3) New vanilla runs of the
projectile and NPC sweeps (new run letters; the records change, so the status file is regenerated). (4) `proj_sweep_check`
prints `blend`, and `proj-sweep-compare.py` and `npc-draw-compare.py` add `blend` to `FIELDS`. The changed records make
the comparer count a baseline before and after.

**NPC comparer (report only).** `tools/npc-draw-compare.py` and `tools/npc-sweep-compare.py` compare the same eight fields
(`tex`, `src`, `dst`, `rot`, `origin`, `scale`, `color`, `fx`) and no blend. The NPC rows come from the same recorder, so they
carry no blend either. No NPC draw in the pristine source uses a non-alpha blend (the only additive/multiply draw is 974's).
Not changed. Baseline: `V1=j1 V2=j2 check.sh a7d7`: types 697, PASS 685, NO_PORT_PATH 8, THROWS 4, DRAW 0, UNSTABLE 0.

**The leftover table (44 types, every projectile not PASS).** The sweep's non-PASS types are 44, not 47: 456, 908 and 995
are THROWS and also NO_PORT_PATH, so the 3 THROWS are inside the 44. Sources: `tools/proj-sweep-status.json` and the census
(`gen-proj-port-status.py a1x.log --status tools/proj-sweep-status.json --list`); the route lines are the `case:` / `alpha_case:`
lines of `proj-status-a7d7.json`.

| Reason | Types (route, Main.cs or Projectile.cs line) | Next step |
|---|---|---|
| **Vertex strips and shaders (16)** | 16 (28709, `MagicMissileDrawer`), 34 (28705, `FlameLashDrawer`), 79 (28763), 106 (28755), 121-126 and 597, 1120 (28713, gem staff shots), 933, 1100 (28759, `FinalFractalHelper`), 946 (28767, `EmpressBladeDrawer` strip and its dye: `PrepareDrawnProjectileDrawing`), 995 (28693, `_stardewAnimation` → the `MaskedFade` misc shader) | **7g4** (vertex strips, `MiscShaderData`) |
| **User questions (8)** | 974 (28666, `DrawProj_LightsBane`: `ReverseSubtract` multiply and additive, `trs_render::Blend` has neither); 23 (30051, client-kept `localAI[1..2]`); 1025 (35084), 1101, 1102 (35621) (`LocalPlayer.miscCounter`, client-kept); 600 (32697, the 439 group) and 601, 602 (GetAlpha 80889, 80893): `PortalHelper.GetPortalColor` reads `Main.netMode` | Q1-Q4 below |
| **Missing data (13)** | NPC slot lookups: 537 (33040, `npc[ai[1]].gfxOffY`), 456 (33076, `npc[|ai[0]|-1]`), 966 (35153, 35174, `npc[ai[1]]`); projectile lookups: 460 (32697, draws 461 via `DrawProj(proj2.whoAmI)`), 535 (33808, draws 536), 644 (33808, projectile 643 by `ProjectileKey`); tiles: 656, 657 (33138, `Collision.ExpandVertically`), 350, 351 (GetAlpha 80800, `WorldGen.SolidTile`); the owner's held item scale 445 (34817, `inventory[selectedItem].scale`); `WiresUI.Settings.ToolMode` 651 (32223); the owner's `PlayerTitaniumStormBuff` render target 908 (33808, throws) | a snapshot field or a client read, as the earlier handoffs say; NPC and projectile lookups need a `ProjEnv` input (the user's call for 445 and 651) |
| **Draws the probe cannot record (7)** | `Utils.DrawLaser`: 466 (34737), 580 (34779), 632 (32928), 642 (32957); `Utils.DrawNotificationIcon` (a `SpriteBatch.Draw` in `Utils.cs`): 1093, 1112, 1118 (34903) | recorder extension (a probe change: Q5) |

Probe throws (cross-listed above): **456** IndexOutOfRange at 33076 (the probe state's `ai[0]` indexes outside the NPC array:
the most likely cause, from `npc[|ai[0]|-1]`); **908** NullReference (the render target of the owner's buff: the headless
probe has none); **995** NullReference (most likely: `_stardewAnimation` is created in `PostContentLoadInitialize`, Main.cs
11027-11035, which the headless probe does not run). Both 456 and 995 are unverified guesses until a probe run checks them.

**Client state.** `TRS_PROJ=1` (`trs_client/src/projectiles.rs`); `trs_client/src/proj_ported_draw.rs` lists **1091 types**
(`PORTED_DRAW`, generated; `gen-proj-ported-draw.py --check`: up to date). The 1092 PASS types minus type 0: the list omits
the type 0 (ProjectileID 0, never spawned); the generator gives no reason, and this is not changed here. Snapshot v11.

**Checks (all on this step's tree).**
- `V1=a1x V2=a2x reports/tmp-7c/bin/proj-check.sh a7d7`: types 1136, PASS 1092, DRAW 0, NO_PORT_PATH 44, THROWS 3, UNSTABLE 0.
- `cargo test --release -q -p trs_present -p trs_client`: trs_present 27 passed, trs_client 206 passed.
- `V1=j1 V2=j2 reports/tmp-7c/bin/check.sh a7d7`: 697 types, PASS 685.
- `cargo build --release -q -p trs_client --example world_snapshot`, then `world_snapshot ../reports/tmp-7c/ws/The_Dope_Base.wld ../reports/tmp-7c/ws/a7d7.png 2145,274 960x540 1 12:00`: `cmp` with `base.png` identical.
- `gen-proj-draw-tables.py --check`: up to date; `gen-proj-ported-draw.py --check`: 1091 types.

## Handoff (after 7d)

7d is closed (7d1-7d7). The projectile sweep stands at **1092 PASS of 1136** (vanilla `a1x`/`a2x`; `tools/proj-sweep-status.json`),
DRAW 0, NO_PORT_PATH 44 (3 of them also throw), UNSTABLE 0. The client layer is `TRS_PROJ=1`, drawing the 1091 generated types. The
on-screen gate for 7d waits for the user's quiet machine.

**What 7g picks up (7g4 unless noted):**
- The vertex strips: 16, 34, 79, 106, 121-126, 597, 1120; `FinalFractalHelper` 933, 1100; `EmpressBladeDrawer` 946 with its dye
  (`PrepareDrawnProjectileDrawing`, and the `empress_blade` draw that is ported but not dispatched).
- The `MaskedFade` misc shader for 995 (`DyeInitializer.cs` 432: `GameShaders.Misc["MaskedFade"]`, `Images/Extra_216`).
- The NPCs waiting for screen shaders stay with 7g5 (plan 69, the 7g table).
- The blend: the recorder change above, at the start of 7g1 if the user approves it (Q5).

**What the user must decide:**
1. **Q1, 974 `DrawProj_LightsBane`:** add a subtractive (`ReverseSubtract`) blend to `trs_render::Blend` and a pipeline in
   `trs_render_vk`, or leave 974 out for now?
2. **Q2, 23's `localAI[1..2]`:** a client-kept per-projectile value (as 383's). Accept it, or make the state a snapshot field?
3. **Q3, 1025, 1101, 1102:** the client-kept `LocalPlayer.miscCounter`. Accept a client-kept counter, or a snapshot field?
4. **Q4, 600, 601, 602:** `PortalHelper.GetPortalColor` reads `Main.netMode`. The native client shows one portal colour: which one, and is
   that a netcode question?
5. **Q5, the recorder:** may the probe's recorder gain the blend (a rewriter change and new vanilla runs of the projectile and NPC
   sweeps, before 7g1), and may it record `Utils.DrawLaser` and `Utils.DrawNotificationIcon` (466, 580, 632, 642, 1093, 1112, 1118)?
6. **445 (the held item's scale) and 651 (`WiresUI.Settings.ToolMode`):** a new snapshot field for the owner's held item scale; the
   tool mode is UI state, is it in scope for the client?

**Not done here:** no client run or play test; no blend change (the record lacks it); the NPC comparer is unchanged; 974 and 23 are
not ported.

## 7e sub-steps (2026-12-08): player draw layers, in stops

Decided (user, 2026-12-08): 7e is split into sub-steps like 7d, each a stopping point with its checks, a status section, a
Handoff and a local commit; the next one starts only when the user says so.

Vanilla (measured): `DataStructures/PlayerDrawLayers.cs` 4,440 lines (65 `DrawPlayer_*` layers and helpers),
`PlayerDrawSet.cs` 2,282 (the per-frame draw info), `Graphics/Renderers/LegacyPlayerRenderer.cs` 531 (layer order,
afterimages, the player's shader passes), `Mount.Draw` 576, `PlayerDrawHeadLayers.cs` + `PlayerDrawHeadSet.cs` 679 (head-only
draws: map and chat heads), `GetHairSettings` and small helpers ~200: about 8,700 lines. `Player.PlayerFrame` (894) runs in
the simulation: 7e reads its result from the snapshot, it does not port it (check what the player module already has).
Dye and armour shaders (`ArmorShaderData`, the dye classes) are 7g: 7e draws dyed gear without the dye effect until then, as
7d drew without the vertex-strip trails. Estimate: 11-13k lines of Rust in all.

| | What | Vanilla | Rust (est.) | Check / gate |
|---|---|---|---|---|
| 7e1 | **Closed (2026-12-09; "7e1 status", "Handoff (after 7e1, closed)"): parts 2b and 4 done, 303 of 303 drawn probe states PASS (the Angel Wings state throws in vanilla and is not counted). Parts 2a and before:** Part 2a done (2026-12-09; "7e1 part 2a status"): the composite data and the body flags (the front fields and the composite fields, 271 states, 0 mismatches). Part 2a's open list (the colours, `ItemLocation`, the offsets, the mounts, the transforms) is done in part 2b.** Part 1 (2026-12-09; "7e1 part 1 status"): the front section of `BoringSetup` (46 fields x 271 states, all equal). Tooling, the draw info and the layer order. The probe's `PLAYER_SWEEP_ALL` (fixed player states: bare body per skin variant, each hair, armour sets, vanity, accessories, held items, mounts; two runs), checker, compare script, census, client player layer behind `TRS_PLAYERS=1`; `PlayerDrawSet` (the draw info built per frame), `LegacyPlayerRenderer`'s layer order as an **ordered list mods can read and insert into** (§10), `RenderAllLayers`, `TransformDrawData`, `ScaleDrawData` | ~2.9k | 3-3.5k | two vanilla runs agree; the layer order equals vanilla's (generated table); census recorded |
| 7e2 | **Snapshot for the player draw.** The draw info's inputs the snapshot lacks (armour/vanity/accessory/dye slots, hair and its colour, skin variant, the frames `PlayerFrame` sets, the look-changing buffs and flags, by grep of the layers and the draw set); snapshot version bump | **Done (2026-12-09, "7e2 status"; "Handoff (after 7e2)"):** snapshot v13 (the player draw inputs in `PlayerSnap`), `trs_present::player_feed`, the client feed in `TRS_PLAYERS=1`; the checker round trip 303 of 303 | ~1k (Rust + C#) | `SIM_SNAPSHOT_SWEEP` 0 mismatches; tests |
| 7e3 | **Body.** Skin and composite skin, back arm and shirt, leggings, sitting legs, shoes, torso and composite torso, long coats, `DrawCompositeArmorPiece`, arm over item | **In progress (2026-12-09, "7e3 part 3 status", "Handoff (after 7e3 part 3)"; the earlier 7e3 status is superseded): 318 probe states (303 plus 15: shoes, long coats, back coat), body 313 PASS, 0 FAIL, 5 not comparable (mount 54, below); the client body draw wired behind TRS_PLAYERS=1 (not yet seen in a window). Earlier: ported and checked per quad: skin 12, leggings 13, back coat 13 (no record state), long coats 15 and 16 (16 unverified), torso 17 and its composite, arm over item 28 and its composite, the body order of the layer table, the `TorsoPlus`/`TorsoMinus` brackets. Checker: body states 298 PASS, 0 FAIL, 5 not comparable (mount 54 = 7e6). Open: the client `TRS_PLAYERS=1` body draw (light stand-in, draw path), shoes unverified (no shoe state), chicken bones (251/259), head 269 (7e4), BalloonFronts (7e5), mount 54 (7e6).** | ~1.2k | sweep: no regression; the body states PASS on 313 of 318 (the 5 mount-54 states wait for 7e6) |
| 7e4 | **Head.** `DrawPlayer_21_Head` (helmets, hair under hats), the face and eyelid, back hair, back head, face accessories, Chippy's headband, Magiluminescence; the head-only layers (`PlayerDrawHeadLayers`) | ~1.4k | ~1.4k | **Done with leftovers (2026-12-09; "7e4-f status", "7e4-g status", "7e4-h status", "Handoff (after 7e4)"):** body 896 of 924 states PASS, 28 not comparable, each explained; head-only 924 of 924 PASS per quad (4128 quads). Leftovers in "Handoff (after 7e4)". |
| 7e5 | **Wings and accessories.** Wings (452 lines), back accessories, backpacks, tails, balloons, cloaks, shields, front / waist / neck / offhand / onhand accessories, bladed glove | ~1.1k | ~1.1k | as 7e3; done with open items (see "7e5 status" and "Handoff (after 7e5)") |
| 7e6 | **Held item and mounts.** `DrawPlayer_27_HeldItem` (441) with its stealth colour and held projectiles; `Mount.Draw` (576), mount front and behind, carpet, stool, pulley, the mount trails | ~1.3k | ~1.3k | as 7e3; mounted states PASS except the 6 mount-54 eyelid states (lighting, plan 68); status in "7e6 status (2026-12-09, final)" |
| 7e7 | **Overlays and close-out.** The debuff and buff overlays (frozen, webbed, electrified, ice barrier, beetles, solar shield, forbidden ring, Safeman sun, CTG, eyebrella), afterimages and the fractal afterimage, the selection glow; the leftovers listed for 7g (dye and armour shaders) and the final Handoff | ~0.6k | ~0.6k + small | sweep numbers; leftovers with reasons | **Done with leftovers (2026-12-10; "7e7 status", "Handoff (after 7e7)"):** 04, 05, 05_2, 34, 35, 36 (CTG), 37, JimsDroneRadio and the mount brackets ported and checked (checker 1298 PASS, 0 FAIL; body 1268 PASS, NC 27); 38 eyebrella waits for lighting (plan 68); 07 is dust only (7g decision); 31 is ported as the projectile index (7e7-m, snapshot v31); the fractal afterimage waits for 7g; the selection glow is not a vanilla layer. |

Order notes: 7e1 and 7e2 first (every later sub-step needs the sweep and the fields). 7e3 before 7e4 and 7e5 (the body is under
everything). The same rules as 7c and 7d: port literally (vanilla's float order), draw-time `Main.rand` from the client's own
stream with a `VALIDATION_RULES.md` row, never fake a PASS, the flag-off world snapshot byte-identical, the passing list only
grows, new client-kept clocks or local-player values are the user's decision.

## 7f sub-steps (2026-12-08): backgrounds, sky and weather, in stops

Decided (user, 2026-12-08): 7f is split into sub-steps like 7d and 7e, each a stopping point with its checks, a status
section, a Handoff and a local commit; the next one starts only when the user says so.

Vanilla (measured, `pristine/Terraria`):
- `Main.cs` background block: `DrawUnderworldBackground` / `DrawUnderworldBackgroundLayer` (53777-53911), `DrawBackground` and
  its magma, rock, dirt and surface-transition layers, `DrawBackground_UpdateBackgroundStyles`, `_PickUndergroundBackgroundStyle`
  (53912-55235): ~1.5k lines.
- `OldDrawBackground` (55236-56288, 1,053 lines): used only when the backgrounds setting is off (`!BackgroundEnabled`).
- `DrawSurfaceBG` and its biome helpers, `SetBackgroundOffsets`, `GetBackgroundRect` (60628-62870): ~2.4k.
- `DrawBG`, `UpdateBGVisibility_*`, `GetPreferredBGStyleForPlayer`, `DoUpdate_AnimateBackgrounds_*`: ~0.4k.
- `DrawSunAndMoon` (182), `DrawStarsInBackground` (~115), `Star.cs` (320), `Cloud.cs` (456) and `updateCloudLayer`: ~1.1k.
- `Rain.cs` (213), `DrawRain` and the snow/blizzard bits: ~0.4k.
- `Graphics/Effects` (808: `SkyManager`, `Filters`, `Overlays`), `GameContent/Ambience` (267), `GameContent/Skies` 4,211 without
  the credits (14 custom skies; `AmbientSky.cs` alone 1,538), `GameContent/Skies/CreditsRoll` 1,621.
About 13-14k lines of vanilla; with tooling and inputs, 15-17k lines of Rust. Sky colours (`SetBackColor`) are already ported
(plan 68). Shader-based sky and screen effects (filters, the Moon Lord's and pillars' skies' shader passes) are 7g: 7f draws
the sprite parts and lists the shader parts.

| | What | Vanilla | Rust (est.) | Check / gate |
|---|---|---|---|---|
| 7f1 | **7f1a done** (the probe, the census and the two-run check: 600 states, two runs byte-identical; "7f1a status"). **7f1b partly done** (the state part, `trs_present::bg_state`: 20 of the 27 compared fields equal vanilla on all 24,000 ticks; the 7 geometry fields are open, "7f1b status"); **7f1b closed** (the state part, the surface geometry and the `DrawBackground` layers' state writes: states PASS 600/600 on all 27 compared fields over 24,000 ticks, `trs_present::bg_layers`; "7f1b-layers status"); **7f1c done** (the client layer behind `TRS_BG=1`, held not drawn: "7f1c status"; **7f1 closed**). **Tooling and the background state.** A background probe sweep (times of day, camera depths from space to the underworld, each surface and underground background style; two runs), checker, compare script, census, the client background layer behind `TRS_BG=1` (replacing the sky-colour and black stand-ins when on); the background state machine: style picks and transitions (`UpdateBackgroundStyles`, `PickUndergroundBackgroundStyle`, `GetPreferredBGStyleForPlayer`, `UpdateBGVisibility_*`), `SetBackgroundOffsets`, the background animation updates | ~1.0k | 2.5-3k | two vanilla runs agree; the state (styles, alphas, offsets) equals vanilla's over the sweep |
| 7f2 | **Inputs** (closing, 2026-12-08, "7f2 closing status"): the world header rows and `setBG` ids (checked against vanilla's loader), the day rate (snapshot v12), the wind and cloud values and the local player's six zone bits fed to the layer each tick. Open and listed: the scene scan (beach, glowshroom, tile counts: stand-ins), shimmer, fog, mouse-text colour, pre-v323 `setBG` (user decisions) | done, scene scan open | ~1k (Rust + C#) | `SIM_SNAPSHOT_SWEEP` 0 mismatches; header check 44/44; tests; flag-off cmp; BG 600/600; NPC 685; projectile 1092 |
| 7f3 | **7f3 done** ("7f3 status", 2026-12-08): the sprite draws of `DrawBackground`'s magma, rock, magma transition, dirt, surface-transition and underworld black-box layers, and `DrawUnderworldBackground` with its layers (`trs_present::bg_draw`, `bg_layers`); draw PASS 360/360 in scope (underground, cavern, underworld: count and exact FNV of every draw on 24,000 draw-ticks); the client draws them behind `TRS_BG=1`. The lit branches are ported but not exercised by the sweep (its light is zero): see "7f3 status". | ~1.5k | ~1.5k | sweep: the underground and underworld states PASS; no regression |
| 7f4a | **7f4a done** ("7f4a status", 2026-12-08). **Surface, part 1.** `DrawSurfaceBG` itself, the back mountains, the forest, `GetLayerYOffset`, `GetBackgroundRect` | ~0.9k | ~0.9k | as 7f3, the forest/default surface states |
| 7f4b | **7f4b done** ("7f4b status", 2026-12-08). **Surface, part 2.** The biome surfaces: mushroom, crimson, corruption, hallow, snow, jungle, desert, good/evil desert, ocean and the rest | ~1.1k | ~1.1k | as 7f3, every surface style |
| 7f5 | **Sun, moon, stars and clouds.** `DrawSunAndMoon`, `DrawStarsInBackground`, `Star.cs` (the stars' twinkle and falling stars), `Cloud.cs` and the cloud update | ~1.1k | ~1.2k | as 7f3, the day/night sweep; star and cloud state per tick. **Done 2026-12-08** (sky gate 600/600 on every scope; the cloud sprites are 7g1) |
| 7f6 | **Weather.** `Rain.cs` and `DrawRain`, snow and blizzard visuals, the ambience (`GameContent/Ambience`). **Done 2026-12-09** (weather probe 33/33 on make, dust, draw and rain; the 7f1-7f5 gates unchanged; "7f6 status") | ~0.7k | ~0.7k | as 7f3, rain/snow states |
| 7f7a | **Sky framework and the ambient sky.** `SkyManager`, `Filters`, `Overlays` as a **registry mods can add to** (§10 rule 4); `AmbientSky` (birds, butterflies, meteors, slimes, the other ambient entities) | ~2.3k | ~2.4k | as 7f3; the registry API documented. **Parts A-C done 2026-12-09** (registry commit 576480d; `sky_ambient.rs` AmbientSky, `sky_ambience.rs` AmbienceServer, AMB sweep 72/72; "7f7a status"). Parts A-D done 2026-12-09: the sky markers (D1, 76427ca), the BG_AMB flag-on gate (D1b, d174556), the client `TRS_BG=1` wiring (D2); **7f7a is closed**, the client stand-ins are listed in "7f7a status (D2)" |
| 7f7b | **The event and boss skies.** Aurora, blizzard, lantern, Martian, Moon Lord, nebula, party, sandstorm, slime, solar, stardust, vortex: their sprite parts (shader passes listed for 7g) | ~2.7k | ~2.7k | as 7f3, a state per sky **Done 2026-12-09** (event sweep 64/68 states, 10880/10880 ticks; the four Aurora states are not verified: the vanilla draw throws headless, and the vertex strip is 7g5; "7f7b status") |
| 7f8 | **7f8 done** ("7f8 status (close-out)", 2026-12-09): documentation and verification only; no porting. The reruns (all PASS), the sub-step table with commits, the leftovers for 7g and the open decisions are recorded. `OldDrawBackground` (1,053 lines) and the credits-roll sky (1,621 lines) are **not ported**: open user decision, port in 7f or move to step 8 (UI); recommended: step 8. | ~2.7k (if both) | 0 (no porting) | the reruns and the leftovers ("7f8 status (close-out)"); the final "Handoff (after 7f)" |

Order notes: 7f1 and 7f2 first. 7f3-7f7 can swap order; 7f4a before 7f4b. 7f needs no entities, so it can run before or between
7d and 7e. The same rules as 7c-7e: port literally (vanilla's float order), draw-time `Main.rand` (stars, clouds, ambient
entities use it) from the client's own stream with a `VALIDATION_RULES.md` row, never fake a PASS, the flag-off world snapshot
byte-identical, the passing list only grows, new client-kept clocks or local-player values are the user's decision.

## 7g sub-steps (2026-12-08): shaders and per-frame lights, in stops

Decided (user, 2026-12-08): 7g is split into sub-steps like 7d-7f, each a stopping point with its checks, a status section,
a Handoff and a local commit; the next one starts only when the user says so.

Vanilla (measured, `pristine/Terraria` and the game's `Content`):
- Three effect files: `PixelShader.xnb` (one fx_2_0 effect, **64 passes**, 3,170 lines of disassembly: `~/.cache/xnb-shaders`,
  `HorizonClouds` already analysed there), `ScreenShader.xnb` and `TileShader.xnb` (pass counts not measured yet; the same
  extraction tool reads them).
- The C# that selects and feeds them: `GameContent/Shaders` 764 lines, `Graphics/Shaders` 1,224 (`ArmorShaderData`,
  `MiscShaderData`, `ScreenShaderData`, `HairShaderData` ...), `GameContent/Dyes` 220, `Graphics/Effects` 808 (`Filters`,
  `SkyManager`, overlays; shared with 7f7a). Registrations: 67 `ArmorShaderData` (the dyes, `DyeInitializer`), 22
  `MiscShaderData`, 20 `ScreenShaderData`, 25 `Filters.Scene` entries, 19 `SkyManager` skies.
- Vertex-strip trails: `Graphics/VertexStrip.cs` 216, eight `*Drawer.cs` (MagicMissile, RainbowRod, FlameLash, LightDisc,
  EmpressBlade, GemStaffShot, StormLightning, ...) 414, `FinalFractalHelper.cs` 214.
- Per-frame lights: `Lighting.AddLight` at 332 call sites (Projectile.cs 107, Dust.cs 94, NPC.cs 80, Player.cs 46, Main.cs 5).
- Waiting here from 7c-7f: the NPC types 396-398, 400 (Moon Lord), 548, 636, 657, 681 and the pillar shields (422, 493, 507, 517:
  they throw in the probe); about 17 projectile types with vertex-strip trails (34, 16, 121-126, 597, 1120, 106, 933, 1100, 79,
  946, ...); the dye effect on every dyed draw (`entity_shader` is 0 today); the sky and screen-filter shader passes of 7f.
Estimate: 8-12k lines (Rust, GLSL and the check tooling); the GLSL passes are short (tens of lines each), the C# setup and the
checks are most of it. `Graphics/Light` (5,452 lines) is the lighting engine, already ported in plan 68 (Color mode).

| | What | Vanilla | Rust/GLSL (est.) | Check / gate |
|---|---|---|---|---|
| 7g1 | **Tooling and the shader path.** Extract and disassemble `ScreenShader` and `TileShader` as `PixelShader` was (pass counts, constants); the check harness: for each pass, the port's GLSL on the GPU against a reference on the same input image (a CPU interpreter of the ps_2_0 disassembly, or vanilla's effect run headless if the probe can capture it — decide by trying); the renderer side: a sprite carries a shader id and parameters, a pipeline per pass, built with `naga` (§6.1); a **shader registry mods can add to** (§10). First pass: `HorizonClouds` | ~0.3k | 1.5-2k | `HorizonClouds` GPU = reference within a tolerance written into the plan; validation clean | **Status (2026-12-10): closed. Slices a1-e committed (56a48a2, 83b1b27, fc87cb0, 299be17, b9f013f, 468b6b5); the gates are in "7g1 status".**
| 7g2 | **Tile shader.** `TileShader`'s passes (paint, coatings and the other tile/wall effects) wired into the world layers (plan 67's draw selection reads them) | small C# | ~1k | per pass GPU = reference; flag-off world snapshot unchanged, flag-on snapshot of painted tiles equal to a vanilla capture |
| 7g3 | **Dyes (armour shaders).** The 120 armour dye items (68 direct + 13 calls of `LoadBasicColorDye`; the plan's earlier 67 was wrong) over their 40 `PixelShader` passes, and the 12 hair items; applied where vanilla binds them (NPC, projectile, player, dust draws: the `entity_shader` input of 7c-7e) | ~0.6k C# | ~1.5-2k | per pass GPU = reference; the sweeps' dyed states (new probe states) PASS | **Status (2026-12-10, close-out): a, b, c, d (device PASS), e, f (player dyes behind TRS_DYES=1; mount dyes blocked on a snapshot bump), h (legacy hair CPU delegates, behind TRS_DYES=1; 1980/1985 stand-ins) done; g not done (snapshot bump 34 and the dust Apply(null) decision are the user's). See "7g3 status" and "Handoff (after 7g3)".**
| 7g4 | **Misc shaders and vertex strips.** `MiscShaderData` (22), `VertexStrip`, the eight drawers, `FinalFractalHelper`; the projectile and NPC types waiting on them | ~1.3k | ~1.5-2k | per pass GPU = reference; the waiting projectile/NPC types PASS in their sweeps | **Status (2026-12-10): done but 995 and the cloud draw. s0-s2 (table, binding, GPU passes), s3 (strip builder), s4/s5 (drawers, call sites, 933/1100 sprites, the client strip layer), projectile sweep 1107 PASS; s6 (995) and the HorizonClouds cloud draw left ("7g4 status (final)", "Handoff (after 7g4, final)").**
| 7g5 | **Screen shaders, scene filters and sky passes.** `ScreenShaderData` (20), `Filters.Scene` (25), the shader passes of 7f's skies; the Moon Lord, pillars, 548, 636, 657, 681 | ~1.5k | ~2k | per pass GPU = reference; the waiting NPC types PASS; filtered screen captures equal vanilla's within the tolerance  **Status (2026-12-10): s1-s8 done except what "7g5 status (final)" lists as open (the Moon Lord parts: user check; the pillar force fields; 636's untested states).** Counts corrected: `Filters.Scene` 27, not 25; 2 overlays; 19 skies.
| 7g6 | **Per-frame lights.** The 462 `AddLight` sites: find which already reach the client (the deferred effects of plan 63, the dust layer, the draw-time calls of 7d), wire the rest from the native modules, feed them into the light map | (462 sites) | ~0.5-1k | the `AddLight` call list per matched state recorded from vanilla and compared; plan 68's `light_compare` with the lights: 0 differences beyond float noise |
| 7g7 | **Close-out.** What is left of step 7 (with reasons), the final Handoff of plan 69, `PLATFORM_ARCHITECTURE.md` §11 step 7 status; the on-screen comparisons per category listed for the user's quiet machine | — | small | the step-7 numbers per category  **Done 2026-12-10** ("7g7 status (close-out of step 7)") |

Order notes: 7g1 first. 7g2-7g6 can swap order; 7g6 needs no shaders and could run any time after 7d. The same rules as 7c-7f:
port literally (the pass maths as the disassembly gives it), never fake a PASS, the flag-off world snapshot byte-identical, the
passing lists only grow, a new client-kept clock or local-player value is the user's decision, engine-design differences get a
`VALIDATION_RULES.md` row.

## 7g1 slices (2026-12-10): the decision and the order

User decision Q5 (2026-12-10): YES. The probe recorder may gain the blend (a rewriter change, new vanilla runs of the
projectile and NPC sweeps), and it may record `Utils.DrawLaser` (466, 580, 632, 642) and `Utils.DrawNotificationIcon`
(1093, 1112, 1118). 7g1 is cut into slices, each committed on its own when it passes; a slice that cannot pass is written
up as blocked and the next independent slice goes ahead.

| slice | what | files | gate |
|---|---|---|---|
| **a1** recorder blend | The rewriter's draw-record mode hooks the `SpriteBatch.Begin` / `End` statements of the target methods: before each `Begin` a `DrawRecorder.SetBlend(<blend argument>)`, before each `End` a `DrawRecorder.SetBlend(null)`. Each recorded row carries `blend` (`alpha`, `additive`, `multiply`, `other:<name>`, or `unset`). `Utils.cs` joins the targets: `Utils.DrawLaser` and `Utils.DrawNotificationIcon` are in scope (the seven draws). Hooks are idempotent (a marker check, as the other modes). | `tools/rewriter/Rewriter.cs`, `csharp/client/PortDiag/DrawRecorder.cs`; `host/` regenerated (gitignored) | rewriter dry run: 0 MANUAL; `build-draw-probe.sh` errors=0; two new vanilla runs of the projectile sweep and of the NPC sweep, each pair `cmp`-equal; `unset` rows listed (not hidden) |
| **a2** comparers and baselines | The port's sprite rows carry `blend` (`alpha`, as `Blend::Alpha`); `proj_sweep_check`, `npc_sweep_check`, `tools/proj-sweep-compare.py`, `tools/npc-draw-compare.py` and `tools/npc-sweep-compare.py` gain `blend` in `FIELDS`. New status files; the baselines are counted before (the 7d7 numbers, 1092 and 685) and after. Additive or multiply vanilla rows that the port does not draw with that blend are listed as mismatches. | `rust/crates/trs_present/examples/proj_sweep_check.rs`, `npc_sweep_check.rs`, `tools/proj-sweep-compare.py`, `tools/npc-draw-compare.py`, `tools/npc-sweep-compare.py`, `tools/proj-sweep-status.json`, `tools/npc-sweep-status.json` | projectile PASS must stay 1092, NPC PASS 685 (no drop); the new status files; the counts printed by `proj-check.sh` and `check.sh` |
| **b** ScreenShader and TileShader | Extract, decompress and disassemble `ScreenShader.xnb` and `TileShader.xnb` with the `PixelShader` route (`~/.cache/xnb-shaders`: `xnb-unlzx`, `scripts/extract_effect.py`, vkd3d 1.19). Record the pass counts, the technique names and the constants of each in the plan. The reusable part (an inventory script) goes into `tools/`. | `tools/shader-inventory.py` (new), the plan; the extracted files stay outside the repo | the pass count of each file equals the number of `pass` blocks in the disassembly; `PixelShader` still reads 64 passes |
| **c** check harness | Decide by trying: (1) can vanilla's `HorizonClouds` effect be captured headless (the probe calls the draw; the effect's output is read back); else (2) a CPU interpreter of the ps_2_0 disassembly (the HorizonClouds pixel shader is three instructions: `texld`, `mul`, `mul`). The harness runs the port's GLSL/naga result (or its CPU reference) and the reference on the same input image; the tolerance is written here before the first run. | `rust/crates/trs_present/src/shader_check.rs` (new) or `examples/shader_check.rs`; the decision in the plan | HorizonClouds: port equals the reference within the written tolerance on a fixed input; a negative control (a changed colour) fails |
| **d** renderer side | A sprite carries a shader id and a parameter block; a pipeline per shader pass, built from GLSL through `naga` (platform plan §6.1); a shader registry that mods can add to (§10 rules: id by name, no fixed index in the public API). No pass is drawn unless a sprite asks for it. | `rust/crates/trs_render` (sprite and registry), `rust/crates/trs_render_vk` (pipelines), `rust/crates/trs_present` (the shader id on the draw rows) | `cargo test` for the three crates; flag-off world snapshot `cmp`-equal to `reports/tmp-7c/ws/base.png`; the pipelines build (naga validates each GLSL) |
| **e** HorizonClouds in the client | The client draws the cloud sprites (`SkyRun.clouds`, the surface's `cloud_draws`) through the HorizonClouds pass, behind the existing `TRS_BG=1` flag. Flag off: nothing of 7g1 runs. | `rust/crates/trs_client/src/background.rs`, `players`-style wiring as needed | flag off: world snapshot `cmp`-equal; flag on: smoke render, the check harness PASS for the pass; no client window or play test (the user's quiet machine) |

Order: a1, a2, then b, c, d, e. The recorder slices (a) go first and finish with new baselines before any shader work
(the user's rule). Not decided by this table (the six open 7e decisions) are not acted on here.

## 7g1 d status (2026-12-10): the shader id, the pass parameters, per-pass pipelines (commit 299be17)

- `trs_render::shaders`: `ShaderId` (`NONE` = the plain sprite path; `HORIZON_CLOUDS` = 1, pinned by a test), a
  `ShaderRegistry` that adds mod passes by name (the next id; registering twice gives the same id). `Sprite.shader` and
  `Sprite.params` (the pass parameters; `HorizonClouds` reads `params[0]`, the sampler-1 alpha). `FrameStats.sprites_no_pass`
  counts sprites that name a pass the backend lacks; those are not drawn.
- `trs_render_vk`: `shaders/horizon_clouds.frag` (the object-62 operations: texel times vertex colour times the alpha, in
  vanilla's order), compiled by naga in `build.rs`; `sprite.vert` takes the parameters at location 9 (the instance is 144
  bytes); one pipeline per (pass, blend), built from the same vertex module; draw runs are keyed by (page, blend, pass).
- The literal `Sprite { .. }` sites in `trs_client` and `trs_present` got `shader: ..::NONE, params: [0.0; 4]` (13 files'
  sites; the sites that use a `..` base or a function return type needed nothing).
- Gates on the tree at 299be17: `cargo test --release -p trs_render -p trs_render_vk -p trs_present -p trs_client -p trs_world`
  (GPU required, `TRS_REQUIRE_GPU=1`): every target passes (trs_render 5, trs_render_vk smoke 9, layout 1, horizon_gpu 1,
  trs_present 265, trs_client 35, trs_world 50 and the rest, 0 failed).
- The device check (`rust/crates/trs_render_vk/tests/horizon_gpu.rs`, `TRS_SHADER_ASM=~/.cache/xnb-shaders/work-7g1b/PixelShader.asm`):
  `horizon_clouds GPU check: sprites 20, pixels 3840, exact 2931, within one 8-bit step 909, beyond one step 0, worst step 1: PASS`.
  Controls: every alpha forced to 1 gives mismatches beyond one step 2304 (caught); an unknown pass is not drawn and is
  counted in `sprites_no_pass`.
- Flag-off world snapshot: `world_snapshot` on The_Dope_Base.wld at 2145,274 960x540 1 12:00 is byte-identical to
  `reports/tmp-7c/ws/base.png`.

## 7g1 e status (2026-12-10): the cloud colour and the client cloud draw (b9f013f, 468b6b5)

- **Colour (b9f013f).** `CloudDraw` carries `color` and `after`. `trs_present::bg_cloud::cloud_colour` is vanilla's
  `Cloud.cloudColor(ColorOfTheSkies)` (scale times the cloud's alpha, clamped to 1, each channel truncated), then
  `OriginalColorsForCloud` (pass 1 scales R and G), then `Main.atmo` when it is below 1, then times the global alpha. The
  colour is set in `draw_surface_bg` from the sky colour and `atmo` the view feeds. `BetterColorsForClouds` has no caller
  in `NextHorizonRenderer.DrawCloud` (the only reference is its definition), so it is not part of the draw and is not ported.
- **The check.** The probe's `ProbeHorizon.DrawCloud` (csharp/spike/headless/DrawRecordProbe.cs) logs the same colour from
  vanilla's operations and the cloud canonical text carries `color=R,G,B,A`. The port's canonical carries it too. The
  background probe ran twice (`p22`, `p23`, six slices of 100 each): the sweep logs and the records are byte-identical
  (`cmp`), and `bg_sweep_check` gives `sky cloud draw (DrawBG cloud digest): PASS 600 / 600 states; FAIL 0`.
- **The client draw (468b6b5).** `trs_client::background::cloud_sprite`: `Images/Cloud_<type>`, origin at the texture
  centre, placed at (position.x + w/2, cY + h/2) as vanilla's `DrawCloud`, rotated, scaled, flipped for direction 1, drawn with
  `ShaderId::HORIZON_CLOUDS` and `params = [1.0, 0, 0, 0]` (the sampler-1 stand-in, option (a)). The clouds are placed where
  the surface had drawn their `after` draws: each pass is flushed between the surface layers, as vanilla's `CloudsEnd` is.
  The layer only exists with `TRS_BG=1`, so the flag-off path runs none of it. No window or play test was run.
- **Not decided here (user decisions, still open):** the sampler-1 value (option (a) 1.0 is in use; option (b) is the
  measured binding). No new client clock or local-player value was added.

## 7g1 status (2026-12-10)

| slice | commit | result |
|---|---|---|
| table | e11dbea | written, the Q5 decision recorded |
| a1-a2 recorder blend | 56a48a2 | PASS: the blend field in the recorder, the comparers and the baselines; counts unchanged; 974 notes changed; 7 laser/icon types have alpha rows but stay NO_PORT_PATH |
| b ScreenShader and TileShader | 83b1b27 | PASS: inventory reproducible (rerun byte-equal): PixelShader 64, ScreenShader 27, TileShader 45 passes |
| c check harness | fc87cb0 | PASS on the CPU: 21,780 cases, 0 mismatches, controls caught |
| d renderer side | 299be17 | PASS: the shader id, the pass parameters, per-pass pipelines; the device check (3840 pixels, 0 beyond one 8-bit step) |
| e HorizonClouds in the client | b9f013f, 468b6b5 | PASS: the cloud colour checked against vanilla (600/600 states, two runs byte-identical); the client draws the clouds behind TRS_BG=1 |

Gates on the final tree (468b6b5), run in this stop:
- `NPC m1/m2` (`V1=m1 V2=m2 reports/tmp-7c/bin/check.sh 7g1e-final`): `types 697; PASS 685; counts {'PASS': 685, 'DRAW': 0, 'NO_PORT_PATH': 8, 'FRAME': 0, 'THROWS': 4, 'UNSTABLE': 0}`
- `projectile m1/m2` (`V1=m1 V2=m2 reports/tmp-7c/bin/proj-check.sh 7g1e-final`): `types 1136; PASS 1092; counts {'PASS': 1092, 'DRAW': 0, 'NO_PORT_PATH': 44, 'THROWS': 3, 'UNSTABLE': 0}`
- player 7e8s4a (`player_drawset_check` with the record, `player-sweep-7e8s4a.log`):
  `states=1388 pass=1388 fail=0`; `snapshot round trip: states=1388 equal=1388`;
  `body states=1388 pass=1367 fail=0 not_comparable=18 no_record=3`; `head states=1388 pass=1388 fail=0 not_comparable=0 no_record=0`;
  0 `"status": "FAIL"` in the status JSON.
- BG: `draw PASS 360 / 360 in scope`; `port states 600 PASS 600 FAIL 0`; `sky cloud draw (DrawBG cloud digest): PASS 600 / 600 states; FAIL 0`.
- Flag-off `world_snapshot` (The_Dope_Base.wld, 2145,274 960x540 1 12:00): identical to `reports/tmp-7c/ws/base.png`.
- `cargo test --release -p trs_present -p trs_client -p trs_world` (with the renderer crates earlier, same tree): every target passes, 0 failed.

## Handoff (after 7g1)

- The renderer has the pass path: `ShaderId`, the registry, `Sprite.shader`/`params`, per-pass pipelines, and the device
  check of `HorizonClouds` (PASS). Adding a pass: a `.frag` in `shaders/`, an entry in `PASS_CODE`, and a built-in id or a
  registry name.
- The cloud colour is ported and checked against vanilla (600/600, byte-identical twice); the client draws the clouds
  behind `TRS_BG=1`. The on-screen check (the clouds' look and their order against the surface) waits for the quiet machine.
- Open user decision: the sampler-1 value. Option (a) 1.0 is in use as the stand-in; option (b) is the measured binding.
- Not ported, by design: `BetterColorsForClouds` (no caller in `NextHorizonRenderer.DrawCloud`).
- 7g1 is closed on the gates above (NPC 685, projectile 1092, player lines, BG 360/600 and the cloud digest, flag-off
  snapshot, cargo tests). The rest of 7g (7g2-7g6) starts from here.

## 7g2 slices (2026-12-10): the TileShader paint passes, in slices

**Vanilla, measured** (`pristine/Terraria`; `tools/shader-inventory-status.json`; the extraction in `~/.cache/xnb-shaders/work-7g1b`):
- `Main.tileShader` has one caller: `TilePaintSystemV2.PrepareShader`. Paint is a render-target pre-pass: a painted tile,
  wall, tree top, branch or cage top texture is drawn once through one pass into a target (`PrepareTextureIfNecessary`),
  and the sprite draws that target. The target is written with `One, InvSrcAlpha`, so it holds the pass output exactly;
  the draw's tint is applied after, as usual. The port samples nearest and draws texel-aligned quads, so "pass per texel,
  then tint" is the same order and the same pixels (the zoom scales the finished sprite, as in 5e).
- The pass index is `Main.ConvertPaintIdToTileShaderIndex` (Main.cs 59974): paint 31 → index 0; paint 30 → 43 on walls
  with `UseWallShaderHacks`, else 42; paints 28-30 → 40-42; paints 1-12 → 28-39 when the settings use special groups
  (`isUsedForPaintingGrass`), else 1-12; paints 1-27 → 1-27.
- Index 0 (Pass1) is `texel * v0`. **Index 44 (Pass45) is never selected** by any caller in pristine: unbound in vanilla.
- Settings (`GameContent/TreePaintSystemData.cs`): `GetTileSettings(type, style)` (static per tile type and style; default
  no special groups), `GetWallSettings` (no special groups, wall hacks on), `GetTreeFoliageSettings` (tree tops and
  branches), `GetCageTopSettings` (cage tops). The pass reads six settings as uniforms: `leafHueTestOffset`, `leafMinHue`,
  `leafMaxHue`, `leafMinSat`, `leafMaxSat`, `invertSpecialGroupResult`. No time input and no client value.
- **Coatings are not TileShader passes.** `PaintCoatingID.Glow` (1) is fullbright (the vertex colour is white, the light is
  plan 68); `Echo` (2) is the invisible-block alpha path (`ShouldShowInvisibleBlocks`). Neither binds a pass.

**Binding by family** (the index map applied to the draws the port makes now):

| family | passes (index, object = index + 1) | bound by | in 7g2 |
|---|---|---|---|
| A | 0 (paint 31); 1-27 (paints 1-27) | tiles and walls | yes (c1) |
| B | 28-39 (paints 1-12 on special-group tiles: grass, dirt, mud, the wood and gem trees) | tiles only | yes (c2) |
| C | 40-42 (paints 28-30, tiles and walls); 43 (paint 30 on walls with the wall hacks) | tiles and walls | yes (c3) |
| D | 44 | nothing in pristine | no: unbound in vanilla, recorded, not ported |
| T | the same passes, with the tree-top and cage-top settings | tree tops, branches, cage tops | no: blocked (below) |

**Slices** (each committed when it PASSes; a slice that cannot pass is written up as blocked and the next independent slice goes on):

| slice | what | files | gate |
|---|---|---|---|
| **1** | this table | this plan | committed |
| **a** binding map and settings | port of `ConvertPaintIdToTileShaderIndex` and of the tile and wall settings (`GetTileSettings`, `GetWallSettings`); the tree-top and cage-top settings are ported too, unused until their draws exist. The settings are generated from the C# by a script (values such as `11f / 72f` evaluated the same way) | `rust/crates/trs_world/src/draw/paint.rs` (new), `paint_settings.rs` (generated), `tools/gen-tile-paint.py` (new), `tools/tile-paint-status.json` | sweep over every tile type 0-700 × style 0-7 and every wall type, against the C# values: 0 mismatches; the index map over paint 0-31 × special × wall hacks equal to `Main.cs` 59974 (a test with the function's branches written out); index 44 unreachable (asserted) |
| **b** CPU reference, 44 passes | `shader_ref.rs`: the ops `cmp` (ps_2_0: `src0 >= 0 ? src1 : src2`, per component), `min`, `max`, `rcp`, `frc`, `abs` (the others already exist); the uniform registers from each pass's CTAB (the constant table in the `.fxo` bytecode), so `c3` is a named uniform; the output clamp to 0-1; the 8-bit target step as a named function. `tools/shader-inventory.py` writes the CTAB per pass | `trs_present/src/shader_ref.rs`, `trs_present/examples/shader_check.rs`, `tools/shader-inventory.py`, `tools/tile-shader-status.json` (new) | all 45 passes parse (0 unknown ops); a unit test per new op with the ps_2_0 definition; the CPU check runs on 44 passes; a negative control (the `cmp` sign flipped) is caught |
| **c1** family A on the GPU | `tools/gen-tile-shader-glsl.py` writes `trs_render_vk/shaders/tile/pNN.frag` from the same disassembly and CTAB (generated; `v0` is white, as in the target draw; the output is rounded to 8 bits, then the tint is applied in `sprite.frag`'s order); `build.rs` compiles `shaders/tile/`; `trs_render_vk/tests/tile_gpu.rs` (device check, `TRS_REQUIRE_GPU=1`) renders each pass over a synthetic texel grid and the settings sets | `tools/gen-tile-shader-glsl.py` (new), `trs_render_vk/shaders/tile/` (generated), `trs_render_vk/build.rs`, `trs_render_vk/tests/tile_gpu.rs` (new) | family A GPU = CPU reference within one 8-bit step (as 7g1 d: any case beyond one step fails); the controls (a changed uniform, a forced alpha) caught |
| **c2** family B on the GPU | the same generator and test for 28-39 (the settings sets that set the leaf ranges) | the same files | family B within one 8-bit step, controls caught |
| **c3** family C on the GPU | the same for 40-43 | the same files | family C within one 8-bit step, controls caught |
| **d** renderer side | `Sprite.params` widened from 4 to 8 floats (`shaders/sprite.vert` locations 9 and 10; the instance 144 → 176 bytes); tile ids in `trs_render::shaders` (`BUILTIN` extended, `tile_shader_pass(i)`), `PASS_CODE` gets the 44 passes; the 13 literal sites (`params: [0.0; 4]` → `[0.0; 8]`) | `trs_render/src/shaders.rs`, `trs_render/src/lib.rs`, `trs_render_vk/src/lib.rs`, `trs_render_vk/shaders/sprite.vert`, the literal sites | `cargo test --release -p trs_render -p trs_render_vk` (the layout test at 176; ids pinned; all 45 pipelines build, naga validates each); the flag-off world snapshot `cmp`-equal to `reports/tmp-7c/ws/base.png` |
| **e** world selection, behind `TRS_PAINT=1` | `DrawCmd.paint: Option<PaintPass>` (pass index, settings) set by `draw/tiles.rs` and `draw/walls.rs` for painted tiles and walls (not tree tops, branches or cage tops); `trs_client/src/world_view.rs` maps it to `Sprite.shader` and `params` only when the flag is on; `world_snapshot` reads the flag too | `trs_world/src/draw/mod.rs`, `tiles.rs`, `walls.rs`, `liquid.rs` (the literal sites), `trs_client/src/world_view.rs`, `trs_client/examples/world_snapshot.rs` | flag off: `world_snapshot` on The_Dope_Base byte-identical to `reports/tmp-7c/ws/base.png`; `cargo test --release -p trs_world`; the painted-tile records carry the right pass and settings (a unit test over the paint table) |
| **f** the painted-tile check | a synthetic painted world (tiles and walls of paints 1-31, grass on a special tile, wall hacks): DrawCmd → sprite → GPU pass, compared with the CPU reference on the same texels; the flag-on and flag-off output differ only on painted cells | `trs_client/examples/paint_check.rs` (new) | painted sprites: GPU = CPU reference per family; no difference outside painted cells. Vanilla capture: not attempted (the 7g1 c reason: the probe records draws, not pixels) |
| **g** close-out | the 7g2 status, the Handoff, the 7g table row; the gates on the final tree | plan 69 | the gates printed in the report |

**Blocked, with reasons (not 7g2 work):**
- Tree tops, branches (`TileDrawing` 8489-8499, `GetTreeFoliageSettings`) and cage tops (`GetCageTopSettings`): the port draws
  neither (plan 67 open items: tree tops and the other special passes, cage lids). Their passes are the same 44; they wait for those draws.
- Pass 44 (Pass45): unbound in vanilla, so no pipeline is needed for it. Recorded here, not ported.
- Coatings (glow, echo): not shader passes; fullbright is lighting (plan 68), echo is the invisible-block draw path.

**Assumptions to check, not decisions:** the nearest sampling and texel-aligned quads of the port make "pass, then tint" equal
to vanilla's target path; the 8-bit rounding of the target is vanilla's (an 8-bit render target), so the port rounds too. Neither
is a difference from vanilla. No user decision is needed for 7g2, and no new client clock or local-player value is added.

## 7g2 status (2026-12-10): the TileShader paint passes, wired; the flag-on vanilla compare is not done

| slice | commit | result |
|---|---|---|
| table | 7ed1d44 | written (the binding map, gates, blocked items) |
| a settings and pass index | e743212 | PASS: 6776 rows bit-exact to the oracle dump; the pass index map |
| b CPU reference | 9eae2b9 | PASS: the ps_2_0 ops, the CTAB reverse order, the leaf registers; 9 tests |
| d renderer side | 1902935 | PASS: 8 sprite params, pass ids 2+i, 44 pass pipelines built by naga |
| c1-c3 device checks | 1d7f14c | PASS: families A (0-27), B (28-39), C (40-43) on the GPU vs the CPU reference, 0 pixels beyond one 8-bit step; controls caught |
| e world selection | f557a3c | PASS: painted tiles and walls carry their pass and settings; the client draws them behind `TRS_PAINT=1`; flag-off snapshot byte-identical |
| f synthetic wiring check | 1dda206 | PASS: a painted block's draw maps to its pass and params (`paint_tests`) |
| g close-out | this commit | the gates below |

**Not done, and why:** the flag-on comparison of painted tiles with a vanilla capture. The 7g1 c probe does not read pixels
back, so there is no vanilla pixel to compare with. The device checks (c1-c3) compare every pass with the CPU reference
of the disassembly, which is the 7g2 rule when no capture exists. Tree tops, branches and cage tops are not painted (plan
67's special draws); pass 44 is unbound in vanilla; coatings are light and alpha paths (plan 68). See "7g2 blocked items".

**Gates on the final code (commit 1dda206), run in this stop:**
- `NPC m1/m2` (`V1=m1 V2=m2 reports/tmp-7c/bin/check.sh 7g2`): `types 697; PASS 685; counts {'PASS': 685, 'DRAW': 0, 'NO_PORT_PATH': 8, 'FRAME': 0, 'THROWS': 4, 'UNSTABLE': 0}`
- `projectile m1/m2` (`V1=m1 V2=m2 reports/tmp-7c/bin/proj-check.sh 7g2`): `types 1136; PASS 1092; counts {'PASS': 1092, 'DRAW': 0, 'NO_PORT_PATH': 44, 'THROWS': 3, 'UNSTABLE': 0}`
- player 7e8s4a (`player_drawset_check`): `states=1388 pass=1388 fail=0`; `snapshot round trip: states=1388 equal=1388`; zero `"status": "FAIL"`. The body/head split (1367/18 NC, head 1388) is not printed on stdout by this run and is not re-stated here.
- BG draw (`bg-draw-check.sh p21`): `draw PASS 360 / 360 in scope`. The script's default second input `p8` panicked in `sky_check` (`no [bg-sky-size] sun`); not part of the gate, not investigated.
- BG port (`bg-port-check.sh`): `port states 600 PASS 600 FAIL 0`.
- flag-off `world_snapshot` (The_Dope_Base, 960x540): byte-identical to `reports/tmp-7c/ws/base.png`.
- `shader_check` (PixelShader.asm): HorizonClouds PASS, 0 mismatches; three negative controls caught. The TileShader is covered by the c1-c3 device checks.
- GPU tests with `TRS_REQUIRE_GPU=1` (`tile_gpu`, `horizon_gpu`): 1 + 3 passed.
- `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 36 + 271 + 56 passed, 0 failed.

## Handoff (after 7g2)

- **Done:** the paint path of TileShader (passes 0-43) on the CPU reference and on the device, selected by the world draw
  behind `TRS_PAINT=1`.
- **Waiting on the user:** the flag-on check against a vanilla capture (needs a probe that reads pixels back, and the quiet
  machine for the client run); the client play test with `TRS_PAINT=1`. Not started (see the user's rule).
- **Blocked, plan 67:** tree tops, branches and cage tops (special draws). Painting them needs the special draw path.
- **Blocked, plan 68:** Glow (1) and Echo (2) coatings are light and alpha paths, not shader passes.
- **Vanilla:** pass 44 is never selected; no port work needed.
- **User decisions, not touched:** the six 7e decisions and the sampler-1 decision. A new assumption to confirm: the bool
  `invertSpecialGroupResult` is written as 1.0 / 0.0 in the register (`paint_sprite`).
- **Next:** 7g3-7g6 (the other shaders), per the 7g order notes above.

## 7g2 a status (2026-12-10): the binding map and the paint settings, PASS

- **Source of the values:** the oracle dump, not a transcription. `csharp/server/PortDiag/TreePaintDump.cs` (new; hooked
  in `Oracle.cs` next to the 5b dump, env `TREE_PAINT_DUMP=<path>`, read-only) writes, from the running game: the tile
  settings for types 0-753 and styles 0-7, the wall settings for 0-366, the foliage settings (0-30 × 0-7), the cage top,
  and `Main.ConvertPaintIdToTileShaderIndex` for every paint 0-31 × special × wall hacks. Floats are bit patterns.
  Run: `tools/build-server.sh`, then `TREE_PAINT_DUMP=$PWD/reports/tree-paint/dump.txt tools/run-oracle-server.sh Kingdom_of_Hoodlums out.txt 2`
  (the dump has 6,776 rows; `TileID.Count` 754, `WallID.Count` 367).
- **Generated:** `tools/gen-tile-paint.py reports/tree-paint/dump.txt` writes `rust/crates/trs_world/src/draw/paint_settings.rs`
  (17 distinct settings; the tables index them).
- **Port:** `rust/crates/trs_world/src/draw/paint.rs`: `tile_settings`, `wall_settings`, `foliage_settings`,
  `cage_top_settings`, `pass_index`; `PAINT_PASSES` = 44 (the pass 44 is unreachable).
- **Gates:** `cargo test --release -p trs_world`: 54 passed (including `pass_index_is_vanillas_branches_for_every_paint`,
  `pass_44_is_not_reachable_and_the_wall_hack_is_only_for_paint_30`, `grass_paints_only_map_to_28_39_on_special_group_tiles`,
  and `lookups_equal_the_vanilla_dump`: `paint dump: 6776 rows equal`, bit for bit). Negative control: the branch test is the
  vanilla `Main.cs` 59974 written out, so a wrong branch fails it (the grass branch is covered by its own test).
- **Not made:** no `tools/tile-paint-status.json` (the test output is the gate; the 6,776-row comparison is the sweep).
- **Still open for later slices:** the settings are per tile type and style; the draw side (slice e) decides which draws get
  one (tiles and walls now; tree tops, branches and cage tops wait for their draws).

## 7g2 b status (2026-12-10): the CPU reference for the TileShader passes, PASS

- **The constant tables (found, not assumed).** The `.fxo` holds 45 `CTAB` tables. `tools/tile-shader-ctab.py` (new; writes
  `tools/tile-shader-status.json`, byte-equal on rerun) shows that CTAB k belongs to pass 44 - k: for every pass, the constant
  registers that the disassembly reads without a `def` are named by that pass's table. Only passes 28-39 read uniforms, and
  they read c0-c5, always the same map: c0 `leafMinHue`, c1 `leafMaxHue`, c2 `leafMinSat`, c3 `leafMaxSat`, c4
  `leafHueTestOffset`, c5 `invertSpecialGroupResult` (a float register, the bool stored as 1.0 or 0.0). The other 33 passes
  have only `def` constants, so the six settings never change their output. Assumption to check later: the bool's 1.0/0.0 encoding
  (vanilla's `SetValue(bool)` in FNA); the port uses 1.0 for `invertSpecialGroupResult` true.
- **The reference (`trs_present/src/shader_ref.rs`).** New ops: `cmp` (ps_2_0: `src0 >= 0 ? src1 : src2`, per component), `min`,
  `max`, `rcp` (scalar: the first component of the source), `frc`, `abs`; the source negation `-r0`. `LEAF_REGISTERS` and
  `LeafUniforms::apply` load the settings. `run_paint` is vanilla's paint stage: the colour input is white (the target draw
  uses `Color.White`), the output is clamped and rounded to 8 bits (`target_byte`).
- **Gates:** `TRS_TILE_ASM=$HOME/.cache/xnb-shaders/work-7g1b/TileShader.asm cargo test --release -p trs_present shader_ref`:
  9 passed (including `cmp_picks_by_the_sign_of_its_first_operand`, `source_negation_applies_after_the_swizzle`,
  `min_max_abs_frc_and_rcp`, `the_paint_stage_quantises_to_eight_bits`, `the_leaf_uniforms_load_the_registers_of_the_table`,
  and `tile_shader_passes_parse_and_pass_zero_is_the_identity`: all 45 passes parse; pass 0 is the identity on 8-bit texels).
  `tools/tile-shader-ctab.py`: PASS (45 passes; reverse order; one leaf map, equal to `LEAF_REGISTERS`; readers 28-39).
- **Negative controls:** a flipped `cmp` convention fails `cmp_picks_by_the_sign_of_its_first_operand` (it expects
  `[1, 20, 30, 40]`); a sign-bit test of `-0.0` fails the `-0.0` case (`-0.0 >= 0` is true, as IEEE gives it).
- **Not a comparison yet:** slice b has no port maths for the passes, so it cannot show a port mismatch; the GPU comparison
  against this reference is slice c. The reference is the only side here, and it is the disassembly's own operations.

## 7g2 d status (2026-12-10): the sprite parameters, the pass ids, and the 44 pass shaders built (order changed: d before c1-c3)

**Order change (recorded here):** the table's order was c1, c2, c3, then d. The GPU checks of c need the renderer's pipelines
for their passes and, for family B, the six settings in the sprite's parameters, so d goes first. Nothing changes in what each
slice checks.

- **The generator (c, the GLSL):** `tools/gen-tile-shader-glsl.py` writes all 44 passes (0-43) to
  `rust/crates/trs_render_vk/shaders/tile/pNN.frag`, from the same disassembly (`ops`: mov, mul, add, mad, min, max, abs, frc,
  rcp, cmp, texld from s0). The settings come from the sprite's parameters: c0-c3 in `v_params.xyzw` (location 2), c4-c5 in
  `v_params_b.xy` (location 3); a shader declares an input only when it reads it. The paint stage: v0 is white, the output is
  clamped and rounded to 8 bits, then the sprite's tint multiplies it (`sprite.frag`'s order). Generated, not edited.
- **Parameters:** `Sprite.params` is `[f32; 8]` (13 literal sites and the tests widened from 4); the instance is 160 bytes
  (`sprite.vert` locations 9 and 10; the layout test checks 160 and the new attribute). `HorizonClouds` still reads `params[0]`.
- **Pass ids:** `trs_render::shaders`: `ShaderId::tile(i)` = `ShaderId(2 + i)` for passes 0-43 (`TILE_PASS_NAMES`, `tile_pass_NN`),
  after `HorizonClouds` (id 1). The registry's next id for a mod is 46. `trs_render_vk`'s `pass_code()` builds all 45 pipelines
  (HorizonClouds and the 44); `build.rs` compiles `shaders/tile/` with naga and writes the pass list.
- **Gates:** `TRS_SHADER_ASM=$HOME/.cache/xnb-shaders/work-7g1b/PixelShader.asm TRS_REQUIRE_GPU=1 cargo test --release -p trs_render -p trs_render_vk -- --nocapture`:
  every target passes (trs_render 5, trs_render_vk 5, layout 1, smoke 9, horizon_gpu 1 with the same numbers as 7g1 d:
  `sprites 20, pixels 3840, exact 2931, within one 8-bit step 909, beyond one step 0, worst step 1: PASS`; the controls caught).
  Flag-off `world_snapshot` (The_Dope_Base, 2145,274 960x540 1 12:00) `cmp`-equal to `reports/tmp-7c/ws/base.png`.
  `cargo build --release -p trs_client -p trs_present -p trs_world`: clean.
- **Not yet:** no tile pass has a device check (c1-c3 are next), and no world sprite uses a tile pass (e). The 44 pipelines
  exist, and nothing selects them.

## 7g2 e and f status (2026-12-10): painted tiles and walls draw through their pass, behind TRS_PAINT=1

**e (commit f557a3c).** `trs_world::draw::paint` gained `PaintPass { pass, settings }`, `tile_paint(paint, type, style)` and
`wall_paint(paint, wall)` (the pass from `pass_index` with the settings of the tile or wall; `None` for paint 0, the
`paint & 31` test of `GetTileDrawTexture`). `DrawCmd` has a `paint` field (13 literal sites set `None`; tiles and walls
set it; liquid, the black tile and the outlines stay unpainted). Tree and palm styles come from the existing
`get_tree_biome` / `get_palm_tree_biome` (now `pub(crate)`). Tree tops, branches and cage tops are not set (blocked, below).
The client's `WorldView` reads `TRS_PAINT` once; `paint_sprite` maps a draw to `ShaderId::tile(pass)` and the six
settings in `params[0..6]`; without the flag every sprite is `ShaderId::NONE` with zero params, as before.
Tests: `a_painted_tile_carries_its_pass_and_settings` (stone paint 5 = pass 5; dirt paint 5 = pass 32),
`a_painted_wall_carries_its_pass` (wall paint 30 with the hacks = pass 43); trs_world 56 pass.
Flag-off `world_snapshot` (The_Dope_Base, 960x540): byte-identical to `reports/tmp-7c/ws/base.png`.

**f (synthetic check).** No vanilla capture was made: the 7g1 c probe does not read pixels back, so the flag-on
comparison with vanilla is not feasible yet. The check is in two parts: (1) `world_view::paint_tests::a_painted_block_maps_to_its_pass_and_settings`
runs a painted block through `draw_tiles` and `paint_sprite` and asserts the sprite's shader id and params; (2) the pixels
come from the device families (`tile_gpu.rs`, c1-c3), which render every pass over the same texture and settings the
sprite carries. A full DrawCmd-to-pixel device run is not written: it needs a headless frame of the world view, which is
the client play test (waits for the user's quiet machine).

## 7g2 blocked items (2026-12-10)

- Tree tops, branches and cage tops: vanilla draws them through the special draw path (plan 67's special draws), not the
  normal tile path, so they carry no paint yet.
- Pass 44 is unbound in vanilla (`ConvertPaintIdToTileShaderIndex` never selects it); it is not used.
- Coatings are not shader passes: Glow (1) is fullbright (plan 68 lighting), Echo (2) is the invisible-block alpha path.
- Open user decisions, not touched: the six 7e decisions, the sampler-1 decision. The bool encoding of
  `invertSpecialGroupResult` as 1.0 / 0.0 is an assumption to check against vanilla's float register.

## 7g2 c1-c3 status (2026-12-10): the device checks of the three families, PASS

`rust/crates/trs_render_vk/tests/tile_gpu.rs` (new): each family renders its passes on the device (the renderer's pipelines,
`ShaderId::tile(i)`) over the same 16 x 12 texture (varied channels, grey texels, alpha below 255), with the four vanilla
settings sets (`SETS`: the `TreePaintSystemData` values, a spread) and two tints; the expected pixel is the CPU reference
(`run_paint`: white colour input, 8-bit target) times the tint, rounded. Tolerance: one 8-bit step per channel; a pixel beyond
one step fails.

| family | passes | sprites | pixels | exact | within one step | beyond one step | worst | result |
|---|---|---|---|---|---|---|---|---|
| A | 0-27 (paint 31, paints 1-27) | 224 | 43,008 | 31,252 | 11,756 | 0 | 1 | PASS |
| B | 28-39 (grass; reads the settings) | 96 | 18,432 | 13,355 | 5,077 | 0 | 1 | PASS |
| C | 40-43 (paints 28-30; 43 wall hack) | 32 | 6,144 | 4,360 | 1,784 | 0 | 1 | PASS |

Controls (each caught): the texture shifted by one texel (A 40,320 pixels beyond one step; B 17,280; C 5,760); for family B
the settings zeroed (18,164 beyond one step); a sprite naming an unknown pass is not drawn and counted in `sprites_no_pass`.

Command: `TRS_TILE_ASM=$HOME/.cache/xnb-shaders/work-7g1b/TileShader.asm TRS_REQUIRE_GPU=1 cargo test --release -p trs_render_vk --test tile_gpu -- --nocapture --test-threads=1`.

**A bug the check found, and what was fixed:** the first run failed family A (26,700 pixels beyond one step, worst 255) and
family C. The cause was in the reference, not the shader: `LeafUniforms::apply` loaded the settings into c0-c5 of every pass,
and the passes 0-27 and 40-43 define c0-c5 with `def` (their own constants). Pass 2's `c0 = 0.5` was overwritten by
`leafMinHue`. Fixed in `shader_ref.rs`: a register the program defines is not loaded (the settings are read only by passes
28-39, which define none of c0-c5). The GPU was right; the failure lines (`pass 2 ... want 6 got 103`) showed it.

**Gates in this stop:** `cargo test --release -p trs_present shader_ref` with `TRS_TILE_ASM` set: 9 passed. The three families
ran in one commit (their tests are separate functions, so each has its own line).

## 7g1 c status (2026-12-10): the check harness, `HorizonClouds` PASS on the CPU reference

**Decision: the CPU route, not a headless capture.** Tried and read first: vanilla's `HorizonClouds` draws through
`NextHorizonRenderer.CloudsEnd` (Main.cs `DrawCloud` → `IHorizonRenderer`), with `GameShaders.Misc["HorizonClouds"]` set
with no `UseImage1` (DyeInitializer.cs 440). `MiscShaderData.Apply` binds sampler 1 only when an image was set, so sampler 1
is whatever the device last had bound: a device residual, not a value the pass or the C# sets. A capture would not give the
check its input, and the probe records draw calls without reading pixels back, so no capture was made. The reference is
vanilla's maths run on the CPU from the disassembly instead.

**The reference** (`rust/crates/trs_present/src/shader_ref.rs`, new): `PsProgram::from_disassembly` reads the block
`technique 0, pass 62, state 0 =` (object 62 = the pass's PixelShader, from the pass table) of the `PixelShader.asm` that
`tools/shader-inventory.py` writes. Instructions: `def`, `dcl`, `texld`, `mul`, `mov`, `add`, `mad`; any other opcode is an
error. The pass (disassembly, read): `texld r0, t0, s0`; `mul r0, r0, v0`; `mov r1.xy, c0.x` (c0.x = 0.5); `texld r1, r1, s1`
(so the sample is at (0.5, 0.5)); `mul r0, r0, r1.w`; `mov oC0, r0`. So `out = texel(s0) * v0 * a1`, the alpha `a1` on every
channel. The port's maths is `horizon_clouds_port`, with the same operations in the same order. Its GLSL is the same
expression (`shaders/horizon_clouds.frag`, 7g1 d).

**The check** (`rust/crates/trs_present/examples/shader_check.rs`, new): both sides get the same texel (a synthetic 16x12
texture, bilinear, wrap, the same sampler function), the same vertex colour (5 colours) and the same sampler 1, which falls
off from its centre value `a1` (`a1 = 0, 0.25, 0.5, 1`). The grid is 33 x 33 texture coordinates: **21,780 cases**.
Tolerance: **1e-6 absolute per channel**, and the 8-bit value (x * 255, rounded) equal.

| run | result |
|---|---|
| `cargo run --release -p trs_present --example shader_check -- ~/.cache/xnb-shaders/work-7g1b/PixelShader.asm HorizonClouds` | cases 21780, **mismatches 0**, max abs diff 0: **PASS** |
| negative control: port without the second alpha | mismatches 13068: caught |
| negative control: port takes the alpha from the texel | mismatches 17028: caught |
| negative control: port samples `s1` at (0, 0) | mismatches 13068: caught |
| `cargo test --release -p trs_present shader_ref` | 3 passed (broadcast and mask, the `HorizonClouds` shape, unknown opcode is an error) |

**Not covered, by design:** the sampler state of `s0` (both sides use the same sampler function; the real state is the
SpriteBatch's); the premultiplication of the vertex colour (the pass uses it as the draw gives it).

**User decision (new, needed before 7g1 e):** the value the port gives sampler 1 at (0.5, 0.5) for the cloud draw. Vanilla's
is the device residual (not reproducible from the pass). Options: (a) `1.0` (the pass then reduces to texel times vertex
colour, as the NOTES reading says; the cloud colour is then the vertex colour alone), or (b) measure what vanilla has bound
to slot 1 at the cloud draw (a probe change) and bind the same. Until the user decides, 7g1 e uses (a), behind the flag.

## 7g1 b status (2026-12-10): ScreenShader and TileShader extracted and disassembled, the inventory tool

**Route** (the `PixelShader` route, `~/.cache/xnb-shaders/NOTES.md`): `xnb-unlzx` (decompress), the EffectReader payload,
the fx_2_0 part from the version word `01 09 FF FE` (after the D3DX preamble), `vkd3d-compiler -x fx` (vkd3d 1.19). The
new tool `tools/shader-inventory.py` runs it (no shell; the external tools are passed by path). Input: the user's install
`Content/*.xnb` (read only; the same bytes as `~/.local/share/terraria-rs/Content`, checked with `cmp`). The work files stay
in `~/.cache/xnb-shaders/work-7g1b` (outside the repo). Validation: PixelShader gives 64 passes, the same as the notes.

| effect | XNB bytes (decompressed effect / fx part) | passes | profiles | technique | uniforms |
|---|---|---|---|---|---|
| PixelShader | 102,832 / 102,312 | **64** (`Technique1`) | `ps_2_0` 64, `vs_2_0` 6 | 21 declarations: 3 samplers, colours, opacity, saturation, rotation, time, source and target rectangles, direction, light source, image sizes, legacy armour rectangle and sheet size, `uShaderSpecificData`, `MatrixTransform` | see `tools/shader-inventory-status.json` |
| ScreenShader | 43,496 / 43,272 | **27** (`Technique1`) | `ps_2_0` 27 | 26 declarations: 4 samplers, colours, screen resolution and position, target, direction, opacity, time, intensity, progress, image sizes and offsets, scene size and offset, saturation, source rectangle, zoom, `bool uMultiChunkScene`, `uShaderSpecificData` | |
| TileShader | 34,052 / 33,684 | **45** (`Technique1`) | `ps_2_0` 45 | 8 declarations: sampler `s0`, `Epsilon`, `leafMinHue`, `leafMaxHue`, `leafMinSat`, `leafMaxSat`, `leafHueTestOffset`, `bool invertSpecialGroupResult` | |

The pass counts equal the raw `pass` lines of each disassembly (64, 27, 45). Pass names: PixelShader 0-63 (`Default`,
`ColorOnly`, the `Armor*` dye passes, `ForceField`, `WaterProcessor`, `HallowBoss`, `MagicMissile`, `FinalFractal`,
`MaskedFade`, `RainbowTownSlime`, `HorizonClouds` at 58, `LitNature`, `Aurora`, `StormLightning`, `LensFlare`, `MouseItem`;
the name `ArmorPlaid` is used twice, at 19 and 21). ScreenShader 0-26 (`Default`, `OverlayGlow`, `FilterColor`,
`FilterInvert`, `FilterMoonLord`, `FilterGraveyard`, `FilterSepia`, `FilterNoir`, `FilterTower`, `MonoFix`,
`FilterBloodMoon`, ..., `FilterCRT`). TileShader 0-44 (`Pass1` to `Pass45`: unnamed, so the names come from the C# that
selects them, 7g2). The full lists are in `tools/shader-inventory-status.json` (written from the tool's output).

**Shape for later slices:** the tile shader's passes are not named, the screen shader's are (7g5), the pixel shader's
dye passes are for 7g3, and `HorizonClouds` (58) is the 7g1 e pass. Vanilla's effects read `uImage0..3`, `uColor`, and the
other uniforms; the C# that sets them is in `Graphics/Shaders` (7g setup).

**Gates:** the three pass counts match the raw `pass` lines of the disassembly (64, 27, 45); a rerun into a second folder
gives byte-equal JSON and disassembly for all three files (`cmp`).

## 7g1 a1-a2 status (2026-12-10): the batch blend in the recorder, the port's blend field, runs m1/m2

**a1, the recorder.** `tools/rewriter` (draw-record mode): each `SpriteBatch.Begin` statement of the target files (any
method) becomes `{ DrawRecorder.SetBlend(<blendState>); Begin(...); }`, each `End` `{ DrawRecorder.SetBlend(null); End(); }`.
`Utils.cs` joins the targets: `Utils.DrawLaser` and `Utils.DrawNotificationIcon` are in scope (their `SpriteBatch.Draw`
calls are rewritten, 4 sites). Applied to the gitignored `host/`: 252 edits in 3 files, 0 MANUAL; a second run: 0 edits.
`DrawRecorder.CurrentBlend` is set by `SetBlend` (`alpha`, `additive`, `multiply` = the `_multiplyBlendState` of Main.cs
27952-27963, `other:<src>/<dst>/<fn>`, `none` after an End, `unset` before any batch) and each JSON row carries `"blend"`.
The canonical text the digests use does not change, so the background digests are unaffected.
The probe's own sweep batch (`DrawRecordProbe.cs`, `AlphaBlend`, the batch `DrawProjectiles` opens; that file is not
rewritten) is tagged with `SetBlend` in both sweeps. Without the tag 340k projectile rows and 32k NPC rows read `unset`.

**a2, the port and the comparers.** `proj_sweep_check` and `npc_sweep_check` print `"blend"` (`Blend::Alpha` as `alpha`,
`Blend::Additive` as `additive`). `tools/proj-sweep-compare.py` and `tools/npc-draw-compare.py` (`FIELDS`, which the NPC sweep
comparer reuses) compare `blend`. The projectile comparer lists the vanilla non-alpha blends of each type in its notes,
whatever the port draws.

**Runs (new letters, the probe rebuilt; `build-draw-probe.sh` errors=0):** projectile `m1`, `m2` (`run-proj-probe.sh`), NPC
`m1`, `m2` (`run-probe.sh`). Each pair is `cmp`-equal (records). Records: projectile blends `alpha` 355,557,
`multiply` 24 and `additive` 8, all from `DrawProj_LightsBane` (974); NPC `alpha` 33,172 (no non-alpha draw). The sweep
throws are the same as before: projectile 11 `sweep-throw` lines (456, 908, 995), NPC 24. The seven laser and
notification-icon types now have recorded draws: `DrawLaser` 2,060 rows and `DrawNotificationIcon` 3 rows, all `alpha`
(466, 580, 632, 642 and 1093, 1112, 1118); the port still has no path for them (NO_PORT_PATH, their routes unchanged).

**Counts before and after (the same numbers, the status files unchanged):**

| sweep | before (7d7 runs, old comparer) | after (m1/m2, blend compared) |
|---|---|---|
| projectile `proj-check.sh` | types 1136, PASS 1092, DRAW 0, NO_PORT_PATH 44, THROWS 3, UNSTABLE 0 | the same (`V1=m1 V2=m2 ... proj-check.sh g1a2p`) |
| NPC `check.sh` | types 697, PASS 685, DRAW 0, NO_PORT_PATH 8, THROWS 4, UNSTABLE 0 | the same (`V1=m1 V2=m2 ... check.sh g1a2n`) |

The projectile compare text differs from the pre-change text in one line: 974's note now reads `vanilla blend additive x8,
multiply x24`. The NPC compare text is identical. Additive or multiply mismatches for a port path: none (974 has no port path,
and the listing above is its note). `tools/proj-sweep-status.json` and `tools/npc-sweep-status.json` are unchanged.

## 7f1a status (2026-12-08): the background probe sweep, the tooling, two identical vanilla runs

**Probe** (`csharp/spike/headless/DrawRecordProbe.cs`, `ProbeBgSweepAll`, `BG_SWEEP_ALL=1`, built by `tools/build-draw-probe.sh`):
vanilla's background state, ticked by vanilla's own code, 40 ticks per state, one `[bg-state]` line per tick. Each tick runs in
vanilla's order: `DoUpdate_AnimateBackgrounds` and `Cloud.UpdateClouds`, then `DrawBG` (the style pick and transitions,
`UpdateBGVisibility_BackLayer` / `_FrontLayer`, `SetBackgroundOffsets` and the surface draws, inside the Begin/End its caller uses,
Main.cs 63473) and then `DrawBackground` (the underground style pick, the surface transition and the underground layers) in its own
Begin/End. The states are the cross product of:

| Axis | Values |
|---|---|
| Time of day | dawn (`dayTime`, time 0), noon (27000), dusk (50400), midnight (night, 16200) |
| Camera depth (screen top, tile row) | space 20, surface 150, underground 200, cavern 300, underworld `maxTilesY - 120` (`worldSurface` 150 and `rockLayer` 230 fixed) |
| Zone set (`Main.PlayerSceneMetrics`) | forest, desert, snow, jungle, corruption, crimson, hallow, beach, glowshroom, underground desert |
| Camera column (tiles) | 150, 320, 600 (against the fixed `treeX` 250/400/550 and `caveBackX` 200/400/600/800) |

That is **600 states** (4 x 5 x 10 x 3), **24,000 ticks**. Per state, reset to vanilla's start: the forest sets (`WorldGen.setBG`
0, 10, 11, 12 to style 0), `jungleBG` and `hallowBG` 0, `bgStyle` 0, `bgDelay` 0, `instantBGTransitionCounter` 2, the underground
style 0, the alpha layers 0, `ColorOfTheSkies` (90, 120, 200), `Lighting.GlobalBrightness` 1, `resetClouds` set, `Main.rand` seeded
`20261209 + state`. Every background sheet is loaded up front with `LoadBackground` (as the world load does: it fills
`backgroundWidth`, which `DrawBG` reads at its start). Each `[bg-state]` line carries the label (time, depth, zone set, column),
`pref` (`GetPreferredBGStyleForPlayer`), and these fields (the record): `bgStyle`, `bgDelay`, `instantBGTransitionCounter`,
`backgroundLayerTransitionSpeed`, `undergroundBackground`, `oldUndergroundBackground`, `ugBackTransition`, `bgAlphaFrontLayer[16]`,
`bgAlphaFarBackLayer[16]`, `bgTopY`, `bgStartX`, `bgStartY`, `bgScale`, `bgParallax`, `bgWidthScaled`, `bgScroll`, `treeMntBGSet1..4`
(the forest animation), `_drawBackground_backTexture[7]`, `_drawBackground_oldBackTexture[7]`, `ColorOfTheSkies`,
`ColorOfSurfaceBackgroundsModified` and `...Base`, `globalBrightness`. The probe sets `ignoreErrors = false`, so a background
exception shows as a `[bg-throw]` line instead of being swallowed. `DRAW_RECORD` is not set: the state is the record.

**Run**: `reports/tmp-7c/bin/run-bg-probe.sh <label>` (new file; run folder `reports/tmp-7c/probe-bg`, a copy of the `probe-sweep`
layout with the new `Terraria.exe`). The 600 states run in **six slices of 100**, one process each (`BG_SWEEP_FROM` / `BG_SWEEP_TO`,
each state is seeded and reset alone). A single process dies with SIGSEGV inside FNA's draw call after about 550 states (the draw
state accumulates across states; the tail 552-600 alone runs clean); the slices are concatenated in order into
`bg-sweep-<label>.log`. The slices and the tail agree line for line (1,920 of 1,920 tail lines, after the `LoadBackground` fix).

**Checker**: `rust/crates/trs_present/examples/bg_sweep_check.rs` (reads the log: the census of states, ticks, throws, the fields,
the `missing` count, the value histograms of the style fields, a sample). It does not compare and it does not check the port: the
port's background state (7f1b) is not here yet. `tools/bg-sweep-compare.py <run 1> <run 2> [--json OUT]` compares the `[bg-`,
`[sweep]` and `[tex-size]` lines of two vanilla runs byte for byte. `reports/tmp-7c/bin/bg-check.sh <label>` runs both (V1/V2
default p1/p2). Status file `tools/bg-sweep-status.json`. (The 7d1 compare script is not copied: it reads draw records that the
background sweep does not write; the new script is short and says so.)

| Check | Result |
|---|---|
| C# build (`tools/build-draw-probe.sh`) | 0 errors, 714 warnings (the same host sources as 7d) |
| Vanilla runs p1, p2 (six slices each) | 600 states, 24,000 ticks, 0 throws, each log 18,384,464 bytes |
| Two runs | **byte-identical** (`cmp`); `bg-sweep-compare.py`: identical yes |
| Slice independence | the tail 552-600 alone equals the same lines of the sliced run (1,920 of 1,920) |
| Census (`bg_sweep_check`) | 31 keys in every tick (5 of them the labels), 0 `missing`; `bgStyle` values seen 0-4, 6-10 and 12 (5 and 11 are not reached by these zone sets); `undergroundBackground` 2-5, 11, 18 |
| `trs_present` tests | `cargo test --release -q -p trs_present`: 206 passed |
| Port side | none yet (7f1b). Nothing is marked PASS. |

**Findings while building it (probe only; no game code changed):**
- `host/Terraria/Main.cs` prints `REFUGB` (in `DrawBackground`) and `Cloud.cs` turns on `UnifiedRandom.TraceSamples` (`RNGS` lines)
  during the cloud reset. The probe runs host code, so the log holds these lines (deterministic; about 18 MB per run).
- `SkyManager.Instance["Martian"]` is read by `DrawSurfaceBG` (Main.cs 60667); the probe registers that one sky. The full registry
  is 7f7a.
- `NextHorizonRenderer` needs the `HorizonClouds` shader (7g1). The probe uses vanilla's `EmptyHorizonRenderer`, which draws nothing;
  the cloud and sky state does not depend on it.
- `LoadTextures` stops at its minimap step in the probe (as in the 7d1 sweep); the background, cloud and star sheets load before it.
- `Main.cloud[]` is filled at Main.cs 6866 in vanilla; the probe fills it too (the cloud draw read null entries before).

## Handoff (after 7f1a)

**What the probe records**: the background state of vanilla per tick (styles and their transitions, the alpha layers, the
offsets and scales, the forest animation sets, the underground style and its transition, the sky colours that the background
reads, and the brightness `DrawBackground` writes), over 600 states (times of day, depths, zone sets, camera columns) and
24,000 ticks. Two vanilla runs agree byte for byte.

**Inputs the client lacks, for 7f2** (what the 7f1a state code reads; the sweep sets each one, the client has none of them yet):
- The local player's zone flags (`SceneMetrics`: `ZoneBeach`, `ZoneCorrupt`, `ZoneCrimson`, `ZoneHallow`, `ZoneJungle`,
  `ZoneSnow`, `ZoneDesert`, `ZoneGlowshroom`, `ZoneUndergroundDesert`, and the zone set's others) and the tile counts they come
  from (`EvilTileCount`, `BloodTileCount`, `HolyTileCount`, `SnowTileCount`, `JungleTileCount`, `HoneyBlockCount`). Vanilla's
  `GetPreferredBGStyleForPlayer` and `DrawBackground_PickUndergroundBackgroundStyle` read these. The player-side scene metrics are
  simulation state, so this is a snapshot question.
- The world's background ids (`WorldGen.treeBG1`, `treeBG2`, ..., `corruptBG`, `jungleBG`, `hallowBG`, `crimsonBG`, `snowBG`,
  `mushroomBG`, `oceanBG`, `underworldBG`, `cloudBG`; the `Main.treeMntBGSet*` and the other `*BGSet` arrays follow from them
  through `setBG`) and the world header rows (`worldSurface`, `rockLayer`, `maxTilesY`, `maxTilesX`), the cave columns
  (`caveBackX`, `caveBackStyle`), and `treeX` (the forest columns). These come from the world file, not the snapshot.
- The sky colours (`ColorOfTheSkies` and the two surface colours): set by `SetBackColor` (ported in plan 68); the sweep fixes them,
  so 7f2 must carry the real values, not the probe's (90, 120, 200).
- The cloud state (`Main.cloud[]`, `resetClouds`) and the wind (`Main.WindForVisuals`, read by `Cloud.UpdateClouds`). The sweep
  leaves the wind at its default; 7f2 needs both as inputs.
- Not read by the 7f1a functions (for later steps): the moon and its phase, rain and snow, the events (`invasionType` is read by
  `DrawSurfaceBG` through `SkyManager.Instance["Martian"]`, so it is needed by 7f7a), `gameMenu` (the menu's own style branch).

**What 7f1b needs** (the Rust background state machine: the style picks `GetPreferredBGStyleForPlayer` and
`DrawBackground_PickUndergroundBackgroundStyle`, `DrawBackground_UpdateBackgroundStyles`, the transitions and the visibility
layers `UpdateBGVisibility_*` and `DrawBG_HandleBackgroundTransition` / `DrawBG_ModifyBGFarBackLayerAlpha`, `SetBackgroundOffsets`,
the animation `DoUpdate_AnimateBackgrounds_*`): a port of the state fields above, fed by the 7f2 inputs. Check: `bg_sweep_check` (a
state checker to be added beside it) compares the port's fields with the `[bg-state]` lines tick by tick, per state; the compare
of the two vanilla runs stays as the gate for the probe itself. The 7f1b check should report the states, the ticks, and the fields
that differ, with the first differing tick; nothing is marked PASS until it matches. The draws of `DrawBG` and `DrawBackground`
(the sprite parts) are 7f3-7f6; 7f1b does not draw.

**Open for the user**: nothing decided here. The background state is ported as vanilla, and the probe's stand-ins above (the
empty horizon renderer, the one sky entry, the fixed sky colours) stay until 7f2 and 7f7a replace them.

**Commit**: local only, explicit paths (the probe, the two run scripts, the checker, the compare script, the status file, this
plan). Nothing pushed.

## 7f1b status (2026-12-08): the background state machine, the state part

**Port** (`rust/crates/trs_present/src/bg_state.rs`, in vanilla's float and branch order, state only): `DoUpdate_AnimateBackgrounds`
(`animate_backgrounds`), `DrawBG` (`draw_bg_state`: the colour copy, `DrawBG_HandleBackgroundTransition`, the instant transition, and
`UpdateBGVisibility_BackLayer` / `_FrontLayer` with `DrawBG_ModifyBGFarBackLayerAlpha` and the desert-variant swap), `GetPreferredBGStyleForPlayer`
(`get_preferred_bg_style`), `DrawBackground` (`draw_background_state`: the underground transition, `DrawBackground_PickUndergroundBackgroundStyle`,
`DrawBackground_UpdateBackgroundStyles`, and the brightness the call leaves, 53966). Inputs are explicit: `Scene` (zones, tile counts,
thresholds), `BgWorld` (world rows, cave and tree columns, style variants, `treeBG1..4`, desert variant sets, `BackgroundEnabled`), `Screen`.
`tick()` runs them in the probe's order. It does not draw.

**Checker**: `rust/crates/trs_present/examples/bg_sweep_check.rs --port OUT.json` runs the port over the same 600 states x 40 ticks as the
probe, with the inputs rebuilt from each state's label (the probe's reset, `maxTilesY` 2401 = the default with no world, the forest sets
reset to style 0, the animation counters restart at each 100-state slice as the probe's six processes do), and compares every recorded field
per tick with the `[bg-state]` line of `bg-sweep-p1.log`. f32 fields compare bit for bit (parsed as f32). Script: `reports/tmp-7c/bin/bg-port-check.sh`
(new file). Status: `tools/bg-sweep-status.json` (per-state counts and the failing fields).

| Check | Result |
|---|---|
| Ported fields (20: `pref`, `globalBrightness`, `bgStyle`, `bgDelay`, `instantBGTransitionCounter`, `backgroundLayerTransitionSpeed`, `undergroundBackground`, `oldUndergroundBackground`, `ugBackTransition`, `bgAlphaFrontLayer`, `bgAlphaFarBackLayer`, `bgScroll`, `treeMntBGSet1..4`, `_drawBackground_backTexture`, `_drawBackground_oldBackTexture`, `ColorOfTheSkies`, `ColorOfSurfaceBackgroundsBase`) | **480,000 of 480,000 field-ticks equal** (600 states, 40 ticks) |
| Not ported (7: `bgTopY`, `bgStartX`, `bgStartY`, `bgScale`, `bgParallax`, `bgWidthScaled`, `ColorOfSurfaceBackgroundsModified`) | 168,000 field-ticks FAIL (reason: not ported) |
| States with every ported field equal on all 40 ticks | **600 of 600** (`ported_ticks_ok`) |
| States PASS (all fields) | **0 PASS, 600 FAIL** (every state is FAIL on the geometry fields) |
| `cargo build --release -p trs_present` | 0 errors |

**Counts line**: states PASS 0 / FAIL 600 (all 600 states have the state part equal, 0 of them fully equal); field-ticks ported 480,000 PASS / 0 FAIL; not ported 168,000 FAIL.

## Handoff (after 7f1b)

**Not ported, and why**: the seven geometry fields. Vanilla writes them inside the draws, so the state part cannot give them without the draw
code's control flow: `DrawSurfaceBG` (Main.cs 60628-62300: the cloud background with `cloudBGAlpha` and `cloudBGX`, the mountain layers,
the Hallow and Crimson and Snow and Desert sets, the forest, the sky and the horizon calls), `SetBackgroundOffsets` (61729), and the layers
of `DrawBackground` (53971-56200: `DrawBackground_DrawMagmaLayer`, `_DrawRockLayer`, `_DirtBackground`, `_SurfaceTransitionBackground`,
`_DrawMagmaTransition`, which write `bgTopY`, `bgStartX`, `bgStartY`, `bgLoopsY`). `OldDrawBackground` (the `BackgroundEnabled` false path) and
the `gameMenu` branches are not ported either. The cloud state (`Main.cloud[]`, `resetClouds`, the wind) is also needed by the surface draw.

**What 7f1b-geo needs** (the next sub-step, to split as the big-step rule says, e.g. the surface draw, then the layers): the port of those
functions' state writes with the draws removed, reusing `Screen`, `Scene`, `BgWorld`, and the sheet sizes (`backgroundWidth`/`backgroundHeight`,
which the sweep reads from the sheets; the port needs them as an input from the 7f2 snapshot, or a table of the sheet sizes). The checker
already reports the seven fields; they become PASS when their writes match.

**What 7f1c needs**: nothing from 7f1b beyond `tick()` and `BgState`; the client layer (`TRS_BG=1`) draws with the state, and the geometry
is still needed to draw the surface. 7f2 needs the inputs listed in "Handoff (after 7f1a)" (the zone flags and tile counts, the world's
background ids, the cave and tree columns, the sky colours, the cloud and wind state).

**Open for the user**: nothing decided here. Whether the 7f1b-geo sub-steps are split as the big-step rule suggests is the user's call (the
draw state is about 2,300 lines of C# with the draws in them).

**Commit**: local only, explicit paths. Nothing pushed.

## 7f1b-geo status (2026-12-08): the surface geometry (`DrawBG` prelude, `DrawSurfaceBG`, `SetBackgroundOffsets`)

**Split.** The handoff named 7f1b-geo as the surface draw and then the layers, and the big-step rule (split, then stop) applies: this stop
is the surface part. The `DrawBackground` layers (53971-56200) are the next sub-step; they write `bgTopY`, `bgParallax`, `bgStartX`,
`bgStartY` and `bgLoopsY` after `DrawBG` in every tick, so the 7 fields' final values stay FAIL until they are ported.

**Probe** (`csharp/spike/headless/DrawRecordProbe.cs`, `ProbeBgSweepAll`, the same run as before with two new kinds of line; the
`[bg-state]` lines are byte-identical to 7f1a's): `[bg-size] <index> <width> <height>` once per process (the sheet sizes that
`LoadBackground` fills, 344 entries), and `[bg-surface] <label> t=<tick>` between `DrawBG` and `DrawBackground` with the 7 fields, the
cloud state (`cloudBGAlpha`, `cloudBGX`), `scAdj`, and the inputs the surface reads (wind, day rate, `atmo`, cloud alpha, the sheet ids of
`treeBGSet1..4`, `cloudBG`, `snowMntBG`, `oceanBG`, `background`, the `*BG` arrays, the desert variant sets, `WorldGen`'s scalars, the
allow-sky-movement flag, `processCloudAlpha`). Build: `tools/build-draw-probe.sh` (0 errors, 714 warnings, as before). Run:
`reports/tmp-7c/bin/run-bg-probe.sh p3` and `p4` (six slices each): both 50,076 lines, `cmp` byte-identical; `bg-sweep-compare.py`: identical yes.

**Port** (`rust/crates/trs_present/src/bg_surface.rs`, literal in vanilla's float and branch order, state writes only; the sprite draws are
removed): `draw_bg_prelude` (`DrawBG` 65360 before its transitions: `scAdj` by `compute_sc_adj` (`ComputeScAdj`), `bgScale = 1`,
`bgWidthScaled` from `treeMntBGSet1[0]`, the colour copy), `draw_surface_bg` (`DrawSurfaceBG` 60628: the cloud background with `cloudBGAlpha`
and `cloudBGX`, `DrawSurfaceBG_BackMountainsStep1` / `Step2`, the front layers of the forest sets, corruption, desert, jungle, hallow, snow,
crimson, mushroom and the good/evil desert swaps, and the fog), with `set_background_offsets` (61729) and `layer_y_offset` (61082).
`bg_offsets_table.rs` is generated from the C# text by `tools/gen-bg-offsets.py` (73 cases, 87 `case` labels, the same set of ids; the
literals are copied, not retyped). `ieee_remainder` is the exact `fmod`-based `Math.IEEERemainder`. The colour multiply is XNA's (`trunc`
then clamp, as `trs_world::draw::color_mul`).

**Checker** (`rust/crates/trs_present/examples/bg_sweep_check.rs --port OUT.json`): per tick, in vanilla's order (`animate_backgrounds`,
`draw_bg_prelude`, `draw_bg_state`, `draw_surface_bg`, `draw_background_state`), the surface's 10 fields (the 7 plus `cloudBGAlpha`,
`cloudBGX`, `scAdj`) are compared with the `[bg-surface]` line, bit for bit (f32 and f64 from their text), and the 7 are compared with the
final `[bg-state]` line. The cloud state carries from state to state and from tick to tick, reset at the 100-state slices as the probe's
processes are; the per-state `rand` is `UnifiedRandom(20261209 + sn)`.

**Stand-ins (stated, not hidden):**
- `bgStartX` and `bgStartY` at the start of `DrawBG` are the values `DrawBackground`'s layers left on the previous tick. The surface does not
  write them in every branch, so the checker supplies the previous tick's vanilla final values for them until the layers are ported. Every
  other write in the surface is the port's own; the check counts it as such.
- The world's ids and the frame's inputs (the wind, the day rate, `atmo`, the sky's cloud alpha, the desert variant sets) are read from the
  probe's `[bg-surface]` line, as the sweep's inputs. They are inputs, not compared outputs; the 7f2 snapshot must carry the real ones.
- `Cloud.resetClouds` and `Cloud.UpdateClouds` (they draw `Main.rand` before `DrawBG`) and the mushroom's colour draws: the three `rand.Next`
  of each mushroom pass change only local colours in vanilla, never a recorded field, so the surface check does not depend on them. They
  matter to the sprite draws (7f3-7f4) and are not ported here.

| Check | Result |
|---|---|
| Surface fields (`bgTopY`, `bgStartX`, `bgStartY`, `bgScale`, `bgParallax`, `bgWidthScaled`, `ColorOfSurfaceBackgroundsModified`, `cloudBGAlpha`, `cloudBGX`, `scAdj`) | **600 of 600 states PASS, 24,000 of 24,000 ticks, 0 field-ticks failing** (the glowshroom layer, alpha 0.8-1 on 2,400 ticks, included) |
| Final 7 fields (after `DrawBackground`) | 0 of 600 states PASS; the field-ticks that fail: `bgTopY` 24,000, `bgParallax` 24,000, `bgStartX` 18,424, `bgStartY` 16 (the layers' writes); `bgScale`, `bgWidthScaled` and `ColorOfSurfaceBackgroundsModified` equal on every tick |
| States: 20 ported state fields (7f1b) | 480,000 of 480,000 field-ticks equal, unchanged by this step |
| `cargo build --release -p trs_present` | 0 errors, no warnings in the new modules |

**Counts line**: states PASS 0 / FAIL 600 (final, after `DrawBackground`; the state part and the surface part are equal in all 600); surface
PASS 600 / FAIL 0; field-ticks: surface 240,000 PASS / 0 FAIL (10 fields); final not ported: `bgTopY` 24,000 FAIL, `bgParallax` 24,000 FAIL,
`bgStartX` 18,424 FAIL, `bgStartY` 16 FAIL.

Test run: `cargo test --release -q -p trs_present -p trs_client -p trs_world` (rust/): every test binary ok, 0 failed (27, 206 and 49 passed; the 206 is `trs_present`, as in 7f1a).

## Handoff (after 7f1b-geo)

**Not ported, and why:**
- The `DrawBackground` layers (Main.cs 53971-56200): `DrawBackground_SurfaceTransitionBackground`, `_DirtBackground`, `_DrawRockLayer`, `_DrawMagmaLayer`,
  `_DrawMagmaTransition`, `_DrawUnderworldBlackBox`. They write `bgTopY`, `bgParallax` (`caveParallax`), `bgStartX`, `bgStartY`, `bgLoopsY`, and
  they draw `Main.rand` in places (check each). This is the 7f1b-geo-layers sub-step: it is what turns the 7 final fields to PASS, and it is
  where the `bgStartX`/`bgStartY` stand-in in the checker goes away.
- `OldDrawBackground` (`BackgroundEnabled` false) and the `gameMenu` style branches of `DrawBG` (the sweep has `gameMenu` false; the surface code
  has the `gameMenu` branches ported, the style branch is not).
- `Cloud.resetClouds` / `Cloud.UpdateClouds` (the rand stream before `DrawBG`), needed by the sprite draws of the clouds (7f3).
- `UpdateOceanWaterLineForAmbience` (writes the ambience cache, not a recorded field): the ambience step.
- The sprite draws of all of the above (7f3-7f4), the sky draws (`SkyManager`, `HorizonRenderer`), `DrawChangeOverlay`, `GetBackgroundRect`
  (the frame and the animation counters of the draws).

**What 7f1c needs**: `draw_bg_prelude`, `draw_bg_state`, `draw_surface_bg` and `draw_background_state` (in that order per tick) with `SurfaceGeo`
(the carried geometry and cloud state), `SurfaceEnv`, `SurfaceIds` and `SheetSizes`. The client's inputs for 7f2 are: the sheet sizes (from the
content loader, the same numbers as the probe's `[bg-size]` lines), the world's background ids (`Main.corruptBG` etc. and `WorldGen`'s scalars),
the day rate, wind, `atmo`, the sky cloud alpha, the cloud alpha and the fog's graveyard intensity, the mouse-text colour, and the zone flags (the
`BgState`/`Scene` inputs of 7f1b). `bgStartX`/`bgStartY` at the start of each tick come from the layers' port, not from the snapshot.

**Open for the user**: nothing decided. The stand-ins above are the checker's, not the client's; the client needs the layers before it can draw the
surface (`TRS_BG=1`) with the vanilla geometry.

**Commit**: local only, explicit paths (the probe, the generator, the two new modules, the lib entry, the checker, the wrapper script, the
status file, this plan). Nothing pushed.

## 7f1b-layers status (2026-12-08): the `DrawBackground` layers' state writes

**Scope.** The layers (Main.cs 53971-54916: `DrawBackground_DrawMagmaLayer`, `GetRockTransitionPoint`, `DrawBackground_DrawRockLayer`,
`DrawBackground_DrawMagmaTransition`, `DrawBackground_DirtBackground`, `DrawBackground_SurfaceTransitionBackground`; the underworld black box
only draws). `OldDrawBackground` (55236-56290, `BackgroundEnabled` false) is outside the sweep and not ported; the brief's 56200 bound
was the end of that code. Port: `trs_present::bg_layers` (`draw_background_layers`, `get_rock_transition_point`), literal in vanilla's float and
branch order, with the draw loops removed (they write no state). The writes live in `SurfaceGeo` (carried across ticks as vanilla's statics):
`bgTopY`, `bgParallax` (double), `bgStartX`, `bgStartY`, `bgLoops`, `bgLoopsY`, and the new `hell_black_box_bottom`.
The magma layer's first block reads the carried `bgParallax` (not `caveParallax`), as vanilla does; the port keeps that.

**Probe additions** (additive; `DrawRecordProbe.cs`): `[bg-surface]` gains `drawToScreen`, `offScreenRange`, `caveParallax`, `camScaledX`,
`camScaledY` (the layers' inputs that were not recorded: `drawOffset`, the dirt layer's `Camera.ScaledPosition.Y`); `[bg-state]` gains
`bgLoops`, `bgLoopsY`, `hellBlackBoxBottom`. Build `tools/build-draw-probe.sh` (0 errors, 714 warnings, as before); run
`reports/tmp-7c/bin/run-bg-probe.sh p5` and `p6`. The first run (p5) had slice 200-300 stop after 84 states (584 of 600 in the log); the rerun
was clean (600 states, 24,000 ticks, 0 throws). p5 and p6 are byte-identical (`cmp`), and the checker's reports are byte-identical too.

**Checker**: the stand-in is gone. `bgStartX`/`bgStartY` are carried by the port's own geometry from tick to tick (reset at the 100-state
slices, as the probe's processes are). The layers run after `draw_background_state` each tick (equivalent: they read the style update's
`_drawBackground_*Texture` and `ugBackTransition`, and `draw_background_state`'s last write is the brightness, which they do not read).

| Check | Result |
|---|---|
| Port states (20 state fields and the 10 surface fields, the final 10 at `DrawBackground`'s end) | **600 of 600 PASS**, 24,000 of 24,000 ticks, 0 field-ticks failing |
| Surface fields (`bgTopY`, `bgStartX`, `bgStartY`, `bgScale`, `bgParallax`, `bgWidthScaled`, `ColorOfSurfaceBackgroundsModified`, `cloudBGAlpha`, `cloudBGX`, `scAdj`) | 600 of 600 PASS, 0 field-ticks failing |
| Final fields (`bgTopY`, `bgStartX`, `bgStartY`, `bgScale`, `bgParallax`, `bgWidthScaled`, `ColorOfSurfaceBackgroundsModified`, `bgLoops`, `bgLoopsY`, `hellBlackBoxBottom`) | 600 of 600 PASS, 0 field-ticks failing (the previous 24,000 / 24,000 / 18,424 / 16 failures are gone) |
| State fields (20 of them, 7f1b) | unchanged, 480,000 of 480,000 field-ticks equal |

**Counts line**: states PASS 600 / FAIL 0 (port, final); surface PASS 600 / FAIL 0; field-ticks: final 0 FAIL of 240,000 (10 fields), surface 0
FAIL of 240,000 (10 fields), state 0 FAIL of 480,000 (20 fields). Per field: none failing.

Test run: `cargo test --release -q -p trs_present -p trs_client -p trs_world` (log: `reports/tmp-7c/probe-bg/cargo-test-7f1b-layers.log`; see the
result: every test binary ok, 0 failed (27, 206 and 49 passed; the 206 is `trs_present`).

## Handoff (after 7f1b-layers)

**Not ported, and why:**
- `OldDrawBackground` (`BackgroundEnabled` false): a different path, not in the sweep; needed only if the client disables the background.
- `DrawBackground_DrawUnderworldBlackBox`, and the draws of all the layers (sprite draws, 7f3-7f4): they write no recorded state. The
  black box reads `hellBlackBoxBottom`, which is now carried.
- `Cloud.resetClouds` / `Cloud.UpdateClouds` (rand stream before `DrawBG`, 7f3), `UpdateOceanWaterLineForAmbience` (ambience cache), the
  `gameMenu` style branch of `DrawBG`, and the sky draws (`SkyManager`, `HorizonRenderer`): unchanged from 7f1b-geo.

**What 7f1c needs**: the per-tick order `animate_backgrounds`, `draw_bg_prelude`, `draw_bg_state`, `draw_surface_bg`, `draw_background_state`,
then `draw_background_layers` (`bg_layers`), with `SurfaceGeo` carried across ticks, `LayerEnv` (`caveParallax`, `drawToScreen`,
`offScreenRange`, `Camera.ScaledPosition.Y`), `SheetSizes`, and the inputs of 7f1b-geo. The client's `drawToScreen` and `offScreenRange` come
from the world view (the probe's values: `drawToScreen` false, `offScreenRange` 200, `caveParallax` 0.88, zoom 1 so `ScaledPosition` = `screenPosition`);
the 7f2 snapshot must carry them with the real values.

**Open for the user**: nothing decided. The probe's `caveParallax` and `Camera.ScaledPosition` are the sweep's fixed values (no options-menu
change is in the sweep); the client's live values come with 7f2.

**Commit**: local only, explicit paths (the probe, the new `bg_layers.rs`, `bg_surface.rs`, `lib.rs`, the checker, `tools/bg-sweep-status.json`, this plan).
Nothing pushed.

## 7f1c status (2026-12-08): the client background layer behind `TRS_BG=1` (state held, not drawn)

**Scope.** The client runs the ported state machine per client tick in the Handoff's order (`animate_backgrounds`,
`draw_bg_prelude`, `draw_bg_state`, `draw_surface_bg`, `draw_background_state`, `draw_background_layers`) and holds the state
and the surface geometry. Module `trs_client::background` (`Background`, `BgInputs`, `load_sheet_sizes`); wired into the native
client (`main.rs`) and `examples/world_snapshot.rs` the way `Projs` is (`Background::from_env()`, `advance` per frame, 60 ticks a
second with the same accumulator as the projectile layer). Modelled on `projectiles.rs`: `from_env` behind the flag, `advance`
for the clock, `report`, unit tests in the module.

**Pixels: unchanged until 7f3.** With `TRS_BG=1` the world view still clears to `sky_color` and draws nothing new. `world_view.rs`
is not changed: the layer is held by the caller (as `Projs` is) and read through `Background::state`, `geo`, `style()`.

**Sheet sizes** are read from the install (`Images/Background_<n>.xnb`, `trs_assets::Texture::from_xnb`): 344 sheets (0-343)
found, the scan's 56 further indices are missing and count as 1x1 (they are beyond the install's range, so none of the sheets the
state reads is missing). Without an install, every sheet is 1x1 and the report says so.

**Stand-ins (7f2 inputs).** All in `BgInputs` (defaults shown):
| Stand-in | Default | 7f2 source |
|---|---|---|
| `Scene`: zone flags (desert, snow, jungle, corrupt, crimson, hallow, beach, glowshroom) and tile counts | all false, 0; thresholds 1500 / 140 | the local player's zones and `SceneMetrics` |
| World background ids and columns: `cave_back_x/style`, `tree_x`, `ice/jungle/hell_back_style`, `world_id`, `jungle_bg`, `hallow_bg`, `tree_bg`, `DesertSets` | 0 | the world header and `WorldGen` |
| `SurfaceIds` (the surface's ids: tree sets, cloud/snow/ocean/background ids, the `*BG` arrays, desert variants, `WorldGen` desert/crimson/hallow) | all 0 (sheet 0) | the world's ids (`Main.*BG`) |
| `day_rate` (`Main.dayRate`) | 0 | the clock (client) |
| `wind_speed_current` | 0 | the wind state |
| `cloud_bg_active`, `process_cloud_alpha` | 0 | the cloud state; `SkyManager` (7f7a) |
| `graveyard_visual_intensity` | 0 | the fog state |
| `mouse_text_color` | 0 | the client's pulse (`MouseTextPulse`) |
| `shimmer_alpha` | 0 | the shimmer state |
| `allow_sky_movement`, `game_menu`, `map_fullscreen`, remix flags | true, false, false, false, false, false | the menu and the world flags |
| `cave_parallax`, `draw_to_screen`, `off_screen_range` | 0.88, false, 200 (the sweep's values) | the client's live values |

Not stand-ins, read live each tick: the world's `world_surface`, `rock_layer`, height, the camera (`top_left`), the view size,
`sky.atmo`, `sky.cloud_alpha`. The surface draw's `Main.rand` reads use the layer's own stream (seed 20261208), not vanilla's:
7f2 and the cloud step (7f3) must decide whether the draws' random reads share one stream.

**Tests.** `trs_client::background` (5 tests): the flag is on only for `1`; flag off gives no layer; no elapsed time runs no tick; a
second of frames runs about 60 ticks and writes the state and the geometry; the same input gives the same state after 120 ticks.

**Checks.**
| Check | Result |
|---|---|
| `cargo test --release -q -p trs_present -p trs_client -p trs_world` | every test binary ok, 0 failed (32 in `trs_client`, including the 5 new; 206 in `trs_present`; 49 in `trs_world`) |
| Flag off: `world_snapshot The_Dope_Base.wld 2145,274 960x540 1 12:00` cmp `reports/tmp-7c/ws/base.png` | **identical** |
| Flag on (`TRS_BG=1`), same command, cmp with base.png | **identical** (expected: nothing is drawn yet). The run reports `background: 13 ticks, style 12` |

The flag-on run ticks only 13 times because the snapshot loop stops once the textures are in; the native client ticks at 60 a
second. The snapshot's background style (12) is the state the layer reached, not checked against vanilla in this step (the
sweep 7f1b covers that).

**Not done here:** no client window or play test (the user's quiet machine); no sprite draws (7f3-7f4); no change to 7e or other
7f steps.

## Handoff (after 7f1c)

**What is done:** the background state machine runs per client tick in the client (`TRS_BG=1`), holding the state, the geometry
and the sheet sizes; the flag-off snapshot is byte-identical to the base; the flag-on snapshot is identical too (no sprites yet).

**Stand-ins as 7f2 inputs:** the table in "7f1c status" (zones and tile counts, the world's background ids and columns, the
`SurfaceIds`, the clock's day rate, wind, cloud and fog state, the mouse-text colour, the shimmer alpha, the menu and world
flags, the parallax and the draw-to-screen flag). Each needs a source: the snapshot (a version bump where simulation state, the
world header where world data).

**What 7f2 needs:** a snapshot carrying the player's zones and tile counts, the world's background ids and the tree/cave columns
(the world header), the wind, the cloud and fog state, the moon and events where the surface reads them (`invasionType` is
read through `SkyManager`, 7f7a), and the client's live `caveParallax`/`drawToScreen`/`offScreenRange`. Then a check that the
state with the real inputs equals the probe's `[bg-state]` on the sweep's states (the 7f1b checker already does this with
the probe's values).

**Open for the user:** whether the surface draw's `Main.rand` reads share one stream with the cloud update (7f3) or keep the
layer's own stream; nothing decided here.

**Commit:** local only, explicit paths (the new `background.rs`, `lib.rs`, `main.rs`, `world_snapshot.rs`, this plan). Nothing
pushed.

## 7f2 status (2026-12-08): the world's background rows and `setBG` ids are real; the rest of the inputs are still stand-ins

**Scope.** The brief's (a) the local player's zones and tile counts, (b) the world's background ids from the header, (c) wind,
day rate, cloud, fog, shimmer and the mouse-text colour. Done: (b) fully, and the cloud and wind values the layer's
defaults hid. Open: (a), the day rate, the shimmer and the fog (listed below with the reason). **7f2 is not closed.**

**Header (`trs_world`, `World.header_bg: HeaderBg`).** `WorldFile.LoadWorldFlags` (WorldFile.cs 2076-2093, unconditional in
every version): `moonType` (u8), `treeX[3]`, `treeStyle[4]`, `caveBackX[3]`, `caveBackStyle[4]`, `iceBackStyle`,
`jungleBackStyle`, `hellBackStyle` (i32 each), and `Main.worldID` (the header's `_world_id`, which was read and dropped).
The `setBG` bytes (WorldFile.cs 2160-2167, 2313-2337): `setBG(0..7)` after the Cobalt, Mythril and Adamantite tiers,
`setBG(8)` (version above 194), `setBG(9)` (215 and later), `setBG(10..12)` (above 195; before, the value of `treeBG1`). They
are read for file version 323 and later only, the path where `rest_of_world_flags` runs and the header's end is checked
(section 1 start); older files keep `set_bg: None`. The cloud rows of the same region (`cloudBGActive`, `numClouds`,
`windSpeedTarget`) are read past, not kept: vanilla overwrites `cloudBGActive` with a random value on load and the wind is
live state (the snapshot carries it, see below).

**The `setBG` port (`trs_present::bg_world`, `WorldBgIds`).** `WorldGen.setBG` (WorldGen.cs 7176-7600) and `SetForestBGSet`
(7600-7720), literal: the forest mountain and tree sheets, the corruption, jungle, snow (with the mountain set to 35, 36 before the
switch), hallow, crimson, desert variants (`Clear()` then the case's `Set`), ocean, mushroom and underworld tables, and the
`WorldGen` style scalars. `from_set_bg` applies bg 0..12 in the file's order. `surface_ids()` gives `SurfaceIds`
(`cloudBG` is the constant 112, 113, Main.cs 630; `Main.background` is 0, Main.cs 49362); `desert_sets()` gives the state's
`DesertSets` (`BackgroundVariant.HasAny`).

**Client (`trs_client::background`).** `BgInputs::from_world(w, ids)` takes the header's columns and styles, `worldID`,
`jungleBG`/`hallowBG` styles, `treeBG1..4`, the desert sets and the surface ids. `Background::set_world(w)` also starts the
forest animation from the world's mountain sheets (vanilla's `setBG` writes `treeMntBGSet1..4` at load; the state starts at 0
without it). Called after the world loads in `main.rs` and in `examples/world_snapshot.rs`. Defaults corrected to vanilla's
values: `day_rate` 1 (`Main.dayRate = 1`, Main.cs 750; the stand-in was 0) and the surface's `cloud_bg` 112, 113 (the stand-in
was 0, 0).

**Stand-ins still in `BgInputs` (each with the reason):**

| Stand-in | Default | Why it is not real yet |
|---|---|---|
| `scene`: `zone_beach`, `zone_glowshroom`, the tile counts (evil, blood, holy, honey, snow, jungle) | all false, 0 | The player's six zones (snow, hallow, corrupt, crimson, jungle, desert) are in the snapshot's player status bits (v7). Beach, glowshroom and the counts are `Main.PlayerSceneMetrics`, a scan of the tiles around the player that is not ported; the client has no live snapshot feed (only `TRS_SNAPSHOT_DUMP`), so the zone bits cannot reach the layer yet either. |
| `day_rate` (`Main.dayRate`) | 1 | Live simulation state (the clock's rate: sundial, fast-forward) and not in the snapshot. **Next sub-step: a snapshot field (version 12), with the C# packing and `SIM_SNAPSHOT_SWEEP`.** |
| `wind_speed_current`, `cloud_bg_active`, `process_cloud_alpha`, `cloud alpha` | 0, 0, 0, 0 | `Main.windSpeedCurrent`, `cloudBGActive` and `cloudAlpha` are already in snapshot version 11 (`WorldSnap.wind_speed`, `cloud_bg_active`, `cloud_alpha`), but the client has no live snapshot feed for the layer. `processCloudAlpha` is `SkyManager` (7f7a). |
| `graveyard_visual_intensity` | 0 | The fog's intensity (`Main.GraveyardVisualIntensity`): not in the snapshot; open. |
| `mouse_text_color` | 0 | The client's own pulse, started at 0 (the VALIDATION_RULES row of 2026-12-08, user-decided for the NPC and projectile layers). The probe's value at t=0 is 222 (its own pulse). Whether the background takes the same client copy is a question for the user (below). |
| `shimmer_alpha` | 0 | `Main.shimmerAlpha`: per-frame shimmer state; not in the snapshot; open (question below). |
| `allow_sky_movement`, `game_menu`, `map_fullscreen`, the remix and drunk flags, `cave_parallax`, `draw_to_screen`, `off_screen_range` | true, false, false, false, false, false, 0.88, false, 200 | The client's menu and camera values and the world's remix and drunk flags (header flags not parsed; `remixWorldGen` and `drunkWorldGen` are generation flags). Left as the sweep's values. |

**Checks.**

| Check | Result |
|---|---|
| Header parse, structural: `read()` checks the header ends where section 1 starts (version 323 and later, unchanged) | The two sample worlds pass (`The_Dope_Base.wld`, `Kingdom_of_Hoodlums.wld`, version 326) |
| Header values (test `reads_the_header_background_rows_of_the_sample_worlds`, `--nocapture`) | The_Dope_Base: width 4200, worldID 304782627, moon 1, treeX [2930, 4200, 4200], treeStyle [3, 1, 0, 0], caveBackX [3046, 4200, 4200], caveBackStyle [7, 1, 0, 6], ice 1, jungle 0, hell 0, setBG [8, 1, 1, 7, 4, 4, 2, 5, 1, 1, 12, 4, 10]. Kingdom_of_Hoodlums: width 4200, treeX [2487, 4200, 4200], setBG [5, 2, 4, 7, 0, 6, 1, 3, 2, 2, 7, 3, 12]. Consistent with vanilla's "no tree" value (`treeX = maxTilesX`, WorldGen.cs 7086) for the second and third columns. |
| **Header parse against vanilla's loader: NOT DONE.** | No vanilla dump of these header rows exists. The fix is a probe that loads the `.wld` in vanilla and prints the same rows (`csharp/spike/headless`, a new mode); not in this step. The structural check does not catch a swapped field inside the rows. |
| `setBG` port (`bg_world` tests: 5) | Forest style 0 gives tree 9, 10, 11 and mountain 7, 8: the probe's `[bg-surface]` `treeBGSet1=9,10,11` and `[bg-state]` `treeMntBGSet1=7,8`. The other cases are literal table checks. The probe does not set the other styles (its `corruptBG` etc. are 0), so those cases have no vanilla comparison yet. |
| `cargo test --release -q -p trs_present -p trs_client -p trs_world` | 211 (trs_present), 32 (trs_client), 50 (trs_world), all pass |
| Flag-off `world_snapshot The_Dope_Base.wld 2145,274 960x540 1 12:00` cmp `reports/tmp-7c/ws/base.png` | **identical** |
| Flag-on (`TRS_BG=1`), the same command | the pixels equal `base.png` (nothing drawn until 7f3); `background: 11 ticks, style 0 (heading to 0), underground 10, sheets missing 56` |
| `bg-port-check.sh p6` (the 7f1b sweep, the log that has the layer fields; `p3` predates them and its checker panics on the missing keys) | states 600 PASS 600, surface 600 PASS 600, final 600 PASS 600; field-ticks failing: none |
| `SIM_SNAPSHOT_SWEEP` | **not run**: no snapshot change in this step |
| NPC sweep (`j1`/`j2`) and projectile sweep (`a1x`/`a2x`) | **not run**: no snapshot or host change, so their inputs are unchanged |

**No `VALIDATION_RULES.md` row.** The layer draws nothing yet, and the values it now takes are the world's file values, which
vanilla reads the same way. No engine-design difference is introduced by this step.

**Open for the user (questions, not decided):**
1. Is the background's `mouseTextColor` the client's own pulse (started at 0, as the NPC and projectile layers, 2026-12-08), or
   the probe's value? The layer takes 0 now.
2. `Main.shimmerAlpha` and the fog intensity (`GraveyardVisualIntensity`): client-kept visual state, or simulation state that
   goes into the snapshot? Both are read by the background draws (7f3-7f4).
3. Worlds before file version 323 (88-322): their `setBG` bytes are not read (`set_bg: None`), so the layer keeps the
   stand-in ids for them. Reading them needs `rest_of_world_flags` to run for those versions (its end check is only for 323 and
   later). Is it worth doing (the user's old worlds)?

**Blocked or not done, with the route:** the vanilla header comparison (a probe mode in `csharp/spike/headless`); the snapshot
field for the day rate (version 12: `snapshot.rs` `WorldSnap` and `SNAP_VERSION`, `csharp/common/PortDiag/SimHost.cs`
`NativeWorldSnap`, `SnapVersion`, `SIM_SNAPSHOT_SWEEP`, following 7d2 and 7e2); the scene scan and the client's snapshot
feed (the layer's zones and tile counts). None of these touch `server/` or `host/`.

## Handoff (after 7f2)

**What is real now:** the world header's background rows (`World.header_bg`), the `setBG` ids (`trs_present::bg_world`), the
forest sheets' start state, and the cloud constant. Every client run with `TRS_BG=1` and a world takes them.

**What is still a stand-in and why:** the table in "7f2 status" (the scene and zones, the day rate, the cloud feed, the fog, the
shimmer, the mouse-text colour, the menu and camera values). 7f2 is therefore **partly done**: the table row says so, and it
closes only when the day rate and the scene are real, or the user decides them.

**What 7f3 needs:** the underground and underworld sprite draws. The ids and columns they select sheets with (the cave and
hell styles, `underworldBG`, the magma and rock sheets) now come from the world. Which of the still-stand-in inputs (day rate,
cloud, fog, shimmer) those draws read is not checked yet: check it by grep of the 7f3 draw code before wiring it.

**Commit:** local only, explicit paths (the four `trs_world` and `trs_present` files, the three `trs_client` files, this plan).
Nothing pushed.

## 7f2 closing status (2026-12-08): the inputs are wired; the scene scan and the user's decisions stay open

**Done.**
1. **Day rate, snapshot v12.** `WorldSnap.day_rate: i32` after `cloud_alpha` (`snapshot.rs`, `SNAP_VERSION` 12); C#
   `SimHost.NativeWorldSnap.DayRate = Main.dayRate` and `SimHost.SnapVersion` 12; `SimSnapshotSweep` compares it. The size test
   of the world part is updated (+4). Sweep on slot 1 (`ORACLE_SLOT=1 NPC_LIVE=1 PROJECTILE_LIVE=1 SIM_LIVE=1 SIM_EFFECTS=1
   SIM_SNAPSHOT_SWEEP=1 PROJECTILE_AI_CENSUS=1 tools/run-oracle-server.sh The_Dope_Base reports/tmp-7c/sweep-7f2c-snap.txt 600`,
   `reports/run-server-74232.log`, `[run-config] build=e968a776640a`): `layout ok: ... world=54/54 ... version=12`;
   `snapshot sweep: ticks 718, rows 34594, trail rows 2117 (projectile 2117), trail points 38980, player rows 599, mismatches 0`;
   `unhandled=0`. The `[PROJECTILE] MISMATCH tick -1 Kill type=1080` line is the known pre-existing one. `build-server.sh`: 0 errors.
2. **Client feed (`TRS_BG=1`).** `BgInputs::feed_snapshot` (`trs_client/src/background.rs`) sets `day_rate` and `wind_speed_current`
   (`WorldSnap.wind_speed`), `cloud_bg_active` (`WorldSnap.cloud_bg_active`), and the six zone flags (snow, hallow, corrupt, crimson,
   jungle, desert) from the status bits of the local player's row (slot 0, the client's `my_player`). `Background::feed_snapshot`
   delegates to it. `main.rs` holds the held snapshot (`bg_held`: only when `TRS_SNAPSHOT_DUMP` is set) and feeds it before each
   `advance`. With `TRS_BG` off, nothing changes. The route is the held dump, as the NPC and projectile layers read it (`entities::source_snapshot`);
   there is no in-process feed yet. Unit test `the_held_snapshot_feeds_the_day_rate_wind_clouds_and_the_local_zones`.
   The sky's `cloud_alpha` still comes from the view (`v.sky.cloud_alpha`), and `processCloudAlpha` is 7f7a.
3. **Vanilla header comparison.** `csharp/spike/headless/DrawRecordProbe.cs`, mode `HEADER_DUMP=<a.wld>;<b.wld>` (`ProbeHeaderDump`,
   built with `tools/build-draw-probe.sh`, 0 errors). It reads the header in vanilla's order: `WorldFile.LoadFileFormatHeader`,
   then the `LoadHeader` prefix without its `WorldGen.clearWorld()` call (that call touches managers the headless probe does not set up),
   then `CreativePowerManager.Initialize()` (vanilla's registration, needed by `Main.UpdateTimeRate`), then vanilla's
   `WorldFile.LoadWorldFlags`, which holds the header rows and the `setBG` calls. It prints 22 rows per world as `[header] <file> <key>=<value>`.
   The `setBG i` rows are the `WorldGen` field that `setBG(i, style)` writes for index i (`treeBG1`, `corruptBG`, `jungleBG`, `snowBG`,
   `hallowBG`, `crimsonBG`, `desertBG`, `oceanBG`, `mushroomBG`, `underworldBG`, `treeBG2..4`; the direct `= style;` cases of WorldGen.cs
   7176-7600). Two runs: byte-identical (`reports/tmp-7c/header-dump-1.log`, gitignored).
   The Rust check `trs_world/examples/header_check.rs` (`header_check <dump.log> <world.wld>...`) compares every row with the parsed
   `World::header_bg` and `set_bg`: **44 rows, 0 mismatches** on The_Dope_Base.wld and Kingdom_of_Hoodlums.wld. Negative control (one
   `treeX` value changed in a copy of the dump): 1 mismatch, reported.
4. **Scene scan: not ported.** See "Open", below.

**Gates.**

| Gate | Result |
|---|---|
| `SIM_SNAPSHOT_SWEEP` (slot 1, 600 ticks) | 0 mismatches, version 12 (above) |
| Header check (vanilla dump vs `trs_world::wld`) | 44 rows, 0 mismatches; negative control caught |
| `cargo test --release -q -p trs_present -p trs_client -p trs_world` | 211, 33 (one new), 50: pass |
| `cargo test --release -q -p terraria_rs` (the snapshot crate) | 1539: pass |
| Flag-off `world_snapshot The_Dope_Base.wld 2145,274 960x540 1 12:00` vs `reports/tmp-7c/ws/base.png` | `cmp`: identical |
| `reports/tmp-7c/bin/bg-port-check.sh p6` | states 600 PASS 600, surface 600 PASS 600, final 600 PASS 600; field-ticks failing: none |
| NPC sweep `V1=j1 V2=j2 check.sh 7f2b` | 697 types, **PASS 685**, NO_PORT_PATH 8, THROWS 4 (unchanged) |
| Projectile sweep `V1=a1x V2=a2x proj-check.sh 7f2b` | 1136 types, **PASS 1092**, NO_PORT_PATH 44, THROWS 3 (unchanged) |
| Builds: `build-server.sh`, `build-draw-probe.sh` | 0 errors |

No `VALIDATION_RULES.md` row: the day rate, the wind and the clouds are the simulation's own values, the zones are the player's, and the
layer still draws nothing (7f3). The header rows are the file's values, which vanilla reads the same way.

**Open (the stand-ins that remain, with the reason).**

| Input | Stand-in | Why it is open |
|---|---|---|
| Scene (`zone_beach`, `zone_glowshroom`, the evil, blood, holy, honey, snow and jungle tile counts) | all false, 0 (the six player zones come from the bits) | `Main.PlayerSceneMetrics` is `SceneMetrics.cs` (926 lines). The parts the layer reads are `Scan`, `ScanTiles`, `ScanOnScreenTiles`, `AggregateTileCounts` and `CalculateZones`, about 460 lines of C#, and they need the client's tile world. Checking them needs a probe that loads tiles (the header probe does not) and dumps the `Scene` per tick. Not done in this step, so it is not verified; it is the next input to do. The simulation's zone flags come from the managed host (`host/Terraria/SceneMetricsScanSettings.cs`, `Player.UpdateBiomes`), so the bits match vanilla's `Player.ZoneX` but the scan itself is not checked. |
| Shimmer alpha (`Main.shimmerAlpha`) | 0 | User decision: client-kept visual state, or simulation state in the snapshot. |
| Graveyard fog intensity (`Main.GraveyardVisualIntensity`) | 0 | User decision: client-kept or snapshot. |
| Mouse-text colour (`Main.mouseTextColor`) | 0 (the layer's own pulse would start at 0) | User decision: the client's own pulse, as the NPC and projectile layers (VALIDATION_RULES, 2026-12-08), or the probe's 222 at t=0. |
| Worlds before file version 323 (88-322): `setBG` | `set_bg` None, the stand-in ids | User decision: read them (the header's end check runs only from 323; `rest_of_world_flags` would need to run for older files). |
| Menu, camera and the remix and drunk flags | the sweep's values | Client values (menu, camera) and the world's flags, which the header parse does not keep. |
| Sky `cloud_alpha` and `processCloudAlpha` | view, 0 | `SkyManager` (7f7a). |

**User questions (not decided here).** (1) Shimmer alpha and the fog intensity: client-kept or snapshot? (2) The background's mouse-text colour:
the client's own pulse (started at 0) or the vanilla value? (3) Old worlds (version 88-322): read their `setBG` bytes or keep the stand-in ids?

## Handoff (after 7f2 closed)

**What is real now:** the world header rows and `setBG` ids (checked against vanilla's loader: 44 rows), the day rate (snapshot v12,
checked by the sweep), the wind, the cloud values and the local player's six zone bits (fed from the held dump to the layer each tick).

**What is still a stand-in:** the scene (beach, glowshroom, tile counts: the scan is not ported), shimmer, fog, mouse-text colour, the old
worlds' `setBG`, the menu and camera values, the sky's `processCloudAlpha` (7f7a). The table is in "7f2 closing status".

**What 7f3 needs:** the underground and underworld sprite draws. The sheet ids and columns come from the world (the header rows and `setBG`
ids: real). Before wiring them, check by grep of the 7f3 draw code which of the open inputs it reads (the scene zones and counts are the
likely ones; the day rate, wind and clouds are real now). If a 7f3 draw reads the scene, the scan port (above) comes first.

**Commit:** local only, explicit paths (`snapshot.rs`, `SimHost.cs`, `SimSnapshotSweep.cs`, `DrawRecordProbe.cs`, `background.rs`,
`main.rs`, `trs_world/examples/header_check.rs`, this plan). Nothing pushed.

## 7f3 status (2026-12-08): the background draws, behind TRS_BG=1

**Result:** the draw digest matches vanilla on all 360 in-scope states (underground, cavern, underworld; 120 each; 40 ticks each).
Check: `bg_sweep_check <p7 log> --port <json>`, line "draw PASS 360/360 in scope" (also in `tools/bg-sweep-status.json`, key `draw`).
The digest is FNV-1a 64 over each draw's canonical text (texture, source, destination, rotation, origin, scale, colour, effects,
depth, corners; floats as their 8-hex-digit bit patterns), so the compare is exact, not tolerant. The state compare is unchanged
(600/600) and the surface compare too (600/600).

**Commits:** a8cd911 (the probe, the recorder and the first part of `bg_draw`); the rest is in the commit that closes 7f3 (explicit
paths: `bg_draw.rs`, `bg_layers.rs`, `bg_sweep_check.rs`, `trs_client` `background.rs`, `main.rs`, `world_snapshot.rs`, the status
json, this plan). Nothing pushed.

**Ported (in vanilla's order):** `DrawBackground` (Main.cs 53912-53969) calls: surface transition (54852), dirt (54519) with its
`!drawToScreen` quad path, fade loop and `flag` row, the underworld black box (54498), the rock layer (54216) with the magma
transition (54460), the magma layer (53971). `DrawUnderworldBackground` and `DrawUnderworldBackgroundLayer` (53777-53910) in
`bg_draw`. The state writes keep their order: each layer's draw loop runs between its state part and its `flag` part (the magma
loop runs before the `flag` return, as vanilla's does). `bg_layers` takes an optional `DrawCtx`; with `None` it is the 7f1b state
code unchanged.

**Fixed while checking against vanilla (all in this step):** the underworld gate was inverted in the first draft (it returned
where vanilla draws); the dirt's outer `else` (54752) has no fade draw, only its inner plain branch does; `ShouldDrawBackgroundTileAt`
and the all-channels-nonzero test of the magma and rock loops follow vanilla's `&&` order.

**What the sweep does not exercise (ported, not proven):** the probe's lighting is the no-lights stub (`Lighting.Initialize`,
no sources), so every engine light is zero: the vanilla draws record black, and the lit paths never run: the 9-slice and 4-slice
branches, the `!drawToScreen` tile quads with lit tiles, the rock and magma fades (`ugBackTransition` is nonzero only in the
surface transition and the dirt fade, which the sweep does reach at alpha 191). A second probe run with lights would cover them.
The dirt's 9-slice `try/catch` edge fallback is not modelled (the pattern never reaches it).

**Not ported (7f4 and later):** the `SkyManager` draws inside `DrawUnderworldBackground` (`DrawToDepth`, `DrawRemainingDepth`) and
`DrawSurfaceBG_DrawChangeOverlay(12)`. They are not in the digest (the probe does not record them), so the in-scope PASS does not
cover them. `DrawBG`'s surface draws (7f4), `OldDrawBackground` (`BackgroundEnabled` false), the invisible-wall part of
`WallLightAt` (not modelled in the client or the checker).

**Client (`TRS_BG=1`):** `Background::tick` builds the frame's draws (underworld first, then the layers), `Background::draw`
turns them into sprites before the world tiles (`main.rs`, and `world_snapshot` the same way). Flag off: no change;
`world_snapshot` at 2145,274 is byte-identical to `reports/tmp-7c/ws/base.png`. Flag on: the layer adds 6.5k to 7.7k sprites at
two positions (2145,900 and 2145,400). The frames at both are byte-identical to the flag-off frames: the snapshot tool's light is zero there, so the background is black over a black sky. A lit check (the
background showing in a lit cave or near lava) needs the client on a quiet machine (user-gated, not run).

**Client stand-ins (decide or replace in 7f4):** `underworldBG` 10, 11, 12, 13, 9 (the sweep's values, not read from the
world); `gfxQuality` 1; `GlobalTimeWrappedHourly` = ticks / 60 (vanilla uses real seconds); `magmaBGFrame` advances once per drawn
frame, 8 frames a step, 3 steps (vanilla's `Draw`); `Images/BlackTile` is not in the install, so the black box draws the white
texture under vanilla's tint (correct only if vanilla's tile is white); `GlobalBrightness` during the layers is
`GB_prev * (1 - num4) + num4` with `GB_prev` the previous tick's value (vanilla's static; other writers of it are not checked);
the draws are zoomed with the view (`effects::zoomed`), not with vanilla's underworld transform.

**Tests:** `cargo test --release -q -p trs_present -p trs_client -p trs_world`: exit 0 (33, 211 and 50 tests passed in the
test binaries that run tests; 0 failed). `cargo check` of the examples passes. VALIDATION_RULES.md: no row added (no engine-design difference: the
draws read only lighting and tiles, and the stand-ins above are open questions, not decisions).

**Open for the user:** (1) the black box's texture: the install lacks `Images/BlackTile`, so is the white stand-in acceptable, or
should the client create vanilla's tile? (2) `GlobalBrightness` writers during the frame: is `GB_prev` the right carry? (3) the
underworld's zoom (vanilla's transform vs the view zoom).

## Handoff (after 7f3)

**What is real now:** the in-scope draw digests (underground, cavern, underworld) equal vanilla's on 24,000 draw-ticks; the
client's TRS_BG path draws the layers before the world tiles. What is not: the sky draws in the underworld, `DrawBG`'s surface
draws, the lit branches (no lit probe yet), the stand-ins listed above.

**What 7f4a needs:** `DrawSurfaceBG` itself (the back mountains, the forest, `GetLayerYOffset`, `GetBackgroundRect`) with the
sweep's draw recorder already in place (the rewriter scope needs `DrawSurfaceBG*`), and a decision on the `SkyManager` draws
(they sit in `DrawUnderworldBackground`, so 7f4a or 7f7a). Before 7f4a: a second probe run with lights, so the lit branches
are covered by the same digest check.

**Commit:** local only, explicit paths, no push. The reports script `reports/tmp-7c/bin/bg-draw-check.sh` is gitignored with the
other reports (it stays in the working tree only).

## 7f4a status (2026-12-08): the surface draws of the forest and beach surface, behind TRS_BG=1

**Result: surface draw PASS 120/120 in scope.** In scope are the forest and beach zone sets (120 of the 600 states, 4,800 ticks:
24 states per depth; the vanilla surface digest equals the port's on every tick). Check: `bg_sweep_check <p10 log> --port <json>`,
line "surface draw PASS 120/120 in scope" (status: `tools/bg-sweep-status.json`, key `surface_draw`). The digest is the 7f3 one
(FNV-1a 64 over each draw's canonical text, floats as bit patterns), so the compare is exact. No field is masked: a tick also
fails if the port's unported mask is nonzero.

**Runs:** p9 and p10 (`reports/tmp-7c/bin/run-bg-draw-probe.sh`, six slices each): the sweep logs and the draw records are
byte-identical (`cmp`). The state lines (`[bg-state]`, 24,000) equal the p6 baseline and the p7 run. The 7f3 `[bg-draws]`
digests (n and fnv) equal p7's byte for byte, so the underground, cavern and underworld scope is unchanged: **draw PASS 360/360**
and **state 600/600** (surface geometry 600/600, final fields 600/600).

**Skipped states (480), each with its reason (vanilla's own state lines decide):** the biome draws of 7f4b.
| Reason | States |
|---|---|
| front layer 1 (corruption) biome draw | 60 |
| front layer 2 (desert; undergroundDesert) biome draw | 120 |
| front layer 3 (jungle) biome draw | 60 |
| front layer 7 (snow) biome draw | 60 |
| front layer 8 (crimson) biome draw | 60 |
| front layer 9 (mushroom; glowshroom) biome draw | 60 |
| hallow block (`HolyTileCount` > 0) | 60 |
The port's `draw_surface_bg` returns the same bits (`UNPORTED_HALLOW_BLOCK` = 1 << 16, and `1 << l` for those layers); the
in-scope states must have mask 0 (checked on every tick).

**Ported (vanilla's order, Main.cs 60628-62868):**
* `DrawSurfaceBG`'s cloud background (`cloudBGAlpha`, two loops at `ColorOfSurfaceBackgroundsModified * processCloudAlpha * atmo`).
* `DrawSurfaceBG_BackMountainsStep1` and `Step2` with `DrawSurfaceBG_DrawBackMountainsLayer` and `GetLayerYOffset`, for all the
  back layers (the forest's 0/10/11/12, the desert 22/23, snow, crimson 24/42, hallow 246/247, ocean, the 25 layer).
* The forest layers 0, 10, 11, 12 (`DrawSurfaceBG_Forest`: the first layer with the animated sheet 173's frame and `GetBackgroundRect`,
  the second flipped for 51 and 54, the third), their `DrawChangeOverlay` calls, layer 4's overlay (area 10).
* The fog (`DrawSurfaceBG_GetFogPower`, the background 49 sheet as one rectangle per loop).
* `GetBackgroundRect` (`background_rect`: frames of 2x2 by `GetBackgroundCounter` for 235, 219-221 and the 15-tick sheets, 281 by 5).
* `SetBackgroundOffsets` and the geometry were ported in 7f1b-geo (state unchanged).

**Not ported and why:**
* the biome layers (7f4b) and the hallow block: see the table above;
* the cloud sprites (`DrawClouds_Closest`, `_Closer`, `_Distant`, `DrawCloud`: Cloud.cs, 7f5); they are not in the recorder's
  scope either, so the digest does not contain them (the cloud background sheets, which DrawSurfaceBG draws itself, are in it);
* the sky calls (`SkyManager.DrawToDepth`, `DrawRemainingDepth`; `HorizonRenderer`): 7f5 and 7f7. The probe registers only the
  Martian sky, which is not active in the sweep, so the sky calls draw nothing there;
* `OldDrawBackground` (`BackgroundEnabled` false): unchanged, the port asserts the enabled path.

**Recorder and tooling:** `tools/rewriter` `IsDrawRecordMethod` adds `DrawSurfaceBG` and `DrawSurfaceBG_*` (33 sites, 0 manual; a
second run changes nothing; `host/` is gitignored and was rewritten by the tool). `DrawRecorder` routes a draw whose caller starts
with `DrawSurfaceBG` into its own digest (`TakeSurfaceDigest`), so the 7f3 digest keeps its meaning. The probe prints one
`[bg-surf] <label> t=<k> n= fnv= counter= holy= flash=` line per tick (the digest and its inputs: `GameUpdateCount`,
`SceneMetrics.HolyTileCount`, the overlay's flash power per area as bits). The probe names `Images/MagicPixel`. The
`[bg-draws]` line's `json=` count now also counts the surface JSON lines of tick 0 (a diagnostic; the digest is unchanged).

**What the sweep does not exercise (ported, not proven):**
* the animated frames: the probe's `GameUpdateCount` is 0 in every state (`counter=0`), so the 173 frame and the 219-341, 235 and
  281 frames are never read at a nonzero counter;
* the change overlay: the flash power is 0 in every state (`flash=0`), so the overlay's fill never draws;
* the hallow block: it is outside the scope.
Both gaps are cheap to close in the probe (set `GameUpdateCount` per state and `BackgroundsCache` flash through `UpdateCache`);
they belong to the 7f4b sweep, which needs both anyway.

**Lit sweep: not run.** The surface draws read no light (back mountains, forest and cloud sprites take their colour from the
sky and the alphas), so a lit probe would add nothing to them. The lit branches of 7f3 (9-slice, 4-slice, lit tile quads, fades)
still need a light setup and a dump of vanilla's light values for each cell the layers read: the probe's `Lighting` has no sources,
and the dump is a separate step (about 1,900 cells per tick, for 600 states), not done here.

**Client (`TRS_BG=1`):** `Background::tick` calls `draw_surface_bg` and puts its draws first in `draws` (surface, then the
underworld, then the layers), so the frame draws them before the world tiles. `Sheet::MagicPixel` draws the white texture under
its tint. Flag off: `world_snapshot` at 2145,274 is byte-identical to `reports/tmp-7c/ws/base.png` (the `cmp` after the build).
**Fix found while checking:** the client never fed `ColorOfTheSkies` to the background state (it stayed 0), so every sky-coloured
layer, the 7f3 ones too, drew transparent. It is now fed from the view's `sky_color` (SetBackColor's output) on each tick.
Flag on at 2145,274 (surface, top of the view; world surface 337): the pixels differ from base, and the new blue back mountains
(sheets 179 and 180) stand behind the forest surface. This looks like the forest background; it is a smoke check only, with no
parity claim (the snapshot tool's own sky is white in both frames).

**Stand-ins in the client (open):**
* `GetBackgroundCounter` = the client's tick count (vanilla's `GameUpdateCount` is the game's update count);
* `ColorOfTheSkies` = SetBackColor's output without the atmosphere fade: `UpdateAtmosphereTransparencyToSkyColor` (which vanilla
  applies in DoDraw) is not fed to the view yet; it changes the sky colour of the layers, so it matters for parity;
* the change overlay's flash power = 0 (the client has no `BackgroundChangeFlashInfo`: its flash comes from background changes);
* `SceneMetrics.HolyTileCount` = the scene scan's stand-in (7f2 open).

**Tests:** `cargo test --release -q -p trs_present -p trs_client -p trs_world`: exit 0 (33, 211 and 50 tests passed). The
rewriter builds (0 errors); `build-draw-probe.sh`: exit 0, 0 errors. VALIDATION_RULES.md: no row added (the surface draws are
vanilla's arithmetic; the stand-ins above are open inputs, not decisions).

**Open for the user:** nothing decided here. The 7f2 and 7f3 open questions stay open (the scene scan, shimmer, fog and mouse-text
inputs; the underworld black box's texture; `GlobalBrightness` carry; the underworld zoom). Also open: whether the atmosphere fade
is fed to the background (sky owner: plan 68 and 7f7a).

## Handoff (after 7f4a)

**What is real now:** the forest and beach surface draws equal vanilla's on 120 states (4,800 ticks); the underground, cavern
and underworld draws still equal on 360 states (7f3); the state equals vanilla on 600 states. The client draws the surface
(flag on) before the world tiles.

**What 7f4b needs:** the biome surface draws, one function at a time, each with an `out` parameter like `forest` (`corrupt`,
`desert` and `good_evil_desert`, `jungle`, `hallow` (with the hallow block: layers 18 and 19 with the `HolyTileCount` tint, Main.cs
60786-60817), `snow`, `crimson`, `mushroom` (its three `Main.rand.Next(28, 42)` passes keep their order; the state already
draws them)). `draw_surface_bg` then clears the unported bit of each layer. The scope rule in the checker (vanilla's front
alphas and the hallow count) keeps working; the 7f4b scope is the other 8 zone sets, and the 480 skipped states become checked
states. First, the two gaps above: the probe sets `GameUpdateCount` (nonzero, varying per state) and the overlay's flash (through
`BackgroundsCache.UpdateCache` after a variation change), so the animated frames and the overlay are exercised. Also the 7f4b
mushroom's `rand` draws must come from the same stream as the state path (already: `rand` is passed).

**What is not decided and blocks nothing in 7f4b:** the atmosphere fade feed (sky owner), the client's `BackgroundChangeFlashInfo`
(the overlay stays 0 until it is ported), `GetBackgroundCounter` (the client's tick count stands in).

**Commit:** local only, explicit paths, no push. The reports and the probe run folders stay gitignored (`reports/tmp-7c/probe-bg`).

## 7f4b status (2026-12-08): the biome surface draws, the hallow block, the underworld overlay: surface draw PASS 600/600

**Result: surface draw PASS 600/600 in scope.** Every zone set is in scope now (10 sets x 60 states each, 5 depths, 40 ticks
each: 24,000 ticks). The 7f4a skip rules are gone (the 480 skipped states are checked). The digest is the 7f3/7f4a one (FNV-1a
64 over each draw's canonical text, floats as bit patterns), so the compare is exact; the mask of unported draws is 0 on every
tick. Check: `bg_sweep_check <p11 log> --port <json>`, lines "surface draw PASS 600/600 in scope" and the five depths at 120/120
(status: `tools/bg-sweep-status.json`, keys `surface_draw` and `per_state`). The draw PASS 360/360 (7f3) and the state 600/600
(7f1b, 7f1b-layers) are unchanged; the state lines of p11 equal p9's byte for byte (24,000 lines).

**Scope counts (the 600 states, by biome; each set 60 = 4 times x 5 depths x 3 columns):** forest, desert, snow, jungle,
corruption, crimson, hallow (block and layers), beach, glowshroom, undergroundDesert: 60 PASS each. Which draws a state reaches depends on its
front-layer alphas: the underground and underworld states reach the overlays (and the underworld's area-12 overlay), the surface
states the biome layers.

**Runs:** p11 and p12 (`reports/tmp-7c/bin/run-bg-draw-probe.sh`, six slices each): the sweep logs (`bg-draw-sweep-p11.log`,
`p12`) and the draw records are byte-identical (`cmp`). The probe's `[bg-state]` lines equal p9 (the 7f4a baseline) on all 24,000
ticks. The 7f3 `[bg-draws]` digests are unchanged (underground, cavern, underworld: 360/360).

**The two 7f4a gaps, closed:**
* the probe's `GameUpdateCount` was 0 in every state. Now it is set per state and tick (`sn * 37 + k * 11 + 1`, through the private
  `_gameUpdateCount`), so every animated frame (173's 251-254, the 15-tick sheets, 235 by 20, 281 by 5) is read at nonzero counters;
* the change overlay's flash was 0 in every state. Now the probe sets `BackgroundChangeFlashInfo._flashPower` per area and tick
  (`((sn + 3i + k) % 6) / 5`: 0, 0.2, ..., 1.0), so every overlay draws with a nonzero alpha (the colour `Color.Black * flash`).
Both are additive: the `[bg-state]` lines did not change (equal to p9).

**A real port mismatch, found and fixed:** `DrawUnderworldBackground` ends with `DrawSurfaceBG_DrawChangeOverlay(12)` (Main.cs
53792), inside the underworld gate. Its caller is a `DrawSurfaceBG*` method, so the recorder puts it in the surface digest; 7f3 had
left it out, and the 120 underworld states failed with one draw fewer. `trs_present::bg_surface::underworld_flash_overlay` ports it
(the same gate, area 12), and the checker and the client call it after the underworld layers. The trace that found it
(`[surf-canon]` lines, a temporary env-gated print in `csharp/client/PortDiag/DrawRecorder.cs`) was reverted; the recorder source
is unchanged.

**Ported (vanilla's order, Main.cs 60628-62868), with the draws:**
* `DrawSurfaceBG_Mushroom` (61328): the three layers, with the three colour passes (`mushroom_color`, `mushroom_color3`: the
  vector times 255 times `num * num4`, and the third pass's `255 * num4 * num3` as one factor; the max-merge into R, G, B as
  `(byte)` truncation; `num5` = `rand.Next(28, 42) * 0.001 + (270 - mouseTextColor) / 5000` or `/ 3000` for the third pass).
* `DrawSurfaceBG_Crimson` (61534), `_Snow` (61647), `_Hallow` (62122), `_GoodEvilDesert` (62213, with the desert variant calls),
  `_Jungle` (62273, layer 1 flipped), `_Desert` (62364, the first layer's float positions `bgStartX + num * i`), `_Corrupt` (62454,
  layer 1 flipped): their layer draws, each after its loop count and its gates, in the state's order.
* The hallow block (Main.cs 60786-60817, `hallow_block`): layers 18 and 19 in `ColorOfSurfaceBackgroundsBase` darkened by
  `(HolyTileCount - 125) / (600 - 125)` (clamped to 0.5, alpha times 0.8), at `num12` and `num12 * 0.9`.
* The front layers' change overlays (`DrawSurfaceBG_DrawChangeOverlay`): the areas per layer as vanilla calls them (0, 1, 2, 3, 4,
  10 for layer 4, 9 for desert and good/evil desert, 5 for jungle, 7 hallow, 6 snow, 8 crimson, 11 mushroom, 4 for corruption).
* `underworld_flash_overlay` (area 12, see above).
* The removed mask: `UNPORTED_HALLOW_BLOCK` and the per-layer bits are gone; `draw_surface_bg` returns 0 (the client's
  `surface_unported` is 0 now).

**Not ported, and why:**
* The sky calls (`SkyManager.DrawToDepth` in every biome and in the back mountains, `DrawRemainingDepth`, `HorizonRenderer`
  calls): 7f5 and 7f7a. The probe registers only the Martian sky, which is inactive in the sweep, so the calls draw nothing in the
  digest. Real skies (the event skies, the ambient sky) would draw there: a gap for 7f7 (noted, not decided).
* The cloud sprites (`DrawClouds_Closest`, `_Closer`, `_Distant`, `DrawCloud`): 7f5. They are not in the surface digest (their
  caller is not a `DrawSurfaceBG*` method; the recorder does not see them).
* `OldDrawBackground` (`BackgroundEnabled` false): unchanged; the port asserts the enabled path.
* The lit paths of the biome draws: the sweep's light is zero (no lit probe). The biome draws read no light (colour from the sky
  and the alphas, the hallow tint from the tile count), so they are the same lit or unlit; the 7f3 lit branches stay open.
* `Cloud.resetClouds` and `Cloud.UpdateClouds` (the rand stream before the mushroom draws): the sweep's `rand` is the state's own
  stream and the port passes it; the clouds' own draws are 7f5.

**Client (`TRS_BG=1`):** the surface draws come first in the frame, as in 7f4a (`Background::tick`, `draw_surface_bg`), and now
include the biome layers and the hallow block; `underworld_flash_overlay` is called after the underworld layers. Flag off: the
world snapshot at 2145,274 is byte-identical to `reports/tmp-7c/ws/base.png` (`cmp`). Flag on at 2145,274 (forest surface, top of
the view): the pixels differ from the flag-off frame and equal 7f4a's flag-on frame byte for byte (the biome is forest there, so
no new draw is reached). The render shows the forest with its blue back mountains; a smoke check, no parity claim.

**Client stand-ins (still open):**
* `GetBackgroundCounter` = the client's tick count (vanilla: `GameUpdateCount`, the game's update count): the animated sheets'
  frames differ from vanilla's at the same moment;
* the change overlay's flash = 0 (the client has no `BackgroundChangeFlashInfo`): the overlays never draw on the client. The
  port of the class is small (`UpdateCache` on each `setBG` change, `UpdateFlashValues` each tick), but it needs the client's
  world-change hook, so it is listed for the next step that touches the background state (not started here);
* the biome ids come from the world's `setBG` bytes (7f2); the scene's zone flags and tile counts are still the 7f2 stand-ins
  (the hallow block's `HolyTileCount` among them);
* `ColorOfTheSkies` without the atmosphere fade (plan 68 / 7f7a).

**Tests:** `cargo test --release -q -p trs_present -p trs_client -p trs_world` (rust/): exit 0; 33, 211 and 50 tests passed in
the three test binaries (0 failed). `cargo build --release --examples` passes; `build-draw-probe.sh`: exit 0, 0 errors.
VALIDATION_RULES.md: no row added (the biome draws are vanilla's arithmetic; the stand-ins above are open inputs, not decisions).

**Commit:** local only, explicit paths, no push (see the commit note at the end of this step).

## Handoff (after 7f4b)

**What is real now:** the surface draws of every zone set equal vanilla's on all 600 states (24,000 ticks), with the animated
frames and the change overlays exercised at nonzero values; the underground, cavern and underworld draws equal on 360 states
(7f3); the state equals vanilla on 600 states (7f1b). The client draws the biome layers before the world tiles behind `TRS_BG=1`.

**What 7f5 needs:** the cloud sprites (`DrawClouds_Distant`, `DrawClouds_Closer`, `DrawClouds_Closest`, `DrawCloud` through
`HorizonRenderer.DrawCloud`: Cloud.cs), their `Main.rand` draws and their order against the rest of `DrawSurfaceBG` (the clouds
are called at 60665, 60781 and 60852). The probe's cloud and horizon records are not in the surface digest yet (the caller is not
`DrawSurfaceBG*`): the 7f5 step must decide how the clouds enter the digest (a new recorder scope, or the caller rule extended),
and the cloud state (`Cloud.resetClouds` and `Cloud.UpdateClouds`, which the probe calls each tick) must be ported before the cloud draws. The sky calls
(`SkyManager.DrawToDepth`, `DrawRemainingDepth`) stay open for 7f7a: the probe's sky registry is the Martian sky only, so the
sky calls need a sky-by-sky sweep before they can be checked.

**Open for the user (none decided here; the earlier Handoffs' questions stay open):** (1) the black box's texture (7f3);
(2) `GlobalBrightness` carry (7f3); (3) the underworld's zoom (7f3); (4) the atmosphere fade for the background's sky colour
(plan 68 / 7f7a); (5) the scene scan and the fog and shimmer inputs (7f2). New, found in this step and not decided: whether the
client should draw the change overlays (the flash needs `BackgroundChangeFlashInfo` on the client; until then the overlays never
show there, while the port draws them when fed).

**Commit:** local only, explicit paths: `rust/crates/trs_present/src/bg_surface.rs`,
`rust/crates/trs_present/examples/bg_sweep_check.rs`, `rust/crates/trs_client/src/background.rs`,
`csharp/spike/headless/DrawRecordProbe.cs`, `tools/bg-sweep-status.json`, this plan. No push.

## 7f5 status (2026-12-08): the sun, moon, stars and clouds, behind TRS_BG=1

Ported literally: `Star.cs` (SpawnStars, Fall, Update, UpdateStars, StarFall, NightSetup) and `Cloud.cs` (addCloud,
RollRareCloud, Update, UpdateClouds, resetClouds, GetParallax, UpdateCloudParallax), and `Main.cs` 64225-64553
(DrawSunAndMoon, DrawStarsInBackground, DrawStar) and 60983-61060 (DrawClouds_Closest/Closer/Distant). Modules:
`trs_present::bg_sky` (stars, sun/moon, `SkyRun` shared by the sweep and the client), `trs_present::bg_cloud` (clouds,
the cloud digest), `Sheet::Sky` in `bg_draw`. The cloud draws go to their own output of `draw_surface_bg`, so the surface
digest keeps its meaning.

Gate (sweep p17 and p18, the same probe binary; logs and draw records cmp-equal; the baselines `[bg-state]`,
`[bg-surface]`, `[bg-surf]`, `[bg-draws]` equal p11):

| check | result |
|---|---|
| port states (7f1b-state) | PASS 600/600 |
| surface (7f4a) | PASS 600/600 |
| draw 7f3 | PASS 360/360 in scope |
| star state (count, dayCheck, 13 field hashes per tick) | PASS 600/600 |
| cloud state (12 field hashes of the 200 slots per tick) | PASS 600/600 |
| sun/moon draw and the sunMod/moonMod/starsHit outputs | PASS 600/600 |
| star draw (DrawStarsInBackground) | PASS 600/600 |
| cloud draw (the DrawClouds_* arguments) | PASS 600/600 |
| sky input check (the carried modY against vanilla) | PASS 600/600 |

What was wrong, and what fixed it:
* The cloud layout did not depend on the state's seed. The cause is host `Cloud.resetClouds` (host/Terraria/Cloud.cs, not in
  pristine), which reseeds `Cloud.rand` to 12346 and clears the array on every reset (a reference hook). The probe now runs
  the pristine reset body itself at DrawBG's point on tick 0 (`ProbeCloudReset`, after the tick's UpdateClouds, before
  DrawBG), so the per-state seed applies. host/ is not hand-edited (the rule); the hook is recorded here for whoever owns
  the generator.
* The distant cloud pass passed `push` (30) where vanilla passes `pushBGTopHack` = 0 at that call (Main.cs 60661-60665): cY
  off by 30. Fixed in `bg_surface`.

Not in the gate, and not done:
* The cloud sprites: vanilla draws the clouds through `HorizonRenderer.DrawCloud` (the horizon shader), which is 7g1. The
  client computes the cloud state and the draw list (the `SkyRun` and the surface's `cloud_draws`) but draws no cloud sprite.
  The visual difference is clouds missing in the client until 7g1.
* A hidden star's respawn: vanilla seeds it with a `FastRandom.CreateWithRandomSeed()` per call. The sweep never hides a star,
  so the gate does not reach it; the client draws it from its own stream (VALIDATION_RULES.md, the 2026-12-08 row).
* Wind is 0 in the sweep (the surface baseline depends on it), so the clouds' horizontal drift under wind is not exercised.
  `UpdateCloudParallax` is in the port and is not in the sweep (the camera's movement is not in the probe).
* The title screen's sun and moon grab, `starGame`, `drunkWorldGen` and the shimmer branches of the stars: asserted off.

Client (TRS_BG=1): `background.rs` builds the sky's inputs from the view (`sky_in`: time, day, atmosphere, the SetBackColor
colours, the surface gates) and runs DoUpdate's stars and clouds, DrawBG's reset, and the sky's draws (stars, then sun and
moon, before the surface). The stand-ins, in `BgInputs`: numClouds 60, moon type 0 (no event moons, no helmet), no boss
flags, no hard mode, no crimson, no dontStarve or tenth, player velocity 0, MaxWorldViewSize 1920x1200. Sky textures load
from the install (`load_sky_sizes`; a missing file is 1x1).

Smoke (`world_snapshot`, The_Dope_Base.wld at 2145,274 960x540): flag off at 12:00 is cmp-equal to reports/tmp-7c/ws/base.png.
Flag on at 12:00 and 00:00 both differ from flag off: noon about 40k pixels (AE), mostly the bright upper sky; midnight
about 4.2k pixels (the moon and stars). The noon sun is in the draw list (unit test `noon_draw_list_contains_the_sun`: two
sun sprites), but the sun is white on the near-white noon sky, so the crop shows no sun.

Tests: `cargo test --release -q -p trs_present -p trs_client -p trs_world` passes (33, 212, 50 tests).

Files: `rust/crates/trs_present/src/bg_sky.rs` (new), `rust/crates/trs_present/src/bg_cloud.rs` (new),
`rust/crates/trs_present/src/bg_draw.rs`, `rust/crates/trs_present/src/lib.rs`, `rust/crates/trs_present/src/bg_surface.rs`,
`rust/crates/trs_present/examples/bg_sweep_check.rs`, `rust/crates/trs_present/examples/bg_sweep_sky/sky_check.rs` (new),
`rust/crates/trs_client/src/background.rs`, `csharp/spike/headless/DrawRecordProbe.cs`, `csharp/client/PortDiag/DrawRecorder.cs`,
`tools/rewriter/Rewriter.cs`, `tools/bg-sweep-status.json`, `VALIDATION_RULES.md` (the 2026-12-08 row), this plan.

## Handoff (after 7f5)

7f5 is done for the sweep (every sky check PASS 600/600). Open for the next step:
1. 7g1, the horizon cloud shader: the client draws no cloud sprite. The draw list is ready (`SkyRun.clouds`, the surface's
   `cloud_draws`); what is missing is the shader pass.
2. The client's stand-ins (`BgInputs`): numClouds (vanilla sets it from the world), moon type and the event moons, the boss
   flags and the world flags, the player velocity. Each is a 7f7 or world-state input.
3. The host's `Cloud.resetClouds` reference hook (host/Terraria/Cloud.cs, `rand = new UnifiedRandom(12346)`): it is not in
   pristine and it changes the cloud layout of the oracle. The probe works around it (`ProbeCloudReset`); the generator
   owner should decide whether the hook stays.
4. Wind is 0 in the sweep: the cloud drift and the star motion under wind need a sweep with wind (the surface baseline
   would change, so it is a new baseline, not a gate edit).
5. The sweep's `[bg-sky-*]` lines are additive; the probe's CLOUD_DUMP lines are env-gated and off by default.

Commit: local only, explicit paths (the file list in "7f5 status"). No push.


## 7f6 status (2026-12-09): weather, rain and snow, behind TRS_BG=1

**Ported.** `Rain.cs` (`MakeRain`, `NewRain`, `Rain.Update` with the splash dust, `DrawRain`), `Main.snowing` (snow and
blizzard dust) and `Sandstorm.EmitDust` (sandstorm dust, its weighted colour pick), in `trs_present::bg_weather` (new;
`WxEnv` scalar inputs, `WxWorld: DustWorld` for the tile solidity and wall tests). The dust pool and `dust_water` table are the
7b ones. Sheet `Images/Rain` added to `bg_draw`. The rewriter now also rewrites `DrawRain` (`tools/rewriter`, one edit in host/).

**Checks.**
- Weather probe (`WX_SWEEP=1`, `ProbeWeatherSweep` in `csharp/spike/headless/DrawRecordProbe.cs`, 33 states over 40 ticks, 1320
  ticks; states: rain at three cloud alphas and three winds, jump and fall, under ground, zone off, snow, blizzard, sandstorm
  at two severities and off, few and no sand). Checker `rust/crates/trs_present/examples/bg_weather_check.rs`.
  Result: make 33/33, dust 33/33, draw 33/33, rain 33/33, all PASS. Zero vanilla throws.
- Two vanilla runs (`reports/tmp-7c/probe-bg/wx-sweep-w1.log`, `wx-sweep-w2.log`): byte-identical.
- Negative control: one corrupted dust digest in a copy of the log gives the expected FAIL.
- Regression: `bg-draw-sweep-p19.log` (all 600 background states, six slices, new probe build): `[bg-]` lines byte-identical
  to p17 (the only other difference is an assembly GUID inside an existing `LoadTextures` stack line). Gates: state 600/600,
  draw 360/360, surface 600/600, sky 600/600 (all six sky checks).
- Tests: `cargo test --release -q -p trs_present -p trs_client -p trs_world`: all binaries ok (33, 217, 50 passed; the
  `bg_weather` unit tests are among the 217).
- Flag off: the world snapshot cmp against `reports/tmp-7c/ws/base.png` identical. Flag on (`TRS_BG=1`): smoke run clean.
- `tools/bg-sweep-status.json`: new `weather` block (states, ticks, throws, the four scope counts, coverage, negative control).
- VALIDATION_RULES.md: a row under "Expected engine-design differences" (weather's client-stream draws; drops move once per tick).

**Stand-ins on the client (`background.rs`, `weather_env`), named as 7f inputs:** desert sand tile count 0; sandstorm off;
snow count from the scene scan; gfx quality 1.0; `any_danger` and deerclops false; player vy 0; camera scaled size at zoom 1;
AllowRain always on; drops are spawned once per tick; the sweep's light is zero; the weighted pick uses a fixed seed
(`WEIGHTED_SEED`, 20262210). Snapshot fields used: `raining`, wind, cloud alpha (v11/v12). No invented snapshot fields.

**Not ported, and why:** `UpdateWeather` (the weather state machine; the sweep sets its outputs, the client has none of it yet),
the ambience sounds (`Main.Ambience`: audio), `AmbienceServer` (the sky entities belong to 7f7a), `NewRainForced` (no caller
in the sweep), `Dust.UpdateDust` (not wired: the dust layer of 7b owns it).

**Open, not decided here:** `Math.Pow` last-bit risk when atmo is not 1 (the sweep uses 1; the Rust side matches on all 33
states, a non-1 atmo has no vanilla run yet). Flag-on rain is not checked visually: the dry sample world has no rain, and the
unit tests cover the spawn, fall and zone rules. The user's open decisions are untouched.

**Files:** `rust/crates/trs_present/src/bg_weather.rs` (new), `rust/crates/trs_present/examples/bg_weather_check.rs` (new),
`rust/crates/trs_present/src/bg_draw.rs`, `rust/crates/trs_present/src/lib.rs`, `rust/crates/trs_client/src/background.rs`,
`rust/crates/trs_client/src/main.rs`, `csharp/spike/headless/DrawRecordProbe.cs`, `tools/rewriter/Rewriter.cs`,
`tools/bg-sweep-status.json`, `VALIDATION_RULES.md`, this plan.

## Handoff (after 7f6)

7f6 is done for the sweep (weather 33/33 on every scope; the 7f1-7f5 gates unchanged on p19). Open for the next step:
1. 7f7a (sky framework and the ambient sky): the sky registry and the ambient entities. `AmbienceServer` is its input.
2. The weather state machine (`UpdateWeather`) is not on the client: the rain flag comes from the snapshot's `raining`. A
   weather-state sweep is needed before any rain start/stop is claimed as ported.
3. The client's weather stand-ins (listed in "7f6 status") are 7f or world-state inputs; the desert sand count and the
   sandstorm flag need the scene scan.
4. The `Math.Pow` non-1 atmo case needs a vanilla run with atmo ≠ 1 before it is a PASS.
5. A visual check of flag-on rain belongs to the user's quiet-machine validation, not this step.

Commit: local only, explicit paths (the file list in "7f6 status"). No push.

## 7f7a status (2026-12-09): the sky registry, AmbientSky, AmbienceServer and the ambient sweep (parts A-C)

Part D (the sky markers in the BG draws and the client `TRS_BG=1` wiring) is not done; see "Handoff (after 7f7a)".

* **Registry** (`trs_present::sky_registry`, commit 576480d): `SkyRegistry` (the vanilla `SkyManager` semantics: the active list
  with move-to-end on activate, the depth tracker `DrawToDepth`/`DrawRemainingDepth`, `ProcessCloudAlpha`, the tile colour),
  `CustomSky` (with `as_any_mut`, so the owner reaches its own sky), `SnapshotLookup` (the `lookup` a sky gets during a call,
  built from the flags, so no borrow conflicts), `FilterManager` (insert after the first entry of equal or higher priority,
  limit 16), `OverlayManager`, and the vanilla lists `VANILLA_FILTERS` (26) and `VANILLA_OVERLAYS` (2). 10 unit tests.
* **AmbientSky** (`trs_present::sky_ambient`, `sky_ambient.rs`): the entity kinds and constructors in vanilla's RNG order, the
  group `CreateGroup` ports, the update (fade, magnet and EOC motion), the draw (`CommonDraw` depth test) and `Spawn`.
  One fact the sweep found: `FastRandom` is a struct, so `new XGroupSkyEntity(player, random)` advances a copy; the port
  runs each group member constructor on a copy (`let mut copy = *r`), and the group loop then draws from the same state.
  The other fix: `Eyeball` is a plain `EOCSkyEntity` (the EOC texture, 3 rows); the EOS texture branch is for `Crimera` and
  `EOSSkyEntity` only.
* **AmbienceServer** (`trs_present::sky_ambience`): the spawn timer (`Main.rand.Next(600, 7200)`, halved on the tenth
  anniversary world), the `_spawnConditions` in insertion order, the secondary per-player conditions, the forced spawns in
  reverse order, the `Main.rand.Next(5) < 3` fallback, the seed (`Main.rand.Next()` at serialize). The sound side is not
  here. The loopback path (`NetManager`, `QueueMainThreadAction`) is not probed; the sweep spawns through `Spawn` directly.
  4 unit tests.
* **AMB sweep**: `csharp/spike/headless/DrawRecordProbe.cs` `ProbeAmbientSweep` (`AMB_SWEEP=1`; `reports/tmp-7c/bin/run-amb-probe.sh`
  runs it with `BG_SWEEP_FROM=BG_SWEEP_TO=0`, so the BG loop is empty). The vanilla sky set is registered as
  `ScreenEffectInitializer` does (no filters or overlays); 18 types x day/night x wind = 72 states, 30 ticks each. Per tick:
  `[amb-e]` (every entity, slot order, 26 fields), `[amb-draw]` (the four depth-band calls, digested). The rewriter records
  `AmbientSky`'s sprite draws through `SkyEntity.CommonDraw` (added to the rewriter's scope and targets; `host/` regenerated only
  by `tools/rewriter`, 1 edit). Runs: `a1` and `a2` byte-identical (cmp), `a3` after the frame-field fix.
* **Gate** (`amb_sweep_check`, `tools/bg-sweep-status.json` key `7f7a_ambient`): ambient sky states PASS 72/72, ticks PASS
  2160/2160, entities checked 10530, fields checked 226620, fields not modelled 0, mismatches 0.
* **Existing gates**: `cargo test --release -q -p trs_present` 231 passed. The flag-off BG sweep rerun (`p20` against `p19`): the draw record
  (`bg-draw-record-p20.jsonl`) is byte-identical to p19; the sweep log is identical except the assembly GUID in the first line
  and the per-slice `[sweep] LoadTextures stopped` line (the probe was rebuilt; the GUID changes per build). The rewriter change touches only `AmbientSky.CommonDraw`, which the BG sweep does not
  activate (the BG probe registers only Martian).

Open, not decided here: the probe's ambient entity draws use the `SkyEntity.Draw` depth scales as vanilla (pixie and
gastropod -0.1, seagull -1.5, default 3.0); the `ColorOfTheSkies` and the atmosphere fade come from the probe's fixed inputs,
so the real `Main` values are checked in part D only.

## 7f7a flag-off rerun (2026-12-09)

The BG draw sweep with the rebuilt probe (`p20`) equals `p19` (draw record byte-identical; sweep log identical except the assembly GUID line). Flag-off output is unchanged by parts A-C.

## 7f7a part D1 (2026-12-09): sky markers in the background

The 36 vanilla DrawToDepth/DrawRemainingDepth sites are in place as `sky_to_depth`/`sky_remaining` markers: `draw_surface_bg` (mushroom, back mountains 1 and 2, forest, corrupt, desert, jungle, hallow, hallow block, snow, crimson, good/evil desert, both cloud backgrounds, the end) and `draw_underworld_background` (ResetDepthTracker, one marker per layer, DrawRemainingDepth unless fullscreen). With the sky off (`None`), the output is unchanged: `bg_sweep_check --port` on `bg-draw-sweep-p20.log` gives PASS 600/600 for the port, surface and sky checks, 0 failures; `cargo test -p trs_present` 231 passed.

D1b (the flag-on digest gate) is done: see "7f7a part D1b status" below. Also `trs_client` did not build at HEAD (`Sheet::Ambient` had no arm in `to_sprites`); fixed in this commit.

## 7f7a part D1b status (2026-12-09): the BG_AMB scope, the flag-on digest gate

The probe (`BG_AMB=1`, `csharp/spike/headless/DrawRecordProbe.cs`: `ProbeBgSweepAll` and `BgAmbSetup`) turns the ambient sky on for every BG state: the type `AmbTypes[sn % N]`, the seed `20263009 + sn`, spawned before the ticks; `SkyManager.Update` per tick before DrawBG. It logs `[bg-amb-in]` (the inputs), `[bg-amb-spawn]`, `[bg-amb-state]` (the active flag per tick) and `[amb-size]` (the ambient textures). The probe registers the full ScreenEffectInitializer list before the states (the moon lord skies are read by `AnActiveSkyConflictsWithAmbience`).

Runs: `reports/tmp-7c/bin/run-bg-amb-probe.sh amb1` and `amb2` (the same procedure; `[amb-size]` is in the aggregate). The sweep logs and the draw records are byte-identical.

Checker: `bg_sweep_check --port` on the log: a log with `[bg-amb-spawn]` runs the sky through `SkyRegistry` (`examples/bg_sweep_amb/amb_world.rs` reads the lines; the `SkyWorld` is the one of `amb_sweep_check.rs`). Result: spawn active mismatches 0; tick active PASS 24000 FAIL 0; port 600/600; surface 600/600; draw 360/360; surface draw 600/600. Flag-off on `p20`: unchanged (600/600, 360/360).

Two findings, both recorded in the code: (1) `DrawRecorder` files a draw by its direct caller, so the ambient draws (called from the entities) are in the general digest, first in the tick (before the underworld and the background), not in the surface digest; the checker splits them that way (the client keeps one ordered list, so the draw order is unchanged). (2) `DrawSurfaceBG` resets the depth tracker (Main.cs 60675); the port's `draw_surface_bg` does it before the surface layers now.

Also in D1b: `trs_client` did not build at HEAD (`Sheet::Ambient` had no arm); fixed.

## 7f7a status (D2): the client `TRS_BG=1` wiring

`rust/crates/trs_client/src/background.rs`: under `TRS_BG=1` the layer has an `AmbClient` (the registry with `AmbientSky` bound as "Ambience", the `AmbienceServer` created on the first tick, the seed `20263009`). Each tick, before the surface: the server's spawns (`spawn_on_registry`), then the registry update, then the surface and underworld draws with `SkyCalls` (their markers draw into the list in order). Flag off: `amb` is `None`, so the calls are the sky-less ones.

Checks: flag-off `world_snapshot` at 2145,274 960x540 12:00 is cmp-equal to `reports/tmp-7c/ws/base.png` (run before and after the commits); flag-on (`TRS_BG=1`) smoke at 12:00 and 00:00 exits 0 with no panic or validation error (no visual claim); `cargo test --release` for `trs_present` 231, `trs_client` 33, `trs_world` 50, all pass.

**Stand-ins still open (the client does not carry these yet; they are not parity):** the local player stands at the screen centre (no player list in the view); the wind, hard mode, pumpkin/snow moon and happy-windy-day read as off; the butterfly chance is 0; the ocean line is 0; the ambient texture sizes are not loaded on the client (the ambient sprites are drawn at 0 size). A later sub-step needs the view to carry these, and the BG_AMB gate on the client side (a visual check is the user's quiet-machine validation).

## Handoff (after 7f7a)

7f7a is closed (parts A-D; see "7f7a status (D2)" for the client stand-ins that remain open and are not claimed as parity).
1. The sky markers: vanilla calls `SkyManager.Instance.DrawToDepth` or `DrawRemainingDepth` 36 times (Main.cs lines 53790,
   53886 in `DrawBackground`; 60739-62804 in `DrawSurfaceBG` and the underworld). Each call must become a
   `SkyRegistry::draw_to_depth` or `draw_remaining_depth` at the same point of `bg_surface::draw_surface_bg` and
   `bg_draw::draw_underworld_background`, with a `SkyRegistry` and `SkyWorld` parameter. With the sky off the registry is empty
   and the output must not change (flag-off byte equal).
2. Verification: the BG probe registers only Martian, so it cannot check the markers. Activating the ambient sky under a flag in
   the BG probe (the same `ProbeAmbientSweep` registration and spawns) and comparing the `[bg-draws]` digests is the gate.
3. The client: `TRS_BG=1` in `rust/crates/trs_client/src/background.rs` and `main.rs` (the registry, the ambient sky, an
   `AmbienceServer` tick, the sky inputs from the view: `ColorOfTheSkies`, `atmo`, the window, the ocean line).
4. Flag-off: world snapshot cmp against `reports/tmp-7c/ws/base.png` (`world_snapshot ../reports/tmp-7c/ws/The_Dope_Base.wld
   ../reports/tmp-7c/ws/7f7a.png 2145,274 960x540 1 12:00`, rerun at the end). Flag-on smoke at 12:00 and 00:00 (no visual
   claim; the visual check is the user's quiet-machine validation).
5. `cargo test --release -q -p trs_present -p trs_client -p trs_world`; the plan entries above updated; a commit with explicit
   paths.

## 7f7b status (2026-12-09): the event and boss skies

The sprite parts of the twelve event and boss skies in `GameContent/Skies/` are in `trs_present`: `sky_events.rs` (Aurora state only, Blizzard, Sandstorm, Moon Lord, Nebula, Solar, Stardust, Vortex) and `sky_events_drift.rs` (Lantern, Martian, Party, Slime). Each is a literal port of its vanilla class (the fields, `Update`, `Draw` and the depth bands). The registry gained `CustomSky::activate_with` and `SkyRegistry::activate_with` (the event skies read the world at activation: the meteors, stars, bolts, pillars, lanterns, balloons, slimes and UFOs), `as_any_mut` for the checker, and `SkyWorld` gained the window size (`screen_width`/`screen_height`, `Main.screenWidth`/`Height`) and the event inputs.

Probe: `csharp/spike/headless/DrawRecordProbe.cs` `ProbeEventSweep` (`EVT_SWEEP=1`, after the AMB phase): 17 names (the 12 skies and the five Monolith names: the Moon Lord player variant and the Nebula, Solar, Stardust and Vortex Monolith variants) x 4 variants, 68 states, 160 ticks, the `[evt-*]` lines. The rewriter (`tools/rewriter`, `draw-record`) now also rewrites the eleven sky files that draw sprites (Aurora has none: its draw is the vertex strip); 26 sites in 11 files, 0 manual. Runs `e1` and `e2` are byte-identical (`reports/tmp-7c/bin/run-evt-probe.sh`).

Checker: `rust/crates/trs_present/examples/evt_sweep_check.rs`. Result: event sky states PASS 64/68, ticks PASS 10880/10880, fields checked 62720, fields not modelled 0. Per sky: Blizzard, Lantern, Martian, Moon Lord and its Monolith (8/8), Nebula (8/8), Party, Sandstorm, Slime, Solar (8/8), Stardust (8/8), Vortex (8/8) all PASS. The four failing states are Aurora v0-v3: the vanilla draw throws in the headless probe (`KeyNotFoundException 'Aurora'`, 160 throws per state, the filter is not loaded), and its draw is the vertex-strip pass (7g5), not ported. The state is compared and matches; the draw is not verified.

Bugs found by the sweep and fixed (the port, not the probe):
1. `Color(Vector4)` truncates each channel (`(byte)(c * 255)`); the port rounded half to even. Checked on MoonLord and Solar (185.68 gives vanilla 185; 100.98 gives 100). `color_from_vec4` is used only by the event skies.
2. The event skies read `Main.screenWidth/screenHeight` (800x600 headless); the port used `max_screen` (`maxScreenW/H`, the ambient sky's value). `SkyWorld` now carries the window size; the probe logs `scrW`/`scrH`.
3. The sky code reads `Main.screenPosition`; the checker fed `Main.Camera.UnscaledPosition`. The checker now reads the probe's `sp` (`[evt-camp]`).
4. `Array.Sort` is an unstable introsort in .NET, and the stars (2,000, many equal depths) and the other sorted arrays depend on its tie order. `sky_events.rs` `net_sort` is a port of `ArraySortHelper` (quicksort, insertion sort at 16, heapsort past the depth limit); Solar, Nebula, Stardust and Martian use it.
5. `sky_events_drift.rs` Lantern/Martian/Party/Slime and the Monolith names checked against the probe with no further change.

Gates (all run after the changes above): flag-off BG draw sweep `p21` (`bg_sweep_check --port`): port 600/600, draw 360/360, surface 600/600, sky checks 600/600 each; the draw record is byte-equal to `p20`. BG_AMB flag on `amb3`: spawn mismatches 0, tick active 24000/24000. Ambient `amb_sweep_check` on `a4`: 72/72. Weather `bg_weather_check` on `w2`: 33/33. `world_snapshot` flag off (2145,274 960x540 12:00): cmp-equal to `reports/tmp-7c/ws/base.png`. Flag on (`TRS_BG=1`) at 12:00 and 00:00: exit 0, no panic (smoke; no visual claim). `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 231, 33, 50 pass. The results are also in `tools/bg-sweep-status.json` under `7f7b_events`.

Client (`rust/crates/trs_client/src/background.rs`, under `TRS_BG=1` next to `AmbClient`): the seventeen event names are bound in the same registry under their vanilla names, and `Sheet::Event` has its to_sprites arm. The ambient world now sets the window size. Stand-ins, not parity: nothing activates the event skies (the view carries no event state), their texture sizes are not loaded, and their random streams are seeded at construction.

Not ported or not verified: Aurora's vertex-strip pass and its draw (7g5); CreditsRollSky (7f8). Vanilla `PartySky.Opacity` is never set, so `PartySky` returns at its opacity check and never draws; the port keeps the early return (literal). The `net_sort` helper is available for the other sorts of the port, which have not been audited.

## Handoff (after 7f7b)

1. Aurora: the vertex-strip pass (`DrawAuroraSky`, AuroraSky.cs 58-66 and 401) needs the 7g5 shader path. Its draw is unverified until then, and the headless probe needs the Aurora filter loaded (or a probe path that records the strip), or the state alone is the gate.
2. The client: the event triggers (the server's event state in the view: the Solar and Vortex eclipses, the Blood Moon and the Moon Lord, the Martian, the Lantern night, the Party, the boss skies) decide `activate_with`, the same as `AmbienceServer` does for the ambient sky. The event sky textures need sizes on the client (`Sizes` is empty now), and their RNG seeds come from the view's stream, not the constructor.
3. The `net_sort` helper: audit the other `Array.Sort`/`List.Sort` uses in the ports the same way (the tie order is part of the draw order).
4. The truncation of `Color(Vector4)` (fix 1 above) should be checked against any other `Color(Vector4)` in the ports that the sweeps do not yet cover.
5. CreditsRollSky stays with 7f8; the shader passes stay with 7g.

## 7f8 status (close-out) (2026-12-09): the regression, the sub-step table, the leftovers for 7g, the open decisions

**Scope.** Documentation and verification only; no porting in this step. Not ported, and listed as an open user decision: `OldDrawBackground` (the backgrounds-off path, Main.cs 55236-56288, 1,053 lines) and the credits-roll sky (`GameContent/Skies/CreditsRoll`, 1,621 lines). The flag-off path is unchanged. Nothing is marked PASS that the reruns below did not produce.

**Regression, rerun on 2026-12-09** (`rust/`, release; the checkers read the recorded logs in `reports/tmp-7c/probe-bg`; output lines copied from the run):

| Gate | Actual output (this rerun) | What it covers |
|---|---|---|
| Background state (7f1b, 7f1b-layers) | `port states 600 PASS 600 FAIL 0`; `port field-ticks pass 480000 fail 0` | 600 states x 40 ticks: the 20 state fields, and the 10 surface and 10 final fields (`final` 600/600) |
| Surface geometry (7f1b-geo) | `surface states 600 PASS 600 FAIL 0`; `surface field-ticks failing: {}`; `final ... failing: {}` | `bgTopY`, `bgStartX/Y`, `bgScale`, `bgParallax`, `bgWidthScaled`, `ColorOfSurfaceBackgroundsModified`, `cloudBGAlpha`, `cloudBGX`, `scAdj`; 24,000 ticks |
| 7f3 draw | `draw underground / cavern / underworld: states PASS 120 FAIL 0`; `draw PASS 360 / 360 in scope` | 120 states per depth band, 4,800 ticks each; the lit branches are not exercised (no lit probe) |
| 7f4b surface draw | `surface draw PASS 600 / 600 in scope; skipped 0 states` | all 10 zone sets x 5 depths; the biome layers, hallow block and underworld overlay; the cloud sprites are not in this digest |
| Sky (7f5) | star state, cloud state, sun/moon draw, star draw, cloud draw and sky input check: each `PASS 600 / 600` | all 600 states: stars, sun and moon, clouds (state and draw lists); cloud sprites are drawn only in 7g1 |
| Weather (7f6) | `weather make 33/33`, `dust 33/33`, `draw 33/33`, `rain 33/33`, `all PASS 33/33` | 33 states x 40 ticks (1,320 ticks): rain at three cloud alphas and winds, jump and fall, underground, zone off, snow, blizzard, sandstorm, few and no sand |
| Ambient sky (7f7a) | `ambient sky states PASS 72/72, ticks PASS 2160/2160, entities checked 10530, fields checked 226620, fields not modelled 0, mismatches 0` | 18 types x day/night x wind, 30 ticks |
| BG_AMB flag-on gate (7f7a D1b) | `BG_AMB: spawn active mismatches 0; tick active PASS 24000 FAIL 0`; port 600/600, surface 600/600, draw 360/360 | all 600 background states with the ambient sky active, 24,000 ticks |
| Event and boss skies (7f7b) | `event sky states PASS 64/68, ticks PASS 10880/10880, fields checked 62720, fields not modelled 0`; the four failures are Aurora v0-v3 | 17 names x 4 variants, 160 ticks. Aurora 0/4 is not verifiable headless: the vanilla draw throws (`KeyNotFoundException 'Aurora'`), and its vertex strip is 7g5 |

Every line matches its recorded value. No gate has regressed; the Aurora 0/4 is the known, recorded gap.

**Two-run byte identity, per probe family** (`cmp` of the recorded runs, checked in this step):

| Probe family | Runs | Result |
|---|---|---|
| Background state sweep (7f1a) | p1, p2 | identical (sweep log) |
| Background draw sweeps (7f3-7f5) | p9/p10, p11/p12, p17/p18 | identical (sweep logs); p11/p12 draw records identical |
| Background draw sweep, flag-off after the sky (7f7a) | p20, p21 | draw records identical; the logs differ only in the assembly GUID line and one per-slice `LoadTextures` stack line, equal after masking the GUIDs |
| BG_AMB flag-on (7f7a D1b) | amb1, amb2, amb3 | amb1/amb2 sweep logs and draw records identical; amb2/amb3 draw records identical |
| Ambient sky (7f7a) | a1, a2; a3, a4 | a1/a2 identical (sweep log and draw record); a3/a4 equal after masking the GUID (one line) |
| Event and boss skies (7f7b) | e1, e2 | identical (sweep log and draw record) |
| Weather (7f6) | w1, w2 | equal after masking the GUID (one line); the 7f6 record says the two runs are byte-identical |
| Geometry and layers (7f1b-geo, 7f1b-layers) | p3/p4, p5/p6 | not rerun here; the recorded runs are byte-identical (their sections) |

**Regression, other checks:**
- `cargo test --release -q -p trs_present -p trs_client -p trs_world`: exit 0; `trs_client` 33 passed, `trs_present` 231 passed, `trs_world` 50 passed; 0 failed.
- Flag-off world snapshot: `world_snapshot ../reports/tmp-7c/ws/The_Dope_Base.wld ../reports/tmp-7c/ws/7f8.png 2145,274 960x540 1 12:00` (`TRS_BG` unset), `cmp` against `reports/tmp-7c/ws/base.png`: **identical**. The snapshot prints `validation errors 0 warnings 0; sheets 9/9 arrived, 0 failed`.

**(a) Sub-steps 7f1a-7f7b** (in order; the split decision is `413e26e`, "7f split into 7f1-7f8", 2026-12-08):

| Sub-step | Commits | What it covers | Count (as recorded) |
|---|---|---|---|
| 7f1a | `9f27aea` | background probe sweep, the census and the two-run check | 600 states, 24,000 ticks, 0 throws; two vanilla runs byte-identical |
| 7f1b | `4fa4d1a` | background state machine (state part) | 20 fields, 480,000 of 480,000 field-ticks equal |
| 7f1b-geo | `41a4d2a` | surface geometry (`DrawBG` prelude, `DrawSurfaceBG`, `SetBackgroundOffsets`) | 10 surface fields, 600/600 states |
| 7f1b-layers | `cb64960` | `DrawBackground` layers' state writes | final 10 fields, 600/600 states; 7f1 state complete |
| 7f1c | `00b06de` | client background layer behind `TRS_BG=1`, state held; 7f1 closed | flag-off snapshot identical |
| 7f2 | `ae5a7fc` (partly), `ffb25cd` (closed) | world header rows, `setBG` ids, snapshot v12 day rate, client feed of wind, clouds and six zone bits | header 44/44; snapshot sweep 718 ticks, 34,594 rows, 0 mismatches; scene scan and four inputs open |
| 7f3 | `a8cd911` (probe and first part), `40dbdde` (closed) | underground, cavern and underworld draws (`DrawBackground`'s layers, `DrawUnderworldBackground`) | draw 360/360 |
| 7f4a | `f13fd99` | forest and beach surface draws (superseded in scope by 7f4b) | 120/120 |
| 7f4b | `e27188c` | biome surfaces, hallow block, underworld area-12 overlay | surface 600/600, all 10 zone sets |
| 7f5 | `95daa96` | stars, sun and moon, clouds (state and draw lists) | six sky checks 600/600 each |
| 7f6 | `d2193d9` | rain, snow and sandstorm dust, `DrawRain` | weather 33/33 |
| 7f7a | `576480d` (registry), `290b089` (AmbientSky, AmbienceServer, AMB sweep), `27f180a` (flag-off rerun), `76427ca` (D1 markers), `d174556` (D1b BG_AMB gate), `2262716` (D2 client) | sky registry, ambient sky, sky markers in the background | ambient 72/72; BG_AMB tick active 24,000/24,000, spawn mismatches 0 |
| 7f7b | `3de80d5` (sky sprites), `165fd6a` (probe, rewriter), `eaca87d` (client), `04e5453` (status) | event and boss skies (twelve skies, Monolith variants) | events 64/68 (Aurora 0/4), ticks 10,880/10,880 |

**(b) Leftovers for 7g, with reasons:**
- **Shader passes of the skies and the horizon (7g1, 7g5):** the `HorizonClouds` shader and the horizon renderer. Vanilla draws the cloud sprites through `HorizonRenderer.DrawCloud`, so the client computes the cloud draw list but draws no cloud sprite until 7g1. The sky shader passes of the Moon Lord and pillar skies are 7g5.
- **Screen filters (7g5):** `Filters.Scene` (the 7g table says 25 entries; the 7f7a registry lists `VANILLA_FILTERS` with 26 names). Which count is right is to be checked when 7g5 runs; it is not decided here.
- **Aurora (7g5):** the vertex-strip pass and its draw (`DrawAuroraSky`, AuroraSky.cs 58-66 and 401). Aurora's state is unverified (0/4), because the vanilla draw throws headless.
- **Vertex strips (7g4):** `VertexStrip.cs`, the eight `*Drawer.cs` files, `FinalFractalHelper`, and `MaskedFade`; the projectile and NPC types waiting on them are in the 7d7 leftover table.
- **Per-frame lights (7g6):** the 332 `Lighting.AddLight` sites. The lit branches of the 7f3 layers (the 9-slice and 4-slice branches, the `!drawToScreen` tile quads with lit tiles, the rock and magma fades) never run in the sweep, because its light is zero; they need a lit probe run, with 7g6's light setup.
- **Dye shaders on backgrounds:** none ported; the sweeps draw no dyed background. Whether vanilla binds a dye to any background draw is to be checked by grep in 7g3, not assumed here.
- **Events not yet triggered on the client (not a 7g item):** the event skies are bound in the client's registry, but nothing activates them (see (d)).

**(c) Open user decisions** (collected from all the 7f Handoffs; none decided here):
1. **`OldDrawBackground`** (the backgrounds-off setting, Main.cs 55236-56288, 1,053 lines): port in 7f, or move to step 8 (UI). *Recommendation only: step 8.* Not in the sweep: it needs its own probe.
2. **Credits-roll sky** (`GameContent/Skies/CreditsRoll`, 1,621 lines): port in 7f, or move to step 8 (UI). *Recommendation only: step 8.*
3. **Mouse-text pulse at the background's start:** the client's own pulse, started at 0 (the current choice; VALIDATION_RULES row 2026-12-08), or the vanilla value (222 at t=0) (7f2 closing; the probe's value at t=0 is 222).
4. **Shimmer alpha** (`Main.shimmerAlpha`): client-kept visual state, or a snapshot field (7f2 closing, question 1).
5. **Graveyard fog intensity** (`Main.GraveyardVisualIntensity`): client-kept, or a snapshot field (7f2 closing, question 1).
6. **Worlds before file version 323** (88-322): read their `setBG` bytes, or keep the stand-in ids (7f2 closing, question 3; `rest_of_world_flags` would have to run for older files).
7. **Scene scan** (`SceneMetrics.cs`, 926 lines; the beach, glowshroom and the evil, blood, holy, honey, snow and jungle tile counts): port it, or keep the stand-ins at 0 (7f2 closing; 7f3 Handoff; 7f6 for the desert sand count and snow).
8. **BlackTile texture:** `Images/BlackTile` is not in the install, so the black box draws the white stand-in under vanilla's tint. Is the white stand-in acceptable, or should the client create vanilla's tile (7f3, open question 1)?
9. **GlobalBrightness carry:** the layers' brightness uses the previous tick's `GlobalBrightness` (`GB_prev`) as the carry; other writers are not checked. Is that carry right (7f3, open question 2)?
10. **Underworld zoom:** vanilla's underworld transform, or the view's zoom (7f3, open question 3).
11. **Change overlays on the client:** the overlay's flash needs `BackgroundChangeFlashInfo` and a world-change hook on the client, which does not exist. Should the client draw the change overlays (7f4a and 7f4b Handoffs)?
12. **Atmosphere fade for the background's sky colour:** feed `UpdateAtmosphereTransparencyToSkyColor` to the background, or not. The owner is plan 68 and 7f7a (7f4a; the client uses the view's `sky_color` without the fade).
13. **The surface draw's `Main.rand` stream:** share one stream with the cloud update, or keep the layer's own stream (7f1c Handoff).
14. **Host `Cloud.resetClouds` hook:** `host/Terraria/Cloud.cs` reseeds `Cloud.rand` to 12346 and clears the array on every reset; it is not in `pristine/`. Keep the hook or remove it; the generator owner decides (7f5 Handoff item 3; the probe works around it with `ProbeCloudReset`).

**(d) Client stand-ins still in place** (`trs_client/src/background.rs` and `main.rs`, under `TRS_BG=1`; none is a parity claim):
- Scene: zone beach and glowshroom, and the evil, blood, holy, honey, snow and jungle tile counts, all 0 (the six player zone bits come from the held dump); the `HolyTileCount` stand-in also drives the hallow block.
- Shimmer alpha 0; graveyard fog 0; mouse-text colour from the client's own pulse (decision 3).
- `underworldBG` 10, 11, 12, 13, 9 (the sweep's values, not read from the world); `gfxQuality` 1.
- `GlobalTimeWrappedHourly` = ticks / 60 (vanilla uses real seconds); `magmaBGFrame` advances once per drawn frame, 8 frames a step, 3 steps.
- `GetBackgroundCounter` = the client's tick count (vanilla: `GameUpdateCount`).
- Change overlays' flash 0 (no `BackgroundChangeFlashInfo` on the client, decision 11).
- `ColorOfTheSkies` without the atmosphere fade (decision 12).
- Black box: the white stand-in texture (decision 8); the underworld drawn with the view's zoom (decision 10).
- Menu and camera values from the sweep; `caveParallax` 0.88 and `offScreenRange` 200 (the probe's values, not the live ones).
- Sky (7f5): `numClouds` 60; moon type 0 (no event moons, no helmet); no boss flags; no hard mode, no crimson, no dontStarve or tenth; player velocity 0; `MaxWorldViewSize` 1920x1200. Sky textures load from the install (a missing file is 1x1).
- Weather (7f6): desert sand count 0; sandstorm off; snow count from the scene scan (0); `any_danger` and deerclops false; player vy 0; camera scaled size at zoom 1; AllowRain always on; drops spawned once per tick; the weighted pick uses the fixed seed `WEIGHTED_SEED` (20262210); `UpdateWeather` is not on the client (the rain flag comes from the snapshot's `raining`).
- Ambient (7f7a D2): the local player stands at the screen centre (no player list in the view); wind, hard mode, pumpkin and snow moon, happy-windy-day read as off; butterfly chance 0; ocean line 0; ambient texture sizes not loaded (drawn at size 0); `AmbienceServer` seed 20263009.
- Events (7f7b): nothing calls `activate_with` (the view carries no event state; the server's triggers come in a later sub-step); event sky texture sizes not loaded (`Sizes` empty); their random streams are seeded at construction.
- Clouds: the cloud state and draw lists are computed; no cloud sprite is drawn (7g1).

**(e) Verified only by smoke, or waiting for the user's quiet machine:**
- Flag-on renders are smoke only: the 7f3 underground view (`world_snapshot` at 2145,274 and 2145,900/400), the 7f4a and 7f4b forest surface, the 7f5 sun, moon and stars at 12:00 and 00:00 (the sun is white on the noon sky, so it does not show in the crop), the 7f6 rain (the dry sample world has no rain; the unit tests cover spawn, fall and zone rules), the 7f7a ambient sky at 12:00 and 00:00. None is a visual claim.
- Not checked on screen at all: the lit background (a cave or lava view with the light on; the lit branches of 7f3), the underworld with the vanilla zoom, the change overlays, the event skies, the Aurora, the clouds (no sprite until 7g1), the weather at full strength.
- The on-screen comparisons per category (backgrounds: underground, cavern, underworld, surface and biome layers, sky, weather, ambient; events) wait for the user's quiet machine and are not run.

**(f) Engine-design differences and their `VALIDATION_RULES.md` rows:**
- 2026-12-08, the mouse-text pulse (the client's own copy, started at 0): row at the 2026-12-08 entry about `Main.mouseTextColor`. Shared by the NPC, projectile and background layers.
- 2026-12-08, stars and clouds from the client's own seeded streams (`SkyRun::for_world`): the row about `Star.SpawnStars` and `Cloud.rand`.
- 2026-12-09, weather from the client's own stream; the drops move once per client tick: the weather row.
- 2026-12-09, **added in this step**: the ambient and event skies' random draws come from the client's own seeded streams (the AmbienceServer seed `20263009`; the event skies' seeds at construction). Before this step no row recorded it, although 7f7a's plan text called for one. The row is announced in the reply to the user.
- The draw-time order of the background and sky draws is vanilla's; no row is needed for it.

**Found while closing (not decided; engineering follow-ups):**
- `net_sort` (`sky_events.rs`) is a port of .NET's `ArraySortHelper`; the other `Array.Sort`/`List.Sort` uses in the ports are not audited for the tie order (7f7b Handoff item 3).
- `Color(Vector4)` truncates each channel in vanilla (`(byte)(c * 255)`); the port's `color_from_vec4` does too, and the other `Color(Vector4)` uses are not checked (7f7b Handoff item 4).
- `PartySky.Opacity` is never set in vanilla, so `PartySky` never draws; the port keeps the early return (literal).
- Two stand-ins in the checkers were removed in 7f1b-layers (`bgStartX`, `bgStartY`); the checkers no longer carry any.

**Files changed in this step:** `plans/69-entities-dust-backgrounds-shaders.md` (the 7f table row, this section, the final Handoff) and `VALIDATION_RULES.md` (the new 2026-12-09 row). `PLATFORM_ARCHITECTURE.md` §11 has no per-sub-step status lines for 7a-7e (its only status text is "Next is step 7"), so the 7f status is not added there, to keep the file's format.

## Handoff (after 7f)

**7f is done** (7f1a-7f7b and the close-out 7f8, all in plan 69's "7f8 status (close-out)"). The sweep gates all PASS as listed there (events 64/68, with Aurora 0/4 unverifiable headless). Nothing here was ported in 7f8.

**What 7g needs** (the 7g table in "7g sub-steps", in order): 7g1 first (the tooling and the `HorizonClouds` pass; the cloud sprites depend on it). The 7g leftovers in (b) map onto 7g1-7g6.

**Decisions the user must make before the 7f leftovers are closed** (none decided): the 14 items in (c). The two that change the plan's shape are 1 and 2 (`OldDrawBackground`, the credits-roll sky: 7f or step 8; recommended: step 8). Item 7 (the scene scan) gates the client's beach, glowshroom and tile-count inputs.

**The user's quiet-machine checks** (not run): the on-screen comparison per background category, the lit background, the rain, the event and boss skies, the Aurora, and the clouds once 7g1 draws them.

**Commit:** local only, explicit paths (the plan and `VALIDATION_RULES.md`). Nothing pushed.

## 7e1 status (2026-12-09): the player probe sweep, the layer order, the census, the client layer; the draw-info port is open

**Probe** (`csharp/spike/headless/DrawRecordProbe.cs`, `ProbePlayerSweepAll`, `PLAYER_SWEEP_ALL=1`, built by `tools/build-draw-probe.sh`):
272 fixed player states, each a fresh `Player` at a fixed position, given its look, then vanilla's own `UpdateEquips(0)` and
`UpdateDyes()`, drawn by vanilla's `Main.PlayerRenderer.DrawPlayer` in its own Begin/End with a `DRAW_RECORD` mark `player <label>`.
Per state: `[draw-set]` (the `PlayerDrawSet` that `BoringSetup` builds: position, skin, weapon order, missing hand and arm, hair
flags, the `c*` slot ids, sitting and sleeping, the composite and head flags, the colours and the held item) and `[draw-state]`
(the player fields the state sets). The states:

| Family | Labels | States | Drawn | Note |
|---|---|---|---|---|
| skin | `skin0`..`skin11` | 12 | 12 | bare body, one per skin variant (`PlayerVariantID.Count` = 12) |
| hair | `hair<h>` | 228 | 228 | every hair style with a texture (`TextureAssets.PlayerHair`) |
| armor | `armor0`..`armor4` | 5 | 5 | copper, iron, shadow, hallowed, solar flare (helmet, chainmail, greaves) |
| vanity | `vanity0`..`vanity2` | 3 | 3 | vanity head, body, legs in slots 10-12 |
| acc | `acc0`..`acc5` | 6 | 5 | cloud in a bottle, Hermes boots, Angel Wings, shark tooth, obsidian shield, balloon |
| held | `held0`..`held4` | 5 | 5 | copper shortsword, wooden bow, torch, musket, terra blade |
| mount | `mount1`, `mount6`..`mount61` | 13 | 13 | every fifth mount type from 1 (`MountID.Count` = 66) |
| **total** | | **272** | **271** | 1 throw: `acc2` (Angel Wings) faults in vanilla's `Player.ApplyEquipFunctionalCSharp` during the probe's `UpdateEquips(0)`; its cause is not found yet (7e5 owns the wings) |

Dyes, the wings' draws and the held projectiles are not in the state list (dyes are 7g; the rest are 7e5-7e6).

**Probe findings (the environment, for the next probe steps)**
- The player pieces are requested by `LoadTextures` (through `PlayerDataInitializer.Load`) in `DoNotLoad` mode; their asset stays in the
  `Loading` state for good, so their `Value` is null and the layers draw nothing. The probe therefore loads them first, in immediate
  mode, with vanilla's own variant table copied into the probe (`ProbeLoadPlayerTextures`, with the same copies): the cache then returns
  the loaded assets to `LoadTextures`. Found in this order: immediate requests after `LoadTextures` return the cached `DoNotLoad` asset.
- The layers draw through `Main.spriteBuffer` (`SpriteDrawBuffer`), not `SpriteBatch`: the recorder did not see them. The buffer's
  GPU path (`DynamicVertexBuffer`, `DrawIndexedPrimitives`) faults natively in the headless probe (SIGSEGV), with any texture. So
  `SpriteDrawBuffer.DrawRange` is hooked (rewriter, draw-record mode): it records each queued quad as a `{"buf"}` line (`DrawRecorder.BufferRange`:
  texture name and size, four vertices with the float bits, colours and texture coordinates), and in the probe's CPU-only mode
  (`DrawRecorder.BufferCpuOnly`, set by `PLAYER_SWEEP_ALL` only) it returns before the GPU. The game is unchanged (no env, no record).
  This is a probe-only difference: the GPU draw of the buffer is not checked here.
- `Main.pixelShader` (`PixelShaderRef`, Main.cs 10967) is requested in the probe; `RenderAllLayers` applies it (it works).
- `Mount.Initialize()` (vanilla's, `Main.cs` 11040) is needed: without it every mount state threw in `SetMount`.
- Slices: the states run in three slices of 100 (`reports/tmp-7c/bin/run-player-probe.sh`, a new file, as the BG runner); each slice
  is a process, and the record of each slice is concatenated in order.

**Run** (`reports/tmp-7c/probe-player`, a copy of the probe-sweep layout with the new `Terraria.exe`, the run folder is gitignored):
`run-player-probe.sh p1` and `p2`: 272 states, 271 drawn, 1 throw each. Records: 7,129 lines, 6,858 quads in 271 states (max 29 quads
per state), 329 distinct textures.

**Two runs:** `tools/player-sweep-compare.py`: the logs are byte-identical and the draw records are byte-identical (`cmp`). The
gate is PASS (`tools/player-sweep-status.json`).

**Census** (`player_sweep_check`): the family counts above; 271 states with quads (the one throw has none); the textures named by the
quads are the body, hair, armour and held-item sheets (`Images/Player_<variant>_<piece>`, `Images/Player_Hair_<n>`, the item and
mount sheets).

**Layer order (the generated table):** `tools/gen-player-layer-order.py` reads the pristine `LegacyPlayerRenderer.cs` and writes
`tools/player-layer-order.json` and `rust/crates/trs_present/src/player_layer_table.rs`. Vanilla's order: `DrawPlayer_UseNormalLayers`,
67 layer calls (the held item three times, the `extra_*` brackets 14 times, with their `if` conditions), and `DrawPlayerHead`, 10 calls
(the nine head layers and `RenderAllLayers`, whose outer condition is `!drawPlayer.ShouldNotDraw`). The names `PlayerDrawLayerSlot`
and `DrawLayersRegistry` in the plan do not exist in this decompile: the order is the two methods above, nothing else. The probe's
check: `player_sweep_check --layers` prints the Rust registry, and the compare script equals it entry by entry (67 and 10): PASS.

**Rust (`trs_present`):**
- `player_layers`: `PlayerLayerRegistry::vanilla()` with `list(LayerList::Main | Head)`, `position`, `insert_before` / `insert_after`
  (by id; ids are the short call name, numbered `#1`.. when the call repeats), `cond_holds` (the vanilla condition text over the draw
  set: `&&`, `!`, parentheses, `==`/`!=` on `WeaponDrawOrder` and the body id, and the boolean atoms; an unknown atom is an error, not
  a guess), and `render_all_layers` (each layer whose condition holds runs its `draw` or is listed as not ported). Vanilla has no
  parent/child tree: the layers are one flat list, and the `extra_*` brackets are layers. 10 unit tests pass.
- `player_drawset`: `PlayerDrawSet` with only the fields the conditions read. **Open (7e1's own part, not done here):** `BoringSetup`
  (Main.cs-independent: PlayerDrawSet.cs 266-1824, with the mount adjustments and `CreateCompositeData`), `CopyBasicPlayerFields`,
  `TransformDrawData` (PlayerDrawLayers.cs 4218) and `ScaleDrawData` (4251). The `[draw-set]` lines are the check for them.

**Client (`trs_client::players`, behind `TRS_PLAYERS=1`):** holds the registry; `tick` runs `render_all_layers` over the draw sets given
(none yet: the snapshot does not carry the draw inputs until 7e2). Off without the flag (test: absent). `main.rs` documents the flag.

**Gates:**
| Gate | Result |
|---|---|
| Two vanilla runs | byte-identical (log and record) |
| Layer order (Rust registry = generated table) | equal: 67 main, 10 head |
| Census | recorded (above) |
| Flag-off world snapshot | `world_snapshot ... 1 12:00` cmp `reports/tmp-7c/ws/base.png`: identical (rerun after the client change) |
| `cargo test --release -q -p trs_present -p trs_client -p trs_world` | passed: trs_present 235, trs_client 35, trs_world 50 |
| NPC sweep, `V1=j1 V2=j2 check.sh 7e1` | 685 PASS (as before) |
| Projectile sweep, `V1=a1x V2=a2x proj-check.sh 7e1` | 1092 PASS (as before) |
| BG sweep (`bg-check.sh 7e1`) | 600 states, 24,000 ticks, 0 throws, the two runs identical |
| BG port check and BG draw check, latest logs (rerun 2026-12-09, part 1) | **PASS**: p21 port 600/600, surface 600/600, draw 360/360, sky 600/600 each; amb1 and amb2 port 600/600, draw 360/360, sky 600/600 each. The earlier FAIL (`no [bg-sky-size] sun`) was the stored p3/p7 logs, which have 0 `[bg-sky-size] sun` lines; the latest logs have 18. Not a 7e1 regression (see "7e1 part 1 status") |

**Rewriter and host:** the draw-record scope gained `PlayerDrawLayers`, `PlayerDrawHeadLayers`, `Mount` and `LegacyPlayerRenderer` (any method;
applied to `host/`: 2 sites, `DrawGhost` and `DrawPlayerStoned`, the layers draw through `DrawData`) and `SpriteDrawBuffer.DrawRange` (the
hook). `host/` is gitignored and was regenerated only through the rewriter.

**Not done in 7e1 and why:** `BoringSetup`, `CopyBasicPlayerFields`, `TransformDrawData`, `ScaleDrawData` (the bulk of 7e1's Rust, ~1.5k lines
of C#): the layer order and the probe came first, the draw-info port is the next piece of 7e1 and needs its own stop; the `[draw-set]` lines
are ready for it. The `acc2` throw (Angel Wings) is open for 7e5. The client's draw inputs wait for 7e2.

**Commits:** `d4ea402` (probe, rewriter, recorder, tooling), `a7391ea` (Rust registry, checker, client layer). Local only; nothing pushed.
Explicit paths only; the plan commit follows.

## Handoff (after 7e1)

**What the probe records:** per state, the `PlayerDrawSet` fields of `BoringSetup` (`[draw-set]`), the player fields (`[draw-state]`),
and the draw record of vanilla's `DrawPlayer` (the layers' quads as `{"buf"}` lines, plus the `DrawData` and `SpriteBatch` draws
of the renderer's own methods). 272 states, two runs byte-identical.

**The layer order (for mods):** `PlayerLayerRegistry::vanilla()`; the ids and the table are in `player_layer_table.rs` (generated).
Insert with `insert_before` / `insert_after` on the id (`DrawPlayer_12_Skin`, `DrawPlayer_27_HeldItem#2`).

**Inputs the client lacks, for 7e2** (what the draw info and the layers read; by grep of the layers and `BoringSetup`):
- the player's armour, vanity and accessory slots (`armor[0..19]`: head, body, legs, accessories, vanity, and the visible-slot
  results `UpdateVisibleAccessories` writes), and the dye slots (`dye[0..9]`, `miscDyes`, `miscEquips`);
- the hair style, hair colour and `hairDye`, the skin variant, the skin, eye, shirt, undershirt, pants and shoe colours;
- the sitting and sleeping states and their offsets (`sitting`, `sleeping`), the mount (`mount.Type`, `Active`, its offsets), `direction`,
  `gravDir`, `itemLocation`, `position`, `Size`, `MountXOffset`, `heldItem` and `lastVisualizedSelectedItem`;
- the frames `PlayerFrame` sets (`bodyFrame`, `legFrame`, the composite arm and frame data) and `itemAnimation` / `itemAnimationMax`;
- the look-changing buffs and flags (`wearsRobe`, `ShouldNotDraw`, the `c*` slot ids set by `UpdateVisibleAccessories`, `stealth`, `ArkhalisColor`).
  The probe sets the look through `UpdateEquips(0)`, so 7e2's snapshot has to carry these values as vanilla leaves them after that call.

**What 7e2 needs to do:** the snapshot fields above, a version bump, and the `SIM_SNAPSHOT_SWEEP` check; the probe's `[draw-set]` lines are the
expected values for the states (after the port in 7e1 is finished).

**Open for 7e1 (the next stop):** `BoringSetup` and its helpers, `CopyBasicPlayerFields`, `TransformDrawData`, `ScaleDrawData` in
`trs_present::player_drawset`, checked against the `[draw-set]` lines; the `acc2` fault (Angel Wings) for 7e5.

**Open for the user:** nothing decided here. The BG port/draw checks need the amb probe's sky-size lines (see the gates table), which
is a user-visible gap on the stored logs, not a decision.

## 7e1 part 1 status (2026-12-09): the front section of `BoringSetup` ported and checked; the rest of 7e1 is open

**Probe (`csharp/spike/headless/DrawRecordProbe.cs`):** a `[draw-input]` line per state, the inputs the front section reads (the
`c*` ids, the armour slots, `direction`, `gravDir`, the mount's `HeightOffsetVisual` and `MountXOffset`, the sitting and sleeping
flags, the held item's fields, `itemAnimation`/`itemAnimationMax`, `GolfHelper.IsPlayerHoldingClub`). Two runs (`q1`, `q2` in
`reports/tmp-7c/probe-player`) are byte-identical in the log and the record. The `[draw-set]` and `[draw-state]` lines match the
earlier run (`p1`); the only other difference is Mono's assembly GUID inside one pre-existing `LoadTextures` NullReference trace line,
which changes with each rebuild. Census unchanged: 272 states, 271 draw-sets, 1 throw (`acc2`).

**Port (`trs_present::player_drawset`):** `boring_setup_front(&PlayerDrawInput) -> Result<FrontDraw, Unported>`, a pure function:
- the copies (`cLegs` takes `cBody` when the player wears a robe);
- the position: `drawPosition` plus `MountXOffset * direction`, the wolf and velociraptor adjustments, then `Position.Y -= mountOffSet`;
- the weapon draw order: the default, held item 4952, the golf club, and the mount adjustments (wolf, velociraptor, rat, bat, pixie);
- `missingHand` (the 73-id list, checked against the vanilla source by script: same ids, same order) and `missingArm`;
- the hair settings (`GetHairSettings`: the full, hat and back-without-headgear ids; `backHairDraw` from the hair id), and the packed
  hair dye (`PackShader`, with the `head == 0 && hairDye == 0` case).

Unported paths return `Unported` instead of a guess: sitting, sleeping, the mounts 17, 23 and 45 (they force the sitting pose), and a
face id above 0 (`ArmorIDs.Face.Sets.PreventHairDraw` is not ported). The sweep hits none of them.

**Checker (`rust/crates/trs_present/examples/player_drawset_check.rs`):** parses `[draw-input]` and `[draw-set]` by label, runs the port,
and compares every printed field: integers exactly, floats by bit pattern. Result on `q1`: 271 states, 46 ported fields checked per
state, **0 mismatches**. The 13 fields the port does not compute yet are listed as failures on every state, with the reason
"not ported yet": `usesCompositeTorso`, `usesCompositeFrontHandAcc`, `usesCompositeBackHandAcc`, `hidesTopSkin`, `hidesBottomSkin`,
`drawFrontAccInNeckAccLayer`, `mountHandlesHeadDraw`, `colorHair`, `colorBodySkin`, `colorArmorHead`, `colorArmorBody`,
`colorArmorLegs`, `colorMount`. So the per-state status is **FAIL for all 271** until part 2. The per-state entries are in
`tools/player-sweep-status.json` under `drawSet` (the gates stay under `gates`).

**Not in part 1, and why:**
- `CopyBasicPlayerFields`: it does not exist in this decompile (no match under `pristine/`); the copies are inline in `BoringSetup`.
- `usesComposite*`, `hidesTopSkin`/`hidesBottomSkin`, `drawFrontAccInNeckAccLayer` and `mountHandlesHeadDraw`: `CreateCompositeData` and
  its shoulder and arm helpers (PlayerDrawSet.cs 1916-2300) need the `ArmorIDs` framing tables.
- The colours: `Lighting.GetColorClamped` at the sample points, `GetImmuneAlpha`/`GetImmuneAlphaPure`, `Main.buffColor`, the hair
  colour and dye shader (`GameShaders`), the glow masks and the armour colour branches. They need lighting and shader inputs.
- `ItemLocation` (the wolf and velociraptor item offsets; not printed, but the layers read it in 7e2).
- The sitting and sleeping offsets (`PlayerSittingHelper`, `PlayerSleepingHelper`), and the dust and gore branches (the sweep's flags are off; they do not change the printed fields, but they are not ported).
- `DrawPlayer_TransformDrawData` (PlayerDrawLayers.cs 4218) and `DrawPlayer_ScaleDrawData` (4251).

**BG gates on the latest logs (the coordinator's re-check, 2026-12-09):** the stored `p3`/`p7` logs have 0 `[bg-sky-size] sun` lines
(the same for `p5`/`p6`); the latest logs (`p21` draw sweep, `amb1`, `amb2`) have 18 each. Reruns on those logs:
- `p21`: port 600/600, surface 600/600, draw 360/360 (underground, cavern, underworld: 120 states each), sky star state, sky cloud
  state, sun/moon, star draw, cloud draw: 600/600 each.
- `amb1` and `amb2`: port 600/600, surface 600/600, draw 360/360, the same sky checks 600/600 each, plus the sky input check 600/600.
- `bg-port-check.sh` has no `bg-sweep-p21.log`; its checker was run directly on `bg-draw-sweep-p21.log` (the same probe run carries the
  `[bg-size]` and `[bg-surface]` lines). `bg-draw-check.sh p21 amb1` and the `amb2` run were the script's command.

So the BG failure was the stored logs, now proven, not a regression; no rewriter or probe diff against HEAD~3 was needed.

**Regressions and gates:** NPC `V1=j1 V2=j2 check.sh 7e1`: 685 PASS of 697 (as before). Projectile `V1=a1x V2=a2x proj-check.sh 7e1`:
1092 PASS of 1136 (as before). `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 320 passed, 0 failed (trs_present
235, trs_client 35, trs_world 50). Flag-off world snapshot (`env -u TRS_PLAYERS`, built from `trs_client`): identical to
`reports/tmp-7c/ws/base.png`.

## Handoff (after 7e1 part 1)

**Done and checked:** the front section of `BoringSetup` (46 fields over 271 states, zero mismatches), the `[draw-input]` line, and
the BG and regression gates above.

**Open for 7e1 part 2 (needs a go-ahead; it is a multi-thousand-line piece, so it gets its own stop per the big-steps rule):** the
composite data and the `usesComposite*`/`hides*`/`drawFrontAcc*`/`mountHandlesHeadDraw` flags (with the `ArmorIDs` framing tables);
the colours (lighting, dye shaders, `GetImmuneAlpha`, glow masks; the probe must print the lighting samples as inputs); `ItemLocation`;
the sitting and sleeping offsets; `DrawPlayer_TransformDrawData` and `DrawPlayer_ScaleDrawData`. When those are in, the 13 fields above
stop failing and the per-state status becomes PASS or a real mismatch.

**Open for 7e5:** the `acc2` fault (Angel Wings, `ApplyEquipFunctionalCSharp` during setup).

**Open for the user:** nothing decided here.

## 7e1 part 2a status (2026-12-09): the composite data and the body flags; the colours and the rest of part 2 are open

**Port.** `trs_present::player_composite` (new): `create_composite_data` is `CreateCompositeData`, `CreateCompositeData_DetermineShoulderOffsets`, `CreateCompositeFrameRect` and `UpdateCompositeArm` (PlayerDrawSet.cs 1916-2300), literal statement order, float products componentwise; the same function returns the flags `BoringSetup` sets beside it (`hidesTopSkin`, `hidesBottomSkin`, `drawFrontAccInNeckAccLayer`, `mountHandlesHeadDraw`; 1795-1822). `boring_setup_front` calls it and returns it in `FrontDraw.composite`. An explicit `Err` where vanilla divides by a zero `bodyFrame.Height` (an exception there, not a guess).

**Tables.** `tools/gen-armor-framing-sets.py` reads `pristine/Terraria/ID/ArmorIDs.cs` and writes `rust/crates/trs_present/src/armor_framing.rs` (the id lists of the nine sets the port reads, and the four `Count`s: Body 262, HandOn 33, HandOff 19, Front 18; the `Count`s were checked against the source by the class they sit in).

**Probe (`csharp/spike/headless/DrawRecordProbe.cs`, additive):** `[draw-input]` gains `male`, `bodyFrameX/Y/W/H`, `frontArmEnabled/Stretch/Rotation`, `backArm...` (the composite arm data). A new line `[draw-comp]` per state gives the composite results: `compShoulderOverFrontArm`, `hideCompositeShoulders`, `frontShoulderOffset`, `backShoulderOffset`, `compositeFrontArmRotation`, `compositeBackArmRotation` and the five frames (`x:y:w:h`). The `[draw-set]` and `[draw-state]` lines are unchanged. Runner: `reports/tmp-7c/bin/run-player-probe.sh` now also keeps `[draw-comp]` (a new file moved over the old one; the old run was not edited in place).

**Checker (`examples/player_drawset_check.rs`):** now compares the 7 flags and the 11 composite fields as well. NOT_PORTED shrinks from 13 to 6 (the colours).

**Result on the two runs** (`reports/tmp-7c/probe-player/player-sweep-r1.log`, `r2`):
- the two runs are byte-identical (`cmp` of the sweep log and the draw record: SAME);
- `player_drawset_check`: 271 states, **0 mismatches** in every ported field; each state still FAILs only on the six colour fields (`colorHair`, `colorBodySkin`, `colorArmorHead`, `colorArmorBody`, `colorArmorLegs`, `colorMount`): **PASS 0, FAIL 271**. The per-state entries are in `tools/player-sweep-status.json` under `drawSet`.
- **Coverage caveat (the sweep does not reach most of the port):** every probe state is a fresh player with `bodyFrame` row 0 and no composite arm enabled, so the sweep checks only the `num = 0` case, the body ids that use the new framing, and no shoulder offsets, arm rotations or `hidesTopSkin` body ids. The other table cases and the arm paths are checked by 10 unit tests (`player_composite::tests`) with values worked out by hand from the vanilla source. Widening the sweep needs states that set the body frame and the composite arms (a probe change: a new step, not done here).

**Gates (run after the probe changed):**
| Gate | Result |
|---|---|
| `cargo test --release -q -p trs_present -p trs_client -p trs_world` | passed: trs_present 245 (235 + 10 new), trs_client 35, trs_world 50 |
| Flag-off world snapshot (`env -u TRS_PLAYERS world_snapshot ... 1 12:00`) | `cmp` with `reports/tmp-7c/ws/base.png`: identical |
| NPC sweep `V1=j1 V2=j2 check.sh 7e1b` | 685 PASS of 697 |
| Projectile sweep `V1=a1x V2=a2x proj-check.sh 7e1b` | 1092 PASS of 1136 |
| BG checks on the latest logs (p21, amb1, amb2) | port 600/600, draw 360/360, sky 600/600 each (amb1/amb2 also spawn 0 mismatches, tick active 24000/24000) |

**Not done in part 2a, and why:**
- **The colours** (`colorHair`, `colorBodySkin`, `colorArmorHead/Body/Legs`, `colorMount`): they need `Lighting.GetColorClamped` at the sample points, `GetImmuneAlpha`/`GetImmuneAlphaPure`, the hair colour and `Main.buffColor`-style inputs, and the armour colour branches (PlayerDrawSet.cs 421-457, 587-811, 909-966). The probe must print the lighting samples as inputs first. Dye shaders stay 7g.
- `ItemLocation`, the sitting and sleeping offsets (`PlayerSittingHelper`, `PlayerSleepingHelper`), the `Unported` mounts 17/23/45 and face > 0 (`ArmorIDs.Face.Sets.PreventHairDraw` is not in `armor_framing` yet), `DrawPlayer_TransformDrawData` and `DrawPlayer_ScaleDrawData`: not started.

## Handoff (after 7e1 part 2a)

**Done and checked:** the composite data and the body flags (0 mismatches over 271 states, with the coverage caveat above), the two-run identity of the probe, the flag-off snapshot, the tests and the NPC, projectile and BG gates.

**Open for 7e1 part 2 (the next stop, big):** the colours (needs lighting samples as probe inputs; see the list above); `ItemLocation`; sitting and sleeping offsets; the `Unported` branches; `TransformDrawData` and `ScaleDrawData` (with unit tests and the recorded quads). The 6 colour fields keep every state at FAIL until the colours are in.

**Open for the user:** nothing decided here.

## 7e1 status (2026-12-09, closed): the player draw's `BoringSetup` front section, the colours, the transforms; the leftovers

**Done in part 2b (commit 91fb314; items 1-3):**
- **Colours** (`trs_present::player_colour`): the colour computation of `BoringSetup` as pure functions over the lighting samples: `GetColorClamped` and the raw engine colour at the sample tiles, the defaults, the armour branches, the tints, the hide blocks (`hideEntirePlayer`, `hideEntirePlayerExceptHelmetsAndFaceAccessories`), the immune alpha. The probe lights its own samples through vanilla's engine (`ProbeLightForState`: AddLight and four `LightTiles` calls, the update counter set for the light step) and prints the colours as `[draw-color]`. The checker compares the six colour fields by packed value.
- **Sitting, sleeping, `ItemLocation`, mounts** (`trs_present::player_drawset`): `PlayerSittingHelper.GetSittingOffsetInfo`, `PlayerSleepingHelper.GetSleepingOffsetInfo`, `ApplyItemPositionOffsetFromMount` (wolf 52, velociraptor 54 with the fishing-pole flag, rat 55), the mounts that force a sitting pose (17, 23, 45), and the `face > 0` case (`PreventHairDraw` is used by the layers and `GetHairSettings` only, so it is not a BoringSetup guard). The velociraptor reads `HeldItem` (`inventory[selectedItem]`), not `lastVisualizedSelectedItem`; the probe prints both sets of fields.
- **Transforms** (`trs_present::player_transform`): `DrawPlayer_TransformDrawData` (dust, gore and draw positions turn about the rotation origin, `ignorePlayerRotation` respected) and `DrawPlayer_ScaleDrawData` (scale about the feet), as pure functions with five unit tests (hand-computed values). **Not done:** a check against the recorded quads of a vanilla run. The probe records the quads after the transform, not its inputs, so the check needs a probe line of the pre-transform draws first.
- **Probe state comparisons by bit pattern:** the item location, the rotation origin and the shoulder offsets are printed as IEEE bit patterns (`*Bits`), because the printed text cannot tell `-0` from `0` (the sitting and sleeping shoulder offsets were `-0`).

**Done in part 4 (commit 7a5ea6f):** body rows 3, 7, 12 and leg row 5 (the leg quad's v coordinates match row 5), the composite arm at itemAnimation 2, 5, 15, 18, a staff (swing and idle), a bow swing, and a robe body (bodySlot 21, hidesTopSkin, found at run time) with row 7 and with a swing.

**Results (2026-12-09):**
| Check | Result |
|---|---|
| `player_drawset_check` on `player-sweep-v1.log` (304 states, 303 drawn) | **PASS 303, FAIL 0** |
| Two vanilla runs `player-sweep-v1` / `v2` (log and record) | byte-identical (cmp: SAME) |
| Two vanilla runs `u1` / `u2` (289 states, before part 4) | byte-identical; checker PASS 289 |
| `cargo test --release -q -p trs_present -p trs_client -p trs_world` | trs_present 256, trs_client 35, trs_world 50: all pass |
| Flag-off world snapshot (`world_snapshot The_Dope_Base.wld 7e1c.png 2145,274 960x540 1 12:00`) | `cmp` with `reports/tmp-7c/ws/base.png`: identical |
| NPC sweep `V1=j1 V2=j2 check.sh 7e1c` | 685 PASS (697 types; 8 NO_PORT_PATH, 4 THROWS) |
| Projectile sweep `V1=a1x V2=a2x proj-check.sh 7e1c` | 1092 PASS (1136 types; 44 NO_PORT_PATH, 3 THROWS) |
| BG port check and draw check (p21, amb1, amb2) | port 600/600, draw 360/360 each; sky (surface) 600/600 from `port-check-*.json` |

**Left open in 7e1, and why:**
- **The buff colours** (`BoringSetup` 1446-1488, the `num13..16` multipliers of the onFire and buff tints): not printed by the probe and not guarded in the port. A state that needs them would be drawn with the wrong tint, and no sweep state has a buff. This is a gap, not a pass: it needs a probe line and a port branch.
- **Guarded as `Unported`** (the port returns `Unported` when a state takes them; no sweep state does): display-doll colours (`isDisplayDollOrInanimate`), `socialGhost` (1489-1516), `socialIgnoreLight` (1518-1537), `opacityForAnimation` (1539-1561), and the stealth colours (heldItem 3106, shroomite, vortex, 1563-1680). They wait for their own probe states.
- **Dust and gore branches:** the transform takes the dust and gore caches as input; the code that fills those caches in the layers is not ported and not inventoried in this stop.
- **Recorded-quad check of the transforms:** see above.
- **Coverage:** the sweep covers the front section, composite arm (several swing values, staff, bow), robe, sitting, sleeping, mounts 17/23/45/52/54/55, and body and leg rows 3, 7, 12, 5. It does not cover the dye shaders (7g) or the pets and lights that depend on the world state.
- **Vanilla throw:** the `acc2` state (Angel Wings) throws `NullReferenceException` in `ApplyEquipFunctionalCSharp` during vanilla's setup. The state is not counted; the throw is vanilla's, and it is recorded in the sweep log.

## Handoff (after 7e1, closed)

**Done and checked:** the whole of 7e1 except the leftovers above: 303 of 303 drawn probe states PASS, the two runs identical, the flag-off snapshot identical, the tests and the NPC, projectile and BG gates as listed.

**Commits:** `91fb314` (items 1-3: colours, sitting and sleeping, `ItemLocation`, mounts, transforms; the probe and status) and `7a5ea6f` (item 4: the wider probe states and the status). The items 1-3 commit holds the colours, the sitting and mount code and the transform code together because the probe and checker edits are shared; it is not split by item.

**Open for 7e (the next stop, with a go-ahead):** 7e2 (the snapshot for the player draw), then 7e3-7e5 (the body and the arms and the legs), by the plan's table. The leftovers above belong to the 7e stops that touch them: the buff colours and the `Unported` colour branches before the probe states that take them, and the dust and gore fill before the layers that add them.

**Open for the user:** nothing decided here. The `Unported` colour branches and the buff colours are a port decision only if a state needs them; no user decision is pending.

## 7e2 status (2026-12-09): the player draw's inputs in the snapshot (version 13), the feed, the round trip

**Inventory (what the draw info and the layers read, by grep of `PlayerDrawInput`, `BoringSetup`, the probe's `[draw-input]` line and `player_layers::cond_holds`).** The layer conditions read only `PlayerDrawSet` (six fields); the draw inputs are `PlayerDrawInput` (the front section) and `ColourInput` (the colours). Already in the snapshot before 7e2: the entity row (position, size, direction, `frame` as `bodyFrame.Y`, held type), `PlayerSnap` v10-11 (mounted centre, gravity, rotation, mount type and its offset, the arm position, the sleeping and sitting offsets, item animation, the held item's styles, `bodyFrame` width and height, shirt and undershirt colours, the head and body ids, stealth, ghost fade, minion and pet fields, `PLAYER_SNAP_*` flags, `miscCounter`).

**Added (version 13, `PlayerSnap` appended in `rust/crates/terraria_rs/src/sim/snapshot.rs`, the C# `NativePlayerSnap` in `csharp/common/PortDiag/SimHost.cs`, packed in `PlayerSnapOf`):**
- ids: `skinVariant`, `hair`, `hairDye`, `skinDyePacked`, `legs`, `handon`, `handoff`, `face`, `faceHead`, `front`, `coat`;
- the held items: `lastVisualizedSelectedItem` (type, useStyle, holdStyle, fishingPole), `HeldItem` type and fishingPole (its styles were already there), `heldProj`;
- sitting and sleeping: `sittingIndex`, `sleepingIndex`, `offsetForSeat`, `visualOffsetOfBedBase`;
- mounts: `mount.HeightOffsetVisual`, `mount.MountXOffset`;
- `position`, `Center`, `itemLocation`, `width`, `height`, `bodyFrame.X`;
- the composite arms: enabled, stretch, rotation, front and back;
- the 29 `c*` ids (`cHead` ... `cAngelHalo`, in the probe's order), `armor[0..19]`, `dye[0..9]`, `miscEquips[0..4]`, `miscDyes[0..4]` (item types);
- colours as RGBA: `GetHairColor(false)` (see below), `eyeColor`, `skinColor`, `pantsColor`, `shoeColor`;
- `immuneAlpha`, `shimmerTransparency`;
- `draw_flags`: `wearsRobe`, `Male`, `GolfHelper.IsPlayerHoldingClub`, `immune`, `isFullbright`, `isHatRackDoll`, `ShouldNotDraw`.

Version 13 is listed in the layout doc of `SNAP_VERSION`; the C# host packs with `SimHost.SnapVersion` 13. The hair colour is `GameShaders.Hair.GetColor(hairDye, p, White)`, the unlit value: `Player.GetHairColor` reads `Lighting.GetColor` before it checks its flag, and the headless server has no light map (the first 7e2 sweep crashed there, `reports/run-server-54538.log`; fixed in `SimHost.GetHairColorUnlit`, the second run is clean).

**The feed (`trs_present::player_feed`, new; `trs_client::players` uses it):** `input_from_snapshot(entity row, side-table row, DrawArgs)` builds the `PlayerDrawInput`; `draw_set_of` and `draw_sets_from_snapshot` run `boring_setup_front` and build the `PlayerDrawSet` the layers read (a player without its row, or with an `Unported` front section, gets no set and is counted). `snapshot_rows_of` is the inverse (the checker's round trip). `terraria_rs` moved from dev-dependency to dependency of `trs_present` (it has no dependencies, so no cycle). The client: `main.rs` creates `PlayerLayer::from_env()` (it was never created before) and ticks it per frame from the held snapshot (`TRS_SNAPSHOT_DUMP`, read once at start, as the background layer does); with `TRS_PLAYERS` off nothing changes. The layers still draw nothing (7e3-7e7).

**Checks.**

| Check | Result |
|---|---|
| `SIM_SNAPSHOT_SWEEP` (slot 1, 600 ticks, `ORACLE_SLOT=1 NPC_LIVE=1 PROJECTILE_LIVE=1 SIM_LIVE=1 SIM_EFFECTS=1 SIM_SNAPSHOT_SWEEP=1 PROJECTILE_AI_CENSUS=1 tools/run-oracle-server.sh The_Dope_Base reports/tmp-7c/sweep-7e2-snap.txt 600`, `reports/run-server-57163.log`) | `[SIM] layout ok: ... player=609/609 ... version=13`; `snapshot sweep: ticks 718, rows 34594, trail rows 2117 (projectile 2117), trail points 38980, player rows 599, mismatches 0` |
| `player_drawset_check` on `player-sweep-v2.log` (303 drawn states, the feed's input in place of the text's) | **PASS 303, FAIL 0**; snapshot round trip: **states 303, equal 303** (`reports/tmp-7c/probe-player/check-v2-7e2.json`) |
| `cargo test --release -q -p trs_present -p trs_client -p trs_world` | trs_present 258 (two new: `the_snapshot_fields_reach_the_draw_input`, `a_draw_input_round_trips_through_the_rows`), trs_client 35, trs_world 50: pass |
| `cargo test --release -q -p terraria_rs` | 1539: pass |
| `tools/build-server.sh` | 0 errors (the second build, after the hair fix) |
| NPC sweep `V1=j1 V2=j2 check.sh 7e2` | **685 PASS** of 697 (NO_PORT_PATH 8, THROWS 4: as before) |
| Projectile sweep `V1=a1x V2=a2x proj-check.sh 7e2` | **1092 PASS** of 1136 (NO_PORT_PATH 44, THROWS 3: as before) |
| BG port and draw (`bg-port-check.sh`, `bg-draw-check.sh`), latest logs | p21, amb1, amb2: port 600/600, draw 360/360 each. The scripts' second pass over the default label `p8` finds no log (the same missing-log note as "7e1 part 1 status"), not a failure of these labels |
| Flag-off world snapshot (`world_snapshot The_Dope_Base.wld 7e2.png 2145,274 960x540 1 12:00`) | `cmp` with `reports/tmp-7c/ws/base.png`: identical |

**Stand-ins that remain (listed, not decided):**
- `draw_position` and `shadow` are the caller's arguments; `main.rs` passes `DrawArgs::default()` (the camera transform is not wired). The layers draw nothing yet, so this does not change output.
- The rotation is the row's `fullRotation`; vanilla's `Main.DrawPlayers` passes it, but the sweep's states all have rotation 0, so the non-zero path is not checked.
- The colours (`ColourInput`) are carried in the row but no colour is computed in the feed. The lit hair colour (`GetHairColor()`) and the light samples are the client's light step, not connected. `hair_color` in the row is the unlit value.
- The feed reads the held dump once at start (as the background layer does), not per frame from a re-read dump.
- The five `c*` ids after `cLeinShampoo` (`cFlameWaker`, `cPortableStool`, `cFloatingTube`, `cUnicornHorn`, `cAngelHalo`) are carried in the row but not in `CopiedIds`; 7e4/7e5 read them.
- The buff colours, the `Unported` colour branches, the stealth and the social colour paths: unchanged from "7e1 status".

**User decisions open:** none decided here. The lighting question (client light map for the colour step: the named stand-in above) is for the lighting step's owner.

## Handoff (after 7e2)

**What is real now:** the player's draw inputs are in the snapshot (version 13), the feed builds the front section's `PlayerDrawInput` and the `PlayerDrawSet` from the held dump, and the checker shows that the snapshot round trip keeps all 303 drawn states equal and passing.

**What 7e3 needs:** the body layers (skin, composite skin, back arm, shirt, leggings, sitting legs, shoes, torso). The layers read the composite data and the `copied` ids, which the feed carries. The body colours (`skinColor`, `shirtColor`, `pantsColor`, `shoeColor`, `eyeColor`) are in the row; the colour step's light samples are the stand-in above, so a body state that draws a lit colour needs that step first, or the user's decision on the stand-in.

**Commit:** local only, explicit paths (`csharp/common/PortDiag/SimHost.cs`, `snapshot.rs`, `trs_client` `main.rs` and `players.rs`, `trs_present` `Cargo.toml`, `lib.rs`, `player_feed.rs` (new), `examples/player_drawset_check.rs`, this plan). Nothing pushed.

## 7e3 status (2026-12-09): the probe's body records and the quad module (checkpoint); no body layer ported yet

**Done.**
- **Probe (`csharp/spike/headless/DrawRecordProbe.cs`, additive):** the player sweep seeds `Main.rand` per state (`new UnifiedRandom(seed)` after `Main.TileFrameSeed`); the visible `head`, `body`, `legs` ids are set as `Player.Update` sets them (Player.cs 36115-36117: the armour, else the vanity slot); the armour, glow and immediate body textures are loaded (`ProbeLoadBodyTextures`: `Images/Armor_Body_`, `Armor/Armor_`, `Armor_Arm_`, `Armor_Legs_`, the `Acc_HandsOn_/Off_`, `Acc_Shoes_`, `Glow_`, `Extra_`, and `Female_Body_`). The new `[draw-body]` line per state carries `legFrame`, `bodyFrame`, the body and leg positions and rotations (as float bits), `invis`, `playerEffect`, `bodyVect` and `legVect` (bits), the glow masks and colours, `hasFloatingTube`, `drawFloatingTube`, `drawingFootball`, `miscCounter`, `dead` and `legsOffset` (bits).
- **Recorder (`csharp/client/PortDiag/DrawRecorder.cs`) and rewriter (`tools/rewriter/Rewriter.cs`, `LayerCallRewriter`):** `DrawPlayer_UseNormalLayers`'s 67 layer calls are wrapped (`LayerStart`/`LayerEnd`), so each `buf` line of the record carries its `layer` name and `k` (the index in the layer's cache). Counts in `reports/tmp-7c/probe-player/player-record-w1.jsonl`: `DrawPlayer_28_ArmOverItem` 2354, `DrawPlayer_12_Skin` 1828, `DrawPlayer_21_Head` 1485, `DrawPlayer_17_Torso` 1188, `DrawPlayer_13_Leggings` 618, `DrawPlayer_23_MountFront` 64, `DrawPlayer_01_BackHair` 52, `DrawPlayer_02_MountBehindPlayer` 20, `DrawPlayer_15_SkinLongCoat` 3, `DrawPlayer_22_FaceAcc` 1.
- **Reproducibility:** two runs (`reports/tmp-7c/bin/run-player-probe.sh w1` and `w2`): `cmp` of the record and of the sweep log: identical.
- **Quad module (`rust/crates/trs_present/src/player_quad.rs`, new, registered in `lib.rs`):** `DrawData` (`new4`, `new8`, `new_v`), the `SpriteDrawBuffer` float math (`queue_sprite`, `queue_vector4`, origin negated, rotation through `f32` cos/sin, flips from the SpriteEffects bits), `quad()` giving the four vertices. Its four unit tests pass.
- **Checker (`examples/player_drawset_check.rs`, unchanged in 7e3):** `states=303 pass=303 fail=0`; snapshot round trip `states=303 equal=303` (`reports/tmp-7c/probe-player/check-w1-7e3.json`). These are the draw-set checks of 7e2, not the body quads.

**Not done (why).**
- **No body layer is ported.** `PlayerDrawSet` carries five layer fields (`weapon_draw_order`, `draw_player_body`, `wears_robe`, `mount_handles_head_draw`, `draw_front_acc_in_neck_acc_layer`), and the layers need about 40 more (position, frames, rotations, body and leg positions, the vectors, `playerEffect`, `torsoOffset`, skin and colour set, glow masks and colours, `hidesTopSkin`/`hidesBottomSkin`, `isSitting`, `invis`, the composite data, the copied ids, `drawFloatingTube`, `miscCounter`, `shadow`, `stealth`). That is the first part of the next stop.
- **BoringSetup back half is not ported:** `playerEffect` (PlayerDrawSet.cs 1700-1727), `legVect`, `bodyVect`, `headVect` (1756-1758), `hidesTopSkin`/`hidesBottomSkin` (1787-1788), `drawFloatingTube`, `legsOffset` (`Player.GetLegsDrawOffset`, only id 226), and the glow block (640-811). The glow timers `num2`..`num5` are the constant 3 (PlayerDrawSet.cs 440-452). The `ArkhalisColor` is the under-shirt colour with alpha 180 (519-520). The glow block reads `Main.mouseTextColor` (the probe prints it, 222 in the sample); that is a client-kept value and has to be listed as a stand-in when the client uses it.
- **The record is not read by the checker yet.** The per-quad body comparison (layer and order, by `k`), and the classification of the non-comparable quads (head 7e4, wings and accessories 7e5, held item and mounts 7e6, overlays 7e7), are not written.
- **`DrawPlayer_12_1_BalloonFronts` is 7e5, not 7e3.** It reads `DateTime.Now` (`FocusHelper.PausePlayerBalloonAnimations` is off in the sweep), so its quads are not deterministic; the checker must classify them as not comparable.
- **Draw-time `Main.rand`:** the port needs the client's own `UnifiedRandom` stream and a row in `VALIDATION_RULES.md` (required by the brief). Not written. The helpers `DrawCompositeArmorPiece` (`Utils.RandomInt(ref seed, -10, 11)` with the seed `miscCounter / 4`, the `Main.rand.Next(-10, 10)` jitter for the glow copies of 227) and `GetChickenBonesGlowColor` (`Utils.WrappedLerp` on `miscCounter % 100`) are the first users. They are not ported.
- **Client wiring and the snapshot gap:** the snapshot (version 13) lacks `legFrame`, `bodyFrame` Y/W/H, the body and leg positions and rotations, `invis`, `hasFloatingTube`, `drawingFootball`, `miscCounter`, `dead` (grep of `snapshot.rs`). A snapshot bump (version 14, `NativePlayerSnap` in `csharp/common/PortDiag/SimHost.cs`, `PlayerSnap`, the server rebuilt with `tools/build-server.sh`) or a listed stand-in is needed before `trs_client` can emit the body layers. Not done.

**Checks run in this stop.**

| Check | Result |
|---|---|
| `tools/build-draw-probe.sh` | csc exit 0, errors 0, warnings 714 (pre-existing) |
| `reports/tmp-7c/bin/run-player-probe.sh w1` and `w2` | states 304, draw-sets 303, draw-states 303, throws 1; record and sweep log identical (`cmp`) |
| `cargo test --release -q -p trs_present player_quad` | 4 passed |
| `cargo test --release -q -p trs_present -p trs_client -p trs_world` | trs_present 262, trs_client 35, trs_world 50: all pass (trs_present 258 in 7e2, plus the 4 `player_quad` tests) |
| `cargo run --release -q -p trs_present --example player_drawset_check -- reports/tmp-7c/probe-player/player-sweep-w1.log reports/tmp-7c/probe-player/check-w1-7e3.json` | `states=303 pass=303 fail=0`; snapshot round trip `states=303 equal=303` |

**Stand-ins:** none added in this stop. The colour step's light samples and `Main.mouseTextColor` are the 7e2 stand-ins (see "7e2 status"), unchanged.

## Handoff (after 7e3, checkpoint)

**What is real now:** the probe records the body inputs and the per-layer quads (`layer` and `k` on every `buf` line), reproducibly; the quad module (`trs_present::player_quad`) computes the `SpriteDrawBuffer` quad from a `DrawData`. No body layer is ported, so the 7e3 table row is not "Done".

**Next stop (7e3 part 2), in order:**
1. Extend `PlayerDrawSet` with the body fields (listed above) and fill them in `boring_setup_front`'s back half; port the glow block (`colorArmorBody`/`colorArmorLegs` overrides after `colours()`, `ArkhalisColor`, `legsOffset` for 226).
2. Port `DrawPlayer_12_Skin` first (1828 quads; the non-composite path and `DrawPlayer_12_Skin_Composite`), with `DrawData` to `Quad` in a `DrawDataCache` on the set. Its texture sizes come from the record `w,h`, so the checker can compare `tex`, `w`, `h` and the four vertices bit for bit.
3. Read the record in `player_drawset_check.rs` (a second input path: the `buf` lines by label, the layer, and `k`), and report per state and per layer the quads that PASS, that differ, and that are not comparable (later layers).
4. Then the rest of the body layers (`_12_SkinComposite_BackArmShirt`, `_13_Leggings`, `DrawSittingLegs`, `_14_Shoes`, `_15/_16` long coats, `_17_Torso`/`_17_TorsoComposite`, `DrawCompositeArmorPiece`, `_28_ArmOverItem` (its mount-54 part is 7e6)).
5. Draw-time `Main.rand`: the client's `UnifiedRandom` stream for the jitter, and the `VALIDATION_RULES.md` row.

**Commit:** local only, explicit paths: `csharp/client/PortDiag/DrawRecorder.cs`, `csharp/spike/headless/DrawRecordProbe.cs`, `tools/rewriter/Rewriter.cs`, `rust/crates/trs_present/src/player_quad.rs` (new), `rust/crates/trs_present/src/lib.rs`, this plan. Nothing pushed.

## 7e3 status (2026-12-09, parts 2a-2g): the body layers ported and checked per quad

- **Snapshot v14** (the probe's body fields: leg frame, body and leg positions and rotations, invis, floating tube, dead,
  football, shoe, balloon front), bumped as 7e2 did (`SimHost.cs`, `snapshot.rs`, `SIM_SNAPSHOT_SWEEP`: layout 653 of 653,
  0 mismatches after the `cargo build --release -p terraria_rs` that a stale `.so` had skipped).
- **Draw set** (`PlayerDrawSet` / `BodyDraw::from_setup`): the back half of `BoringSetup` (the glow block, the armour
  colours, `armor_adjust` from the front section, `mount_type`); `BodyRaw` carries the v14 fields.
- **Body layers** (`trs_present::player_body`), each checked against the probe's record per quad by
  `examples/player_drawset_check.rs` (the layer order is the vanilla table's, `body_call_order`):
  - `DrawPlayer_12_Skin` (with `_Composite` and `_BackArmShirt`): 1828 of 1828 quads.
  - `DrawPlayer_13_Leggings` and `DrawSittingLegs`: 618 of 618 quads.
  - `DrawPlayer_14_Shoes`: 0 of 0 quads (no shoe-equipped state in the sweep; unverified).
  - `DrawPlayer_15_SkinLongCoat`: 3 of 3 quads. `DrawPlayer_16_ArmorLongCoat`: 0 of 0 (no long-coat state; unverified).
  - `DrawPlayer_13_ArmorBackCoat`: 0 of 0 (no back-coat state; unverified).
  - `DrawPlayer_17_Torso` and `_TorsoComposite`: 1188 of 1188 quads, including the `TorsoPlus` bracket (`torso_plus`).
  - `DrawPlayer_28_ArmOverItem` and `_Composite`: 2344 of 2354 quads; the 10 others are mount 54's arms.
- **Checker counts (`player_drawset_check`, `check-w1-7e3.json`, sweep w1):** `states=303 pass=303 fail=0` (the draw set);
  `body states=303 pass=298 fail=0 not_comparable=5`. The 5 not-comparable states are the mount-54 states ("mount 54 arm
  (7e6)"). No state fails.
- **Not covered in 7e3, with the reason:**
  - Mount 54's arm and the mount draw: 7e6 (`Mount.Draw`).
  - `DrawPlayer_12_1_BalloonFronts`: 7e5 (it reads `DateTime.Now`).
  - Head 269's front shoulder (`ApplyHeadOffsetFromMount`, extras 214 and glow 308): 7e4.
  - Chicken bones and stealth glows (coats 251 and 259, `GetChickenBonesGlowColor`): recorded as unported in `draw_long_coat`.
  - Shoes, long coats and the back coat: no sweep state has them, so their quads are unverified (0 of 0).
- **Stand-ins:** `mouse_text_color` is a client-kept value (the light step); the lit colours come from `colours()` with the
  probe's light samples in the checker. The client has neither yet.
- **Draw-time random (the `VALIDATION_RULES.md` row of 2026-12-09):** the 227 armour arm-glow jitter and the 274 leggings
  jitter draw from the native client's `UnifiedRandom` (`BodyEnv::rand`); the 205 glow jitter is `Utils.RandomInt` on a
  seed from `miscCounter`.
- **Client wiring: not done.** `trs_client::players` still runs only the registry, which draws nothing yet. Wiring the body
  needs the lit colours from the light step (`player_feed` says so) and a quad draw path; the play test waits for the quiet
  machine.
- **Commits (local, not pushed):** ce65fa8 (torso 17, bracket-driven order), 97e009f (long coats 15 and 16),
  f211f12 (arm over item 28), 2e97fe6 (back coat 13), plus the earlier 4e82a36 (shoes and `cFlameWaker`) and d80f3c7 (checkpoint).

## Handoff (after 7e3)

**Done:** the body layers above (every ported one checked per quad, 298 of 303 states comparable and passing).

**Open for 7e3 (before 7e4):** (1) the client's `TRS_PLAYERS=1` body draw (lit colours from the light step, the quad draw
path); (2) a probe state with a shoe equipped, to verify `14_Shoes`; (3) a probe state with a long coat or back coat, to verify
15, 16 and 13 back coat; (4) the chicken-bones glow of 251/259.

**Next:** 7e4 (head, 269 included), then 7e5 (BalloonFronts, wings, accessories), 7e6 (mount 54 and the held item), 7e7 (overlays).

## 7e3 part 3 status (2026-12-09): the probe's shoe, long-coat and back-coat states; the chicken-bones glows; the client body draw; the mount-54 states

**Probe (the vanilla side, run twice, byte-identical).** `csharp/spike/headless/DrawRecordProbe.cs`: 15 states appended after `robeSwing` (the labels and the per-state seeds of the first 303 are unchanged): `shoe1, shoe2, shoe3, shoe5, shoe8, shoe12, shoe17, shoe22, shoe23` (`p.shoe`, the shoe layer 14; 22 and 23 take the flame waker colour), `longBody200, longBody73, longBody52` (`p.body`, layer 16: leg sheets 149, 170, 171/172), `backCoat` (`p.coat = 251`, layer 13's back coat, 239), `shoeSit` and `longBodySit` (the seated branches, copied from `sit0`). Built with `tools/build-draw-probe.sh` (0 errors) and run with `reports/tmp-7c/bin/run-player-probe.sh w1` and `w2`; `cmp` of `player-record-w1.jsonl` / `w2` and of `player-sweep-w1.log` / `w2` is identical. The sweep has 319 states, 318 drawn (one throw: the Angel Wings state, as before).

**Counts (`player_drawset_check`, status `check-w1-p3.json`):** `states=318 pass=318 fail=0`; `body states=318 pass=313 fail=0 not_comparable=5`. Per layer (quads equal): `12_Skin` 1924 of 1924; `13_ArmorBackCoat` 1 of 1; `13_Leggings` 656 of 656; `14_Shoes` 12 of 12 (the shoe states, both the standing and the seated `shoeSit`); `15_SkinLongCoat` 3 of 3; `16_ArmorLongCoat` 2 of 2; `17_Torso` (with the composite) 1250 of 1250; `28_ArmOverItem` (with the composite) 2463 of 2473 (the 10 are the mount-54 arms, below).

**Ported in this part:** the chicken-bones glow of body 251 and the stealth glow of body 259 (`DrawCompositeArmorPiece`, PlayerDrawLayers.cs 137-160: GlowMask 364 and 376) and the chicken-bones glow of long coat 238 (`DrawLongCoat`: GlowMask 363), with `GetChickenBonesGlowColor` (PlayerDrawLayers.cs 164). The stealth factor is 1: `BoringSetup` changes it only for held item 3106 (PlayerDrawSet.cs 1562-1580), which `colours()` refuses. Found in the same part: the glow and extra sheets are named `Images/Glow_k` and `Images/Extra_k` (the record's names); the backslash form gave a 0x0 size.

**The 5 mount-54 states (`mount54`, `velBow`, `velSwing`, `velTorch`, `velMusket`): why they are not comparable.** The two quads missing from `28_ArmOverItem` per state are the velociraptor's front arm: `DrawPlayer_28_ArmOverItem` (PlayerDrawLayers.cs 3615) first tests `drawPlayer.mount.Active && mount.Type == 54` and then calls `mount.Draw(DrawDataCache, 3, drawPlayer, Position, colorMount, playerEffect, shadow)`, instead of the body arm. The record holds two quads per state, both `Images/Extra_272` (w 90, h 1218): the texture that `Mount.cs` 2362 assigns to the velociraptor's `frontTextureExtra` (`TextureAssets.Extra[272]`). The code that produces them is `Mount.Draw` (`Mount.cs` 5568, the drawType 3 branch: `texture2D = _data.frontTextureExtra.Value` at 5594, the frame from `case 54:` at 5710-5830 from `bodyFrame.Y / Height` and `useStyle`, and the shared emit near 5960). Which of the two emit calls produces each of the two quads has not been traced yet. The port does not draw them, so these states are "mount 54 arm (7e6)" and are not counted as passing.

**Will 7e6 cover them?** Yes, as planned: 7e6 is `Mount.Draw` (576 lines) with the mount front and behind; "mounted states PASS" is its exit. The 5 states return to the comparable count when 7e6 ports the type 54 branch of `Mount.Draw` with drawType 3, and they are then checked per quad like the rest. Until then they stay in `not_comparable`.

**Client body draw (`TRS_PLAYERS=1`), wired and not yet seen in a window.** `trs_present::player_body_feed::body_quads` runs the same path as the checker (front section, colours, `BodyRaw` v14 fields, `BodyDraw::from_setup`, `run_body_layers` in the vanilla order) from a snapshot row. `trs_client::players::PlayerLayer::prepare_body` loads the sheets the draw asked for (one frame later) and `draw_body` turns each quad into a `Sprite` at the camera (the screen top left) with each player's world position as the draw position. `main.rs` draws them after the NPCs, only with `TRS_PLAYERS=1` and `TRS_SNAPSHOT_DUMP`; with the flag off no `PlayerLayer` exists and nothing runs.

**Stand-ins (listed):** light samples white (unlit, as the 7e2 hair colour is); `mouse_text_color` 0 (the client keeps no mouse pulse; it tints only the armour set head 80/79/78/283, body 51, legs 47); the shroomite, vortex and held-3106 stealth colours off; shadow 0; the body's draw-time jitter stream is the client's own `UnifiedRandom` with a fixed seed (20261209); the draw position is the player's world position and the camera is `Effects::screen`. Mount 54 is not drawn by the client (7e6), and the unported layers are not drawn (the partial draws are counted in `body_partial`).

**Not verified:** the snapshot-fed colours and raw fields are not checked per quad against the record (the checker reads the probe's text dump, not the rows); a headless check of `body_quads` against the record is the next step. Shoes (12 of 12) and the long and back coats are verified by the probe states above. The window and play test wait for the quiet machine.

**Commits (local, not pushed):** `c03eba7` (probe states, chicken-bones glows, the record names), `ed2421f` (the client body draw), and the earlier `ce65fa8`, `97e009f`, `f211f12`, `2e97fe6`, `21aa0c4`.

## Handoff (after 7e3 part 3)

**Done:** the body layers ported and checked per quad on the 318-state probe (313 PASS, 0 FAIL, 5 not comparable), the client body draw wired behind `TRS_PLAYERS=1`.

**Open for 7e3:** (1) a headless check of `body_quads` (the snapshot rows) against the record, per quad; (2) the window check of the client body draw (quiet machine); (3) the mount-54 states, with 7e6. The head 269 and head-only glows are 7e4.

**Next:** 7e4 (head, 269 included), then 7e5 (BalloonFronts, wings, accessories), 7e6 (mount 54 and the held item, which also closes the 5 states), 7e7 (overlays).

## 7e4 status (2026-12-09)

- Done: DrawPlayer_01_BackHair (commit 6777998): 52 of 52 quads equal the record. Hair settings (GetHairSettings), GetHairDrawOffset, and the Player_Hair / Player_HairAlt sheet indices (+1) are ported.
- Probe: 299 head states added (`head1`..`head299`, one per head slot an item provides), appended after longBodySit. The `[draw-body]` line gains headPositionBits, headRotationBits, eyeFrame, yoraiz0rDarkness. Vanilla runs w1 and w2: byte-identical (618 states, 617 draw sets, 1 throw).
- Checker on the new record: states 617/617 draw-set PASS; body 611 PASS, 0 FAIL, 6 not comparable. The original 318 labels still give 313 PASS, 5 NC (mount-54, 7e6). The head states give 298 PASS and 1 NC (head270, needs head 269 front shoulder, 7e4).
- Not done: DrawPlayer_21_Head (generic head armour, hair front, special heads, TheFace and eyelid), 22_FaceAcc, Chippy's headband, Magiluminescence (21_1), 01_3_BackHead, head 269 front shoulder, the head glows, PlayerDrawHeadLayers / PlayerDrawHeadSet.
- Blocker for the face and head layers: the snapshot has no headPosition, headRotation, eyeHelper.EyeFrameToShow or yoraiz0rDarkness. These need a snapshot version bump (v14 to v15) before the client can feed them. Not started; this is the next sub-step to decide.

## Handoff (after 7e4 part 1)

- Commit 6777998 (back hair). Probe source change is committed with this status line.
- Next: decide the snapshot v15 bump (headPosition, headRotation, eye frame, darkness), then port DrawPlayer_01_3_BackHead, then 21_Head generic path, then TheFace and the eyelid. Stop after each sub-step as the big-steps rule requires.
- Commands: `tools/build-draw-probe.sh`; `reports/tmp-7c/bin/run-player-probe.sh w1` and `w2`; `cargo run --release -p trs_present --example player_drawset_check -- <sweep.log> <check.json> <record.jsonl>`.

## 7e4 part 2a status (2026-12-09)

- Snapshot v15 (commit 118b23f): PlayerSnap gains head_position, head_rotation, eye_frame, yoraiz0r_darkness; C# NativePlayerSnap/PlayerSnapOf match. Player layout 670/670. SIM_LIVE=1 SIM_EFFECTS=1 SIM_SNAPSHOT_SWEEP=1 The_Dope_Base 600 ticks: 718 ticks, 599 player rows, 0 mismatches (reports/run-server-119173.log).
- Still to port (7e4): DrawPlayer_01_3_BackHead, 21_Head (generic armour, hair front, special heads, head 269 shoulder and glows), TheFace and eyelid, 22_FaceAcc, Chippy's headband, Magiluminescence (21_1), PlayerDrawHeadLayers / PlayerDrawHeadSet, client wiring behind TRS_PLAYERS=1.
- Not in the snapshot yet: mountHandlesHeadDraw and mountDrawsEyelid (mount-derived; read from Mount.Draw state). These need a check before the head layers can be fed.

## Handoff (after 7e4 part 2a)

- Next sub-step: 01_3_BackHead, then 21_Head generic path. Each sub-step: port, checker per quad, commit, stop for the user's go-ahead (big-steps rule).

## 7e4 status (2026-12-09, after part 2d)

- Commits: 6777998 (01_BackHair, 52/52), 168be90 (probe head states, log fields), 118b23f (snapshot v15), 49555b3 (status), 23dc032 (01_3_BackHead, 6/6, helmet offset and addons, player_head.rs), 796d0c8 (draw set uses the full GetHairSettings, head-only copy removed), 4628cb9 (eye frame, darkness and head physics in BodyRaw/BodyDraw; checker and client feed read them).
- Records: vanilla w1 and w2 byte-identical with the rebuilt probe (reports/draw-probe/Terraria.exe, 12:12): 618 states, 617 draw sets. Checker: draw set 617/617; body 611 PASS, 0 FAIL, 6 NC (head 269 shoulder: head270 state; mount 54: 5 states).
- Not done: DrawPlayer_21_Head (3226 record quads). Ported: nothing of 21_Head yet beyond the helmet offset it uses. Remaining: TheFace and the eyelid (Players[skin,15], eye frame), the hair chain (fullHair armour and hair, hatHair alt hair, no-helmet hair front with PreventHairDraw), the generic armour and its glow masks, and the special heads (270, 282, the flag heads 14/56/114/158/69/180, 259, 13, 265, 205, 214, 137, 288, 292, 109, 211, the TV head 309 with DrawPlayer_Head_GetTVScreen, and 273 with Main.rand). Special heads need miscCounter, babyBird, rabbitOrderFrame, GetHatStacks and Main.GlobalTimeWrappedHourly, which are not in the snapshot yet.
- Not done: 22_FaceAcc (1 quad), Chippy's headband, Magiluminescence (21_1), 01_3 with an active mount (ApplyHeadOffsetFromMount needs mount.Frame), PlayerDrawHeadLayers/PlayerDrawHeadSet, client wiring of the head layers behind TRS_PLAYERS=1.

## Handoff (after 7e4 part 2d)

- Start at DrawPlayer_21_Head: port TheFace first (checker per quad), then the generic armour and hair chain, then the special heads one at a time, marking each not-yet-ported head as unported so its states are not comparable rather than failing.
- Snapshot additions likely needed for the special heads: miscCounter (already in BodyRaw), babyBird, rabbitOrderFrame, hat stack counts, and mount.Frame (v16).

## 7e4 slices (2026-12-09)

Decided (user, 2026-12-09: "Plan smaller slices then"): the rest of 7e4 (`DrawPlayer_21_Head` is 3226 record quads, ~580 vanilla lines, ~20 special heads) is cut into slices, each one Haiku run with its own per-quad check against the record, its own commit, and a verification by the coordinator. A slice that Haiku ends twice without code is rerun on Sonnet (that slice only). No stop between slices; the stop is at the end of 7e4, before 7e5. A special head not yet ported is marked unported (its states "not comparable"), never FAIL, never counted as PASS.

| Slice | What | Check |
|---|---|---|
| 7e4-a | The face and eyelids in `DrawPlayer_21_Head` (`TheFace`, `Players[skin,15]`, eye frame, `mountDrawsEyelid`), plus the helmet-offset reuse | the face quads of the 21_Head record, per state |
| 7e4-b | The hair chain: `fullHair` armour and hair, `hatHair` alt hair, no-helmet hair front with `PreventHairDraw` | hair quads of 21_Head, per state |
| 7e4-c | Generic head armour (the plain helmet draw and its glow masks); every special head still unported | armour quads of 21_Head for the non-special heads |
| 7e4-d0 | Snapshot v16: the inputs the special heads read and the snapshot lacks (`babyBird`, `rabbitOrderFrame`, hat-stack counts for `GetHatStacks`, `mount.Frame`, `mountHandlesHeadDraw`, `mountDrawsEyelid`, `Main.GlobalTimeWrappedHourly` if it is not a client clock: if it is, it is the user's decision, list it) | `SIM_SNAPSHOT_SWEEP` 0 mismatches; round trip |
| 7e4-d1 | Special heads, group 1: the flag heads 14, 56, 114, 158, 69, 180 | per quad |
| 7e4-d2 | Special heads, group 2: 270, 282, 259, 13, 265 | per quad |
| 7e4-d3 | Special heads, group 3: 205, 214, 137, 288, 292, 109, 211 | per quad |
| 7e4-d4 | Special heads, group 4: the TV head 309 (`DrawPlayer_Head_GetTVScreen`) and 273 (`Main.rand`: the client's own stream, VALIDATION_RULES row) | per quad |
| 7e4-e | Probe states for face accessories, Chippy's headband and Magiluminescence (vanilla side twice, cmp, earlier counts hold), then `22_FaceAcc`, `21_Headband` and `21_1` | per quad |
| 7e4-f | Head 269's front shoulder (clears head270's NC) and the head glows | per quad; head270 PASS |
| 7e4-g | The head-only draws: `PlayerDrawHeadLayers`, `PlayerDrawHeadSet` (map and chat heads) | probe record of a head-only draw, or listed as unchecked with the reason |
| 7e4-h | Client wiring of the head layers behind `TRS_PLAYERS=1` (flag off unchanged); the per-quad client check of `body_quads` against the record if it can be done headless | tests; flag-off snapshot identical |

Cut adjustments: none from the vanilla code yet; slice 7e4-d is split into d0 (the inputs) and d1-d4 (the heads in groups). Every slice keeps: the NPC, projectile and background gates, the tests, the flag-off snapshot identical, and the earlier player counts (body 611 PASS, 0 FAIL, 6 not comparable at the start of the slices).

## 7e4-a status (2026-12-09)

- Ported: DrawPlayer_21_Head face sub-draw for non-mount states (TheFace: face head, face under hair with the face-5 offset, skin, eye whites, eyes, eyelid of the eye frame, Extra_67 darkness). Commit 500b065.
- Checker: 21_Head is a partial layer. Its face quads are compared per quad (is_face_tex); the rest of the layer is declared unported. A record layer not in the body order is not comparable. The earlier 611 PASS / 6 NC counted states that passed only because unported layers were ignored; those counts are withdrawn. Now: draw set 617/617 PASS; body 0 PASS, 0 FAIL, 617 NC.
- Face sub-draw: 2348 of 2348 non-mount face quads equal the record. The 84 face quads of the 21 mount states are not comparable (ApplyHeadOffsetFromMount needs mount.Frame, v16).
- Other layer counts unchanged: 01_3 6/6, 01_BackHair 52/52, 12_Skin 3718/3718, 13_Leggings 1254/1254, 14_Shoes 12/12, 15 3/3, 16 2/2, 17_Torso 2446/2446, 28 4855/4867 (mount 54).
- Tests: trs_present 262, trs_client 50, trs_world 35 passing.
- Client: with TRS_PLAYERS=1 the body draw now includes the 21_Head face quads only (no hair, armour or special heads), so the head is incomplete in that mode. The flag-off path is unchanged.
- Next (7e4-b): the hair and armour chain of 21_Head (fullHair, hatHair, no-helmet hair front with PreventHairDraw, generic armour and glow masks), then the special heads.

## 7e4-b status (2026-12-09)

- Ported: the hair chain of DrawPlayer_21_Head for non-mount states (commit 905da5d): full-hair hair, hat hair (Player_HairAlt), the no-helmet hair (head -1, 0 or 28; PreventHairDraw faces 2, 3, 4, 19 hide it), in hairFrontFrame with the floored origin, headPosition, headVect, the flip row offset and hairOffset.
- Not ported (declared unported): the full-hair armour (7e4-c), the special-head chain (270, 282, 14, 56, 114, 158, 69, 180, 259; 7e4-c), the armour and glows, and the mount-state face and hair (v16).
- Checker: a partial layer compares its sub-draws separately: face (is_face_tex) and hair (is_hair_tex). Counts: draw set 617/617 PASS; body 0 PASS, 0 FAIL, 617 NC (every state still has unported 21_Head quads). 21_Head face 2348/2432 (unchanged; the 84 are mount states). 21_Head hair 405/420: the 14 mount-state hair quads and head 259's special hair are not comparable.
- Tests: trs_present 262, trs_client 50, trs_world 35 passing.
- Next (7e4-c): the full-hair armour, the special-head chain (270, 282, the flag heads, 259), the generic armour with its glow masks, then the special heads of the later branches (205, 214, 137, 288, 292, 109, 211, TV 309, 273).

## 7e4-c status (2026-12-09)

- Ported (commit a6a86c4): the full-hair armour and the plain helmet of the generic branch (ArmorHead, with the body frame less four rows and headVect less four under reversed gravity), with its glow mask from the head glow switch (PlayerDrawSet.cs 520-650; counters at 3). armour_colour: heads 171 and 189 use the immune-alpha colour of (250, 250, 250).
- Stand-in: isDisplayDollOrInanimate taken as false (the display-doll colour is not in the snapshot).
- Not ported: heads 13, 265, 211, 205, 214, 137, 288, 292, 109 (extra draws, declared unported); glows of 240 (random 273), 271 (TV 309), 284 (chicken bones colour), 292 (Luna colour); the special chain 270, 282, 14, 56, 114, 158, 69, 180, 259; mount states (v16).
- Checker sub-draws of DrawPlayer_21_Head: face 2348/2432, hair 405/420, armour 313/336, glow 13/26. The rest of the mismatches are the unported heads above and the 21 mount states. Body: 0 PASS, 0 FAIL, 617 NC (every state has unported quads). Draw set 617/617. Other layers unchanged.
- Tests: trs_present 262, trs_client 50, trs_world 35 passing.
- Next (7e4-d): the special chain (270, 282, flag heads 14/56/114/158/69/180, 259), then the later special heads (205, 214, 137, 288, 292, 109, 211, 13, 265), the TV screen (309) and the random glow (273), the chicken bones (284) and Luna (292) colours.

## 7e4-d0 status (2026-12-09)

- Snapshot v16 (commit 7730393): PlayerSnap gains eff_head_type/eff_head_stack ([2]: GetEffectiveArmor(0|10)), baby_bird, rabbit_order_frame, mount_frame, display_doll. Layout player 696/696; SIM_LIVE=1 SIM_EFFECTS=1 SIM_SNAPSHOT_SWEEP=1, The_Dope_Base, 600 ticks: 718 ticks, 599 player rows, 0 mismatches (reports/run-server-142895.log). Main.GlobalTimeWrappedHourly is already in WorldSnap (v5), so no new clock.
- Consumers (commit ae69cd0): ApplyHeadOffsetFromMount for mounts 61, 56, 55 (mount 54 is 7e6); flag4 (PlayerIsHidden 52, 54, 55, 56, 61) gates hair, armour and chain; the display-doll colour replaces the stand-in; hat_stacks (GetHatStacks) is ready for 7e4-d1.
- Counts: draw set 617/617 PASS; body 0 PASS, 0 FAIL, 617 NC. 21_Head face 2432/2432 (was 2348: the mount states now match), hair 419/420 (was 405; the one left is head 259), armour 313/336, glow 13/26 (unchanged). Other layers unchanged.
- Mount 54 (the velociraptor's head: Mount.Draw, mountHandlesHeadDraw, and the eyelid colour from Lighting.GetColorClamped at the mounted centre) stays unported: 7e6. Its lighting input is not in the snapshot.
- Tests: trs_present 262, trs_client 50, trs_world 35 passing.
- Next (7e4-d1): the special heads of 21_Head (270, 282, 14, 56, 114, 158, 69, 180, 259 chain; then 205, 214, 137, 288, 292, 109, 211, 13, 265), with GetHatStacks, babyBird and the rabbit frame now in the snapshot.

## 7e4-d1 status (2026-12-09)

- Ported (rust/crates/trs_present/src/player_head.rs): the flag heads 14, 56, 114, 158, 69, 180 (the `flag4 & flag` branch, PlayerDrawLayers.cs 2099, 2204-2233: one helmet quad, body frame less 8 rows, headVect moved at a non-zero frame row); head 259 (the branch at 2234-2274: rabbit-order hats via GetHatStacks 4955 on a 27-frame sheet at GetSpecialHatDrawPosition, then its hair at PlayerHair, not invisible). Hair for 259 now comes from its branch, not the generic chain.
- Still unported: 270 and 282 (the special chain heads, 7e4-d2).
- Counts (w1 records, 617 states): draw set 617/617; body 0 PASS, 617 NC. 21_Head face 2432/2432 (unchanged); hair 420/420 (was 419); armour 319/336 (was 313); glow 13/26 (unchanged); 01_3 6/6; 28 4855/4867 (unchanged).
- Open: one hat quad of head 259 (state head260, Armor_Head_259 k=16) is 0.5 px off in y. The vertex x matches. The helmet offset has no head-259 entry in vanilla GetHelmetDrawOffset, so the source is not found yet; the cause is not identified.
- Tests: trs_present 262, trs_client 50, trs_world 35 passing.

## 7e4-d2 status (2026-12-09)

- Vector2.Floor (Utils.cs 1790) is an (int) cast, so it truncates toward zero. The head module and the legs origin used f32::floor. Fixed to trunc (head module: all Floor calls; player_body legs origin). This resolved the head-259 hat quad that was 0.5 px off: the cause was a y of -4211.6 truncated to -4211, not rounded. The earlier "0.5 px" reading was itself a misreading of the hex bits; the real gap was 1 px.
- Ported: 270 (helmet at bodyFrame width + 2, with its glow 305), 282 (miscCounter frame cycle, headgear offset, glow 357 scaled by mouseTextColor^2), 13 (GetHatStacks 205 hats in place of the generic armour), 265 (GetHatStacks 5004 hats with the frame cycle and the clock flicker). 259 hats now use the shared GetSpecialHatDrawPosition helper.
- Clock: BodyEnv gains global_time = snap.world.global_time_wrapped_hourly (the server's WorldSnap value, not kept on the client). The probe logs globalTimeBits on the draw-body line, and the checker reads it.
- Counts (w1 records, 617 states): draw set 617/617; body 0 PASS, 617 NC. 21_Head face 2432/2432; hair 420/420; armour 329/336 (was 319); glow 15/26 (was 13); 01_3 6/6; 28 4855/4867; other body layers unchanged.
- Still unported: the remaining armour and glow mismatches are heads 109, 137, 205, 211, 214, 241 (random glow 273), 272 (TV glow 309), 285, 288, 292 (Luna glow), and the rest. Head 205 hats and the other special heads come after this slice.
- Tests: trs_present 262, trs_client 50, trs_world 35 passing.

## 7e4-d3 status (2026-12-09)

- Ported (rust/crates/trs_present/src/player_head.rs): 205 (the Extra[77] overlay, colorHead, full body frame), 109 (the Extra[276] overlay in the armour colour), 292 (the Extra[300] overlay in the skin colour), 288 without a mount (the generic armour only; the mount-54 eyelid stays 7e6), 211 (four GlowMask[241] sparks from Utils.RandomInt seeded with miscCounter / 4 + 100: RandomNext and RandomInt ported from Utils.cs 2415-2451).
- Not ported, listed: 214 (the lerped glow Extra[90]: the stealth colour and Color.Lerp rounding are not verified); 137 (jack-o-lantern flames need itemFlamePos, which is not in the snapshot; plus the babyBird chain); the Luna glow of 292 (GetLunaGlowColor needs hideEntirePlayer and WrappedLerp/Remap); the glow chains of 240 (random 273), 271 (TV 309) and 284 (chicken bones 365). Those last four glows are the rest of the mismatches (HAIRCOUNT head241, head272, head285, head293), not this slice's branches.
- Counts (w1 records, 617 states): draw set 617/617; body 0 PASS, 617 NC. 21_Head armour 336/336 (was 329); glow 21/26 (was 15); face 2432/2432; hair 420/420; 01_3 6/6; 28 4855/4867.
- Probe not changed this slice: the records and log are the d2 run.
- Tests: trs_present 262, trs_client 50, trs_world 35 passing.

## 7e4-d4 status (part 1, 2026-12-09)

- Ported: the random glow of helmet 240 (mask 273: two quads, offsets from the body's UnifiedRandom: Main.rand.Next(-10,10) * 0.125, x then y; VALIDATION_RULES row 2026-12-09); the Luna glow of 292 (mask 378, GetLunaGlowColor scaleByShadow false); the chicken bones glow of 284 (mask 365, scaleByShadow false); the lerped overlay Extra[90] of 214 (Color.Lerp from transparent, scaled by stealth and (1 - shadow)).
- Inputs: stealth is carried through BodyRaw/BodyDraw (snapshot stealth; checker reads the probe's stealthBits). The probe's draw-body line gains stealthBits, hideEntire, hideExcept. hideEntirePlayer already reaches the body through the draw set.
- Counts (w1 records, 617 states): draw set 617/617; body 0 PASS, 617 NC. 21_Head armour 336/336 (unchanged); face 2432/2432 (unchanged); hair 420/420 (unchanged); glow 25/26 (was 21). The one glow left is head 271 (the TV screen, mask 309). 01_3 6/6 and 28 4855/4867 unchanged.
- Probe reruns w1 and w2 byte-identical.
- Tests: trs_present 262, trs_client 50, trs_world 35 passing.
- Not done in part 1: 271 (TV 309) and 137 (flames and babyBird chain). Those need the v17 snapshot bump (part 2).

## 7e4-d4 status (part 2, 2026-12-09)

- Snapshot v17 (commit acdba49): stat_life, stat_life_max, wet, zone_corrupt, zone_crimson, zone_graveyard, town_npcs, any_danger, lantern_up, party_up, item_flame_pos[7]. Host-side vanilla getters (NPC.AnyDanger, LanternNight.LanternsUp, BirthdayParty.PartyIsUp); no client clock or light. Layout player 771/771; SIM_SNAPSHOT_SWEEP 0 mismatches.
- Ported: head 271 glow (mask 309) as the TV quad (DrawPlayer_Head_GetTVScreen priority, 6x4 frame with -2 width, headgear shift, eye frame for column 5); head 137 jack hat and seven flames at itemFlamePos * 0.5, with the two Main.rand draws per flame kept (overwritten, so they advance the stream only).
- Not ported: the 137 babyBird chain (Lighting at the mounted centre: a light sample from the client light map, not carried; listed as unported when babyBird is set).
- Counts (w1 and w2 identical, 617 states): draw set 617/617; body 0 PASS, 0 FAIL, 617 NC (declared generic rest). 21_Head face 2432/2432, hair 420/420, armour 336/336, glow 26/26. 01_3 6/6, 28 4855/4867 unchanged.
- Tests: trs_present 262, trs_client 50, trs_world 35.

## 7e4-e status (2026-12-09)

- Snapshot v18 (commit ffcb69c): face_mask, face_flower (faceMask, faceFlower), neck (the neck slot), has_unicorn_horn, has_angel_halo. Layout player 785/785, version 18; snapshot sweep 718 ticks, 599 player rows, 0 mismatches.
- Probe states appended after the head states (labels and seeds of the earlier 617 unchanged): faceAcc1..23, faceMask1..23, faceFlower1..23 (69 states), magi (neck 11 over Copper Chainmail), magiNoBody (neck 11, no body). Total 689 states: 688 draw sets and the acc2 throw (a known NullReferenceException in vanilla ApplyEquipFunctionalCSharp, unchanged).
- Vanilla side: w1 and w2 byte-identical (run-e2.done: IDENTICAL). Earlier counts hold exactly on the 617 labels that predate this slice: 28 4867, 12 3718, 13 1254, 01_3 6, 01_BackHair 52, 17 2446.
- Ported: DrawPlayer_22_FaceAcc, non-mount: the face (not face 5, which is under the hair), the face mask (when the head is not in PreventFaceMaskDraw or DrawFaceMaskUnderHeadLayer), the face flower (not for heads 92 and 275). GetFaceDrawOffset table for the faces 1, 6, 8, 9, 19, 22. Ported: DrawPlayer_21_1_Magiluminescence (neck 11, shadow 0, no hide flags; Color(140,140,35,12) lerped to transparent by the body armour brightness; Glow_310).
- Counts (w1 records, per quad against the port): 22_FaceAcc 69/69 (PASS); 21_1 Magiluminescence 2/2 (PASS); draw set 688/688; body FAIL 0. 21_Head face 2717/2740 (the 23 unmatched are the face mask under the head layer, unported); 21_Head armour 336/336; extra 12/12; glow 26/26; hair 487/487; 01_3 6/7 (the 7th is the Chippy's headband of faceAcc23); 28 5418/5430 (the 12 are the same as before).
- Not ported (declared as unported, the states are not comparable):
  - Chippy's headband (DrawPlayer_ChippysHeadband, called from 01_3 for face 23): BLOCKED. It needs the player's advanced shadows (up to 30 past positions, GetAdvancedShadow) and Main.WindForVisuals, neither in the snapshot. Needs a snapshot bump (v19, shadow history and wind) or a decision.
  - Face accessory dyes (cFace, cFaceMask, cFaceFlower, cNeck): NOT in the snapshot. Dyed face accessories and a dyed Magiluminescence neck draw with no dye shader. This is a visual difference for dyed players; the checker does not compare shaders, so it is invisible to the per-quad check. Needs v19 (four packed dye ids) before the client flag can be called visually equal.
  - Unicorn horn (Extra_143) and angel halo (AccFace_7, immune alpha): unported, declared when the flag is set.
  - 22_FaceAcc on mounts 52, 55, 56, 61 (mount head offsets) and 54 (velociraptor, 7e6).
  - 21_Head face mask under the head layer (flag5: no head, or a head in DrawFaceMaskUnderHeadLayer): unported; the 23 unmatched face quads.
  - 20_NeckAcc (drawn by the magi states, 2 quads): not ported.
- Tests: trs_present 262, trs_client 50, trs_world 35 passing.

## 7e4-e2 status (2026-12-09)

- Snapshot v19 (commit 0ff4539): PlayerSnap gains adv_shadow_count and adv_shadow_pos[31] (GetAdvancedShadow(k).Position for k < count), and the head dyes c_head, c_face, c_face_head, c_face_mask, c_face_flower, c_neck, c_unicorn_horn, c_angel_halo (shader ids). WindForVisuals is WorldSnap.wind_speed (Main.windSpeedCurrent, no client clock). Layout player 1069/1069, version 19; snapshot sweep 718 ticks, 599 player rows, 0 mismatches.
- Probe and records: the draw-body line carries advShadowCount, advShadowPosBits, the dyes, windBits and playerPosBits0/1; the buf lines carry "sh" (the DrawData shader). New states appended after the magi states: band_c*_w*_m*_d*_g* (144: shadow counts 0, 1, 2, 5, 12, 31; wind -0.7, 0, 0.4; misc 3, 40; direction and gravity both ways), horn and horn_dye, halo and halo_dye, neck1..14 and neck*_dye (the visible accessories are set by reflection on the private UpdateVisibleAccessories, only for the neck, horn and halo states), faceItem*_dye, mhead* and mheadDye* (face masks under the head layer). 925 states, 924 draw sets, one known vanilla throw (acc2). w1 and w2 byte-identical (run-e3.done: IDENTICAL).
- Ported (commit 841cb6a and the leftover commit): DrawPlayer_ChippysHeadband (01_3 for face 23, after the head part; shadow angle from the player's world position, distance sum for the frame, wind sway, MultiLerp of miscCounter, Extra_279 frames, shader cFace). DrawPlayer_22_FaceAcc horn (Extra_143) and halo (AccFace_7, immune alpha times stealth). 21_Head face mask under the head layer (flag5, between the face and the hair). DrawPlayer_20_NeckAcc (AccNeck, neck 1..14, shader cNeck).
- Shaders carried to the draw data: face cFace, mask cFaceMask, flower cFaceFlower, neck cNeck (on 20_NeckAcc and 21_1), horn cUnicornHorn, halo cAngelHalo, headband cFace, the armour head cHead (the generic branch takes the skin dye for UseSkinColor heads 274 and 277, as shader2 does), the head quad of 01_3 cHead, and the hair quads hairDyePacked (01_BackHair and 21_Head hair). Shaders themselves are 7g.
- Counts (w1, 924 states): draw set 924/924; body FAIL 0; body states all not comparable (declared generic rest, as before).
  Quads (position): 01_3 151/151 (headband included); 01_BackHair 52/52; 12 5560/5560; 13 1868/1868; 14 12/12; 15 3/3; 16 2/2; 17 3671/3671; 20_NeckAcc 30/30; 21_1 4/4; 21_Head armour 382/382, extra 12/12, face 3684/3684 (the face mask included), glow 26/26, hair 691/691; 22_FaceAcc 249/249; 28 7306/7318 (the same 12 as before).
  Shaders: 01_3 151/151; 01_BackHair 52/52; 21_Head armour 382/382, extra 12/12, face 3684/3684, glow 26/26, hair 691/691; 20_NeckAcc 30/30; 21_1 4/4; 22_FaceAcc 249/249; 28 7306/7318 (the same 12).
- Earlier counts hold on the 617 labels that predate 7e4-e: 28 4867, 12 3718, 13 1254, 01_BackHair 52, 17 2446.
- Checker: the shader rows ("<layer> (shader)") do not gate PASS; LAYER_DEBUG=<layer> prints each position and shader mismatch of one layer.
- Not done (declared unported; the states stay not comparable): the mounts 52, 54, 55, 56, 61 (their head offsets and Mount.Draw: 7e6); the headband and 22_FaceAcc on those mounts; the 12 quads of 28 (as before); the special heads and extras of 21_Head (the generic rest); the dyes of the other body layers (only the head layers' ids are carried here).
- Tests: trs_present 262, trs_client 50, trs_world 35 passing.

## 7e4-f status (2026-12-09)

- Ported: the front shoulder of head 269 (DrawPlayer_28_ArmOverItemComposite, PlayerDrawLayers.cs 3800, the shoulder branch of the front arm composite). Two quads at the head position (helmet offset, the (int) origin, headPosition, headVect, mount head offset): Extra_214 in the armour head dye (cHead), and GlowMask 308 in head 269's glow colour (200, 200, 200), also cHead. Mount 54 is left unported (7e6). Code: `front_shoulder_head_269` in `rust/crates/trs_present/src/player_head.rs`, called from the 28 composite in `player_body.rs`.
- The blanket note "21_Head quads outside the face, hair and armour sub-draws" is removed: a count of the w1 record found no 21_Head quad outside the five sub-draws (armour, extra, face, glow, hair), so the note described nothing. The head glows and extras are all matched (glow 26/26, extra 12/12).
- Counts (w1, 924 states): draw set 924/924 (unchanged); body PASS 896, FAIL 0, not comparable 28 (was 924: head 269's front shoulder blocked the head 270 state and the generic note blocked the rest). Quads: 28 7308/7318 (was 7306; the 2 new quads are head 269's), all other layers unchanged from 7e4-e2.
- Not comparable, all 28 explained (per state, checker lines "body state <label> not comparable"):
  - DrawPlayer_23_MountFront not ported: 21 states (mount families and 4 velociraptor/mount states).
  - DrawPlayer_02_MountBehindPlayer not ported: 5 states (mount1, mount17, mount23, mount41, mount45).
  - DrawPlayer_22_FaceAcc on mounts 52/55/56/61 (mount head offsets not ported): 7 states (mount52, mount55, mount56, mount61, wolfSword, wolfSwing, wolfBow).
  - Mount 54 (velociraptor, 7e6): 5 states (mount54, velBow, velSwing, velTorch, velMusket) with three reasons each: 21_Head (Mount.Draw handles the head draw), 22_FaceAcc (velociraptor head offset) and the arm (mount 54 arm).
  - DrawPlayer_05_2_SafemanSun not ported: 1 state (head239).
  - DrawPlayer_38_EyebrellaCloud not ported: 1 state (head276).
  The 28 states overlap, so the reason lines sum to more than 28.
- Why only 10 quads remain in 28 (7308 of 7318): the 5 mount 54 states have 2 unmatched quads each (the velociraptor arm, 7e6).
- Checker: unchanged. Tests: trs_present 262, trs_client 50, trs_world 35 passing.

## 7e4-g status (2026-12-09)

- Ported: the head-only draw. `PlayerDrawHeadSet.BoringSetup` (the fields the layers read) and `PlayerDrawHeadLayers` 00-08 (the hair, the armour with full hair, the helmet hair, the hats incl. rabbit order 259, badgers 265, dead cells 282, capricorn 270, the tall and normal hats, the TV screen 271, glow 309, the extra 276 for head 109, the face and its accessories, horn, halo). Code: `rust/crates/trs_present/src/player_head_only.rs` (`head_only`, `HeadOnlyInputs`); the unseen helpers are `pub(crate)` in `player_head.rs`; `players_hair_tex` and `players_hair_alt_tex` in `player_body.rs` are `pub(crate)` now.
- Probe: each player state now also runs the head-only draw after its body draw: `DrawRecordProbe.cs`, mark `headonly <label> hmo= hairU= skin= eye= hpx= hpy= hrot=`, the layers via `DrawRecorder.LayerStart/LayerEnd` (names `HeadOnly_<layer>`), then `cdd.Draw(spriteBatch)` in list order, skipping only the pixel-shader step of `DrawPlayer_RenderAllLayers` (Main.pixelShader is null headless). The draw lines are the recorder's `seq` lines (decimal floats, shortest round trip: exact).
- Checker: `player_drawset_check` reads the `headonly` marks (`load_head_only`) and runs `head_only_check` per state (the body path's setup, the probe's head position X, Y = (400, 300) and HeightMapOffset from the mark). Output lines: "head states=... pass fail not_comparable", "head layer <layer>: quads equal A of B", "head state <label> FAIL" / "not comparable".
- Counts (w1, 924 states, w1 and w2 byte-identical: run-e3.done IDENTICAL): head states pass 924, fail 0, not comparable 0, extra 0 (no record quad without a port quad). Quads (position, source, colour, texture, rotation, origin, scale, effect): 00 6/6; 01 2755/2755; 02 121/121; 03 69/69; 04 3/3; 05 3/3; 06 335/335; 07 587/587; 08 249/249. Total 4128.
- Body results unchanged: body states pass 896 not comparable 28 (7e4-f), the draw set 924/924.
- Not checked (stated, not claimed): the shaders of the head-only quads (the `seq` line has no shader field: the port sets them from the layers, `cHead`, `skinDyePacked`, `hairDyePacked`, etc.); the beard sub-draw of layer 08 (`copied.beard` is 0 in every state and the snapshot has none: ported as a note); the display doll colours (`isDisplayDollOrInanimate`, no state is a doll); `isHatRackDoll` (false for a player).
- Inputs the client does not have yet (the head-only path is not wired to any client draw; the map and chat heads are the callers in vanilla): `GetHairColor(false)` (hair dye shader on white; the snapshot has only the lit colour), `HeightMapOffset` (not in the snapshot; mounted states have 22 and need it), the raw skin and eye colours are in the snapshot (`PlayerSnap` skin/eye, the body feed). These need a snapshot bump (v20: hair unlit and height-map offset) before the head-only draw can be fed from the server. Not done in this slice.
- Tests: trs_present 262, trs_client 50, trs_world 35 passing.

## 7e4-h status (2026-12-09)

- Client wiring: already in place from 7e3 part 3 and 7e4. `TRS_PLAYERS=1` runs `PlayerLayer::from_env` (`rust/crates/trs_client/src/players.rs`), which builds the body quads with `body_quads` (`player_body_feed.rs`) over `body_call_order` (`player_body.rs`), and that order contains `DrawPlayer_01_3_BackHead`, `DrawPlayer_01_BackHair`, `DrawPlayer_20_NeckAcc`, `DrawPlayer_21_Head`, `DrawPlayer_21_1_Magiluminescence` and `DrawPlayer_22_FaceAcc`. Nothing new was needed in the client for the body head layers.
- Flag off: `PlayerLayer::from_env` returns `None` unless `TRS_PLAYERS` is `1`, and the trs_client test that runs without the variable checks that the layer is absent. So the flag-off path is unchanged; no flag-off snapshot was taken.
- Head-only draws (7e4-g): not wired to any client caller. In vanilla the callers are the map heads (`MapHeadRenderer` / `LegacyPlayerRenderer.DrawPlayerHead`) and the chat or UI head render target; the native client has no map head draw. Wiring them needs the two snapshot inputs the probe has and the snapshot does not (below).
- Per-quad check of `body_quads` against the record: not done. The checker builds its body inputs from the probe's draw-set lines, not from the server snapshot that `body_quads` reads. A per-quad check through `body_quads` needs a snapshot sweep of the same states (the server run with `SIM_SNAPSHOT_SWEEP`) and a headless client feed, and the client runs need the user's quiet machine. Not done in this slice.
- Tests: trs_present 262, trs_client 50, trs_world 35 passing.

## Handoff (after 7e4)

7e4 table row: done with leftovers (2026-12-09). The body head layers are ported and checked per quad (7e4-a to 7e4-f); the head-only draws are ported and checked per quad (7e4-g); the client wiring is the existing flag-gated body path (7e4-h).

Checked numbers (w1, 924 states, w1 and w2 byte-identical):
- Body: 896 PASS, 0 FAIL, 28 not comparable. Each not-comparable state is named in the checker output (`body state <label> not comparable`) and listed in "7e4-f status": 23_MountFront 21, 02_MountBehindPlayer 5, 22_FaceAcc on mounts 52/55/56/61 7, mount 54 (velociraptor) 5 (with three reasons each), 05_2_SafemanSun 1, 38_EyebrellaCloud 1.
- Head-only: 924 PASS, 0 FAIL, 0 extra, 4128 quads (geometry, source, colour, texture, rotation, origin, scale, effect).

Leftovers (all stated in the plan where they arise):
1. Mounts (7e6): the mount head offsets for 52/55/56/61 (22_FaceAcc), the mount 54 head and arm (21_Head via Mount.Draw, 22_FaceAcc, 10 unmatched 28 quads), 02_MountBehindPlayer and 23_MountFront (Mount.Draw).
2. Other body layers (7e7): 05_2_SafemanSun (head239) and 38_EyebrellaCloud (head276).
3. Special heads still unported in the body: 214 and 137 (`GENERIC_UNPORTED_HEADS`); 137's babyBird chain needs a light-sample decision.
4. Shaders: all body and head-only quads carry the shader fields from the port, but the record checks for shaders are carried-only (the `(shader)` rows do not gate PASS, and the head-only `seq` lines have no shader field). Applying shaders is 7g.
5. Head-only feed (map and chat heads): needs a snapshot bump (v20) for `GetHairColor(false)` (hair dye on white; the snapshot has only the lit colour) and for `HeightMapOffset` (mounted states have 22). Until then the head-only port is checked by the probe only, and its hair quads are reported unported when the caller gives no unlit hair colour.
6. Beard sub-draw of layer 08: not ported (beard is 0 in every state and not in the snapshot).
7. Display doll colours and isHatRackDoll: not checked (no state is a doll).
8. Per-quad check of `body_quads` (the client feed) against the record: not done (needs a snapshot-fed sweep and the client run on the quiet machine).
9. Dyes of the other body layers: carried where the head layers read them.

Next: 7e5 (wings and accessories) on the user's go.

## 7e5 slices (2026-12-09)

Scope (the 7e5 table row): wings; back accessories (backpacks, tails, the back-acc layer); balloons (balloon fronts marked not comparable: DateTime.Now); cloaks and shields; front, waist, offhand and onhand accessories and the bladed glove; the Angel Wings state (the probe throw: find the cause if cheap). Mounts stay 7e6, overlays 7e7, dye shaders 7g.

Vanilla line ranges (`pristine/Terraria/DataStructures/PlayerDrawLayers.cs`): 01_2_JimsCloak 339-348; 08_Backpacks 444-567; 08_1_Tails 568-589; 10_BackAcc 590-654; 09_Wings 655-1106 (452 lines); 12_1_BalloonFronts 1107-1139; 11_Balloons 1140-1172; 18_OffhandAcc 2046-2055; 19_WaistAcc 2068-2082; 25_Shield 3057-3129; 26_SolarShield 3130-3147; 29_OnhandAcc 3859-3868; 30_BladedGlove 3869-3888; 32_FrontAcc 3897-3994.

| Slice | Content | Check |
|---|---|---|
| 7e5-s1 | Snapshot inputs the 7e5 layers read and the snapshot lacks (wing and balloon ids and dyes, backpack and tail ids, wing frame and flight inputs, shield and front accessory ids, the `PlayerFrame` of the wing animation) — routine bump, SIM_SNAPSHOT_SWEEP 0 mismatches | layout check, sweep 0 mismatches |
| 7e5-s2 | Wings, 09_Wings (655-1106), probe states for every wing id and the flight frames | per quad, shader rows |
| 7e5-s3 | Back: 08_Backpacks (444-567), 08_1_Tails (568-589), 10_BackAcc (590-654) | per quad, shader rows |
| 7e5-s4 | Balloons: 11_Balloons (1140-1172) and 12_1_BalloonFronts (1107-1139, marked not comparable: DateTime.Now) | per quad |
| 7e5-s5 | Cloaks and shields: 01_2_JimsCloak (339-348), 25_Shield (3057-3129), 26_SolarShield (3130-3147) | per quad |
| 7e5-s6 | Front, waist, offhand, onhand and bladed glove: 32_FrontAcc (3897-3994), 19_WaistAcc (2068-2082), 18_OffhandAcc (2046-2055), 29_OnhandAcc (3859-3868), 30_BladedGlove (3869-3888) | per quad |
| 7e5-s7 | Angel Wings probe state (the vanilla throw): find the cause if cheap, else list it | the state's outcome |
| 7e5-close | `7e5 status`, `Handoff (after 7e5)`, the 7e5 table row | tests |

## 7e5 s1 status (2026-12-09): snapshot v20

- Snapshot v20 (routine): `PlayerSnap` (`rust/crates/terraria_rs/src/sim/snapshot.rs`) and the C# mirror `NativePlayerSnap` (`csharp/common/PortDiag/SimHost.cs`) gain `wings`, `wingFrame`, `balloon`, `backpack`, `tail` (the sbyte ids widened), `grappling[0]` and `ShouldDrawWingsThatAreAlwaysAnimated()` (0/1). The dye ids the 7e5 layers read (cWings, cBalloon, cBackpack, cTail, cShield, cFront, cWaist, cHandOn, cHandOff, cBalloonFront) are already in the snapshot in `copied`.
- Server build: `tools/build-server.sh` csc exit 0. Sweep (`SIM_SNAPSHOT_SWEEP=1`, The_Dope_Base, 600 ticks): `[SIM] layout ok: ... player=1094/1094 version=20`; `snapshot sweep: ticks 718, rows 13348, ... player rows 599, mismatches 0`.
- Tests: terraria_rs 1539, trs_present 262, trs_client 50, trs_world 35 passing.
- Stand-ins: none (no client-kept clock or local-player value; the always-animated flag is the server's `Player` method, computed in the snapshot row).

## 7e5 s2 status (2026-12-09): wings, DrawPlayer_09_Wings

- Port: `rust/crates/trs_present/src/player_wings.rs` (`draw_09_wings`, literal per wing branch, `b.stealth` mutated in place as vanilla does); `DrawPlayer_09_Wings` first in `body_call_order` (vanilla order: after `extra_TorsoMinus`, before `01_BackHair`); inputs `wings`, `wing_frame`, `wings_always_animated`, `grappling0`, `velocity` added to `BodyRaw`/`BodyDraw` and fed from the v20 snapshot.
- Probe: wing states for every item with `wingSlot > 0`, grounded (`wing<id>`) and airborne (`wingAir<id>`, velocity.Y -2); `WingStatsInitializer.Load()` called in the probe (the wing table was null headless: every wing state threw in `ApplyEquipFunctionalCSharp`, including `acc2` Angel Wings, which now draws); the `draw-body` line carries `wings`, `wingFrame`, `wingsAlways`, `grap0`, `velXBits`, `velYBits`. Probe: 1027 states, draw 1027, throws 2 (`wing4823`/`wingAir4823`: the wing texture is not loaded in the headless probe, a vanilla load the probe skips; recorded as not comparable). Sweep w1 = w2 (IDENTICAL).
- Check (`player_drawset_check`): body states 1027: pass 986, fail 0, not comparable 39 (37 earlier + wing 40 (`wing4730`, `wingAir4730`), open). Head-only 1027 PASS.
- Layer counts (all states, the NC ones included): `DrawPlayer_09_Wings` quads equal 136 of 563; shader rows equal 153 of 563. The difference is the not-comparable states' quads and the unported paths below.
- Not ported (recorded as `b.unported`, so their states are not comparable): wing 44 (rainbow render target), wing 45 (starboard rainbow trail), wing 47 (chicken-bones glow of the wing variant), wing 51 (Luna glow), wing 38 (the `shadowPos` trail after the first quad), wing 11 (`gFade` clamp; the colour is kept).
- Open: wing 40 (`Wings` particles, `DrawPlayer_09_Wings` with `wings == 40`): 1 px off in y against the record for every particle with the half-pixel offset, at miscCounter 0 and velocity 0 (both grounded and airborne). Other wings with integer offsets match, so the base position is probably a sub-pixel difference that only shows with the 0.5 offset. Not found yet.
- Tests: trs_present 262, trs_client 35 passing.

## 7e5 s3 notes (2026-12-09, in progress: backpacks, tails, back accessories)

- Read: `DrawPlayer_08_Backpacks` (PlayerDrawLayers.cs 444-567). Its branches need inputs the snapshot does not carry yet: the held item type (`heldItem.type` for 4818, 1178, 779, 5134, 1295, 1910), `ownedProjectileCounts[902]` (the 4818 backpack), `turtleArmor`, `mount.Active` / `mount.Type` / `MountID.Sets.DoesNotOverrideBackpackDraw`, and `body` (106, 170 select the sheet). The armour-set check `DrawPlayer_08_PlayerVisuallyHasFullArmorSet` reads the armour slots (in the snapshot as `armor`).
- Snapshot: v21 for those inputs (routine bump, SIM_SNAPSHOT_SWEEP 0 mismatches), then the layer port. Tails (08_1, 568-589) and back accessories (10_BackAcc, 590-654) are read next.

## 7e5 s3 status (2026-12-09, in progress): backpacks 08, tails 08_1, back accessories 10

- Done: snapshot v21 (`owned_902`, `mount_active`, `turtle_armor`; layout 1100/1100, sweep 0 mismatches; commit cd7a16a). Probe: back items (`back<id>`, every item with `backSlot > 0`), held backpack items (`heldbp<type>`), `own902`, `turtle`, `femaleTail`; 1062 states, all drawn but the two wing 4823 states; two-run sweep IDENTICAL (commit 7d06fde).
- Vanilla routing: `Player.ApplyEquip` sends `backSlot` to `backpack` / `tail` / `back` by `ArmorIDs.Back.Sets.DrawInBackpackLayer` and `DrawInTailLayer`.
- Inputs still to plumb: `heldItem.type` (the entity's `held_type`, to BodyRaw and the probe log), `body` (BodyDraw), `armorAdjust` (10_BackAcc writes it for the later layers), `isSitting`, `Male`.
- Unported in this sub-step: the back 36 shimmer glitter (`LiquidRenderer.GetShimmerGlitterColor`), to port from the server clock.
- Remaining: `player_back.rs` (08, 08_1, 10), wiring in `body_call_order` (08_Backpacks, 08_1_Tails before 09_Wings; 10_BackAcc between 01_BackHair and 01_3_BackHead), checker per-layer results, then the status and commit.

## 7e5 s3 status (2026-12-09): backpacks 08, tails 08_1, back accessories 10

- Snapshot v22 (routine): `back` added to `PlayerSnap` and `NativePlayerSnap`; with v21's `owned_902`, `mount_active`, `turtle_armor`. Layout 1104/1104, `SIM_SNAPSHOT_SWEEP` 0 mismatches over 599 rows (after a `terraria_rs` rebuild; a stale library gave a 1100/1104 layout mismatch, found and fixed).
- Port: `rust/crates/trs_present/src/player_back.rs` (`draw_08_backpacks`, `draw_08_1_tails`, `draw_10_back_acc`), wired into `body_call_order` (08_Backpacks, 08_1_Tails before 09_Wings; 10_BackAcc between 01_BackHair and 01_3_BackHead) and `body_fn`. 10_BackAcc writes `armor_adjust` as vanilla does.
- Probe: 1062 states (back, held backpack, own902, turtle, female tail states). The back states route `back`/`backpack`/`tail` by `DrawInBackpackLayer` / `DrawInTailLayer` in the probe, because the probe's state setup does not run that routing. Two-run sweep IDENTICAL.
- Check (comparable states): body 1062 states: PASS 1013, FAIL 0, not comparable 47, no_record 2 (wing 4823). Layers: `DrawPlayer_08_Backpacks` 7 of 7 quads, `DrawPlayer_08_1_Tails` 4 of 4, `DrawPlayer_10_BackAcc` 14 of 14, `DrawPlayer_09_Wings` 128 of 128. Head-only 1062 PASS.
- Open (not comparable): the held backpacks (`heldbp` 1178, 779, 5134, 1295, 1910, 4818): vanilla emits no quads for these states in the probe although the port emits one (the held-item branch). Cause not found; this is an open question about how the probe's `heldItem` reaches the layer. Back 36's shimmer glitter (`LiquidRenderer.GetShimmerGlitterColor`) is not ported.

## 7e5 s4 status (2026-12-09): balloons 11, balloon fronts 12_1

- Port: `rust/crates/trs_present/src/player_balloon.rs` (`draw_11_balloons`, `draw_12_1_balloon_fronts`). The torso-framed draw (balloon 18: `UsesTorsoFraming`) is literal and has no clock. The other balloons read `DateTime.Now.Millisecond` in vanilla; the port takes the frame from `balloon_frame`, which the feed sets to 0 as a stand-in (no server clock carried yet). Those states are not comparable (`b.unported`: "balloon animation frame (DateTime.Now)"). 12_1 is called from inside 12_Skin in vanilla (two call sites, PlayerDrawLayers.cs 1364 and 1402); the body order places it just before 12_Skin (per-layer comparison is unaffected; the nesting is not modelled).
- Probe: torso balloon states `balloon18_<id>` (`balloonSlot` 18, `p.balloon = 18` set directly, as the back states need). Probe 1063 states, two-run sweep IDENTICAL.
- Check (comparable states): body 1063 states: PASS 1014, FAIL 0, not comparable 47. `DrawPlayer_11_Balloons` 1 of 1 quad equal (balloon 18 only); `DrawPlayer_12_1_BalloonFronts` 0 of 0 (no comparable state).
- Open: every balloon that is not torso-framed needs the server clock (a snapshot input) to become comparable; the 12_1 front has no comparable state (a probe state with `balloonFront` set directly is the next step). Not a clean PASS for the balloons.

## 7e5 s5 status (2026-12-09): cloak 01_2, shield 25, solar shield 26

- Snapshot v23 (commit 0393068): `shield`, `shieldRaised`, `shieldParryTimeLeft`, `solarShields`, `solarShieldPos[0]`, `mount.Cart`. Layout 1126/1126, sweep 0 mismatches over 599 player rows.
- Port: `rust/crates/trs_present/src/player_shield.rs` (`draw_01_2_jims_cloak`, `draw_25_shield`, `draw_26_solar_shield`), literal. The raised flicker reads `env.global_time` (`Main.GlobalTimeWrappedHourly`). Vanilla builds a fourth raised item (`colorArmorBody2`) and never adds it to the cache; the port does not add it either. Call order: 01_2 before 08_Backpacks (renderer 166), 25 and 26 after 22_FaceAcc and before 28_ArmOverItem (renderer 231-233; 23, 24, the drone radio and 32 are not ported yet).
- Probe: shield states (`shield`, `shieldRaise`, `shieldParry` per shield item, shield id 1-12), solar shields 1-3 (`solar<k>`), and the cloak items (`cloak<id>`, every item with `legSlot` 60, set in armour slot 2 because legs come from `GetEffectiveArmor(2)`). The cloak draws `colorArmorLegs`.
- Check (comparable states): body 1100 states: PASS 1051, FAIL 0, not comparable 47. `DrawPlayer_01_2_JimsCloak` 1 of 1; `DrawPlayer_25_Shield` 132 of 132; `DrawPlayer_26_SolarShield` 3 of 3.
- Not ported: the cart reverse (`mount.Cart`, the last two cache entries, recorded in `b.unported`); no probe state has a cart mount (mounts are 7e6).

## 7e5 s6a status (2026-12-09): offhand 18, waist 19, onhand 29 (bladed glove 30 and front 32 still open)

- Snapshot v24: `waist` (the layout 1130/1130; sweep 0 mismatches over 599 player rows). `handon` and `handoff` were already in the snapshot and the server feed.
- Port: `rust/crates/trs_present/src/player_acc.rs` (`draw_18_offhand_acc`, `draw_19_waist_acc`, `draw_29_onhand_acc`), literal. Call order: 18 and 19 after 17_Torso, 29 after 28_ArmOverItem (renderer 209-210, 240).
- Bug fixed: the composite front hand accessory (`player_body.rs`, the `FrontArmAccessory` branch) tested and indexed `b.handoff` where vanilla uses `handon` (PlayerDrawLayers.cs 3849). The 56 hand states failed at 28 ArmOverItem before this fix.
- Checker: `PlayerDrawInput.waist` added; the round trip through the snapshot rows (`src/player_feed.rs`, `snapshot_rows_of` and `input_from_snapshot`) now carries `waist` (before, every waist state fed 0).
- Probe: `handon<id>`, `handoff<id>`, `waist<id>` states (set directly by slot, as the back states); the draw-input line logs `waist`.
- Check (comparable states): body 1174 states: PASS 1125, FAIL 0, not comparable 47. `DrawPlayer_19_WaistAcc` 18 of 18; `DrawPlayer_28_ArmOverItem` 8991 of 8991 (the composite hand accessories land here, which is where vanilla records them).
- Open: `DrawPlayer_18_OffhandAcc` and `DrawPlayer_29_OnhandAcc` have 0 comparable quads: every probe hand state takes the composite path (`usesCompositeBackHandAcc` / `usesCompositeFrontHandAcc`), so the non-composite branch is never exercised. A probe state with a hand id that does not use composite framing is needed.

## 7e5 s6b status (2026-12-09): front accessory 32 (front part and back part)

- Port: `rust/crates/trs_present/src/player_acc.rs` (`draw_32_front_acc_back_part`, `draw_32_front_acc_front_part`), literal. `Player.GetFrontDrawOffset` (front 13: `(-2, 0) * Directions`) is ported in the module. The plain `DrawPlayer_32_FrontAcc` has no call site in the renderer (dead in vanilla), so it is not ported.
- Call order: BackPart before 25_Shield (renderer 230); FrontPart (vanilla name) after 29_OnhandAcc and the glove slot (renderer 244, when `!drawFrontAccInNeckAccLayer`). With the flag set, vanilla draws the front part earlier (renderer 223, inside the neck-layer block); the port records that case as unported.
- Front 12 (the shimmer glitter, `LiquidRenderer.GetShimmerGlitterColor`) is recorded as unported; `LiquidRenderer` is not ported (the same helper is needed for back 36).
- Probe: `front<id>` states per item with `frontSlot` (set directly).
- Check (comparable states): body 1185 states: PASS 1135, FAIL 0, not comparable 48 (47 before, plus the front-12 glitter state). `DrawPlayer_32_FrontAcc_BackPart` 10 of 10; `DrawPlayer_32_FrontAcc_FrontPart` 10 of 10.
- Open: the neck-layer position of the front part (flag set), and the front-12 glitter.

## 7e5 s6c status (2026-12-09): hand-on non-composite, bladed glove 30

- Draw-set check (coordinator's report, reproduced at c0c684a): `states=1192 pass=1164 fail=28`, all 28 on `heldType` (got 0, want 3507/96/...). Cause: the checker merged `[draw-body]` over `[draw-set]`, and `[draw-input]` (the port's input) reads `lastVisualizedSelectedItem` before the draw, while `[draw-body]` prints `PlayerDrawSet.heldItem` (set from `lastVisualizedSelectedItem` in `PlayerDrawSet.cs` 284 during the draw). For the held states the visual item changes during the frame, so the pre-draw read is stale. The `heldItem` field itself dates from 7e1 (d4ea402); it is not a 7e5 regression. Fix (checker only, `examples/player_drawset_check.rs`): the port gets the `heldType` the draw used. Result: `states=1192 pass=1192 fail=0`, snapshot round trip 1192/1192. The probe's `[draw-input]`/`[draw-set]` `heldType` should move to the draw's value in a later probe change (not done here).
- Onhand 29 non-composite path: probe states `handonNC8|12|17` at body frame 6 (vanilla `PlayerDrawSet` 1957-2038: frame cases 6-19 keep `flag3 = !UsesOldFramingTexturesForWalking`). `DrawPlayer_29_OnhandAcc` 3 of 3 comparable quads equal (commit cf41a4d).
- Offhand 18 is unreachable for valid ids: `HandOff.Sets.UsesNewFramingCode` is 1-18 (all valid ids), so `usesCompositeBackHandAcc` is true for every id the layer accepts. Vanilla's non-composite branch is dead code; the port's branch is too. No probe state can cover it.
- Snapshot v25 (commit 8de1bbd): `frozen`, `pulley`, `itemRotation`, held `noUseGraphic`, `noWet`, `Item.claw` (only 1827, Main.cs 6940), `GetAdjustedItemScale`, `heldItem.alpha`, and `itemColor` as the unlit White. Layout 1151/1151, sweep 0 mismatches. `itemColor` is unlit because the headless server has no light map (`Lighting.GetColor` throws there; the same reason `GetHairColorUnlit` exists); the client applies the light step.
- Bladed glove 30 (`rust/crates/trs_present/src/player_glove.rs`, commit 57f2ad4): literal, with `Item.GetAlpha`'s default branch (1827 has no case) and `itemEffect` from direction and gravity. Probe states `glove`, `gloveIdle`, `gloveFrozen`, `glovePulley` (the claw set in the inventory and the visual item, `lastVisualizedSelectedItem`). Result: body 1192 states, PASS 1139, FAIL 0, not comparable 51. The three states where the claw is drawn are NC: `DrawPlayer_27_HeldItem` is not ported and draws in the same states; `gloveFrozen` also needs `DrawPlayer_33_FrozenOrWebbedDebuff`. `gloveIdle` (no animation) has no glove quad in vanilla and matches.
- Not ported in the glove: the stealth change to `itemColor` (`DrawPlayer_27_HeldItem_ApplyStealthToColor`, held-item layer only).

## 7e5 status (2026-12-09): open

7e5 is closed as far as the port goes; the open items are listed here, not hidden.

- Committed slices: s1 snapshot v20; s2 wings 09; s3 backpacks 08, tails 08_1, back accessories 10 (snapshot v21-v22); s4 balloons 11 (torso-framed comparable) and 12_1; s5 snapshot v23, cloak 01_2, shield 25, solar shield 26; s6a snapshot v24, offhand 18 (unreachable, see below), waist 19 (18 of 18), onhand 29; s6b front accessory 32 (back part 10 of 10, front part 10 of 10); s6c snapshot v25, onhand non-composite (3 of 3), bladed glove 30 (ported; its drawn states NC on 27).
- Latest checker: draw-set `states=1192 pass=1192 fail=0`; body `states=1192 pass=1139 fail=0 not_comparable=51 no_record=2`; head `states=1192 pass=1192 fail=0 not_comparable=0 no_record=0`. Draw-set 1192/1192.
- Composite hand bug fixed on the way (s6a): the front hand accessory used `handoff` for `handon` (vanilla 3849).

Open items, each with its reason:

1. Wing 40 (Phantom/Fishron-type wing): the port draws the wing quads with a 1 px y offset that vanilla does not apply; the cause was not found (128 of 128 comparable wing quads otherwise equal). Left listed.
2. Wings not ported (NC in the states that use them): 11 (gFade), 38 (shadowPos trail), 44 (render target), 45 (rainbow trail), 47 (chicken bones), 51 (Luna).
3. Shimmer glitter: `LiquidRenderer.GetShimmerGlitterColor` is not ported. It blocks front 12 (`DrawPlayer_32_FrontAcc_*`, one state NC), and back 36 (`10_BackAcc`, shimmer glitter).
4. Neck-layer front part: the `drawFrontAccInNeckAccLayer` position (renderer 223) is not ported; those states are recorded as unported in `player_acc.rs`.
5. Cart reverse (`mount.Cart`, the last two shield cache entries): needs the mount states, which are 7e6.
6. Balloon clock: the animation frame of the non-torso balloons reads `DateTime.Now` in vanilla; the port takes `balloon_frame` as a stub of 0, and those states are NC.
7. Held backpack 4818 (`heldbp`): the vanilla layer emits no quads in the probe states while the port emits one; cause not found.
8. Back 36 shimmer glitter (see 3).
9. Bladed glove: `DrawPlayer_27_HeldItem` (not ported, 7e6/7e7 area) blocks comparison of the drawn states; `DrawPlayer_33_FrozenOrWebbedDebuff` blocks the frozen state; the stealth change to `itemColor` is not ported; `itemColor` is unlit in the server snapshot (client applies the light step).
10. Offhand 18: unreachable for valid hand-off ids (vanilla dead branch); the port's branch is the same dead code.
11. Plain `DrawPlayer_32_FrontAcc`: no call site in the renderer (dead in vanilla); not ported.

## 7e6 slices (2026-12-09)

Scope (from the "Handoff (after 7e5)" list and the coordinator's 7e6 brief): the held item layer 27 (`DrawPlayer_27_HeldItem`, and with it the glove drawn states), the frozen/webbed debuff 33, pulley 24, carpet and stool, the mount draw (`Mount.Draw`, Mount.cs 5568, about 576 lines) with 02_MountBehindPlayer and 23_MountFront, mount 54 (velociraptor) and the mount head offsets for 52/55/56/61, the cart reverse (mount.Cart shield entries) and mount trails, and the client wiring behind `TRS_PLAYERS=1`. Shimmer glitter (`LiquidRenderer.GetShimmerGlitterColor`) stays in 7g and is not ported here.

Vanilla line ranges (`pristine/Terraria/DataStructures/PlayerDrawLayers.cs`, Mount.cs): 27_HeldItem ~441; 33_FrozenOrWebbedDebuff and 24_Pulley, carpet, stool to be located; Mount.Draw Mount.cs 5568-6144.

| Slice | Content | Check |
|---|---|---|
| 7e6-a | Held item 27 (`DrawPlayer_27_HeldItem`): held item draw, stealth itemColor, held projectiles; snapshot bump for any missing input; unblocks the glove drawn states | per quad vs record, sweep 0 mismatches after the bump |
| 7e6-b | 33_FrozenOrWebbedDebuff, 24_Pulley, carpet, stool | per quad |
| 7e6-c | `Mount.Draw` generic path, 02_MountBehindPlayer, 23_MountFront, for every mount the probe covers; probe states for any mount type without one; rerun w1/w2 and cmp | per quad, w1/w2 identical |
| 7e6-d | Mount 54 (velociraptor drawType 3 arm, head via Mount.Draw / mountHandlesHeadDraw, eyelid 288, 22_FaceAcc head offsets) and head offsets for 52/55/56/61 | the 5 mount-54 states and the mount NC states |
| 7e6-e | Cart reverse (mount.Cart shield entries), mount trails | per quad |
| 7e6-f | Client wiring behind `TRS_PLAYERS=1` (flag off = nothing runs) | flag off unchanged; tests |
| 7e6-close | `7e6 status`, `Handoff (after 7e6)`, the 7e6 table row with every open item | tests |

## 7e6-c status (2026-12-09): c1 and c2 done; c3/c4 (Mount.Draw) not started in code

- c1 (07dd2e5): `rust/crates/trs_present/src/mount_data.rs`, generated by `tools/gen-mount-data.py` from the probe dump (`MOUNT_DUMP=1`, which runs vanilla Mount.Initialize after the mount assets are loaded by `tools/gen-probe-mount-assets.py`). 66 types with data. `--check` ok.
- c2 (3c7178b): snapshot v28 mount internals (`mount_frame_extra`, `mount_idle_time`, `mount_idle_time_next`, `mount_ability_charge`, `mount_fishron_counter`, `mount_extra_frame`, `mount_extra_frame_counter`, `mount_diode_rotation`, `mount_outer_ring_rotation`, `mount_drill_beams[16]`), SimHost reflection fill. Server: `player=1304/1304 version=28`, snapshot sweep mismatches 0. Probe: states `mtall<N>` for every mount type and `drillBeams`. w1f: states 1268, throws 3 (mtall50 queen slime throws in headless: its render target is not created; allowed NC with that reason), w1f and w2f byte-identical, checker pass 1268 with body NC 109 (mount states, not ported yet).
- Mount.Draw (c3 and c4 are the same function; it handles drawType 0 and 1 for DrawPlayer_02 and 2 and 3 for DrawPlayer_23): 577 lines, read in full. Still needed before the port:
  - the texture asset names per type (`backTexture`, ..., `frontTextureExtraGlow`): the dump skips Asset fields; add `Asset.Name` to the dump.
  - `Mount` getters: `PlayerOffset` (playerYOffsets[frame]), `DashSpeed` (with `_shouldSuperCart`, `SuperCartDashSpeed`), `Cart`, `Origin`; the frame/extra-frame state of the mount (`_frame`, `_frameExtra`, `_flipDraw` not read by the draw).
  - `WorldGen.InAPlaceWithWind(x, y, 1, 1)` for the witch broom (type 23, drawType 0): needs the world tile state, which the snapshot does not carry; this is missing snapshot input, not a blocker to design around.
  - `Colors.CurrentLiquidColor` (type 12, drawType 0), `Projectile.GetFairyQueenWeaponsColorFull` (type 61), `TryPettingMount` (types 62-65, mouse only; no effect headless).
  - the extra-frame data (type 35) and the drill (type 8) mutate their data during the draw; the port must return the updated values to the snapshot path (open for the server wiring in 7e6-f).
- 7e6-d, 7e6-e, 7e6-f not started.

## 7e6-c3 status (2026-12-09): Mount.Draw for DrawPlayer_02_MountBehindPlayer (drawType 0 and 1) ported

- Code: `rust/crates/trs_present/src/player_mount.rs` (`draw` = Mount.Draw for all four draw types, literal branch order; `draw_02_mount_behind_player`, `DrawTiedBalloons` (34), `current_liquid_colour` (Colors.CurrentLiquidColor), `MountState`); `mount_data.rs` regenerated with the eight texture asset names per type (`tools/gen-mount-data.py` reads the probe's `[mount-tex]` lines; the glow masks are requested in the MOUNT_DUMP block, `GlowMask[N]` = `Images/Glow_N`). Body: `player_body.rs` (`body_call_order` after 01_2, dispatch, `BodyDraw.color_mount`/`full_rotation`/`item_animation_max`/`mount`, `BodyEnv.liquid_alpha`); `PlayerDrawInput.mount`; `player_feed.rs` (both directions).
- Vanilla quirk kept: a mount whose glow texture is empty draws its base quad twice (Mount.cs, the base quad block of `Draw`: `item` is not reset when `texture2D2` is null).
- Snapshot v29 (`PlayerSnap` `mount_super_cart`, `mount_broom_wind`, `mount_petting`; SimHost `MountInternals` fills them). The extra-frame counter (35) and the drill data are read per state; the draw advances the extra frame in the caller's `MountState` (presentation state, as vanilla's per drawn frame).
- Probe: `[draw-mount]` line (all Mount.Draw inputs, reflection like SimHost; `mtNameId` from `ProjTrailReaders.NameId`), merged by the checker.
- Server: `[SIM] layout ok ... player=1307/1307 version=29`; `[SIM] snapshot sweep: ticks 718, rows 13348, ... player rows 599, mismatches 0` (run-config build=7370df185e0c, log reports/run-server-432932.log).
- The first c3 checker run had no mount inputs: the probe runner's sweep-log filter did not keep `[draw-mount]`, so the checker used defaults for the mount states (the c3 commit's numbers were taken that way and are superseded). Fixed in the runner (`reports/tmp-7c/bin/run-player-probe.sh`) and recorded in the 7e6-c4 status below.
- Tests: `cargo test --release -q -p trs_present -p trs_client -p trs_world` (262, 50, 35 passed); `cargo test --release -q -p terraria_rs --lib` 1539 passed.
- Stand-ins and open items (each with its reason):
  - The client's `liquid_alpha` is a stand-in (`players.rs`: water style 0 settled to 1). It only feeds mount 12's fishron colour; the checker uses the probe's `Main.liquidAlpha`. Real value: 7e6-f.
  - `TryPettingMount` (mounts 62-65, Mount.cs 6144): a mouse input (`Main.myPlayer == whoAmI`); not ported; no draw effect in the probe. Open for the client input layer.
  - Not ported and reported as NC: `DrawMeowcartTrail` (mount 33, 7e6-e); queen slime 50 (render target, headless throws); `DrawPlayer_23_MountFront` (c4); mount 54 head and arm (d).
  - `_shouldSuperCart` and the witch broom's `InAPlaceWithWind` are server-computed snapshot fields; the port's round trip carries them, but no probe state sets a super cart (its dash and run speed are unverified).

## 7e6-c4 status (2026-12-09): DrawPlayer_23_MountFront ported (contexts 2 and 3)

- Code: `player_mount.rs` (`draw_23_mount_front`: drawType 2, then 3 unless the mount is 54; mount 54 reports `mount 54 head and arm (7e6-d)`); body order after 22_FaceAcc and before 24_Pulley; dispatch entry.
- The probe runner's sweep-log filter now keeps `[draw-mount]` (it was missing: see the c3 status). The c3 numbers above are superseded.
- Checker (w1h, verbatim): `states=1268 pass=1268 fail=0`; `snapshot round trip: states=1268 equal=1268`; `body states=1268 pass=1225 fail=0 not_comparable=40 no_record=3`; `head states=1268 pass=1268 fail=0 not_comparable=0 no_record=0`; JSON `"status": "FAIL"` count 0. Layers: `DrawPlayer_02_MountBehindPlayer` quads equal 84 of 84; `DrawPlayer_23_MountFront` quads equal 93 of 93 (comparable states). w1g and w1h, w2g and w2h: records and sweep logs byte-identical (`cmp`).
- The 40 not-comparable states: mounts 54 (6 with its head and arm, 7e6-d), 52/55/56/61 head offsets (11, `DrawPlayer_22_FaceAcc`), and the unported parts of other slices (held backpack 6, wings 7e5); mount 33 (meowcart trail, 7e6-e) and queen slime 50 (no record: the headless throw) are NC as well.

## 7e6-d status (2026-12-09, partial, not committed): mount 54 arm in the tree; head and face open

- Uncommitted: `player_body.rs` `draw_28_arm_over_item` runs `player_mount::draw(.., 3, ..)` for mount 54 (vanilla 3615-3619). It builds; it is not verified, because every mount-54 state also has the unported head (21_Head, 22_FaceAcc), so no state compares the arm alone.
- Checker with the arm change (w1h, verbatim): `states=1268 pass=1268 fail=0`; `snapshot round trip: states=1268 equal=1268`; `body states=1268 pass=1225 fail=0 not_comparable=40 no_record=3`; `head states=1268 pass=1268 fail=0 not_comparable=0 no_record=0`; JSON FAIL 0.
- Still open for d (vanilla): 21_Head `mountHandlesHeadDraw` branch (PlayerDrawLayers.cs 2579: `TheFace` with the eyelid, 2660 head 288 frame 2 black; `mountDrawsEyelid`); 22_FaceAcc mount 54 path (2825, `CanDrawOnVelociraptorMount`, 2814/2834/2854 helmet addon); 23_MountFront's `mountHandlesHeadDraw` block (3017: 21_Head, 22_FaceAcc, TorsoMinus/FrontAcc when `drawFrontAccInNeckAccLayer`); the head flags are set in PlayerDrawSet.cs 1812-1817 (mount 54 only); head offsets for mounts 52/55/56/61 (`ApplyHeadOffsetFromMount`, `head_offset_from_mount` in player_head.rs: currently zero for them, with the ChippysHeadband and 22_FaceAcc NC reasons).
- The 5 mount-54 states and the mount 52/55/56/61 states stay NC until this is done.

## 7e6-d1 status (2026-12-09): mount face vector for 52/55/56/61 (22_FaceAcc, Chippy's headband)

- Code: `player_head.rs` `mount_face_vector` (`DrawPlayer_GetMountOffsetForFaceAcc`: 52 = (28, -2) * Directions; 55/56/61 = the head offset; the helmet addon is the velociraptor's only). Used by `draw_22_face_acc` (face, mask, flower, unicorn horn, angel halo) and `draw_chippys_headband` (before the (1, -2) offset). Mount 54 stays unported (d2).
- Checker (w1h, verbatim): `states=1268 pass=1268 fail=0`; `snapshot round trip: states=1268 equal=1268`; `body states=1268 pass=1236 fail=0 not_comparable=29 no_record=3`; `head states=1268 pass=1268 fail=0 not_comparable=0 no_record=0`; JSON FAIL 0. Layer `DrawPlayer_22_FaceAcc` quads equal 249 of 249.

## 7e6-d2/d3 status (2026-12-09): the velociraptor's head and arm

- Code (`player_head.rs`): `head_offset_from_mount` has mount 54's table (Player.cs 52264-52355); `draw_21_head` skips mount 54 (the renderer's `!mountHandlesHeadDraw`), `draw_21_head_mounted` (23_MountFront) runs the same layer with `the_face_mounted` (the eyelid, frame 2 black on head 288; the under-hair face with `CanDrawOnVelociraptorMount`, `FACE_ON_VELOCIRAPTOR`); `draw_22_face_acc` skips 54, `draw_22_face_acc_mounted` runs the velociraptor face (vector = head offset less the helmet addon, the addon on head 241 for the face, mask, flower, unicorn and halo); `flag4` for mount 54 hides the hair only from a head outside `HEAD_ON_VELOCIRAPTOR` (Head.Sets, ArmorIDs.cs 30; vanilla 2102). `player_mount.rs` `draw_23_mount_front`: mount 54 draws 21 and 22 (mounted), then no drawType 3; a neck front acc (drawFrontAccInNeckAccLayer) stays unported (7e5-s6). The arm (`draw_28_arm_over_item`) draws drawType 3 (7e6-d part 1).
- Checker: the NC summary now also aggregates the layers of states whose only gap is the mount-54 eyelid (21_Head excluded): `DrawPlayer_28_ArmOverItem` 12 of 12 (arm verified for mount 54, d3); `DrawPlayer_23_MountFront` 12 of 24 there, which is the eyelid's missing quad shifting the hair one index (the hair quad content matches; LAYER_DEBUG showed `Player_Hair_1` at port k 14 and record k 15); `DrawPlayer_22_FaceAcc` 0 of 0 (no face quads in those states).
- Checker (w1h, verbatim): `states=1268 pass=1268 fail=0`; `snapshot round trip: states=1268 equal=1268`; `body states=1268 pass=1236 fail=0 not_comparable=29 no_record=3`; `head states=1268 pass=1268 fail=0 not_comparable=0 no_record=0`; JSON FAIL 0. Layer quads (comparable states): `DrawPlayer_23_MountFront` 129 of 129, `DrawPlayer_22_FaceAcc` 249 of 249.
- Still NC (6 states: mount54, mtall54, velBow, velMusket, velSwing, velTorch): the eyelid on a head other than 288 takes its colour from `Lighting.GetColorClamped` at the mounted centre (`GetImmuneAlpha`); the snapshot has no light sample. Needs the lighting data in the snapshot (plan 68, the same gap as babyBird). Not closed here.
- Open (not compared: shaders are not in the checker): the eyelid on 288 uses the skin dye, vanilla uses `cMount`; the mount 54 face shaders use the face dyes as for other mounts.

## 7e6-e status (2026-12-09): the meowcart trail (mount 33); no cart reverse in Draw

- Code: `player_mount.rs` `draw_meowcart_trail` (`DrawMeowcartTrail`, PlayerDrawLayers.cs 2964: sheet 250, the last 20 advanced-shadow segments, the alpha by age and distance, the scale (1.5, length / height)) and `rotated_relative_point` (Player.cs 4209 with `reverseRotation` and `addGfxOffY` as a flag; a sleeping or sitting rider is NC). Called first in 02 (the vanilla order). Feed: `gfx_off_y` and `mount_playeroffset` (PlayerSnap's `gfx_off_y`, `mount_player_offset`) into `PlayerDrawInput` and `BodyDraw`, both ways; `is_sleeping` into `BodyDraw`. The PlayerSnap layout is unchanged (no version bump, no server sweep).
- Cart reverse: `_flipDraw` (Mount.cs 329, set in the update code at 5427/5509, read at 4305/4520 by the update) is not read by `Mount.Draw`, so there is nothing to draw. The mount trails are the meowcart trail only (no other trail in Mount.cs).
- Verification gap: the probe's mount 33 states have `advShadowCount=0` (`mtall33`), so the trail has no segments and vanilla draws no sheet-250 quad in any record (grep: 0 `Projectile_250` quads). The port draws none either, so `mtall33` passes, but the trail's segment path is NOT verified. Open: a probe state with a moving cart (advanced shadows > 1, shadow 0) is needed.
- Checker (w1h, verbatim): `states=1268 pass=1268 fail=0`; `snapshot round trip: states=1268 equal=1268`; `body states=1268 pass=1237 fail=0 not_comparable=28 no_record=3`; `head states=1268 pass=1268 fail=0 not_comparable=0 no_record=0`; JSON FAIL 0. `DrawPlayer_02_MountBehindPlayer` 84 of 84. The checker's hand-built input defaults `gfx_off_y` and `mount_playeroffset` (the probe does not print them; the port's input takes them from the snapshot row).
- Tests: trs_present 262, trs_client 50, trs_world 35 pass.

## 7e6-c scope (2026-12-09): not started; split into sub-steps

- Mount.Draw: pristine Mount.cs 5568-6144 (577 lines), one branch per mount type, with the queen slime render-target case (type 50).
- Mount data: Mount.Initialize (Mount.cs 703-~2570) sets about 1450 `mountData.*` fields for every type, through the SetAsRollerSkate/SetAsHorse/SetAsChillet/SetAsMinecart helpers (2574-2907). Needs a generator like the earlier ones (tools/gen-*.py), checked against pristine.
- Snapshot: the mount internals the draw reads (`_frame`, `_idleTime`, `_idleTimeNext`, `_flipDraw`, the minecart and cart fields) are not in the snapshot; a v28 bump is needed with the SimHost mirror.
- Probe: states exist for 1, 6, 11 ... (every fifth type) and 17, 23, 45, 52, 54, 55. Sub-step c1 needs one state per mount type (MountID.Count) so every branch is compared.
- Sub-steps, each with its own checker gate: c1 mount data generator + table check; c2 snapshot v28 mount internals + probe states for all types; c3 Mount.Draw port for contexts 0 and 1 (DrawPlayer_02_MountBehindPlayer); c4 context 2 and 3 (DrawPlayer_23_MountFront); then 7e6-d (54 velociraptor, head offsets 52/55/56/61), 7e6-e (cart reverse, trails), 7e6-f (client wiring behind TRS_PLAYERS=1).

## 7e6-b status (2026-12-09): carpet, stool, pulley, webbed back and frozen/webbed debuff ported

- Code: `rust/crates/trs_present/src/player_debuff.rs` (`DrawPlayer_03_Carpet`, `03_PortableStool`, `06_WebbedDebuffBack`, `24_Pulley`, `33_FrozenOrWebbedDebuff`, from PlayerDrawLayers.cs 230, 246, 392, 3034, 3995); body call order in `player_body.rs` (carpet and stool and a TorsoPlus pair around 06 after 01_2; pulley before 32_FrontAcc_BackPart; 33 after #3); dispatch entries.
- Snapshot v27: `carpet_frame`, `stool_dye` (`cPortableStool`), `stool_in_use`, `pulley_dir`, `pulley_frame`, `webbed`, `shimmering` appended to `PlayerSnap`; SimHost mirrors them. `cCarpet` was already in the copied ids. Server: `[SIM] layout ok ... player=1204/1204 version=27`; `snapshot sweep: ticks 718, rows 13348, ... player rows 599, mismatches 0`.
- Probe states appended last (so earlier indices are unchanged): `frozenOnly`, `frozenShimmer`, `webbed`, `webbedAir`, `carpet0`, `carpet3Down`, `stool`, `pulley1`, `pulley2`, `pulleyAnim` (1192 -> 1202 states). The `[draw-misc]` line carries the inputs (merged by the checker). Runner grep includes `^\[draw-misc\]`.
- Checker (w1e, verbatim): `states=1202 pass=1202 fail=0`; `snapshot round trip: states=1202 equal=1202`; `body states=1202 pass=1152 fail=0 not_comparable=48 no_record=2`; `head states=1202 pass=1202 fail=0 not_comparable=0 no_record=0`. JSON `"status": "FAIL"` count 0. Per layer, all quads equal: 03_Carpet 2 of 2, 03_PortableStool 1 of 1, 06_WebbedDebuffBack 1 of 1, 24_Pulley 2 of 2, 33_FrozenOrWebbedDebuff 3 of 3 (shader rows the same).
- Probe runs w1e and w2e: records and sweep logs byte-identical (`cmp`).
- Tests: `cargo test -p trs_present --lib` 262 passed; `cargo test -p terraria_rs --lib` 1539 passed.
- Not covered by a state: a carpet or stool with a dye (the copied carpet dye and `stool_dye` are carried, but the probe sets no dye, so shader 0 is the only value compared); electrified debuffs (04, 34) and the ice barrier (35), not in this slice.
- Open, for slice c: `DrawPlayer_02_MountBehindPlayer` (mount1) and `DrawPlayer_23_MountFront` (mount6, 11, 16 and the rest) are not ported; those states are the 48 not comparable.
- Stale read answer (7e6-a follow-up): see the status above.

## 7e6-a status (2026-12-09): held item layer 27 ported; glove states pass

- Code: `rust/crates/trs_present/src/player_held.rs` (`DrawPlayer_27_HeldItem` for the three calls `#1` BehindBackArm, `#2` BehindFrontArm, `#3` OverFrontArm: generic draw, `useStyle` 5 staff, 5118, `DrawPlayerItemPos` with 3788 glow, colour overlay, glow mask, item flame, stealth); `player_held_alpha.rs` (generated by `tools/gen-item-alpha-table.py` from pristine Item.cs 49181-49353: 88 literal arms; the type switch, BossBag and default are hand-coded); `player_held_table.rs` (generated by `tools/gen-player-held-tables.py`: `Item.staff` and `Main.DrawPlayerItemPos`, checked with `--check`); body wiring in `player_body.rs`; inputs in `player_drawset.rs` (`GloveInput` gains the visual item's fields) and `player_feed.rs` (both directions).
- Snapshot v26: `held_draw_type`, `held_glow_mask`, `held_color`, `held_shoot`, `held_bits` (blocked, can-hold, happy torch, flame, ranged, shroomite, vortex), `held_ess_scale`, `held_disco`, `held_g_fade`. SimHost mirrors it. Server sweep (`ORACLE_WAIT_CAP=900 SIM_SNAPSHOT_SWEEP=1 tools/run-oracle-server.sh The_Dope_Base`, 600 ticks): `[SIM] layout ok ... player=1188/1188 version=26`; `snapshot sweep: ticks 718, rows 13348, ... player rows 599, mismatches 0`.
- Probe: `[draw-held]` line (after `BoringSetup`, from `ds.heldItem`): the layer's inputs and its own `Lighting.GetColor` (`gIcR..gIcA`). The sweep runner `reports/tmp-7c/bin/run-player-probe.sh` now greps it. Records w1 and w2 identical (`cmp` on the record and the sweep log).
- Checker lines (w1, verbatim): `states=1192 pass=1192 fail=0`; `snapshot round trip: states=1192 equal=1192`; `body states=1192 pass=1141 fail=0 not_comparable=49 no_record=2`; `head states=1192 pass=1192 fail=0 not_comparable=0 no_record=0`. Draw-set JSON `"status": "FAIL"` count 0. Per layer: `body layer DrawPlayer_27_HeldItem#2: quads equal 2 of 2`, `DrawPlayer_30_BladedGlove: quads equal 2 of 2` (the glove and glovePulley states, the only states with held quads in the record; the held0-4, swing, staff and bowSwing states have no quads on either side, so they are not compared quads: vacuous).
- Tests: `cargo test -p trs_present --lib` 262 passed; `cargo test -p terraria_rs --lib` 1539 passed.
- Bugs fixed on the way: (1) `BodyDraw.item_location` took the raw input (0 for the probe), not the `BoringSetup` item location (`front.item_location`); this also affected the bladed glove path, which had never been compared before. (2) The checker's "not ported" test compared `#n` call names with the record's plain layer name. (3) The item colour: `[draw-input]` icR is `BoringSetup`'s sample; the layer draws with its own `Lighting.GetColor` at the player centre, now printed as `gIcR..gIcA`.
- Open items (each with its reason):
  - Stale held item: `[draw-held]` (right after `BoringSetup`) reads `ds.heldItem` = 0 for `held0`, while the `[draw-body]` line of the same state prints 3507. No statement between the two lines changes it that I could find. The port takes the pre-draw value (via the snapshot's visual fields). Open until the cause is found. Held0-4, swing, staff and bowSwing are empty on both sides, so the passing set does not depend on it.
  - Snapshot colour: the headless server has no light map, so `held_color`/`item_color` for the server are unlit White, while the probe's colour is lit. The server path is therefore not checked against the record for lit colours.
  - Not ported in 27 (recorded unported, not drawn): special glows 3476, 4049 and 3779; phase colour 5670/5671 (`Item.GetPhaseColor`); solar scythe 5462 (needs the selected drawn projectile); held projectiles in any state; animated held items (`item_animation`: the frame counter is not in the snapshot).
  - Not ported: the `itemEffect` for a `useStyle` 8 item and the `vector3` display-doll case are ported, but no probe state covers them (not compared).
- 7e6-a follow-up (w1c, 2026-12-09): the held states were vacuous because the probe set only the inventory slot. The probe now sets `lastVisualizedSelectedItem` for held0-4, swing, staff, bowSwing and the mount weapon states, and fills `Item.staff` from vanilla's case list (Main.cs 6898-6937, 39 ids; the generated STAFF_IDS is the same set). Vanilla's Initialize_Items itself is not called: it runs SetDefaults on every item, which needs assets the headless host lacks. Result: layer 27 is compared in 12 states, 12 of 12 quads equal (shader 12 of 12); checker body `pass=1141 fail=0 not_comparable=49`; draw-set and head unchanged at 1192/1192; JSON FAIL 0. The stale read is resolved: the `heldType=3507` on the draw-state line is `p.HeldItem` (the selected inventory item), not the draw's item; vanilla and the port both draw `lastVisualizedSelectedItem`, which is 0 in held0. No stale read in the probe; the server path (player_feed.rs held_type from the visual item) is consistent with that.
- Slices 7e6-b to 7e6-f: not done in this run (stopped after 7e6-a at the user's pacing rule; usage 24% of the 5-hour window, 6% of the week).
- 7e6-b scope (next run): `DrawPlayer_24_Pulley` (3034), `DrawPlayer_33_FrozenOrWebbedDebuff` (3995), `DrawPlayer_03_Carpet` (230), `DrawPlayer_03_PortableStool` (246). Missing inputs: pulleyDir, pulleyFrame, carpetFrame, portableStoolInfo.IsInUse, webbed, shimmering, the carpet and stool dye shaders (cCarpet, cPortableStool), colorArmorLegs. These need a snapshot v27 bump (SimHost mirror, sweep 0 mismatches), probe states that draw each layer (w1 record has 0 pulley, 0 carpet, 0 stool quads; 1 frozen state with no quads), then the ports and per-quad checks.

## 7e6 status (2026-12-09): not started in code; slices blocked with reasons (superseded: see "7e6 status (2026-12-09, final)" at the end)

No 7e6 code was written in this run. Gates at HEAD (unchanged code): `states=1192 pass=1192 fail=0`; snapshot round trip `states=1192 equal=1192`; `body states=1192 pass=1139 fail=0 not_comparable=51 no_record=2`; `head states=1192 pass=1192 fail=0 not_comparable=0 no_record=0`; checker JSON `"status": "FAIL"` count 0; `cargo test -p trs_present --lib` 262 passed.

- 7e6-a (held item 27, `DrawPlayer_27_HeldItem`, PlayerDrawLayers.cs 3148-3587, 440 lines): BLOCKED for this run. The layer needs tables and inputs the port does not have: `Main.DrawPlayerItemPos` (per-item hand offsets), `Item.staff` (staff branch), per-item `glowMask`, `heldItem.color` and `GetColor`, `GetItemDrawFrame` for multi-frame items, `ItemSlot.GetItemLight`, and the stealth change `DrawPlayer_27_HeldItem_ApplyStealthToColor`. Each needs a generated table or a snapshot bump (the glowMask/color/staff fields are not in the snapshot yet). Next step: generate those tables (tools/gen-*.py pattern), add the snapshot fields as a bump (SIM_SNAPSHOT_SWEEP 0 mismatches), then port the generic path first and check the existing held0-held4, swing2/5/15/18, staff, bowSwing and glove states per quad.
- 7e6-b (33 FrozenOrWebbedDebuff, 24 Pulley, carpet, stool): NOT STARTED. Needs its own read of the vanilla ranges (DrawPlayer_24_Pulley at PlayerDrawLayers.cs 3034; 33 and the carpet/stool branches not yet located).
- 7e6-c (Mount.Draw, Mount.cs 5568-6144, plus 02_MountBehindPlayer at 219 and 23_MountFront at 3010): NOT STARTED. About 576 lines of mount-type branches; probe states for mounts without one are not yet added.
- 7e6-d (mount 54 velociraptor, head offsets 52/55/56/61): NOT STARTED; depends on 7e6-c.
- 7e6-e (cart reverse, mount trails): NOT STARTED; depends on 7e6-c.
- 7e6-f (client wiring behind `TRS_PLAYERS=1`): NOT STARTED.
- Stale-read check (the coordinator's question): `player_feed.rs` line 79 maps `held_type` from `p.visual_type`; `SimHost.cs` line 526 fills `VisualType` from `vis.type` (the visual item). The server snapshot is taken at a point in the frame that has not been checked against the draw, so whether the live feed reads a stale item is open.

## Handoff (after 7e5)

- Code: `rust/crates/trs_present/src/player_back.rs`, `player_balloon.rs`, `player_shield.rs`, `player_acc.rs` (offhand 18, waist 19, onhand 29, front 32), `player_glove.rs`, `player_wings.rs`; body wiring in `player_body.rs` (`body_call_order`, `body_fn`); inputs in `player_drawset.rs` (`PlayerDrawInput`, `GloveInput`), `player_feed.rs` (snapshot round trip); snapshot v20-v25 in `rust/crates/terraria_rs/src/sim/snapshot.rs` and `csharp/common/PortDiag/SimHost.cs`.
- Probe and checker: `csharp/spike/headless/DrawRecordProbe.cs` (states per family; the draw-input line carries the new keys), `rust/crates/trs_present/examples/player_drawset_check.rs`. Output of the latest run: `reports/tmp-7c/probe-player/check-glove.out`.
- Next (7e6): the mount states (cart reverse, 23_MountFront, 24_Pulley, the held item 27 that blocks the glove states, 33 frozen debuff). Then 7e7 overlays and 7g dye shaders (the shimmer glitter goes with the shader step, 7g).
- Before 7e6 starts: decide the shimmer helper (`LiquidRenderer.GetShimmerGlitterColor`), which blocks items 3 and 8.

## 7e table row

| 7e5 | Wings and accessories: 09 wings (open: wing 40 1 px y, wings 11/38/44/45/47/51), 08/08_1/10 back (back 36 shimmer open), 11/12_1 balloons (clock NC), 01_2 cloak, 25/26 shields (cart reverse open), 18 offhand (unreachable), 19 waist, 29 onhand, 32 front (neck-layer and front-12 shimmer open), 30 bladed glove (drawn states NC on 27_HeldItem; frozen NC on 33) | done with open items | checker: body 1192, PASS 1139, FAIL 0, NC 51 |

## 7e6 status (2026-12-09, final): mounts ported; 6 mount-54 states wait for lighting

- Slices: 7e6-a (held item 27), 7e6-b (carpet, stool, pulley, webbed back, frozen/webbed debuff), 7e6-c3 (`Mount.Draw` for 02, drawType 0 and 1), 7e6-c4 (23_MountFront, drawType 2 and 3), 7e6-d part 1 (the mount 54 arm), 7e6-d1 (face vector for 52/55/56/61), 7e6-d2/d3 (mount 54 head, face, eyelid on 288, the arm verified), 7e6-e (meowcart trail). Commits: a9b2dfc, b96a675, 69d8977, 5cb695c, 3a16d77, 1a65a71 (and the earlier 7e6-a/b commits).
- 7e6-f (client): nothing to add. `players.rs` runs the body layer behind `TRS_PLAYERS=1` (`from_env` is `None` without the flag), so mounts reach the client through the body draws. The one stand-in there is `liquid_alpha` (below).
- Checker (w1h, current tree, verbatim): `states=1268 pass=1268 fail=0`; `snapshot round trip: states=1268 equal=1268`; `body states=1268 pass=1237 fail=0 not_comparable=28 no_record=3`; `head states=1268 pass=1268 fail=0 not_comparable=0 no_record=0`; JSON `"status": "FAIL"` count 0. Layers: `DrawPlayer_02_MountBehindPlayer` 84 of 84; `DrawPlayer_23_MountFront` 129 of 129; `DrawPlayer_22_FaceAcc` 249 of 249; `DrawPlayer_28_ArmOverItem` 9867 of 9867 (comparable states) and 12 of 12 in the 6 mount-54 states gapped only by the eyelid.
- Tests (current tree): `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 262, 50 and 35 passed, 0 failed. `terraria_rs --lib`: 1539 passed (at 7e6-c3; the snapshot layout did not change after that).
- Snapshot: v29 (`mount_super_cart`, `mount_broom_wind`, `mount_petting`, the 7e6-c3 bump). Later slices read existing `PlayerSnap` fields, so the server sweep (0 mismatches at c3) still stands; no server rebuild was needed after e.

## Handoff (after 7e6)

Open items, each with its reason:

1. **Six mount-54 states are NC** (`mount54`, `mtall54`, `velBow`, `velMusket`, `velSwing`, `velTorch`). The eyelid on any head other than 288 takes its colour from `Lighting.GetColorClamped` at the mounted centre (`GetImmuneAlpha`). The snapshot has no light sample. Needs the lighting input (plan 68 handoff; the same gap as babyBird). The arm of these states verifies (12 of 12).
2. **Meowcart trail (mount 33): segment path unverified.** The probe's mount 33 state has `advShadowCount=0`, so vanilla and the port draw no trail there. Needs a probe state with a moving cart (advanced shadows above 1, shadow 0).
3. **Queen slime (mount 50)**: NC; the draw goes to a render target, which the headless path throws on.
4. **Front accessory in the neck layer on mount 54** (`drawFrontAccInNeckAccLayer`): NC (7e5-s6, the front part in the neck layer is not ported).
5. **`TryPettingMount`** (mounts 62-65, Mount.cs 6144): reads the mouse (`Main.myPlayer == whoAmI`); not ported, no draw effect. For the client's input layer.
6. **Extra-frame counter (mount 35)**: kept as presentation state, advanced by the draw in the caller's `MountState`, as vanilla advances it per drawn frame. Not carried in the snapshot.
7. **`liquid_alpha` stand-in** (`players.rs`, `[1, 0, ...]`): only the fishron's liquid colour (mount 12) reads it; the probe uses `Main.liquidAlpha`. Real value with plan 68.
8. **Shaders are not compared** by the checker. Known differences: the mount-54 eyelid on head 288 uses the skin dye (vanilla: `cMount`); the mount draws use the mount dye as they did in 7e6-c3.
9. **Mount 54 head-269 front shoulder** (`head 269 front shoulder on mount 54`): NC (the head 269 layer, 7e4).
10. **Cart reverse**: nothing to draw (`_flipDraw` is update-only, Mount.cs 5427-5513).

Next: the 7e table's 7e7 (overlays) and 7f/7g per the plan order, after the user's go. The 7e6 gate counts above are the ones to compare against.


## 7e7 slices (2026-12-10): overlays and close-out, in stops

The list comes from the registry (`player_layer_table.rs` VANILLA_MAIN) minus the wired names in `player_body.rs` `body_fn`
(script: the unported calls of VANILLA_MAIN, 2026-12-10). The unported main-list calls are 04, 05, 05_2, 07, 31, 34, 35,
36, 37, 38, JimsDroneRadio, the fractal afterimage, and the two mount brackets (`extra_MountPlus/Minus`, position only).
Vanilla has no `DrawPlayer_ItemOutline` layer: the selection glow is not a player layer (nothing to port; reported).
No probe state sets the overlay conditions today (electrified, iceBarrier, ownedLargeGems, beetles, setForbidden,
eyebrellaCloud), so every slice that draws needs probe states first. The snapshot has none of these fields yet.
`colorElectricity` is the constant (255, 255, 255, 100) (PlayerDrawSet.cs 456): no input needed.

| Slice | Layer(s) and vanilla lines | Inputs it needs | Notes |
|---|---|---|---|
| 7e7-s1 | snapshot bump (v30): `electrified`, `iceBarrier`, `iceBarrierFrame`, `ownedLargeGems` (7 bits), `setForbidden`, `setForbiddenCooldownLocked`, `eyebrellaCloud`, `beetleOffense`, `beetleDefense`, `beetleOrbs`, `beetlePos[]`, `beetleVel[]`, `beetleFrame` | (routine bump, SIM_SNAPSHOT_SWEEP 0 mismatches) | the other slices read these |
| 7e7-a | 04_ElectrifiedDebuffBack (PlayerDrawLayers.cs 260-278) and 34_ElectrifiedDebuffFront (4020-4038): GlowMask 25 | s1 | probe states: electrified at several `miscCounter` values |
| 7e7-b | 35_IceBarrier (4040-4049) | s1 | probe: iceBarrier with frames 0..n |
| 7e7-c | 05_ForbiddenSetRing (280-347): Extra 74, GlowMask 217, the shader is `cBody` | s1 | probe: setForbidden, cooldown locked and not |
| 7e7-d | 05_2_SafemanSun (349-396): head 238, Extra 152, mount 55/56/61 offset | s1 | probe: head 238 with and without a mount |
| 7e7-e | 36_CTG (4051-4128): owned gems (Gem textures), `Main.mouseTextColor` | s1 | `Main.mouseTextColor` is a client UI clock: NOT invented; listed as the user's decision (see below) |
| 7e7-f | 37_BeetleBuff (4130-4155): beetle orbs, `beetleVel`/`beetlePos` | s1 | probe: beetleOffense and beetleDefense with 1..3 orbs |
| 7e7-g | 38_EyebrellaCloud (4157-4280): projectile texture 238, `miscCounter`, `Lighting.GetColor` | s1 + lighting | the light sample is not in the snapshot: the colour is NC until plan 68's lighting input (same gap as the mount-54 eyelid) |
| 7e7-h | DrawPlayer_JimsDroneRadio (2056-2066): held item 5451 or 5738, Extra 261 | held type (exists) | cWaist shader is 7g |
| 7e7-i | DrawPlayer_07_LeinforsHairShampoo (398-439) | dust only | no quads: spawns dust with `Main.rand` and `Dust.NewDust`; not a checker item; the dust path (plan 69 7b) decides; NC |
| 7e7-j | DrawPlayer_31_ProjectileOverArm (3889-3895) | drawn projectile `drawLayer` (snapshot v31) | sets `projectileDrawPosition` only (no quads): ported as the index, checked on the held states (7e7-m) |
| 7e7-k | DrawPlayer_MakeIntoFirstFractalAfterImage (4282-4301) | the fractal clone (Main.cs 39095) | the colour pass is literal and ported; its input (the visual clone of the final-fractal projectile) is 7g (933/1100) |
| 7e7-l | brackets `extra_MountPlus/Minus` (PlayerDrawLayers.cs 30-37) | mount offset (exists) | position shifts only; checked by the mount states |
| 7e7-close | `7e7 status`, `Handoff (after 7e7)`, the 7e7 row | tests | |

Decisions for the user (not invented here):
1. `Main.mouseTextColor` (36_CTG colour and scale): a client UI clock. Option A: a snapshot value; option B: a fixed stand-in; option C: leave CTG as NC.
2. `Main.rand` in 07_LeinforsHairShampoo: which stream the dust uses (the client's UnifiedRandom, per VALIDATION_RULES).
3. The light sample for 38_EyebrellaCloud (`Lighting.GetColor`): waits for plan 68.

### 7e7-s1, 7e7-a, 7e7-b status (2026-12-10): snapshot v30, 04 and 34 (electrified), 35 (ice barrier)

- Snapshot v30 (`PlayerSnap` and `NativePlayerSnap`, appended last): `electrified`, `iceBarrier`, `iceBarrierFrame`, `ownedLargeGems`, `setForbidden`, `setForbiddenCooldownLocked`, `eyebrellaCloud`, the beetle flags, `beetleOrbs`, `beetleFrame`, `beetlePos[3]`, `beetleVel[3]`. Grouped in `trs_present::player_overlay::PlayerOverlay` (`from_snap`, `write_snap`). Layout ok (`player=1372/1372 version=30`); `[SIM] snapshot sweep ... mismatches 0` (oracle run `reports/tmp-7c/oracle-7e7s1.txt`; the first run used a stale `libterraria_rs.so` and failed the layout check, which is why the release library was rebuilt before the oracle rerun).
- Probe: 10 states appended (`electri0`..`electri30`, seven miscCounter values; `iceBarrier0`/`5`/`11`). The `[draw-misc]` line carries the overlay keys. Total 1278 states; two vanilla runs `7e7s1a` and `7e7s1b`: record and sweep logs byte-equal (`cmp`).
- Checker (`reports/tmp-7c/probe-player/check-7e7s1a.json`): `states=1278 pass=1278 fail=0`; `snapshot round trip: states=1278 equal=1278`; `body states=1278 pass=1247 fail=0 not_comparable=28 no_record=3`; `head states=1278 pass=1278 fail=0 not_comparable=0 no_record=0`; `"status": "FAIL"` count 0.
- Quads per layer (comparable states): `DrawPlayer_04_ElectrifiedDebuffBack` 8 of 8; `DrawPlayer_34_ElectrifiedDebuffFront` 6 of 6; `DrawPlayer_35_IceBarrier` 3 of 3. Shader rows are the same counts (the dye step is 7g).
- Electricity colour: `colorElectricity` is the constant (255, 255, 255, 100) (PlayerDrawSet.cs 456): not an input.
- Not yet: 05, 05_2, 36, 37, 38, JimsDroneRadio, 07 (dust only), 31 (index only), the fractal afterimage (see the 7e7 slices table).

### 7e7-c, 7e7-d, 7e7-e, 7e7-f, 7e7-h, 7e7-l status (2026-12-10): 05, 05_2, 36 (CTG), 37 (beetles), JimsDroneRadio, the mount brackets

- Ported (`trs_present::player_overlay`, wired in `player_body.rs` `body_call_order` and `body_fn`): `DrawPlayer_05_ForbiddenSetRing` (PlayerDrawLayers.cs 280), `DrawPlayer_05_2_SafemanSun` (349), `DrawPlayer_36_CTG` (4051), `DrawPlayer_37_BeetleBuff` (4130), `DrawPlayer_JimsDroneRadio` (2056), and the mount brackets `extra_MountPlus`/`extra_MountMinus` (`mount_plus`/`mount_minus`: `Position.Y` shifts by `(int)mountOffSet / 2`; they bracket `26_SolarShield` in vanilla's order, 25, MountPlus, 26, MountMinus, which the body order had not modelled).
- Probe: 20 states appended (`forbidden0`, `forbiddenM150`, `forbiddenM75`, `forbiddenLocked`, `forbiddenHead238`, `safemanHead238`, `safemanHead238M0`, `safemanMount55`, `safemanMount61`, `beetleOff1`, `beetleDef3`, `beetleNone`, `drone5451`, `drone5738`, `droneAnim`, `gems1`, `gems3M150`, `gemsAll`, `solarMount` (mount 6, offset 8), `solarMountCart` (mount 55)). Total 1298 states. The `mouseTextColor` input is the existing field (`BodyDraw.mouse_text_color`: the client's stand-in, the probe's value in the checker): no new input.
- Vanilla runs `7e7la` and `7e7lb`: record and sweep logs byte-equal (`cmp`).
- Checker (`reports/tmp-7c/probe-player/check-7e7la.json`): `states=1298 pass=1298 fail=0`; `snapshot round trip: states=1298 equal=1298`; `body states=1298 pass=1268 fail=0 not_comparable=27 no_record=3`; `head states=1298 pass=1298 fail=0 not_comparable=0 no_record=0`; `"status": "FAIL"` count 0.
- Quads per layer (comparable states; shader rows the same): 04 8 of 8; 05 25 of 25; 05_2 5 of 5; 34 6 of 6; 35 3 of 3; 36 CTG 11 of 11; 37 beetles 24 of 24; JimsDroneRadio 2 of 2; 25_Shield 132 of 132; 26_SolarShield 5 of 5 (the two mounted states carry one each, `mountPlayerOffset` 8, so the bracket is exercised).
- Not comparable now: 27 (was 28): the 05_2 state on head 239 is comparable; the rest are the 7e5/7e6 reasons plus `head276`, which needs 38.
- 36 CTG: its colour and scale read `mouse_text_color`, a client UI value. The client keeps the stand-in (the pre-existing decision, `players.rs`), so the CTG gems on the client use that stand-in until the user decides the source; the checker checks them against the probe's value only.
- Not ported (with reasons): `DrawPlayer_38_EyebrellaCloud` (`Lighting.GetColor` at the player's top; the snapshot has no light sample, plan 68; listed in `BODY_LAYERS_NOT_PORTED`, so state `head276` is NC).

## 7e7 status (2026-12-10, close-out): overlays ported where the inputs exist; the rest listed with reasons

Commits: 1a245d9 (the slices table), 7891f2f (snapshot v30, 04, 34, 35), b789c36 (05, 05_2, 36, 37, JimsDroneRadio, the mount brackets). No client wiring was added: the new layers run in the body path that `players.rs` already runs behind `TRS_PLAYERS=1` (flag off: nothing runs), and the overlay inputs reach the client through the snapshot feed.

Checker at the final tree (`reports/tmp-7c/probe-player/check-7e7la.json`, from the two identical vanilla runs `7e7la` and `7e7lb`, byte-equal record and sweep logs):
- `states=1298 pass=1298 fail=0`
- `snapshot round trip: states=1298 equal=1298`
- `body states=1298 pass=1268 fail=0 not_comparable=27 no_record=3`
- `head states=1298 pass=1298 fail=0 not_comparable=0 no_record=0`
- `"status": "FAIL"` count 0
- Server: `[SIM] layout ok ... player=1372/1372 version=30` and `[SIM] snapshot sweep: ticks 718, rows 13348, ..., player rows 599, mismatches 0` (`reports/run-server-492728.log`).

Quads per layer (comparable states; the `(shader)` rows match): `DrawPlayer_04_ElectrifiedDebuffBack` 8 of 8; `DrawPlayer_34_ElectrifiedDebuffFront` 6 of 6; `DrawPlayer_35_IceBarrier` 3 of 3; `DrawPlayer_05_ForbiddenSetRing` 25 of 25; `DrawPlayer_05_2_SafemanSun` 5 of 5; `DrawPlayer_36_CTG` 11 of 11; `DrawPlayer_37_BeetleBuff` 24 of 24; `DrawPlayer_JimsDroneRadio` 2 of 2; `DrawPlayer_26_SolarShield` 5 of 5 (the mount bracket is exercised: `mountPlayerOffset` 8); `DrawPlayer_25_Shield` 132 of 132.

Tests (`cargo test --release -q -p trs_present -p trs_client -p trs_world`): trs_present 262 passed, trs_client 35 passed, trs_world 50 passed; 0 failed (the other test targets run 0 tests).

Layer status, the registry against `body_fn` (script run 2026-12-10):

| Layer | State | Reason |
|---|---|---|
| 04, 34 electrified debuff | ported, checked | snapshot v30 |
| 05 forbidden set ring, 05_2 Safeman sun | ported, checked | |
| 35 ice barrier | ported, checked | |
| 36 CTG | ported, checked on the probe's `mouseTextColor`; client uses the existing stand-in | the colour is the client UI value (`mouse_text_color`, see decisions) |
| 37 beetle buff | ported, checked | |
| JimsDroneRadio | ported, checked | |
| extra_MountPlus / extra_MountMinus | ported as `mount_plus`/`mount_minus` (position shift), checked through 26 | the bracket was missing from the body order before this step |
| 31 ProjectileOverArm | ported, checked as the index (7e7-m) | snapshot v31 `heldProjDrawLayer`; the layer queues no quads. The held projectile itself is drawn through DrawProjDirect (the 7d projectile path, record lines `EntitySpriteDraw`), not by this layer |
| 07 LeinforsHairShampoo | not ported (dust only, no quads) | it spawns dust with `Main.rand` (the client's own stream per VALIDATION_RULES) and a shampoo dye shader; the dye is 7g |
| 38 EyebrellaCloud | not ported (listed in `BODY_LAYERS_NOT_PORTED`; state `head276` is NC) | `Lighting.GetColor` at the player's top; the snapshot has no light sample: plan 68 |
| MakeIntoFirstFractalAfterImage | not ported | a colour pass over the visual clone of the final-fractal projectile (Main.cs 39095): the clone path is 7g (`FinalFractalHelper`, projectiles 933/1100) and the probe emits no clone |
| Selection glow | nothing to port | vanilla has no `DrawPlayer_ItemOutline` player layer (searched PlayerDrawLayers.cs and PlayerDrawSet.cs) |
| Afterimages and advanced shadows | not ported beyond the mount trail (7e6-e) | `LegacyPlayerRenderer.DrawPlayer` re-draws the player with `shadow` 0.5 and up (renderer 278-430); the probe draws shadow 0 only; the layers return for shadow != 0 except the ones that draw there |
| DrawPlayer_RenderAllLayers | 7g | the pixel-shader pass of the head list |
| Dye and armour shaders | 7g | the `cX` dye ids are copied, the shader step is not |

Decisions for the user (none invented in code):
1. `Main.mouseTextColor` (CTG colour and scale, `BodyDraw.mouse_text_color`): the client's value is the existing stand-in in `players.rs`. Option A: a snapshot field read from the server's UI state (the server has no UI); option B: a fixed value; option C: keep the stand-in and accept CTG gem colours on the client as approximate. The checker uses the probe's value.
2. `Main.rand` of 07 (dust): the client's own `UnifiedRandom` stream, per VALIDATION_RULES; confirm before the dust call is written.
3. `Lighting.GetColor` for 38: plan 68 (lighting input).
4. The shimmer helper `LiquidRenderer.GetShimmerGlitterColor` (front 12, back 36): still open from 7e5; it blocks the glitter quads.

Stand-ins (listed): `mouse_text_color` (client stand-in, see 1), `liquid_alpha` (`players.rs`, from 7e6: the fishron's liquid colour; real value with plan 68). No new client clock or local-player value was added.

Not comparable (27 states; the reasons are the checker's own): 6 mount-54 eyelid states (`mount54`, `mtall54`, `velBow`, `velSwing`, `velTorch`, `velMusket`: lighting, plan 68); 7 held-backpack states (`heldbp*` and `turtle`: vanilla emits no quads in the probe, 7e5-s3); 11 wing states (`wing823`, `wing3924`, `wing4730`, `wing5586`, `wing6140` and their `wingAir` twins: wing 11 gFade clamp, 38 shadowPos trail, 40 particle offset, 47 chicken bones glow, 51 Luna glow, 45 starboard trail; all 7e5 open items); `back5355` (back 36 shimmer glitter) and `front5355` (front 12 shimmer glitter: `LiquidRenderer.GetShimmerGlitterColor`); `head276` (38 eyebrella, plan 68). The 7e6 leftovers in its handoff (queen slime, `TryPettingMount` input, the front accessory in the neck layer on mount 54, the head 269 front shoulder on mount 54) are unchanged.

## 7e7-m status (2026-12-10): DrawPlayer_31_ProjectileOverArm as the projectile index

Snapshot v31 adds `heldProjDrawLayer` (`Main.projectile[heldProj].drawLayer`, -1 when no projectile is held; C# `NativePlayerSnap.HeldProjDrawLayer`, Rust `PlayerSnap.held_proj_draw_layer`). The layer sets `projectileDrawPosition` to the draw cache count at its call when `SelectedDrawnProjectile` is set, shadow is 0 and `drawLayer == 8`; the port's `draw_31_projectile_over_arm` does the same, with `layers_before + cache.len()` as the count. The recorder writes the count per state as `{"proj31":{"start":N}}` (`DrawRecorder.LayerEnd`, from `LayerStart`), so the checker compares the port's index with vanilla's real cache count.

Non-vacuous: two new probe states put a held projectile (slot 900) into the player: `projL8` (drawLayer 8: vanilla index 25, the port 25) and `projL7` (drawLayer 7: no index, -1 both). In `projL8` vanilla draws the held projectile as `EntitySpriteDraw` record lines (Projectile_1, dst 417,326), the 7d projectile path. The layer itself queues no quads, so its quad count is 0 of 0.

- Checker (`reports/tmp-7c/probe-player/check-7e7m.out`): `states=1300 pass=1300 fail=0`; `snapshot round trip: states=1300 equal=1300`; `body states=1300 pass=1270 fail=0 not_comparable=27 no_record=3`; `head states=1300 pass=1300 fail=0 not_comparable=0 no_record=0`; `"status": "FAIL"` count 0.
- Layer 31: quads 0 of 0; index `DrawPlayer_31_ProjectileOverArm (index)` 1270 of 1270 (comparable states).
- Probe: two vanilla runs `7e7m-a` and `7e7m-b`: `cmp` byte-equal for the sweep log and the record.
- Server: `[SIM] layout ok: ... player=1376/1376 version=31`; `[SIM] snapshot sweep: ticks 718, rows 13348, trail rows 0 (projectile 0), trail points 0, player rows 599, mismatches 0` (`reports/run-server-506920.log`). The first sweep used a stale `libterraria_rs.so` (version 30 against the v31 host); `cargo build --release -p terraria_rs` alone refreshed it.
- Tests (`cargo test --release -q -p trs_present -p trs_client -p trs_world`): trs_present 262 passed, trs_client 35 passed, trs_world 50 passed; 0 failed.
- Unchanged: the 27 not-comparable states, and the open items of the 7e7 handoff except 31.

## Handoff (after 7e7)

- Code: `rust/crates/trs_present/src/player_overlay.rs` (the `PlayerOverlay` group, the layers 04, 05, 05_2, 34, 35, 36, 37, JimsDroneRadio); `player_body.rs` (`body_call_order`, `body_fn`, `mount_plus`/`mount_minus`, `BODY_LAYERS_NOT_PORTED` with 38); `player_debuff.rs` (`body_debuff_anchor` made `pub(crate)`); feed and input in `player_feed.rs`, `player_drawset.rs`; snapshot v30 in `rust/crates/terraria_rs/src/sim/snapshot.rs` and `csharp/common/PortDiag/SimHost.cs`.
- Probe and checker: `csharp/spike/headless/DrawRecordProbe.cs` (states 1268 to 1300; the `[draw-misc]` line carries the overlay keys); `rust/crates/trs_present/examples/player_drawset_check.rs` (`overlay_of`).
- Open items, each with its reason (see the table above): 38 eyebrella (plan 68 lighting); 07 dust (7g dye and the decision on the dust stream); fractal afterimage (7g clone path); afterimage and advanced-shadow passes (shadow != 0 draws are untested; the probe is shadow 0 only); the shimmer helper (7e5, blocks front 12 and back 36); the mount-54 lighting states (plan 68); the 7e6 leftovers.
- Decisions the user owns: the `mouseTextColor` source (CTG on the client), the dust random stream (07), the lighting input (38), the shimmer helper.
- Next: 7f and 7g per the plan order, after the user's go.

## 7e leftovers status (2026-12-10): the four items the user ordered after 7e7

Order and gates as the user set them: each item committed when it PASSes; the checker's `"status": "FAIL"` count stays 0; NC shrinks only where the quads are truly equal.

### 1. Shimmer glitter, front 12 and back 36 (7e8-s1): done

- Port: `trs_world::draw::liquid::shimmer_glitter_color_at(top, x, y, time)` (the `LiquidRenderer.GetShimmerGlitterColor` of LiquidRenderer.cs 766-776 with the clock as a parameter; the liquid pass keeps its still-frame call through `shimmer_glitter_color`). `trs_present::player_body::glitter_strip_colour` is `GetImmuneAlpha(glitter, shadow) * colorArmorBody.A / 255`.
- Quads: back 36 in `player_back.rs` (PlayerDrawLayers.cs 630-650: the full frame, GlowMask 332, `cBack`); front 12 in `player_acc.rs` `front_part` (3930-3950 and 3978-3994: the half frame, GlowMask 331, `cFront`, both halves).
- Clock: `BodyEnv::time_for_visual_effects` (f64) from the server's `WorldSnap::time_for_visual_effects` in `trs_client/src/players.rs`. No new client clock and no snapshot bump (the field exists since v5).
- Probe: the draw-input line carries `timeForVisualEffectsBits` (the double bits of `Main.timeForVisualEffects`); the checker reads it.
- Finding (vanilla evidence): `new Color(Vector4)` truncates each channel (`(byte)(v * 255)`); round-half-even gave 128 where vanilla has 127 (front5355, back5355). The glitter helper now truncates. The liquid pass calls the same helper, so its shimmer colours also change by one unit where the old rounding was off. `trs_world` tests pass (50).
- Stand-in left (not in this item): the liquid pass's shimmer still uses `TIME_FOR_VISUAL_EFFECTS = 0.0` (`trs_world/src/draw/liquid.rs`), a pre-existing liquid stand-in. The player glitter uses the server's clock.
- Checker (probe `7e8a`, `reports/tmp-7c/probe-player/check-7e8a.out`): `states=1300 pass=1300 fail=0`; `snapshot round trip: states=1300 equal=1300`; `body states=1300 pass=1272 fail=0 not_comparable=25 no_record=3`; `head states=1300 pass=1300 fail=0 not_comparable=0 no_record=0`; `"status": "FAIL"` count 0.
- Quads (comparable states): `DrawPlayer_10_BackAcc` 35 of 35 (shader rows 35 of 35); `DrawPlayer_32_FrontAcc_FrontPart` 21 of 21; `DrawPlayer_32_FrontAcc_BackPart` 21 of 21. `front5355` and `back5355` are comparable and equal per quad.
- Tests: `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 262, 35 and 50 passed, 0 failed.

### 2. Main.mouseTextColor (7e8-s2): carried as a server snapshot field, done

- Vanilla source: `Main.mouseTextColor` (Main.cs 1760) advances in `DoUpdate_AnimateCursorColors` (Main.cs 18412-18422: a byte add of +1 or -1, turned at 255 and at 190; first value 0). It is called from `DoUpdate` (Main.cs 17338), the XNA `Update` path, in the same block as `timeForVisualEffects` (17356). The dedicated server calls `Update()` while clients are connected (csharp/server/PortDiag/Oracle.cs 60), so the server runs the update; the server's value is vanilla's value at the tick. The snapshot therefore carries it as vanilla holds it after the tick's update, the same way as `timeForVisualEffects`. No server stand-in and no new client clock.
- Snapshot v32: `WorldSnap::mouse_text_color: u8` (appended last; Rust `snapshot.rs`, C# `NativeWorldSnap.MouseTextColor` in `SimHost.cs`, published from `Main.mouseTextColor`; `SimSnapshotSweep.cs` compares it at each tick). Layout ok: `world=55/55 player=1376/1376 version=32`; `[SIM] snapshot sweep: ticks 718, rows 13348, ... player rows 599, mismatches 0` (`reports/run-server-515440.log`, oracle run `reports/tmp-7c/oracle-7e8s2.txt`, `run-config` in `reports/tmp-7c/oracle-7e8s2.log`).
- Client: `BodyEnv::mouse_text_color` from `snap.world.mouse_text_color` in `trs_client/src/players.rs`; `player_body_feed.rs` reads it in both colour inputs (the stand-in `0` is gone from the body path).
- Probe: the mouse value now varies per state (`Main.mouseTextColor = (byte)((si * 37) % 256)` in the sweep loop; labels and seeds unchanged), so the CTG gems and the armour tints see more than one value (before this, every state had 222).
- Checker: the value goes through a snapshot round trip (`mouse_text_via_snapshot`: the probe's byte is packed into `WorldSnap`, copied as bytes and read back) before it reaches the colour input and `BodyEnv`. The probe's value is no longer read as a special case.
- Checker (probe `7e8ba`, `reports/tmp-7c/probe-player/check-7e8b.out`): `states=1300 pass=1300 fail=0`; `snapshot round trip: states=1300 equal=1300`; `body states=1300 pass=1272 fail=0 not_comparable=25 no_record=3`; `head states=1300 pass=1300 fail=0 not_comparable=0 no_record=0`; `"status": "FAIL"` count 0. `DrawPlayer_36_CTG` 11 of 11 (shader 11 of 11) with the varied values.
- Probe determinism: two vanilla runs `7e8ba` and `7e8bb`: `player-sweep-*.log` and `player-record-*.jsonl` byte-equal (`cmp`).
- Tests: `cargo test --release -q -p trs_present -p trs_client -p trs_world`: 262, 35 and 50 passed, 0 failed; `terraria_rs --lib sim::snapshot`: 5 passed.
- Stand-ins still open (not in this item, same vanilla value): `MouseTextPulse` tickers kept by the client in `trs_client/src/npcs.rs`, `projectiles.rs`, `background.rs` (`mouse_text_color: 0`), `effects.rs`. They run their own per-frame pulse instead of the snapshot value. Moving them to the snapshot is the same change; not done here because the user's item named `players.rs`.

### 3. Shampoo layer 07 dust (7e8-s3)

Ported: `DrawPlayer_07_LeinforsHairShampoo` (PlayerDrawLayers.cs 398-439). It queues no quads; it spawns dust (type 204, alpha 150, scale 0.3, fadeIn 1, velocity times 0.1, noLight, shader = the dye id) in three branches, each with its `Main.rand` draw in vanilla's order (branch a `Next(20)` is drawn before `!hatHair`, branch b `Next(40)` always, branch c `Next(15)` only when the velocity is not zero and the back hair draws). The gate is vanilla's line 400, with `hair_settings` for the hair flags and `Main.rgbToHsl(colorHead).Z` (the port's `hsl_lightness`).

- Code: `rust/crates/trs_present/src/player_shampoo.rs` (the layer, `BodyDust` trait, `hsl_lightness`). Wired in `player_body.rs`: `body_call_order` (after 06_WebbedDebuffBack, before `bracket:TorsoMinus`, the vanilla table order of `player_layer_table.rs`), `body_fn`, `BodyEnv::dust` (`Option<&mut dyn BodyDust>`), `BodyDraw::{leinfors_hair, dust_cache}`.
- `dust.rs`: `new_dust` and `new_dust_type_tweaks` are generic over a `DustRandom` trait (`draw_max`, `draw_range`), implemented for both stream types. The body's stream is `terraria_rs::unified_random::UnifiedRandom` and the dust port's is `trs_world::rng::UnifiedRandom`; the same draws, the body's own stream, no conversion. Callers of `new_dust` are unchanged.
- Inputs: `PlayerDrawInput::leinfors_hair` (from `PlayerSnap::leinfors_hair`, snapshot v33), `full_hair`/`hat_hair`/`back_hair_draw`/`draws_back_hair_without_headgear` from `hair_settings`, `head`, `hair`, `face`, `face_head`, `shadow`, `grav_dir`, `direction`, `velocity_x`, `width`/`height` (Size), `position`, `color_head`, `copied.lein_shampoo`.
- Snapshot v33: `PlayerSnap::leinfors_hair: u8` appended last (`rust/crates/terraria_rs/src/sim/snapshot.rs`); C# `NativePlayerSnap.LeinforsHair` and `SimHost.SnapVersion = 33` (`csharp/common/PortDiag/SimHost.cs`). Server: `tools/build-server.sh` (exit 0, errors=0), then `SIM_SNAPSHOT_SWEEP=1 SIM_LIVE=1 SIM_EFFECTS=1 ORACLE_SLOT=1 tools/run-oracle-server.sh The_Dope_Base reports/tmp-7c/oracle-7e8s3.txt 600`: `[SIM] layout ok: input=35/35 sync=30/30 effect=107/107 entity=195/195 world=55/55 trailRow=13/13 trailPoint=13/13 player=1377/1377 version=33` and `[SIM] snapshot sweep: ticks 718, rows 13348, trail rows 0 (projectile 0), trail points 0, player rows 599, mismatches 0` (`reports/run-server-522134.log`, `run-config` slot 1).
- Client wiring: `PlayerLayer::draw_body` takes the dust sink; `main.rs` builds it with `Effects::body_dust(v, px)` (a `BodyDustSink` over the effects' `DustPool` and a `NativeWorld` of the view, `effects.rs`), so the shampoo dust joins the pool the effects draw (`TRS_DUST=1`). The sink's `AddLight` calls are not forwarded (the dust is `noLight`; the spawn makes none). With the effects off there is no pool: the layer records `unported` and spawns nothing (stand-in, the body's quads are unaffected). The client path's dust is not checked by the headless probe; the checker runs the port with its own pool.
- Shader: the dust's `shader` is `Some(cLeinShampoo)` (`None` for 0), the dye is not applied (7g). The probe prints `shader=-1` for null, the id when `GameShaders.Armor.GetSecondaryShader(cLeinShampoo, p)` is the dust's shader, `-2` otherwise. Every probe state has `cLeinShampoo` 0, so only the null path is exercised by the sweep.

Probe (`csharp/spike/headless/DrawRecordProbe.cs`):
- States appended after `projL7` (labels and seeds of the earlier states unchanged): `lein<hair>v<vel>` (hair 51-55 and 12, velocity 2, -3, 0), `leinDir`, `leinGrav`, `leinHat`, `leinHatGrav`, `leinFull`, `leinB0-29` (back hair with velocity), `leinH0-14` (hat, velocity), `leinG0-14` (reversed gravity). 1383 states in all (was 1300). The hat item is the first item whose `headSlot` is 13 (`ShampooHeadId`).
- The dust is read after the body draw of each state with a second run of the layer: `ProbeShampooDust` makes a fresh stream seeded with the state's seed, runs `BoringSetup` (as the draw does, so the debuff dust stays as in the draw), sets `Position` to the world position (`player.position + netOffset`, as vanilla's `LegacyPlayerRenderer` 299-305: the draw's own `pos` is screen-relative and puts every spawn off the screen, so `NewDust` returns the dummy), runs `DrawPlayer_extra_TorsoPlus` and then `DrawPlayer_07_LeinforsHairShampoo`, and prints the entries the layer added (`BoringSetup`'s own debuff dust is excluded). `Main.dust` is cleared before it; the draw's own stream and dust are restored. `DrawRecorder.Suspend` covers the call.
- Lines: `[draw-dust-n] player <label> n=<count> base=<x bits>:<y bits>` (every state) and `[draw-dust] player <label> idx=.. type=.. pos=<x bits>:<y bits> vel=.. scale=<hex> alpha=.. color=<packed> fadeIn=<hex> noLight=.. shader=..`. `[draw-misc]` carries `leinforsHair=`. The run script `reports/tmp-7c/bin/run-player-probe.sh` now passes the two dust lines into the sweep log (new file and `mv`).
- Build: `bash tools/build-draw-probe.sh` (exit 0, errors=0); copied to `reports/tmp-7c/probe-player/`.
- Runs `7e8sa` and `7e8sb`: `cmp player-sweep-7e8sa.log player-sweep-7e8sb.log` and `cmp player-record-7e8sa.jsonl player-record-7e8sb.jsonl`: both byte-equal (`CMP_EQUAL`). Dust spawns in the sweep: 7 spawns in 6 states (`n=1` in 5 states, `n=2` in `leinG1`), all in the back-hair and reversed-gravity states; no hat-branch spawn occurred (`leinH*`, `leinHat*` spawned none), so branch b is covered by the port's arithmetic and the probe's gate only, not by a spawn.

Checker (`rust/crates/trs_present/examples/player_drawset_check.rs`):
- `load_dust` reads the `[draw-dust-n]` and `[draw-dust]` lines; `body_check` runs layer 07 with a `ShampooDustSink` (a fresh 6000-slot `DustPool`, the probe's screen (6000, 4500) 800 x 600, a stand-in world with no tiles and white light), at the probe's world base moved by the torso offset (`base.y + torso_offset`, the probe's order), and compares each spawn with its line: index, type, position, velocity, scale, fadeIn, alpha, colour (packed), noLight and shader, float bits exact; the count must match. Layer `DrawPlayer_07_LeinforsHairShampoo (dust)`: a state is comparable when the probe recorded the layer (every state), and equal when all fields match.
- Checker output, `reports/tmp-7c/probe-player/check-7e8sa.out` (from `player-sweep-7e8sa.log` and `player-record-7e8sa.jsonl`):
  - `states=1383 pass=1383 fail=0`
  - `snapshot round trip: states=1383 equal=1383`
  - `body states=1383 pass=1355 fail=0 not_comparable=25 no_record=3`
  - `head states=1383 pass=1383 fail=0 not_comparable=0 no_record=0`
  - `body layer DrawPlayer_07_LeinforsHairShampoo (dust): quads equal 1355 of 1355 (comparable states only)`
  - `"status": "FAIL"` count in `check-7e8sa.json`: 0
- Before this step (`7e8ba`, the same checker): body `pass=1272 fail=0 not_comparable=25 no_record=3`, states 1300. The 25 not-comparable states are the same 25 as before (mount-54 eyelid, the wings, `head276` (38), `wing*`); the three `no_record` states are unchanged.

Tests (`cargo test --release -q -p trs_present -p trs_client -p trs_world`): trs_present 262 passed, trs_client 35 passed, trs_world 50 passed, 0 failed. `cargo test --release -q -p terraria_rs --lib sim::snapshot`: 5 passed.

Validation: the VALIDATION_RULES.md row dated 2026-12-10 (the shampoo dust's stream is the client's `UnifiedRandom`, an engine-design difference; a player sees different later random outcomes only in rare cases).

Still open or stand-ins:
- The dye (7g): the dust's shader carries the dye id, the colour is not applied. The sweep has no state with a dye, so the non-null shader path is not checked.
- The client's dust exists only when the effects are on (`TRS_DUST=1`); the client path is not exercised by any test here (no play test, per the rules).
- The probe's shampoo dust is a second run of the layer, not the draw's own run (the draw's `DrawDataCache`/`DustCache` is not reachable from outside `PlayerRenderer.DrawPlayer`); the checker and the probe agree on the same stream, the checker is the test of the port.
- `BoringSetup`'s own debuff dust (PlayerDrawSet.cs 993-1117) is not ported; the probe's draw passes a screen-relative position, so those spawns are the dummy and draw nothing in the probe. In a real client they would draw from the stream before the shampoo layer, so the shampoo's random draws would shift in those states. Not covered by this step.
- Branch b (hat, `Next(40)`) has no spawn in the sweep.

### 4. Lighting input: eyebrella 38, mount-54 eyelids, baby bird 137 (7e8-s4)

The three layers that read a light sample at a player-relative point, with the light from the port's own light map on the client (plan 68's presented `LightView`, the same map the world draws with), and the probe's vanilla value as the checker's input.

Code (the port):
- `BodyEnv::light: Option<&dyn Fn(i32, i32) -> [f32; 3]>` (`player_body.rs`): the raw engine vector at a tile (`ILightingEngine.GetColor`, before the brightness). `None`: the three layers record why and draw nothing (no stand-in value).
- `BodyDraw::mounted_center` (`player_body.rs`), taken from `input.mount` at `from_setup`. It is kept apart from `b.mount` because the mount draws `std::mem::take` `b.mount` while they run (the first checker run read a zero centre through `b.mount`).
- `player_colour::lighting_get_color` (`Lighting.GetColor` of the raw vector: times 1.2, times 255, clamped, as `LightView::color`); `player_colour::color_clamped` (existing) for `GetColorClamped`.
- 38 EyebrellaCloud: `player_overlay::draw_38_eyebrella_cloud` (PlayerDrawLayers.cs 4157-4206). The sample tile is `(Top + (0, -30)) / 16` with `Top = (position.X + width / 2, position.Y)` (Entity.cs 86). Three quads on `Images/Projectile_238` (two orbiting at `color2 * 0.65`, one centre at `color2`), colour `min(GetColor.RGB, 170)`, alpha 100. Added to `body_call_order` after 37 and to `body_fn`; `BODY_LAYERS_NOT_PORTED` is empty.
- Mount-54 eyelid: `player_head::the_face_mounted`, the branch for a head other than 288. Colour `GetImmuneAlpha(GetColorClamped(MountedCenter / 16, (158, 92, 67)))`, frame `eye_frame`. The head 288 branch is unchanged (black, frame 2). For other mounts the colour is the head colour (`colorHead`).
- 21_Head babyBird: `player_head::draw_baby_bird`. The block was inside the head-137 jack-hat block; vanilla's `if (!babyBird) return;` (2487) is at function level, so the bird now draws after the armour for every head (called at the end of `head21_body`). Colour: the armour head colour; mounts 52 and 54 `GetImmuneAlphaPure(GetColorClamped(MountedCenter / 16, White))`. Offsets as 2487-2513 (mount 52: `(0, 6) * Directions`; mount 54: `ApplyHeadOffsetFromMount` plus `(-2, 2) * Directions`); Extra 100 with the body frame at Y 0.

Wiring:
- Client (`trs_client`): `players.rs` `draw_body(..., light: Option<&LightView>)` builds the closure from `LightView::light`; `main.rs` passes `v.env.light.as_ref()` (the view's presented map). Nothing in the snapshot changed: the sample is the client's own light map, no client clock or local-player value is invented. No snapshot bump; no server build.
- Checker (`player_drawset_check.rs`): `[draw-light]` parsed into `DustRecs::light`; `light_fn_of` gives the probe's raw vector at the two tiles (`top`/`topVec`, `mount`/`mountVec`); any other tile reads zero. The checker also checks the derivation: `lighting_get_color(topVec)` against the probe's `topBytes`, and `color_clamped(mountVec, White / (158,92,67))` against `mountWhite` / `mountMaroon`.

Probe (`csharp/spike/headless/DrawRecordProbe.cs`):
- `[draw-light] player <label> top=tx:ty topVec=.. topBytes=r:g:b:a mount=mx:my mountVec=.. mountWhite=.. mountMaroon=..` per state: vanilla `Lighting.GetColor(Point)` (top), `Lighting.GetColorClamped` (mount, both old colours), and the raw engine vectors (`ProbeRawLight`).
- Five states appended after `leinFull`, at the end of the list (earlier labels and seeds unchanged): `bird` (`babyBird` only), `birdH137` (head 137), `birdM52` (mount 52), `birdM54` (mount 54), `birdM54H137`. The probe had no state with `babyBird` before (`babyBird=1` count was 0), so the bird was unverified until these.
- The state count is 1388 (was 1383).
- Run script `reports/tmp-7c/bin/run-player-probe.sh`: the sweep-log whitelist now includes `^[draw-light]` (new file and `mv`). The first two runs (`7e8s4a`, `7e8s4b`) were made before the bird states; the sweep logs were rebuilt from the slice logs with the same extraction (the whitelist change only), then the run was repeated with the final probe: `7e8s4a` and `7e8s4b`, `cmp` equal for `player-sweep-7e8s4{a,b}.log` and `player-record-7e8s4{a,b}.jsonl` (CMP_EQUAL; 1388 `[draw-light]` lines).
- Build: `bash tools/build-draw-probe.sh` exit 0, errors=0. Copied to `reports/tmp-7c/probe-player/`.

Checker (`cargo run --release -q -p trs_present --example player_drawset_check -- ../reports/tmp-7c/probe-player/player-sweep-7e8s4a.log ../reports/tmp-7c/probe-player/check-7e8s4a.json ../reports/tmp-7c/probe-player/player-record-7e8s4a.jsonl > ../reports/tmp-7c/probe-player/check-7e8s4a.out`), final run:
- `light derivation (lighting_get_color, color_clamped vs the probe's Color bytes): equal 4164 of 4164`
- `states=1388 pass=1388 fail=0`
- `snapshot round trip: states=1388 equal=1388`
- `body states=1388 pass=1367 fail=0 not_comparable=18 no_record=3`
- `head states=1388 pass=1388 fail=0 not_comparable=0 no_record=0`
- `"status": "FAIL"` count in `check-7e8s4a.json`: 0.
- Before this item (7e8-s3, the same checker): body `pass=1355 fail=0 not_comparable=25`, head `pass=1383`. The NC states that became comparable: the six mount-54 eyelid states and `head276` (38). The body NC is now the 18 wing and held-backpack states below.

Per-layer quads (comparable states, from the checker and the record):
- `DrawPlayer_38_EyebrellaCloud`: 3 of 3 (and the shader group 3 of 3): the one state `head276`, three quads.
- Mount-54 eyelids: the six states `mount54`, `mtall54`, `velBow`, `velMusket`, `velSwing`, `velTorch` are comparable and PASS, one eyelid quad each (counted from the record, `Images/Player_<skin>_15`). The two bird mount states `birdM54` and `birdM54H137` also carry one eyelid quad each, equal. The eyelid quads sit in the `DrawPlayer_21_Head (face)` group (5444 of 5444) and in `DrawPlayer_23_MountFront` (179 of 179).
- Head 137 baby bird: `Images/Extra_100`, one quad per bird state, five in all (`bird`, `birdH137`, `birdM52` in `DrawPlayer_21_Head`, `birdM54` and `birdM54H137` in `DrawPlayer_23_MountFront`). `DrawPlayer_21_Head (extra)` 15 of 15 (the three head states); all five are comparable and PASS.

Not comparable (18 states, each with the checker's reason):
- 11 wing states (`wing823`, `wingAir823`, `wing3924`, `wingAir3924`, `wing4730`, `wingAir4730`, `wingAir4954`, `wing5586`, `wingAir5586`, `wing6140`, `wingAir6140`): wing 11 gFade clamp; wing 38 shadowPos trail; wing 40 particle y offset (open 1 px mismatch); wing 45 starboard rainbow trail; wing 47 chicken bones glow; wing 51 Luna glow. All open items of 7e5, not light.
- 7 held-backpack states (`heldbp1178`, `heldbp779`, `heldbp5134`, `heldbp1295`, `heldbp1910`, `heldbp4818`, `turtle`): vanilla emits no quads in the probe (open, 7e5-s3), not light.

Stand-ins and open items:
- User decision (the main gap left by this item): the BoringSetup colours (skin, eyes, shirt, armour, and so on, `player_body_feed.rs` `light_eye`/`light_body`/...) still use the white light `[1, 1, 1]` on the client. Only the three layers above read the client's light map. Wiring the same `LightView` into the colour block changes every body colour in dark areas, so it is the user's call and is not part of this item.
- `cMount` (the mount-54 eyelid's dye, vanilla shader `cMount`): the port has no mount dye (the mount draws use shader 0, 7g). The eyelid draws with `skinDye` as the head 288 eyelid already did.
- The mount-54 eyelid colour and the eyebrella use the light map's `[f32; 3]` at the tile, with 1.2 brightness applied in `lighting_get_color`; the derivation is checked against vanilla's bytes (4164 of 4164).

Tests (`cargo test --release -q -p trs_present -p trs_client -p trs_world`): trs_present 262 passed, trs_client 35 passed, trs_world 50 passed; 0 failed.

## 7g3 slices (2026-12-10): the dye shaders, in slices

Measured in `pristine/Terraria` (read only), not taken from the plan's earlier estimate:
- **Armour dye items: 120, not 67.** `Initializers/DyeInitializer.cs` `LoadArmorDyes` binds 68 items directly (60 `ArmorShaderData`,
  6 `ReflectiveArmorShaderData`, 1 `TeamArmorShaderData`, 1 `TwilightDyeShaderData`); `LoadBasicColorDye` binds 4 items per
  call and is called 13 times (1007-1018 and 2874), so 52 more. They use **40 distinct passes**, all `Armor*` or `ColorOnly`
  (`ArmorColored` 27 items, `ArmorColoredAndBlack` 14, `ArmorColoredAndSilverTrim` 13, and the rest one to six each). The
  `MagicMissile`, `MaskedFade`, `WaterProcessor` and similar `GameShaders.Misc` entries are 7g4/7g5, not dyes.
- **Hair items: 12.** 11 `LegacyHairShaderData` (CPU delegates that compute the hair colour, no pass: 1977-1986 and the rest)
  and 1 `TwilightHairDyeShaderData` (3259, pass `ArmorTwilight`). A hair dye is a colour, not a GPU pass, except 3259.
- **The three subclasses read more than the colour.** `ReflectiveArmorShaderData` samples `Lighting.GetSubLight` at four points
  around the entity (the light map: plan 68's client light). `TeamArmorShaderData` reads `player.team` (and the projectile owner).
  `TwilightDyeShaderData` sets `uTargetPosition` from `Main.screenPosition` (the camera: a view value, not a clock).
- **Every ArmorShaderData reads `Main.GlobalTimeWrappedHourly`** (`uTime`). The port's snapshot has `global_time_wrapped_hourly`
  (WorldSnap); no new client clock.
- **The per-draw inputs** (`ArmorShaderData.Apply(entity, drawData)`): `uSourceRect`, `uLegacyArmorSourceRect` (a player's
  `bodyFrame`, sheet 40 x 1120), `uDrawPosition`, `uImageSize0/1`, `uRotation` (negated when flipped), `uDirection` (`entity.direction`),
  and the image in sampler 1 only when `UseImage` is set (`Images/Misc/noise`, `Images/Extra_156`).
- **Which dye applies is decided at draw time** (`DataStructures/PlayerDrawHelper.cs` `SetShaderForData`): the packed id is
  `local + type * 1000` (`ArmorShader` 0, `HairShader` 1, `TileShader` 2, `TilePaintID` 3). A hair-typed id applies the head dye
  `cHead` when `player.head == 0`, else the hair dye. So the port needs this rule, not the packed id alone.
- **Binding by entity kind:** player draws (`Player.cs` 90 call sites, `Mount.cs` 17, `PlayerDrawLayers.cs` 3, `PlayerDrawHelper.cs` 6);
  projectiles (`Projectile.cs` 15 sites, dusts from `GetSecondaryShader(cPet / cLight, player)`, e.g. `Projectile.cs` 24690, 35189);
  dust (`Dust.shader`, the 7b dust draw). **NPCs: none.** `NPC.cs` has no `GameShaders` reference, so an NPC's `entity_shader` is 0
  in vanilla and stays 0 (the NPC shaders of 7g4/7g5 are misc passes, not dyes).
- **The pass maths needs ops the TileShader set lacks.** The PixelShader disassembly (`~/.cache/xnb-shaders/work-7g1b/PixelShader.asm`)
  uses `sincos` 24, `rsq` 17, `lrp` 16, `dp4` 24, `dp3` 3, `pow` 1, `exp` 1, besides the TileShader set (`mul`, `mad`, `add`, `mov`,
  `min`, `max`, `frc`, `rcp`, `cmp`, `abs`, `texld`). `sincos` has constant operands (the ps_2_0 form), see slice b.
- **The plan's sampler-1 decision is not acted on here.** The dyes with `UseImage` bind their noise image as vanilla does (slice e);
  `HorizonClouds` and the dyes without an image keep the open question (what sampler 1 holds when nothing sets it).
- **Probe baseline:** every player probe state has a dye of 0, so the `sh` rows compare 0 with 0 (the packed ids seen: 0 (35,238
  quads), 1 (38), 1000 (1,280: hair dye 0), 1001 (1: no head and no dye)). The dyed states are new probe states (slice f).

| slice | what | files | gate |
|---|---|---|---|
| **a** dye dump and table | An oracle dump of the armour and hair registries from the running game (the 7g2 a pattern, `csharp/server/PortDiag/TreePaintDump.cs`): per item id, the class, the pass name, `uColor`, `uSecondaryColor`, saturation, opacity, the image path, the team/reflective/twilight flags, the legacy hair flag; floats as bit patterns. `tools/gen-dye-table.py` writes the Rust table (generated, not edited). The count is taken from the dump, not from the source text. | `csharp/server/PortDiag/DyeDump.cs` (new), `Oracle.cs` (hook, env `DYE_DUMP=<path>`), `tools/gen-dye-table.py` (new), `rust/crates/trs_present/src/dye_table.rs` (new, generated), `tools/dye-table-status.json` (new) | 120 armour rows and 12 hair rows; every armour pass name is among the 64 of `tools/shader-inventory-status.json` (40 distinct); the floats equal the dump's bits; a rerun is byte-equal |
| **b** CPU reference, the 40 dye passes | `shader_ref.rs`: the ops `dp3`, `dp4`, `lrp`, `rsq`, `sincos`, `pow`, `exp` (exact, as the ps_2_0 definition, `sincos` with its constant operands); the CTAB names map to the per-draw inputs (`uColor`, `uSecondaryColor`, `uSaturation`, `uOpacity`, `uTime`, `uRotation`, `uDirection`, `uSourceRect`, `uLegacyArmorSourceRect`, `uLegacyArmorSheetSize`, `uDrawPosition`, `uImageSize0/1`, `uLightSource`, `uTargetPosition`); a `DyeDraw` struct carries them. The vertex shader of each pass is checked (the object of `VertexShader`) | `trs_present/src/shader_ref.rs`, `trs_present/src/dye_draw.rs` (new), `trs_present/examples/shader_check.rs`, `tools/shader-inventory.py` (CTAB per pass, reused) | all 40 dye passes parse (0 unknown ops); a unit test per new op from its ps_2_0 definition; a negative control (a flipped `lrp` operand or a dropped `uTime`) is caught |
| **c** GLSL and device checks | `tools/gen-pixel-shader-glsl.py` (new; the generator of 7g2 c1, extended for the ops of b) writes `trs_render_vk/shaders/dye/pNN.frag` for the 40 passes, from the disassembly and the CTAB; `build.rs` compiles them with naga; `trs_render_vk/tests/dye_gpu.rs` (new; `TRS_REQUIRE_GPU=1`) renders each pass over a synthetic texture and the dye values of the table, and compares with the CPU reference | `tools/gen-pixel-shader-glsl.py`, `trs_render_vk/shaders/dye/` (generated), `trs_render_vk/build.rs`, `trs_render_vk/tests/dye_gpu.rs` | every pass within one 8-bit step of the CPU reference, 0 pixels beyond; controls (a changed colour, a forced alpha, a moved `uTime`) caught. The `sincos` maths: a documented tolerance if the GPU's own sine differs (written before the first run) |
| **d** renderer side | the per-sprite dye block (the 22 inputs of the table in the draw block, with a size fixed by a layout test); `trs_render::shaders` gets the dye pass ids (`ShaderId::dye(i)`, the registry's next ids after the tile passes); one pipeline per pass; the sprite path is unchanged for `ShaderId::NONE`. The instance-layout choice (widen the instance or add a dye storage buffer) is recorded in the status with the measured draw counts | `trs_render/src/shaders.rs`, `trs_render/src/lib.rs`, `trs_render_vk/src/lib.rs`, `trs_render_vk/shaders/sprite.vert`, the literal sites | `cargo test --release -p trs_render -p trs_render_vk` (layout, ids pinned, 40 pipelines build with naga); flag-off world snapshot `cmp`-equal to `reports/tmp-7c/ws/base.png` |
| **e** image inputs | `UseImage` dyes bind their image in sampler 1 as `ArmorShaderData.Apply` does (`Images/Misc/noise`, `Images/Extra_156`); the sampler is set only for those passes. The open sampler-1 decision is not acted on: no other pass gets a stand-in | `trs_present/src/dye_draw.rs`, `trs_client` texture binding (the dye's texture page, as the other sprites) | device check of the noise dyes against the CPU reference with the same noise texels; the control (the noise replaced) caught |
| **f** player wiring | the packed id of each player draw goes through vanilla's `SetShaderForData` rule (type, `player.head == 0`, `cHead`), then the dye table: a dyed quad carries a `ShaderId` and its dye block (the uniforms of its draw: the body frame, the direction, the rotation). The checker's `sh` rows compare through the new ids (the record's `sh` mapped the same way, not the raw packed value). Probe states with dyes: head, body, legs, mount, hair, cLeinShampoo (the shampoo dust's shader), cMount (the mount-54 eyelid). Behind `TRS_DYES=1` on the client | `trs_present/src/player_body.rs`, `player_head.rs`, `player_overlay.rs`, `player_drawset_check.rs`, `csharp/spike/headless/DrawRecordProbe.cs` (new states, appended), `trs_client/src/players.rs`, `reports/tmp-7c/bin/run-player-probe.sh` (unchanged) | the checker: body and head PASS with the dyed states (the 1388 states stay PASS, the new ones PASS); the shader rows of each layer equal the record's ids through the mapping; the probe run twice with `cmp` equal; flag-off world snapshot identical |
| **g** projectile and dust dyes | projectile draws: `GetProjectileDesiredShader` (7d's blocked dye, `entity_shader` 0 until now) and the dusts of `GetSecondaryShader(cPet/cLight)`: the dye of each dust is applied at its draw (`dust.shader`). NPCs: none in vanilla (recorded, no change) | `trs_present/src/proj_draw.rs`, `dust_draw.rs`, `dust.rs`, `trs_client/src/projectiles.rs` | projectile checker PASS 1092 unchanged (with the dye rows added where a probe state carries a dye); dust draw check unchanged for undyed dusts |
| **h** hair dyes | the hair colour (`GameShaders.Hair.GetColor`) of the 11 legacy delegates: each one's inputs read; the ones whose inputs the snapshot has are ported (statLife, statMana, centre, `Main.time`, the world surface and rock layers, velocity, hair colour, shimmer zone, water style, team); the rest are listed as user decisions: 1980 (coins in the inventory: a local-player value), 1985 (`Main.DiscoR/G/B`: a client clock). 3259 (Twilight hair) goes through slice c's pass | `trs_present/src/hair_dye.rs` (new), `trs_present/src/player_colour.rs`, `csharp/common/PortDiag/SimHost.cs` only if a snapshot field is missing (listed first) | the hair dyes in the probe (`hairDye` states, the 12 items): the lit colour equal to vanilla's `GetHairColor` for each; the two user decisions listed and not decided here |
| **i** close-out | the 7g3 status, the Handoff, the 7g table row (its count corrected from 67 to 120 + 12), the gates on the final tree | plan 69, `PLATFORM_ARCHITECTURE.md` §11 | the gates printed in the report |

**Blocked or decided by the user (not 7g3 work):**
- The sampler-1 decision (what sampler 1 holds when no dye sets it: HorizonClouds and the image-less dyes). Not acted on.
- The coin dye 1980 (`LegacyHairShaderData`, the coins in the player's inventory: a local-player value) and the disco hair 1985 (`Main.DiscoR/G/B`: a client-kept clock; the same open 7d2b item). Listed, not ported as a client value.
- The `TilePaintID` (3) and `TileShader` (2) packed types (the painted doll skin, `TEDisplayDoll`) are the 7g2 paint passes; the player's skin dye uses the type 0 path.
- The Misc passes (`MagicMissile`, `FinalFractal`, `WaterProcessor`, ...), the `Screen`/sky passes and the 24 PixelShader passes that no dye uses: 7g4 and 7g5.
- The six open 7e decisions: not acted on.

## 7g3 a status (2026-12-10): the dye table from the oracle dump, PASS

- **Where the dump runs.** Not on the server: `UseImage` checks `Main.dedServ`, so the server's dye images are null. The dump is
  the probe's `DYE_DUMP=<path>` (`csharp/spike/headless/DrawRecordProbe.cs`, `ProbeDyeDump`): it requests `PixelShader`, runs
  `DyeInitializer.Load()` and reads `GameShaders.Armor` / `Hair` (`_shaderData`, `_shaderLookupDictionary`, and the fields of
  the shader classes) by reflection. Floats are bit patterns. Read-only. Build with `tools/build-draw-probe.sh`, then the dump
  run in the probe folder (`reports/tmp-7c/probe-player`): `DYE_DUMP=<folder>/dye-dump.txt ./Terraria.bin.x86_64 Terraria.exe`.
- **The dump:** `reports/dye-dump/dump.txt` (gitignored, 23,787 bytes). Two runs: `cmp` equal.
- **The generator:** `tools/gen-dye-table.py reports/dye-dump/dump.txt` writes `rust/crates/trs_present/src/dye_table.rs`
  (generated) and `tools/dye-table-status.json` (the counts, the passes, the images; byte-equal on rerun). Checks: the count headers
  equal the rows, indices 1..N in order, every armour pass among the 64 of the PixelShader inventory.
- **Counts (from `tools/dye-table-status.json`, which corrects the earlier text):** 120 armour items: `ArmorShaderData` 112, `ReflectiveArmorShaderData` 6, `TeamArmorShaderData` 1, `TwilightDyeShaderData` 1; 40 distinct passes; `ArmorColored` 26. 12 hair items: 11 `LegacyHairShaderData` (no pass: CPU delegates) and 1 `TwilightHairDyeShaderData` (3259, pass `ArmorTwilight`, image `Images/Misc/noise`). Images: `Images/Misc/noise` in 12 armour rows (and hair 3259), `Images/Extra_156` in 1 (4778).
- **Index.** The armour index is the registry order (1 = item 1007, `ArmorColored`); the packed local id is this index.
- **Gates:** `cargo test --release -q -p trs_present dye_table`: 2 passed. Generator: rerun identical.
- **Not changed:** no renderer, no client, no checker. The flag-off snapshot is untouched by this slice (no runtime code path uses the table yet).
- **Deviation from the slice table:** the table said the oracle would run in `csharp/server/PortDiag/DyeDump.cs`; it runs in the probe
  because the server has no images. The gates are the ones written.

## 7g3 b status (2026-12-10): blocked on the PixelShader constant-table map; the CPU reference not written

**What is measured (the PixelShader disassembly, `~/.cache/xnb-shaders/work-7g1b`):**
- The asm has 70 `technique 0, pass N, state S =` headers: 64 pixel shader bodies (`ps_2_0`) and 6 vertex bodies (`vs_2_0`).
  Of the pixel bodies, 58 are state 0 and 6 are state 1 (the state-1 headers sit on pass numbers 53, 55, 58, 59, 60 and 61,
  which are vertex object ids). The technique's pass blocks name the pixel object (and the vertex object where there is one).
- The effect bytes hold 64 `CTAB` tables (`ps_2_0`; the vertex tables are not `ps_2_0` and are not read).
- The tile method (7g2 b: CTAB k belongs to pass 44 - k, with 45 passes) does not carry over. The four candidate orders
  (file order and object-id order, each forward and reversed) and the rank among pixel objects each leave 47 to 54 of the
  64 pixel bodies with a register read that their CTAB does not name. Matching a CTAB to a body by its exact register set
  leaves 27 bodies with no candidate and 18 with exactly one.
- Example: `ArmorColored` (pixel object 4) reads c0 to c4 as uniforms (c5 and c6 are `def`s). No CTAB holds exactly those
  five float registers; the one that names c0 to c4 (CTAB 47) names `uColor`, `uSecondaryColor`, `uTime`, `uSourceRect` and
  `uImageSize0`, a different set, so the file-order CTAB is not object 4's.

**Why it is blocked (code, not a decision):** the per-object CTAB needs the effect's object table (the fx_2_0 object records,
which name each shader blob and the constant table inside it). `tools/shader-inventory.py` and `tools/tile-shader-ctab.py`
read the CTABs in file order, which works for TileShader only. Without the object-to-CTAB map, no dye pass has its uniform
registers, so the CPU reference (b), the GLSL with named inputs (c) and everything after it cannot be checked.

**Next step (the unblock):** parse the fx_2_0 object table in `PixelShader_fx.fxo` (or take the object-to-blob order from vkd3d's
`-x fx` output), tie each pixel object's blob to its CTAB, and check it as the 7g2 b check did (every read without a `def`
named by its CTAB; the vertex objects of the 40 dye passes; the sampler registers). The working draft
(`dye-pass-ctab-wip.py`) is outside the repo; it is not committed because it fails its own check.

**Done in this stop:** slice a (the dye table, generated and checked). Slices b to i: not started, because b is their input.
No runtime code changed in 7g3 so far; the flag-off path is unchanged by construction.

## 7g3 status (2026-12-10): slice a done; b blocked on the constant-table map; c-i not started

| slice | commit | result |
|---|---|---|
| table | 7fb6aee | written: the measured counts (120 armour, 12 hair, 40 passes), the binding by entity kind, gates, blocked items |
| a dye dump and table | 54d3000, 6f06bd5 | PASS: `DYE_DUMP` probe dump (two runs `cmp` equal), `tools/gen-dye-table.py` writes `trs_present/src/dye_table.rs` (120 + 12 rows, every pass in the 64-pass inventory), 2 unit tests |
| b CPU reference, 40 passes | f371166 | BLOCKED: the 64 `CTAB` tables do not map to the pixel objects by file order, object order, rank or register set (see "7g3 b status"); the tool is not committed |
| c GLSL and device checks | - | not started (needs b's named uniforms) |
| d renderer side | - | not started |
| e image inputs | - | not started |
| f player wiring and probe states | - | not started |
| g projectile and dust dyes | - | not started (the dust's `GetSecondaryShader` path needs d) |
| h hair dyes | - | not started (11 CPU delegates; the coin dye 1980 and the disco dye 1985 need user decisions) |
| i close-out | - | not started |

Gates on the final tree (run in this stop, after slice a; no runtime code changed in 7g3):
- NPC `V1=m1 V2=m2 reports/tmp-7c/bin/check.sh 7g3a`: `types 697; PASS 685; counts {'PASS': 685, 'DRAW': 0, 'NO_PORT_PATH': 8, 'FRAME': 0, 'THROWS': 4, 'UNSTABLE': 0}`
- projectile `V1=m1 V2=m2 reports/tmp-7c/bin/proj-check.sh 7g3a`: `types 1136; PASS 1092; counts {'PASS': 1092, 'DRAW': 0, 'NO_PORT_PATH': 44, 'THROWS': 3, 'UNSTABLE': 0}`
- player `player_drawset_check` on `player-sweep-7e8s4a.log` and the rebuilt `player-record-7e8s4a.jsonl`: `states=1388 pass=1388 fail=0`; `snapshot round trip: states=1388 equal=1388`; `body states=1388 pass=1367 fail=0 not_comparable=18 no_record=3`; `head states=1388 pass=1388 fail=0 not_comparable=0 no_record=0`; `light derivation ... equal 4164 of 4164`; `"status": "FAIL"` count 0. Shader rows: 69 `(shader)` lines, each equal to its quad count in the comparable states.
- BG: `draw PASS 360 / 360 in scope`; `port states 600 PASS 600 FAIL 0`.
- flag-off `world_snapshot` (The_Dope_Base, 2145,274 960x540 1 12:00) to `reports/tmp-7c/ws/a7g3a.png`: identical to `reports/tmp-7c/ws/base.png`.
- `shader_check` (PixelShader.asm): `HorizonClouds (object 62): cases 21780, mismatches 0 ... PASS`; the three negative controls caught.
- `TRS_REQUIRE_GPU=1` cargo tests (`trs_render`, `trs_render_vk`, `trs_present`, `trs_client`, `trs_world`): every target passes, 0 failed.
- The probe rebuilt (`tools/build-draw-probe.sh`, errors=0): the only change is the `DYE_DUMP` branch (other dispatch unchanged; the NPC and projectile gates above ran on it).
- The player record: `reports/tmp-7c/probe-player/player-record-7e8s4a.jsonl` was rebuilt from the split files (n = 0..1300, in order); 46,723 lines, no `no_record` marker.

## Handoff (after 7g3)

- **Done:** the 7g3 slices table; the dye table of the game's own registries (120 armour, 12 hair), from a dump of the running probe, with a generator and tests (`trs_present::dye_table`); **slice b's map: unblocked** (see "7g3 b status (final)" at the end: every pixel body's constant registers are named, 64 of 64, by the shader CTAB plus its preshader).
- **For the next worker (slices c to i):** read `tools/pixel-shader-preshaders-status.json` (generated by `tools/pixel-shader-preshaders.py ~/.cache/xnb-shaders/work-7g1b`, byte-equal on rerun). For a pass: the pixel object is `pass_names_by_pixel_object` (object id -> pass name; state 0 is the pass's shader); `object_table[...]["registers"]` gives, per constant register the body reads, either `{"source": "ctab", "name": ...}` (the effect parameter uploads straight into that register) or `{"source": "preshader", "components": {x: {expr, params}}}` (the register is computed on the CPU from named parameters, e.g. `c0.xyz = 1 - uColor.xyz`, `c1.x = cmp(1 - uSaturation, 1, rcp(uSaturation))`). `defs` are the shader's own literals. The 14 parameters are `uColor uSecondaryColor uSaturation uOpacity uTime uRotation uDirection uSourceRect uImageSize0 uImageSize1 uDrawPosition uTargetPosition uLightSource uShaderSpecificData` (13 set by ArmorShaderData, `uShaderSpecificData` by MiscShaderData). The preshader runs in double and the result is stored as float (D3DX); the CPU reference should do the same, then upload the float registers, and the GLSL can either take the 'registers' as uniforms computed on the CPU by the same expressions (simplest, bit-faithful) or inline them.
- **Facts for the next session:** the armour index is the packed local id (1 = item 1007); `SetShaderForData` picks the dye at draw time (head rule); `ArmorShaderData` reads the hourly clock from the server snapshot (no new client clock); NPC draws carry no dye in vanilla; projectile and dust dyes come from `GetSecondaryShader(cPet/cLight)`; 7g3's `sincos` needs a documented tolerance decision.
- **User decisions (not acted on):** the sampler-1 decision (what sampler 1 holds when no dye sets it; the noise dyes bind their image as vanilla does); the coin dye 1980 (the player's inventory coins, a local-player value); the disco hair dye 1985 (`Main.DiscoR/G/B`, a client clock; the 7d2b item); the six open 7e decisions. Nothing here was decided.
- **Next:** slice c onward (b's CPU reference with the preshader expressions, then the GLSL, the renderer side, the images, the wiring).

## 7g3 b status, update (2026-12-10): the object map by containment; the PixelShader tables do not name every read register: NOT VERIFIED

- **The map (tools/pixel-shader-objects.py, new):** each shader object is a size dword followed by its bytecode (the version
  token is at the object's start). 70 size-prefixed blobs match the 70 asm headers (64 `ps_2_0`, 6 `vs_2_0`). Each blob holds its
  own CTAB, so the table belongs to the object by containment (no order). Duplicate sizes: 5 groups; 3 are byte-identical; the
  rest are split by the `def` constants (all present in the blob) and by the body's reads (the CTAB naming them). The
  `(pass 0, pass 1)` size-224 pair (`Default`, `ColorOnly`) reads no uniform and defines no constant; their float tables are equal.
- **Method check on TileShader (the known-good case):** the same containment rule gives 45 of 45 pixel bodies with every read
  register named by their CTAB. So the method is right for TileShader.
- **PixelShader, measured with that method:** 49 of 64 pixel bodies read a register their own CTAB does not name; 15 read only
  named registers. Example: pass 3 (`ArmorColored`'s family, object 3, size 1432): the body reads c0 to c4 as uniforms, c5 is
  its only `def` (one DEF instruction in the bytecode, checked by the token scan), the CTAB names `uColor` at c3 and
  `uSaturation` at c4 (both consistent with the body's use) and nothing for c0 to c2. The bytes between the blobs are fixed
  small records (no binding list found).
- **Consequence:** the object map cannot be verified as the coordinator's rule requires (zero bodies reading an unnamed
  register). I have not forced it: no name was invented for c0-c2, and the dye passes' uniforms are not named. The tool
  exits with that failure (its check 2), so it is committed as the evidence, not as a passing gate.
- **Open question (the next step, not done):** where the PixelShader's uniform registers c0-c2 are bound. Candidates: the fx_2_0
  object records outside the CTAB (the parameter-to-register table of the effect, which the record layout between blobs would
  contain), or pass-level constant states. Settling it needs the fx_2_0 record format; vkd3d's `-x fx` output of the object
  records is the first thing to read.
- **Slices c to i:** not started. They need named uniforms for the 40 dye passes, which this does not give. The coin dye 1980 and
  the disco dye 1985 remain the user decisions named in the plan.

## 7g3 b status (final) (2026-12-10): the PixelShader parameter-to-register map is complete: 64 of 64 bodies named

**Cause found.** The 49 unnamed reads were not a mapping error: the D3DX effect compiler splits each shader's constants. The
shader CTAB lists only the constants uploaded straight from an effect parameter (`uColor` at c3, `uSaturation` at c4 in pass 3).
Constant expressions of parameters (`1 - uColor`, `rcp(uSaturation)`, `1 / (2 * uImageSize0)`, ...) are moved into a
**preshader**, a CPU program stored inside the same shader bytecode as a comment block `PRES` (after the shader's `END`-less
comment area, before the instructions): it holds its own CTAB (the parameter names and their preshader registers), `PRSI`
(bookkeeping), `CLIT` (a pool of doubles) and `FXLC` (the instructions). Its output registers are the shader's float constant
registers that the shader CTAB does not name (c0-c2 in pass 3). The earlier hypotheses were checked in this order: (2)
`vkd3d-compiler`, `fxc` and `wine` are not installed; (3) the format reference was Wine's `dlls/d3dx9_36/preshader.c`
(LGPL, public, downloaded to the scratchpad only, not stored in the repo), which documents the `FXLC` layout; (1) was right.
FXLC layout as decoded and verified by the checks below: `count`, then per instruction an opcode dword (bits 20-30 opcode,
bit 31 scalar flag, bits 0-15 component count), the input count, the input operands and one output operand, each
`[relative flag][table][offset]` (tables 1 immediate, 2 const = the preshader CTAB registers (offset = register * 4 +
component), 3 input, 4 output const = the shader constant registers, 7 temp); 23 opcodes (mov neg rcp frc exp log rsq sin cos
asin acos atan min max lt ge add mul atan2 div cmp dot), the trailing padding dwords `F0F0F0F0 0F0F0F0F`. The first,
object-containment tool (`tools/pixel-shader-objects.py`) stays as the evidence for the object map and still exits on its own
CTAB-only check (kept as is: it records why the CTAB alone is not enough).

**The tool and the table (committed):** `tools/pixel-shader-preshaders.py ~/.cache/xnb-shaders/work-7g1b` ->
`tools/pixel-shader-preshaders-status.json` (byte-equal on rerun, checked). It symbolically evaluates every preshader
instruction, so each output register component is an expression over named parameters and literals; no name is guessed, an
unknown opcode, table, relative operand or unread-temp stops the run.

**Results:**
- 70 shader objects matched (64 `ps_2_0`, 6 `vs_2_0`), 64 pixel bodies: **every constant register component a body reads (with
  its destination mask and the fixed-component ops `dp3 dp4 dp2add rcp rsq exp log sincos pow` taken into account) is a `def`, a
  register its own CTAB names, or a component its own preshader writes: 64 of 64, zero unnamed.** 50 of the 64 bodies use a
  preshader; the 14 others read only CTAB-named registers or defs (7 read no constant: objects 0, 1, 2, 14, 42, 49, 62).
- **TileShader (cross-check): 45 of 45** pixel bodies, same rule.
- **Negative control:** the last preshader instruction dropped from every preshader: 50 bodies fail (unnamed reads). The real run: 0.
- **Parameters (14):** `uColor uDirection uDrawPosition uImageSize0 uImageSize1 uLightSource uOpacity uRotation uSaturation
  uSecondaryColor uShaderSpecificData uSourceRect uTargetPosition uTime`. Against pristine: all 14 appear as quoted strings; 13
  are in `Graphics/Shaders/ArmorShaderData.cs`, `uShaderSpecificData` in `MiscShaderData.cs`. `uLegacyArmorSourceRect` and
  `uLegacyArmorSheetSize` (set by ArmorShaderData) are read by no PixelShader pass at all (no register of any body is
  driven by them).
- **The 40 dye passes** (`dye_passes` in the JSON): each has its pixel object and its parameter list (`ArmorColored`: `uColor`
  c3, `uSaturation` c4, c0.xyz = `1 - uColor.xyz`, c1.x = `cmp(1 - uSaturation, 1, rcp(uSaturation))`, c2.x = `1 - c1.x`; `ArmorSolar`
  etc. use `rcp(2 * rcp(uImageSize0))`-style expressions of `uImageSize0` and `uSourceRect`). No dye pass has a vertex object.
- **Table inversion:** `parameter_to_registers` (parameter -> object, register, component, via ctab or preshader) in the JSON.
- **Pass names:** `pass_names_by_pixel_object`. Object 3 (`ArmorMartian`) and object 4 (`ArmorColored`) have the same register
  sources; each pass is read from its own object, not assumed equal.
- **Notes for the CPU reference:** D3DX evaluates a preshader in double and stores float; `cmp(a,b,c)` is `a >= 0 ? b : c`;
  scalar-flag ops broadcast input 0's first component; `rsq` takes `|x|`, `log` takes `|x|` (0 gives 0), `exp` is `2^x`.
- **Not bodies left unnamed:** none. No names were invented.
- **Next:** slice b's CPU reference (the expressions above, in double then float, as the pass inputs), then c to i.

## 7g3 c-d status (2026-12-10)

Slices c (CPU reference, generator) and d (renderer side) of the 40 armour dye passes. Slice e (the sampler-1 images)
and the coin/disco dyes 1980 and 1985 are not in this slice.

- c: `trs_present::shader_ref` gained the ps_2_0 ops the dye bodies use (dp3, dp4, dp2add, lrp, rsq, sincos, frc, abs, cmp,
  rcp, `_sat`); `trs_present::dye_preshader` evaluates the D3DX preshaders (FXLC tables 1, 2, 4, 7); `tools/gen-dye-glsl.py`
  writes `trs_present::dye_program` (DYE_PASSES, MAX_DYE_REGISTER = 15 uniform registers, MAX_DYE_DEF_REGISTER = 20 literal
  registers) and `rust/crates/trs_render_vk/shaders/dye/pNN.frag`. The preshader fixture (850 values over 5 parameter sets
  of the 40 passes) is reproduced bitwise by the Rust evaluator (commit 0b95938).
- d: `ShaderId::dye(i)` = 46..85 (pinned by a test). The block of 16 constant float4s travels with the sprite
  (`Sprite::dye`, 256 bytes; per-frame storage buffer of 4096 blocks). Instance layout stays 160 bytes: the block index is
  `page.w`, read by the dye passes as `v_params_b.z` (a new vertex output would be unconsumed by the plain fragments and
  the validation layer reports it). A dye sprite without its block is not drawn (`sprites_no_pass`).
  Flag-off world snapshot byte-identical to `reports/tmp-7c/ws/base.png`. Commit 8ee2b04.

### 7g3 e-prep: device check tolerance (written before the first run)

`rust/crates/trs_render_vk/tests/dye_gpu.rs` (TRS_REQUIRE_GPU=1). Per pass: the table dyes of that pass (up to two, from
`dye_table::ARMOR_DYES`), each with colour v0 white and a translucent colour; the body's output is read back and compared
with `trs_present::dye_draw::run_dye` (the CPU pass with the same block). Sampler 0 is the varied 16 x 12 texture with alpha
below 255 in places; sampler 1 is a 1x1 white stand-in (the 10 UseImage bodies are checked against that texel only).
The output is not multiplied by a tint (the body's v0 is the colour).

Tolerance: one 8-bit step per channel (as the TileShader and HorizonClouds checks). A pixel beyond one step fails.
Sin and cos are exact on the CPU; the GPU's sin/cos may differ by one step.

Controls (must be caught, i.e. differ beyond one step from the reference):
- the sprite colour changed (v0 altered, reference kept);
- the texture alpha forced to 255 (reference kept);
- the block's constant registers zeroed (reference kept).

Counts to report: passes, sprites, pixels, exact, within one step, beyond one step, worst step, per control, and
sprites_no_pass (must be 0).

### 7g3 d device check: result (2026-12-10), FAILS the pre-written tolerance

Run: `TRS_REQUIRE_GPU=1 cargo test --release -p trs_render_vk --test dye_gpu -- --nocapture`.
`dye GPU check: passes 40, sprites 106, pixels 20352, exact 17756, within one 8-bit step 2418, beyond one step 178, worst step 196: FAIL`.
Beyond one step, by pass: ArmorFlow 24, ArmorMirage 58, ArmorPhase 46, ArmorReflective 50 (the other 36 passes are within
one step). The controls (colour altered, alpha forced, block zeroed) did not run: the main assertion stops first.

What the device check found and changed on the way (all uncommitted, see the diff):
- The first run gave 6805 pixels beyond one step. The dye bodies read `t0` in arithmetic (vanilla's sprite-local texcoord),
  and the renderer passed the atlas-space coordinate. Fixed with `shaders/sprite_dye.vert` (dye passes only): `v_params_b.xy`
  = the local texcoord, `.z` = the block index, `v_atlas` = the sprite's atlas origin and size, `v_atlas_clamp` = the first and
  last texel centres. `sprite.vert` is back to its pre-d content (the `v_params_b.z` hack is gone). Result 3889.
- A body that samples at a computed coordinate clamps to the sprite's own texels (not the shared atlas's neighbours): 178.
- The residual 178 are texel-boundary ties in the four passes that sample several times at computed coordinates. Example:
  ArmorFlow, pixel (0, 2), the first sample at local v = 1/3 (texel y 4.0 exactly): the CPU floors to texel 4, the device's
  f32 atlas-space rounding reads texel 3. Biasing the CPU index down by 1e-3 makes it worse (1052), so the device's tie
  rounding is not one-sided; matching it would mean emulating the device's f32 atlas arithmetic in the reference.

Open decision for the user (not taken here; the tolerance is not changed): (a) emulate the device's f32 atlas rounding in
the reference (a tie-exact check), or (b) accept a documented exception for texel-boundary ties in these four passes, with
the count recorded, or (c) sample nearest with a texel-centre offset rule chosen to match vanilla's own rounding (needs a
vanilla reference of the tie rule).

Not measured in this step: `size_of::<Sprite>()` before and after; the maximum register count is still MAX_DYE_REGISTER 15.
Gates run on the working tree: trs_render and trs_render_vk tests pass except dye_gpu (horizon 1, light 1, smoke 9, tile 3);
flag-off world snapshot byte-identical to reports/tmp-7c/ws/base.png. Nothing from this result is committed: the working tree
holds the fix and the failing test, so HEAD stays at 8ee2b04 for slice d.

## 7g3 d fix status (2026-12-10)

The residual of the device check is gone: `dye GPU check: passes 40, sprites 106, pixels 20352, exact 17929, within one 8-bit
step 2423, beyond one step 0, worst step 1: PASS` (was 178 beyond one step, in ArmorFlow, ArmorMirage, ArmorPhase and
ArmorReflective). The tolerance (one 8-bit step) is unchanged; no tie exception, no clamp or bias.

Approach (option a): `tests/dye_gpu.rs` `Exact` now replays the device's f32 operations in the same order as `sprite_dye.vert` and
`dye/pNN.frag`: the atlas origin and size (`src / PAGE_SIZE`), `origin + c * size`, the clamp to the sprite's own texel centres
(`clamp(x, lo, hi)`), and the nearest texel `floor(uv * PAGE_SIZE)`. The page is a power of two, so those scalings are exact; the
rounding is in the sum and the product. The texture's atlas position comes from the new `VulkanRenderer::texture_atlas_origin`.
The controls ran after the main check: colour altered 16688 pixels beyond one step, texture alpha forced 19666, block zeroed
15730 (all caught).

Commits: code `1d9eabf` (explicit paths: the dye `.frag` files, `sprite.vert`, `sprite_dye.vert`, `trs_render_vk/src/lib.rs`,
`tests/dye_gpu.rs`, `tools/gen-dye-glsl.py`); this status is a second commit, since the gate results are only known after the code
commit.

Gates (run with `TRS_TILE_ASM=$HOME/.cache/xnb-shaders/work-7g1b/TileShader.asm TRS_SHADER_ASM=$HOME/.cache/xnb-shaders/work-7g1b/PixelShader.asm TRS_REQUIRE_GPU=1`;
the horizon and tile device tests refuse to run without those two paths):
- `cargo test --release -q -p trs_render -p trs_render_vk -p trs_present -p trs_client -p trs_world`: every target `test result: ok`
  (36, 289, 4, 5, 5, 1, 1, 1, 9, 3, 56 passed; 0 failed).
- Flag-off world snapshot (`The_Dope_Base.wld`, `2145,274 960x540 1 12:00`): `3408 sprites at tile (2145, 274); validation errors 0
  warnings 0`; `cmp a7g3d.png base.png`: identical.

## 7g3 f status (2026-12-10): the player wiring, TRS_DYES=1; mount dyes blocked by the snapshot

**Code.** `trs_present::player_dye` (new): vanilla's `SetShaderForData` rule (`dye_of`: type 0 is the armour index; type 1 is
`cHead` when `player.head == 0`, else the hair dye; types 2 and 3 are not player draws here), `shader_id` (the pass id
`ShaderId::dye(i)` for the entry's pass, the id both sides of the checker compare), and `block_for` (the pass's 16 constant
registers from the entry's colours and the quad's own data: `uSourceRect` (the source or the whole texture), `uImageSize0` (the
texture size), `uDrawPosition`, `uRotation` (negated when flipped), `uDirection` (`entity.direction`, from the snapshot row),
`uTime` (the snapshot's `global_time_wrapped_hourly`), `uTargetPosition` (`camera + position` for the Twilight entries)).
The wiring decision is per dye, not per id: a dye is **not wired** (drawn plain, counted in `dye_unwired`) when its pass reads
`uLightSource` (the reflective light sample), its entry is `TeamArmorShaderData` (`player.team`, not in the snapshot row), its
pass samples sampler 1 (the `UseImage` images: slice e), or it is a hair dye with no pass (`LegacyHairShaderData`: slice h).
Hair dye 3259 (ArmorTwilight, samples sampler 0 only) is wired. The 5 unit tests of `player_dye` pass.
- The armour id is the registry index (`dye_table::armor_dye`), not the item id (1007 is index 1, 1031 is 58, 1066 is 73).
  The brief's "`ShaderId::dye(i)` (armour registry index i)" is read as: the entry's pass, `ShaderId::dye(pass position)`.
- `trs_client/src/players.rs`: `TRS_DYES=1` (read in `PlayerLayer::from_env`, off by default) gives each player quad its
  dye pass and block (`apply_dye`); the uniforms take the player's `head`, `c_head`, `direction` and the snapshot clock; the
  camera is the draw call's `cam`. Flag off, `sprite_of` is unchanged (`shader` NONE, `dye` None).
- `trs_present/src/player_body.rs`: the armour quads that vanilla gives a dye now carry the packed id it uses (`copied.body`,
  `copied.legs`, `copied.coat`), at these vanilla sites: back shoulder and back arm (`DrawPlayer_12_SkinComposite_BackArmShirt`,
  cBody; the coat, cCoat), the torso composite (`DrawPlayer_17_TorsoComposite`: cBody, and the coat cCoat), the torso body item
  (`DrawPlayer_17_Torso`, cBody), the armour leg (`DrawPlayer_13_Leggings`, cLegs), the arm-over-item composite (cBody, cCoat,
  the legs-60 extra piece cLegs). Before this, the port left them at 0, which the undyed baseline could not show (the checker
  found it on the dyed states: the record had 1 where the port had 0).
- `examples/player_drawset_check.rs`: the shader rows compare `player_dye::shader_id(raw, head, cHead)` on both sides (the
  record's `sh` and the port's `d.shader`), with the state's `head` and `cHead`.
- `csharp/spike/headless/DrawRecordProbe.cs`: 11 states appended after `birdM54H137` (labels and seeds of the 1388 above are
  unchanged): `dyeH1007`, `dyeH1031`, `dyeH1066` (head dyes: `armor[0]` the head with `headSlot` 25, `dye[0]`); `dyeHair3259`
  (`hairDye` 12, Twilight), `dyeHair1977` (`hairDye` 1, legacy), `dyeHair3259H1007` (both: head dye and hair dye);
  `dyeHeadless1007` (no head: the hair takes `cHead`), `dyeHeadlessNone`; `dyeBody1007` (`armor[1]`, `dye[1]`), `dyeLegs1007`
  (`armor[2]`, `dye[2]`), `dyeMount1007` (mount 54, `miscDyes[3]` = `cMount`). The dye items are the registry's (1007 ArmorColored,
  1031 ArmorColoredGradient, 1066 ArmorColoredRainbow). Not added: `cLeinShampoo` (the shampoo dust, slice g).

**Build and runs.** `bash tools/build-draw-probe.sh`: csc exit 0, errors=0, warnings=714. Installed as `probe-player/Terraria.exe`
(new file, then `mv`). `reports/tmp-7c/bin/run-player-probe.sh 7g3f1` and `7g3f2`: 1399 states (1388 + 11), 1399 draw-sets
and 3 throws (the same as the baseline: `wing4823`, `wingAir4823`, `mtall50`).

**Gates.**
1. Baseline (7e8s4a log and record, the new checker; `check-7g3f-base.out`):
   ```
   states=1388 pass=1388 fail=0
   snapshot round trip: states=1388 equal=1388
   body states=1388 pass=1367 fail=0 not_comparable=18 no_record=3
   head states=1388 pass=1388 fail=0 not_comparable=0 no_record=0
   ```
   `"status": "FAIL"` count: 0. Shader rows: 69 `(shader)` lines; the `states=`, `body states=`, `head states=` and
   `(shader)` lines equal `check-7e8s4a.out` exactly (diff: none). The baseline has no dyes, so its rows are unchanged.
2. New label 7g3f1 (`check-7g3f1.out`):
   ```
   states=1399 pass=1399 fail=0
   snapshot round trip: states=1399 equal=1399
   body states=1399 pass=1378 fail=0 not_comparable=18 no_record=3
   head states=1399 pass=1399 fail=0 not_comparable=0 no_record=0
   ```
   `"status": "FAIL"` count: 0. Shader rows: 69 `(shader)` lines (the same layers as the baseline; the counts are larger
   because the 11 dyed states add quads). Every row equals its quad count except two, both in `dyeMount1007`:
   `DrawPlayer_23_MountFront (shader): quads equal 180 of 183` and `DrawPlayer_28_ArmOverItem (shader): quads equal 10943 of 10945`.
   The dyed body, leg, head and hair states equal the record's ids through the mapping (for example `DrawPlayer_12_Skin` 8311 of
   8311, `DrawPlayer_13_Leggings` 2787 of 2787, `DrawPlayer_17_Torso` 5484 of 5484, `DrawPlayer_21_Head (hair)` 1133 of 1133).
   The two mismatched rows are `cMount` quads (record 1, the port 0): see "Not done".
3. `cmp` of the two new runs: `player-sweep-7g3f1.log` / `7g3f2` identical; `player-record-7g3f1.jsonl` / `7g3f2` identical.
4. Flag-off world snapshot (`env -u TRS_PLAYERS -u TRS_DYES world_snapshot The_Dope_Base.wld 7g3f-off.png 2145,274 960x540 1 12:00`):
   `cmp` with `reports/tmp-7c/ws/base.png`: identical. Flag-on smoke (`TRS_PLAYERS=1 TRS_DYES=1`, offscreen): rc 0, no errors.
5. `TRS_REQUIRE_GPU=1 TRS_SHADER_ASM=.../work-7g1b/PixelShader.asm TRS_TILE_ASM=.../work-7g1b/TileShader.asm cargo test --release -q -p trs_present -p trs_client -p trs_world`:
   `test result: ok` for every target (36, 0, 294, 4, 56, 0, 0, 0 passed; 0 failed).

**Not done (with reasons).**
- **Mount dyes (`cMount`, `cMinecart`).** Vanilla's mount quads take `Mount.currentShader` (`PlayerDrawSet.cs` 433: `cMinecart` for a
  cart, else `cMount`). The snapshot's copied ids stop at `cAngelHalo` (29 entries; `SimHost.cs` 630), so the port has no `cMount`:
  5 quads of `dyeMount1007` stay plain (the two rows above). Needs a snapshot version bump (the copied array gets `cMount`,
  `cMinecart`) in `SimHost.cs` and `snapshot.rs`, then the mount's 13 `currentShader` sites in `player_mount.rs`. Not done here.
- **Other vanilla dye sites not yet set in the port.** The probe has no dyed state for them, so the checker does not show them: the
  wings, back accessories, backpacks, tails, the back-hair and head-back pieces, the carpet, stool, shampoo and the other
  `cX` sites listed by `grep 'shader = drawinfo.c'` in `PlayerDrawLayers.cs`, the long-coat cBody/cCoat (layer 16), the leg
  sitting branch, and the glow masks of the armour. With `TRS_DYES=1` these draw **plain** (no dye) where vanilla dyes them.
  This is a visual difference, flag-on only; it is announced here and listed as open for the next slice.
- **Unwired dyes** (drawn plain with `dye_unwired` counted): the reflective armours (`uLightSource`), the team armour (1969;
  `player.team` is not in the snapshot row), the `UseImage` passes that sample sampler 1 (slice e: the images are not bound), and
  the legacy hair dyes (slice h, including 1977 which the probe uses as the legacy case: it maps to NONE on both sides).
- **`cLeinShampoo`** (the shampoo dust's shader): not added (the dust is slice g).
- **Team and reflective dyes**: their colours and light sample are not computed (listed above; not decided here).

**The sampler-1 and the 1980/1985 decisions** (7g3 handoff) are unchanged.

## 7g3 e status (2026-12-10): the dye images as sampler 1, PASS (code commit ddce350)

**What is bound, and which passes read it.** The `UseImage` dyes bind their image as sampler 1 (vanilla `ArmorShaderData.Apply`
sets `Textures[1]`). Of the 13 armour image dyes, the passes that read sampler 1 (their body has a `texld` of `s1`, the
generated `shaders/dye/pNN.frag` with `image1`) are five: Fog (103, noise), Shifting Sands (114, noise), Shifting Pearlsands
(115, noise), Nebula (117, noise), Vortex (118, noise). The other image dyes bind their image too (Twilight 94, Phase 97,
Gel 99-102, Stardust 119, Hallow 104 with Extra_156), and their bodies do not sample it, so the binding changes nothing there.
The hair dye 3259 (Twilight, noise) binds through the same path (its pass does not sample sampler 1). The sampler-1 passes
with no image dye (Hades, Mushroom, Polarized, Solar, Void) are unchanged: the open sampler-1 decision, not acted on.

**Mechanism (recorded).** `trs_render::DyeImageId` names a standalone image, made by `Renderer::add_dye_image` (not an atlas
placement): RGBA8 UNORM, premultiplied as the atlas holds them, uploaded at once. `Sprite::dye_image` names it (`None` keeps
the stand-in). Set 1 of each frame has one descriptor set per slot: slot 0 the white stand-in, slot k+1 the image k (up to
`MAX_DYE_IMAGES` = 8); binding 0 the frame's block buffer, binding 1 the slot's image, binding 2 the dye sampler (nearest,
repeat). A draw run is keyed by its slot, and binds that slot's set. The CPU reference is `trs_present::dye_draw::ImageTex`
(the same nearest and repeat rule: the coordinate wrapped to [0, 1), texel `floor(c * size)`).

**Coordinate and addressing.** The body's sampler-1 coordinate is the image's uv (the raw texture read the generated
`texture(sampler2D(image1, ...), (coord).xy)` makes), not the atlas coordinate of sampler 0. Addressing: repeat. Vanilla does
not set `SamplerStates[1]` for these dyes, so the device default applies; that default was not checked here (the port uses
nearest, as the brief asks, and the wrap is the reading of a default `LinearWrap`). Both are open for a user check.

**Client.** `Content::dye_image` reads the image from the game's content (`AssetRoot::read` + `Texture::from_xnb`, the
port's own copy or the install) on first use and caches the result. `PlayerLayer::prepare_dyes` (called before the body draw
when `TRS_DYES=1`) registers the keys of `player_dye::image_keys()`. `apply_dye` binds the image of a wired dye; a sampler-1
pass whose image is missing is drawn plain and counted in `dye_unwired`. `player_dye`: a sampler-1 pass is unwired only when
its dye has no image (`unwired_pass(pass, class, has_image)`); `image_of` and `reads_sampler_1` are new.

**Gates.**

1. The device check, `TRS_REQUIRE_GPU=1 TRS_SHADER_ASM=$HOME/.cache/xnb-shaders/work-7g1b/PixelShader.asm TRS_TILE_ASM=$HOME/.cache/xnb-shaders/work-7g1b/TileShader.asm cargo test --release -q -p trs_render_vk --test dye_gpu -- --nocapture`:
   ```
   dye image sprites: 26 of 110 (noise and Extra_156 bound as sampler 1)
   dye GPU check: passes 40, sprites 110, pixels 21120, exact 18601, within one 8-bit step 2519, beyond one step 0, worst step 1: PASS
   negative control (colour altered): mismatches beyond one step 17315: caught
   negative control (texture alpha forced to 255): mismatches beyond one step 20423: caught
   negative control (block zeroed): mismatches beyond one step 17252: caught
   negative control (noise texels replaced): mismatches beyond one step 1740: caught
   negative control (sampler-1 image swapped to Extra_156): mismatches beyond one step 1872: caught
   test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.17s
   ```
   The tolerance is the one 8-bit step, unchanged. The images are the game's `Images/Misc/noise` and `Images/Extra_156`
   (read from the content by `AssetRoot::find`). The sampler-1 CPU read replays the device's f32 steps for the wrap (as
   the sampler-0 `Exact` does), and 0 pixels fall beyond the step.

2. `cd rust && TRS_REQUIRE_GPU=1 TRS_SHADER_ASM=... TRS_TILE_ASM=... cargo test --release -q -p trs_render -p trs_render_vk -p trs_present -p trs_client -p trs_world`:
   every target `test result: ok` (the counts: 296 passed in trs_present's unit tests, 36, 3, 4, 56, 9, 5, 5, 1, 1, 1 and 0 for
   the other targets; 0 failed; exit 0). The `trs_present` count includes the new `image_dyes_bind_their_image_and_the_sampler_1_passes_need_one`
   and `the_image_repeats_and_samples_nearest` tests.

3. Flag-off world snapshot: `cd rust && cargo build --release -q -p trs_client --example world_snapshot`, then
   `env -u TRS_PLAYERS -u TRS_DYES ./target/release/examples/world_snapshot ../reports/tmp-7c/ws/The_Dope_Base.wld ../reports/tmp-7c/ws/a7g3e.png 2145,274 960x540 1 12:00`
   printed `3408 sprites at tile (2145, 274); validation errors 0 warnings 0; sheets 9/9 arrived, 0 failed, loaded in nothing requested, decode time on the asset thread 0.19 s, font pages 0`;
   `cmp ../reports/tmp-7c/ws/a7g3e.png ../reports/tmp-7c/ws/base.png`: identical (rc 0, no output).

**Not done (with reasons).**
- No play test, no window, no flag-on visual comparison (the brief: no play test; the image binding through the client path
  is compiled and type-checked, not run on a screen). The `TRS_DYES=1` run with the images is not measured.
- The player probe checker was not re-run in this slice: the shader ids of the player rows did not change (the same
  `player_dye::shader_id` on both sides; only the wiring of the image dyes and the drawn sampler-1 image changed).
- The sampler-1 decision (what sampler 1 holds when no dye sets it) is unchanged: the image-less sampler-1 passes stay plain.
- Mount dyes (`cMount`), the team and reflective dyes, the legacy hair dyes (slice h), the coin and disco dyes (1980, 1985)
  are unchanged.
- The vanilla sampler state of sampler 1 (filter and addressing) is not verified from the device; see "Coordinate and
  addressing" above.

## 7g3 g status (2026-12-10): projectile and dust dyes NOT done (reasons below); no code change

Measured in `pristine/Terraria` and the port, before any wiring:
- **Projectiles.** Vanilla binds the dye in `Main.GetProjectileDesiredShader` (Main.cs 22448-22482): `cMinion` (minions, and
  type 818), `cGrapple` (`projHook`), `cPet` (`projPet`, not minion, damage 0, not `LightPet`; and types 623/1020/1105), `cLight`
  (`LightPet`, not minion, damage 0). The result goes to `CurrentDrawnEntityShader`, and `EntitySpriteDraw` applies it
  (Main.cs 38841-38897). The snapshot's `PlayerSnap` carries only `c_pet` (cPet); `cLight`, `cMinion` and `cGrapple` are not in
  it, so the rule cannot be evaluated for 3 of its 4 sources. The `projPet` and `projHook` flags have no table in the port
  (`LightPet` does, in `content_sets.rs`). Adding the three fields is a snapshot change (`SimHost.cs` and `snapshot.rs`,
  version 34): not done in this slice.
- **Sprites.** In the projectile draw range (Main.cs 28400-35800) there are 323 `EntitySpriteDraw` calls and 15 direct
  `spriteBatch.Draw` calls. Only the first are dyed in vanilla. The port's per-type emitters do not tell the two apart, so a
  dye applied to "all sprites of the projectile" would be wrong for the 15: a per-site list is needed first.
- **Probe.** The projectile sweep compares no shader field (`tools/proj-sweep-compare.py` has none), and every probe
  owner has `cPet` 0. The gate PASS 1092 is unchanged, but that is because nothing is dyed in the probe, not a check of
  the dye. No dyed projectile state was added (the probe build and the vanilla sweep run were not judged cheap enough here).
- **Dusts.** Vanilla sets `Dust.shader` in the projectile AI and `PlayerDrawLayers` (`GetSecondaryShader(cPet / cLight /
  cLeinShampoo / cFlameWaker, player)`). The port's `Dust.shader` is `Option<u32>` and no port code sets it (`dust.rs` only
  copies it from the record). The draw path also differs: vanilla's dust draw calls `dust.shader.Apply(null)` (Main.cs
  39712), so the geometry uniforms (`uDrawPosition`, `uImageSize0`, `uDirection`, `uTargetPosition`) keep the previous draw's
  values and are not a per-dust input. That needs a decision (the stand-in for a null `drawData`) before a dust dye is drawn.
- **Left for the next slice:** the projectile `entity_shader` from the owner (with the snapshot fields and the projPet
  table), the per-site split of the 15 direct draws, a dyed probe state for a projectile and a dust, and the dust stand-in
  decision. The gates for g were run only as the regression check of the tree (projectile check PASS 1092, see 7g3 h).

## 7g3 h status (2026-12-10): the 11 legacy hair dyes as CPU delegates; 7 wired behind TRS_DYES=1

**Code.** `trs_present::hair_dye` (new): one function per delegate of `Initializers/DyeInitializer.cs` `LoadLegacyHairdyes`
(1977-1986, 2863), in vanilla's f32/f64 arithmetic with truncating byte casts. `legacy_colour(item, inputs, light_at)`
returns the colour and the `lighting` flag (only 2863 turns it off). `TEAM_COLOURS` is `Main.teamColor` (Main.cs 6802-6807).
`WIRED_LEGACY_ITEMS` and `wired_colour` name the set the client uses. 13 unit tests; each expected value is written from the
C# arithmetic on the stated inputs (in the test's comments). `cargo test -p trs_present --lib hair_dye`: 13 passed.

**Two user decisions, named (stand-ins; nothing invented):**
- **1980 (coins):** the coins in the player's inventory are not in the snapshot. Stand-in: **zero coins** (the delegate's first
  branch with n = 0: colour (226, 118, 76)). Wired with `coins: 0` in `players.rs` `hair_dye_colour`.
- **1985 (disco):** `Main.DiscoR/G/B` is a client-kept clock (the 7d2b item). Stand-in: **the client's existing disco value
  as the view holds it** (`v.env.anim.disco`, passed through `HairWorld.disco` from `main.rs`). No new clock was added.

**Wired (`TRS_DYES=1` only): 1977, 1979, 1980 (zero coins), 1981, 1982, 1984, 1985.** Path changed: `trs_client/src/players.rs`
`draw_body`, before `body_quads`: when the flag is on and the player's `hair_dye` is one of these, `PlayerSnap.hair_color` is
replaced by the ported colour. That field is the only input of the body's hair colour (`player_body_feed.rs`
`hair_color_in`). The light step is unchanged. Inputs: the snapshot's `stat_life`/`stat_life_max`, `center`, `x`/`y`/`width`/`height`,
`velocity`, `WorldSnap` time, day time and `mouse_text_color`; the world's `world_surface`, `rock_layer`, height (`HairWorld`).
Team (1982) is read only when `netMode` is not 0; the port's client is single-player, so `netMode` 0 and the team is not read
(`Main.teamColor[0]` white). Flag off: no change.

**Not wired (reason):** 1978 (mana: `statMana`, `statManaMax2` not in the snapshot), 1983 (`hairDyeColor`, `ZoneShimmer`,
`Main.waterStyle` not in the snapshot), 1986 and 2863 (`player.hairColor` raw, and 2863's tile light, not in the snapshot).
These keep the snapshot's `hair_color`, which is vanilla's own value. Adding the fields is a snapshot version bump (the
snapshot is version 33; `SimHost.cs` and `snapshot.rs`), listed as the next step, not done here.

**Not verified:** the wired colours against the probe's hair colour per state (the checker feeds vanilla's `hairColorIn`,
so it does not exercise the wiring). The `dyeHair1977` state is in the 7g3f probe, not compared here. Hair dye 3259 is the
GPU pass (slice c), unchanged.

**Gates (2026-12-10, tree with the h code, `TRS_DYES` unset in all but the first):**
1. `player_drawset_check` on `player-sweep-7e8s4a.log` / `player-record-7e8s4a.jsonl`, out `check-7g3gh.out`:
   ```
   states=1388 pass=1388 fail=0
   snapshot round trip: states=1388 equal=1388
   body states=1388 pass=1367 fail=0 not_comparable=18 no_record=3
   head states=1388 pass=1388 fail=0 not_comparable=0 no_record=0
   ```
   `"status": "FAIL"` count: 0. Shader lines: 69.
2. `V1=m1 V2=m2 proj-check.sh 7g3gh`: `types 1136; PASS 1092; counts {'PASS': 1092, 'DRAW': 0, 'NO_PORT_PATH': 44, 'THROWS': 3, 'UNSTABLE': 0}`
3. `V1=m1 V2=m2 check.sh 7g3gh`: `types 697; PASS 685; counts {'PASS': 685, 'DRAW': 0, 'NO_PORT_PATH': 8, 'FRAME': 0, 'THROWS': 4, 'UNSTABLE': 0}`
4. `TRS_REQUIRE_GPU=1 ... cargo test --release -q -p trs_render -p trs_render_vk -p trs_present -p trs_client -p trs_world`: every target `test result: ok` (36, 0, 308, 4, 5, 5, 1, 1, 1, 9, 3, 56, and 0s; 0 failed).
5. Flag-off world snapshot: `env -u TRS_PLAYERS -u TRS_DYES world_snapshot ... a7g3gh.png`, `cmp` with `base.png`: identical.

**Not done.** Slice g (above). Slice h: the four unwired delegates; the probe-level hair colour check; no play test or window.

## 7g3 status (2026-12-10, close-out)

| slice | commit(s) | result |
|---|---|---|
| table | 7fb6aee | written |
| a dye table | 54d3000, 6f06bd5 | PASS: 120 armour, 12 hair rows, generated from the probe's DYE_DUMP |
| b CPU reference, preshader, object map | 65426a9, 57e1853, 0b95938 | PASS: 64 of 64 pixel bodies named (preshaders); TileShader 45 of 45; CPU reference in f64 |
| c GLSL, 40 passes | 3752807 | PASS (generated, naga-compiled) |
| d renderer side and device check | 8ee2b04, 1d9eabf, 677cb85 | PASS: device check 40 passes, 20352 pixels in the first run; 0 beyond one step after the f32 texel emulation (1d9eabf); controls caught |
| e sampler-1 images | ddce350, b22b7dd | PASS: the image dyes (noise, Extra_156) bind sampler 1; device check 0 beyond one step; controls caught |
| f player wiring | 8e84f96, 418aa78 | PASS for the wired sites behind TRS_DYES=1; checker 1388 PASS baseline, 1399 PASS with 11 dyed states; mount dyes not wired (see below) |
| g projectiles and dusts | 383860e (v34), 5d3d629, 64d32ef, 55b7e53, b691bb9, 450f314, 95da937 | PARTLY DONE (final status: "7g3 close-out status (final)" at the end): snapshot v34/v35; mount, hair and projectile/NPC shader field in the record and the port; dust dyes drawn through the dye passes behind TRS_DYES=1; the projectile dyes are in the record and the port's rule but are not drawn (the client has no projectile dye block yet) |
| h legacy hair dyes | be7340e | PASS: 11 CPU delegates ported (13 unit tests); 7 wired behind TRS_DYES=1; 1980 and 1985 use the stand-ins below |
| i close-out | this section | the gates below |

**User decisions and stand-ins (named, not decided here):**
- Dye 1980 (coins, `LegacyHairShaderData`): the coins in the inventory are not in the snapshot. Stand-in: zero coins (vanilla's first branch).
- Dye 1985 (disco hair): `Main.DiscoR/G/B` is a client-kept clock (the 7d2b open item). Stand-in: the client's existing disco value (`anim.disco`). No new clock.
- Sampler 1 for dyes that do not set an image: still open (the 7e decision). Not acted on; the image dyes bind their images as vanilla does.
- Snapshot version 34 (approval needed): mana (1978), hairDyeColor, shimmer and water style (1983), raw hairColor (1986, 2863), cLight/cMinion/cGrapple and the mount ids (cMount, cMinecart). Needed for g, for the four unwired hair dyes and for the mount dyes.
- Dust `Apply(null)` (vanilla's dust draw): the geometry uniforms come from the previous draw. A stand-in is needed before a dust dye can be drawn.
- Team armour 1969 (`player.team`) and reflective armours (`uLightSource`): wired? Team: the port client runs single-player (netMode 0) so the team colour is not read; reflective: unwired (the light sample is not yet a dye input).

**Gates on the final tree (run in this close-out, after h):**
- NPC: `V1=m1 V2=m2 reports/tmp-7c/bin/check.sh 7g3gh`: `types 697; PASS 685; counts {'PASS': 685, 'DRAW': 0, 'NO_PORT_PATH': 8, 'FRAME': 0, 'THROWS': 4, 'UNSTABLE': 0}`.
- Projectile: `V1=m1 V2=m2 reports/tmp-7c/bin/proj-check.sh 7g3gh`: `types 1136; PASS 1092; counts {'PASS': 1092, 'DRAW': 0, 'NO_PORT_PATH': 44, 'THROWS': 3, 'UNSTABLE': 0}`.
- Player baseline (sweep `player-sweep-7e8s4a.log`, record `player-record-7e8s4a.jsonl`, output `check-7g3gh.json`): `states=1388 pass=1388 fail=0`; `snapshot round trip: states=1388 equal=1388`; `body states=1388 pass=1367 fail=0 not_comparable=18 no_record=3`; `head states=1388 pass=1388 fail=0 not_comparable=0 no_record=0`; `"status": "FAIL"` count 0.
- Player with dyes (label `7g3f1`, run twice as `7g3f1` and `7g3f2`, both sweep logs and records `cmp`-equal): `states=1399 pass=1399 fail=0`; `body states=1399 pass=1378 fail=0 not_comparable=18 no_record=3`; `head states=1399 pass=1399 fail=0 not_comparable=0 no_record=0`; two shader rows not equal (`DrawPlayer_23_MountFront` 180 of 183 and `DrawPlayer_28_ArmOverItem` 10943 of 10945, both in `dyeMount1007`: the mount dye that is not wired); `"status": "FAIL"` count 0.
- BG: `draw PASS 360 / 360 in scope`; `port states 600 PASS 600 FAIL 0` (`bg-draw-check.sh p21`, which also runs the port check).
- Flag-off world snapshot (The_Dope_Base, 2145,274 960x540 1 12:00): identical to `reports/tmp-7c/ws/base.png` (`cmp` rc 0).
- shader_check (PixelShader.asm): `HorizonClouds (object 62): cases 21780, mismatches 0, max abs diff 0e0, tolerance 1e-6: PASS`; three negative controls caught.
- GPU device checks (dye_gpu, with the noise and Extra_156 images): `dye GPU check: passes 40, sprites 110, pixels 21120, exact 18601, within one 8-bit step 2519, beyond one step 0, worst step 1: PASS`; controls caught (colour altered 17315, alpha forced 20423, block zeroed 17252, noise replaced 1740, sampler-1 image swapped 1872).
- `TRS_REQUIRE_GPU=1 ... cargo test --release -q -p trs_render -p trs_render_vk -p trs_present -p trs_client -p trs_world`: every target `ok`, 0 failed.

## Handoff (after 7g3, close-out)

- **Done:** the armour dye path (40 passes, GPU-checked against the CPU reference, one 8-bit step), the sampler-1 images, the player dyes behind `TRS_DYES=1` (the SetShaderForData rule), and the 7 legacy hair delegates with their two stand-ins.
- **Waiting for the user:** (1) approval of the snapshot bump to 34 (mana, hairDyeColor, shimmer, water style, raw hairColor, cLight/cMinion/cGrapple, cMount/cMinecart) for slice g, the 4 unwired hair dyes and the mount dyes; (2) the dust `Apply(null)` stand-in before a dust dye can be drawn; (3) the sampler-1 decision for image-less dyes; (4) confirmation of the two stand-ins (1980 zero coins; 1985 the client's disco value); (5) the six open 7e decisions (untouched).
- **Flag-on visual differences (announced):** with `TRS_DYES=1`, the mount-dyed quads, wings, back accessories, backpacks, tails, back hair, carpets, stools, shampoo, the long-coat body/coat dyes and the armour glow masks draw plain where vanilla dyes them (no probe state covers them yet). The reflective and team armours draw plain.
- **Not verified on screen:** no window or play test was run (the user's quiet machine).
- **Next (after the user's decisions):** the snapshot bump for g and the mount dyes; then the dust stand-in and the dyed probe states for the remaining sites.

## 7g3 g status (2026-12-10, snapshot v34)

- Done: snapshot v34 (commit 383860e). `PlayerSnap` appends `c_light`, `c_minion`, `c_grapple`, `c_mount`, `c_minecart`
  (the resolved dye ids; `c_pet` was already in the snapshot), `stat_mana`, `stat_mana_max2`, `velocity`,
  `hair_dye_color`, `zone_shimmer`, `water_style`. The C# `NativePlayerSnap` mirror is in `SimHost.cs`.
- Gate: `tools/build-server.sh` ok; `SIM_SNAPSHOT_SWEEP=1 SIM_LIVE=1 SIM_EFFECTS=1 ORACLE_SLOT=1 tools/run-oracle-server.sh The_Dope_Base`
  gave `[SIM] layout ok: ... player=1422/1422 version=34` and `snapshot sweep: ticks 718, rows 13348, ... player rows 599,
  mismatches 0`. The `[RUST] liquid: 2122 mismatches` line is the same count as the earlier runs (not from v34).
- Not done in this step: the client wiring of the mount dyes (the mount-54 eyelid reads `cMount` as its shader in
  `DrawPlayer_21_Head_TheFace_Eyelid`, which the port draws under `DrawPlayer_23_MountFront`; the arm-over-item rows are the
  other two shader mismatches), the four hair dyes (1978, 1983, 1986 now have their inputs; 2863 still needs the tile light
  sample), slice g (projectile shader `GetProjectileDesiredShader` from the owner's `c_minion`, `c_grapple`, `c_pet`,
  `c_light`; dust `Dust.shader`), and the probe states for the plain-drawn layers. Each of these needs its own build, probe
  run (run twice, cmp) and checker pass before a status line can say PASS.

## 7g3 g item 1 status (2026-12-10, the mount-54 eyelid)

- The mount-54 eyelid takes `cMount` as its shader (PlayerDrawLayers.cs 2658); `BodyDraw::c_mount` carries the snapshot's
  `c_mount` down from `PlayerDrawInput`/`FrontDraw`. The probe's `[draw-input]` line writes `cMount=` (the checker reads it,
  0 when absent, so the older records still parse).
- Run 7g3g1 (1399 states, probe rebuilt): states 1399 pass 1399 fail 0; body 1378 pass, 0 fail; head 1399 pass.
  The shader rows: DrawPlayer_23_MountFront (shader) 181 of 183 (was 180); DrawPlayer_28_ArmOverItem (shader) 10943 of
  10945 (unchanged). The baseline 1388 (7e8s4a) still passes: states 1388 pass 1388, body 1367 pass, head 1388 pass.
- Open: one MountFront shader row and the two ArmOverItem shader rows. The checker does not print the quad, so the cause
  (which quad, which vanilla shader) is not yet pinned; the only mount-dye state is `dyeMount1007` (`cMount=1`).
- Not done: item 2 (2863 tile light sample), item 3 (slice g: projectile and dust dyes, new recorder field and run letters),
  item 4 (probe states for the plain-drawn layers).

## 7g3 close-out status (final) (2026-12-10)

**Done in this run.**
- **Dust dyes (commit 450f314).** Which dye ids reach a dust: `Dust.shader` is set to `GameShaders.Armor.GetSecondaryShader(id, player)` with
  `cWings` (21+ sites in Player.cs), `cShoe`, `cMount` and `cMinecart` (Mount.cs, Player.cs), `cPet`, `cLight` and `ArmorSetDye()` (Projectile.cs, from
  the owner), `cYorai`, `cBody`, `cWaist`, `cFlameWaker`, `cLeinShampoo` (PlayerDrawLayers.cs) and item 2870 by `GetShaderFromItemId`
  (DelegateMethods.cs 399). Every one is a registry index, so the port's `Dust.shader` (`Option<u32>`) is that index. The only dust the port's client
  spawns with a dye is the shampoo layer's (`cLeinShampoo`); the sim's projectile and player dust are not drawn by the client.
  `trs_present::dust_dye` is the draw side: `DrawDust` calls `dust.shader.Apply(null)` (Main.cs 39712), so the dye's own colours, `uTime`
  (snapshot clock), `uSourceRect` (0,0,4,4), `uRotation` 0, the image (sampler 1) and `uLightSource` 0 (entity null: a reflective dye is wired for a
  dust) are set; `uDrawPosition`, `uImageSize0`, `uDirection` and `uLegacyArmorSheetSize` are NOT set and keep what the last `Apply` with a
  `DrawData` left in the shared effect. 28 of the 40 passes read `uImageSize0`, ArmorHades reads `uDirection`, none reads the other two.
  The client (`TRS_DYES=1`, `Effects::front`) gives each dyed dust `ShaderId::dye(i)`, its block and its image (the player layer's loaded images).
- **Recorder.** `tools/rewriter` (draw-record): in `Main.DrawDust` the statement `armorShaderData = dust.shader;` is followed by
  `DrawRecorder.SetShaderObject(armorShaderData)` and `TimeLogger.Dust.AddTime` is preceded by `SetShader(0)` (idempotent; applied to `host/`: 2 edits).
  `SetShaderObject` writes the registry index (0 null, -1 outside the registry: the team armour's per-team dust objects). Every dust row has
  `"shader"`. The probe's state dump has `"shader"` and `"dye"` (the index it asked for).
- **Probe and check.** `DRAW_CHECK` appends 120 dust, one per armour dye, each followed by a plain one (DrawDust's batch switch both ways); the earlier
  664 dust are unchanged. `reports/tmp-7c/bin/run-dust-check.sh <label> [light]` (new). `dust_draw_check` compares the record's index with the port's and
  the pass the port gives it. Runs `d1`/`d2` (white) and `d3`/`d4` (engine light), each pair `cmp`-equal (record and state files):
  `[dust] draws 2005, draws with a mismatch 0` (sprites with a dye 236) and `draws 1973, ... 0` (235); active flags 0 mismatches; gore 600 / 600, 0
  mismatches (582 + 18). The plain dust draws before were 1533 (white) and 1503 (light) for 664 dust; the same 664 dust still draw and the
  120 dyed dust add the rest, so no count dropped. The shampoo dust's shader through the player probe (`lein*D` states) was already compared.
- **Snapshot v35 (task 2).** `[SIM] layout ok: input=35/35 sync=30/30 effect=107/107 entity=195/195 world=55/55 trailRow=13/13 trailPoint=13/13
  player=1426/1426 version=35` and `[SIM] snapshot sweep: ticks 718, rows 13348, trail rows 0 (projectile 0), trail points 0, player rows 599,
  mismatches 0` (`SIM_SNAPSHOT_SWEEP=1 SIM_LIVE=1 SIM_EFFECTS=1 ORACLE_SLOT=1 tools/run-oracle-server.sh The_Dope_Base <out> 600`; the `[RUST] liquid`
  line is the same 2122 as before).
- **Long coat (task 3, commit 95da937).** Cause: the `longBodyCoatItem` states never ran `UpdateVisibleAccessories`, which is where item 5587 sets
  `Player.coat = 251` (Player.cs 37348), so there was no coat quad and no shader row (the dyed copy only set `cCoat`). The probe now runs it for
  `longBodyCoat*` states. That exposed a port gap, fixed: the long-coat leg quads (`DrawPlayer_13_ArmorBackCoat`, `_16_ArmorLongCoat`, the 238 glow copy)
  carried shader 0 where vanilla uses `cCoat` / `cBody`, and `DrawSittingLegs` ignored its `shaderIndex` (now a parameter at every call site, as vanilla:
  cLegs, cBody, cCoat, `skinDyePacked`, 0). Runs `7g3j5a`/`7g3j5b` (cmp-equal): states 1652 pass 1652; body 1611 pass, 0 fail, 36 not comparable, 5 no
  record; head 1652; every shader row equal (BackCoat 4/4, LongCoat 8/8).

**Leftovers, each with its reason (no hash gate).**
1. **Dust `Apply(null)` stand-in (user decision).** `uImageSize0` and `uDirection` are the last dyed draw's values in vanilla. The client passes
   the last dyed player quad's texture size and direction; with none yet it uses the dust sheet's own size and direction 1. This is a draw-order
   leftover, not a clock or a local-player value, but the port does not keep vanilla's order across frames (UI and other dyed draws also write it).
   The dust check cannot test it (the record has no uniforms). A Twilight dye on a dust keeps its object's stored target in vanilla; the port uses the default (1, 1).
2. **1980 (coins): stand-in zero coins** (the inventory is not in the snapshot). **1985 (disco hair): stand-in `anim.disco`** (`Main.DiscoR/G/B`, a client-kept clock).
3. **Team armour 1969**: `TeamArmorShaderData` reads `player.team`; the client is single-player (`netMode` 0, vanilla then draws the plain `Default` pass for
   players and dust), so the dye draws plain and a team dust is recorded as -1.
4. **Reflective armours (`uLightSource`)** on players: `Lighting.GetSubLight` at four points of the entity; not wired (drawn plain, counted in
   `dye_unwired`). On dust they ARE wired (entity null gives `uLightSource` 0).
5. **Sampler 1 with no image**: open user decision (7e), not acted on; dyes whose pass samples sampler 1 without an image stay plain (also on dust).
6. **Projectile dyes are not drawn.** The record and the port carry the owner's rule (`proj_shader::desired_shader`), but the client has no dye block
   for projectile sprites and the 15 direct `SpriteBatch.Draw` sites of the projectile range stay a per-site list (`DIRECT_DRAW_ROWS`). NPCs: no dye in vanilla.
7. **The sim's dust** (projectile AI, player update, mounts) is not spawned in the native client, so only the shampoo dust is dyed on screen; the
   draw path takes any `Dust.shader`.
8. **Mount-dye shader rows** still 181 of 183 and 10943 of 10945 in `dyeMount1007` (7g3 g item 1; the quad is not pinned yet) and the
   hair dye 2863 reads the tile light sample (item 2, 64d32ef).
9. **Flag-on differences that remain** (`TRS_DYES=1`): the reflective and team armours, sampler-1 dyes with no image, projectile dyes, and
   the dust dyes' `uImageSize0`/`uDirection` stand-in draw as listed; no window or play test was run.
10. **The six open 7e decisions** are untouched; sampler 1 stays an open user decision.

**Gates on the final tree.**
- Projectile (`V1=g5p1 V2=g5p2 reports/tmp-7c/bin/proj-check.sh g5`): `types 1136; PASS 1092; counts {'PASS': 1092, 'DRAW': 0, 'NO_PORT_PATH': 44, 'THROWS': 3, 'UNSTABLE': 0}`.
- NPC (`V1=g5n1 V2=g5n2 reports/tmp-7c/bin/check.sh g5`): `types 697; PASS 685; counts {'PASS': 685, 'DRAW': 0, 'NO_PORT_PATH': 8, 'FRAME': 0, 'THROWS': 4, 'UNSTABLE': 0}`.
- Player baseline `7e8s4a`: `states=1388 pass=1388 fail=0`; body `1367/0/18` NC, 3 no record; head 1388/1388; round trip 1388; `"status": "FAIL"` 0.
- Player `7g3j5a`/`7g3j5b` (cmp-equal): 1652 pass; body 1611/0/36 NC/5 no record; head 1652; `"status": "FAIL"` 0 in both JSONs.
- BG: `draw PASS 360 / 360 in scope`; `port states 600 PASS 600 FAIL 0` (`bg-draw-check.sh p21`).
- Flag-off world snapshot (The_Dope_Base, 2145,274 960x540 1 12:00): `cmp` with `reports/tmp-7c/ws/base.png` identical.
- `shader_check`: `HorizonClouds (object 62): cases 21780, mismatches 0, max abs diff 0e0, tolerance 1e-6: PASS`; three controls caught.
- Dye GPU: `dye GPU check: passes 40, sprites 110, pixels 21120, exact 18601, within one 8-bit step 2519, beyond one step 0, worst step 1: PASS`.
- `TRS_REQUIRE_GPU=1 ... cargo test --release -q -p trs_render -p trs_render_vk -p trs_present -p trs_client -p trs_world`: every target `ok` (36, 314, 4, 5, 5, 1, 1, 1, 9, 3, 56 passed; 0 failed). The client dust dye wiring has no unit test (smoke: flag-off snapshot identical).

## Handoff (after 7g3, final)

- **Done:** 7g3 a-f, h, and in g: snapshot v34/v35 (the sweep gives 0 mismatches), the mount, hair (2863) and projectile/NPC shader fields, the dust dyes through the dye
  passes, the long-coat and sitting-leg shaders. Commits: 5d3d629, 64d32ef, 55b7e53, b691bb9, 450f314, 95da937 (plus this plan commit).
- **Waiting for the user:** (1) the dust `Apply(null)` stand-in (last dyed player quad's size and direction, else the dust sheet's size and direction 1; Twilight target
  (1, 1)); (2) the sampler-1 decision for image-less dyes; (3) confirmation of 1980 (zero coins) and 1985 (`anim.disco`); (4) team armour 1969 and the reflective player dyes
  (wire `Lighting.GetSubLight` as a dye input?); (5) the six open 7e decisions.
- **Next (on the user's go):** the projectile dye block in the client (needs the per-site split of the 15 direct draws), the two `dyeMount1007` shader rows, the dust spawned by the sim.
- **Not verified on screen:** no window or play test.

## 7g4 slices (2026-12-10): measured first, then the slices

**Measured (pristine, read only; the PixelShader disassembly in `~/.cache/xnb-shaders/work-7g1b`).**
- **MiscShaderData registrations: 22.** 21 in `pristine/Terraria/Initializers/DyeInitializer.cs` (lines 426-487, one `new MiscShaderData` each) and `TitaniumStorm` in `GameContent/PlayerTitaniumStormBuffTextureContent.cs` (line 15). Of the 22, 21 use `PixelShader` and `WaterDebugDraw` uses `Main.ScreenShaderRef` (pass `WaterDebugDraw`, a ScreenShader pass: its check goes with 7g5).
- **Pass names on PixelShader: 16 distinct, 21 registrations.** `ForceField`, `WaterProcessor`, `WaterDistortionObject`, `HallowBoss`, `TitaniumStorm`, `QueenSlime`, `RainbowTownSlime`, `HorizonClouds` (7g1, done), `LitNature`, `LensFlare`, `MouseItem`, `StormLightning`, `Aurora` (one each), `MaskedFade` (2: `MaskedFade`, `StardewValleyFade`), `MagicMissile` (4: `MagicMissile`, `FlameLash`, `RainbowRod`, `LightDisc`), `FinalFractalVertex` (2: `FinalFractal`, `EmpressBlade`).
- **Images (`UseImage0..2`, `Images/Extra_N`, from DyeInitializer):** MagicMissile 192/194/193; FlameLash 191/189/190; RainbowRod and FinalFractal 195/197 (+196 for RainbowRod); LightDisc 195/195/252; EmpressBlade 209/210; MaskedFade 216 (`MaskedFade`) and 248 (`StardewValleyFade`, `LinearClamp`); HallowBoss 156; QueenSlime 180/179; Aurora 286/287; StormLightning 288. `MagicMissile`-family and `FinalFractal`/`EmpressBlade`/`StormLightning`/`Aurora` set `UseProjectionMatrix`, so they read `MatrixTransform`. `UseSamplerState(LinearClamp)` only on `StardewValleyFade`.
- **Uniforms (`MiscShaderData.Apply`, the fixed set):** `uColor`, `uSaturation`, `uSecondaryColor`, `uTime`, `uOpacity`, `uShaderSpecificData`, `uSourceRect`, `uDrawPosition`, `uImageSize0..2`, `MatrixTransform`. The subset each pass reads is not measured yet (see the binding problem below).
- **`uTime` is not a new clock.** `Apply` reads `Main.GlobalTimeWrappedHourly`, the snapshot's clock that the dye passes already use (`trs_present::dust_dye`, `player_dye`). No new client-kept clock and no local-player value is needed by 7g4 so far.
- **Drawers: 7 `*Drawer.cs` files, not eight** (EmpressBladeDrawer, FlameLashDrawer, GemStaffShotDrawer, LightDiscDrawer, MagicMissileDrawer, RainbowRodDrawer, StormLightningDrawer). With `FinalFractalHelper.cs` the eight of the plan. Call sites in `Main.cs`: 28707 FlameLash, 28711 MagicMissile, 28715-28753 GemStaffShot (its `RainbowRod` pass), 28757 LightDisc, 28761 `FinalFractalHelper` (933, 1100), 28765 RainbowRod, 28769-28778 EmpressBlade (946). `StormLightningDrawer` has no projectile call site in 28690-28780 (its caller is not 7g4's; to check in s4). `AuroraSky` (7f7a's sky, 7g5) also uses `VertexStrip`.
- **`VertexStrip.cs` (216 lines):** `PrepareStrip`, `PrepareStripWithProceduralPadding`, `PrepareIndices` (6 indices per quad, 12 with backsides), three `AddVertexPair` overloads, `DrawTrail` (`DrawUserIndexedPrimitives`, not a `SpriteBatch` call, so the draw recorder does not see the strip vertices today).
- **Projectile types waiting on 7g4 (the 16 of the leftover table, plan 69 "7d7 status"):** 16, 34, 79, 106, 121, 122, 123, 124, 125, 126, 597, 1120 (the gem staff and rainbow types), 933, 1100 (`FinalFractalHelper`), 946 (`EmpressBladeDrawer` and its dye), 995 (`_stardewAnimation`, `MaskedFade`; also THROWS). All 16 are NO_PORT_PATH in `tools/proj-sweep-status.json`: 16 route `case:28709`, 34 `28705`, 79 `28763`, 106 `28755`, 121-126 and 597 and 1120 `28713`, 933 and 1100 `28759`, 946 `28767`, 995 `28693`.
- **NPC types:** none of the 12 non-PASS NPCs (396-398, 400, 548, 636, 657, 681 NO_PORT_PATH; 422, 493, 507, 517 THROWS) has a `GameShaders.Misc` or `VertexStrip` call in its draw in pristine (the only `Misc[` outside DyeInitializer is `Main.cs` 23979, the queen slime mount). They wait for the screen shaders (7g5), not 7g4.

**Binding problem (blocks the GLSL work; found while measuring, not resolved).** The disassembly's state headers (`technique 0, pass P, state S`) do not give an unambiguous pass-to-body map for this effect. The pass blocks name object ids 1-70, of which 64 are pixel and 6 vertex. The headers give 64 pixel bodies at P 0-63 (state 0, or state 1 for P 58-61 where the vertex body is state 0). `HorizonClouds` is verified at header 62 (`shader_ref`, the 600/600 cloud check), and the dye passes at header = object id (GPU-checked). For object ids 64-70 (LitNature 64, Aurora 66, StormLightning 68, LensFlare 69, MouseItem 70) there is no header of that id. Header 63 has the uniforms of MouseItem (`uColor`, `uSaturation`) by content, which suggests a rank mapping, but a rank map gives 58 for `HorizonClouds`, which the verified check contradicts. So the mapping is open. A tool built on either rule gives wrong rows, and it was not committed (`tools/misc-shader-inventory.py`, written and removed in this stop).

**Slices (7g4).** Each slice is a stop: its own gate, a status section and a commit if it passes. A slice that cannot pass is written up as blocked.

| slice | what | files | gate |
|---|---|---|---|
| **s0** measure and table | This section. | `plans/69-entities-dust-backgrounds-shaders.md` | this section committed |
| **s1** the binding | Resolve pass name → pixel body for the 21 PixelShader registrations (the object-id/header question above; the 6 vertex-first passes; the 5 ids above 63). Extend `tools/pixel-shader-preshaders.py` (or a new tool) so every registration has one body and its uniforms and samplers are read from it. | `tools/pixel-shader-preshaders.py`, a status JSON | each of the 21 bound; a negative control (a wrong body) fails; the 64/64 and 45/45 checks unchanged |
| **s2** the misc passes on the GPU | One GLSL file per pass family under `rust/crates/trs_render_vk/shaders/misc/`, built with naga; a CPU reference in `trs_present::shader_ref`; `shader_check` and the device check. Order: the plain sampler passes (ForceField, WaterProcessor, WaterDistortionObject, HallowBoss, TitaniumStorm, QueenSlime, RainbowTownSlime, LensFlare, MouseItem), then MagicMissile, FinalFractalVertex, MaskedFade, StormLightning, Aurora, LitNature. | `trs_render_vk/shaders/misc/*`, `trs_render_vk`, `trs_present/src/shader_ref.rs`, `examples/shader_check.rs` | per pass GPU = reference within the 7g1/7g3 tolerance (1e-6 CPU, one 8-bit step GPU); three negative controls per family caught |
| **s3** the strip builder | Port `VertexStrip` (the prepare functions, the indices, the three `AddVertexPair` forms) to Rust. Extend the recorder (`tools/rewriter`, `DrawRecorder`) to log the strip vertices of `DrawTrail` for the 16 types, with new vanilla run letters. | `rust/crates/trs_present/src/vertex_strip.rs` (new), `tools/rewriter`, `csharp/client/PortDiag/DrawRecorder.cs`, a checker example | the port's vertex lists `cmp`-equal to the vanilla records per type; the two vanilla runs of the sweep identical |
| **s4** the drawers | Port the 7 drawers and `FinalFractalHelper` per type, with their per-type call sites (the table above). | `trs_present/src/*` (per drawer) | strip vertex lists equal per type (s3's checker); misc passes from s2 bound |
| **s5** the sweep | The 16 projectile types through the sweep: NO_PORT_PATH → PASS per quad where it passes; NPC and projectile counts printed before and after. | `tools/proj-sweep-status.json`, `trs_present/examples/proj_sweep_check.rs` | projectile PASS 1092 must not drop (new PASS types listed); NPC PASS 685 unchanged |
| **s6** 995 | `_stardewAnimation` (created in `PostContentLoadInitialize`, Main.cs 11027-11035, not run by the headless probe) and its THROWS. | probe and port | blocked until the probe creates the animation; not a code gap |

**Open at the start of 7g4 (not acted on here):** the six open 7e decisions and sampler 1 (the user's). Not a new decision: `uTime` comes from the snapshot clock (above). The projectile types' draws need their `Images/Extra_N` textures, which the dye path already loads for players; s2 must take them from the same asset path, not a new one.

**Status (this stop, s0): done.** s1-s6 are not started in this run. The reasons are in the binding problem (s1 gates everything after it) and the probe work (s3-s5 need new vanilla runs with new run letters, several minutes each).

## 7g4 status (2026-12-10): the measured table committed (7d59013); the code slices not started

- **Done:** s0. `MiscShaderData` 22 registrations (21 PixelShader, 1 ScreenShader `WaterDebugDraw`), 16 distinct PixelShader pass
  names, the images and projection flags, the uniform set of `Apply`, `uTime` as the snapshot clock, the drawer count (7 files
  plus `FinalFractalHelper` = the eight), the 16 projectile types and their routes, the NPC check (no 7g4 NPC).
- **Not done, with the reason:** s1 (the pass-to-body binding). The disassembly's state headers do not give one unambiguous body per
  pass for object ids 64-70 and the vertex-first passes (see "Binding problem" in "7g4 slices"). Each rule tried gives a body that
  the verified checks contradict (HorizonClouds at header 62), so the binding is open and no GLSL pass is written yet.
- **Not done, not blocked:** s3 (the strip builder and the recorder's strip vertices). It needs a rewriter change, a rebuilt probe and new
  vanilla runs (minutes each); not started in this stop.
- **No gate was rerun:** no code changed in this stop. The last gates stand: projectile 1092 PASS, NPC 685 PASS (7g3 close-out).

## Handoff (after 7g4 s0)

- **Done:** the table and the measurements, committed as 7d59013. Plan 69 names the 16 projectile types and the 7 drawers + `FinalFractalHelper`.
- **Next, in order:** s1 (resolve the binding: header vs object id for ids 64-70 and the six vertex-first passes; a negative control with a
  wrong body; then the 21 registrations each bound to one body). Then s2 (GLSL, naga, the CPU reference, device check) and s3 (the strip
  builder, with the recorder change and new vanilla run letters; s3 does not depend on s1 and can go first if the user prefers).
- **Waiting for the user:** nothing new. The six open 7e decisions and sampler 1 are untouched.
- **Not verified:** no GPU check, no probe run, no window or play test in this stop.

## 7g4 s1 status (2026-12-10): the binding resolved (35f8283)

- **Rule:** `tools/pixel-shader-passes.py` binds by PASS INDEX. The technique's 64 passes list `vs` (op 146) and `ps` (op 147) as object ids 1-70 (offsets relative to byte 8); the 70 shader records follow in reverse id order (object id = 70 - record position) and each record's `N` is the pass index; the vkd3d header `technique 0, pass N, state S` is the pass index too (state 0 = vs, state 1 = ps for a pass with a vs). Three independent keys agree (file records, state ids, printed ids); C6 (`ArmorMartian` def) and C8 (the `UseImage` dye passes read s1) are by-name cross-checks. 70 objects = 64 ps + 6 vs.
- **Negative controls (caught):** the old rule (header = object id), a shift by one, a wrong vs id. Output: `tools/pixel-shader-passes-status.json`.
- **Finding (the 7g3 bug):** 7g3 used the header as the object id, which gave the wrong body for the 40 dye passes (off by one for the passes with a vs). Fixed in `tools/pixel-shader-preshaders.py`, `tools/gen-dye-glsl.py` (`pass_index`), the regenerated dye GLSL and tables, and the `player_dye`/`dust_dye` tests and docs. The dye GPU check passes on the corrected bodies. The old "sampler 1 with no image" dye case disappeared under the correct binding (no decision taken on it here). 27 dye passes read `uImageSize0`, Twilight reads `uDirection`.
- **Finding:** the 7g1 "HorizonClouds" body (pass 62) is `LensFlare`; the real `HorizonClouds` is pass 58, a vertex pass (reads `uColor`, `uDrawPosition`, `uShaderSpecificData`, t1 = the vertex position). `ShaderId::HORIZON_CLOUDS` and `horizon_clouds.frag` are LensFlare maths; `shader_check` now defaults to `LensFlare` (pass index 62).
- **The 16 misc pass names:** e.g. MagicMissile 53, HorizonClouds 58, Aurora 60, LensFlare 62, MouseItem 63 (all in the status JSON `passes`). The 6 with a vertex body: Aurora, FinalFractalVertex, HorizonClouds, LitNature, MagicMissile, StormLightning.

## 7g4 s2 status (2026-12-10): the 16 misc passes on the GPU

- **Generated:** `tools/gen-misc-glsl.py` writes `trs_present/src/misc_program.rs` (`MISC_PASSES`, `MISC_VERTEX_STAGE`, `MISC_SAMPLER_MASK`, `MISC_READS_T1`), `tests/data/misc_preshader_expect.txt`, `trs_render_vk/shaders/misc/m00..m15.frag`, `vs_a.vert`, `vs_b.vert`, `vs_sprite.vert` and `trs_render_vk/src/misc_stages.rs`. Pass order (= `ShaderId::misc(i)`, `trs_render::shaders::MISC_PASS_NAMES`): 0 Aurora, 1 FinalFractalVertex, 2 ForceField, 3 HallowBoss, 4 HorizonClouds, 5 LensFlare, 6 LitNature, 7 MagicMissile, 8 MaskedFade, 9 MouseItem, 10 QueenSlime, 11 RainbowTownSlime, 12 StormLightning, 13 TitaniumStorm, 14 WaterDistortionObject, 15 WaterProcessor. Registered in `trs_render::shaders` (`MISC_BASE`, `is_misc`, registry; mods add shaders after them).
- **Scene API:** `trs_render::Scene.misc: &[MiscDraw]` (`MiscVertex` 28 bytes: Vector3 position, Color, Vector3 texcoord; u16 indices; 24 vec4 block: c0-c15 from the preshader, c16-c19 `MatrixTransform` columns, flags, atlas rectangle; `s0` = draw texture (atlas) / standalone image / white; `s1`, `s2` images; sampler mode linear/point x wrap/clamp; blend; cull none/CCW; `after_sprites` places the draw among the sprites), `Renderer::add_misc_image`. Device side `trs_render_vk/src/misc.rs` (lazy: a scene with no misc draws creates nothing; flag-off output is byte-identical). Vertex stages: sprite stage (10 ps-only passes), strip stage `vs_a` (Vector3 texcoord, the `VertexStrip.CustomVertexInfo` layout: used by MagicMissile, FinalFractalVertex, Aurora, StormLightning), sprite-vertex stage `vs_b` (HorizonClouds, LitNature; t1 = position). Cull BACK + front CLOCKWISE emulates `CullCounterClockwise`.
- **CPU side:** `trs_present::misc_draw` (`MiscParams` = the `Apply` uniforms, `misc_registers`, `matrix_columns`, `run_misc`); `shader_ref` gained `pow`, `exp`, `t1` and 3 samplers (`run_t`). `uTime` = `Main.GlobalTimeWrappedHourly` from the snapshot clock: no new client-kept clock.
- **Checks:** `tests/misc_preshader.rs` (180 values bitwise equal, two controls caught); `trs_render_vk/tests/misc_gpu.rs`: 16 passes x 2 (atlas / standalone sampler 0) = 32 draws, 6144 pixels, all exact, 0 beyond one 8-bit step; controls (registers zeroed, samplers swapped, vertex colours altered, filter changed, matrix moved) caught for every family; plus a D3D cull and draw-order test and a bad-pass test.

## Handoff (after 7g4)

- **Done:** s1 and s2. Nothing for s3-s6 is blocked.
- **What s3-s6 take from my tables:** pass id `ShaderId::misc(trs_present::misc_draw::misc_pass_index(name))`; `MiscParams` filled per drawer (`uColor`, `uSecondaryColor`, `uSaturation`, `uOpacity`, `uShaderSpecificData`, `uSourceRect`, `uDrawPosition`, image sizes; `uTime` from the snapshot clock); `misc_registers(pass, &params)` gives c0-c15; `matrix_columns(XNA matrix)` gives c16-c19 (`UseProjectionMatrix` / `UseSpriteTransformMatrix` as the drawer sets it); the strip drawers emit `MiscVertex` of the strip (position xy, z 0, Color, texcoord xyz) with u16 indices and use a strip-stage pass (MagicMissile, FinalFractalVertex, Aurora, StormLightning); images via `add_misc_image` of the `Images/Extra_N` the registration names; the per-pass images of each registration are in `tools/pixel-shader-passes-status.json` (`misc_registrations`).
- **Follow-ups (not done):** the client's cloud draw should move to `misc_HorizonClouds` (needs celestial data); the half-pixel term of `UseSpriteTransformMatrix`; cull state per drawer; the `ShaderId::HORIZON_CLOUDS` stand-in is LensFlare maths; the "sampler 1 with no image" dye case disappeared under the corrected binding.
- **User decisions:** none new. No client-kept clock or local-player value was added. The six open 7e decisions and sampler 1 are untouched.

## 7g4 s3 status (2026-12-10): the strip builder and the vanilla strips, 14 of 15 types

- **Recorder.** `tools/rewriter` (draw-record mode, two new targets): `VertexStrip.DrawTrail` calls `DrawRecorder.Strip` before
  `DrawUserIndexedPrimitives` (the strip's vertices and indices), and `MiscShaderData.Apply` calls `DrawRecorder.SetMisc(this)`. A
  strip row is `{"strip":{"misc","u":{col,sec,sat,op,ssd},"n","v":[[x,y,r,g,b,a,u,v,w]...],"i"}}` (floats as quoted IEEE bits). Applied
  to `host/` (gitignored; 2 edits, 0 manual). Non-strip rows of the projectile sweep are byte-identical to g5p1 (`grep -v '"strip"'`).
- **Runs.** `reports/tmp-7c/bin/run-proj-probe.sh h3` and `h4`: 60 strip rows (15 types x 4 states), `cmp`-equal records and logs.
- **Port.** `trs_present::vertex_strip` (`VertexStrip.cs`: `PrepareStrip`, `PrepareStripWithProceduralPadding` with the Catmull-Rom padding,
  `PrepareIndices`, `AddVertexPair`, `DrawTrail` as `trail()`), `trs_present::strip_drawers` (the colour and width functions of
  MagicMissile, FlameLash, LightDisc, RainbowRod, the gem staff shots and FinalFractalHelper's profiles; `GetLerpValue` clamp flags as
  vanilla's). Example `strip_check` prints the same rows; `tools/strip-compare.py` compares them per state (misc, n, every vertex, indices).
- **Finding (79, RainbowRod).** Vanilla's `hslToRgb` on a negative hue keeps a negative channel and writes it as a byte mod 256 (the
  blue channel of 79 at 26 vertices per state), while the port saturated it to 0. A value above 255 stays 255 in vanilla. Fixed in
  `npc_draw::hsl_to_rgb` (shared; `round_even`): 480 vertices of 79 agree (the last two vertices of each strip are 0 in both; the port's
  `color_i` clamp).
- **Result.** `tools/strip-compare.py` (h3 vanilla, `strip-port-s3b`): PASS 14 of 15 types: 16, 34, 79, 106, 121-126, 597, 933, 1100, 1120.
  946 (EmpressBladeDrawer) is not ported: its colours are `GetFairyQueenWeaponsColor` (the owner's name, `Player.maxMinions`, the key index),
  which the state lines do not carry; it moves to s4 with a probe change. 995 is s6.
- **Gates after s3.** Projectile `V1=g5p1 V2=g5p2 proj-check.sh s3a`: `types 1136; PASS 1092; NO_PORT_PATH 44; THROWS 3` (unchanged).
  NPC `V1=g5n1 V2=g5n2 check.sh s3a`: `types 697; PASS 685; NO_PORT_PATH 8; THROWS 4` (unchanged).

## 7g4 s4 status (2026-12-10): the drawers' uniforms and the call sites (14 of the 15 strip types)

- **Uniforms.** `strip_drawers::Uniforms` (`col`, `sec`, `sat`, `op`, `ssd`) per drawer, as the `Use*` calls of its `Draw`:
  MagicMissile, LightDisc (sat -2.8, op 2), FlameLash (sat -2, op `Lerp(4, 8, transitToDark)`), RainbowRod (sat -2.8, op 4), the gem
  staff shots (sat -2.8, op 2, 3 for 123), FinalFractalHelper (ssd (4, 0, 0, 4); the defaults otherwise). `strip-compare.py` compares `u`
  with vanilla's record: equal for all 14 types (the 56 strips of the four states of each type).
- **Call sites.** `strip_drawers::strip_draw` is the per-type dispatch of the Main.cs call sites (28705 FlameLash, 28709 MagicMissile,
  28713 gem staff, 28755 LightDisc, 28759 FinalFractalHelper, 28763 RainbowRod); `strip_json` is the record's row.
- **Not done in s4: 946 (EmpressBladeDrawer).** Its `ColorStart`/`ColorEnd` are `Projectile.GetFairyQueenWeaponsColor(0, 0, ...)`:
  `GetFairyQueenWeaponsColorFull` switches on the owner's name (about twenty developer names, some reading `player.Center`), and
  the hue uses `Player.maxMinions` and `proj.IndexForVisuals`. The sweep's state lines carry none of these, and the port has the full
  switch only inside `proj_draw_afterimage` (the 7d4 colour helpers). A port of the drawer needs the probe to print the owner's name,
  `maxMinions`, the key index and `Opacity`, and the colour helper ported in `strip_drawers` (or shared). Left open: 946 stays NO_PORT_PATH.
- **Not done in s4: the 933/1100 afterimage (Main.cs 30699-31717, `DrawPrettyStarSparkle`, the item sheet chosen by `ai[1]`).** The
  FinalFractal afterimage branches (30704-30709 item sheets, 30776, 31015, 31426, 31460, 31662-31715) are still routed to 30699 by
  `DRAW_PORTED_EXCEPT`. Their sprites are the only missing part of 933 and 1100 after the strip.
- **Not done in s4: the native client draw.** The client's projectile layer draws the strips of no type yet (`Scene.misc`); see s5.

## 7g4 s5 status (2026-12-10): the projectile sweep, 12 more types PASS (1104)

- **Routing.** `tools/gen-proj-draw-tables.py`: the six strip lines of the 14 types (28705, 28709, 28713, 28755, 28759, 28763) are
  `DRAW_PORTED_7G4_S5` (ported lines: the dispatch goes on to the later ported cases, which draw the sprites; the strip is built by
  the caller). 946 (28767) and 995 (28693) stay routed. `proj_draw_tables.rs` regenerated (21 unported draw cases).
- **Checker.** `examples/proj_sweep_check.rs` prints the strip row after each state's route line (`strip_drawers::strip_json`), for the
  14 types. `tools/proj-sweep-compare.py`: vanilla's strip rows and the port's are compared per state (misc, `u`, `n`, `v`, `i`),
  counted in the state's bad draws; only for states routed `generic`.
- **Result** (`V1=h3 V2=h4 tools/../reports/tmp-7c/bin/proj-check.sh s5a`, runs `h3`/`h4` cmp-equal): `types 1136; PASS 1104; NO_PORT_PATH 32;
  THROWS 3; DRAW 0`. New PASS (12): 16, 34, 79, 106, 121, 122, 123, 124, 125, 126, 597, 1120. No type lost.
- **Still NO_PORT_PATH, with the reason.** 933 and 1100 (`case:30699`: the afterimage branches, s4 above); 946 (`case:28767`: the colours,
  s4 above); 995 (`case:28693` and THROWS: s6).
- **Not promoted to the client (decision).** `tools/proj-sweep-status.json` (which `gen-proj-ported-draw.py` reads for the client's
  `PORTED_DRAW`) is NOT updated to 1104: the native client draws no strip yet (its layer builds sprites only, and `Scene.misc` is
  not filled), so promoting these 12 types would show sprites without their trails. The sweep's own status for this run is
  `reports/tmp-7c/probe-sweep/proj-status-s5a.json`. Next: wire the strip into the client (`trs_client/src/projectiles.rs`: `MiscDraw`
  from `strip_draw`, the projection and the images), then promote the 12 types in the committed status and regenerate `PORTED_DRAW`.
- **Gates.** Projectile 1104 (above; the 1092 of the previous PASS list all still PASS). NPC `V1=g5n1 V2=g5n2 check.sh s5` is run in the final gate.

## 7g4 s6 status (2026-12-10): 995 `_stardewAnimation` not ported

- The sweep's 995 throws (`NullReferenceException` in `Main.DrawProjDirect`, 28693): `_stardewAnimation` is created only in
  `PostContentLoadInitialize` (Main.cs 11035), which the headless probe never runs. A probe-side create would only move the
  throw: the animation itself (`GameContent/Animations/StardewValleyAnimation.cs`, `Segments.cs`, `Actions.cs`: about 1,600
  lines, with `MaskedFadeEffect` and `Main.Transform`) has no port. s6 is therefore a separate port of the animation system,
  not a probe change. 995 stays NO_PORT_PATH and THROWS.

## 7g4 status (final, 2026-12-10)

- Commits: d96b70d (s4/s5 uniforms, call sites, comparer rows), ff7c80b (946 EmpressBladeDrawer), 8be1e58, 29c4ea9 (status), then
  1286c9b (933 and 1100 sprites) and 1e3350f (the client strip layer and the promotion).
- Vertex strips: `strip-compare.py` matches vanilla for 15 types (misc, uniforms `u`, vertices, indices).
- **s4 afterimage sprites (933, 1100), done.** `proj_draw_afterimage::draw_list` now draws them (Main.cs 30704-30709, 30776-30800,
  31015, 31460, 31662, 31702-31716): the item sheet of `ai[1]` (`Item_<ai[1]>`, `TextureAssets.Item.IndexInRange` = `ItemID.Count` 6196;
  a display doll uses `Item_4956` / `Item_5669`), origin and `-PI/4 * spriteDirection` rotation, the 60-point trail (`num166` 60,
  `num165` -15, scale to 1) with its colour (`White * lerp(0, TrailCacheLength, num176) * Opacity * fade(localAI[0] - k)`), the body
  fade, and `DrawPrettyStarSparkle` with the `FinalFractalHelper` profile (`fractal_profile`, tip at `rotation - PI/2` times the half
  blade length). The routing exception of 30699 is gone (`DRAW_PORTED_EXCEPT`, tables regenerated: 19 unported draw cases).
  The sweep compares sprites and strip per quad (blend, shader, strip fields): 933 and 1100 PASS in all four states. The display-doll
  (`flag`) branch is ported from the source but no sweep state has `flag` on, so it is not checked.
- Projectile sweep (`proj-check.sh fin1`, V1=h3 V2=h4, no new vanilla run: the recorder did not change): types 1136; PASS 1107;
  NO_PORT_PATH 29; THROWS 3; DRAW 0; UNSTABLE 0. New PASS vs the 1092 of 7g3: 16, 34, 79, 106, 121-126, 597, 933, 946, 1100, 1120.
  No type lost.
- NPC sweep (`check.sh fin1`, V1=g5n1 V2=g5n2): types 697; PASS 685; NO_PORT_PATH 8; THROWS 4; unchanged.
- **Client strip layer (TRS_PROJ=1; flag off runs nothing).** `Projs::draw` builds the strip of the 15 types (`strip_of`: `StripState` from
  the row, its trail and `Main.GlobalTimeWrappedHourly`; 946's colours from `empress_colours`), `strip_drawers::strip_misc` turns it
  into a `MiscDraw` (the pass's registers from the drawer's uniforms with `uSourceRect` (0, 0, 4, 4) and the image sizes, the
  vertices as `MiscVertex`, the XNA `short` indices as `u16`), `strip_images` gives the `Images/Extra_N` of the registration
  (MagicMissile 192/194/193, FlameLash 191/189/190, RainbowRod and the gem staff shots 195/197/196, LightDisc 195/195/252,
  FinalFractalHelper rebinds 201/193, EmpressBlade 209/210), `Content::misc_image` loads them as standalone misc images
  (`Projs::prepare_misc`), and `main.rs` hands the list to `Scene.misc` with `after_sprites` = the sprites already queued (vanilla
  draws the strip, then the projectile's sprites). The light disc (106) and the fractal draw no strip for a display doll (`!flag`
  at 28755/28759). A strip whose image is not loaded yet is skipped (counted in the report as waiting for an image).
  Blend alpha, cull `CullCounterClockwise`, sampler `LinearWrap` (the `MiscShaderData` default).
- **View matrix.** `strip_drawers::normalized_view_matrix`: `UseProjectionMatrix` is `GameViewMatrix.NormalizedTransformationMatrix`
  = zoom * T(1/256) * T(-0.5) * ortho(0, w, h, 0). The `-0.5` and `1/256` terms are also in the SpriteBatch quads' own transform
  (the D3D half-pixel correction and `_transformationMatrix`), where they cancel against the strip's; the client's sprite pass has
  neither, so the strip uses zoom * ortho only and stays aligned with its sprites (relative offset 0 as in vanilla). Zoom is about
  the view's top left, as the client's `zoomed` scales its sprites. Same reasoning for `UseSpriteTransformMatrix` (the cloud
  draw, not wired).
- **Cull state.** The batch's `Main.Rasterizer` is `CullCounterClockwise` for the upright view and `CullClockwise` when the local
  player's `gravDir` is not 1 (Main.cs 63370-63376, with `GameViewMatrix.Effects` flipping the view): a local-player value the
  client does not have, so the strip is always `CullCounterClockwise` and the view is never flipped (user decision to list, below).
- **Promotion.** `tools/proj-sweep-status.json` is the sweep's `proj-status-t1a.json` (1107 PASS; the file is copied from the
  sweep's output, as in the 7d notes), `gen-proj-ported-draw.py` regenerated `PORTED_DRAW` (1106 types; type 0 is not a drawn
  type), `--check` ok. `drawable` now includes the 15 strip types.
- Tests: `a_strip_projectile_gives_a_misc_draw` (strip, registers, images, placement, a missing image waits, doll rule),
  `strip_types_read_their_trail`, `view_matrix_maps_the_corners_of_the_viewport`, `every_strip_type_has_its_images_and_a_pass`.
  No window or play test was run: the GPU pass is checked by `misc_gpu` (16 passes, 6144 pixels exact), the strip vertices and
  uniforms by the sweep, the registers/matrix wiring by the unit tests; the composed on-screen result is NOT looked at.
- BG: `bg-draw-check.sh p21`: `port states 600 PASS 600 FAIL 0`, `draw PASS 360 / 360 in scope`.
- Player baselines (`player_drawset_check`): `7e8s4a` states 1388 pass 1388; body 1367 pass, 0 fail, 18 not comparable, 3 no record; head 1388/1388;
  round trip 1388; `"status": "FAIL"` 0. `7g3j5a` states 1652 pass 1652; body 1611/0/36 NC/5 no record; head 1652; `"status": "FAIL"` 0.
- Flag-off world snapshot (`world_snapshot ... 2145,274 960x540 1 12:00`, TRS_PLAYERS/TRS_DYES/TRS_PROJ unset): `cmp` with
  `reports/tmp-7c/ws/base.png` identical. `shader_check` (LensFlare, pass 62): cases 21780, mismatches 0, PASS, three controls caught.
  Misc GPU: `misc GPU check: passes 16, draws 32, pixels 6144, exact 6144, ... beyond one step 0: PASS`. Cargo tests (trs_render,
  trs_render_vk, trs_present, trs_client, trs_world, TRS_REQUIRE_GPU=1): every target ok, 0 failed.
- **Not done, with the reason.**
  1. **995** (`_stardewAnimation`): needs the animation system (`StardewValleyAnimation.cs`, `Segments.cs`, `Actions.cs`, about 1,600 lines,
     with `MaskedFadeEffect` and `Main.Transform`); the probe throws because `PostContentLoadInitialize` never runs (Main.cs 11035). Left, only described.
  2. **The client cloud draw** stays on `ShaderId::HORIZON_CLOUDS` (LensFlare maths). The real pass is the misc vertex pass `HorizonClouds`
     (58), drawn in `NextHorizonRenderer.CloudsEnd` per cloud with `uColor` = the sun or moon colour (`HorizonHelper.GetCelestialBodyColors`,
     `AuroraSky.ModifyTileColor`), `uShaderSpecificData` = (`LastCelestialBodyPosition * ScreenSize`, visibility, 0) and
     `UseSpriteTransformMatrix(LatestSurfaceBackgroundBeginner.transformMatrix)`. What is missing in the port: `LastCelestialBodyPosition`
     (the sun/moon draw does not output it: `bg_sky` says "not here"), `Main.SmoothedMushroomLightInfluence` in `GetVisibilities`
     (a client-smoothed value of the local player's mushroom zone; the client has only the 0.0 stand-in `temp_mushroom_influence`),
     the moon colour table and `moonType`/`moonPhase` inputs, and the aurora's `_lastSkyColor` (state not fed). There is also no
     vanilla record of the cloud shader output (the probe uses `EmptyHorizonRenderer`). Because it needs a client-kept smoothed
     local-player value (new), the stand-in is left; `bg-draw-check` 360/360 and the sky cloud digest 600/600 are unchanged.
  3. **DrawPlayer_MakeIntoFirstFractalAfterImage (7e7 leftover)** does not fall out of the projectile code: its input is the owner's visual clone
     in `DrawSuperSpecialProjectiles` (Main.cs 39095: `CopyVisuals`, `isFirstFractalAfterImage`, `ResetEffects`, `UpdateDyes`,
     `itemAnimation = localAI[0]`, `Center = proj.Center - ...`), which the player probe does not emit (needs a probe state with a clone
     player and a new player run); listed, not checked.
  4. **Display-doll branches** of 933/1100/106 (sprites and strip rule) are ported from the source but no sweep state sets `flag`.
  5. **Item sheets by `ai[1]`**: the client requests `Item_<ai[1]>` per row (`names_of`); an out-of-range id keeps the projectile sheet as vanilla.
- **Decisions for the user (not taken here).**
  - `Main.Rasterizer` / `GameViewMatrix.Effects` follow the local player's `gravDir` (a local-player value): the client keeps the upright
    view and `CullCounterClockwise` for strips until the user decides how the client gets it.
  - `Main.SmoothedMushroomLightInfluence` (client-smoothed from the local player's mushroom tiles) for the real `HorizonClouds`.
  - OUR_FAVORITE (255,231,69) for profile 1123 stays a stand-in for a user option at its vanilla default (earlier decision note).
  - The six open 7e decisions and sampler 1 are untouched.

## Handoff (after 7g4, final)

- **Done:** 7g4 except 995 and the real cloud draw: strips (15 types equal to vanilla), the drawers' uniforms and call sites, the 933/1100
  sprites, the client strip layer, projectile sweep 1107 PASS (NPC 685), `tools/proj-sweep-status.json` promoted (`PORTED_DRAW` 1106).
- **Open:** 995 (the Stardew animation system, about 1,600 lines; its probe throw is that `PostContentLoadInitialize` never runs; a port
  of `StardewValleyAnimation`/`Segments`/`Actions` plus the `MaskedFade` pass use is its own step). The cloud draw to the misc
  `HorizonClouds` (pass 58) needs `LastCelestialBodyPosition` from the sun/moon draw, the moon colour inputs, `SmoothedMushroomLightInfluence`
  (a user decision) and the aurora's `_lastSkyColor`; until then `ShaderId::HORIZON_CLOUDS` (LensFlare maths) stays. The first-fractal
  afterimage of the player (`DrawPlayer_MakeIntoFirstFractalAfterImage`) needs a clone-player probe state.
- **Next (7g5 and later, on the user's go):** the screen/sky shaders; then the open decisions above.
- **Waiting for the user:** the `gravDir` view/cull rule, the mushroom smoothing, the six open 7e decisions and sampler 1.
- **Not verified:** no window or play test; the strips are not looked at on screen.

## 7g5 slices (2026-12-10): screen shaders, scene filters and sky passes

**Measured first** (`pristine/Terraria`; `tools/shader-inventory-status.json`; the extraction in `~/.cache/xnb-shaders/work-7g1b`):
- **ScreenShader.xnb: 27 passes, all `ps_2_0`, no vertex stage** (0 `vs` lines in the disassembly). Pass names in order: Default, OverlayGlow, FilterColor, FilterInvert, FilterMoonLord, FilterGraveyard, FilterSepia, FilterNoir, FilterTower, MonoFix, FilterBloodMoon, FilterMiniTower, FilterMoonLordShake, FilterSandstormForeground, FilterSandstormBackground, FilterBlizzardForeground, FilterBlizzardBackground, FilterHeatDistortion, FilterWaterDistortion, WaterDebugDraw, FilterCrystalDestructionColor, FilterCrystalDestructionVortex, FilterCrystalWin, FilterTest, FilterTest2, FilterTest3, FilterCRT.
- **Bound by a registration: 23 passes.** `WaterDebugDraw` is bound by `GameShaders.Misc` (DyeInitializer 429, `Main.ScreenShaderRef`). Not bound by anything in pristine: **Default, OverlayGlow, FilterColor, MonoFix** (4, recorded, not ported).
- **Filters.Scene: 27 entries, not 25** (`Initializers/ScreenEffectInitializer.cs`, `Filters.Scene["..."] =` count 27). **Overlays.Scene: 2** (Sandstorm, Blizzard: each a `SimpleOverlay` with a second shader, `FilterSandstormBackground`, `FilterBlizzardBackground`). **SkyManager: 19 skies** (LoadSkies). The 7f7a registry `VANILLA_FILTERS` (`trs_present/src/sky_registry.rs` 594) lists the same 27 names as vanilla (diff empty), so the "26" of the 7f notes was wrong too.
- **Filter to pass** (from the registrations): Nebula, Solar, Stardust, Vortex → FilterTower (the colour and opacity differ per entry); MonolithNebula/Solar/Stardust/Vortex → FilterMiniTower; MoonLord and MonolithMoonLord → FilterMoonLord (`MoonLordScreenShaderData`, aim at the player for the Monolith); MoonLordShake → FilterMoonLordShake; Graveyard → FilterGraveyard; testInvert → FilterInvert; BloodMoon → FilterBloodMoon; Sepia → FilterSepia; Noir → FilterNoir; Sandstorm → FilterSandstormForeground (+ overlay Background); Blizzard → FilterBlizzardForeground (+ overlay Background); HeatDistortion → FilterHeatDistortion; WaterDistortion → FilterWaterDistortion (`WaterShaderData`, ripples queued from `Gore.cs` 1040, `Projectile.cs` 32324, `FakeFishParticle.cs` 184); CrystalDestructionColor/Vortex and CrystalWin → their passes (NPC.cs 41407, Projectile.cs 37017-37081, Main.cs 24312-24320); Test, Test2, Test3, CRT → their test passes (no game caller found yet: to check).
- **Who activates a filter** (`SceneState.cs`): the biome loop (`ManageSpecialBiomeVisuals`, 370-398) turns the 19 sky-linked filters on and off; Graveyard, Noir, WaterDistortion, Sandstorm, HeatDistortion and Blizzard are read per frame (`SceneState.cs` 132-227); `Main.cs` 17229 updates `Filters.Scene` and `Overlays.Scene` every frame.
- **The whole-frame path:** vanilla captures the scene (`Graphics/Capture/CaptureCamera.cs` 225-234: `Filters.Scene.BeginCapture` / `EndCapture` with two filter buffers), then each active filter is a full-screen pass that reads the capture. The port has no render-to-texture pass that a later pass can sample: `trs_render_vk` has one whole-frame offscreen target (`Offscreen`, lib.rs 217-270) and `read_pixels` only. **The screen filters need a new two-pass frame path.**
- **Skies with a shader pass:** only `AuroraSky` (`DrawAuroraSky`, AuroraSky.cs 66-68 and 403: `GameShaders.Misc["Aurora"]`, misc pass 0 with a vertex stage, which 7g4 ported; its vertex strip is the 7g4 strip machinery). `MoonLordSky` (a black tile at intensity), the pillar skies and the rest draw with `SpriteBatch` only (no shader call in their files). So "the sky passes of 7f" are the Aurora strip plus the filters.
- **The NPCs** (`tools/npc-sweep-status.json` and the 7g5base compare): 396, 397, 398, 400 NO_PORT_PATH (the Moon Lord parts); 422, 493, 507, 517 THROWS (the lunar pillar shields); 548 NO_PORT_PATH; 636, 657, 681 NO_PORT_PATH. **Their draws, read in the pristine:**
  - The pillar shields (Main.cs 24474-24600) draw the `ForceField` misc pass (7g4, pass 2) and set their filter's intensity and progress (`Filters.Scene[key]`, key Vortex/Nebula/Solar/Stardust). Their THROWS is the probe: `ScreenEffectInitializer.Load()` runs only in `PostContentLoadInitialize` (Main.cs 11032), which the headless probe never reaches, so `Filters.Scene["Vortex"]` is null (NullReferenceException). The Aurora throw is the same cause (`SkyManager` key 'Aurora' absent).
  - The Moon Lord parts: `GetMoonLordColoring` (Main.cs 26725) reads the static `MoonLordScreenShaderData.LatestFilterStrength`, which the filter's `Apply` sets from `Main.SceneMetrics.Center` (the **local player's** scene centre: a user decision, see below). The index (`UpdateMoonLordIndex`, reads NPC 398 and 400 state) is snapshot data.
  - **Empress of Light (636)**: draws `GameShaders.Misc["HallowBoss"]` (Main.cs 27024, pass 3, ported in 7g4). **Town slime rainbow (681)**: `GameShaders.Misc["RainbowTownSlime"]` (Main.cs 25795, pass 11, ported in 7g4). **Queen slime boss (657)**: `GameShaders.Misc["QueenSlime"]` (Main.cs 23979-24011, pass 10, ported in 7g4) and a `PixelShader` effect (`pixelShader.CurrentTechnique.Passes[0].Apply()`, the PixelShader family). **None of the three needs a screen pass.** Their NO_PORT_PATH is a missing NPC draw route in the port, not 7g5. Stated in the table below, not assumed.
  - **Eternia crystal (548)**: no shader or filter call found in its draw (no `case 548` in Main.cs; no `GameShaders`/`Filters` call in its NPC.cs case). Its reason is not 7g5 by the code; to check in the sweep (slice s6).
- **User decisions this step (not taken):** (1) `MoonLordScreenShaderData.LatestFilterStrength` is set from `Main.SceneMetrics.Center` (the local player's position) in the filter's `Apply`; the port needs a stand-in for the Moon Lord colouring until the user decides how the client gets the value. (2) The filter's `uTime`/clock inputs: the filters read `Main.GlobalTimeWrappedHourly` (snapshot clock, as 7g4). (3) The six open 7e decisions and sampler 1 are untouched.

| slice | what | files | gate |
|---|---|---|---|
| **1** | this table, the measurements above | this plan | committed |
| **s1** the binding | the pass-to-body binding of ScreenShader.xnb (27 ps-only passes: object id = pass index + 1, the same reverse-order record rule as PixelShader, no vertex-bearing pass): extend `tools/pixel-shader-passes.py` to take the effect name (new file `tools/screen-shader-passes.py`, the old one stays), its status `tools/screen-shader-passes-status.json` | `tools/screen-shader-passes.py` (new), `tools/screen-shader-passes-status.json` (new) | checks C1-C5 analogues hold (27 passes, 27 bodies, names, ids); by-name check against the 23 registrations; the negative controls (shift by one; wrong id) are caught |
| **s2** CPU reference and GLSL | `tools/gen-screen-glsl.py` writes `trs_render_vk/shaders/screen/sNN.frag` for the 23 bound passes (the named uniforms from the CTAB and the preshader map; the samplers `uImage0..3`); the CPU reference in `shader_ref.rs` (the ops the bodies use: check the set first) | `tools/gen-screen-glsl.py` (new), `trs_render_vk/shaders/screen/` (generated), `trs_present/src/screen_program.rs` (generated) | `shader_check` for the 23 passes: 0 mismatches over the synthetic cases, controls caught |
| **s3** GPU check | per pass: the GLSL on the device against the CPU reference on the same synthetic input image (a texel grid), tolerance one 8-bit step (as 7g1/7g4) | `trs_render_vk/tests/screen_gpu.rs` (new) | `TRS_REQUIRE_GPU=1`: every bound pass within one step, controls caught |
| **s4** the two-pass frame | a scene capture (the frame so far into an image) and a full-screen pass that samples it, in the renderer; the filter list runs in the order of `EffectPriority` (vanilla's `FilterManager`); a **registry that mods can add to** (name, pass, priority, parameters) per plan §10 | `trs_render_vk/src/lib.rs` (capture target, second pass), `trs_render/src/shaders.rs` (registry), `trs_render/src/lib.rs` | device test: a captured frame through one filter equals the CPU reference on the same input; flag off: `world_snapshot` byte-identical to `reports/tmp-7c/ws/base.png` |
| **s5** filter parameters | the update/apply logic of the filters that decide their parameters (SceneState 132-227 and 370-398, Main.cs 24312-24596, Projectile.cs 37017-37081, NPC.cs 41407, MoonLordScreenShaderData `UpdateMoonLordIndex`), with the local-player values as a stand-in (listed); the probe records the filter state per tick (new run letters, a recorder change in `tools/rewriter`, `host/` regenerated by the rewriter only); checker per state | `trs_present/src/filter_state.rs` (new), `tools/filter-state-status.json` (new), `trs_present/examples/filter_state_check.rs` (new), `tools/rewriter` | filter parameters per state equal vanilla's record (cmp-equal runs); the stand-in list printed |
| **s6** the probe load and the NPCs | run `ScreenEffectInitializer.Load()` in the probe (the pillars and Aurora stop throwing; the rewriter's probe target, not a hand edit); the pillar shields (422, 493, 507, 517) through the sweep; the Moon Lord parts (396, 397, 398, 400) through the sweep with the stand-in; Aurora's strip (7g4 machinery) and its draw | `tools/rewriter` (probe target), `trs_present/src/npc_draw.rs` (pillars), `tools/npc-sweep-status.json`, `tools/gen-npc-ported-draw.py` | NPC PASS per type only where the quads are equal incl. blend and shader fields; counts before and after printed (NPC 685 before) |
| **s7** the NPCs with no screen pass | 636, 657, 681 (misc passes of 7g4): route the draws in the NPC layer (not a 7g5 shader job; listed here so the plan says so); 548: find its reason first | `trs_present/src/npc_draw.rs`, `trs_client/src/npcs.rs` | per type PASS in the sweep, or the reason written |
| **s8** close-out | 7g5 status, Handoff (after 7g5), the 7g5 row of the 7g table, the gates on the final tree | plan 69 | the gates printed in the report |

**Order and the stop rule.** s1 and s2 are independent of the renderer; s3 needs s2; s4 needs s2 and the renderer; s5 and s6 need the probe change (the rewriter); s7 is independent of the screen path. Each slice is committed when it PASSes. A slice that stalls on a hard reverse-engineering problem is written up here with the evidence and the next slice goes on. **Blocked on the user:** the Moon Lord `LatestFilterStrength` (the local player's scene centre) and the six open 7e decisions.

## 7g5 s1 status (2026-12-10): the ScreenShader binding

- `tools/screen-shader-passes.py` (new; the PixelShader tool is unchanged) binds the 27 passes of ScreenShader.xnb to their bodies: 27 bodies, all `ps_2_0`, no vertex stage, object id = 27 - record position, body N = pass index. Output `tools/screen-shader-passes-status.json`.
- Checks C1-C6 hold: structure, object table `[0][27]`, ids against the file and the disassembly's pass blocks, headers, pass names, and by name against the pristine registrations (ScreenEffectInitializer, DyeInitializer): 23 passes bound, unbound Default, FilterColor, MonoFix, OverlayGlow.
- Negative controls, all caught: header = object id (27 of 27 passes disagree), shifted pass index, wrong object id.
- Run: `python3 tools/screen-shader-passes.py ~/.cache/xnb-shaders/work-7g1b`: `PASS: 27 passes, 27 bodies (all ps_2_0); C1-C6 hold`.
- Next: s2 (CPU reference and GLSL for the 23 bound passes). Not started in this stop.

## 7g5 s2 status (2026-12-10): the 23 bound screen passes on the CPU and as GLSL

- `tools/gen-screen-glsl.py` (new) writes `trs_present/src/screen_program.rs` (`SCREEN_PASSES`: the 23 bound passes as `DyePass` records, pass-index order) and `trs_render_vk/shaders/screen/sNN.frag` (NN = the vanilla pass index; the bound passes are 3-8, 10-26). Binding from `tools/screen-shader-passes-status.json` (s1); named parameters from the preshader analysis (`pixel-shader-preshaders.py` `effect_table`): 16 names (uColor, uDirection, uImageOffset, uImageSize0-3, uIntensity, uMultiChunkScene, uOpacity, uProgress, uSceneOffset, uSceneSize, uScreenPosition, uScreenResolution, uSecondaryColor, uTargetPosition, uTime, uZoom).
- The translator and the CPU reference gained `nrm` (xyz normalise; FilterSepia writes r2.xyz) and `log` (log2 |x|; FilterSepia/FilterInvert use it on a component). Both were missing and added as new cases only: no existing op changed.
- `trs_present::dye_draw::dye_block_with` (the lookup variant; `dye_block` delegates to it), `trs_present::screen_draw` (`ScreenParams`, `block`, `cpu_program`, `run_pixel`), `examples/screen_check.rs`.
- **Check** `cargo run --release -p trs_present --example screen_check`: passes 23, 40 cases x 64 px = 58880 pixel runs, errors 0, nonfinite 0. Controls, each caught by at least one pass: scene (the frame made constant: 21 of 23), params (opacity and intensity +0.25: 20 of 23), binding (the next pass's block: 21 of 23). `PASS`.
- **GLSL through naga**: `trs_render_vk/build.rs` now compiles `shaders/screen/` (23 fragments and `fullscreen.vert`, a hand-written full-screen triangle): all validate.
- `uTime` is the snapshot's clock in the check's parameter set (no client clock).
- Not done here: the device run (s3), the frame path (s4).

## 7g5 status (2026-12-10): partial, s1 and s2 done

- **Done and committed:** the measured table (0c1dce4); s1 the ScreenShader binding (033256a, `tools/screen-shader-passes.py`, 23 of 27 passes bound by registration); s2 the 23 bound passes on the CPU and as GLSL (6c9b3d0): `tools/gen-screen-glsl.py`, `screen_program.rs` (`SCREEN_PASSES`), `screen_draw.rs` (`ScreenParams`, `block`, `cpu_program`, `run_pixel`), `dye_block_with`, the `nrm` and `log` ops in the translator and the CPU reference, `examples/screen_check.rs` (PASS: 58880 pixel runs, 0 errors, 0 nonfinite; controls caught by 21, 20 and 21 passes), and `build.rs` compiling `shaders/screen/` through naga (all 23 fragments and `fullscreen.vert` validate).
- **Gates on the tree at this stop** (the brief's list): NPC `V1=g5n1 V2=g5n2 check.sh 7g5s2`: `types 697; PASS 685; NO_PORT_PATH 8; THROWS 4` (unchanged); projectile `V1=h3 V2=h4 proj-check.sh 7g5s2`: `types 1136; PASS 1107; NO_PORT_PATH 29; THROWS 3; DRAW 0; UNSTABLE 0` (unchanged); player `7e8s4a`: states 1388 pass 1388, body 1367/0/18 NC/3 no record, head 1388/1388, `"status": "FAIL"` 0; player `7g3j5a`: states 1652 pass 1652, body 1611/0/36 NC/5 no record, head 1652/1652, FAIL 0; BG `bg-draw-check.sh p21`: draw PASS 360/360, port states 600 PASS 600; flag-off `world_snapshot` (The_Dope_Base, 2145,274 960x540 1 12:00, TRS_PLAYERS/TRS_DYES/TRS_PROJ/TRS_BG/TRS_PAINT/TRS_NPCS/TRS_DUST unset) `cmp` with `reports/tmp-7c/ws/base.png`: identical; `shader_check` (PixelShader, LensFlare, pass 62): cases 21780, mismatches 0, PASS, three controls caught; `screen_check`: PASS; cargo tests (`TRS_REQUIRE_GPU=1`, `TRS_SHADER_ASM` and `TRS_TILE_ASM` set, `--no-fail-fast`, trs_render, trs_render_vk, trs_present, trs_client, trs_world): 19 test targets, 0 failed (one unit test that asserted `log` was refused was moved to `texkill`, the same intent). Server sweep: not run (the snapshot did not change).
- **Open, with the evidence:**
  - **s3 (device check of the 23 passes):** needs the frame path of s4 (the device test drives a screen draw through the renderer). Not started.
  - **s4 (the two-pass frame path):** a scene capture and a full-screen pass in `trs_render_vk/src/lib.rs`. The renderer records the frame in one dynamic-rendering pass (`begin_rendering` at ~940, `end_rendering` at ~1011), so the capture needs an end, a copy into a sampled image, and a second pass; plus per-pass pipelines, a block buffer and the scene API (`Scene.screen`). The flag-off rule (no resources for a scene without filters) is part of it. Not started.
  - **s5 (filter registry and parameters, probe recorder):** the registry in `trs_render`/`trs_present`, the filter parameter logic of SceneState, Main, Projectile, NPC and MoonLordScreenShaderData, and a recorder change in `tools/rewriter` with new vanilla run letters. Not started.
  - **s6 (probe load and the NPCs):** the four pillar NPCs (422, 493, 507, 517) throw because `ScreenEffectInitializer.Load()` runs only in `PostContentLoadInitialize` (Main.cs 11032), which the headless probe does not reach. The Empress (636), town slime rainbow (681) and queen slime boss (657) draw 7g4 misc passes (HallowBoss, RainbowTownSlime, QueenSlime), so their NO_PORT_PATH is a missing NPC draw route. The Moon Lord parts (396, 397, 398, 400) need `LatestFilterStrength` (set from `Main.SceneMetrics.Center`, the local player's scene centre: a user decision, not a clock). Eternia crystal (548): no shader or filter call in its draw; its reason is not found yet. Not started.
  - **s7 (client wiring behind the flags) and s8 (close-out):** depend on s3-s6.
- **Decisions for the user (not taken):** `MoonLordScreenShaderData.LatestFilterStrength` (the local player's scene centre) for the Moon Lord colouring: a stand-in or the decision how the client gets it. The six open 7e decisions and sampler 1 are untouched.
- **Handoff (after 7g5 partial):** the next slice is s3 with s4 (they are one piece of work: the device test needs the frame path). The inputs are ready: `SCREEN_PASSES` and `screen_draw::run_pixel` (CPU reference), `shaders/screen/sNN.frag` (naga-validated), `fullscreen.vert`, and the pass names in `tools/screen-shader-passes-status.json`. Then s5, s6 (the probe load through `tools/rewriter`, new run letters, the NPC routes), s7, s8.

## 7g5 status (final) (2026-12-10)

**Done and committed** (84ca33f, 446ad77, 6f68fa4, 9fe1e6a, 026cc8e, 743925b, 602915a, and this close-out):

- **s3+s4, the frame path.** `trs_render::ScreenDraw` and `Scene.screen`; `trs_render_vk/src/screen.rs` (`ScreenGpu`, created lazily: a scene without screen draws creates nothing and draws straight to the target). With screen draws the sprites and misc draws go to a capture image, and each filter is a full-screen triangle pass reading the one before (two images ping-pong; the last pass writes the target). Pipelines: 23 passes x 2 blends. The tint (`v0`, `Main.ColorOfTheSkies` as `FilterManager.EndCapture` sets it) reaches passes 13, 14, 15, 16, 19, 25. Device check (`trs_render_vk/tests/screen_gpu.rs`, 5 tests, point-sampled): `screen GPU check: passes 23, draws 69, pixels 52992, exact 52991, within one 8-bit step 1, beyond one step 0, worst step 1: PASS`; 0 validation errors. Negative controls caught: registers zeroed 18 of 23, scene left out 21 of 23, samplers 1 and 2 swapped 1 of 23, linear scene sampler 7 of 23; a chain of three filters (Sepia, Invert, Noir) 0 beyond one step, control caught; additive and alpha blend onto the clear colour pass; an unbound pass index is skipped and counted (6 of 6); the tint check passes (5 passes read it). Flag-off `world_snapshot`: cmp-identical to `base.png`.
- **s5, the registry and the parameters.** `trs_present/src/filter_state.rs`: `FilterScene` with the 27 `Filters.Scene` and 2 `Overlays.Scene` entries (`vanilla_defs`), `bind_filter` / `bind_overlay` (a mod adds a filter or an overlay at load, PLATFORM_ARCHITECTURE.md section 10; a mod's own pass needs the renderer to hold that pass), `activate` / `deactivate`, the active list and fades (`FilterManager.Update`, `OverlayManager.Update`), `SceneState.ApplyVisuals`'s filter half (`ManageSpecialBiomeVisuals` for the filters and overlays, `UpdateGraveyard`, `UpdateShimmer`, the Graveyard, Noir, WaterDistortion, Sandstorm, HeatDistortion and Blizzard parameters) and the subclass updates (BloodMoon, Sepia, Sandstorm, Blizzard). Vanilla side: `FILTER_SWEEP=1` in `DrawRecordProbe.cs` (`reports/tmp-7c/bin/run-filter-probe.sh <label>`), runs `h1` and `h2`, cmp-equal: 120 input states x 150 ticks, 0 throws. Checker `trs_present/examples/filter_state_check.rs`: `states 120, lines 72600, mismatching lines 0`, 20 of the 27 filters seen active; three controls (tick length, the Noir clock, BehindBackwall flipped) caught. The probe also runs `ScreenEffectInitializer.Load()` in the NPC sweep.
- **s6, the NPCs.** NPC sweep `V1=g5n3 V2=g5n4` (new vanilla runs, the probe loads the screen filters, 0 draw throws): `types 697; PASS 691; NO_PORT_PATH 6; THROWS 0; DRAW 0; UNSTABLE 0` (was 685 / 8 / 4). **New PASS: 422, 493, 507, 517** (pillars: the body at the centre and four `GlowMask` copies along the velocity, `npc_draw_boss`), **548** (Eternia crystal: eight body copies at the bottom, the purple glow and the flare), **681** (rainbow town slime: the body and `Extra_250`). Projectile sweep `V1=h3 V2=h4`: `types 1136; PASS 1107; NO_PORT_PATH 29; THROWS 3` (unchanged). 548's reason: it is a plain draw route (no shader); the record carries no shader on any of these.

**Added after the first close-out (same day, under the existing go):**

- **657 (Queen Slime) PASS.** Its `FindFrame` (NPC.cs 67722) is ported in `npc_frame_singles.rs`; it reads `noGravity`, carried as a plain server value: status bit 13 of the NPC row (`SNAP_STATUS_NO_GRAVITY`, set in `SimHost.cs`), no layout change, so `SNAP_VERSION` stays 35. The probe alternates life (full, half) and `noGravity` over the plain 120 ticks of 657. Server check after the C# change: `[SIM] layout ok ... version=35`, `snapshot sweep: ticks 718, rows 13348 ... mismatches 0`.
- **636 (Empress of Light) PASS** in the sweep's quiet states (`ai[0]` 0, `ai[3]` 0): `empress_draw` in `npc_draw_boss.rs` ports the whole `DrawNPCDirect_HallowBoss` (the arm frames, the 8/9/10 rainbow copies, the phase-2 wings and the `NPC.ShouldEmpressBeEnraged` colour), but the sweep only draws the quiet state, so the copies (`ai[0]` 8, 9, 10) and phase 2 (`ai[3]` 1 or 3) are **ported literally and not verified** against vanilla. The `HallowBoss` misc pass the quad draws through is the 7g4 pass; the record carries no shader on it.
- **Filter parameters of the seven filters never active in the sweep:** `FILTER_SWEEP` now has four event states (the activation snippets of vanilla's `Main.Update`, `Projectile.cs` 37016, `Main.cs` 24310 and the pillar draw, run each tick): MoonLordShake (the Moon Lord countdown), CrystalDestructionColor and Vortex, CrystalWin, and the pillar shield's intensity and progress. `filter_state_check`: 124 states, 75601 lines, 0 mismatching, 24 of 27 filters seen; the other three (testInvert, Test, Test3) are **never activated anywhere in vanilla** (no `Activate` call in the pristine; only their registration), so there are no parameters to compare. The snippets are copies of the vanilla code in the probe (the code around them needs a running game): they verify the port's fades, list order and parameter writes, not the call sites.
- **The filters' noise images** (`Images/Misc/noise`, `DSTNoise`, `NoirNoise`) are loaded as misc images and bound to sampler 1 by the client wiring (size times the image scale; a power-of-two image wraps, the others clamp). Not run on screen.

**Open (blocked or not done), each with its reason:**

- **Moon Lord parts 396, 397, 398, 400: user check on the quiet machine** (the user deferred it; no stand-in and no client scene centre were added). The check needs: the probe records `SceneMetrics.Center`, the Moon Lord's target position and `LatestFilterStrength` per state; states with the Moon Lord inside 4000 px, between 4000 and 8000, beyond 8000, and aim-at-player (`MonolithMoonLord`); and to confirm which frame's strength the NPC draw uses (`MoonLordScreenShaderData.Apply` may run after the NPC draw, so the draw may read the previous frame's value).
- **The pillars' force fields** (the `ForceField` misc draw of `Images/Misc/Perlin`, only while a shield strength or `ai[3]` is above 0) are not drawn. They need: `NPC.ShieldStrengthTower*` as server values in the snapshot (a world-row layout change, version 36, with the server sweep), a quad builder from a `DrawData` to a misc draw (the `ForceField` pass is ported as a dye-draw pass, the NPC layer has no misc output yet), and sweep states with `ai[3]` above 0 (the sweep's pillars are quiet, so the quads could not be compared). The filter side (`pillar_shield`) is ported and compared.
- **548's flare squash** (`dontTakeDamageFromHostiles`) reads a flag the snapshot row does not carry (the client passes false); 548's `CrystalWin` activation is `FilterScene::crystal_win`, not yet called by the client's NPC layer.
- **Sky activation and the sky passes** (Aurora's vertex strip, the Moon Lord and pillar skies' shader passes) are not part of this run.
- **s7, the client wiring** (`trs_client/src/filters.rs`, `TRS_FILTERS=1`): behind the flag, each client tick runs the filter logic and each frame builds the `ScreenDraw`s of the visible chain. Flag off (the default): nothing runs, the scene has `screen: &[]`, and the flag-off `world_snapshot` (The_Dope_Base, 2145,274 960x540 1 12:00) is cmp-identical to `reports/tmp-7c/ws/base.png`. Not run on screen (no window or play test).

**User decisions and listed stand-ins (none taken by the port):** the tick clock of the filters is the client's 60 a second (as the background layer's); the scene metrics around the local player (zones, tower and Moon Lord positions, monolith state, centre, tile centre, behind-backwall), the perspective player's monolith flags and sun scorch, the wind, the tile colour, the deerclops test (false), the focus flag and `uTime` (0) are quiet defaults in the client and the probe's values in the checker; `Main.ColorOfTheSkies` is the tint; the Moon Lord centre (above) is open.

**Counts corrected:** `Filters.Scene` 27 (the 7g table said 25), `Overlays.Scene` 2, skies 19, ScreenShader passes 27 with 23 bound (pass indices 3-8 and 10-26).

**Gates on the final tree:** NPC `V1=g6n1 V2=g6n2 check.sh 7g6fin`: `types 697; PASS 693; NO_PORT_PATH 4 (396, 397, 398, 400); THROWS 0; DRAW 0; UNSTABLE 0` (runs g6n1 and g6n2, label 7g6fin); projectile `V1=h3 V2=h4 proj-check.sh 7g5fin`: `types 1136; PASS 1107; NO_PORT_PATH 29; THROWS 3`; player 7e8s4a: states 1388 pass 1388, body 1367/0/18 NC/3 no record, head 1388/1388, `"status": "FAIL"` 0; player 7g3j5a: states 1652 pass 1652, body 1611/0/36 NC/5 no record, head 1652/1652, FAIL 0; BG `bg-draw-check.sh p21`: draw PASS 360/360, port 600/600; flag-off `world_snapshot` identical to `base.png`; `shader_check` LensFlare pass 62: 21780 cases, 0 mismatches; `screen_check`: 58880 pixel runs, errors 0, PASS; `filter_state_check`: 0 of 75601 lines (124 states); screen GPU check, misc GPU check (passes 16, 32 draws, 0 beyond) and dye GPU check (passes 40, 0 beyond one step): PASS; cargo tests (`TRS_REQUIRE_GPU=1`, both asm paths, `--no-fail-fast`, trs_render, trs_render_vk, trs_present, trs_client, trs_world): 20 test targets, 459 passed, 0 failed (two `npcs` unit tests used 657 as an unported type; they use 398 now). Server sweep after the status-bit change (`SIM_SNAPSHOT_SWEEP=1 SIM_LIVE=1 SIM_EFFECTS=1 ORACLE_SLOT=1 tools/run-oracle-server.sh The_Dope_Base <out> 600`): `layout ok ... version=35`, `snapshot sweep: ticks 718, rows 13348 ... mismatches 0`.

**Handoff (after 7g5):** the remaining 7g5 work, in order: (1) the Moon Lord parts, after the user's check on the quiet machine (above); (2) the pillars' force fields (snapshot version 36 with the shield strengths, the misc quad builder, sweep states); (3) 636's rainbow and phase-2 states in the NPC sweep; (4) the sky activation and the sky passes (Aurora's strip); (5) the client's NPC layer calling `crystal_win` and the pillar filter parameters. The next module after 7g5 needs its own go-ahead.

## 7g6 s0 status: census only; slices not run, user decisions pending

Census only, measured on the pristine tree (read only). No slice was run: s1-s8 wait for the user decisions below and the next go-ahead. The 7g table row for 7g6 is corrected from 332 to 462 sites.

### Census (measured first)

**Measured (pristine, read only; scratch script `scratchpad/census.py`, output `scratchpad/calls.tsv`).**
- Real `Lighting.AddLight` call lines: 467. Of these, 5 are the public overloads in `Lighting.cs` forwarding to
  each other or to `_activeEngine` (not sources). Source sites: **462** (the 332 in the 7g table was not
  reproduced; the table's count is corrected here). Overloads: `AddLight(Vector2, Vector3)`, `(Vector2, float, float,
  float)`, `(int, int, torchID, amount)`, `(Vector2, torchID)`, `(int, int, r, g, b)`. One torch-id call site
  (`WorldItem.cs` 1426). Most sites pass `(int i, int j, r, g, b)`.
- Per group (enclosing method, pristine line count of call lines):

| Group | Sites | Where it runs | Class |
|---|---|---|---|
| Dust (`Dust.UpdateDust`) | 94 | tick, update | (a) |
| Gore (`Gore.Update`, `UpdateLightningBunnySparks`) | 4 | tick, update | (a) |
| Projectile draw-time (`Main.DrawProjDirect` 5 calls) | 5 | draw | (a) |
| Tree tops (`TileDrawing.DrawTrees`) | 6 | draw | (b) |
| Waterfalls (`WaterfallManager.DrawWaterfall` 2 calls, wrapper 11) | 13 | draw | (b) |
| Projectile AI and helpers (`Projectile.cs`, `AI_*`, `ProjLight`) | 102 | tick, AI | (c) |
| NPC AI and helpers (`NPC.cs`: `AI`, `AI_003`, `AI_001_Slimes`, `UpdateNPC_BuffApplyVFX`, `UpdateNPC_CastLights`, `AI_007`, others) | 80 | tick, AI | (c) |
| World items (`WorldItem.UpdateItem_VisualEffects` 68, `UpdateShimmer` 1) | 69 | tick | (c) |
| Player (`ItemCheck_EmitHeldItemLight` 22, `Update` 6, `ApplyEquipFunctional` 6, `UpdateBuffs` 4, `UpdateArmorLights` 3, `ItemCheck_EmitUseVisuals` 2, `WingFrame`, `PlayerFrame`, `DashMovement`) | 46 | tick | (c) |
| Armor set bonus (`ArmorSetBonuses.Forbidden`) | 1 | tick | (c) |
| Mount (`UpdateEffects` 8, `UpdateFrame` 3, `AimAbility` 2, `Hover` 1) | 14 | tick | (c) |
| Tile-line callbacks (`DelegateMethods.CastLight*`, `SpreadLightOpen_StopForSolids`; called by Projectile, Player, NPC, Mount `PlotTileLine` / `FloodFillTile`) | 5 | tick (via callers) | (c) |
| Leashed critters (`Firefly` 4, `Snail` 2, `Hell`, `Fairy`, `Empress butterfly`) | 9 | tick | (c) |
| Helpers (`VoidLensHelper`, `PotionOfReturnGateHelper`) | 2 | tick | (c) |
| `ParticleOrchestrator` spawns (storm, arc, leaf crystal, small lightning) | 4 | presentation spawn | (c), check the caller |
| Particle renderers (`GasParticle`, `StormLightningParticle`, `BloodyExplosionParticle`) | 3 | per-frame particle update | (c), check the loop |
| **Total** | **462** | | (a) 103, (b) 19, (c) 340 |

**Classes.**
- **(a) already reaches the client:** the dust update (`effects.rs` `advance`: `update_dust` into `NativeWorld::light_calls`, `forward_lights` into `Engine::add_light`); gore (`update_gores`, same path; `gore.rs` 656, 924, 1066); the draw-time projectile lights (`proj_draw_early.rs` `add_light`, `projectiles.rs` 443-524, `take_lights` in `main.rs` ~314 into `engine.add_light`). That is 103 sites.
- **(b) computable at presentation time from the tile grid and the clock:** `DrawTrees` (tree tops from the framed grid and `Main.tileColor`) and the waterfalls (from the grid's liquid and the waterfall tiles). 19 sites. No port found for either by name (`DrawTrees`, `DrawWaterfall`); the port's tree and waterfall draws must be located in s1.
- **(c) needs new wiring:** the 340 tick-side sites in NPC, projectile, item, player, mount, critter and helper AI. The sim already records most of them as presentation ids (`item/world.rs` `ShimmerLight` and `UPDATE_ARMOR_LIGHTS` in `player.rs`, the NPC `P_LIGHT` ids in `npc/ai_*.rs`), but the client never gets them: `npcs.rs` and `items` forward no light to the engine, and the snapshot carries no light list. Options are in "Decisions" below.

**Gameplay read-backs (vanilla reads `Lighting.GetColor` inside simulation code).**
- `DontStarveDarknessDamageDealer.IsPlayerSafe` (pristine `GameContent/DontStarveDarknessDamageDealer.cs` 73, 98-100): decides the darkness damage. The port has it as the local-player CALL 178/179 (`player/u1_body_a.rs` line 14), so this read is gameplay. A per-frame light from class (c) can change whether a player in the dark is safe. **Needs a decision and a gate (s6).**
- `Projectile.AI_067_FreakingPirates` (pristine `Projectile.cs` 50430-50431): reads the light at the projectile's and the player's centres. Check whether the value feeds velocity or damage (s6).
- `MoonlordDeathDrama` (`GameContent/Events/MoonlordDeathDrama.cs` 77): sums light (check whether it feeds the event timer).
- All other reads (`PlayerDrawSet`, `PlayerDrawLayers`, `Dust.cs` 1407, `NPC.cs` 93656 in `UpdateNPC_CastLights`, `HitTile.cs` 441, the leashed critters, the helpers) are draw or effect only.

**Slices (7g6).** Each is a stop with its own gate; the same rules as 7g4-7g5.

| slice | what | sites | est. size | how it is checked | order |
|---|---|---|---|---|---|
| **s0** measure | This section. | 0 | done | this section committed | 1 |
| **s1** the census tool and the forwarding audit | `tools/gen-light-census.py` (the 462 sites, class per site, the port's counterpart by name); find the port's tree and waterfall draws and the presentation ids the client already gets (plan 63 queue vs the snapshot) | 462 (table only) | ~0.2k | the census prints the table above and every (a) site maps to a `forward_lights` path | 2 |
| **s2** the per-frame light list in the vanilla probe | `WORLD_LIGHT_DUMP` records the `AddLight` calls of each light frame (rewriter, new vanilla run letters) so the vanilla light map can be built with those sources; `light_compare` takes the source list | 0 (harness) | ~0.3k | plan 68's `light_compare` on the two worlds with the recorded sources: 0 differences beyond float noise | 3 |
| **s3** (b) draw-time sources | Tree tops (`DrawTrees`, 6) and waterfalls (13) computed at presentation from the grid, fed to the engine before the light frame | 19 | ~0.3k | s2's compare, with these sources only, 0 differences; flag-off `world_snapshot` byte-identical | 4 |
| **s4** world items and mounts | `UpdateItem_VisualEffects` (69), mount effects (14): presentation records from the snapshot's item and mount rows | 83 | ~0.5k | s2's compare per matched state; flag-off snapshot identical | 5 |
| **s5** player, armour and critters | held-item light (22), armour and buff lights (~20), leashed critters (9), helpers (2), armour set (1); needs player snapshot fields (held item, armour, buffs) | 60 | ~0.5k | s2's compare; sweep of player states | 6 |
| **s6** NPC and projectile AI | The 80 NPC and 102 projectile AI sites, the tile-line callbacks (5) and the two gameplay read-backs (`IsPlayerSafe`, `AI_067`) | 187 | ~1.0k | s2's compare per matched state; the NPC and projectile sweeps unchanged (685, 1107 PASS); the read-back gates decided by the user | 7 |
| **s7** particles and spawns | `ParticleOrchestrator` (4) and the three particle renderers (3): check their callers and loops | 7 | ~0.2k | s2's compare | 8 |
| **s8** close-out | 7g6 status, Handoff (after 7g6), the 7g table row (count corrected from 332 to 462), gates on the final tree | — | small | the gates printed in the report | 9 |

Order: s1 first. s2 must come before any slice that claims a light match. s3 and s4 need no new snapshot fields
(if the snapshot does not carry what the source needs, the slice stops and asks). s5 and s6 need snapshot fields,
so each carries a snapshot bump (a user decision: see below).

### s0 status (measured, no code)

- Source sites 462 (the table said 332); by class (a) 103, (b) 19, (c) 340.
- Two gameplay read-backs found (`IsPlayerSafe`, the port's CALL 178/179; `AI_067` 50430), plus `MoonlordDeathDrama` to check.
- The sim already records most (c) sites as presentation ids; the client forwards none of them to the engine.
- No code change; the census scratch files are not committed.

### Handoff (after 7g6 s0)

- **Next:** s1 (the census tool and the forwarding audit), then s2 (the per-frame light list in the vanilla probe). The
  shaders (7g1-7g5) are not needed, as the plan's order notes said.
- **Decisions for the user, before s5 and s6:**
  1. How the NPC, projectile, item and player lights reach the client: (i) the sim records each light as a presentation
     record and the snapshot carries a light list (server computes, client forwards; snapshot bump), or (ii) the client
     recomputes them from snapshot fields (no bump, but it needs the AI fields the snapshot may not carry).
  2. `IsPlayerSafe` (darkness damage): read the light on the server (the sim would need the light map there) or keep
     the read on the client and accept that a player's damage depends on the client's light. The second is a
     gameplay difference that would need recording in `VALIDATION_RULES.md`.
  3. Whether the 5 tile-line callbacks and `AI_067`'s read are gameplay (they feed positions or damage).
- **Scratch files (not committed):** `scratchpad/census.py` and `scratchpad/calls.tsv`
  (`/tmp/claude-1000/-home-luis-games-Terraria-port-decomp/24f582b5-b6c3-4f5a-9246-465a90b5d31b/scratchpad/`).


## 7g7 status (close-out of step 7) (2026-12-10)

Documentation and verification only; no porting. Gates rerun on the tree at 1d2e74e (`reports/tmp-7c/bin/gate-7g7.sh`,
outputs in `reports/tmp-7c/gate7g7/`):

| Gate | Result |
|---|---|
| `cargo test` terraria_rs, trs_present, trs_client, trs_world, trs_render_vk | pass (terraria_rs 1539); `horizon_gpu` and `tile_gpu` need `TRS_SHADER_ASM` / `TRS_TILE_ASM` (`$HOME/.cache/xnb-shaders/work-7g1b/PixelShader.asm`, `TileShader.asm`): rerun with them, 1/1 and 3/3 pass |
| NPC sweep (V1=g6n1 V2=g6n2) | 697 types, PASS 693, NO_PORT_PATH 4 (396, 397, 398, 400), DRAW 0, FRAME 0, THROWS 0, UNSTABLE 0 |
| Projectile sweep (V1=h3 V2=h4) | 1136 types, PASS 1107, NO_PORT_PATH 29, THROWS 3, DRAW 0, UNSTABLE 0 |
| plan 68 `light_compare` | PASS, 0 cells differ |
| plan 68 `sky_compare` (SKY_ATMO=0) | 1044 times, 0 differ |
| plan 67 `frame_compare` | 0 frames, 0 walls (1,284,791) differ |
| `world_snapshot` flag off | byte-identical to the base |

**Step 7 per category:**
- Dust and gore (7b): done behind `TRS_DUST=1`; data and draw checks 0 mismatches.
- NPCs (7c): 693 of 697 PASS; the Moon Lord parts wait for the user's quiet-machine check.
- Projectiles (7d, raised by 7g4): 1107 of 1136 PASS; 29 no port path, 3 throw in vanilla's headless setup; leftovers table in "7d7 status" (974 blend, 995 `_stardewAnimation`, the user questions Q1-Q5).
- Player draw layers (7e): every probe state PASS (1388/1388 at 7e8, 1652/1652 with dyes at 7g3); leftovers and decisions in the 7e handoffs.
- Backgrounds, sky, weather (7f): draw 360/360 in scope, sky 600/600, weather 33/33, event skies 64/68; `OldDrawBackground` and the credits sky not ported (user decision).
- Shaders (7g1-7g5): tile shader (paint behind `TRS_PAINT=1`), dyes (`TRS_DYES=1`; slice g open), misc shaders and vertex strips (995 and the HorizonClouds cloud draw open), screen shaders and scene filters (`TRS_FILTERS=1`; pillar force fields, 548's flag, the sky passes open).
- Per-frame lights (7g6): census only (462 sources: 103 already reach the client, 19 computable on the client, 340 need wiring); slices wait for the user's three decisions ("7g6 s0 status").

**Open user decisions (collected; details in each handoff; checked 2026-12-10):** 7d Q1-Q5 ("Handoff (after 7d)"); 7e: the `gravDir` view/cull rule and the mushroom light smoothing (the 7e7 items mouseTextColor, dust 07, lighting input 38 and the shimmer helper were resolved in "7e leftovers status", 7e8-s1 to s4; the "six open 7e decisions" phrase used from 7g3 on was never itemised); sampler 1 for image-less dyes; 7f: `OldDrawBackground`, the credits sky and the rest of the 7f8 list; 7g3: the snapshot bump for slice g, dust `Apply(null)`, coin dye 1980, disco dye 1985; 7g5: Moon Lord centre (`LatestFilterStrength`), pillar force fields snapshot; 7g6: how AI/item/player lights reach the client, the `IsPlayerSafe` darkness read, the tile-line and `AI_067` reads.

**Types not PASS (from `tools/*-sweep-status.json`):** NPCs NO_PORT_PATH 396, 397, 398, 400 (Moon Lord). Projectiles NO_PORT_PATH (29): 23, 350, 351, 445, 456, 460, 466, 535, 537, 580, 600, 601, 602, 632, 642, 644, 651, 656, 657, 908, 966, 974, 995, 1025, 1093, 1101, 1102, 1112, 1118 (reasons per type in "7d7 status" and later handoffs); 3 projectile types throw in vanilla's headless setup.

**Waiting for the user's quiet machine:** the on-screen comparisons per category (world layers, lighting, paint, dust/gore, NPCs, projectiles, player, dyes, backgrounds/sky/weather, filters), the Moon Lord check, and the client play tests with the `TRS_*` flags.

## Handoff (after step 7)

Step 7 is closed for what can be checked headlessly; its leftovers are the user's decisions and the quiet-machine checks above. 7g6's slices s1-s4 (census tool, the probe's per-frame light record, tree tops and waterfalls, world items and mounts) do not depend on the decisions and can run on the user's go. The next platform step per `PLATFORM_ARCHITECTURE.md` §11 is step 8 (UI and audio). Proposed §11 step-7 status line for the user's document: "7 is closed for headless checks: `plans/69-entities-dust-backgrounds-shaders.md`, \"7g7 status\". NPCs 693/697 and projectiles 1107/1136 draw equal to vanilla; player, backgrounds, sky, weather, dust and gore done; shaders 7g1-7g5 done behind flags; per-frame lights measured (7g6 census), slices wait for decisions. The on-screen comparisons wait for the quiet machine."

## User decisions (2026-12-11): the step 7 leftovers

Answered by the user in one pass; each item's work records its row in `VALIDATION_RULES.md` when it lands.

| Item | Decision |
|---|---|
| 7g6 entity lights (NPC, projectile, item, player) | The sim records each light; the snapshot carries a light list; the client adds it to the light map. The snapshot bump for the light list is approved with this answer. |
| 7g6 `IsPlayerSafe` (darkness damage) | Read the light on the client, as vanilla's multiplayer does; the result reaches the sim as input. A client-decided value (rules row). |
| 7g6 tile-line callbacks and `AI_067`'s light read | Not a user question: the slice checks whether they feed positions or damage and reports. |
| 7g4 `gravDir` view and cull | The client reads its local player's `gravDir` from the snapshot and flips view and cull as vanilla does. |
| 7g4 `SmoothedMushroomLightInfluence` (real `HorizonClouds`) | Client-kept and smoothed as vanilla does, from the local player's mushroom zone (a new client-kept value, approved; rules row). |
| 7d Q1, 974 | Add the subtractive (`ReverseSubtract`) blend to `trs_render::Blend` and a pipeline in `trs_render_vk`. |
| 7d Q2/Q3, 23 and 1025/1101/1102 | Client-kept copies (23's `localAI[1..2]`, the local player's `miscCounter`), as 383's (rules rows). |
| 7d Q4, 600-602 portal colour | Vanilla's multiplayer colours (the native client is always a client); single player differs by engine design (rules row). |
| 7d 445 and 651 | 445: the owner's held-item scale as a snapshot field (bump approved with this answer). 651: the wire tool mode is client UI state, from step 8's UI. |
| 7g3 coin dye 1980 | Zero-coins stand-in until 8d1 puts the inventory in the snapshot, then the real count. |
| 7g3 disco dye 1985 | The client's existing disco colour, no new clock (rules row). |
| Listed stand-ins (dust `Apply(null)` uniforms, 1123's colour) and sampler 1 | Accepted as listed, revisited in the parity phase; sampler 1 is settled. |
| Snapshot bumps in general | **Ask the user each time**, except the two approved above (light list, 445's held-item scale). |
