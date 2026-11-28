# Player module: validation notes

Approximations, assumptions and open points to revisit in the parity pass (plan 58). Port now, validate later: none of
these blocks a row; each says what to check.

## Foundation (ABI 32, N32-001..003)

- **What the record leaves out.** The generated record has the 1,002 plain public/internal fields. It leaves out 99
  declarations (`tools/gen-player-record.py -v` lists them):
  - reference-typed objects (Item, Mount, the sitting/sleeping/petting/eye helpers, TagEffectStack, ...);
  - strings, DateTime, Color, frames, nullable vectors, presentation arrays.
  - The 44 private fields are also out, among them simulation state: `_quickGrappleCooldown`,
    `_timeSinceLastImmuneGet`, `_immuneStrikes`, `rapidAttackBonus`, `shimmerImmune`, `_wasInShimmerZone`,
    `luckyTorchCounter`, `nearbyTorches`, `torchFunTimer`, `torchGodCooldown`, `_unbreakableWallScanCooldown`,
    `cannonCooldown`, `makeStrongBee`, `dontConsumeWand`, the `_spawn*` flags.

  A unit that writes one of these needs a service. If several units need one, add it to the record through the
  generator (a reflection-free option is a rewriter mode that makes those fields internal).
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
