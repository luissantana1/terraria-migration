//! ABI 33 unit 14 `gate`. **Ported**: every entry (admitted).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_TRY_START_USE` (224): `ItemCheck_TryStartUse(Item sItem, bool ignoreCursed = false) -> bool`
//! * `PLAYER_ENTRY_CAN_USE` (225): `ItemCheck_CanUse(Item sItem, bool ignoreCursed = false) -> bool`
//! * `PLAYER_ENTRY_CHECK_MANA` (226): `CheckMana(int amount, bool pay = false, bool blockQuickMana = false) -> bool`
//! * `PLAYER_ENTRY_APPLY_MANA_REGEN_DELAY` (227): `ItemCheck_ApplyManaRegenDelay(Item sItem)`
//! * `PLAYER_ENTRY_APPLY_POTION_DELAY` (228): `ApplyPotionDelay(Item sItem)`
//! * `PLAYER_ENTRY_APPLY_LIFE_AND_OR_MANA` (229): `ApplyLifeAndOrMana(Item item)`
//! * `PLAYER_ENTRY_GET_WEAPON_KNOCKBACK` (230): `GetWeaponKnockback(Item sItem, float KnockBack) -> float`
//! * `PLAYER_ENTRY_GET_WEAPON_CRIT` (231): `GetWeaponCrit(Item sItem) -> int`
//! * `PLAYER_ENTRY_GET_WEAPON_DAMAGE` (232): `GetWeaponDamage(Item sItem) -> int`
//! * `PLAYER_ENTRY_HAS_AMMO` (233): `HasAmmo(Item sItem, bool canUse) -> bool`
//! * `PLAYER_ENTRY_PICK_AMMO` (234): `PickAmmo(Item sItem, ref int projToShoot, ref float speed, ref bool canShoot, ref int Damage, ref float KnockBack, out int usedAmmoItemId, bool dontConsume = false)`
//! * `PLAYER_ENTRY_PAY_DD2_CRYSTALS_BEFORE_USE` (235): `PayDD2CrystalsBeforeUse(Item item)`
//! * `PLAYER_ENTRY_SUMMON_ITEM_CHECK` (236): `SummonItemCheck(Item item) -> bool`
//! * `PLAYER_ENTRY_TRY_APPLY_MANA_HEAT` (237): `TryApplyManaHeat(float power, float time)`
//! * `PLAYER_ENTRY_GET_SLOW_MAGIC_USE_TIME` (238): `GetSlowMagicUseTime(int originalTime) -> int`
//!
//! Source (pristine Player.cs, ~1257 lines): WouldSpotOverlapWithSentry 53712-53742 (static; only CheckCanUse_Inner calls it), ItemCheck_CanUse 52741-52744, ItemCheck_TryStartUse 52746-52765, ItemCheck_CheckCanUse_Inner 52767-53047, ItemCheck_CheckCanUse_KillDirtBlock 53059-53079, ItemCheck_CheckUsabilityOfProjectiles 53081-53092, ItemCheck_IsValidDirtRodTarget 53254-53273, CheckManaPredictWithoutUse 53275-53300, CheckMana 53302-53343, DoRunOutOfManaEffect 53345-53348, ItemCheck_CheckCanUse_CanPayMana 53350-53362, ItemCheck_ActuallyPayMana 53364-53381, GetItemManaUsageDetails 53383-53389, ItemCheck_PayMana_ShouldPayManaAfterCheck 53391-53403, ItemCheck_PayMana_GetManaCostToPay 53405-53413, ItemCheck_PayMana_ShouldSkipManaUse 53415-53434, ItemCheck_ApplyManaRegenDelay 51286-51292, ApplyPotionDelay 52573-52608, ApplyLifeAndOrMana 52610-52677, UndoSlowMagicUse 52679-52691, ApplyManaPotionManaHeat 52693-52729, TryApplyManaHeat 52731-52739, GetSlowMagicUseTime 47511-47518, GetSlowMagicUseRate 47520-47528, GetSlowMagicScalar 47530-47537, GetSlowMagicMultiplier 47539-47542, SummonItemCheck 42572-42584, HasUnityPotion 42710-42730, TakeUnityPotion 42732-42762, UnityTeleport 42764-42775, PayDD2CrystalsBeforeUse 42777-42784, CheckDD2CrystalPaymentLock 42786-42794, GetRequiredDD2CrystalsToUse 42796-42819, GetWeaponKnockback 54075-54098, GetWeaponCrit 54100-54115, GetWeaponDamageMultiplier 54117-54148, GetWeaponDamage 54150-54158, HasAmmo 54160-54175, PickAmmo 54187-54415, PickAmmo_TryFindingSpecificMatches 54177-54185, PickAmmo_IterateRange 54417-54457, PickAmmo_PickAmmoItem 54459-54481.
//!
//! Ids: presentation and service `player_unit_id(14, 0..=999)` = 214000..=214999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit14Gate.cs` (`PresentationUnit14` / `ServiceUnit14`).
//!
//! # Phases
//!
//! * 224 / 225 (`TryStartUse` / `CanUse`, one machine; 225 finishes after the inner check):
//!   0 start: SERVICE [`S_GATE_FACTS`]; 1 facts (pending inventory actions), CALL entry 333
//!   (`GetTargetTileWithReverseGravity`); 2 the checks up to the DD2 lock, `CountItem(3822, n)` when DD2 is ongoing
//!   (native since ABI 39, was CALL 528, which was phase 3); the turret checks then CALL entry 274
//!   `FindSentryRestingSpot` (phase 4); 4 SERVICE [`S_WOULD_SPOT_OVERLAP_WITH_SENTRY`];
//!   5 the second turret check (CALL entry 274 again); 6 its solid-tile test; then the rest of `CheckCanUse_Inner`,
//!   SERVICE [`S_CAN_KILL_TILE`] for the dirt rod; 7 its answer, SERVICE [`S_CAN_MOUNT`]; 8 its answer and the ammo.
//!   224 only: 20 is the continuation after `QuickMana` (ActuallyPayMana; the quick machine below, return kind
//!   [`QM_RET_ITEM_USE`]); 21 KillDirtBlock after CALL entry 333; 22 after TILE_OP KillTile; 23 after its
//!   NET_SEND 17; 24 after CALL entry 371 `ItemCheck_PullFishingBobbers`.
//!   scratch: 0 row, 1 ignoreCursed, 2 flag, 3/4 screen target tile, 5 facts, 6 DD2 crystals / mana amount, 7 pay.
//! * 226 `CheckMana`: 0 start; a short mana goes to the quick machine ([`QM_RET_CHECK_MANA`]). scratch: 6 amount after
//!   the mana cost, 7 pay.
//! * `QuickMana` (pristine 5590), native since ABI 39 part 6a, phases 300..=310 of the calling entry (224 or 226;
//!   `extra[0]` return kind, `extra[1]` the inventory row). Its inventory branch is native (the selection, the
//!   nested entries 224 / 228 / 229, CALL 169 for the dismount, the sound presentation, CALL 538 and the consumption).
//!   The void-bag branch (no inventory hit): `useVoidBag()` is native (plan 70 8d2e B7, the inventory rows; CALL 554
//!   retired); no void bag, or no candidate in bank4 (read from the store, flushed before the walk), ends the call
//!   natively. Only a bank4 candidate (or a bank the store has no entry for) falls back to the managed CALL 552: the
//!   candidate would need the item pipeline on a bank row, and the item table has no free row for it.
//! * 228 `ApplyPotionDelay`: 0; 1 after CALL 93 `AddBuff(21, ..)`; 2 after CALL 531 `TryToResetHungerToNeutral`.
//! * 229 `ApplyLifeAndOrMana`: 0; 1 after CALL 551 `SetImmuneTimeForAllTypes`; 2 after CALL 526 `HealEffect`; 3 after
//!   CALL 93 `AddBuff(94, manaSickTime)`; 4 after CALL 527 `ManaEffect`. scratch: 0 heal life, 1 heal mana.
//! * 234 `PickAmmo`: 0 SERVICE [`S_AMMO_CYCLING_MODE`]; 1 the pick; 2 after CALL 152 `TurnToAir` of the used-up ammo.
//! * 235 `PayDD2CrystalsBeforeUse`: CALL 532 `ConsumeItem(3822, true, false)` per crystal (scratch 0 k, 1 count).
//! * 237 `TryApplyManaHeat`: CALL 93 `AddBuff(396, ..)`.
//!
//! `DebugOptions.ManaV2` is `true` in pristine (never assigned elsewhere) and `DebugOptions.ManaPotionDelay` `false`:
//! both are constants here ([`MANA_V2`], [`MANA_POTION_DELAY`]).

use super::*;
use crate::item::inventory::{consume_item, count_item, SEARCH_SLOTS};
use crate::item::player_items::{quick_mana_item, ItemSlot};
use super::u13_use::{query, Q_PENDING_INV};
use crate::item::world_native::NativeDefaults;
use crate::chest_store::{bank_len, bank_row, BANK_VOID};

/// `ItemID` of the void bag (`Player.useVoidBag()`, pristine Player.cs 23354, `type == 4131`).
const ITEM_VOID_BAG: i32 = 4131;

/// `ItemID.DD2EnergyCrystal` (the crystal the DD2 summons and turrets cost).
const ITEM_DD2_ENERGY_CRYSTAL: i32 = 3822;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_APPLY_MANA_REGEN_DELAY | PLAYER_ENTRY_GET_WEAPON_KNOCKBACK | PLAYER_ENTRY_GET_WEAPON_CRIT | PLAYER_ENTRY_HAS_AMMO | PLAYER_ENTRY_GET_SLOW_MAGIC_USE_TIME)
}

// ---------------------------------------------------------------------------------------------------------------------
// Ids (214000..=214999).

/// SERVICE: the managed facts `ItemCheck_CheckCanUse_Inner` reads for item row i1 (all side-effect free); `ints[0]` =
/// [`GATE_FACT_*`] bits.
pub const S_GATE_FACTS: i32 = player_unit_id(14, 100);
/// SERVICE: `Player.WouldSpotOverlapWithSentry(i1 worldX, i2 worldY, i3 lightningAura)` -> bool (the projectile rows
/// carry no `sentry` flag).
pub const S_WOULD_SPOT_OVERLAP_WITH_SENTRY: i32 = player_unit_id(14, 101);
/// SERVICE: `WorldGen.CanKillTile(i1, i2)` -> bool (tile-grid rule not native yet).
pub const S_CAN_KILL_TILE: i32 = player_unit_id(14, 102);
/// SERVICE: `(int)ammoCyclingMode` -> int_value (an enum field: not in the record).
pub const S_AMMO_CYCLING_MODE: i32 = player_unit_id(14, 103);
/// SERVICE: `mount.CanMount(i1, this)` -> bool (its `Collision.WetCollision` writes statics, so it runs where pristine
/// evaluates it, not in the fact bundle).
pub const S_CAN_MOUNT: i32 = player_unit_id(14, 104);

/// PRESENTATION: `SoundEngine.PlaySound(item(i1).UseSound, position)` (QuickMana; position, not Center).
pub const P_QUICK_MANA_SOUND: i32 = player_unit_id(14, 1);

pub const GATE_FACT_PENDING_INVENTORY_ACTIONS: i32 = 1 << 0; // whoAmI == myPlayer && Main.LocalPlayerHasPendingInventoryActions()
pub const GATE_FACT_WIRE_TOOL_MODE: i32 = 1 << 1; // WiresUI.Settings.ToolMode & (Red|Green|Blue|Yellow|Actuator) != 0
pub const GATE_FACT_DD2_TURRET: i32 = 1 << 2; // shoot > -1 && ProjectileID.Sets.IsADD2Turret[shoot]
pub const GATE_FACT_CAN_RELEASE_NPCS: i32 = 1 << 3; // NPC.CanReleaseNPCs(whoAmI) (makeNPC > 0 only)
pub const GATE_FACT_COLLECTORS_EDITION: i32 = 1 << 4; // Main.runningCollectorsEdition
pub const GATE_FACT_DISMOUNT_ON_ITEM_USE: i32 = 1 << 5; // mount.Active && mount.DismountOnItemUse && mount.CanDismount(this)
pub const GATE_FACT_PHASEBLADE: i32 = 1 << 6; // ProjectileID.Sets.IsAPhaseblade[shoot]
pub const GATE_FACT_TURRET_FEATURE: i32 = 1 << 7; // shoot > 0 && ProjectileID.Sets.TurretFeature[shoot]
pub const GATE_FACT_MINION_TARGETING_FEATURE: i32 = 1 << 8; // shoot > 0 && ProjectileID.Sets.MinionTargetingFeature[shoot]
pub const GATE_FACT_HOLDING_CLUB: i32 = 1 << 9; // GolfHelper.IsPlayerHoldingClub(this)
pub const GATE_FACT_ZONE_CORRUPT: i32 = 1 << 10;
pub const GATE_FACT_ZONE_JUNGLE: i32 = 1 << 11;
pub const GATE_FACT_ZONE_SNOW: i32 = 1 << 12;
pub const GATE_FACT_DOWNED_GOLEM: i32 = 1 << 13; // NPC.downedGolemBoss
pub const GATE_FACT_ANY_DANGER: i32 = 1 << 14; // NPC.AnyDanger() (type 3601 only)
pub const GATE_FACT_NEAR_CULTISTS: i32 = 1 << 15; // NPC.AnyoneNearCultists() (type 3601 only)
pub const GATE_FACT_MOUNT_DISMOUNTS_ON_ITEM_USE: i32 = 1 << 16; // mount.Active && Mount.DismountsOnItemUse(mount.Type), native

/// `Mount.DismountsOnItemUse(type)` (pristine 6646): `mounts[t].dismountsOnItemUse`, set in the mount table only for
/// mounts 55, 56 and 61 (pristine Mount.cs 2376, 2434, 2498; every other block leaves it false).
pub fn mount_dismounts_on_item_use(mount_type: i32) -> bool {
    matches!(mount_type, 55 | 56 | 61)
}

/// [`GATE_FACT_MOUNT_DISMOUNTS_ON_ITEM_USE`] from the entry's mount snapshot (`mount.Active && DismountsOnItemUse`).
fn mount_dismounts_fact(facts: &PlayerFacts) -> i32 {
    if facts.mount_active() && mount_dismounts_on_item_use(facts.mount_type) {
        GATE_FACT_MOUNT_DISMOUNTS_ON_ITEM_USE
    } else {
        0
    }
}

/// `DebugOptions.ManaV2` (pristine initializer `true`, never assigned).
pub const MANA_V2: bool = true;
/// `DebugOptions.ManaPotionDelay` (pristine initializer `false`, never assigned).
pub const MANA_POTION_DELAY: bool = false;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    if state.phase >= QM_BASE && matches!(state.args.kind as i32, PLAYER_ENTRY_TRY_START_USE | PLAYER_ENTRY_CHECK_MANA) {
        return quick_mana_step(state, host, ctx);
    }
    match state.args.kind as i32 {
        PLAYER_ENTRY_TRY_START_USE | PLAYER_ENTRY_CAN_USE => gate(state, host, ctx),
        PLAYER_ENTRY_CHECK_MANA => check_mana_entry(state, host, ctx),
        PLAYER_ENTRY_APPLY_MANA_REGEN_DELAY => apply_mana_regen_delay(state, host, ctx),
        PLAYER_ENTRY_APPLY_POTION_DELAY => apply_potion_delay(state, host, ctx, rng),
        PLAYER_ENTRY_APPLY_LIFE_AND_OR_MANA => apply_life_and_or_mana(state, host, ctx, rng),
        PLAYER_ENTRY_GET_WEAPON_KNOCKBACK => get_weapon_knockback(state, ctx),
        PLAYER_ENTRY_GET_WEAPON_CRIT => get_weapon_crit(state, ctx),
        PLAYER_ENTRY_GET_WEAPON_DAMAGE => get_weapon_damage(state, ctx),
        PLAYER_ENTRY_HAS_AMMO => has_ammo(state, ctx),
        PLAYER_ENTRY_PICK_AMMO => pick_ammo(state, host, ctx, rng),
        PLAYER_ENTRY_PAY_DD2_CRYSTALS_BEFORE_USE => pay_dd2_crystals(state, host, ctx),
        PLAYER_ENTRY_SUMMON_ITEM_CHECK => summon_item_check_entry(state, ctx),
        PLAYER_ENTRY_TRY_APPLY_MANA_HEAT => try_apply_mana_heat(state, host),
        PLAYER_ENTRY_GET_SLOW_MAGIC_USE_TIME => get_slow_magic_use_time(state),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Small helpers.

fn my_player(state: &PlayerState, ctx: &PlayerContext) -> bool {
    state.record.who_am_i == ctx.input.my_player
}

pub(super) fn item_rec(ctx: &PlayerContext, row: i32) -> Result<ItemRecord, i32> {
    ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)
}

fn add_buff(t: i32, time: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_ADD_BUFF).int(t).int(time).int(0).build()
}

/// `Main.tile[x, y]`: (active, type) on the native grid.
fn tile_active_type(x: i32, y: i32) -> Result<(bool, u16), i32> {
    crate::tile_grid::projectile_tile_active_type(x, y).map_err(|_| PLAYER_ERR_GRID)
}

/// `ItemCheck_IsValidDirtRodTarget(Main.tile[x, y])` (pristine 53254).
fn is_valid_dirt_rod_target(x: i32, y: i32) -> Result<bool, i32> {
    let (active, t) = tile_active_type(x, y)?;
    Ok(active && matches!(t, 0 | 2 | 23 | 109 | 199 | 477 | 492))
}

/// `AmmoID.Sets.IsArrow` / `IsBullet` / `IsSpecialist` (content_sets; the managed arrays run to `ItemID.Count`, the
/// registry's: past it pristine throws).
fn ammo_set(set: &crate::content_sets::IdSet, t: i32) -> Result<bool, i32> {
    let count = crate::item::registry::item_count().map_err(|_| PLAYER_ERR_TABLE)?;
    if !(0..count).contains(&t) {
        return Err(PLAYER_ERR_TABLE); // IndexOutOfRange in C#: the managed body throws the same way
    }
    Ok(set.get(t) != 0)
}
use crate::content_sets::ammo::{IS_ARROW as AMMO_IS_ARROW, IS_BULLET as AMMO_IS_BULLET, IS_SPECIALIST as AMMO_IS_SPECIALIST};
const AMMO_ROCKET: i32 = 771;
const AMMO_SOLUTION: i32 = 780;
const AMMO_ARROW: i32 = 40;
const AMMO_STAKE: i32 = 1836;
const AMMO_COIN: i32 = 71;

/// `PickAmmo_TryFindingSpecificMatches(launcher, ammo, out picked)` (pristine 54177).
fn specific_launcher_match(launcher: i32, ammo: i32) -> Option<i32> {
    // `AmmoID.Sets.SpecificLauncherAmmoProjectileMatches` (content_sets, platform step 0b).
    crate::content_sets::ammo::specific_launcher_projectile(launcher, ammo)
}

// ---------------------------------------------------------------------------------------------------------------------
// Mana.

/// `ItemCheck_PayMana_ShouldPayManaAfterCheck` (pristine 53391).
fn should_pay_mana_after_check(s: &ItemRecord) -> bool {
    s.type_ == 2795 || s.type_ == 3006
}

/// `ItemCheck_PayMana_GetManaCostToPay` (pristine 53405).
fn mana_cost_to_pay(s: &ItemRecord, alt_fire: bool) -> i32 {
    let mut num = s.mana;
    if s.type_ == 3852 && alt_fire {
        num = num.wrapping_mul(2);
    }
    num
}

/// `ItemCheck_PayMana_ShouldSkipManaUse` (pristine 53415); `facts` = [`GATE_FACT_*`] of the item.
fn should_skip_mana_use(r: &PlayerRecord, s: &ItemRecord, alt_fire: bool, facts: i32) -> bool {
    if s.type_ == 3269 {
        return true;
    }
    if r.space_gun != 0 && matches!(s.type_, 127 | 4347 | 4348 | 514) {
        return true;
    }
    if s.shoot > 0 && facts & GATE_FACT_TURRET_FEATURE != 0 && alt_fire {
        return true;
    }
    s.shoot > 0 && facts & GATE_FACT_MINION_TARGETING_FEATURE != 0 && alt_fire
}

/// `GetItemManaUsageDetails` (pristine 53383): (skipUsageCheck, rawAmountToPay, freeUsage).
fn mana_usage_details(r: &PlayerRecord, s: &ItemRecord, facts: i32) -> (bool, i32, bool) {
    let alt = r.alt_function_use == 2;
    (should_skip_mana_use(r, s, alt, facts), mana_cost_to_pay(s, alt), should_pay_mana_after_check(s))
}

/// `CheckManaPredictWithoutUse(amount, allowQuickMana = true)` (pristine 53275). Without ManaV2 it would need
/// `QuickMana_GetItemToUse()`; ManaV2 is always on, so that branch is a bad state (managed fallback).
fn check_mana_predict_without_use(r: &PlayerRecord, amount: i32) -> Result<bool, i32> {
    let num = (amount as f32 * r.mana_cost) as i32;
    if r.stat_mana >= num {
        return Ok(true);
    }
    if MANA_V2 {
        return Ok(true);
    }
    Err(PLAYER_ERR_BAD_STATE)
}

/// `ItemCheck_CheckCanUse_CanPayMana` (pristine 53350).
fn can_pay_mana(r: &PlayerRecord, s: &ItemRecord, can_use: bool, facts: i32) -> Result<bool, i32> {
    let (skip, raw, _) = mana_usage_details(r, s, facts);
    if skip {
        return Ok(can_use);
    }
    if !check_mana_predict_without_use(r, raw)? {
        return Ok(false);
    }
    Ok(can_use)
}

/// The first half of `CheckMana` (pristine 53302): `Ok(result)`, or `Err(num)` when `QuickMana()` must run first.
fn check_mana_start(r: &mut PlayerRecord, amount: i32, pay: bool, block_quick_mana: bool) -> Result<bool, i32> {
    r.slow_magic_use = 0;
    let num = (amount as f32 * r.mana_cost) as i32;
    if r.stat_mana >= num {
        if pay {
            r.stat_mana -= num;
        }
        return Ok(true);
    }
    if r.mana_flower != 0 && !block_quick_mana {
        return Err(num);
    }
    if MANA_V2 {
        r.stat_mana = 0;
        r.slow_magic_use = 1; // DoRunOutOfManaEffect
        return Ok(true);
    }
    Ok(false)
}

/// `CheckMana` after `QuickMana()`.
fn check_mana_after_quick(r: &mut PlayerRecord, num: i32, pay: bool) -> bool {
    if r.stat_mana >= num {
        if pay {
            r.stat_mana -= num;
        }
        return true;
    }
    if MANA_V2 {
        r.stat_mana = 0;
        r.slow_magic_use = 1;
        return true;
    }
    false
}

// ---------------------------------------------------------------------------------------------------------------------
// QuickMana (pristine 5590): a machine inside the calling entry (CheckMana 226, ItemCheck_TryStartUse 224).

/// The first phase of the quick machine; the calling entry's own phases are all below it.
const QM_BASE: u16 = 300;
/// yielded: query(Q_PENDING_INV), then the potion checks and the inventory selection.
const QM_QUERY: u16 = 300;
/// yielded: CALL entry 224 `ItemCheck_TryStartUse(row, false)` on the inventory row.
const QM_INV_TRY: u16 = 301;
/// Phase 302 (CALL 554 `useVoidBag()`) is retired: plan 70 8d2e B7 made `useVoidBag()` native.
/// yielded: CALL 552 `QuickMana()` managed: the void-bag branch with a bank4 candidate (the declined case of B7).
const QM_FALLBACK: u16 = 303;
/// yielded: CALL 169 `mount.TryEarlyDismount(this)`.
const QM_MOUNT: u16 = 304;
/// yielded: presentation [`P_QUICK_MANA_SOUND`].
const QM_SOUND: u16 = 305;
/// yielded: CALL entry 228 `ApplyPotionDelay(row)`.
const QM_POTION: u16 = 306;
/// yielded: CALL entry 229 `ApplyLifeAndOrMana(row)`.
const QM_LIFE: u16 = 307;
/// yielded: CALL 538 `CanConsumeConsumableItem(row)`.
const QM_CONSUME: u16 = 308;
/// yielded: CALL 152 `TurnToAir` of the row when its stack ran out.
const QM_AIR: u16 = 309;

/// `extra[0]`: the caller's continuation after `QuickMana()`.
const QM_RET_CHECK_MANA: i32 = 1;
const QM_RET_ITEM_USE: i32 = 2;
/// `extra[1]`: the inventory row `QuickMana_GetItemToUse` picked.
const QM_ROW: usize = 1;

/// Starts `QuickMana()` for the caller `ret` (its scratch holds the continuation's values).
fn quick_mana_begin(state: &mut PlayerState, ret: i32) -> Result<PlayerCommand, i32> {
    state.extra[0] = ret;
    state.extra[QM_ROW] = -1;
    yield_at(state, QM_QUERY, query(Q_PENDING_INV))
}

/// `QuickMana_GetItemToUse()`'s bank4 loop (pristine 5630-5640) when the inventory has no candidate. Plan 70 8d2e B7:
/// `useVoidBag()` (pristine 23354, the inventory rows 0..=57 for a stack of type 4131) is native, and so is the
/// bank4 scan on the store's rows. Nothing to pick (no void bag, or no candidate in bank4) ends `QuickMana` natively,
/// as the managed body does. A candidate, or a bank the store has no entry for (unknown rows), falls back to the
/// managed `QuickMana()` (CALL 552): that is the declined case, the item pipeline on a bank row has no free item row.
fn quick_mana_void(state: &mut PlayerState, ctx: &PlayerContext, inventory: &[ItemRecord], potion_delay: i32) -> Result<PlayerCommand, i32> {
    let void_bag = inventory.iter().take(58).any(|s| s.stack > 0 && s.type_ == ITEM_VOID_BAG);
    if !void_bag {
        return quick_mana_end(state, ctx);
    }
    let slot = state.record.who_am_i;
    let len = bank_len(slot, BANK_VOID) as i32;
    let candidate = len == 0 || (0..len).any(|j| bank_row(slot, BANK_VOID, j).is_some_and(|(r, _)| quick_mana_candidate(&r, potion_delay)));
    if candidate {
        return yield_at(state, QM_FALLBACK, OutWriter::call(PLAYER_CALL_QUICK_MANA).build()?);
    }
    quick_mana_end(state, ctx)
}

/// The predicate of `QuickMana_GetItemToUse` (pristine 5621-5640) for one row: a healing item with a stack, not a
/// potion while the potion delay runs.
fn quick_mana_candidate(s: &ItemRecord, potion_delay: i32) -> bool {
    s.stack > 0 && s.type_ > 0 && s.heal_mana > 0 && (potion_delay == 0 || s.potion == 0)
}

fn quick_mana_step(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let h = host.ok_or(PLAYER_ERR_BAD_STATE);
    match state.phase {
        QM_QUERY => {
            let pending = h?.int_value & Q_PENDING_INV != 0;
            let r = &state.record;
            let blocked = pending || r.cursed != 0 || r.frozen != 0 || r.webbed != 0 || r.stoned != 0 || r.dead != 0 || r.mana_potion_delay > 0;
            if blocked {
                return quick_mana_end(state, ctx);
            }
            let potion_delay = state.record.potion_delay;
            let mut inventory = Vec::with_capacity(58);
            for i in 0..58 {
                inventory.push(item_rec(ctx, i)?);
            }
            match quick_mana_item(&inventory, &[], potion_delay, false) {
                Some(ItemSlot::Inventory(i)) => {
                    state.extra[QM_ROW] = i as i32;
                    yield_at(state, QM_INV_TRY, OutWriter::call_entry(PLAYER_ENTRY_TRY_START_USE).item(i as i32).bool(false).build()?)
                }
                // No inventory candidate: the void bag (`bank4`) is the only other source.
                _ => quick_mana_void(state, ctx, &inventory, potion_delay),
            }
        }
        QM_INV_TRY => {
            if !ArgReader::outputs(h?).bool()? {
                return quick_mana_end(state, ctx);
            }
            quick_mana_mount(state)
        }
        QM_FALLBACK => quick_mana_end(state, ctx),
        QM_MOUNT => quick_mana_sound(state),
        QM_SOUND => {
            let row = state.extra[QM_ROW];
            if item_rec(ctx, row)?.potion != 0 {
                return yield_at(state, QM_POTION, OutWriter::call_entry(PLAYER_ENTRY_APPLY_POTION_DELAY).item(row).build()?);
            }
            quick_mana_life(state)
        }
        QM_POTION => quick_mana_life(state),
        // `CanConsumeConsumableItem(item)` is `return true` (entry 981): inline, no CALL 538 (plan 72 10b-8 nested driver, group 4).
        QM_LIFE | QM_CONSUME => {
            // `item.stack--; if (item.stack <= 0) item.TurnToAir();`
            let row = state.extra[QM_ROW];
            let mut rec = item_rec(ctx, row)?;
            rec.stack -= 1;
            let air = rec.stack <= 0;
            set_item(state, ctx, row, rec)?;
            if air {
                return yield_at(state, QM_AIR, OutWriter::call(PLAYER_CALL_ITEM_TURN_TO_AIR).item(row).build()?);
            }
            quick_mana_end(state, ctx)
        }
        QM_AIR => quick_mana_end(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `if (mount.Active && Mount.DismountsOnItemUse(mount.Type)) mount.TryEarlyDismount(this)`, then the sound.
fn quick_mana_mount(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    if mount_dismounts_fact(&state.facts) != 0 {
        return yield_at(state, QM_MOUNT, OutWriter::call(PLAYER_CALL_MOUNT_TRY_EARLY_DISMOUNT).build()?);
    }
    quick_mana_sound(state)
}

fn quick_mana_sound(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let row = state.extra[QM_ROW];
    yield_at(state, QM_SOUND, presentation(P_QUICK_MANA_SOUND).with_int(1, row))
}

/// `ApplyLifeAndOrMana(item)`.
fn quick_mana_life(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let row = state.extra[QM_ROW];
    yield_at(state, QM_LIFE, OutWriter::call_entry(PLAYER_ENTRY_APPLY_LIFE_AND_OR_MANA).item(row).build()?)
}

/// The end of `QuickMana()`: the caller's continuation.
fn quick_mana_end(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.extra[0] {
        QM_RET_CHECK_MANA => {
            let b = check_mana_after_quick(&mut state.record, state.scratch[6], state.scratch[7] != 0);
            finish(state, OutWriter::done().bool(b).build()?)
        }
        QM_RET_ITEM_USE => {
            // ItemCheck_ActuallyPayMana after QuickMana().
            let paid = check_mana_after_quick(&mut state.record, state.scratch[6], state.scratch[7] != 0);
            if !paid {
                state.scratch[2] = 0;
            }
            kill_dirt_block(state, ctx)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn check_mana_entry(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let mut a = ArgReader::args(state);
            let (amount, pay, block) = (a.int()?, a.bool()?, a.bool()?);
            match check_mana_start(&mut state.record, amount, pay, block) {
                Ok(b) => finish(state, OutWriter::done().bool(b).build()?),
                Err(num) => {
                    state.scratch[6] = num;
                    state.scratch[7] = pay as i32;
                    quick_mana_begin(state, QM_RET_CHECK_MANA)
                }
            }
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_TryStartUse / ItemCheck_CanUse / ItemCheck_CheckCanUse_Inner.

fn gate(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let mut a = ArgReader::args(state);
            let (row, ignore_cursed) = (a.item()?, a.bool()?);
            item_rec(ctx, row)?;
            state.scratch = [row, ignore_cursed as i32, 1, 0, 0, 0, 0, 0];
            yield_at(state, 1, service(S_GATE_FACTS).with_int(1, row))
        }
        (1, Some(h)) => {
            state.scratch[5] = h.ints[0];
            if my_player(state, ctx) && h.ints[0] & GATE_FACT_PENDING_INVENTORY_ACTIONS != 0 {
                return inner_done(state, ctx, false);
            }
            yield_at(state, 2, OutWriter::call_entry(PLAYER_ENTRY_GET_TARGET_TILE_WITH_REVERSE_GRAVITY).build()?)
        }
        (2, Some(h)) => {
            let mut o = ArgReader::outputs(h);
            state.scratch[3] = o.int()?;
            state.scratch[4] = o.int()?;
            gate_checks_a(state, ctx)
        }
        (4, Some(h)) => {
            let mut o = ArgReader::outputs(h);
            let (world_x, world_y) = (o.int()?, o.int()?);
            let shoot = item_rec(ctx, state.scratch[0])?.shoot;
            let lightning = matches!(shoot, 688..=690);
            let c = service(S_WOULD_SPOT_OVERLAP_WITH_SENTRY).with_int(1, world_x).with_int(2, world_y).with_int(3, lightning as i32);
            yield_at(state, 5, c)
        }
        (5, Some(h)) => {
            if h.bool_value != 0 {
                state.scratch[2] = 0;
            }
            gate_turret_b(state, ctx)
        }
        (6, Some(h)) => {
            let mut o = ArgReader::outputs(h);
            let (mut x, mut y) = (o.int()?, o.int()?);
            x /= 16;
            y /= 16;
            y -= 1;
            let shoot = item_rec(ctx, state.scratch[0])?.shoot;
            if matches!(shoot, 688..=690) {
                if crate::tile_grid::npc_solid_tiles(x, x, y - 2, y).map_err(|_| PLAYER_ERR_GRID)? {
                    state.scratch[2] = 0;
                }
            } else if crate::tile_grid::npc_worldgen_solid_tile(x, y, false).map_err(|_| PLAYER_ERR_GRID)? {
                state.scratch[2] = 0;
            }
            gate_rest(state, ctx)
        }
        (7, Some(h)) => {
            if h.bool_value == 0 {
                state.scratch[2] = 0;
            }
            gate_tail(state, ctx)
        }
        (8, Some(h)) => {
            let flag = h.bool_value != 0;
            gate_ammo(state, ctx, flag)
        }
        (21, Some(h)) => {
            let mut o = ArgReader::outputs(h);
            let (x, y) = (o.int()?, o.int()?);
            state.scratch[3] = x;
            state.scratch[4] = y;
            if is_valid_dirt_rod_target(x, y)? {
                let mut c = PlayerCommand::new(PLAYER_CMD_TILE_OP);
                c.ints[0] = 0;
                c.ints[1] = x;
                c.ints[2] = y;
                c.ints[5] = 1; // noItem
                return yield_at(state, 22, c);
            }
            state.scratch[2] = 0;
            pull_fishing_bobbers(state)
        }
        (22, Some(_)) => {
            let (x, y) = (state.scratch[3], state.scratch[4]);
            if !tile_active_type(x, y)?.0 {
                if ctx.input.net_mode == 1 {
                    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
                    c.ints[0] = 17;
                    c.ints[1] = -1;
                    c.ints[2] = -1;
                    c.ints[3] = 4;
                    c.floats[0] = x as f32;
                    c.floats[1] = y as f32;
                    return yield_at(state, 23, c);
                }
                return pull_fishing_bobbers(state);
            }
            state.scratch[2] = 0;
            pull_fishing_bobbers(state)
        }
        (23, Some(_)) => pull_fishing_bobbers(state),
        (24, Some(h)) => {
            if h.bool_value == 0 {
                state.scratch[2] = 0;
            }
            let flag = state.scratch[2] != 0;
            finish(state, OutWriter::done().bool(flag).build()?)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

trait WithInt {
    fn with_int(self, k: usize, v: i32) -> Self;
}

impl WithInt for PlayerCommand {
    fn with_int(mut self, k: usize, v: i32) -> Self {
        self.ints[k] = v;
        self
    }
}

/// `GetRequiredDD2CrystalsToUse` (pristine 42796).
fn required_dd2_crystals(t: i32) -> i32 {
    match t {
        3818 | 3819 | 3820 | 3824 | 3825 | 3826 | 3832 | 3833 | 3834 | 3829 | 3830 | 3831 => 10,
        _ => 0,
    }
}

/// `Player.CountItem(3822, stopCountingAt)` over the inventory rows (`Player.inventory[0..58]`, the slots the count
/// reads). ABI 39: native; it was CALL 528. A row the table does not hold is an error, as for every item read here.
fn count_dd2_crystals(ctx: &PlayerContext, stop_counting_at: i32) -> Result<i32, i32> {
    let mut inventory = Vec::with_capacity(SEARCH_SLOTS);
    for row in 0..SEARCH_SLOTS as i32 {
        inventory.push(item_rec(ctx, row)?);
    }
    Ok(count_item(&inventory, ITEM_DD2_ENERGY_CRYSTAL, stop_counting_at))
}

/// From the target tile to `CheckDD2CrystalPaymentLock` (`CountItem` when DD2 is ongoing, native since ABI 39).
fn gate_checks_a(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let s = item_rec(ctx, state.scratch[0])?;
    let row = ctx.item(state.scratch[0]).ok_or(PLAYER_ERR_TABLE)?;
    let facts = state.scratch[5];
    let r = &state.record;
    let mut flag = state.scratch[2] != 0;
    if s.type_ == 3335 && (r.extra_accessory != 0 || !ctx.input.has(PLAYER_WORLD_EXPERT)) {
        flag = false;
    }
    if r.pulley != 0 && s.fishing_pole > 0 {
        flag = false;
    }
    if r.pulley != 0 && row.set(PLAYER_ITEM_SET_IS_A_KITE) {
        flag = false;
    }
    if s.type_ == 3611 && facts & GATE_FACT_WIRE_TOOL_MODE == 0 {
        flag = false;
    }
    if s.type_ == 5451 && r.owned_projectile_count(1020) > 0 {
        flag = false;
    }
    if s.type_ == 5738 && r.owned_projectile_count(1105) > 0 {
        flag = false;
    }
    if (s.type_ == 3611 || s.type_ == 3625) && r.wire_operations_cooldown > 0 {
        flag = false;
    }
    state.scratch[2] = flag as i32;
    // CheckDD2CrystalPaymentLock
    if ctx.input.has(PLAYER_WORLD_DD2_ONGOING) {
        let required = required_dd2_crystals(s.type_);
        state.scratch[6] = required;
        if count_dd2_crystals(ctx, required)? < state.scratch[6] {
            state.scratch[2] = 0;
        }
        return gate_turret_a(state, ctx);
    }
    gate_turret_a(state, ctx)
}

fn gate_turret_a(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let s = item_rec(ctx, state.scratch[0])?;
    let turret = s.shoot > -1 && state.scratch[5] & GATE_FACT_DD2_TURRET != 0;
    let ongoing = ctx.input.has(PLAYER_WORLD_DD2_ONGOING);
    if turret && state.record.downed_dd2_event_any_difficulty == 0 && !ongoing {
        state.scratch[2] = 0;
    }
    if turret && ongoing && my_player(state, ctx) {
        return yield_at(state, 4, OutWriter::call_entry(PLAYER_ENTRY_FIND_SENTRY_RESTING_SPOT).int(s.shoot).build()?);
    }
    gate_turret_b(state, ctx)
}

fn gate_turret_b(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let s = item_rec(ctx, state.scratch[0])?;
    let turret = s.shoot > -1 && state.scratch[5] & GATE_FACT_DD2_TURRET != 0;
    if turret && my_player(state, ctx) {
        return yield_at(state, 6, OutWriter::call_entry(PLAYER_ENTRY_FIND_SENTRY_RESTING_SPOT).int(s.shoot).build()?);
    }
    gate_rest(state, ctx)
}

/// `Main.projectile[k].active && owner == whoAmI && type == t` count over the projectile rows.
fn owned_active_of_type(ctx: &PlayerContext, who: i32, t: i32) -> i32 {
    crate::player::fresh(crate::player::LAZY_ENTITIES);
    ctx.projectiles.iter().take(PROJECTILE_SLOTS).filter(|p| p.active != 0 && { p.owner } == who && { p.projectile_type } == t).count() as i32
}

/// From the wet check to the dirt rod (SERVICE `CanKillTile`) of `ItemCheck_CheckCanUse_Inner`.
fn gate_rest(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row_index = state.scratch[0];
    let row = ctx.item(row_index).ok_or(PLAYER_ERR_TABLE)?;
    let s = row.record;
    let facts = state.scratch[5];
    let fact = |b: i32| facts & b != 0;
    let my = my_player(state, ctx);
    let input = ctx.input;
    let r = state.record;
    let who = r.who_am_i;
    let mut flag = state.scratch[2] != 0;
    if r.wet != 0 && r.lava_wet == 0 && matches!(s.shoot, 85 | 15 | 34 | 1122) {
        flag = false;
    }
    if s.make_npc > 0 && !fact(GATE_FACT_CAN_RELEASE_NPCS) {
        flag = false;
    }
    if my && s.type_ == 603 && !fact(GATE_FACT_COLLECTORS_EDITION) {
        flag = false;
    }
    if matches!(s.type_, 1071 | 1072 | 1543 | 1544) {
        let mut flag2 = false;
        for i in 0..58 {
            let it = item_rec(ctx, i)?;
            if it.paint > 0 || it.paint_coating > 0 {
                flag2 = true;
                break;
            }
        }
        if !flag2 {
            flag = false;
        }
    }
    let mut flag3 = state.scratch[1] != 0;
    if fact(GATE_FACT_DISMOUNT_ON_ITEM_USE) && r.no_items != 0 && r.cursed == 0 {
        flag3 = true;
    }
    if r.no_items != 0 && !flag3 {
        flag = false;
    }
    if s.tile_wand > 0 {
        let tile_wand = s.tile_wand;
        flag = false;
        for j in 0..58 {
            let it = item_rec(ctx, j)?;
            if tile_wand == it.type_ && it.stack > 0 {
                flag = true;
                break;
            }
        }
    }
    if matches!(s.shoot, 6 | 19 | 33 | 52 | 113 | 320 | 333 | 383 | 491 | 867 | 1052 | 902 | 866) || fact(GATE_FACT_PHASEBLADE) || s.shoot == 301 {
        if owned_active_of_type(ctx, who, s.shoot) > 0 {
            flag = false;
        }
    }
    if s.shoot == 106 && owned_active_of_type(ctx, who, s.shoot) >= 6 {
        flag = false;
    }
    if s.shoot == 272 && owned_active_of_type(ctx, who, s.shoot) >= 10 {
        flag = false;
    }
    if s.shoot == 1000 && owned_active_of_type(ctx, who, s.shoot) >= 3 {
        flag = false;
    }
    if s.potion != 0 && r.potion_delay > 0 {
        flag = false;
    }
    if s.mana > 0 && r.silence != 0 {
        flag = false;
    }
    if s.mana > 0 && flag {
        flag = can_pay_mana(&r, &s, flag, facts)?;
    }
    if r.grav_dir == -1.0 && fact(GATE_FACT_HOLDING_CLUB) {
        flag = false;
    }
    let is_it_day = !input.has(PLAYER_WORLD_REMIX) && input.has(PLAYER_WORLD_DAY_TIME);
    if matches!(s.type_, 43 | 544 | 556 | 557) && is_it_day {
        flag = false;
    }
    if s.type_ == 70 && !fact(GATE_FACT_ZONE_CORRUPT) {
        flag = false;
    }
    if s.type_ == 1133 && !fact(GATE_FACT_ZONE_JUNGLE) {
        flag = false;
    }
    if s.type_ == 5120 && !fact(GATE_FACT_ZONE_SNOW) {
        flag = false;
    }
    let day = input.has(PLAYER_WORLD_DAY_TIME);
    if (s.type_ == 1844 || s.type_ == 1958) && (day || input.has(PLAYER_WORLD_PUMPKIN_MOON) || input.has(PLAYER_WORLD_SNOW_MOON) || input.has(PLAYER_WORLD_DD2_ONGOING)) {
        flag = false;
    }
    if s.type_ == 2767 && (!day || input.has(PLAYER_WORLD_ECLIPSE) || !input.has(PLAYER_WORLD_HARD_MODE)) {
        flag = false;
    }
    if s.type_ == 4271 && (day || input.has(PLAYER_WORLD_BLOOD_MOON)) {
        flag = false;
    }
    if s.type_ == 3601 && (!fact(GATE_FACT_DOWNED_GOLEM) || !input.has(PLAYER_WORLD_HARD_MODE) || fact(GATE_FACT_ANY_DANGER) || fact(GATE_FACT_NEAR_CULTISTS)) {
        flag = false;
    }
    if !summon_item_check(ctx, s.type_) {
        flag = false;
    }
    let (tx, ty) = (state.scratch[3], state.scratch[4]);
    if s.chlorophyte_extractinator_consumable != 0 && flag && my {
        let (active, t) = tile_active_type(tx, ty)?;
        if !active || (t != 642 && t != 219) {
            flag = false;
        }
    }
    if row.set(PLAYER_ITEM_SET_HAS_PROJECTILE_USABILITY_CHECK) {
        // ItemCheck_CheckUsabilityOfProjectiles: Projectile.CheckUsability clears it for aiStyle 160.
        crate::player::fresh(crate::player::LAZY_ENTITIES);
        for p in ctx.projectiles.iter().take(PROJECTILE_SLOTS) {
            if p.active != 0 && { p.owner } == who && { p.ai_style } == 160 {
                flag = false;
            }
        }
    }
    if row.set(PLAYER_ITEM_SET_SHOOTS_ON_USE_RELEASE) {
        flag &= r.item_time == 0;
    }
    state.scratch[2] = flag as i32;
    if s.shoot == 17 && flag && my {
        if !is_valid_dirt_rod_target(tx, ty)? {
            state.scratch[2] = 0;
        }
        return yield_at(state, 7, service(S_CAN_KILL_TILE).with_int(1, tx).with_int(2, ty));
    }
    gate_tail(state, ctx)
}

/// The mount check (SERVICE `CanMount`) that ends `ItemCheck_CheckCanUse_Inner`.
fn gate_tail(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let s = item_rec(ctx, state.scratch[0])?;
    let flag = state.scratch[2] != 0;
    if flag && s.mount_type != -1 {
        return yield_at(state, 8, service(S_CAN_MOUNT).with_int(1, s.mount_type));
    }
    gate_ammo(state, ctx, flag)
}

/// `if (flag) flag = HasAmmo(sItem, flag)`.
fn gate_ammo(state: &mut PlayerState, ctx: &PlayerContext, mut flag: bool) -> Result<PlayerCommand, i32> {
    if flag {
        let s = item_rec(ctx, state.scratch[0])?;
        flag = has_ammo_value(ctx, &s, flag)?;
    }
    inner_done(state, ctx, flag)
}

/// The inner check returned `flag`: `CanUse` finishes; `TryStartUse` pays mana, kills the dirt block and pulls the
/// bobbers when it is true.
fn inner_done(state: &mut PlayerState, ctx: &PlayerContext, flag: bool) -> Result<PlayerCommand, i32> {
    state.scratch[2] = flag as i32;
    if state.args.kind as i32 == PLAYER_ENTRY_CAN_USE || !flag {
        return finish(state, OutWriter::done().bool(flag).build()?);
    }
    // ItemCheck_ActuallyPayMana
    let s = item_rec(ctx, state.scratch[0])?;
    if s.mana != 0 {
        let (skip, raw, free) = mana_usage_details(&state.record, &s, state.scratch[5]);
        if skip {
            state.record.slow_magic_use = 0;
        } else {
            match check_mana_start(&mut state.record, raw, !free, false) {
                Ok(paid) => {
                    if !paid {
                        state.scratch[2] = 0;
                    }
                }
                Err(num) => {
                    state.scratch[6] = num;
                    state.scratch[7] = !free as i32;
                    return quick_mana_begin(state, QM_RET_ITEM_USE);
                }
            }
        }
    }
    kill_dirt_block(state, ctx)
}

/// `ItemCheck_CheckCanUse_KillDirtBlock` (pristine 53059).
fn kill_dirt_block(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let s = item_rec(ctx, state.scratch[0])?;
    if s.shoot == 17 && my_player(state, ctx) {
        return yield_at(state, 21, OutWriter::call_entry(PLAYER_ENTRY_GET_TARGET_TILE_WITH_REVERSE_GRAVITY).build()?);
    }
    pull_fishing_bobbers(state)
}

fn pull_fishing_bobbers(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let row = state.scratch[0];
    yield_at(state, 24, OutWriter::call_entry(PLAYER_ENTRY_PULL_FISHING_BOBBERS).item(row).build()?)
}

// ---------------------------------------------------------------------------------------------------------------------
// Potions, life and mana.

/// `ItemCheck_ApplyManaRegenDelay(Item sItem)` (pristine 51286): `ApplyManaRegenerationDelay()` is a reflected CALL
/// (ABI 34 owns it).
fn apply_mana_regen_delay(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let row = ArgReader::args(state).item()?;
            let t = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?.type_;
            if state.record.space_gun == 0 || (t != 127 && t != 4347 && t != 4348 && t != 514) {
                return yield_at(state, 1, OutWriter::call(PLAYER_CALL_APPLY_MANA_REGENERATION_DELAY).build()?);
            }
            finish(state, done())
        }
        (1, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `Player.PhilosopherStoneDurationMultiplier` (static readonly).
const PHILOSOPHER_STONE_DURATION_MULTIPLIER: f32 = 0.75;

/// `ApplyPotionDelay(Item sItem)` (pristine 52573).
fn apply_potion_delay(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let row = ArgReader::args(state).item()?;
            let t = item_rec(ctx, row)?.type_;
            state.scratch[0] = t;
            let r = &mut state.record;
            if t == 3001 {
                r.potion_delay = rng.next_range(2400, 4200 + 1).map_err(|_| PLAYER_ERR_RNG)?;
                if r.p_stone != 0 {
                    r.potion_delay = (r.potion_delay as f32 * PHILOSOPHER_STONE_DURATION_MULTIPLIER) as i32;
                }
            } else if t == 227 || t == 126 {
                r.potion_delay = r.restoration_delay_time;
            } else if t == 1912 {
                r.potion_delay = r.eggnog_delay_time;
            } else if t == 5 {
                r.potion_delay = r.mushroom_delay_time;
            } else {
                r.potion_delay = r.potion_delay_time;
            }
            let delay = r.potion_delay;
            yield_at(state, 1, add_buff(21, delay)?)
        }
        (1, Some(_)) => {
            if state.scratch[0] == 1912 || state.scratch[0] == 5 {
                return yield_at(state, 2, OutWriter::call(PLAYER_CALL_TRY_TO_RESET_HUNGER).build()?);
            }
            finish(state, done())
        }
        (2, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `GetSlowMagicUseRate()` (pristine 47520).
fn slow_magic_use_rate(r: &PlayerRecord) -> f32 {
    if r.slow_magic_use == 0 {
        return 1.0;
    }
    1.0 / item_use::slow_magic_multiplier()
}

/// `GetSlowMagicScalar()` (pristine 47530); public, no caller in the family.
#[allow(dead_code)]
fn slow_magic_scalar(r: &PlayerRecord) -> f32 {
    if r.slow_magic_use == 0 { 1.0 } else { item_use::slow_magic_multiplier() }
}

/// `UndoSlowMagicUse()` (pristine 52679).
fn undo_slow_magic_use(r: &mut PlayerRecord) {
    if r.item_animation != 0 && r.item_time != 0 {
        let rate = slow_magic_use_rate(r);
        let num = 2.0f32;
        r.item_animation_max = cs_max_f32(num, r.item_animation_max as f32 * rate) as i32;
        r.item_animation = cs_max_f32(num, r.item_animation as f32 * rate) as i32;
        r.item_time_max = cs_max_f32(num, r.item_time_max as f32 * rate) as i32;
        r.item_time = cs_max_f32(num, r.item_time as f32 * rate) as i32;
        r.slow_magic_use = 0;
    }
}

/// `ApplyLifeAndOrMana(Item item)` (pristine 52610).
fn apply_life_and_or_mana(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let row = ArgReader::args(state).item()?;
            let item = item_rec(ctx, row)?;
            let mut num = item.heal_life;
            let heal_mana = item.heal_mana;
            state.scratch[1] = heal_mana;
            if item.type_ == 3001 {
                num = rng.next_range(item.heal_life, 120 + 1).map_err(|_| PLAYER_ERR_RNG)?;
                state.scratch[0] = num;
                if my_player(state, ctx) {
                    let num3 = rng.next_double() as f32;
                    let num4 = if num3 <= 0.1 {
                        240
                    } else if num3 <= 0.3 {
                        120
                    } else if num3 <= 0.6 {
                        60
                    } else {
                        0
                    };
                    if num4 > 0 {
                        return yield_at(state, 1, OutWriter::call(PLAYER_CALL_SET_IMMUNE_TIME_FOR_ALL_TYPES).int(num4).build()?);
                    }
                }
            }
            state.scratch[0] = num;
            life_mana_apply(state, ctx)
        }
        (1, Some(_)) => life_mana_apply(state, ctx),
        (2, Some(_)) => life_mana_after_heal(state),
        (3, Some(_)) => {
            if my_player(state, ctx) {
                let r = &mut state.record;
                if MANA_V2 && r.slow_magic_use != 0 {
                    undo_slow_magic_use(r);
                }
                let heal_mana = state.scratch[1];
                return yield_at(state, 4, OutWriter::call(PLAYER_CALL_MANA_EFFECT).int(heal_mana).build()?);
            }
            finish(state, done())
        }
        (4, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn life_mana_apply(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let num = state.scratch[0];
    let num5 = 1.0f32;
    let heal_mana = (state.scratch[1] as f32 * num5) as i32;
    state.scratch[1] = heal_mana;
    let r = &mut state.record;
    r.stat_life = r.stat_life.wrapping_add(num);
    r.stat_mana = r.stat_mana.wrapping_add(heal_mana);
    if r.stat_life > r.stat_life_max2 {
        r.stat_life = r.stat_life_max2;
    }
    if r.stat_mana > r.stat_mana_max2 {
        r.stat_mana = r.stat_mana_max2;
    }
    if num > 0 && my_player(state, ctx) {
        return yield_at(state, 2, super::u63_small::heal_effect(num));
    }
    life_mana_after_heal(state)
}

fn life_mana_after_heal(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    if state.scratch[1] <= 0 {
        return finish(state, done());
    }
    state.record.mana_potion_delay = 0;
    let time = state.statics.mana_sick_time;
    if MANA_POTION_DELAY {
        // DebugOptions.ManaPotionDelay is false in pristine: the second AddBuff(94, 480) never runs.
        return Err(PLAYER_ERR_BAD_STATE);
    }
    yield_at(state, 3, add_buff(94, time)?)
}

/// `ApplyManaPotionManaHeat(Item item)` (pristine 52693): private and never called; its (power, time) for reference.
#[allow(dead_code)]
fn mana_potion_mana_heat(item_type: i32) -> (f32, f32) {
    match item_type {
        189 => (0.05, 20.0),
        500 => (0.1, 20.0),
        2209 => (0.15, 20.0),
        _ => (0.0, 0.0),
    }
}

/// `TryApplyManaHeat(float power, float time)` (pristine 52731).
fn try_apply_mana_heat(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let mut a = ArgReader::args(state);
            let (power, time) = (a.float()?, a.float()?);
            let r = &mut state.record;
            r.latest_mana_potion_damage_bonus = power;
            r.latest_mana_potion_duration = time * 60.0;
            if time != 0.0 && power != 0.0 {
                let duration = r.latest_mana_potion_duration as i32;
                return yield_at(state, 1, add_buff(396, duration)?);
            }
            finish(state, done())
        }
        (1, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Summon items, DD2 crystals.

/// `SummonItemCheck(Item item)` (pristine 42572) over the NPC rows.
fn summon_item_check(ctx: &PlayerContext, t: i32) -> bool {
    crate::player::fresh(crate::player::LAZY_ENTITIES);
    for n in ctx.npcs.iter().take(200) {
        let nt = n.npc_type;
        if n.active != 0
            && ((t == 43 && nt == 4)
                || (t == 70 && nt == 13)
                || (t == 560 && nt == 50)
                || (t == 544 && nt == 125)
                || (t == 544 && nt == 126)
                || (t == 556 && nt == 134)
                || (t == 557 && nt == 127)
                || (t == 1133 && nt == 222)
                || (t == 1331 && nt == 266)
                || (t == 4988 && nt == 657)
                || (t == 5120 && nt == 668))
        {
            return false;
        }
    }
    true
}

fn summon_item_check_entry(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = ArgReader::args(state).item()?;
    let t = item_rec(ctx, row)?.type_;
    let b = summon_item_check(ctx, t);
    finish(state, OutWriter::done().bool(b).build()?)
}

/// `PayDD2CrystalsBeforeUse(Item item)` (pristine 42777): `ConsumeItem(3822, reverseOrder: true)` per required crystal.
/// ABI 39 part 2: native over the inventory rows (`consume_item`, the defaults env of the item module). The rows are
/// changed on a copy and written back only when every lookup was answered; otherwise the step falls back to CALL 532
/// (`ConsumeItem`, managed, one per crystal, as before).
fn pay_dd2_crystals(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let row = ArgReader::args(state).item()?;
            let required = required_dd2_crystals(item_rec(ctx, row)?.type_);
            if let Some(changes) = pay_dd2_crystals_native(ctx, required)? {
                for (r, rec) in changes {
                    set_item(state, ctx, r, rec)?;
                }
                return finish(state, done());
            }
            state.scratch[0] = 0;
            state.scratch[1] = required;
        }
        (1, Some(_)) => state.scratch[0] += 1,
        _ => return Err(PLAYER_ERR_BAD_STATE),
    }
    if state.scratch[0] < state.scratch[1] {
        return yield_at(state, 1, OutWriter::call(PLAYER_CALL_CONSUME_ITEM).int(3822).bool(true).bool(false).build()?);
    }
    finish(state, done())
}

/// The native payment: `required` `ConsumeItem(3822, reverseOrder: true, includeVoidBag: false)` calls on the search rows
/// (0..58). Returns the rows to write (`None` when a defaults lookup had no native copy: the caller falls back).
fn pay_dd2_crystals_native(ctx: &PlayerContext, required: i32) -> Result<Option<Vec<(i32, ItemRecord)>>, i32> {
    let mut before = Vec::with_capacity(SEARCH_SLOTS);
    for row in 0..SEARCH_SLOTS as i32 {
        before.push(item_rec(ctx, row)?);
    }
    let mut inventory = before.clone();
    let fault = std::cell::Cell::new(0);
    let mut env = NativeDefaults::new(ctx.input.has(PLAYER_WORLD_REMIX), &fault);
    let mut bank: Vec<ItemRecord> = Vec::new();
    for _ in 0..required {
        if consume_item(&mut env, &mut inventory, &mut bank, ITEM_DD2_ENERGY_CRYSTAL, true, false).is_err() {
            return Ok(None);
        }
    }
    if fault.get() != 0 {
        return Ok(None);
    }
    Ok(Some((0..SEARCH_SLOTS).filter(|&i| inventory[i] != before[i]).map(|i| (i as i32, inventory[i])).collect()))
}

// ---------------------------------------------------------------------------------------------------------------------
// Weapon stats and ammo.

/// `GetWeaponKnockback(Item sItem, float KnockBack)` (pristine 54075).
fn get_weapon_knockback(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let row = a.item()?;
    let mut knock_back = a.float()?;
    let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
    let r = &state.record;
    if s.summon != 0 {
        knock_back += r.minion_kb;
    }
    if s.melee != 0 && r.kb_glove != 0 {
        knock_back *= 2.0;
    }
    if r.kb_buff != 0 {
        knock_back *= 1.5;
    }
    if s.ranged != 0 && r.shroomite_stealth != 0 {
        knock_back *= 1.0 + (1.0 - r.stealth) * 0.5;
    }
    if s.ranged != 0 && r.set_vortex != 0 {
        knock_back *= 1.0 + (1.0 - r.stealth) * 0.5;
    }
    let c = OutWriter::done().float(knock_back).build()?;
    finish(state, c)
}

/// `GetWeaponCrit(Item sItem)` (pristine 54100).
fn get_weapon_crit(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = ArgReader::args(state).item()?;
    let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
    let r = &state.record;
    let crit = if s.melee != 0 {
        r.melee_crit
    } else if s.ranged != 0 {
        r.ranged_crit
    } else if s.magic != 0 {
        r.magic_crit
    } else {
        0
    };
    let c = OutWriter::done().int(crit).build()?;
    finish(state, c)
}

/// `GetWeaponDamageMultiplier(Item item)` (pristine 54117); `row` carries the `IsRangedSpecialistWeapon` bit.
fn weapon_damage_multiplier(r: &PlayerRecord, row: &PlayerItemRow) -> Result<f32, i32> {
    let item = row.record;
    if item.melee != 0 {
        return Ok(r.melee_damage);
    }
    if item.ranged != 0 {
        if ammo_set(&AMMO_IS_ARROW, item.use_ammo)? || ammo_set(&AMMO_IS_ARROW, item.ammo)? {
            // bowEffectiveDamage
            return Ok((r.ranged_damage / r.ranged_mult_damage + r.arrow_damage_additive_stack) * r.ranged_mult_damage * r.arrow_damage);
        }
        if ammo_set(&AMMO_IS_BULLET, item.use_ammo)? || ammo_set(&AMMO_IS_BULLET, item.ammo)? {
            return Ok(r.ranged_damage * r.bullet_damage); // gunEffectiveDamage
        }
        if ammo_set(&AMMO_IS_SPECIALIST, item.use_ammo)? || ammo_set(&AMMO_IS_SPECIALIST, item.ammo)? || row.set(PLAYER_ITEM_SET_IS_RANGED_SPECIALIST_WEAPON) {
            return Ok(r.ranged_damage * r.rocket_damage); // specialistEffectiveDamage
        }
        return Ok(r.ranged_damage);
    }
    if item.magic != 0 {
        return Ok(r.magic_damage);
    }
    if item.summon != 0 {
        return Ok(r.minion_damage);
    }
    Ok(1.0)
}

/// `GetWeaponDamage(Item sItem)` (pristine 54150).
fn get_weapon_damage(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = ArgReader::args(state).item()?;
    let item = ctx.item(row).ok_or(PLAYER_ERR_TABLE)?;
    let damage = item.record.damage;
    let value = if damage <= 0 { damage } else { (damage as f32 * weapon_damage_multiplier(&state.record, &item)? + 5e-6f32) as i32 };
    finish(state, OutWriter::done().int(value).build()?)
}

/// `HasAmmo` over inventory slots 0..58 of the item table.
fn has_ammo_value(ctx: &PlayerContext, s: &ItemRecord, mut can_use: bool) -> Result<bool, i32> {
    if s.use_ammo > 0 {
        can_use = false;
        for i in 0..58 {
            // A null inventory slot would throw in C#: a table error runs the managed body, which throws the same way.
            let it = ctx.item_record(i).ok_or(PLAYER_ERR_TABLE)?;
            if it.ammo == s.use_ammo && it.stack > 0 {
                can_use = true;
                break;
            }
        }
    }
    Ok(can_use)
}

/// `HasAmmo(Item sItem, bool canUse)` (pristine 54160).
fn has_ammo(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let row = a.item()?;
    let can_use = a.bool()?;
    let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
    let can_use = has_ammo_value(ctx, &s, can_use)?;
    let c = OutWriter::done().bool(can_use).build()?;
    finish(state, c)
}

// PlayerAmmoCyclingMode
const AMMO_CYCLING_NONE: i32 = 0;
const AMMO_CYCLING_AMMO_SLOTS: i32 = 1;
const AMMO_CYCLING_FULL_INVENTORY: i32 = 2;
const AMMO_CYCLING_RANDOM: i32 = 3;

/// `AmmoSlotOrder_Default` / `_AmmoOnly` / `_CoinsOnly` (pristine 3175-3180).
fn ammo_slot_order_default() -> impl Iterator<Item = i32> {
    (50..54).chain(54..58).chain(0..54)
}

/// `PickAmmo_IterateRange(sItem, inventory, order, allowAmmoCycling)` (pristine 54417): the picked row.
fn pick_ammo_iterate_range(ctx: &PlayerContext, r: &PlayerRecord, s: &ItemRecord, mode: i32, order: &[i32], allow_ammo_cycling: bool) -> Result<Option<i32>, i32> {
    let mut num = 0;
    if allow_ammo_cycling && mode != AMMO_CYCLING_NONE {
        let mut num2 = 0;
        for &k in order {
            let it = item_rec(ctx, k)?;
            if it.ammo == s.use_ammo && it.stack > 0 {
                num2 += 1;
            }
        }
        if num2 == 0 {
            return Ok(None);
        }
        num = r.ammo_cycling_offset % num2;
        if s.type_ == 779 || s.type_ == 5134 {
            num = 0;
        }
    }
    for &k in order {
        let it = item_rec(ctx, k)?;
        if it.ammo == s.use_ammo && it.stack > 0 {
            if num == 0 {
                return Ok(Some(k));
            }
            num -= 1;
        }
    }
    Ok(None)
}

/// `PickAmmo_PickAmmoItem(sItem)` (pristine 54459).
fn pick_ammo_item(ctx: &PlayerContext, r: &PlayerRecord, s: &ItemRecord, mode: i32) -> Result<Option<i32>, i32> {
    if mode == AMMO_CYCLING_AMMO_SLOTS {
        let order: Vec<i32> = if s.use_ammo == AMMO_COIN { (50..54).collect() } else { (54..58).collect() };
        if let Some(k) = pick_ammo_iterate_range(ctx, r, s, mode, &order, true)? {
            return Ok(Some(k));
        }
    }
    let order: Vec<i32> = ammo_slot_order_default().collect();
    pick_ammo_iterate_range(ctx, r, s, mode, &order, mode == AMMO_CYCLING_FULL_INVENTORY || mode == AMMO_CYCLING_RANDOM)
}

/// `PickAmmo(..)` (pristine 54187). Outputs: projToShoot, speed, canShoot, Damage, KnockBack, usedAmmoItemId.
fn pick_ammo(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => yield_at(state, 1, service(S_AMMO_CYCLING_MODE)),
        (1, Some(h)) => {
            let mode = h.int_value;
            let mut a = ArgReader::args(state);
            let s_row = a.item()?;
            let mut proj_to_shoot = a.int()?;
            let mut speed = a.float()?;
            let mut can_shoot = a.bool()?;
            let mut damage = a.int()?;
            let mut knock_back = a.float()?;
            let dont_consume = a.bool()?;
            let s = item_rec(ctx, s_row)?;
            let mut used_ammo_item_id = 0;
            let out = |proj: i32, speed: f32, can_shoot: bool, damage: i32, kb: f32, used: i32| OutWriter::done().int(proj).float(speed).bool(can_shoot).int(damage).float(kb).int(used).build();
            let Some(ammo_row) = pick_ammo_item(ctx, &state.record, &s, mode)? else {
                return finish(state, out(proj_to_shoot, speed, can_shoot, damage, knock_back, used_ammo_item_id)?);
            };
            let ammo = ctx.item(ammo_row).ok_or(PLAYER_ERR_TABLE)?;
            let mut item = ammo.record;
            can_shoot = true;
            used_ammo_item_id = item.type_;
            let mut num = item.damage;
            if let Some(picked) = specific_launcher_match(s.type_, item.type_) {
                proj_to_shoot = picked;
            } else if s.type_ == 1946 {
                proj_to_shoot = 338 + item.type_ - 771;
            } else if s.type_ == 3930 {
                proj_to_shoot = 715 + item.type_ - AMMO_ROCKET;
            } else if s.use_ammo == AMMO_ROCKET || s.use_ammo == AMMO_SOLUTION {
                proj_to_shoot = proj_to_shoot.wrapping_add(item.shoot);
            } else if item.shoot > 0 {
                proj_to_shoot = item.shoot;
            }
            if s.type_ == 3019 && proj_to_shoot == 1 {
                proj_to_shoot = 485;
            }
            if s.type_ == 3052 {
                proj_to_shoot = 495;
            }
            if s.type_ == 4953 && proj_to_shoot == 1 {
                proj_to_shoot = 932;
            }
            if s.type_ == 4381 {
                proj_to_shoot = 819;
            }
            if s.type_ == 4058 && proj_to_shoot == 474 {
                proj_to_shoot = 117;
            }
            if proj_to_shoot == 42 {
                if item.type_ == 370 {
                    proj_to_shoot = 65;
                    num += 5;
                } else if item.type_ == 408 {
                    proj_to_shoot = 68;
                    num += 5;
                } else if item.type_ == 1246 {
                    proj_to_shoot = 354;
                    num += 5;
                }
            }
            if item_rec(ctx, held_row(state))?.type_ == 2888 && proj_to_shoot == 1 {
                proj_to_shoot = 469;
            }
            let r = &mut state.record;
            if r.has_molten_quiver != 0 && proj_to_shoot == 1 {
                proj_to_shoot = 2;
                num += 2;
            }
            speed += item.shoot_speed;
            let arrow_launcher = s.use_ammo == AMMO_ARROW || s.use_ammo == AMMO_STAKE;
            if r.magic_quiver != 0 && arrow_launcher {
                knock_back *= 1.1;
                speed *= 1.1;
            }
            if r.acc_sharp_barb != 0 && ammo_set(&AMMO_IS_ARROW, item.ammo)? {
                let num2 = 1;
                num += num2;
            }
            if num > 0 {
                damage = damage.wrapping_add((num as f32 * weapon_damage_multiplier(r, &ammo)?) as i32);
            }
            if proj_to_shoot == 285 {
                let num3 = 1.25f32;
                damage = (damage as f32 * num3) as i32;
            }
            if ammo_set(&AMMO_IS_ARROW, item.ammo)? && r.archery != 0 && speed < 20.0 {
                speed *= 1.2;
                if speed > 20.0 {
                    speed = 20.0;
                }
            }
            knock_back += item.knock_back;
            if !dont_consume && mode != AMMO_CYCLING_NONE {
                let num4 = 120;
                r.ammo_cycling_cooldown = s.use_animation + num4;
                r.ammo_cycling_offset = r.ammo_cycling_offset.wrapping_add(1);
                if mode == AMMO_CYCLING_RANDOM {
                    r.ammo_cycling_offset = rng.next();
                }
            }
            let mut flag = dont_consume;
            let mut draw = |max: i32| rng.next_max(max).map_err(|_| PLAYER_ERR_RNG);
            if s.type_ == 3475 && draw(3)? != 0 {
                flag = true;
            }
            if s.type_ == 3930 && draw(2)? == 0 {
                flag = true;
            }
            if s.type_ == 3540 && draw(3)? != 0 {
                flag = true;
            }
            if s.type_ == 5134 && draw(3)? == 0 {
                flag = true;
            }
            if r.magic_quiver != 0 && arrow_launcher && draw(5)? == 0 {
                flag = true;
            }
            if r.ammo_box != 0 && draw(5)? == 0 {
                flag = true;
            }
            if r.ammo_potion != 0 && draw(5)? == 0 {
                flag = true;
            }
            if s.type_ == 1782 && draw(3)? == 0 {
                flag = true;
            }
            if s.type_ == 98 && draw(3)? == 0 {
                flag = true;
            }
            if s.type_ == 2270 && draw(2)? == 0 {
                flag = true;
            }
            if s.type_ == 533 && draw(2)? == 0 {
                flag = true;
            }
            if s.type_ == 1929 && draw(3)? != 0 {
                flag = true;
            }
            if s.type_ == 1553 && draw(3)? != 0 {
                flag = true;
            }
            if s.type_ == 434 && !item_use::item_animation_just_started(r) {
                flag = true;
            }
            if s.type_ == 4953 && r.item_animation > s.use_animation - 8 {
                flag = true;
            }
            if s.type_ == 3821 && draw(100)? < 69 {
                flag = true;
            }
            if r.huntress_ammo_cost90 != 0 && draw(10)? == 0 {
                flag = true;
            }
            if r.chloro_ammo_cost80 != 0 && draw(5)? == 0 {
                flag = true;
            }
            if r.ammo_cost80 != 0 && draw(5)? == 0 {
                flag = true;
            }
            if r.ammo_cost75 != 0 && draw(4)? == 0 {
                flag = true;
            }
            if ctx.input.has(PLAYER_WORLD_REMIX) && s.type_ == 1319 && draw(2)? == 0 {
                flag = true;
            }
            if proj_to_shoot == 85 && r.item_animation < r.item_animation_max - s.use_time {
                flag = true;
            }
            if (s.type_ == 779 || s.type_ == 5134) && r.item_animation < r.item_animation_max - s.use_time {
                flag = true;
            }
            if s.type_ == 5629 {
                flag = false;
            }
            let c = out(proj_to_shoot, speed, can_shoot, damage, knock_back, used_ammo_item_id)?;
            if !flag && item.consumable != 0 {
                item.stack -= 1;
                set_item(state, ctx, ammo_row, item)?;
                if item.stack <= 0 {
                    // Keep the outputs for the DONE after the CALL.
                    state.scratch = [proj_to_shoot, can_shoot as i32, damage, used_ammo_item_id, 0, 0, 0, 0];
                    state.scratch_f[0] = speed;
                    state.scratch_f[1] = knock_back;
                    return yield_at(state, 2, call(PLAYER_CALL_ITEM_TURN_TO_AIR).with_int(1, ammo_row));
                }
            }
            finish(state, c)
        }
        (2, Some(_)) => {
            let [proj, can_shoot, damage, used, ..] = state.scratch;
            let (speed, kb) = (state.scratch_f[0], state.scratch_f[1]);
            finish(state, OutWriter::done().int(proj).float(speed).bool(can_shoot != 0).int(damage).float(kb).int(used).build()?)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `GetSlowMagicUseTime(int originalTime)` (pristine 47511).
fn get_slow_magic_use_time(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let original = ArgReader::args(state).int()?;
    let value = if state.record.slow_magic_use == 0 { original } else { (item_use::slow_magic_multiplier() * original as f32) as i32 };
    let c = OutWriter::done().int(value).build()?;
    finish(state, c)
}

// HasUnityPotion / TakeUnityPotion / UnityTeleport (pristine 42710-42775) are called only by the team-teleport UI
// (`Main` 57133-57178) and `Player` 17208/17271 (not an ItemCheck entry): they stay managed.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};
    use super::super::u13_use::U13_S_QUERY;

    #[test]
    fn weapon_stats_ammo_and_mana_delay() {
        let mut items = item_table();
        items[0].record.melee = 1;
        items[0].record.use_ammo = 40; // arrows
        let record = PlayerRecord { melee_crit: 9, kb_glove: 1, kb_buff: 1, slow_magic_use: 1, ..PlayerRecord::default() };
        let facts = PlayerFacts::default();
        let input = PlayerWorldInput::default();
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_GET_WEAPON_CRIT, OutWriter::done().item(0).build().unwrap(), record, facts, input, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 9));
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_GET_WEAPON_KNOCKBACK, OutWriter::done().item(0).float(2.0).build().unwrap(), record, facts, input, &mut items);
        assert_eq!({ c.floats }[0], 6.0);
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_HAS_AMMO, OutWriter::done().item(0).bool(true).build().unwrap(), record, facts, input, &mut items);
        assert_eq!({ c.ints }[0], 0, "no arrows in the inventory");
        items[57].record.ammo = 40;
        items[57].record.stack = 3;
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_HAS_AMMO, OutWriter::done().item(0).bool(false).build().unwrap(), record, facts, input, &mut items);
        assert_eq!({ c.ints }[0], 1);
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_GET_SLOW_MAGIC_USE_TIME, OutWriter::done().int(10).build().unwrap(), record, facts, input, &mut items);
        assert_eq!({ c.ints }[0], 25);
        // Mana regeneration delay: a reflected CALL, then DONE.
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_APPLY_MANA_REGEN_DELAY, OutWriter::done().item(0).build().unwrap(), record, facts, input, &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_CALL, PLAYER_CALL_APPLY_MANA_REGENERATION_DELAY));
        let (status, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn weapon_damage_uses_the_class_multiplier() {
        let mut items = item_table();
        items[0].record.ranged = 1;
        items[0].record.use_ammo = 97; // bullets
        items[0].record.damage = 10;
        let record = PlayerRecord { ranged_damage: 1.2, bullet_damage: 1.5, ..PlayerRecord::default() };
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_GET_WEAPON_DAMAGE, OutWriter::done().item(0).build().unwrap(), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, (10.0f32 * (1.2f32 * 1.5) + 5e-6) as i32));
    }

    #[test]
    fn check_mana_pays_or_runs_out() {
        let mut items = item_table();
        let record = PlayerRecord { stat_mana: 20, mana_cost: 1.0, slow_magic_use: 1, ..PlayerRecord::default() };
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_CHECK_MANA, OutWriter::done().int(5).bool(true).bool(false).build().unwrap(), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { state.record.stat_mana }, { state.record.slow_magic_use }), (PLAYER_CMD_DONE, 1, 15, 0));
        // Not enough mana, no mana flower: ManaV2 empties the bar and slows magic use.
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_CHECK_MANA, OutWriter::done().int(50).bool(true).bool(false).build().unwrap(), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(({ c.ints }[0], { state.record.stat_mana }, { state.record.slow_magic_use }), (1, 0, 1));
    }

    #[test]
    fn potion_delay_and_life_mana() {
        let mut items = item_table();
        items[3].record.type_ = 28; // Lesser Healing Potion
        items[3].record.heal_life = 50;
        items[4].record.type_ = 110; // Mana Potion
        items[4].record.heal_mana = 100;
        let record = PlayerRecord { potion_delay_time: 3600, stat_life: 40, stat_life_max2: 100, stat_mana: 10, stat_mana_max2: 60, who_am_i: 0, ..PlayerRecord::default() };
        let input = PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() };
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_APPLY_POTION_DELAY, OutWriter::done().item(3).build().unwrap(), record, PlayerFacts::default(), input, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { state.record.potion_delay }), (PLAYER_CMD_CALL, PLAYER_CALL_ADD_BUFF, 21, 3600, 3600));
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        // Healing: HealEffect for the local player, no mana part.
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_APPLY_LIFE_AND_OR_MANA, OutWriter::done().item(3).build().unwrap(), record, PlayerFacts::default(), input, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { state.record.stat_life }), (PLAYER_CMD_PRESENTATION, super::u63_small::PRES_HEAL_EFFECT, 50, 90));
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        // Mana: capped, then mana sickness and ManaEffect.
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_APPLY_LIFE_AND_OR_MANA, OutWriter::done().item(4).build().unwrap(), record, PlayerFacts::default(), input, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { state.record.stat_mana }), (PLAYER_CMD_CALL, PLAYER_CALL_ADD_BUFF, 94, 60));
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_MANA_EFFECT, 100));
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn pick_ammo_consumes_and_turns_to_air() {
        let mut items = item_table();
        items[0].record.type_ = 39; // Wooden Bow
        items[0].record.use_ammo = 40;
        items[0].record.ranged = 1;
        items[54].record.type_ = 40; // Wooden Arrow
        items[54].record.ammo = 40;
        items[54].record.shoot = 1;
        items[54].record.damage = 5;
        items[54].record.shoot_speed = 3.0;
        items[54].record.knock_back = 0.5;
        items[54].record.consumable = 1;
        items[54].record.stack = 1;
        let record = PlayerRecord { ranged_damage: 1.0, ranged_mult_damage: 1.0, arrow_damage: 1.0, ..PlayerRecord::default() };
        let args = OutWriter::done().item(0).int(1).float(6.0).bool(false).int(10).float(1.0).bool(false).build().unwrap();
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_PICK_AMMO, args, record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_SERVICE, S_AMMO_CYCLING_MODE));
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_ITEM_TURN_TO_AIR, 54));
        assert_eq!({ items[54].record.stack }, 0);
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3]), (1, 1, 15, 40));
        assert_eq!(({ c.floats }[0], { c.floats }[1]), (9.0, 1.5));
    }

    #[test]
    fn can_use_walks_the_gate() {
        let mut items = item_table();
        items[0].record.type_ = 1; // a plain item
        items[0].record.mount_type = -1;
        let record = PlayerRecord { who_am_i: 0, ..PlayerRecord::default() };
        let input = PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() };
        let args = OutWriter::done().item(0).bool(false).build().unwrap();
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_CAN_USE, args, record, PlayerFacts::default(), input, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_SERVICE, S_GATE_FACTS, 0));
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_GET_TARGET_TILE_WITH_REVERSE_GRAVITY));
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 1));
        // TryStartUse continues to the fishing bobbers, whose false answer fails the use.
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_TRY_START_USE, args, record, PlayerFacts::default(), input, &mut items);
        let (_, state, _) = resume_items(&state, PlayerHostResult::default(), &mut items);
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_PULL_FISHING_BOBBERS, 0));
        let (_, _, c) = resume_items(&state, PlayerHostResult { bool_value: 1, ..PlayerHostResult::default() }, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 1));
        // noItems blocks it; a potion under potion sickness too.
        let blocked = PlayerRecord { no_items: 1, ..record };
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_CAN_USE, args, blocked, PlayerFacts::default(), input, &mut items);
        let (_, state, _) = resume_items(&state, PlayerHostResult::default(), &mut items);
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 0));
    }

    #[test]
    fn summon_check_and_dd2_payment() {
        let mut items = item_table();
        items[2].record.type_ = 3818; // a DD2 sentry staff: 10 crystals (none in the inventory: nothing to take, no CALL)
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_PAY_DD2_CRYSTALS_BEFORE_USE, OutWriter::done().item(2).build().unwrap(), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 0));
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_SUMMON_ITEM_CHECK, OutWriter::done().item(2).build().unwrap(), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 1));
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_TRY_APPLY_MANA_HEAT, OutWriter::done().float(0.1).float(20.0).build().unwrap(), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[1], { c.ints }[2], { state.record.latest_mana_potion_duration }), (PLAYER_CMD_CALL, 396, 1200, 1200.0));
    }

    /// The DD2 payment, native (ABI 39 part 2; it was CALL 532 per crystal). The pristine `ConsumeItem(3822, reverseOrder:
    /// true)` loop is transcribed as the reference: each call takes one from the highest matching stack (slot 57 down),
    /// and an emptied stack becomes air. Scenarios: stacks across slots, one stack emptied mid-payment, crystals only in the
    /// ammo and coin slots, a short supply (fewer crystals than the cost: the payment takes what there is), and the remix
    /// flag on and off. The payment is one entry run with no CALL.
    #[test]
    fn dd2_payment_is_native_and_equals_consumeitem() {
        // `SetDefaults(0)` on an emptied stack: the defaults table for type 0 (the same table the native env reads).
        fn pristine_consume(rows: &mut [ItemRecord], t: i32) {
            let fault = std::cell::Cell::new(0);
            let env = crate::item::world_native::NativeDefaults::new(false, &fault);
            for i in (0..SEARCH_SLOTS).rev() {
                if rows[i].stack > 0 && rows[i].type_ == t {
                    rows[i].stack -= 1;
                    if rows[i].stack <= 0 {
                        rows[i] = ItemRecord::new_item();
                        crate::item::defaults::apply_defaults(&mut rows[i], 0, &env).unwrap();
                    }
                    assert_eq!(fault.get(), 0);
                    return;
                }
            }
        }
        fn crystals(stacks: &[(usize, i32)]) -> Vec<PlayerItemRow> {
            let mut rows = item_table();
            for &(row, stack) in stacks {
                rows[row].record.type_ = ITEM_DD2_ENERGY_CRYSTAL;
                rows[row].record.stack = stack;
            }
            rows[2].record.type_ = 3818; // a DD2 sentry staff: the cost is read from its type
            rows[2].record.stack = 1;
            rows
        }
        // The registry count is set by the C# bridge at startup; the test sets the vanilla count (the same value).
        let _ = crate::item::registry::set_item_count(crate::item::defaults_table::VANILLA_ITEM_COUNT);
        let cost = required_dd2_crystals(3818);
        let scenarios = [
            crystals(&[(3, 4), (10, 6), (57, 2)]),
            crystals(&[(3, 4), (10, 6), (57, 2), (30, 9), (40, 1)]),
            crystals(&[(54, 3), (50, 5), (58, 9)]),
            crystals(&[(0, 1), (20, 20)]),
            crystals(&[(5, 2)]),
        ];
        for rows in scenarios {
            for remix in [false, true] {
                let mut expected: Vec<ItemRecord> = rows.iter().take(SEARCH_SLOTS).map(|r| r.record).collect();
                for _ in 0..cost {
                    pristine_consume(&mut expected, ITEM_DD2_ENERGY_CRYSTAL);
                }
                let mut input = PlayerWorldInput::default();
                if remix {
                    input.world_flags |= PLAYER_WORLD_REMIX;
                }
                let mut tab = rows.clone();
                let args = OutWriter::done().item(2).build().unwrap();
                let (_, _, c) = run_item_entry(PLAYER_ENTRY_PAY_DD2_CRYSTALS_BEFORE_USE, args, PlayerRecord::default(), PlayerFacts::default(), input, &mut tab);
                assert_eq!({ c.kind }, PLAYER_CMD_DONE, "no CALL: the payment is native");
                let got: Vec<ItemRecord> = tab.iter().take(SEARCH_SLOTS).map(|r| r.record).collect();
                assert_eq!(got, expected, "remix {remix}");
            }
        }
    }

    /// The DD2 crystal count, native (ABI 39; it was CALL 528). The pristine `CountItem` loop is transcribed here as the
    /// reference: stacks across slots, the ammo and coin slots (counted), the mouse slot (not counted), a full inventory,
    /// a zero stack (not counted) and an empty one; each with the stop-at values the gate uses (0 and the crystal cost).
    #[test]
    fn dd2_crystal_count_is_native_and_equals_countitem() {
        fn pristine_count(rows: &[PlayerItemRow], t: i32, stop: i32) -> i32 {
            let mut num = 0;
            for row in &rows[..58] {
                if row.record.stack > 0 && row.record.type_ == t {
                    num += row.record.stack;
                    if num >= stop {
                        return num;
                    }
                }
            }
            num
        }
        fn crystal(rows: &mut [PlayerItemRow], row: usize, stack: i32) {
            rows[row].record.type_ = ITEM_DD2_ENERGY_CRYSTAL;
            rows[row].record.stack = stack;
        }
        let mut scenarios = vec![item_table()];
        let mut stacked = item_table();
        crystal(&mut stacked, 3, 4);
        crystal(&mut stacked, 10, 6);
        crystal(&mut stacked, 57, 2);
        scenarios.push(stacked);
        let mut ammo_coin = item_table();
        crystal(&mut ammo_coin, 54, 3);
        crystal(&mut ammo_coin, 50, 5);
        crystal(&mut ammo_coin, 58, 9);
        scenarios.push(ammo_coin);
        let mut full = item_table();
        for row in 0..58 {
            crystal(&mut full, row, 1);
        }
        scenarios.push(full);
        let mut zero = item_table();
        crystal(&mut zero, 0, 0);
        scenarios.push(zero);
        let input = PlayerWorldInput::default();
        for mut rows in scenarios {
            let snapshot = rows.clone();
            let cells: &[std::cell::Cell<PlayerItemRow>] = std::cell::Cell::from_mut(&mut rows[..]).as_slice_of_cells();
            let ctx = PlayerContext { input: &input, players: &[], npcs: &[], projectiles: &[], items: cells };
            for stop in [0, 1, 10, 100] {
                assert_eq!(count_dd2_crystals(&ctx, stop), Ok(pristine_count(&snapshot, ITEM_DD2_ENERGY_CRYSTAL, stop)), "stop {stop}");
            }
        }
    }

    /// The DD2 gate runs its count in the pump: no CountItem CALL is emitted for a DD2 item while DD2 is ongoing.
    #[test]
    fn dd2_gate_never_calls_countitem() {
        let mut items = item_table();
        items[2].record.type_ = 3818; // a DD2 sentry staff: 10 crystals to use
        items[2].record.stack = 1;
        items[5].record.type_ = ITEM_DD2_ENERGY_CRYSTAL;
        items[5].record.stack = 4;
        let mut input = PlayerWorldInput::default();
        input.world_flags |= PLAYER_WORLD_DD2_ONGOING;
        let args = OutWriter::done().item(2).bool(false).build().unwrap();
        let (_, mut state, mut c) = run_item_entry(PLAYER_ENTRY_TRY_START_USE, args, PlayerRecord::default(), PlayerFacts::default(), input, &mut items);
        let mut steps = 0;
        while { c.kind } != PLAYER_CMD_DONE && steps < 200 {
            assert!(!({ c.kind } == PLAYER_CMD_CALL && { c.ints }[0] == PLAYER_CALL_COUNT_ITEM), "CountItem is native (ABI 39)");
            let (_, next, nc) = resume_items(&state, PlayerHostResult::default(), &mut items);
            state = next;
            c = nc;
            steps += 1;
        }
        let required = { state.scratch[6] };
        assert_eq!(required, 10, "the DD2 branch ran (required crystals in scratch 6)");
    }

    /// Runs the entry to DONE, answering each yield as the pristine world would (`answer`); returns the trace of the
    /// yielded commands (CALL ids, `PLAYER_CALL_ENTRY_BASE + entry` for nested entries, the service or presentation id)
    /// and the final state and command.
    fn quick_trace(
        first: (i32, Box<PlayerState>, PlayerCommand),
        items: &mut [PlayerItemRow],
        answer: &dyn Fn(&PlayerCommand) -> PlayerHostResult,
    ) -> (Vec<i32>, Box<PlayerState>, PlayerCommand) {
        let (_, mut state, mut c) = first;
        let mut trace = Vec::new();
        for _ in 0..40 {
            let kind = { c.kind };
            if kind == PLAYER_CMD_DONE {
                break;
            }
            trace.push({ c.ints }[0]);
            let host = answer(&c);
            let (_, s, n) = resume_items(&state, host, items);
            state = s;
            c = n;
        }
        (trace, state, c)
    }

    /// The pristine answers of the quick-mana trace: no pending inventory actions, TryStartUse true,
    /// `CanConsumeConsumableItem` true. (`useVoidBag()` is native since plan 70 8d2e B7: no host answer for it.)
    fn quick_answers() -> impl Fn(&PlayerCommand) -> PlayerHostResult {
        move |c: &PlayerCommand| {
            let mut h = PlayerHostResult::default();
            let id = { c.ints }[0];
            if { c.kind } == PLAYER_CMD_SERVICE && id == U13_S_QUERY {
                h.int_value = 0;
            } else if id == PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_TRY_START_USE {
                h.ints[0] = 1;
            } else if id == PLAYER_CALL_CAN_CONSUME_CONSUMABLE_ITEM {
                h.bool_value = 1;
            }
            h
        }
    }

    fn mana_flower_record() -> PlayerRecord {
        PlayerRecord { stat_mana: 10, mana_cost: 1.0, mana_flower: 1, ..PlayerRecord::default() }
    }

    fn mana_potion_row(items: &mut [PlayerItemRow], row: usize) {
        items[row].record.type_ = 110; // Mana Potion
        items[row].record.stack = 3;
        items[row].record.heal_mana = 100;
        items[row].record.potion = 1;
    }

    #[test]
    fn quick_mana_drinks_the_inventory_potion_natively() {
        let mut items = item_table();
        mana_potion_row(&mut items, 4);
        let first = run_item_entry(PLAYER_ENTRY_CHECK_MANA, OutWriter::done().int(50).bool(true).bool(false).build().unwrap(), mana_flower_record(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let (trace, state, c) = quick_trace(first, &mut items, &quick_answers());
        let nested = |e: i32| PLAYER_CALL_ENTRY_BASE + e;
        assert_eq!(trace, vec![U13_S_QUERY, nested(PLAYER_ENTRY_TRY_START_USE), P_QUICK_MANA_SOUND, nested(PLAYER_ENTRY_APPLY_POTION_DELAY), nested(PLAYER_ENTRY_APPLY_LIFE_AND_OR_MANA)]); // no CALL 538: CanConsumeConsumableItem is inline
        // The stack went 3 -> 2 (no TurnToAir) and the row is dirty; CheckMana then finished with the ManaV2 empty bar.
        assert_eq!({ state.item_dirty } & (1 << 4), 1 << 4);
        assert_eq!(({ c.kind }, { c.ints }[0], { state.record.stat_mana }, { state.record.slow_magic_use }), (PLAYER_CMD_DONE, 1, 0, 1));
    }

    #[test]
    fn quick_mana_with_no_potion_and_no_void_bag_does_nothing() {
        let mut items = item_table();
        let first = run_item_entry(PLAYER_ENTRY_CHECK_MANA, OutWriter::done().int(50).bool(true).bool(false).build().unwrap(), mana_flower_record(), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let (trace, state, c) = quick_trace(first, &mut items, &quick_answers());
        assert_eq!(trace, vec![U13_S_QUERY]);
        assert_eq!(({ c.kind }, { c.ints }[0], { state.record.stat_mana }), (PLAYER_CMD_DONE, 1, 0));
    }

    // The void-bag tests each own one bank slot (the chest store is process-global and the tests run in parallel).


    fn void_bag_row(items: &mut [PlayerItemRow], row: usize) {
        items[row].record.type_ = ITEM_VOID_BAG;
        items[row].record.stack = 1;
    }

    fn void_record(slot: i32) -> PlayerRecord {
        PlayerRecord { who_am_i: slot, ..mana_flower_record() }
    }

    /// A bank of 40 rows, every row air except the rows in `rows` (a record each).
    fn bank_with(rows: &[(usize, ItemRecord)]) -> Vec<ItemRecord> {
        let mut bank = vec![ItemRecord::default(); 40];
        for (i, r) in rows {
            bank[*i] = *r;
        }
        bank
    }

    fn bank_potion(stack: i32) -> ItemRecord {
        ItemRecord { type_: 110, stack, heal_mana: 100, potion: 1, ..ItemRecord::default() }
    }

    #[test]
    fn quick_mana_void_bag_with_a_bank_candidate_is_declined_to_the_managed_quick_mana() {
        let mut items = item_table();
        void_bag_row(&mut items, 10);
        crate::chest_store::test_set_bank(251, BANK_VOID, &bank_with(&[(7, bank_potion(3))]));
        let first = run_item_entry(PLAYER_ENTRY_CHECK_MANA, OutWriter::done().int(50).bool(true).bool(false).build().unwrap(), void_record(251), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let (trace, _, c) = quick_trace(first, &mut items, &quick_answers());
        assert_eq!(trace, vec![U13_S_QUERY, PLAYER_CALL_QUICK_MANA]);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 1));
        crate::chest_store::test_clear_bank(251, BANK_VOID);
    }

    #[test]
    fn quick_mana_void_bag_with_an_empty_bank_ends_natively() {
        let mut items = item_table();
        void_bag_row(&mut items, 10);
        crate::chest_store::test_set_bank(250, BANK_VOID, &bank_with(&[]));
        let first = run_item_entry(PLAYER_ENTRY_CHECK_MANA, OutWriter::done().int(50).bool(true).bool(false).build().unwrap(), void_record(250), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let (trace, state, c) = quick_trace(first, &mut items, &quick_answers());
        assert_eq!(trace, vec![U13_S_QUERY]);
        assert_eq!(({ c.kind }, { c.ints }[0], { state.record.stat_mana }), (PLAYER_CMD_DONE, 1, 0));
        crate::chest_store::test_clear_bank(250, BANK_VOID);
    }

    #[test]
    fn quick_mana_void_bag_with_a_bank_candidate_under_mana_sickness_ends_natively() {
        // The potion delay makes a potion no candidate (pristine `potionDelay == 0 || !item.potion`).
        let mut items = item_table();
        void_bag_row(&mut items, 10);
        crate::chest_store::test_set_bank(249, BANK_VOID, &bank_with(&[(7, bank_potion(3))]));
        let record = PlayerRecord { potion_delay: 60, ..void_record(249) };
        let first = run_item_entry(PLAYER_ENTRY_CHECK_MANA, OutWriter::done().int(50).bool(true).bool(false).build().unwrap(), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let (trace, _, c) = quick_trace(first, &mut items, &quick_answers());
        assert_eq!(trace, vec![U13_S_QUERY]);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        crate::chest_store::test_clear_bank(249, BANK_VOID);
    }

    #[test]
    fn quick_mana_bank_candidate_without_a_void_bag_ends_natively() {
        let mut items = item_table();
        crate::chest_store::test_set_bank(248, BANK_VOID, &bank_with(&[(7, bank_potion(3))]));
        let first = run_item_entry(PLAYER_ENTRY_CHECK_MANA, OutWriter::done().int(50).bool(true).bool(false).build().unwrap(), void_record(248), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let (trace, _, c) = quick_trace(first, &mut items, &quick_answers());
        assert_eq!(trace, vec![U13_S_QUERY]);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        crate::chest_store::test_clear_bank(248, BANK_VOID);
    }

    #[test]
    fn quick_mana_void_bag_with_no_bank_entry_is_declined_to_the_managed_quick_mana() {
        // The store has no entry for the bank: the rows are unknown, so the managed body decides.
        let mut items = item_table();
        void_bag_row(&mut items, 10);
        crate::chest_store::test_clear_bank(247, BANK_VOID);
        let first = run_item_entry(PLAYER_ENTRY_CHECK_MANA, OutWriter::done().int(50).bool(true).bool(false).build().unwrap(), void_record(247), PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let (trace, _, _) = quick_trace(first, &mut items, &quick_answers());
        assert_eq!(trace, vec![U13_S_QUERY, PLAYER_CALL_QUICK_MANA]);
    }

    #[test]
    fn quick_mana_is_blocked_by_mana_sickness() {
        let mut items = item_table();
        mana_potion_row(&mut items, 4);
        let record = PlayerRecord { mana_potion_delay: 300, ..mana_flower_record() };
        let first = run_item_entry(PLAYER_ENTRY_CHECK_MANA, OutWriter::done().int(50).bool(true).bool(false).build().unwrap(), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        let (trace, _, c) = quick_trace(first, &mut items, &quick_answers());
        assert_eq!(trace, vec![U13_S_QUERY]);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn quick_mana_dismounts_first_for_a_mount_that_dismounts_on_item_use() {
        let mut items = item_table();
        mana_potion_row(&mut items, 4);
        let facts = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, mount_type: 55, ..PlayerFacts::default() };
        assert!(mount_dismounts_on_item_use(55) && !mount_dismounts_on_item_use(7));
        let first = run_item_entry(PLAYER_ENTRY_CHECK_MANA, OutWriter::done().int(50).bool(true).bool(false).build().unwrap(), mana_flower_record(), facts, PlayerWorldInput::default(), &mut items);
        let (trace, _, _) = quick_trace(first, &mut items, &quick_answers());
        let nested = |e: i32| PLAYER_CALL_ENTRY_BASE + e;
        assert_eq!(trace, vec![U13_S_QUERY, nested(PLAYER_ENTRY_TRY_START_USE), PLAYER_CALL_MOUNT_TRY_EARLY_DISMOUNT, P_QUICK_MANA_SOUND, nested(PLAYER_ENTRY_APPLY_POTION_DELAY), nested(PLAYER_ENTRY_APPLY_LIFE_AND_OR_MANA)]); // no CALL 538: CanConsumeConsumableItem is inline
    }

}
