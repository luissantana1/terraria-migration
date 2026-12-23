# Plan 63: the simulation interface (platform step 1)

`PLATFORM_ARCHITECTURE.md` §3 and §11 step 1. The approved plan's sub-steps are 1a-1f below; each one is behind a
flag until it passes its gate.

## Why

The engine rewrite (steps 2-15) needs one boundary between the Rust simulation and whatever drives it. Today the C#
game loop (`Main.DoUpdateInWorld_Inner`) calls per-module walks and pumps, and each pump yields synchronous commands
that C# answers mid-update:

| Module | CALL ids | Service ids | Presentation ids |
|---|---|---|---|
| player | about 434 | about 264 | about 69 |
| NPC | 42 | about 430 | about 260 |
| projectile | 242 command kinds | | |
| item | | 7 | |

Input is written straight into `Main.player[n]`.

## The interface (`rust/crates/terraria_rs/src/sim/`, host side `csharp/common/PortDiag/Sim*.cs`)

- **Inputs** (`sim/input.rs`):
  - `PlayerInput`: control bits `IN_*`, requests `REQ_*`, direction, pulley, gravDir, selected item, mouse world
    position, source.
  - `PlayerSync`: case 13's state part (position, velocity, mount, ghost, vortex stealth). It goes away with the
    netcode rewrite.
  - Inputs recorded while a tick is open belong to it; inputs recorded between ticks (packets, the oracle's script)
    belong to the next one.
- **Effects** (`sim/effect.rs`):
  - `Effect { tick, source FX_*, entity, kind, ints[8], floats[8] }` carries the command a pump used to yield, so the
    host plays it with the handler that answered it before.
  - `SimEffects.Play` drains the queue after the tick under `Main.SwapRandom("Effects")`. The stream is swapped in only
    when there is an effect, so a tick without effects touches nothing.
- **Snapshot** (`sim/snapshot.rs`):
  - `WorldSnap` (tick, time, dayTime, moon phase, wind, rain).
  - `EntitySnap` rows for every active player, NPC, projectile and item: previous position (`oldPosition`), position,
    velocity, size, direction, sprite direction, rotation, frame, `ai[]`, alpha, scale, and life / timeLeft / stack.
  - Published through a `TripleBuffer`. It is single-threaded until the sim thread (step 11) makes the exchange atomic.
- **Tile changes:** the tile grid's ordered journal, `TileChange` and `trs_tile_grid_drain_changes`.
- **FFI:** `trs_sim_layout`, `begin_tick`, `end_tick`, `record_input`, `record_sync`, `input_counts`, `push_effect`,
  `drain_effects`, `snapshot_world`, `snapshot_push`, `snapshot_publish`, `snapshot_read`.
- **Host:** `SimHost.BeginTick` / `EndTick` are the first and last statements of `Main.DoUpdateInWorld_Inner`
  (rewriter mode `sim-tick`, applied to `server/` and `host/`). Both return at once unless `SIM_INTERFACE=1`, or
  `SIM_SNAPSHOT_SWEEP=1`, which turns the interface on too.

## Decisions

- **2026-12-03 (user): presentation effects are deferred.**
  - What moves: dust, gore, sound, light, combat text and particles leave the pumps for the effect queue. The host
    plays them after the update on their own random stream.
  - What changes: on a client the simulation's random sequence changes, because vanilla draws dust and gore from
    `Main.rand` inside the simulation phase.
  - What does not: the server, because `Dust.NewDust` / `Gore.NewGore` return early when `netMode == 2`. The oracle
    therefore cannot see the change.
  - Checking it on a client needs the user's play test (deferred by the user).
- **Snapshot packing:** in step 1 the C# host packs every row, from the managed objects. Native-owned records are
  copied natively once the walks keep them across the tick; until then the sweep checks the marshalling and the
  active-entity accounting.

## Progress

### 1a + 1c-host (2026-12-03): the types, the tick boundary, the snapshot
- Rust `sim` module and FFI; cargo tests: the FFI round trip, inputs between ticks, effect drain order, triple buffer.
- `SimHost.cs` with a layout self-check (`[SIM] layout ok`) and the snapshot packing.
- `SimSnapshotSweep.cs`, `SimEffects.cs` (the drain; dispatch comes with 1d). Rewriter mode `sim-tick`: 2 edits
  each on `server/` and `host/`, then 0.
- Evidence (600-tick runs):
  - default (`run-server-621879`): `mybase`;
  - `SIM_SNAPSHOT_SWEEP=1` (`622085`): `mybase`. The sweep covered 718 ticks and 13,408 rows with 0 mismatches.
  - `SIM_SNAPSHOT_SWEEP=1` with every native module live (`622250`): `mybase`, sweep 0 mismatches. NPC update was
    193,582 native, 0 managed, 0 failures.
  - The world md5 was unchanged in all three.

### Testing rule (user, 2026-12-03)
- Hash runs are dropped from step 1 on: the engine rewrite changes the hashes by design.
- Each sub-step gets a smoke test instead:
  - `cargo test`;
  - server and host builds with 0 errors;
  - one short oracle run with the new flag on, which must finish without errors, failures or unhandled effects.

### 1b (2026-12-03): inputs
- New rewriter mode `sim-input`, applied to `server/` and `host/`: 2 edits each, then 0.
  - `Player.Update_ReadInput` ends with `SimInput.FromLocal(this, i)`.
  - `MessageBuffer` case 13 records `SimInput.FromNetwork(player13)` before its final `break`. The early break, a
    packet about the local player, writes nothing.
- The oracle scripts (`PlayerCensus.Tick`, `ORACLE_INPUT`) call `SimInput.FromScript`.
- `SimInput.Apply` writes a `PlayerInput` back into a `Player`. It is the path for the native client (step 9); nothing
  calls it yet.
- Smoke: the census with `SIM_INTERFACE=1` recorded 6,615 inputs over 7,118 ticks, with 50/50 phases, 0 managed calls
  and 0 failures.

### 1d, part 1 (2026-12-03): NPC and player presentation deferred
- The three pump chokepoints queue PRESENTATION and SOUND commands as effects and resume at once with a blank
  answer. They are `npc.rs` `advance` (AI), `npc/update.rs` `advance_update` and `player.rs` `advance`; the shared
  helper is `sim::defer_presentation`, switched by `trs_sim_set_defer_effects`.
- `SIM_EFFECTS=1` turns deferral on.
- `SimEffects` plays the queue after the tick through `NpcBridge.PlayEffect` / `PlayerBridge.PlayEffect`
  (`SimEffectsBridges.cs`), which call the bridges' own `Execute`.
- Smoke (600 ticks, every module live, `SIM_EFFECTS=1`): 445 effects played, 0 unhandled. NPC was 0 managed calls
  and 0 failures.

### 1d, part 2 (2026-12-03): player presentation CALLs, item effects; projectile kept synchronous
- **Player** (`player.rs` `PLAYER_PRESENTATION_CALLS`): 12 CALLs whose handlers were read and write no game state and
  send nothing:
  - hair-dye dust, particles, armor lights, rocket-boot and wing visuals, the Dead Cells particles;
  - the paladin particle, hurt combat text, hurt dust, the death sound, the tenth-anniversary death dust, the death
    dust explosion.
- **Player CALLs kept synchronous, because they write state or send a message:**
  - `UpdateTeleportVisuals` (`teleportTime`), `DoubleJumpVisuals` (`sandStorm`), `SpawnFastRunParticles`
    (`runSoundDelay`);
  - `DoMysticSashDodge` (a network message);
  - not yet checked: the hurt sound and the teleport effects.
- Smoke: 600 ticks, every module live: 11,370 effects played, 0 unhandled. Census with `SIM_EFFECTS=1`: 163,857
  effects, 0 unhandled, 50/50 phases, 0 managed calls, 0 failures.
- **Item** (`item/pump.rs` `step_deferring`): SOUND, the `UpdateItem_VisualEffects` service, and the presentations
  ShimmerSparkle, ShimmerLight, WetEnter, WetExit and the three despawns. `HeroicSetSound` and `ShimmerEffect`
  broadcast on a server and stay commands. `ItemCalls.PlayEffect` plays them on `Main.item[slot]`.
- **Projectile: see 1d, part 3.** The AI pumps' kind 3 ("presentation") mixes in gameplay: `Star.StarFall` spawns a
  star, ids 454 / 456 / 457 / 476 act on players, and 458 sets a frame flag.

### 1d, part 3 (2026-12-03): projectile AI presentation, classified per id
- `tools/gen-projectile-effects.py` reads every kind-3 branch of the two AI command loops in `ProjectileBridge.cs`, and
  the C# methods they call, recursively.
- It keeps an id only when nothing writes game state or sends anything. Excluded:
  - writes to the projectile, players, NPCs, tiles, items or frame flags;
  - spawns and kills;
  - network messages, including particle requests with `clientOnly:false`;
  - values returned to the pump;
  - calls into the generated `server/` code;
  - tracked sounds kept in projectile slots.
- Only writes to dust, gore, a sound's volume, the light delegate or the handler's own locals are allowed.
- **Result at the time: 134 of 174 ids.** It is 126 since part 4's stricter scan.
- **The 40 kept as commands include:**
  - the falling star (442);
  - NPC and item spawns (436, 439);
  - tile writes (413, 479);
  - held-projectile and item-rotation writes (451, 454, 456, 457, 465, 476);
  - frame flags (458, 464);
  - projectile `ai` / `localAI` / `timeLeft` writes;
  - network particles (391 and others);
  - the music pitch (386).
- **It writes two files from the same scan:**
  - `rust/.../projectile/presentation_ids.rs`: the ids;
  - `csharp/common/PortDiag/ProjectileEffects.g.cs`: those ids' branches, copied verbatim, played by
    `ProjectileBridge.PlayEffect`.
  - Rerun it after changing a handler.
- `projectile.rs`: the simple and context AI advance functions wrap their inner step and defer those ids
  (`defer_projectile_presentation`). A test checks that the table is sorted and leaves out the known gameplay ids.
- Smoke:
  - 600 ticks, everything live with `SIM_LIVE` / `SIM_EFFECTS`: 11,442 effects (72 from projectiles), 0 unhandled.
  - `PROJECTILE_AI_CENSUS`: 1,129 types, 22,676 native AI calls, 0 managed, 22,123 effects, 0 unhandled.

### 1d, part 4 (2026-12-03): the scheduler and kill pumps; a stricter scan
- **The scan is now an allowlist** (`tools/gen-projectile-effects.py`):
  - every method a handler calls must be a known presentation or pure-maths call, or a scanned helper; any other
    call counts as gameplay;
  - comments are stripped first;
  - writes through nested indexes (`Main.player[command.Ints[0]].x = ...`) are caught;
  - a handler must show something (dust, gore, sound, light, particle), so a bare `Main.rand` discard that keeps
    vanilla's sequence stays a command.
- **AI pumps:** 126 of 174 ids now, down from 134 under the looser scan.
- **Kill pump** (`kill_step` wraps `kill_step_inner`, source `FX_PROJECTILE_KILL`, played by `ExecuteKillCommand`
  itself):
  - deferred: kind 8 (stop a tracked sound) and 166 of kind 3's visual recipes;
  - kept as commands: kind 1 (cancel a channel), 2 (network), 17 (a broadcast particle), 18 (a player write),
    19 (a random discard), 47-49 and 53 (they check and write the projectile), 63 (it writes the kill census tape),
    68 (it returns the sound slot), and the recipes that write state or broadcast.
- **Scheduler pump** (`scheduler_advance` wraps `scheduler_advance_inner`, source `FX_PROJECTILE_SCHEDULER`, handlers
  read by hand, played by `ProjectileBridge.PlaySchedulerEffect`):
  - deferred: the sound (102), the collision presentation (115), the phaseblade presentation (107) except recipes 301
    and 1047, which broadcast, and the post-movement presentation (208) except type 211, whose `ProjLight` writes the
    projectile's `light`;
  - kept: the collision particle (114), which broadcasts.
- **Damage pump: nothing deferred.** Its presentation ids 1000-1004 broadcast particles or write projectile state.
- **Effects carry 16 floats** (kill recipes read up to `Floats[10]`).
- **`SimEffects` catches a handler's exception:** it counts the effect as unhandled and logs it, never throwing into
  the tick.
- **Smoke:**
  - 600 ticks, everything live: 12,131 effects, 0 unhandled.
  - Projectile AI census: 1,129 types, 0 managed calls, 44,579 effects, 0 unhandled.

### 1e (2026-12-03): Rust owns the tick order
- `sim/tick.rs` `HOST_PHASES`: the 19 statements of `DoUpdateInWorld_Inner` between `BeginTick` and `EndTick`.
  `trs_sim_tick_next` hands them out in order; `trs_sim_phase_count` / `trs_sim_phase_name` give the names.
- New rewriter mode `sim-phases`, applied to `server/` and `host/`: 20 edits each, then 0.
  - It copies the statements unchanged into `Main.__SimPhase(int k)`, with `Main.__SimPhaseNames`.
  - The originals become the fallback: `if (!SimHost.RunPhases(this)) { ... }`.
- `SIM_LIVE=1`: `SimHost.RunPhases` checks the names against the native list (`[SIM] tick order native (19 phases)`),
  then runs `__SimPhase(k)` for each k the native side hands out. On a mismatch the host keeps its own order.
- Smoke (600 ticks, `SIM_LIVE=1` with effects, sweep and every module live): native tick order, 13,642 phase runs
  (19 per tick), 0 unhandled effects, sweep 0 mismatches, NPC 0 managed calls / 0 failures.
- **Next:** a phase moves to native code by running it inside `trs_sim_tick_next` instead of handing it out. The
  players, NPCs and projectiles phases are the first candidates, since their walks are already native.

### 1f (2026-12-03): the host surface (what C# still does for the simulation)

These are the synchronous callbacks left after step 1: the checklist for retiring C#. The counts come from the
constants in `rust/crates/terraria_rs/src`; the split into kinds is an estimate from the names.

| Module | Queries (a) | Side effects (b) | Network (d) | Managed gameplay (e) | Removed by |
|---|---|---|---|---|---|
| player | about 50 CALLs + most of about 264 services (wing stats, NPC facts, biome reads, luck rolls, tile tests) | about 100 (new projectile, NPC buffs, achievements, gravestones, drops, liquid) | about 10 (hurt, luck, death, spawn, teleport, dodge sync) | about 200 CALLs into Player methods not yet native (movement pieces, buffs, equips, ItemCheck parts, grab items) | step 10 (game code ported natively; queries become native data) |
| NPC | most of about 430 services (AnyNPCs, luck rolls, walls, targets, dangers) | NewItem, NewNPC, event flags, towers, chat, broadcasts | NET_SEND, S_NET_UPDATE | 42 CALLs (AI fallbacks, FindFrame, checkDead, NPCLoot, collision, HitEffect, spawning) | step 10 |
| projectile | duplicate / blacklist / closest-player queries, falling probes | spawns, heals, world conversion, tile explosions, wiring, signs | SendData 27, kill sync, tile sync | the scheduler's AI / DAMAGE / PRE_AI calls and the `__PortDiag*` adapters | step 10 |
| item | CAN_PULL_ITEM | GetShimmered, register kill, spawn WoF, monster pickups | SlotFreed, SyncItem | none | step 10 |
| liquid / tile grid | region requests (`NEED_REGION`) | AddWater, CheckInteraction | tile squares | C# is authoritative for tiles (the native grid is a mirror unless `TILE_GRID_LIVE`) | step 10 (native grid authoritative), step 15 (world generation) |
| RNG | every RNG kind is a round-trip: the host owns `Main.rand` | | | | step 10 (native RNG streams per phase) |
| tick | 19 host phases (`sim/tick.rs`); particles, gores, dust, leashed entities, floating text, time, world gen and server/client are still managed | | | | step 10 (phase by phase) |
| network | | | all `NetMessage` sends and `MessageBuffer` receives | | step 13 |

### 1d, part 5 (2026-12-03): player presentation classified; hurt sound and teleport effects deferred
- **Classification** (handlers read in pristine `Player.cs` / `Main.cs`; "pure" means only dust, gore, sound, light or
  text, with no write to player, NPC, item, tile or projectile state and no network message):

| CALL | Handler | Class | Action |
|---|---|---|---|
| 738 | `PlayHurtSound()` (voice, mount and stoned sounds) | pure | deferred (added to `PLAYER_PRESENTATION_CALLS`) |
| 820 | `Main.TeleportEffect(..., Entry, ...)` (dust, gore, sound) | pure | deferred |
| 822 | teleport sounds `PlaySound(Item6, ...)` | pure | deferred |
| 824 | `Main.TeleportEffect(..., Exit, ...)` | pure | deferred |
| 823 | `StartCameraTransitionForPlayerTeleport` | writes camera state | stays a command |
| 825 | `TELEPORT_NET`: CheckSection and SendData | network | stays a command |
| 819, 821 | funky cooldown, pressure plate update | write player state | stays a command |
| 722 | `DoMysticSashDodge` | network message | stays a command |
| 571 | `UpdateBootVisualEffects(Item)` | writes the boot and dash flags | stays a command |
| 101 | `UpdateTeleportVisuals` | mixed: `teleportTime` writes (styles 2-4, final decrement) and dust | split pending |
| 105 | `DoubleJumpVisuals` | mixed: `sandStorm = true` and dust, gore | split pending |
| 144 | `SpawnFastRunParticles` | mixed: `runSoundDelay` write with its sound, and dust | split pending |
| 512, 513, 514 | `ItemCheck_EmitHeldItemLight`, `EmitFoodParticles`, `EmitDrinkParticles` (item row) | pure, reads `sItem.type` and player facts | deferred once the item type is copied into the effect (pending) |
| 515 | `ItemCheck_EmitUseVisuals(Item, Rectangle)` (item row) | pure, reads `sItem.type`, `sItem.shoot` and the rectangle | deferred once the item fields are copied (pending) |
| 516 | `ItemCheck_GetMeleeHitboxParticles` (item row) | pure dust and gore, but calls `ItemCheck_GetMeleeHitbox` (not yet checked) | pending |
| 517 | `ItemCheck_PlayInstruments` (item row) | mixed: `ApplyItemTime` writes the item and `Main.musicPitch` | split pending |
| 518 | `EmitMaxManaEffect()` (no item) | pure dust | not yet added (next) |

- **Item copy (pending):** `PlayerContext::item(row)` gives the item's record at defer time, so `advance` can copy
  `type` (and `shoot` for 515) into the effect's ints. The playback would then build a stand-in `Item` with those fields.
- **The player's own state at playback** (direction, velocity, mouth position, `itemAnimation`) is read at the end of the
  tick. That is the same rule as the other deferred effects, and the table in VALIDATION_RULES.md covers it.
- **Smoke** (600 ticks, every module live, `SIM_LIVE=1 SIM_EFFECTS=1`, run `reports/run-server-751178.log`): 3,638
  effects, 0 unhandled; player update native 122,663, managed 0, failures 0.
- **Gameplay test:** not run in this part. There are no vanilla traces yet (plan 64 needs v, v2 and p1..p4 recorded).

### 1d, part 6 (2026-12-03): item-row visuals deferred (512-516); splits still pending
- **Done (commit `ea05e86`):** the item-row presentation CALLs 512 (held light), 513 (food particles), 514 (drink
  particles), 515 (use visuals), 516 (melee hitbox particles) are deferred. `player.rs` `item_presentation_payload`
  copies the item fields the handlers read into the effect at defer time: `ints[6]` type, `ints[7]` shoot,
  `floats[0..=4]` scale, melee, noMelee, noUseGraphic, useStyle (the reads were checked in pristine Player.cs: 512-514
  read `type`; 515 reads `type`, `shoot`, `melee`, `noMelee`, `noUseGraphic`, `scale`; 516 reads `type`, `useStyle`,
  `scale`, `melee`). The playback (`PlayerBridge.PlayItemVisual`, `SimEffectsBridges.cs`) builds a stand-in `Item`
  (`SetDefaults(type)`, then those fields) and calls the handler on it, so the live inventory is never read.
  - Rust test: `item_presentation_payload_copies_the_item_fields`.
- **Smoke** (600 ticks, every module live, `SIM_LIVE=1 SIM_EFFECTS=1`, `reports/run-server-756826.log`): `[SIM] effects=5435
  unhandled=0`; `[PLAYER] managed=0 failures=0`; `[NPC] managed=0 failures=0`. The `Invariant Failed` lines are the same
  25 as the previous smoke (`reports/run-server-751178.log`): they are not from this change.
- **Gameplay test (plan 64):** `tools/gameplay-compare.py` PASS on every category (see plan 64, "1d part 6 result").
- **Not done (still synchronous, identical to vanilla):**
  - 101 `UpdateTeleportVisuals`: writes `teleportTime` (styles 2, 3, 4 and the final `-= 0.005f`); style 4's dust reads
    the value after its `-= 0.02f`. Split: the write stays synchronous, the dust and the random draws defer with a
    payload of style, the `teleportTime` used, `lastPortalColorIndex`, `lastTeleportPylonStyleUsed` and the hitbox.
  - 105 `DoubleJumpVisuals`: `sandStorm = true` sits inside the sandstorm branch, after its dust. The branch
    conditions read jump state at update time, so the payload must carry the branch choice, not re-evaluate it.
  - 144 `SpawnFastRunParticles`: `runSoundDelay` is written with its sound. Split as 101.
  - 517 `ItemCheck_PlayInstruments`: mixes state and network with the sounds. Writes `musicDist`, `ApplyItemTime`
    and `Main.musicPitch`; sends `NetMessage 58` and `AchievementsHelper` events; calls `PlayGuitarChord`/`PlayDrums`.
    Its only sounds are `PlaySound(type, position)` (`Item26`, `Item35`, `Item47`, and the guitar and drum sounds
    inside those helpers). Split: state and network stay synchronous; the sounds defer with their sound id and the
    position.
  - 518 `EmitMaxManaEffect` (pure dust, no item): not yet added.

### 1d, part 7 (2026-12-03): max-mana sparkle, teleport and double-jump visuals deferred (partial)
- **Done:**
  - **518 `EmitMaxManaEffect`** (sound 25 and five dust): pure, added to `PLAYER_PRESENTATION_CALLS` (commit `90af544`).
  - **101 `UpdateTeleportVisuals`** split (`90af544`): `teleport_visual_write` (u1_body_a.rs) does the `teleportTime`
    writes in pristine order; the dust (styles 0, 1, 4, 9) and its rolls are the deferred CALL **862**
    `PLAYER_CALL_TELEPORT_DUST` (`ints` style, portal colour, pylon style; `floats[0]` teleportTime at the dust).
    Playback: `ExecuteTeleportDust` (PlayerTeleportCalls.cs). Rust test `teleport_visual_write_splits_state_from_dust`.
  - **105 `DoubleJumpVisuals`** split (`4586a8c`): `double_jump_visuals_write` (u3_body_c.rs) decides the six branches
    (cloud, sandstorm, fart, unicorn, sail, blizzard) and makes the one state write (`sandStorm`); it passes a mask
    (bit 64 = the sandstorm gore gate `miscCounter % 3 == 0`) and `jump`. The dust, gore and draws are the deferred CALL
    **863** `PLAYER_CALL_DOUBLE_JUMP_DUST`, played by `DoubleJumpVisualsDust` (PlayerDoubleJumpCalls.cs, the pristine body
    with the conditions replaced by the mask). Rust test `double_jump_visuals_mask_and_sandstorm_write`.
- **Smoke** (after `4586a8c`, 600 ticks, every module live, `SIM_LIVE=1 SIM_EFFECTS=1`, `reports/run-server-777795.log`):
  `[SIM] ticks=718 ... effects=5435 unhandled=0`; `[PLAYER] update: ... managed=0 failures=0`; `[NPC] update: ... managed=0
  failures=0`; 25 `Invariant Failed` lines (the same as before part 7). `cargo test -p terraria_rs`: 1508 passed.
- **Not done:**
  - **144 `SpawnFastRunParticles`:** `runSoundDelay` is written with its sound. The sound reads `hermesStepSound`
    (SoundType, SoundStyle, IntendedCooldown), which is a managed `SoundPlaySet` set in `PlayerFrame` and is not in the
    record, so the native write cannot take the cooldown from the record. Options: a reduced sync CALL that writes only
    `runSoundDelay = hermesStepSound.IntendedCooldown` when the sound is due, plus a deferred CALL for the sound and the
    dust; or add the set to the record (not allowed without a layout change). Decide before implementing.
  - **517 `ItemCheck_PlayInstruments`:** reads the mouse and camera; writes `musicDist`, `ApplyItemTime` and
    `Main.musicPitch`; sends `NetMessage 58`; plays `Item26`/`Item35` and the guitar and drum sounds through helpers.
    The state and the network stay synchronous; only the `PlaySound` calls defer (pitch, volume and position in the
    effect). Not started.

### 1d, part 8 (2026-12-03): fast-run dust (144) and instrument sounds (517) deferred

- **Done:**
  - **144 `SpawnFastRunParticles` split** (`fdd31e3`): CALL 144 stays synchronous and keeps the state part: the step sound
    (when `runSoundDelay == 0` and the player stands) and the `runSoundDelay = hermesStepSound.IntendedCooldown` write, in
    pristine order. The `hermesStepSound` set stays managed; the record is unchanged. The dust is the deferred CALL **864**
    `PLAYER_CALL_FAST_RUN_DUST`, yielded by the horizontal unit after 144 (phase 7). Playback: `FastRunDust`
    (PlayerFastRunCalls.cs), reading the player at playback. Rust test `fast_run_calls_particles_and_wind_pushes` (the
    dust follows 144) and `instrument_sound_and_fast_run_dust_ids`.
  - **517 `ItemCheck_PlayInstruments` split** (`fdd31e3`): CALL 517 stays synchronous and runs the pristine body in
    order: `musicDist`, `ApplyItemTime`, `Main.musicPitch`, `NetMessage 58` and the achievements are the update's.
    Each `PlaySound` (Item26, Item35, Item47, the guitar chord and the drums, PlayInstrumentCalls.cs) is queued by the
    host as the effect **865** `PLAYER_CALL_INSTRUMENT_SOUND` (`SimHost.PushEffect`, `trs_sim_push_effect`), carrying the
    sound (ints 1), style (2), position (3, 4) and volume and pitch (floats 0, 1). The pitch is drawn at the pristine
    point (the luck roll and `GetRandomPitch` stay in the update). Without `SIM_EFFECTS` the sound plays at once.
    Playback: `ExecuteInstrumentSound`.
- **Smoke** (after `fdd31e3`, 600 ticks, every module live, `SIM_LIVE=1 SIM_EFFECTS=1`, `reports/run-server-791649.log`):
  `[SIM] ticks=718 ... effects=5360 unhandled=0`; `[PLAYER] update: ... managed=0 failures=0`; `[NPC] update: ... managed=0
  failures=0`; 25 `Invariant Failed` lines (as before). `cargo test -p terraria_rs`: 1509 passed. `build-server` and
  `build-host`: 0 errors.
- **Gameplay test of 1d part 8:** see plan 64, "1d part 8 result".
- **Still open (not Open items):** the client check of the deferred effects (the user's play test on a quiet machine,
  for part 8's dust and instrument sounds too).

## Open

- **The projectile damage pump's hit visuals (ids 1000-1004):** they broadcast particles or write projectile state, so
  they stay commands unless the broadcast moves to the netcode (step 13).
- **1c:** the snapshot is packed by the C# host. Native-owned records are copied natively once the simulation owns them
  across the tick (step 10).
- **1e:** every phase is still run by the host. Moving a phase into `trs_sim_tick_next` is the next use of the native
  order; players, NPCs and projectiles come first.

## Host table (per-call queries the sim asks the host)

Added 2026-12-12 (plan 70, 8c1 part 10). Each row is a service the sim yields and the host answers in the same call. Rows are removed when the data goes native.

| Id | Service | Purpose | Direction | Per call or cached | Retire when |
|---|---|---|---|---|---|
| 201012 (`SVC_CHEST_CAN_DESTROY`, `player_unit_id(1, 12)`) | RETIRED (plan 70, 8d2e part F): the case is removed from `csharp/common/PortDiag/PlayerUnit1BodyA.cs`; the smart cursor oracle asks the native store (`trs_chest_can_destroy`, `ChestBridge.CanDestroyNative`, flushed once per lookup) | none | n/a | retired 2026-12-15 (8d2e part F) |
| 201013 (`SVC_SMART_INTERACT`, `player_unit_id(1, 13)`) | `csharp/common/PortDiag/PlayerUnit1BodyA.cs` case 201013 | `Player.SmartInteractLookup()` (Player.cs 17488) after the smart cursor lookup (plan 70, 8c1 part 11, decision C); runs only when the lookup of case 201011 ran to its end; no answer value | sim asks, host runs it | per call | step 8d (the smart cursor's sim-owned switch and the port of `SmartInteractLookup`) DONE 2026-12-23 (10b-5): runs natively, plan 72. |
| 201011 mode 1 (`SVC_SMART_CURSOR`, `player_unit_id(1, 11)`, existing row; mode in i1) | `csharp/common/PortDiag/PlayerUnit1BodyA.cs` case 201011, mode 1 | the peer's `HeldItem.pick` for `Main.player[i2]` (plan 70, 8c1 part 12, the user's decision of 2026-12-12: the pick is passed per call, no row or ABI change); answered as `int_value`; no lookup runs in mode 1 | sim asks, host answers | per call (only for the peers the lookup reads) | step 10b (the sim-owned switch, with `SVC_SMART_CURSOR` retired) |
| (no service) `Main.moonPhase`, `Main.cloudAlpha` | `PlayerWorldInput.moon_phase` / `cloud_alpha` (formerly reserved; `PlayerBridge.cs` `BuildInput`) | per tick world values read by the smart cursor lookup (plan 70, 8c1 part 13, decision 1); not a host row | host writes, sim reads | per tick | step 10b (time and weather go native; the fields then come from the native world) |
| RETIRED 2026-12-14 (plan 70, 8d2e part B): CALL 641 `EquipCallBank4Item` and CALL 677 `EquipCallBank4Count` (the bank4 void-vault rows and count, read by unit 30 from plan 58's list) | `csharp/common/PortDiag/PlayerEquipCalls.cs` (cases removed); the sim reads the native store (`chest_store.rs` `bank_row` / `bank_len`) | was per call | not a row any more | 8d2e part B |
| RETIRED 2026-12-14 (plan 70, 8d2e B7): CALL 554 `useVoidBag()` (the void-bag test of `QuickMana`, unit 14 phase 302) | no host case: the reflected CALL 554 table row in `csharp/common/PortDiag/PlayerItems.cs` is unused by the sim now; `player/u14_gate.rs` `quick_mana_void` tests the inventory rows (type 4131) natively | was per call | not a row any more | 8d2e B7 |
| NARROWED 2026-12-14 (plan 70, 8d2e B7): CALL 552 `QuickMana()` (unit 14 phase 303) runs only for a bank4 candidate (void bag in the inventory, no inventory candidate, a bank4 row that qualifies from the store, or no store entry for the bank); every other void-bag case is native | `csharp/common/PortDiag/PlayerItems.cs` reflected CALL 552 (unchanged) | per call, only the declined case | sim asks, host runs the managed body | 8d2e B7 (item pipeline on a bank row: no free item row) |
| (item) switch the sim to own the smart cursor fill | `SVC_SMART_CURSOR` (201011) stays the active path; the Rust lookup (`player/smart_cursor.rs`, battery letter g, 3,692 states equal) is ported but not called | paused by the user 2026-12-12 (plan 70, 8c1 part 14): the client-kept `PlayerInput` bits have no path into the player module | n/a | n/a | step 10b: do it when the input path into the player module is reworked (then retire 201011 mode 0, keep 201013 until ported; 201012 is retired, 8d2e part F) DONE 2026-12-23 (10b-5): runs natively, plan 72. |

## Per-player input channel (plan 70, 8d1a3, decision 29; 2026-12-12)

`PlayerWorldInput.local: PlayerLocalInput` (80 bytes; it replaces `reserved[4]`, so the world input grows by 64 bytes). Each tick
the host packs the local player's `PlayerInput` words (`controls`, `requests`, `light_bits`, the same values `SimInput.Capture`
records in `TickInput.players`) and up to four command records (`kind` u16, `ints[3]` i32; kind 1 = `PLAYER_LOCAL_CMD_TOGGLE_HB_LOCK`,
the only kind implemented). The player module applies the channel only to `record.who_am_i == local.player`. `requests` bit 14
(`REQ_HOTBAR_LOCK_TOGGLE`) toggles `hb_locked` once per tick, with `PLAYER_CMD_SOUND` 22. Full layout: plan 70, decision 29.

| Id | Service | Purpose | Direction | Per call or cached | Retire when |
|---|---|---|---|---|---|
| (no service) `PlayerWorldInput.local` | `PlayerBridge.cs` `BuildInput` (from `SimInput`'s last local capture) | the local player's input words and command records, per tick (decision 29, plan 70 8d1a3) | host writes, sim reads | per tick | never (the input path stays; commands grow with 8d2) |
