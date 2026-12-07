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
| 7a | **Plumbing.** (i) Snapshot: the fields draw needs, `frame` as an index; the exact field list by grep from the draw code. (ii) `Sprite` gains rotation, origin, flip and a blend mode (one pipeline per mode: premultiplied alpha, additive). (iii) A draw-list module (`trs_present`, see below) that turns a snapshot into `Sprite`s, with stand-in rectangles for every entity. (iv) **Spike:** can vanilla's draw code run headless (FNA with no window, recording SpriteBatch)? Result decides how 7c-7g are checked. | `SimSnapshotSweep` extended to the new fields: 0 mismatches. Pipeline test per blend mode; validation clean. Spike result written into the plan | not yet |
| 7b | **Dust and gore.** Native pools (6,001 dust, 601 gore, as vanilla). `UpdateDust` and `UpdateGore` as ported functions run at the tick rate on the presentation side, with their light read from the light map and their collision from the tile grid. Spawns from the effect queue (every dust and gore effect kind). Extension slot on each record (§10 rule 5). Draw: `DrawDust` / gore draw as `Sprite`s, additive where vanilla is. | Dump vanilla's `UpdateDust` / `UpdateGore` on seeded dust and gore sets with fixed light, tile and wind inputs (`DUST_DUMP`, the same method as `WORLD_LIGHT_DUMP`); the port runs the same; every field of every slot per tick compared. Target: 0 differences beyond float noise, with the random stream seeded the same on both sides | after 7b, with 7c-7e (dust is in every scene) |
| 7c | **NPC frames and draw.** (i) Frame selection (`FindFrame`'s logic, index units, the `IsLoaded` gate removed from the simulation) ported into the native NPC module, because the AI reads the frame. (ii) `DrawNPCDirect`, `DrawNPCExtras` and the 7 special draws as draw-command code, with a per-type dispatch table (pre, post and instead hooks, §10). (iii) `FindFrame`'s dust and gore go through the effect queue; the `dust.velocity /= 2` read-backs become effect payload fields. | (i) Dump vanilla's `FindFrame` per tick for every NPC type over the gameplay test's runs (plan 64 trace), frame index and `frameCounter` compared: 0 differences. Also the gameplay trace: the frame-driven events must be identical. (ii) Draw commands (source rectangle, origin, colour, effects, position) for a fixture set of NPCs, dumped from vanilla with the recording shim (if 7a's spike passes) and compared | after 7c, on the NPC scenes |
| 7d | **Projectiles.** `DrawProjDirect` and the 22 `DrawProj_*` special draws, the trail history, `DrawProjWithStarryTrail`, as draw-command code with the per-type dispatch table. | Draw commands from vanilla for a fixture set of projectiles (every special case at least once), compared field by field | after 7d, on the projectile scenes |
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
| (iv) headless draw-recording spike | (1) works, (2) works, (3) **partly**: NPC and dust draws recorded; projectile draw blocked (NullReferenceException in `DrawProjDirect`, cause not yet found). Shim and probe built and committed | 7a part i `1dc7ba0` and `e51c738` (rewriter mode, recorder); part ii `1f4a938` (probe); the result is below |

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

### 7a spike result (2026-12-06): (1) works, (2) works, (3) partly

Run with the user's approval (2026-12-06). Nothing was shown on screen: every run used `SDL_VIDEODRIVER=offscreen` with no
`DISPLAY`, one process at a time, each run under 2 minutes. Probes: `csharp/spike/headless/` (not in the game build).

1. **Headless GraphicsDevice: works** (`DeviceProbe.cs`, FNA3D on Vulkan, offscreen; `LD_LIBRARY_PATH` must name the real `lib64`).
2. **Content loader: works** (`TextureProbe.cs`): `Images/NPC_1` 32x52, `Images/Projectile_9` 22x24, `Images/Dust` 1000x120. Needs
   `Content` as the root, `MONO_IOMAP=all`, and the embedded libraries beside the exe under their assembly names
   (`ReLogic.dll`, `Newtonsoft.Json.dll`, ...; the reference tree stores them as `Terraria.Libraries.<...>.dll`).
3. **Draw recording: partly.**
   - (a) **Shim, done.** `tools/rewriter --mode draw-record` rewrote 336 `SpriteBatch.Draw` sites into
     `Terraria.PortDiag.DrawRecorder.Draw(receiver, args...)`: Main's `DrawNPC*`, `DrawProj*`, `DrawDust`, `EntitySpriteDraw`,
     and `DrawData.Draw` (`DataStructures/DrawData.cs`). The recorder forwards to the same overload with the same arguments;
     with `DRAW_RECORD` unset it only forwards. Second apply: 0 edits. `build-host.sh` and `build-server.sh`: errors=0.
   - (b) **Probe, partly working.** `tools/build-draw-probe.sh` compiles the host sources with `DrawRecordProbe.cs` as the entry
     point (`csc -main`) into `reports/draw-probe/` (gitignored). The probe does not run `Main.Initialize` (it starts the RGB
     SDKs, which need native libraries) or `Main.LoadContent` (its `UseResourcePacks` step reads the save folder). It sets the
     same parts itself: asset services, SpriteBatch, view matrices, content source, texture tables (the same asset names and mode
     as `LoadTextures`), `LoadContent_Shaders` (by reflection), lighting initialised with no light, a 40x40 window of air, the
     NPC, projectile and dust arrays, and the seeded entities. Then it calls vanilla `DrawNPCDirect` (blue slime, type 1, frame 0),
     `DrawProjDirect` (projectile 9) and `DrawDust` (24 dust from `Dust.NewDust` with a seeded `UnifiedRandom`).
   - (c) **Blocker, open.** `DrawProjDirect` throws a `NullReferenceException` before its first `SpriteBatch.Draw`. The probe
     guards that call, records the failure, and continues, so the NPC and the dust are recorded. The null is not found: the
     texture (`TextureAssets.Projectile[9].Value`), the owner player and `oldPos` are set; `projFrames` is filled only by
     `Initialize_TileAndNPCData1`, which the probe does not call. Candidates: statics that `Main.Initialize` sets (not run) or
     that the probe skips. Next: a debugger or an IL-offset map of `DrawProjDirect` at `0x0f19b`, or the same probe with the
     server's full static setup (see below).
   - (d) **Server setup tried, not used.** `Initialize_AlmostEverything` (the server's full static setup, reflection) fails in
     `BestiaryDatabaseNPCsPopulator.AddTownNPCs_Manual` (a missing dictionary key, most likely a localization table that the
     probe does not load). The probe keeps the piecewise setup.
   - (e) **Determinism.** Two runs give identical output (26 lines, `cmp` equal). With `DRAW_RECORD` unset: the same probe output
     and no file.

**Record format** (`DRAW_RECORD=<path>`, JSON lines, one per `SpriteBatch.Draw` call, in call order; `DrawRecorder.cs`):
`seq`, `caller` (the Main or DrawData method that made the call), `shape` (`pos+src+rot+origin+fscale` for the float-scale
overload, `pos+src+rot+origin+vscale` for the Vector2-scale one, `dstrect+src+rot+origin` for the rectangle destination),
`tex` (the asset path the probe registers, e.g. `Images/NPC_1`), `tex_size`, `src` (source rectangle or null), `dst` (position,
or the destination rectangle `[x,y,w,h]`), `rot`, `origin`, `scale` (`[sx,sy]`), `color` `[r,g,b,a]`, `fx` (SpriteEffects as an
int), `depth` (layer depth). Sample (blue slime, `DrawNPCDirect`):

```
{"seq":1,"caller":"DrawNPCDirect","shape":"pos+src+rot+origin+fscale","tex":"Images/NPC_1","tex_size":[32,52],"src":[0,0,32,26],"dst":[412,309],"rot":0,"origin":[16,13],"scale":[1,1],"color":[0,0,0,80],"fx":0,"depth":0}
```

The lighting in this record is a stub (vanilla's `Lighting.Initialize` with no sources, so the colour is what that state gives,
not a lit world); the 7c-7g checks must compare under the same stub on both sides.

**What 7c-7g get from this.** NPC and dust draw lists can be compared against the record now (for the NPC type and the dust in
the probe, and any type the probe is extended to). Projectile draw lists, and the other NPC types, use the fallback below until
the `DrawProjDirect` null is fixed; the probe then gets projectile 9 and the same check runs.

**Fallback (7c-7g), in force for what the probe does not reach:** the data vanilla's non-draw code computes (frames, source
rectangles from the dumped texture sizes, alpha, scale) plus the draw order read from the code (Risk 1).

## Handoff (2026-12-06, after 7a part iv)

- **Done:** 7a part (i) `8fda0e4` (Sprite fields and blend), part (ii) `c34bbc5` (snapshot v2 drawing fields, the
  `SIM_SNAPSHOT_DUMP` dump, `TRS_SNAPSHOT_DUMP` for the client's stand-ins), part (iii) `c4cb94b` (`trs_present`, stand-ins
  behind `TRS_ENTITIES=1`), spike questions (1) and (2) (`d3ae4a6`), and spike question (3) in part: the draw-record rewriter
  mode and recorder (`1dc7ba0`, `e51c738`) and the probe (`1f4a938`). The spike result above records what works.
- **Remaining in 7a:** the `DrawProjDirect` null (the projectile draw, and so the projectile part of the recording). Find it
  (a debugger on the probe, or an IL-offset map of `DrawProjDirect` at `0x0f19b`), set what it reads in the probe, and check
  that projectile 9's record gets its first line. Then 7a is done. Until then, 7a is open and 7c-7g use the fallback for
  projectiles.
- **Not done in 7a (for 7c-7e, not blockers for 7b):** projectile `oldPos`/`oldRot` (trails), the player draw info
  (`PlayerDrawSet`, 7e), `NonPremultiplied` blend (added with its first caller).
- **Oracle smoke:** the server was not touched (the rewriter mode runs on the host tree only), so no oracle run was needed for
  these commits. `build-host.sh` and `build-server.sh` errors=0. No Rust crate was touched (no `cargo test` needed).
- **Checks to rerun after any change to `Sprite`, the Vulkan path or `trs_present`:** `cargo test --release -p
  trs_render_vk -p trs_render -p trs_present -p trs_client -p trs_world`; the world snapshots and the plan 68 checks
  (`light_compare` 0 differences, `sky_compare` with `SKY_ATMO=0`, `trs_render_vk --test light`) and plan 67's
  `frame_compare` (0 differences). Their commands are in plans 67 and 68.
- **Rules that held:** no window was opened (offscreen only). One process at a time. The real saves and the install were not
  written. One exception to record: the first probe attempt ran the normal client (`runtime/Terraria.exe`, default save
  folder), because the Mono launcher resolved the assembly folder from a symlinked binary. It was stopped by its own
  failure; the save folder's files were checked afterwards (none changed after the run started). Later runs use a scratch
  run folder with a copy of the binary and the probe as `Terraria.exe`.
- **Decisions for the user:** none open for 7a.
