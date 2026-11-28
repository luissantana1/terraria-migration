# Player module: validation notes

Approximations, assumptions and open points to revisit in the parity pass (plan 58). Port now, validate later: none of
these blocks a row; each says what to check.

## Foundation (ABI 32, N32-001..003)

- **What the record leaves out.** The generated record has 1,043 plain fields, private ones included (decision 5:
  the rewriter mode `player-private-fields` makes 47 private fields internal; the 41 plain ones are in the record). It
  leaves out 105 declarations (`tools/gen-player-record.py -v` lists them):
  - reference-typed objects (Item, Mount, the sitting/sleeping/petting/eye helpers, TagEffectStack, the private grapple
    blacklist `HashSet<Point>`, `_projectilesToInteractWith`, `_temporaryItemSlots`, `_pendingRefunds`, ...);
  - strings, DateTime, Color, frames, nullable vectors, presentation arrays (`_advancedShadows`), `_sizzleAudioHandle`;
  - `_channelShotCache` stays private (its type is a private nested struct).

  A unit that needs one of these needs a service or a CALL.
- **`nearbyTorch` bits.** The record stores `nearbyTorch` (bool[24]) as one u32; the self-check knows its length
  (`TorchID.Count`), so bits 24..31 are never applied.
- **Facts are packed, not live.** `PlayerFacts` is packed at the start and after every command.
  - `mount.JumpHeight(velocity.X)` / `JumpSpeed(velocity.X)` and `Delegations.PlayerSize` are evaluated at packing
    time. An entry that changes `velocity.X` and then reads them sees the pre-change value until its next command;
    pristine calls them at the point of use. `UpdateJumpHeight` does not change the velocity first.
  - The `PlayerSize` delegate is assumed pure.
- **Statics write-back.** All 17 statics in `PlayerStatics` are written back before every command and at the end, even
  the ones nothing writes (`defaultGravity`, `originalRunSpeed`). This is a no-op unless managed code changes one
  during a command and native code holds an older copy: the pump repacks after every command, so only a write between
  two of the pump's own steps could be lost, and there is none.
- **Context tables are tick-start snapshots.** As in the NPC module, the player, NPC and projectile rows are packed at
  the first native call of a tick and repacked only after commands that may change other entities. Another player's
  position read in the player loop is therefore its position at the start of the tick for earlier slots too; pristine
  reads the live object. This matters only with several players.
- **`Math.Max(float, float)`** is ported as Mono's `val1 > val2 ? val1 : (IsNaN(val1) ? val1 : val2)`
  (`cs_max_f32`). Check against the runtime's actual BCL if a NaN ever reaches it.
- **Self-check scope.** The record self-check runs on fresh `Player` objects. It checks the Pack/Apply mapping field
  by field, not the values a live player has.
- **Harness flake.** The first default smoke arm of the foundation (`reports/player-abi32/foundation/a/default`)
  diverged from `mybase` at tick 534. It matched when rerun (`b/default`), with nothing native in that arm. This is the
  load-dependent divergence recorded in `plans/npc-validation-notes.md` (ticks 510, 514, 551).

## Ported entries (N32-003)

- `UpdateJumpHeight`, `RefreshDoubleJumps`, `CancelAllJumpVisualEffects`, `SlopeDownMovement`, `ResizeHitbox`,
  `UpdateControlHolds`, `ResetFloorFlags`: straight ports, no draws.
  - `PLAYER_LIVE=1` smoke: 4,193 native calls, hash = `mybase`.
  - `CancelAllJumpVisualEffects` leaves the goat and basilisk flags alone, as pristine does.
  - `UpdateControlHolds` moves `FlexibleWandCycleOffset` only for the local player. On the server it never does.

## Census (N32-012)

- **Remote player only.** The census player is remote on the server. What the server never runs for it, and the script
  does not imitate, stays out of the census: the input block, `ApplyTouchDamage`, `CheckCrackedBrickBreak`,
  `CheckIceBreak`, `TryToShimmerUnstuck` / `ShimmerUnstuck` (inside `Main.myPlayer == whoAmI` blocks), drowning damage,
  wind (`CanBePushedByWind`), mounts. The client play test covers them.
- **What the script imitates** (as a client's packets would): the hook (MessageBuffer case 27, latched with `ai[0] = 2`;
  the server cannot `NewProjectile` for a remote owner), `Spawn(ReviveFromDeath)` after a short `respawnTimer`, and the
  Shimmer buff (the local player gives it to itself). Each phase teleports the player and refills its life, so phases
  are independent; the existing scripted hits (every 40 ticks) still land during the census.
- **Arena.** Built at tick 35 in the run's own world copy, 70 tiles right of spawn and 40 above it (Kingdom_of_Hoodlums:
  x 2165..2317, floor row 195), by clearing a 153 x 73 box and writing tiles through the setters (so the native tile
  mirror follows). No frames are computed (collision does not read them).
- **Harness flake, more often in long arms.** Over 8 census arms of 2,300 ticks, 3 had one tick with a few extra
  `Main.rand` draws (`rng=` column first, at ticks 1307, 1656, 2174; on either arm), sometimes followed by a state
  divergence. Reruns match (`final2/`: both arms `ea99d2dfc05db8b3`). Same signature as the NPC module's load-dependent
  flake ("another thread touching the global call counter"); worth finding before parity work, since a long census is
  where it shows.

## Units 1-12 (N32-004..011) and their integration

### Integration changes (shared code)

- **`Collision` result statics.** Pristine's collision calls set `Collision.up/down/stair/stairFall/sloping` (and
  `WetCollision` sets `honey/shimmer`), and later code reads them: `Update` reads `Collision.up` / `down` at 28477
  after the collision block (u5, service 205106); DryCollision and SlopingCollision read them right after their own
  call (native, local). `PlayerStatics.collision` (bits `COLLISION_UP` .. `COLLISION_SHIMMER`, the former reserved
  byte: no layout change) now carries them: packed from the managed statics with the rest, written back before every
  command and at the end, restored on a native failure. Native calls record what pristine's call writes:
  `player_tile_collision` (TileCollision: up, down; used by WetCollision, DryCollision and the Queen Slime hook
  teleport), `sloping_collision` (SlopeCollision: all five), DryCollision's `StepConveyorBelt` (up/down of its last
  TileCollision, only when a belt moved the player), u5's `WetCollision` (honey, shimmer). Unit 12 keeps its services
  (UpdateTouchingTiles 212101 with a mask, UpdateNetOffset 212102); the host repacks after them, so both paths agree.
  u5 still reads up/down through service 205106 (correct now: the statics are written back before it); it could read
  `state.statics` directly and save a yield.
- **`PlayerFacts.mount_type`** is now `mount.Type` always: -1 when no mount is active (was 0). `PlayerFacts::default()`
  still has 0, so u5/u6 keep their local "inactive = -1" mapping (now a no-op on live data); every other read is
  guarded by `mount_active()` or compares with a type other than 0/-1.
- **`StepConveyorBelt` row test** (`collision_remaining::step_conveyor`): was `p.y * 16 < bottom (float)`, now
  pristine's `point.Y < (int)position.Y + height` (a tile row compared with a pixel row). Only a player on a track
  reaches it (`is_player && onTrack`); NPC, projectile and item paths pass `is_player = 0`, so their hashes cannot move.
  No smoke arm rides a minecart: untested beyond the Rust tests.
- **World input after `Update_ReadInput`.** The pump now rebuilds `PlayerWorldInput` (mouse, screen, flags) after CALL
  64, so segment A's tile target sees this tick's mouse as pristine does. Other CALLs still see the pump-start input.
- **CALL 145 `MakeFloorDust`** passes all five arguments (i1 Falling, i2 type, i3 frameX, i4 frameY, i5 paintColor);
  nothing calls it yet (unit 12 uses its own presentation 212000).

### Constant sets written out natively (check against pristine's tables in the parity pass)

- `MountID.Sets.IsRollerSkates` {57..60} (u3, u6), `DontHoldItems` {55, 56, 61} (u6, u11 `hasBreathingReed`),
  `CanDash` {56..65} (u8), `Cart` (u7, u10), `CanUseHooks` (u10).
- `Main.tileRope` (u10, Main.cs 9459-9467), `Main.tileBouncy` {371, 446, 447, 448} (u12), `TileID.Sets.CrackedBricks`,
  `IceSkateSlippery`, `Conversion.Sand / Sandstone / HardenedSand`, `TouchDamageDestroyTile` (u12); the touch-damage
  sets are bounds-checked like pristine's arrays.
- `Item.potionDelay` / `restorationDelay` / `mushroomDelay` = 3600 / 2700 / 1800 (statics pristine never writes) and
  `ItemID.Sets.BonusMeleeSpeedMultiplier` (a four-entry table) (u2).
- `DebugOptions.noLimits`, `FakeNetOffset`, `NoDamageVar` taken as their defaults (u12).

### Skipped calls with no effect, and order changes that do not change outcomes

- u2: the two `WorldGen.IsRope(num34, num32 -/+ 1)` checks in the pulley hop (both branches assign the same `y2`;
  `IsRope` is pure); the `Main.tile[..] == null` fills.
- u4: `ShouldDrawWingsThatAreAlwaysAnimated()` for wings 40/44 (a pure getter, result unused).
- u6: `HeldItem.useTurn` is asked only while `itemAnimation != 0` (pristine's `||` short-circuits), `ChangeDir` only when
  the direction changes, and the `TryUsingDiggerCart` / `MowTheLawn` CALLs only when their own entry gates hold. So
  entry 98 shows as unreached in the live census (it runs 2,124 times managed, returning at once).
- u7: the stomp scans pre-filter NPCs natively (active, not `dontTakeDamage`, not friendly, foot rect intersects) before
  asking the host for the rest of the filter; the pre-filter is pure. u8 does the same for the dash hit scans.
- u9: the wall-slide dust is yielded after every field is set (pristine sets `sliding = true` after the dust, which the
  dust does not read).
- u11: `LocalInputCache.PressingAnyInput` is asked only when `timeShimmering >= 1200` (no side effects). Own entries
  run each other natively instead of through their hooks (WetCollision → TryFloatingInFluid, DryCollision →
  SlopeDownMovement / SlopingCollision, TryToShimmerUnstuck → ShimmerUnstuck); unit 1 runs `ResizeHitbox` and the
  body runs `ResetFloorFlags` inline, and GrappleMovement runs `RefreshDoubleJumps` inline (u7's helper). The live census counts those
  entries lower (ResizeHitbox 2,268 vs 4,567, ResetFloorFlags 31 vs 1,678, RefreshDoubleJumps 665 vs 771, Sloping /
  SlopeDown 2,138 vs 2,144, TryFloatingInFluid unreached); the hash is the same.
- u11 DryCollision long loop: pristine compares `velocity` with itself after WaterCollision (never true); ported as is.
- u3 → u4 hand-over after the rocket-boot branch enters D at `D_MID_BRANCH` with `flag19 = 1` (exact: flag19 is dead
  after that `else if`).
- u12 UpdateTouchingTiles reports which Collision statics its IsClearSpotTest / FindCollisionTile chain wrote by running
  it twice (all-false and all-true initial statics) and masking the bits that agree.

### Still managed through a service or CALL (not native yet)

- u5: `Collision.StepConveyorBelt` in the body (service 205103), `Minecart.HitTrackSwitch`, `Collision.SwitchTiles`,
  `AchievementsHelper.HandleRunning`, the minecart track block, `ZoneSnow`.
- u11: `TryFindingShimmerFreeSpot` (ShimmerHelper, FindSpawn), `Teleport`, `shimmerUnstuckHelper.StartUnstuck`.
- u12: `Wiring.HitSwitch` (wiring is tile-grid code, managed until ported).
- u2: the gem inventory scan, the achievements block, `DD2Event` arena checks, `movementAbilitiesCache` copy/paste.

### Null tiles

- u12: a null `Main.tile` entry that pristine would create (`GetFloorTile`) or dereference is an error, so the entry
  runs managed; `Framing.GetTileSafely` reads a null entry as an empty tile without storing it. u10 and u6 read a null
  cell as an empty tile (`CanMoveForwardOnRope`, rope tests, `SolidTile(GetTileSafely(..))`). u1 creates the
  three tile-target tiles through service 201010 in pristine order (its fall-cloud scan is service 201008). u8's `SolidOrSlopedTile` reads null as false.
  On the server the grid has no null entries after load, so none of this shows in the smoke.

### Census with every unit native (2026-11-28, `reports/player-abi32/units/`)

- `census2/`: `PLAYER_CENSUS=1` and `PLAYER_LIVE=1 PLAYER_CENSUS=1` both `ea99d2dfc05db8b3` (unchanged from N32-012),
  0 exceptions, 0 MISMATCH, failures=0, all 18 phases with the same `seen=` flags. Live arm: native=49,795,
  managed=0; body segments 1:2299 2:2268 3:2268 4:2268 5:2268 (31 ticks return early in segment A: dead/respawn).
- `census/` (first pair): the live arm diverged (`dd369ca867fc6209`): 4 extra `Main.rand` draws at tick 1195 (the
  double-jump phase) with the state hash still equal, one more at 1198, the state from 1200. The `.txt` `rng=` column
  moved first and the rerun (`census2/`) matched: the known load-dependent harness flake, not a port bug.

## ABI 33 scaffolding (N33-001, 2026-11-28)

- **What the item record leaves out.** `ItemRecord` has the 105 plain fields of pristine `Item`; `UseSound`, `ToolTip`,
  `Variant`, `_nameOverride`, `BestiaryNotes`, `Color color`, `int? shopCustomPrice` and the private price constants
  stay out (`tools/gen-item-record.py -v`). A unit that needs one needs a service.
- **Item table scope.** Rows 0..=58 are `Player.inventory` and rows 59..=60 the call's loose `Item` arguments. Banks,
  the void vault, `Main.mouseItem`, armor and dyes are not rows; the ItemCheck family reads only the inventory for ammo,
  potions, wands and buckets (`HasAmmo`, `PickAmmo_IterateRange` take `inventory`). A call with more than two distinct
  non-inventory `Item` arguments overflows the rule and runs managed (none of the 116 entries has more than one).
- **Object identity.** Native code changes item *fields*; replacing an inventory object (`inventory[k] = new Item()`),
  `TurnToAir` and `SetDefaults` are CALLs, so pristine's object replacement is kept where a port calls them. A native
  failure restores every row's fields from the start copy onto whatever object is in the slot then (if a CALL replaced
  an object before the failure, the new object gets the old fields).
- **Row facts are packed, not live.** `PackItemRow` evaluates `IsAir`, `IsACoin`, `IsCurrency`
  (`CustomCurrencyManager.IsCustomCurrency`), `GetFlexibleTileWand()`, `CanBeQuickUsed` and the `ItemID.Sets` bits at
  packing time (start and after every command). An entry that changes `type` or `stack` and then reads a derived bit
  (`IsAir`) sees the packed value until its next command; compute it from the record instead (`type > 0 && stack > 0`).
- **`DebugOptions.ManaV2`** is a mutable static (default `true`); `player/item_use.rs` reads it as `true`.
  `DebugOptions.LogItemUse` (chat lines) is not ported.
- **Ported entries (12).** `ApplyReuseDelay`, `TryAllowingItemReuse`, `ItemCheck_ApplyManaRegenDelay` (the delay itself
  is reflected CALL 550 until ABI 34), `GetWeaponKnockback`, `GetWeaponCrit`, `HasAmmo`, `GetSlowMagicUseTime`,
  `ResetMeleeHitCooldowns`, `UpdateMeleeHitCooldowns` (`meleeNPCHitCooldown[i]--` wraps like C#'s unchecked int),
  `CanHitNPCWithMeleeHit`, `SetMeleeHitCooldown` (an index outside 0..200 is an error, so the managed body throws the
  same IndexOutOfRangeException), `ApplyAttackCooldown()`. Exact by reading; checked by Rust tests and the census
  counters only.
- **The census acts as the owner.** Pristine runs `ItemCheck_OwnerOnlyCode` (shoot, melee hits, mining, placement,
  buckets, wires) only for `whoAmI == Main.myPlayer`; a dedicated server never is. During the item phases the census
  sets `Main.myPlayer` to the synthetic slot for the length of its `ItemCheckWrapped` only, puts the mouse and
  `Player.tileTargetX/Y` on the phase's target and gives `Main.Camera` a 1920x1080 client view matrix
  (`ItemCheck_PlayInstruments` reads `Camera.SmallerScaledAxis`); everything else in the tick still sees a remote player
  (projectile AI, NPCs, net). This is a client emulation, not a server path: it exists to reach the code. Projectiles
  spawned this way are owned by player 0 but updated as a remote player's on the server, so their AI is the non-owner
  branch; the client play test is the real check.
- **No yoyo on the server.** A yoyo throw ends in `AchievementsHelper.HandleSpecialEvent(this, 7)` (pristine 50062),
  which dereferences `Main.Achievements` (null on a dedicated server) once the thrower is `Main.myPlayer`; the exception
  escaped `Update` (Main swallows it) and, in the live arm, failed the native `Update` (which then re-ran managed, so the
  tick's earlier commands ran twice and the arms diverged). The census uses Magic Missile for the channelled path.
- **Exceptions are swallowed.** `Main.UpdateWorld_Players` catches every exception from `Player.Update` silently. The
  census therefore reports exceptions leaving `ItemCheckWrapped` during its item phases (`[PLAYER-CENSUS] item use
  threw`); outside the scope they stay invisible, as in pristine.
- **Census evidence (`reports/player-abi33/scaffold/`).** `final1/`, `final2/`: both arms of each pair have 0
  exceptions, 0 MISMATCH, failures=0, all 34 phases with the same `seen=` flags, and are line-for-line identical except
  the `rng=` column (no-`rng=` hashes: `final1/` both `4a8af3ccffd582cb`, `final2/` both `c0ea93e3307eb921`). The
  `rng=` column (`Main.rand.inext` read by reflection) differs in windows of 80-450 ticks inside the item phases and
  then agrees again while the state hash never moves, on either arm and on sequential runs too (`seq1/`, `seq2/`), so
  the file hashes differ (`final1/` `03231f52746863dd` vs `ecccc2f4f76368e4`). That is the harness flake's signature
  (`rng=` first), now in most long runs: the item phases allocate many short-lived `UnifiedRandom`s (projectile
  visuals) whose native handles a finalizer thread destroys (`UnifiedRandomBridge.RngHandle.ReleaseHandle`), the likely
  "other thread". Worth finding before the parity pass; compare census arms without the `rng=` column until then.
- **Run-to-run.** The two pairs agree with each other up to tick 3,720 (the spear phase) and differ after it, while
  the arms inside each pair (run at the same time) agree: some code the item phases reach depends on wall-clock time.
  Not chased (port now, validate later).
- **Census reach.** 80 of the 117 ABI 33 entries run (both arms); the 37 unreached are listed in the ItemCheck brief
  (mostly items the script does not use: shields, Foxsparks, golf, zenith, DD2, biome torches, paint, cannons, critters,
  fishing bait, pumpkins; and helpers only other modules call). The hammer phase reaches `PickWall` twice but the scripted
  hits (every 40 ticks) knock the player out of range before the third hit, so `wallHit` is not seen.

## ABI 33 units 13-24 (N33-002..011) and their integration (2026-11-28)

### Integration changes (shared code)

- **Mid-pump context refresh.** The player, NPC and projectile rows were packed at the first native call of a tick and
  repacked only at the next pump start (or a nested pump's start), so a pump read its own kills, spawns and field
  writes stale until it ended. `PlayerBridge.RunPumpAt` now repacks the three tables in place after any command whose
  handler called `InvalidateContext` (every spawn, strike, hurt, CALL, and the unit services that write another
  entity), before it resumes; all depths point at the same arrays, so an outer pump also sees what a nested one
  repacked. Native loops now read projectiles and NPCs live, as pristine does. Audit of what relied on the stale
  snapshot: only unit 18's `DestroyOldestProximityMinesOverMinesCap`, which rebuilt its list from the start snapshot
  and replayed the kills so far; with the refresh the replay would have dropped one survivor per kill, so it now
  rebuilds the list from the live table (the killed mine reads inactive, as pristine removes it from its list) and
  kills the oldest while over the cap. The other loops that yield mid-scan (u13 channel / foxsparks, u18 digtoise,
  pets, turrets, stardust dragon, u19 golf / zenith / killing cards, u21 torch god, u23 bobbers) only resume after the
  index they handled, so they read the same or a more pristine state. Units 16, 19 and 24 keep their host-side scans
  (services), which are exact either way (u24's also needs `minion` / `minionSlots`, not in the rows). ABI 32 entries
  see the refresh too: `PLAYER_LIVE=1` (600 ticks) still hashes `mybase`.
- **Held item identity.** Pristine `ItemCheck` keeps `Item item = inventory[selectedItem]` for the whole call. The only
  reachable path that replaces that slot during `ItemCheck` is `PlaceThing_LockChest` (42062: the last key used,
  `inventory[selectedItem] = new Item()`); `TurnToAir`, `SetDefaults`, `ChangeItemType`, `ConsumeItem`,
  `PutItemInInventoryFromItemUsage` and the consumables change the object in place, and the wand-material loop
  (43692) replaces another slot. Fixed: `RunNative` pins the held object as loose row 59 for entry 209 (`ItemCheck()`
  has no `Item` parameter), and native `ItemCheck` uses row 59 as `item`; CALLs given that row resolve it to the
  original object (`ItemAtRow`), entry wrappers re-map it to its inventory slot while it is still there. Without the
  row (the Rust tests) it falls back to the held inventory row.
- **Unit 21 `AUTO_CACHE`** (the `Vector3[11, 11]` of `PlaceThing_Tiles_GetAutoAccessoryCache`, a process-wide
  `Mutex<Vec<(whoAmI, cells)>>`): written before it is read in every call, so nothing crosses calls. A native failure
  of 336 / 337 now discards the player's slot (`trs_player_native_failed(entry, whoAmI)`, called by `RunNative` after
  the other restores), and a snapshot taken without `autoPaint` / `autoActuator` removes the slot (pristine's null
  array). Threading: one global mutex keyed by `whoAmI`; it assumes a given player is updated by one thread at a time
  (true for the server's player loop; a parallel player update would need it in per-call state).
- **CALL 147** (`ItemCheck_CutTiles`) takes `cutExtraTiles` in i6 (0 when the caller builds no seventh int, the
  pristine default). Unit 24's private service 224115 (the same call with `true`) is gone; u24 uses CALL 147 with i6 = 1.
- **CALL 146** `KillMe`: the comment now says the damage is a double in ints 4 / 5 (low / high bits), as the host reads it.
- **`PickSentryLandingSpot`**: unit 18 had an inline copy; it now calls unit 17's `pick_sentry_landing_spot` (signature
  `(record, input, item type)`), and the `dead_code` allow is gone.

### Errors after a side effect (the managed rerun repeats it)

A native error restores the record, statics, item rows and `Main.rand`, then runs the managed body; commands already
executed (TILE_OP, NET_SEND, spawns, services, CALLs) are not undone, so the rerun repeats them. Where an item entry can
still error after its first command:
- **Grid reads (`PLAYER_ERR_GRID`)**: a null `Main.tile` cell where pristine dereferences it, or an index outside the
  array (pristine throws `IndexOutOfRange` there too, so the rerun ends in the same exception after repeating the
  side effects). Units 14 (gate checks), 17-19 (shoot segments: `CanHit*`, `SolidTile*`, golf tee), 20 (mining,
  `tile()` / `wall_house`), 21 (placement), 22 (`PLAYER_ERR_GRID` by design), 23 (buckets, wires, critter release). Not
  reachable on a loaded server world: the native grid is `Main.tile`'s full size and has no null cells after load (the
  units read null as pristine would where pristine tests for null). A client with unloaded sections could reach them.
- **Iteration guards** (`PLAYER_ERR_BAD_STATE`): u17 `GetFarthestSpawnPositionOnLine` (4,000,000 steps), u18 segment
  3014 (1,000,000), u19 item 65 and the 6155 / tail `CanHitLine` walks (100,000 each). Each fires only where pristine's
  loop would never end (a zero step along an open line); the managed rerun then hangs as pristine does. u22's
  `STEP_GUARD` (4,096 phase steps per advance, no command inside) is a bug guard only.
- **The pump's `MaxSteps` (4,096 commands per pump)**: no item entry comes near it in the census (the largest is
  `FreeUpPetsAndMinions` / the mine cap at one command per projectile, at most 1,000).
- **Projectile index 1000**: `Projectile.NewProjectile` returns 1000 when `Owner != Main.myPlayer` in multiplayer;
  pristine then writes the dummy `Main.projectile[1000]`, while the rows stop at 999 (`ctx.projectile(1000)` is
  `PLAYER_ERR_TABLE`). Owner-only code spawns with `owner = whoAmI == Main.myPlayer`, so it is not reachable on a server
  (or in the census); recorded for the client play test.
- **Unhandled service ids**: unit services return unhandled (a native failure) on a null projectile / item argument
  (e.g. 218000..218009 `Unit18Projectile == null`). The indices come from the rows or SPAWN answers, so only the
  index-1000 case above reaches them.
None of these fired: every census arm has failures=0.

### Constant sets, tables and statics written out natively (check against pristine's tables in the parity pass)

- u14: `AmmoID.Sets.IsArrow` {40, 1836}, `IsBullet` {97, 1783}, `IsSpecialist` (10 ids), the
  `SpecificLauncherAmmoProjectileMatches` table (5 launchers x 12 ammo); `DebugOptions.ManaV2 = true`,
  `ManaPotionDelay = false` (initializers, never assigned).
- u15: `Main.OffsetsPlayerOnhand` / `OffsetsPlayerHeadgear` (Main.cs 506-552), `MountID.Sets.DontHoldItems` {55, 56, 61}.
- u13: the Red Potion buff lists (18 / 11 buffs, pristine literals).
- u16, u20: `DebugOptions.NoDamageVar = false` (`Main.DamageVar` ported); u17: `DebugOptions.noLimits = false`.
- u18: the 12 proximity-mine types of `DestroyOldestProximityMinesOverMinesCap` (pristine's literal switch).
- u19: `ProjectileID.Sets.IsAGolfBall` {721, 739..=752}, `FinalFractalHelper._fractalProfiles.Keys` (21 ids in
  insertion order), the gem staff list (7 projectiles).
- u23: the wire cutter's kill order and net numbers; the wire tool table (item -> wire op, net number).

### Order changes on pure reads, skipped calls, other approximations

- u15: the facts, `HandPosition`, the petting arm, the flare gun's `RotateRelativePoint` and the campfire test are
  asked first, then the native pass, then the queued presentation (arm composites, dust, gore, marshmallow) in
  pristine order; valid because none of those reads state the pass writes and the pass's `Main.rand` draws precede its
  queued presentation's. `GetItemDrawFrame` stays managed (no caller in the unit); `GetBackHandPosition` not ported (no
  caller). **Float risk**: `ToRotationVector2`, `RotatedBy`, the `cos`/`sin`/`powf`/`sqrt` in the use styles go through
  Rust's f64 libm (`(x as f64).cos() as f32`); .NET's `Math.Cos/Sin/Pow` on the same double may differ by 1 ulp in rare
  inputs, which can flip the f32 rounding. Compare `itemLocation` / `itemRotation` bit for bit in the parity pass.
- u16: the candidate scans (`active && immune[whoAmI] == 0`, the PvP filter, `active && catchItem > 0`) are one
  service each, taken before the loop; exact because the pristine loops only change state that ends them (attackCD)
  or the entity just visited. `ProcessHitAgainstNPC` and `TakeDamageFromJellyfish` are CALLed (not inlined) so the
  managed `netOffset` shift around them stays.
- u13: input and UI statics are one query service evaluating only the bits asked for (pristine's short-circuits);
  `_channelShotCache` through services 213113 / 213114. Pure own entries are inlined (`ApplyReuseDelay`,
  `TryAllowingItemReuse`, `TryTogglingShield`, `StartChanneling`).
- u18: `ProjectileID.Sets.MinionTargetingFeature` is asked only when the other tests pass (pure lookup).
- u21: the zones are asked only when a torch / campfire style can change; `StaffOfRegrowthCheck` is dead code in
  pristine (not ported); the per-type tile tables are one service for up to seven types.
- u22: tile-type facts are fetched lazily by re-running a pure stage after the facts arrive (stages change nothing
  until they complete).
- u23: `CanShowWireStuffHere`, `GetFishingConditions`, `Fishing_GetPowerMultiplier`, `Fishing_GetBestFishingPole`
  stay managed (no caller in the family).
- **Inlined entries** (the live census counts them lower than the managed arm; same hash): 213 TryAllowingItemReuse,
  214 ApplyReuseDelay, 220 StartChannelingItem, 226 CheckMana, 233 HasAmmo, 236 SummonItemCheck, 265
  CanHitNPCWithMeleeHit, 325 IsTargetTileInItemRange, 332 ClearMiningCacheAt, 370 CanDoWireStuffHere run inside their
  native callers (0 native calls; the managed arm reaches them 1..2,334 times), like 98 / 180 in ABI 32.
- **Still managed through a service, TILE_OP or CALL** (tile-grid code to port with the tile-grid module, decision 1):
  `WorldGen.KillTile` / `SquareTileFrame` / `SendTileSquare` (TILE_OP), `PlaceTile`, `ReplaceTile`, `SlopeTile`,
  `PoundTile`, `KillWall`, `PlaceWall`, `ReplaceWall`, paint and coating, `PlaceActuator`, the wire and actuator ops and
  `Wiring.Actuate` / `PokeLogicGate`, the bucket liquid writes and `Liquid.AddWater` / `sendWater`, `TileObject.CanPlace`
  / `Place`, `Chest.Lock`, the Xmas tree ops, `ShootFromCannon`, `ItemCheck_CutTiles` (CALL 147), `hitTile` /
  `hitReplace` buffers, `Minecart.FrameTrack` (units 20-23's tables).

### Census with every unit native (2026-11-28, `reports/player-abi33/units/`)

- `base/`: default and `PLAYER_LIVE=1` (600 ticks) both `54776527fc73ef34` = `mybase` (live: native=22,314,
  failures=0); `live/`: `NPC_LIVE=1`, `RUST_LIVE=1` both `mybase`.
- `census1/`..`census4/` (4,200 ticks, pairs run together): every arm 0 exceptions, 0 MISMATCH, failures=0, 34/34
  phases with the same `seen=` flags in all eight arms; the live arm native=193,625 managed=0 in all four (identical
  per-entry counts). Without the `rng=` column, one arm of each pair is `4a8af3ccffd582cb` (= scaffold `final1/`):
  census1 the live arm (the managed arm diverged), census2-4 the managed arm. Each divergence starts as a +3 / +4
  `Main.rand` offset in the `rng=` column in one arm (ticks 2518, 1575 (the dash/water phases: no item use), 3577,
  3460), in either arm, with the state hash still equal, and the state differs only at the next draw-dependent event
  (NPC loot at tick 3720 in census3/4, ticks 3100 / 1600 in census1/2). Other `rng=` windows open and close again with
  no state change (census4 2757-2857, the managed arm ahead). That is the known harness flake's signature; the live
  arm of census1 reproduces the managed reference bit for bit over 4,200 ticks, and the native code has no source of
  run-to-run variation (no hash maps, clocks or threads; buffers fully written). The live arms flaked 3 times in 4
  here (the managed arm 1 in 4): finding the flake before the parity pass matters more now.

## Managed oracle determinism (2026-11-28): supersedes the "rng flake" framing

With the native path off and the census off, two managed arms of build `cfe8540b98c6` are identical at 600 and 2,000 ticks
(rng kept), and reproduce `oracle/mybase.txt` at 600. They diverge by 8,000 ticks. The first difference is in the draw
count (`rng`) at tick 2304, with every state column identical at that tick. The state diverges later.

So the oracle is a reproducible baseline up to some length and stops being one beyond it. That is the mechanism, and it is
not in the census: census-on and census-off both diverge. Long-run hash matches recorded earlier, including ABI 33's
`4a8af3cc` and ABI 34's census pair, were single matches where the managed arms disagree with each other, so they are one
draw from a distribution and do not establish reproducible agreement. The projectile and NPC 600-tick arms are unaffected.

Not yet named: which managed code path draws `Main.rand` one way on one run and differently on another, with no state change
at that tick. The next step would be to find the cosmetic or time-dependent draw that runs without changing state.

**Boundary (census off, two managed arms per length).** 600 ticks: identical, both equal `mybase`. 2,000: identical (one
pair). 4,000: diverge (draw count at tick 2675, state at tick 3100 by an item count). 8,000: diverge (draw count at tick 2304,
state at tick 6500). Onset varies between pairs. 600 ticks is the admissible length for evidence; longer runs need several
pairs before they establish agreement.
