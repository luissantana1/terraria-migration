# Plan 61: mounts and minecarts (ABI 42), the last Player piece

Written 2026-12-02. Row NM-001 of `plans/58-player-module-roadmap.md`. Read plan 58 (player pump, units, gates) and
plan 59 (generators, record pattern) first. The rules are the same: port, don't decline; integrate before the next ABI
(admitted, census, no declines, pristine throws through CALL 630); mod-readiness (`PLATFORM_ARCHITECTURE.md` §10).

## Why

Mount state is read through `PlayerFacts` and every mount action is a managed CALL (player CALLs 3-5, 14, 16, 117,
133, 160-170, 180, 593, 638, 639, 642, 736; tile service `SVC_FRAME_TRACK`). This is the last simulation code the
player calls managed, other than the input-driven `QuickMount`/`QuickBuff` (decided: managed until PLATFORM step 1) and
presentation.

## Size (pristine `Terraria/`)

| Source | Lines | Kind | Port |
|---|---|---|---|
| `Mount.Initialize` + `SetAs*` helpers (`SetAsHorse`, `SetAsChillet`, `SetAsMinecart`, `SetAsRollerSkate`, ...) | ~2,150 | data: `MountData` per mount type (69 fields, textures excluded) | generated table |
| `Mount` instance fields | 40 fields | state | generated `MountRecord`, Pack/Apply, layout check |
| Core: `SetMount` 112, `Dismount` 55, `CanMount` 25, `Reset` 21, `JumpHeight` 26, `JumpSpeed` 24, `CanFly` 21, `Flight`, `Hover` 215, `FatigueRecovery`, `AbilityRecovery` 23, `StartAbilityCharge` 26, `ResetFlightTime`, `TryBeginningFlight` 20, `CheckBuff`, `UpdateAfterEquips` 53, `TryDismount`, `TryEarlyDismount`, `TryPettingMount` 54 | ~750 | simulation | native |
| `UpdateEffects` 412, `UpdateFrame` 945 (+ golf cart 53, velociraptor 19) | ~1,430 | simulation with dust/light/sound | native; dust, light and sound as ordered presentation effects |
| Abilities: `UseAbility` 91, `AimAbility` 167, `UseDrill` 122, `UpdateDrill` 23, drill smart cursor 74, `ClampToDeadZone` 39, `CastSuperCartLaser` 34, `GetMinecartMechPoint` 26 | ~580 | simulation (projectiles through the existing spawn path) | native |
| `Minecart.cs`: `TrackCollision` 396, `GetOnTrack` 45, `GetWheelsPositions` 14, `HitTrackSwitch`, `FlipSwitchTrack` 25, `TrackRotation`, `FrameTrack` 227, `PlaceTrack` 22, `TryFittingTileOrientation` 45 (+ helpers) | ~900 | tile grid and physics | native |
| `Minecart.Initialize` | 446 | data: track tables | generated table |
| Player mount-gated entries: `MowTheLawn`, `MowGrassTile`, `WallClimbMovement`, `RollerSkateMovement`, `TryUsingDiggerCart`, `GetMinecartDamage`, `LightAlongMount` | ~400 | simulation | native |
| `Mount.Draw` 577, `DoSpawnDust` 198, `DoFailedDismountDust` 54, the `Emit*`/`Do*MinecartEffect` helpers, `TrackColors` 121, `GetSourceRect` | ~1,100 | presentation | managed (renderer later) |

About 4,000 lines to port by hand plus ~2,600 generated.

## Units

Plan-61 unit numbers (43-48 below) are work units. The mount methods that need host commands (buffs, dust, sound,
netcode, the size change) become player **entries** in player units 55.. (entry = unit * 16 + k): units 43-54 are the
item pump's (entries 688..879, plans/59 D6), so the player's mount units start at 55 (entry 880). Native player code
calls them through `PLAYER_CALL_ENTRY_BASE + entry`, and a rewriter mode (`mount-unit-boundaries`) wraps the managed
`Mount` methods so every caller reaches the native body, as `player-unit-boundaries` does for `Player`. The pure
methods (no host command) run inline on the packed mount (unit 44b below).

Already native before ABI 42 (plan 58 NM-001 listed them as pending): `TryUsingDiggerCart` (98), `MowTheLawn` (99),
`MowGrassTile` (100), admitted by `u6_horizontal::admits`.

| Unit | Scope | Done when |
|---|---|---|
| 43 | Generators: `tools/gen-mount-data.py` (`Initialize` + `SetAs*` → `player/mount_data_table.rs`, `--check` fixed point; mount type count from a registry, not a constant) and `tools/gen-minecart-data.py`; `MountRecord` generator (as `gen-item-record.py`), Pack/Apply, layout check, record self-check | table rows = `MountID.Count`; record round trip; sweep: every mount type's `MountData` managed vs table, 0 mismatches |
| 44 | Mount core (row above) | unit tests from pristine values; CALLs 160-170, 180, 639, 642 switch to native |
| 45 | `UpdateEffects`, `UpdateFrame` | CALL 166 and the frame CALLs native; presentation effects ordered |
| 46 | Abilities and drill | CALLs 167, 168 native; drill tile ops through the existing tile commands |
| 47 | Minecart physics and track tile ops (`SVC_FRAME_TRACK` native) | track sweep: `TrackCollision` and `FrameTrack` managed vs native over generated track layouts |
| 48 | Player mount-gated entries (CALLs 3-5, 14, 16, 133, 593, 736) | admitted; census reached |

## Gate (ABI 42)

As plans 58/59: admitted, no declines, census failures 0 / managed 0 with a census phase that mounts each mount type
on the census player (ground, air, water, a minecart on a generated track), 600-tick arms equal `oracle/mybase.txt`
(rng column aside: the known flake), real save hash unchanged. The client play test (ride, fly, drill, minecart) is
added to the player play test.

## Mod-readiness

`MountData` is a registry table (mods add mounts; vanilla rows registered first); the mount type count is the registry's;
mount behaviour dispatches through one table per hook (`update_effects`, `update_frame`, `use_ability`), with vanilla's
`switch (_type)` cases as the entries; `MountRecord` gets an extension slot.

## Progress

### Unit 43 (2026-12-02): done

- Rewriter mode `mount-private-fields` (the `player-private-fields` rewrite generalized: `RewritePrivateFields`): 24
  edits on `server/` and on `host/`, then 0 (fixed point).
- `tools/gen-mount-record.py` → `player/mount_record.rs`, `csharp/common/PortDiag/MountRecord.g.cs`: 21 managed fields
  plus the extension slot (22 fields, 70 bytes). Left out: `_data` (native reads the table by `_type`), `_debugDraw`,
  `_mountSpecificData` (per-mount object: the units that use it), `_defaultDelegatesData`.
- `tools/gen-mount-data.py` → `player/mount_data_table.rs`: a small interpreter over `Mount.Initialize` and the four
  `SetAs*` helpers as a dedicated server runs them (texture blocks skipped and checked to touch only presentation);
  66 rows, delegates as name ids (`PlayerSize` matters to the simulation), the static vectors (Scutlix eyes after the
  `-=` loop, the drill / Scutlix / Santank texture sizes). Any other statement form stops the script.
- `player/mount.rs`: exports for the checks. `MountRecordBridge.SelfCheck` (from `PlayerBridge.Ready`): layout, round
  trip, per-field mapping; `MOUNT_DATA_SWEEP=1` compares every type's managed `MountData` with the table.
- Evidence `reports/run-server-476981.log` (600 ticks, PLAYER_LIVE MOUNT_DATA_SWEEP): `[MOUNT] record self-check: 22
  fields, 70 bytes, round trip same, per-field mapping same`; `[MOUNT] data sweep: types 66, fields 4303, mismatches 0`;
  md5 `3c845d60b2ea` = `mybase`. cargo test: the mount tests pass (1,464 total).

### Unit 44a (2026-12-02): the mount state in the player pump

- `PlayerStatics` carries `mount: MountRecord` (ABI 42; `PLAYER_STATE_VERSION` 34 → 42): packed with the statics at the
  start and after every command, written back before every command and at DONE, restored on failure, per slot in the
  update-all walk. `PackStatics` / `ApplyStatics` take the player. `MountRecordBridge.ApplyToPlayer` also points
  `_data` at the new type's row when native code changed `_type` (the record leaves `_data` out).
- Evidence: `reports/run-server-480308.log` (PLAYER_LIVE) and `reports/run-server-480426.log` (PLAYER_LIVE
  PLAYER_UPDATE_ALL), 600 ticks: md5 `3c845d60b2ea` = `mybase`, no failures; cargo test 1,464 passed; server and
  client trees build.

### Unit 44b, part 1 (2026-12-02): the pure core methods, inline

- The record now also carries `_mountSpecificData` flattened (`spec_kind`: null, boxed bool, DrillMountData,
  ExtraFrameMountData, SelectiveFlyingMountData; their fields; Pack/Apply by hand in `MountRecordBridge`) and `data_type`
  (the row `_data` holds: after a dismount `Reset` leaves `_data`, so it is not always `_type`). The rewriter mode
  `mount-private-fields` also makes Mount's private nested classes internal (5 edits per tree, fixed point). Record:
  67 fields, 241 bytes; the mapping check runs once per `spec_kind`.
- `player/mount.rs`: `MountRecord` methods `fatigue_recovery`, `ability_recovery`, `flight`, `reset_flight_time`,
  `jump_height`, `jump_speed`, `can_fly`, `can_hover`, `stop_ability_charge`, `check_buff`, `reset_head_position`,
  `update_after_equips` (pristine bodies; a null `_data` or a wrong specific object is an error, `PLAYER_ERR_MOUNT`).
- Call sites now native (CALLs removed): FatigueRecovery 164 (u1), AbilityRecovery 165 (u3), ResetFlightTime 170 (u3),
  Flight 162 (u4), UpdateAfterEquips 642 (u30). The mount facts they change (`mount_fly_time`) are refreshed in place.
- Evidence: 7,000-tick gate with every live flag and the census (`reports/run-server-486990.log`): player native
  707,639, managed 0, failures 0, declined none; item 2,880,344 / 0 / 0; world md5 unchanged. 600-tick arms
  (`run-server-486839.log`, and after UpdateAfterEquips `run-server-489868.log`): md5 `3c845d60b2ea` = `mybase`.
  The census does not mount anything yet: the mount census phase comes with the entries (unit 44c).

### Next (unit 44c onward), as found 2026-12-02

- `Dismount` / `SetMount` / `TryDismount` (CanDismount) / `CheckMountBuff` / `TryEarlyDismount` become player entries
  880..884 (unit 55, `u55_mount.rs`); `PLAYER_UNIT_COUNT` and the C# `PlayerEntry.Slots` (688 today) grow to 56 units
  (holes at 43..54: those ids are the item pump's). A rewriter mode `mount-unit-boundaries` wraps the `Mount` methods to
  `PlayerBridge.RunMount*(this, mountedPlayer, entry, .., XCSharp)`, which runs the native entry for
  `mountedPlayer` when `mountedPlayer.mount == this` (else managed). The existing CALLs 160, 161, 169, 180, 639 then
  reach native bodies with no change at their sites.
- Needs natively: `Collision.TryChangingSizeFromBottomCenter` → `TileCollisionInStepsOf16` (`SlopeCollision` over the
  native grid); `Player.shadowPos` is not in the record (a presentation array): its offsets go out as a presentation
  command; `ClearBuff` / `AddBuff` are native entries 450 / 448 (entry CALLs); `StopPettingAnimal` CALL 547; the
  `PlayerSize` delegates (Bat/Pixie/Rat, DelegateMethods.Mount) port natively; `DoSpawnDust`, the PalChillet sound and
  the achievement are presentation; `NetMessage.SendData(13)` is a NET_SEND.
- Then units 45-48 of the table (UpdateEffects, UpdateFrame, abilities/drill, Minecart physics and `FrameTrack`, the
  player's remaining mount CALLs 14, 16, 133, 593, 638, 736, 117), a census phase that mounts each type, and the
  ride/fly/drill/minecart client play test.

### Unit 44c (2026-12-03): the mount entries (player unit 55)

- `player/u55_mount.rs`: `Mount.Dismount` (880), `SetMount` (881), `TryDismount` (882), `CheckMountBuff` (883),
  `TryEarlyDismount` (884) ported on `state.statics.mount`. The dismount body is shared (phases 100..104); the checks
  jump into it. Native: the buffs (`buffs::clear_buff` / `find_buff_index` / `add_buff` inline), `Reset`, the
  mount-specific objects (`MountRecord::set_specific`: a new `DrillMountData` has its eight beams at -1), the
  `PlayerSize` delegates (Bat 20x18, Pixie 8x14, Rat 14x14), `FinalizeMountData`, and
  `Collision.TryChangingSizeFromBottomCenter` over the held grid (`tile_grid::try_changing_size_from_bottom_center`, the
  composed collision `try_change_size` with the `Collision` statics in and out). Host: NET_SEND 13 (owner only) and CALL
  861 (`PlayerMountCalls.cs`), one op per call in pristine order: StopPettingAnimal (petting is not in the record),
  `DoSpawnDust` (client dust, draws `Main.rand` there), the `shadowPos` shifts, the PalChillet sound, achievement 32.
- `PLAYER_UNIT_COUNT` 56, C# `PlayerEntry.Slots` 896; units 43..54 stay the item pump's (never routed by the player).
- Rewriter mode `mount-unit-boundaries`: the five methods keep their signatures and call `PlayerBridge.RunMount*(this,
  player, entry, args, <Name>CSharp)`; native when `player.mount == this`, else managed (counted). 5 edits per tree,
  then 0 (fixed point). The existing CALLs 160, 161, 169, 180, 639 reach the native bodies unchanged.
- Census: phase `mounts` (before `entry-reach`): every mount type for 10 ticks (SetMount at the phase spot, ride right
  with a jump, TryEarlyDismount, TryDismount, Dismount if still on); `[PLAYER-CENSUS] mounts:` counts the types mounted
  and dismounted.
- `PlayerBridge.PackFacts` packs `CanFly` through `CanFlyFact`: inside `SetMount` (type 54 set, its
  `SelectiveFlyingMountData` not yet created) pristine's `CanFly` throws on the null object; a pump started or resumed in
  that window (AddBuff's, managed or native) packed the fact and failed. Nothing reads the fact there.
- Evidence: cargo test 1,469 passed. 600-tick arms default / PLAYER_LIVE / PLAYER_LIVE+UPDATE_ALL
  (`run-server-504835`, `505038`, `505183`) and all live flags (`508480`): md5 `3c845d60b2ea` = `mybase`; unit 55 runs
  natively there too (CheckMountBuff from ResetEffects, 599/0/0). Census `mounts` alone (PLAYER_CENSUS_ONLY, 760 ticks):
  native and managed arms the same file (md5 `1839c9a6cccb`; one earlier native run drifted at tick 733, an NPC spawn,
  and its rerun matched: run-to-run noise). 7,000-tick gate with every live flag and the census (`run-server-508595`):
  49/49 phases, player native 714,301, managed 0, failures 0, declined none; unit 55 7,528/0/0, entries 880..884 all
  reached; `mounts: types 66, mounted 66, dismounted 66`; item 2,883,941 / 0 / 0; world md5 `36be1e8e` unchanged.

### Unit 45 (2026-12-03): UpdateFrame and UpdateEffects

- `player/u55_mount_frame.rs`: `Mount.UpdateFrame` (885, with UpdateFrame_Velociraptor and UpdateFrame_GolfCart's frame
  part) and `Mount.UpdateEffects` (886) native: the frame state, counters, idle timers (their `Main.rand` draws native),
  the walking grace, the drill's ground rotation (`collision_remaining::get_tile_rotation`), the pogo stick and Snail
  rotations, the boxed bool of mounts 44 / 45, the basilisk charge; the effects' player flags (auto jump, super cart
  defense, the damage boosts, jump options, knockback, lava, water, items, the Fishron counter). `MountRecord::run_speed`,
  `dash_speed`. Every dust, light, particle and sound block is one op of CALL 861 (ops 5..26, `PlayerMountCalls.cs`
  `MountEffect`), yielded at its pristine place; the host runs the pristine block there, its own `Main.rand` draws
  included. The Fishron wind check is an op answer (InAPlaceWithWind, asked only while it rains).
- Still host ops until unit 46: `CastSuperCartLaser` (op 12) and the Scutlix / Santank targeting with AimAbility /
  UseAbility (op 15).
- `mount-unit-boundaries` wraps UpdateFrame (`RunMountFrame`) and UpdateEffects too (2 more edits per tree, fixed point):
  the managed PlayerFrame and CALL 166 reach the native bodies.
- Evidence: cargo test 1,471 passed. Census `mounts` alone: native and managed arms the same file (md5 `1839c9a6cccb`,
  as in 44c; `run-server-511765` / `511903`), UpdateFrame 336/0/0, UpdateEffects 363/0/0. 600-tick arms default /
  PLAYER_LIVE / +UPDATE_ALL / all live flags (`run-server-513720`, `513813`, `513926`, `514042`): md5 `3c845d60b2ea` =
  `mybase`. 7,000-tick gate with every live flag and the census (`run-server-514141`): 49/49 phases, player native
  714,996, managed 0, failures 0, declined none; unit 55 8,227/0/0; item 2,888,387 / 0 / 0; world md5 unchanged.

### Unit 46 (2026-12-03): hover, drill and abilities

- `player/u55_mount_ability.rs`: entries `Mount.Hover` (887, with TryStabilizingSmallMountPositionBetweenSlopes; was
  CALL 163), `UpdateDrill` (888, CALL 168), `UseDrill` (889, CALL 167), `UseAbility` (890), `AimAbility` (891),
  `StartAbilityCharge` (892); and inside UpdateEffects the Scutlix / Santank targeting and `CastSuperCartLaser` (ops 12
  and 15 retired). Native: the control flow, mount and player state, `ClampToDeadZone`, the eye positions,
  `GetMinecartMechPoint`, the `Main.rand` draws that decide projectiles, Hover's collision (TileCollision, SlopeCollision,
  the Collision statics), the projectile spawns (SPAWN_PROJECTILE, source mount) and sounds; PickTile / PickWall as
  entry CALLs 321 / 322, the altar's Hurt as CALL 96. Host (ops 27-37): the CanBeChasedBy mask, the laser's pre-filter
  mask (NPC immunity is not in the peers) and its strike (`Projectile.Damage`), AimAbility / UseAbility from UpdateEffects
  through their wrappers, lights, the drill's smart cursor (CanKillTile / CanPlayerSmashWall), the altar check, the
  drill's dust (Main.rand), `Tile.SmoothSlope`.
- `mount-unit-boundaries`: 6 more edits per tree (13 in all), fixed point.
- Census `mounts`: the drill is switched on, aims, mines blocks then walls; the Scutlix aims and charges; the Scutlix and
  the Santank get a Blue Slime target. Not reached on the server: the owner-only paths (the Scutlix / Santank shots, the
  drill's PickTile / PickWall, the super cart laser, which also needs the unlocked super cart): the client play test.
- Evidence: cargo test 1,473 passed. Census `mounts` alone: native and managed arms the same file (md5 `e727d647a8ad`,
  `run-server-518001` / `518137`), all thirteen unit-55 entries native with 0 failures. 600-tick arms default /
  PLAYER_LIVE / +UPDATE_ALL / all live flags (`run-server-521562`, `521661`, `521752`, `521864`): md5 `3c845d60b2ea` =
  `mybase`. 7,000-tick gate (`run-server-521975`): 49/49 phases, player native 715,109, managed 0, failures 0, declined
  none; unit 55 8,336/0/0; item 2,883,983 / 0 / 0; world md5 unchanged.

### Unit 47 (2026-12-03): minecart tracks

- `tools/gen-minecart-data.py` → `player/minecart_table.rs`: interprets the frame statements of `Minecart.Initialize`
  (connections, track types, boost sides, heights; `_texturePosition` skipped), then the pristine post-processing (the
  height transform, `_trackSwitchOptions`, the first pressure / boost frames); `--check` fixed point.
- `player/minecart.rs`: TrackCollision (the BitsByte, the `ref` arguments, the landing count: its delegate calls come
  back as data), GetWheelsPositions, TrackRotation, OnTrack, GetOnTrack, GetMagnetPosition, FrameTrack as a plan (its
  return value, the frames it writes, its KillTile). `Player.MinecartSettings` rides in the facts (the five reserved
  ints, ABI 42).
- In the pump: unit 5's track block is native (`minecart_block`; was service 205102), with the delegate calls as CALL
  861 ops 38 (landing sound and sparks, with the velocity and rotation they saw), 39 (jumping sound), 40 (bumper sound),
  in pristine order; Minecart.OnTrack in units 1 and 3 native (were services 201007, 203103); PoundTile's FrameTrack
  planned natively and applied by op 41 (was service 220012).
- Still managed: `HitTrackSwitch` (Wiring, service 205105), `FlipSwitchTrack` (Wiring), `PlaceTrack` / `GetTrackItem`
  (WorldGen placement), the digger cart's `TryFittingTileOrientation` (MinecartDiggerHelper), the drawing; GrappleMovement's
  minecart hook (service 210003) goes with unit 48.
- `MINECART_SWEEP=1` (`MinecartSweep.cs`): the tables against Minecart's statics, then 24 random track layouts in the
  world copy (connected walks framed by FrameTrack, half of them re-framed at random, some tiles deactivated): per
  layout 400 cases of TrackCollision (70% snapped onto a piece by GetOnTrack, mostly sideways), TrackRotation,
  GetOnTrack / OnTrack, and FrameTrack (pound and not) on every tile; counting delegates, so no dust or Main.rand draw.
- Census `mounts`: a track in the arena's air (x 100..140, a rise, a booster each way, a pressure plate); the carts start
  on it (GetOnTrack) and ride.
- Evidence: cargo test 1,475 passed. `MINECART_SWEEP` (`run-server-528385`): 61,077 cases (1,364 table values), 0
  mismatches; coverage: on track 5,126, bumper 43, ramp 67, pressure plate 21, boosts 73 / 39, landings 935, FrameTrack
  true 16,294 and frames changed 15,007; negative control (`MINECART_SWEEP_NEGATIVE=1`, `run-server-528996`): 25,894
  mismatches. Census `mounts` alone: 27 carts snapped onto the track and riding it; native `fd6cfeaaf817` on three runs
  (`run-server-534001`, `535295`, `535422`); the managed arm gave `d8ed811bba7b` twice and `fd6cfeaaf817` once
  (`534159`, `535562`, `535667`): it alone flips, at tick 733 (an NPC spawn after the phase), the noise seen in 44c.
  600-tick arms default / PLAYER_LIVE / +UPDATE_ALL / all live flags (`run-server-534287`, `534396`, `534507`,
  `534598`): md5 `3c845d60b2ea` = `mybase`. 7,000-tick gate (`run-server-534697`): 49/49 phases, player native 715,457,
  managed 0, failures 0, declined none; unit 55 8,849/0/0; item 2,882,579 / 0 / 0; world md5 unchanged.

### Unit 48 (2026-12-03): the player's remaining mount calls

- Already native before this unit: CALLs 14 (WallClimbMovement, entry 147) and 16 (RollerSkateMovement, entry 149) are
  wrapper calls into native entries (both reached in the census).
- Now native: GetMinecartDamage (was CALL 133; `mount::minecart_damage`, its DamageVar draws in place, in unit 4's ram
  loop), UpdateFailedDismount (was CALL 117, unit 1), Hurt's dismount check (was CALL 736: the reason's source projectile
  is a host answer, CALL 861 op 42; the DismountsPlayersOnHit test (877..=879) and the TryDismount through CALL 160 are
  native), GrappleMovement's minecart hook (was service 210003: Position, RemoveAllGrapplingHooks, the cart from
  miscEquips[2] as op 43, the height boost from the table, GetOnTrack and SolidCollision native, SetMount through CALL
  180, the 25 sparks as op 44 with the rotation from before SetMount).
- Stay host calls, by kind: CALL 593 (LightAlongMount: lights, presentation), CALL 638 (`MinecartSettings = Default`:
  the settings are managed state the facts carry read-only), QuickMount (input, managed until PLATFORM step 1).
- Census: phase `cart-hook` (before `entry-reach`): a Track Hook latched on the arena's track pulls the player in and
  mounts the minecart; native and managed arms the same file (`run-server-540446` / `540557`, md5 `ec0630a5e352`).
- Evidence: cargo test 1,476 passed. 600-tick arms default / PLAYER_LIVE / +UPDATE_ALL / all live flags
  (`run-server-540662`, `540768`, `540892`, `541066`): md5 `3c845d60b2ea` = `mybase`. 7,000-tick gate
  (`run-server-541165`): 50/50 phases, player native 715,472, managed 0, failures 0, declined none; unit 55 8,963/0/0;
  `mounts: types 66, mounted 66, dismounted 66, carts snapped 27, on the track 27`; `cart-hook: mounted type 13`; item
  2,882,431 / 0 / 0; world md5 unchanged.

## ABI 42 status (2026-12-03): gated on the server

Units 43-48 done; the gate above holds (admitted, no declines, census failures 0 / managed 0 with the mounts, track
and cart-hook phases, 600-tick arms = `mybase`, world unchanged). Left: the client play test (ride, fly, drill, turret
shots, super cart, minecart on tracks), which also covers the owner-only paths a dedicated server cannot reach. The
managed remainder is presentation (`Mount.Draw`, dust and light blocks as CALL 861 ops), input (`QuickMount`), world
code (Wiring's `HitSwitch` / `FlipSwitchTrack`, WorldGen's `PlaceTrack`, `MinecartDiggerHelper`'s fitting) and
`MinecartSettings` (managed state, carried in the facts).
