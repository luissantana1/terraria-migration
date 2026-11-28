# Player unit port (ABI 34, buffs / equipment / regen): shared brief

Units 25..36 of the player module (plan 58, ABI 34): buffs A/B/C, buff ops, ResetEffects, equips, armor, equip functions
A/B, set bonuses, luck and regen. Policy: port first, smoke checks only (memory: "port now, validate later"). Parity is
not the gate for this ABI. Aim for the same arithmetic and the same order of random draws anyway, so a later parity
pass is cheap.

Everything in `plans/player-unit-brief.md` (ABI 32) and `plans/player-itemcheck-brief.md` (ABI 33) applies: state, CALL,
services, presentation ids, draw rules, semantics to keep, admitting, tests. This brief adds only what is new here.

## Status (2026-11-28)

Admission is **per entry**, not per unit. `ADMITTED` is false in all twelve units; each unit's `admits(entry)` lists the
entries it has ported, and the dispatch arm for an admitted entry calls the ported function.

| Unit | State | Admitted entries |
|---|---|---|
| u28_buff_ops | partly ported | 9: AddBuff, DelBuff, ClearBuff, FindBuffIndex, CountBuffs, UpdateProjectileCaches, ResetProjectileCaches, UpdateImmunity, AdjustRemainingPotionSickness |
| u29_reset | partly ported | 1: UpdatePermanentBoosters |
| u30_equips | partly ported | 1: IsItemSlotUnlockedAndUsable |
| u34_sets | partly ported | 4: UpdateSnakeBand, UpdateAmmoCycler, UpdateSentryBackpack, CapAttackSpeeds |
| u35_luck | partly ported | 5: RollLuck, RollBadLuck, RollOnlyBadLuck, RollBadLuckExtreme, RollOnlyBadLuckExtreme |
| u36_regen | partly ported | 1: ApplyManaRegenerationDelay |
| u25, u26, u27, u31, u32, u33 | stubs | none; every arm returns `PLAYER_ERR_NOT_ADMITTED` |

Twenty-one entries are admitted across the six partly ported units. The dispatch arms for them number more than that
because a few arms are continuation plumbing inside ported functions, not entry arms.

## What the census establishes, and what it does not

`PLAYER_CENSUS=1 PLAYER_LIVE=1`, 7,000 ticks, all 40 phases (build `fd6726d7c8a7`, `reports/run-server-547716.log`):

- **13 of the 21 admitted entries are called natively** and the bridge records no failure for them: AddBuff (118),
  DelBuff (1), ClearBuff (6968), FindBuffIndex (6943), UpdateProjectileCaches (6999), ResetProjectileCaches (6999),
  UpdateImmunity (6968), AdjustRemainingPotionSickness (2), UpdatePermanentBoosters (6968), IsItemSlotUnlockedAndUsable
  (338104), CapAttackSpeeds (6968), RollLuck (2539), ApplyManaRegenerationDelay (125).
- **8 of the 21 have zero native calls** and are untested, not verified:
  - CountBuffs: no census phase reaches it. Its managed caller is not traced.
  - UpdateSnakeBand, UpdateAmmoCycler, UpdateSentryBackpack: the census has no item for any of them.
  - RollBadLuck, RollOnlyBadLuck, RollBadLuckExtreme, RollOnlyBadLuckExtreme: they need negative luck. The census only sets
    positive luck (Lucky Horseshoe).
- **What "no failure" means here:** the `failures` counter is what the bridge records. It is not a comparison against the
  managed result for any value, and the census does not hash per entry. A zero failure count shows the entry ran without a
  recorded native error. It does not show the entry is correct in any branch.
- The live-arm hash and the default arm's `mybase` hash are not part of this check.

## Item table (ABI 34 rows)

The table grows from 61 to 101 rows: armor 61..80 (`GetEffectiveArmor` 0..19, which covers armor, accessories and vanity),
dye 81..90, misc equips 91..95, misc dyes 96..100 (`PLAYER_ITEM_ROW_ARMOR`, `_DYE`, `_MISC_EQUIP`, `_MISC_DYE`). An
entry gets 0, 61 or 101 rows, decided by Rust (`trs_player_item_rows`) and cached per entry. An entry whose table does not
reach an equipped object's row runs managed. The C# side is `PlayerItems.cs` (`EquipAt`, `ItemRowArmor` and the rest).

## Census phases

The ABI 34 phases follow the ABI 33 item phases: armor-sets (fourteen armor sets in turn), accessories-1 and accessories-2,
potions, debuffs and regen, in `csharp/server/PortDiag/PlayerCensus.cs`. Each phase clears its buffs at the end, because
buff timers only run down on the owner.

## Verification done

- `cargo test -p terraria_rs`: 1047 passed, 0 failed (before the scaffolding commit and unchanged by it).
- `build-server` and `build-host`: csc exit=0 errors=0.
- The census arm above.

## Not done

- Units 25, 26, 27, 31, 32 and 33 are stubs and need their unit ports (step 3).
- The eight zero-count entries need a census phase that reaches them (for example a snake band, ammo cycler, sentry
  backpack, or a bad-luck condition), or a reason recorded for leaving them unreached.
- No hash comparison, sweep or mutant control is run for any entry. That is parity work and waits until the user asks.
