# NPC port: notes for the parity pass

Recorded while porting (ABI 28-29, smoke checks only). Nothing here is a crash; each item is a place where the native
AI may differ from pristine, to check when the user asks for parity.

## Shared
- Peer table freshness: the context tables are packed once per tick. Styles that follow a parent (worms, Skeletron and
  Prime arms, Golem, Plantera, Moon Lord, saucer parts, balloons) refresh that row through a service; neighbour loops,
  `CountNPCS`/`AnyNPCs` and NPC targets still read the snapshot and can be one in-tick update stale (styles 3, 11, 26,
  27, 44, 51, 52, 54, 65, 85, 88, 98, 101, 107, 108, 109, 111, 122).
- `Main.player[255]` and `Main.npc[200]` read as pristine's inactive dummies (several kits; styles 25 and 75 fixed in
  ABI 29's smoke). Other out-of-range indices return an error and that call runs managed.
- Out-of-grid or null tiles read as empty where pristine would throw (styles 18, 24, 67, 92, 98, 102, 114, 115, 125,
  and others; style 19 mirrors pristine's try/catch).
- Pure, draw-free statements were sometimes moved before or after a host command (e.g. 31, 39, 41, 52, 57, 61, 74, 76,
  90, 107, 126). The order of random draws is meant to be unchanged.
- Rust `as i32` saturates where C# overflows (NaN/huge values only).

## Per style
- 7: the 148/149 `localAI[0]` draw follows the 124 check/Transform (types are disjoint). Several draw-free statements
  are grouped into one host call.
- 54: `crimsonBoss` is written at the start of the spawn service and at tick end, not at the top of the AI.
- 78: FNA `MathHelper.SmoothStep` was reimplemented from memory; check it, including the endpoint handling.
- 86: the separation service is called when a same-type NPC is within 150 px (pristine radius 50 px).
- 88 and 96: re-roll loops have a 100k-iteration guard (error → managed).
- 101: the cultist's life/type come from the snapshot.
- 107: the door/tile-breaking branch is omitted (its flags are false for every style-107 type); `num17 = 1` and
  `vector2 = null` treated as constants.
- 108: the sprite-direction update is skipped when the velocity is NaN (pristine `Math.Sign` would throw).
- 6: Eater of Worlds link checks evaluate both links where pristine short-circuits.

## Harness
- The smoke runner's startup RNG sweep failed once ("invalid RNG input advanced a native stream", `Oracle.UnifiedRandomSweep`)
  in a 4-arm parallel run; reruns pass. Likely another thread touching the global call counter during the check.
- One default arm (NPC path off) diverged from `mybase` at tick 510 in a 4-arm parallel run (`reports/npc-abi29/smoke3`);
  four reruns match. Looks load-dependent; watch for it.

## ABI 30 (update, strike, death, contact)

- Unit 1: a native failure mid-body falls back to the whole managed `UpdateNPC`, re-running CALLs already made (AI included) for that NPC and tick.
- Unit 3: `BelongsToInvasionOldOnesArmy` and `ConveyorBeltCollision` sets hard-coded; target 255 uses a dummy (Y 0, height 42); native collision does not update the `Collision.up/down/stair/stairFall` statics.
- Unit 4: type 620 reads the target NPC's centre from the per-tick tables (may be a tick stale).
- Unit 5: every active non-town NPC pays a facts service (`activeTime`, slime rain slots, found[134]/[548]) per tick; candidates for input fields.
- Unit 6: `Invariant.Assert` in strike dropped.
- Unit 7: world facts read once at the start of `DoDeathEvents`; WoF brick box skips out-of-world tiles.
- Unit 8: three NPC sets hard-coded; `npcTypeNoAggro` check moved after the geometry; refresh/restore of the peer table per call (cost); `frame.Y` via a service.
- Test `npc::ai_062::tests::far_target_closes_in` depends on test order (fails alone with start error 1).

## ABI 31 (spawning scaffold, one-call update)

- Spawn kit: `Main.tile` reads outside the grid (or a null entry) read as an empty tile where pristine would throw
  (`cell_or_empty`); `FindCattailTop` and `SpawnTileOrAboveHasAnyWallInSet` keep pristine's null checks.
- Spawn kit: `TILE_SOLID` is `Main.tileSolid` at upload; `tileSolid[379]` flips every frame, so the kit's helpers
  use the grid's live `solid` (`cell().solid`) instead.
- Spawn kit: `GetSpawnArea` reads `inventory[selectedItem].type`, `scope`, position and the two height zones from the
  packed player; `CheckNotSpawningOnScreen` reads every player from the per-tick player table (positions are not
  refreshed within the spawn call; players do not move during it).
- Spawn pump: player facts include `isNearFairy()`, `isNearNPC(398, ..)`, `GetEffectiveArmor` and the journey slider,
  evaluated eagerly at every repack (pristine evaluates them only on the paths that read them). Assumed pure.
- One-call update: inactive slots get only `whoAmI = k` (the per-NPC path packed and re-applied their whole record).
  Hash-neutral in every smoke arm so far.
