# Validation rules

Set by the user on 2026-12-03, at the start of the engine rewrite (platform step 1). Every agent working on this
project follows these rules. They replace the oracle-hash gates used during the simulation port.

## The rule

**The same input must give the same gameplay and the same visual output as vanilla, unless the difference comes from a
game-design decision the user made explicitly.**

- **Gameplay output** is what a player can observe about the game:
  - movement and positions;
  - hits, damage and deaths;
  - drops and loot;
  - item and inventory results;
  - NPC behaviour, spawns and events;
  - tile and world changes;
  - time.
- **Visual output** is what is drawn on screen:
  - tiles, walls, liquid and lighting;
  - entities, dust and effects;
  - backgrounds;
  - UI.
- **Allowed differences come in two kinds:**
  - **Game-design decisions:** the user decided them explicitly.
  - **Expected engine-design differences:** an outcome that changes because of how the new engine works (threading,
    renderer, netcode, deferred work, numeric precision), where matching vanilla would defeat the design. These are
    allowed only when they are announced and recorded, as below.
- **Any other difference is a bug.**

## Expected engine-design differences: notify and record

When a change will make gameplay or visuals differ from vanilla because of the engine's design, the agent:
1. **Tells the user in its reply, in plain words, when it makes the change:** what differs, why the design causes it,
   and whether a player could notice it. It does not wait to be asked, and it does not bury this in a log.
2. **Records it in the table "Expected engine-design differences" below:** the date, what differs, the cause, who
   can notice it, and the plan or commit.
3. **Teaches the gameplay and visual tests to expect it:** a tolerance or an exception that names the table entry, so
   the tests keep catching every other difference.

If the user objects, the difference is a bug and is fixed. If the user turns it into a deliberate choice, it moves to
the decision list. An unannounced engine difference found later is treated as a bug until it has been announced and
recorded.

## What is not compared

- **Bit-exact state, oracle hashes and `oracle/mybase.txt`.** They are not a gate any more and are not run as one. The
  port is not a 1:1 copy of the C# code:
  - the random-number logic already differs by design (for example, presentation effects play on their own stream);
  - the engine itself is being replaced: threading, renderer, netcode.
- **Exact random sequences.** Where an outcome depends on randomness, compare distributions and ranges over many runs,
  not single draws.

- **The scale of a draw whose source rectangle has zero width or zero height** (decided by the user, 2026-12-08, plan 69
  "7d5a follow-up status"): such a draw shows nothing, and the draw checkers' per-axis scale (`dst / src`) is 0 / 0
  there. The projectile sweep's comparer (`tools/proj-sweep-compare.py`) skips only that field of such a draw; the source
  rectangle and every other field are still compared.

## How to validate

1. **Every change: a smoke test.**
   - `cargo test` passes.
   - The server and host C# builds have 0 errors.
   - One short run with the change's flag on finishes without errors, failures or unhandled commands.
   - Commit locally.
2. **Gameplay: automated gameplay tests.** These are scripted input sequences run on vanilla and on the port. They
   compare gameplay outcomes, not bits:
   - positions and velocities within a tolerance;
   - the same events in the same order (kills, hits, deaths, spawns, pickups, tile edits);
   - damage, drops and loot inside vanilla's ranges, and statistically for random ones;
   - inventory and world results equal.
   - A starting point: vanilla has its own input recorder (`pristine/Terraria/Testing/RecordReplay.cs`,
     `StateSnapshot.cs`), and the port records typed inputs (`sim/input.rs`, `SimInput.cs`).
3. **Visuals: visual validations.** Screenshots of the same game state, from vanilla and from the port, compared with a
   perceptual metric with a threshold, not pixel-exact. Compare per category: tiles, walls, liquid, lighting, entities,
   dust, backgrounds, UI.
4. **A failing comparison is a bug, unless it is on the decision list or the expected-differences list below.**

**The gameplay test exists** (`plans/64-gameplay-test-and-spatial-hash.md`):
- the recorder `GAMEPLAY_TRACE=<path>` on the oracle server;
- the comparer `tools/gameplay-compare.py`.

**How to compare:**
- Compare against a second vanilla run (`--noise`): vanilla itself is not fully repeatable (arena tiles after the
  census, random teleport targets).
- Compare random outcomes against vanilla's spread over several runs with independent random futures
  (`GAMEPLAY_PERTURB=n`, `--spread`). One run against one run is not evidence: copper-coin drops alone ranged 439-1,105
  across six vanilla runs.

**The visual validation does not exist yet.** It waits for the user's quiet machine, and the renderer steps (5–8) need
it before they can be called done.

## The user's game-design decisions (the allowed differences)

Add an entry only when the user explicitly decides one. Give each entry the date and the plan that records it.

| Date | Decision | Where |
|---|---|---|
| 2026-12-02 | Own network protocol; retail clients and TShock cannot connect | `PLATFORM_ARCHITECTURE.md` §13.3 |
| 2026-12-03 | Presentation effects (dust, gore, sound, light, combat text) are deferred to after the update and use their own random stream, so on a client the simulation's random sequence differs from vanilla | `plans/63-simulation-interface.md` |
| 2026-12-01 | 1.0 keeps vanilla's look, entity caps and serial AI; new looks, raised caps and parallel AI are 2.0 | `PLATFORM_ARCHITECTURE.md` §13 |
| 2026-12-06 | Entities are drawn interpolated between the previous and the current tick, not at the tick position; they can show up to one tick behind | `plans/69-entities-dust-backgrounds-shaders.md` |
| 2026-12-06 | NPC frame selection (`FindFrame`) runs at draw time from the snapshot, not in the simulation. Refined 2026-12-07 after the 7c audit: the small part of `FindFrame` that gameplay reads (facing for the 6 types it alone turns, the tier 2/3 ogres' and Deerclops' hit frame and box, and the AI state of the audited types that need it) still runs in the simulation, so gameplay stays like vanilla; all drawing stays at draw time | `plans/69-entities-dust-backgrounds-shaders.md` ("7c audit") |
| 2026-12-08 | The native client keeps its own copy of vanilla's UI pulse `Main.mouseTextColor` (`Main.DoUpdate_AnimateCursorColors`, ported literally with `mouseTextColorChange`: one step per tick, up to 255 and down to 190), started at 0 when the client starts. Golem's head lights and overlays (246, 249: `GolemLights`, `Extra_106`, `Extra_107`) draw in it, so the pulse's phase can differ from a vanilla client watching the same scene; its shape and speed are vanilla's. Since 2026-12-08 (plan 69 7d2b) `Projectile.GetAlpha` of the projectiles 226 and 227 (the Chlorophyte set's crystal leaf and its shot) reads the same pulse, kept by the projectile layer from the client's start like the NPC layer's (confirmed by the user, 2026-12-08) | `plans/69-entities-dust-backgrounds-shaders.md` ("7c part 5 status (2026-12-08, Golem: 246-249 and the client's own mouse-text pulse)") |
| 2026-12-08 | The native client keeps its own copy, per projectile, of the `localAI[1]` and `localAI[2]` that the Anchor's (projectile 383) chain draw writes (Main.cs 29678-29690: a running average of the velocity, read by the same draw and by the next frame's to bend the chain). The copy is presentation-only state, seeded from the snapshot row when the projectile appears (as the NPC layer's frame state) and updated once per drawn frame as vanilla's draw updates it; the simulation never reads it. Its value follows the client's drawn frames, so the chain's bend can differ from a vanilla client watching the same scene (as it differs between two vanilla clients at different frame rates); the formula is vanilla's. One guard the port adds: if the copy is exactly zero (an Anchor that never moved), vanilla's link loop gets a NaN step and never ends (the game hangs); the port stops drawing the chain there instead | `plans/69-entities-dust-backgrounds-shaders.md` ("7d5a follow-up status") |

## Expected engine-design differences (announced to the user)

| Date | What differs | Cause (engine design) | Who can notice | Where |
|---|---|---|---|---|
| 2026-12-03 | Dust, gore, sounds, light and combat text appear at the end of the tick, at the entity's end-of-tick position, instead of mid-update. Their own random draws come from a separate stream. Newly deferred player effects (1d part 5): the hurt sound (`PlayHurtSound`), the teleport sounds and the teleport effects (`Main.TeleportEffect` at both ends). Item-row visuals (1d part 6): the held-light, food and drink particles, the use visuals (swing dust and gore) and the melee hitbox particles (CALLs 512-516) play at the end of the tick on a stand-in item built from the item fields copied at defer time (`type`, `shoot`, `scale`, `melee`, `noMelee`, `noUseGraphic`, `useStyle`); the player's own position, direction and hand or mouth point are read at playback, as for the other deferred effects. | The simulation interface plays presentation effects after the update (`SIM_EFFECTS=1`) | Clients: possibly a sub-frame offset of particles on fast entities, and of the hurt and teleport sounds by up to one tick. Random sequence: the teleport and hurt draws also move to the presentation stream, so the server's random sequence differs from vanilla as well. Part 7 (max-mana sparkle, teleport and double-jump visuals): the max-mana effect (CALL 518: its sound and five dust) plays at the end of the tick; the teleport dust (CALL 101, styles 0, 1, 4 and 9) and the double-jump dust, gore and sounds (CALL 105) play at the end of the tick on the player's position and velocity at playback, with their random draws on the presentation stream. The state writes (`teleportTime`, `sandStorm`) stay in the update at their pristine point. Part 8 (fast-run dust and instrument sounds): the running dust (`SpawnFastRunParticles`, CALL 864) plays at the end of the tick on the player's position and velocity at playback, with its random draws on the presentation stream; the step sound (CALL 144) and its `runSoundDelay` write stay in the update. The instrument sounds (`ItemCheck_PlayInstruments`, CALL 865: Item26, Item35, Item47, the guitar chords and the drums) play at the end of the tick at the position copied at the time of the use; their pitch is drawn in the update, as vanilla draws it. Servers too, from 1d parts 2 and 3: the item visual effects, the 12 player presentation CALLs and the projectile presentation (126 AI ids, the scheduler's sound / collision / phaseblade / post-movement presentation, and 166 kill visual recipes) drew from the simulation's random stream on a server as well (vanilla calls `Main.rand` after `Dust.NewDust` returns its dummy index), so the server's random sequence differs from vanilla. Outcomes stay statistically the same; exact sequences do not. Plan 69 (7c part 3, 2026-12-07): dust, gore and emotes spawned inside NPC `FindFrame` (draw time) run on the presentation side at draw time, from the presentation stream (plan 69, "7c part 3 status (2026-12-07, after the batch: Faeling, the second Deerclops, the armed zombies)"). | `plans/63-simulation-interface.md`, commits `868d51d`, `ba1474a`, `c0cff9e`, 1d part 4, 1d part 5 (`09a8bae`), 1d part 6 (`ea05e86`) and 1d part 7 (`90af544`, `4586a8c`), 1d part 8 (`fdd31e3`) |
| 2026-12-05 | Tile and wall frame variants (which of a sheet's three or four look-alike cells a block or wall draws) are picked from the native client's own seeded stream, not from `Main.rand` during drawing as vanilla does (`WorldGen.genRand => Main.rand`). The client's framing also skips vanilla's break checks in `TileFrame` (`CheckVines`, `CheckCactus`, `CheckOnTable1x1`, falling sand, `TileFrameImportant`), which only destroy or move invalid tiles. | The native renderer frames tiles itself (`trs_world::frame`, platform step 5); framing is presentation and must not draw from a gameplay stream; break checks are simulation work and run on edits | Clients: the variant pattern of blocks and walls differs from a given vanilla session, as it already differs between two vanilla sessions (vanilla's variants depend on `Main.rand`'s state at draw time). The frame shapes (edges, corners, merges, slopes) are the same; the 5c check compares them exactly with vanilla's framing under the same seed. | `plans/67-world-layers.md` |
| 2026-12-07 | The smoke from a Skeletron Prime arm's joint (one dust a tick) is spawned once per simulation tick, from the tick's positions; vanilla spawns it inside the NPC draw, once per drawn frame. Since 2026-12-08 the same holds for the blood dust at a Skeletron hand's (36) joint (kind 5, scale 2). | Drawing in the native client has no side effects on the simulation-side pools; presentation spawns run on the tick (the 2026-12-03 deferred-effects row). | Clients at a frame rate other than 60: vanilla makes more (or fewer) of this dust; at 60 fps the count is the same. | `plans/69-entities-dust-backgrounds-shaders.md` (7c part 5, the Prime arms; the bosses batch 2 for 36) |
| 2026-12-08 | The stars' spawn (`Star.SpawnStars`, which vanilla seeds with `FastRandom.CreateWithRandomSeed()` per call) and the clouds' placement and drift (`Cloud.rand`, vanilla's private stream, not `Main.rand`) draw from the native client's own seeded streams (`SkyRun::for_world`), not from vanilla's per-session seeds. The sun, moon, star and cloud draws call no random function (Main.cs 64225-64553 and 60983-61060; the one `rand.Next(60)` in `DrawSunAndMoon` is inside its `starGame` branch, which the port asserts is off). In the sweep the probe seeds both streams per state (`20261209 + sn`), so the gate compares equal seeds. | The stars and clouds are presentation state that no snapshot carries (the 2026-12-05 pattern); the client keeps its own copy. | Clients: the stars' positions and the clouds' placement differ from a given vanilla session, as they already differ between two vanilla sessions. A hidden star's respawn (vanilla: a `CreateWithRandomSeed` stream) draws from the client's stream. | `plans/69-entities-dust-backgrounds-shaders.md` (7f5 status) |
| 2026-12-08 | NPC frames that vanilla picks with `Main.rand` inside `FindFrame` (the idle pauses and blinks of 589, 611, 612, 613, 689, and 516's random start frame and counter) are drawn from the native client's presentation stream; so are the dust 60, 150, 151, 589 and 634 spawn in their `FindFrame`. | `FindFrame` runs at draw time on the presentation side (the 2026-12-06 decision); presentation must not draw from the simulation's stream (the 2026-12-03 row). The simulation's own `FindFrame` still draws vanilla's `Main.rand` on the server. | Clients: the moment an owl blinks, a water strider starts walking, the golfer to rescue pauses or a Solar Flare starts its cycle differs from a vanilla client at the same moment, as it already differs between two vanilla clients; the frames, their order and their odds are vanilla's (the all-types sweep feeds the port the probe's stream and matches every frame). Draw time too (2026-12-08, 7c part 5 last batch): the jitter of Mourning Wood's and Pumpking's nine fading face copies (325, 327: `Main.rand.Next(-10, 11) * 0.2` px in x and y, Main.cs 26060-26077) draws from the client's own draw stream; vanilla draws `Main.rand` there once per drawn frame. Clients: the copies shimmer in a different pattern than on a vanilla client at the same moment; the range and the count are vanilla's (the sweep feeds the port the probe's per-draw stream and matches every copy). Draw time too (2026-12-08, plan 69 7d2b): `Projectile.GetAlpha` of the projectile 1099 (`SoundGun`) picks its colour with three `Main.rand.Next(255)` per draw (Projectile.cs 80647-80657, `Main.rand.Next` at 80653-80655); the native client draws them from its projectile layer's own draw stream. Clients: the colour flicker follows a different sequence than on a vanilla client; its range is vanilla's. (1099 draws since 7d3b.) Draw time too (2026-12-08, plan 69 7d3b): the glow copies of the projectile 896 jitter by two `Main.rand.Next(-10, 11) * 0.1f` px per copy (Main.cs 34334), the Stardust Guardian (623) shakes by `Main.rand.NextVector2Circular(2f, 2f)` while punching (34288) and its punches (`DrawProj_StardustGuardianPunching`, Main.cs 36535-36569) place and size six `Extra_46` sprites with `Main.rand` per draw; the native client draws all of them from its projectile layer's own draw stream. Clients: the jitter, shake and punch pattern follow a different sequence than on a vanilla client; their ranges and counts are vanilla's (the sweep feeds the port the probe's per-draw stream and matches 896's copies). Draw time too (2026-12-08, plan 69 7d5a): the owner's string dye 29 (`Main.TryApplyingPlayerStringColor`, Main.cs 36274-36289: three `Main.rand.Next` per link of a yoyo string or a fishing line) draws from the projectile layer's own draw stream. Clients: the dye's flicker follows a different sequence than on a vanilla client; its range is vanilla's (ported literally; the sweep's fresh owner has no dye, so this branch is covered by a unit test, not by the sweep). The early special branches of 7d5b (Main.cs 29747-30698: the plain hook, 262/271/273/481, the flails' `DrawProj_FlailChains`, 221's trail) call no `Main.rand` (checked by grep over the ported range), so they add nothing to this row; 23's flail case, which would need a client-kept `localAI[1..2]`, is not ported. The `DrawProj_*` methods of 7d6 (the sword swings, the fairy queen lance and shot, `DrawProj_EmpressBlade`, `DrawProjWithStarryTrail`; Main.cs 27949-28379, 36664-36767, 38398-38507) call no `Main.rand` (checked by grep), so they add nothing to this row either; 974 and 995 are not ported. | `plans/69-entities-dust-backgrounds-shaders.md` (7c part 5, the snapshot data; "7c part 5 status (2026-12-08, the last non-shader types)") |
| 2026-12-08 | The 1-px jitter of the distressed fox's (696) glow copy is drawn from the native client's own `Main.TileFrameSeed`: vanilla's 48-bit seed and step (`Utils.RandomNextSeed` on every fifth drawn frame, `Main.DoDraw`) ported literally, but started from a fixed value (`TileFrameSeed::START`) when the client starts, where vanilla starts it from a `Guid` hash per session. | The seed is presentation state that no snapshot carries; the client keeps its own copy (as the 2026-12-05 tile-variant and flicker streams) | Clients: the copy's jitter pattern differs from a given vanilla session, as it already differs between two vanilla sessions; the offsets (-1 to 1 px) and how often they change are vanilla's. The sweep sets the probe's seed per draw and matches every draw. Since 2026-12-08 (plan 69 7d3b) the same holds for the 1-px jitter of glow copies of the projectiles 1094 and 1113; the projectile layer keeps its own copy of the seed, stepped like the NPC layer's from the same start. Since 2026-12-08 (plan 69 7d3c) also for the jitter (-2 to 2 px per axis) of the four glow copies of the projectile 312 and of the four fading copies of 326-328 (`Utils.RandomInt(ref seed, -2, 3)` on a copy of `Main.TileFrameSeed`, Main.cs 35637-35662), from the same copy. | `plans/69-entities-dust-backgrounds-shaders.md` ("7c part 5 status (2026-12-08, the last non-shader types)") |
| 2026-12-07 | Animated items held by slimes (Fallen Star, the souls and the other `Main.itemAnimations` entries) can show a different cell of their animation than vanilla at the same moment. | Vanilla's item animations run on one global clock from the game's start (`Main.InitializeItemAnimations`, updated every tick); the native client runs the same cycle from its own start. The phase is not world state in either. | Clients: a held soul or star a few cells out of step with a vanilla client watching the same slime. | `plans/69-entities-dust-backgrounds-shaders.md` (7c part 5, the slime item) |
| 2026-12-06 | The first gore of a type whose sprite sheet is not loaded yet appears only once the sheet has streamed in; vanilla loads the sheet synchronously (`LoadGore`) and shows the gore at once. | The native client streams textures on its asset thread (platform step 4) and never blocks the frame on a load | Clients: possibly a gore that shows up a few frames late (or not at all if it would have expired first) the first time that gore type appears in a session; none once the sheet is loaded. | `plans/69-entities-dust-backgrounds-shaders.md` (7b part 3), commit `b4e969a` |
| 2026-12-05 | Light flicker (torches and other flickering lights) and the water decay jitter draw from the client's own seeded `FastRandom` streams; vanilla seeds the same streams at random per session. Under water style 13 (`Main.liquidAlpha[13] > 0`), the surface light's blue tint uses the midpoint of the random range where vanilla draws `Main.rand`. | The native lighting port (`trs_world::light`, platform step 6) must not draw from a gameplay stream; its streams are seeded so the check can compare with vanilla exactly | Clients: the flicker pattern differs from a given vanilla session, as it already differs between two vanilla sessions; in water style 13 the tint no longer shimmers randomly. The light itself (levels, colours, spread) equals vanilla's: plan 68's check compares it cell by cell and finds 0 differences. | `plans/68-lighting.md` |
| 2026-12-09 | The ambient sky's random draws (the `AmbienceServer` spawn timer, spawn picks and seed, and the `AmbientSky` entities' positions, fades and motions) and the event skies' random draws (their particles and motions) come from the native client's own seeded streams where vanilla uses `Main.rand` or a per-session seed: the client's ambient server is seeded 20263009, and each event sky's stream is seeded when the sky is constructed. The client's sky inputs are stand-ins (no player list, no event state, ambient and event textures not sized on the client; plan 69 "7f7a status (D2)" and "7f7b status"). | The ambient and event skies are presentation state that no snapshot carries, as the stars and clouds are (2026-12-08). | Players: which ambient creature appears when, and where the sky particles sit, differ from a vanilla client watching the same scene; the sprites and the rules follow vanilla. | `plans/69-entities-dust-backgrounds-shaders.md` (7f7a, 7f7b, 7f8) |
| 2026-12-09 | The weather's random draws come from the native client's own stream, not from vanilla's `Main.rand`: the drops' spawn (`Rain.MakeRain`, `NewRain`), the splash dust on a hit (`Rain.Update`, which runs at draw time inside `DrawRain`), the snow dust (`Main.snowing`), the sand dust (`Sandstorm.EmitDust`) and the dust slots they take (`Dust.NewDust`). The sandstorm's colour walk (`WeightedRandom<Color>`, vanilla's time-seeded `UnifiedRandom()`) has its own stream. The client moves the drops once per client tick (vanilla: once per drawn frame, inside `DrawRain`), and its snow and sand counts, sandstorm state and gfx quality are stand-ins until the snapshot and scene carry them. | Presentation must not draw from the simulation's stream (the 2026-12-03 row); the weather is presentation state that no snapshot carries (the 2026-12-05 and 2026-12-08 pattern) | Clients: the drops' positions, the splashes and the sand and snow dust follow a different sequence than on a vanilla client watching the same weather; their ranges, counts and rules are vanilla's (the weather sweep feeds the port the probe's stream and matches every tick, 33 of 33 states). At a frame rate other than 60 the drops fall once per tick, not once per frame. | `plans/69-entities-dust-backgrounds-shaders.md` (7f6 status) |
