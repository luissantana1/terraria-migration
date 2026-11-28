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
