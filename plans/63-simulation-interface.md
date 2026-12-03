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

## Open

- **1b:** inputs recorded at the three sources (rewriter mode `sim-input` for `Update_ReadInput` and `MessageBuffer`
  case 13; the oracle scripts call `SimInput.FromScript`).
- **1d, rest:** the projectile pump's presentation and sound kinds, the item pump's VISUAL_EFFECTS, and the
  player's presentation CALLs (EMIT_USE_VISUALS, ADD_LIGHT, PLAY_SOUND, ...).
- **1e:** Rust owns the phase order of `DoUpdateInWorld_Inner`.
- **1f:** the table of the remaining synchronous callbacks (the host surface), with the step that removes each.
- **Client check of the deferred effects:** needs the user's play test.
