//! ABI 33 unit 14 `gate`. **Partly ported**: `ItemCheck_ApplyManaRegenDelay`, `GetWeaponKnockback`, `GetWeaponCrit`,
//! `HasAmmo` and `GetSlowMagicUseTime` (admitted per entry).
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

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_APPLY_MANA_REGEN_DELAY | PLAYER_ENTRY_GET_WEAPON_KNOCKBACK | PLAYER_ENTRY_GET_WEAPON_CRIT | PLAYER_ENTRY_HAS_AMMO | PLAYER_ENTRY_GET_SLOW_MAGIC_USE_TIME)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (host, ctx, rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_TRY_START_USE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CAN_USE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CHECK_MANA => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_APPLY_MANA_REGEN_DELAY => apply_mana_regen_delay(state, host, ctx),
        PLAYER_ENTRY_APPLY_POTION_DELAY => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_APPLY_LIFE_AND_OR_MANA => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_GET_WEAPON_KNOCKBACK => get_weapon_knockback(state, ctx),
        PLAYER_ENTRY_GET_WEAPON_CRIT => get_weapon_crit(state, ctx),
        PLAYER_ENTRY_GET_WEAPON_DAMAGE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_HAS_AMMO => has_ammo(state, ctx),
        PLAYER_ENTRY_PICK_AMMO => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_PAY_DD2_CRYSTALS_BEFORE_USE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_SUMMON_ITEM_CHECK => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TRY_APPLY_MANA_HEAT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_GET_SLOW_MAGIC_USE_TIME => get_slow_magic_use_time(state),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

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

/// `HasAmmo(Item sItem, bool canUse)` (pristine 54160): inventory slots 0..58 of the item table.
fn has_ammo(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let row = a.item()?;
    let mut can_use = a.bool()?;
    let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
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
    let c = OutWriter::done().bool(can_use).build()?;
    finish(state, c)
}

/// `GetSlowMagicUseTime(int originalTime)` (pristine 47511).
fn get_slow_magic_use_time(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let original = ArgReader::args(state).int()?;
    let value = if state.record.slow_magic_use == 0 { original } else { (item_use::slow_magic_multiplier() * original as f32) as i32 };
    let c = OutWriter::done().int(value).build()?;
    finish(state, c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};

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
}
