//! ABI 33 unit 13 `use`. **Partly ported**: `ApplyReuseDelay` and `TryAllowingItemReuse` (admitted per entry).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_ITEM_CHECK_WRAPPED` (208): `ItemCheckWrapped(int i)`
//! * `PLAYER_ENTRY_ITEM_CHECK` (209): `ItemCheck()`
//! * `PLAYER_ENTRY_HANDLE_MOUNT` (210): `ItemCheck_HandleMount()`
//! * `PLAYER_ENTRY_AUTO_REUSE_LOGIC` (211): `ItemCheck_AutoReuseLogic(Item sItem)`
//! * `PLAYER_ENTRY_HACK_HOLD_STYLES` (212): `ItemCheck_HackHoldStyles(Item sItem)`
//! * `PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE` (213): `TryAllowingItemReuse(Item sItem)`
//! * `PLAYER_ENTRY_APPLY_REUSE_DELAY` (214): `ApplyReuseDelay()`
//! * `PLAYER_ENTRY_START_ACTUAL_USE` (215): `ItemCheck_StartActualUse(Item sItem)`
//! * `PLAYER_ENTRY_ANIMATE_AND_GET_ITEM_FRAME` (216): `AnimatePlayerAndGetItemFrame(float mountOffset, Item sItem) -> Rectangle`
//! * `PLAYER_ENTRY_MANAGE_RIGHT_CLICK_FEATURES` (217): `ItemCheck_ManageRightClickFeatures()`
//! * `PLAYER_ENTRY_TRY_TOGGLING_SHIELD` (218): `TryTogglingShield(bool shouldGuard)`
//! * `PLAYER_ENTRY_CHANGE_DIR` (219): `ChangeDir(int dir)`
//! * `PLAYER_ENTRY_START_CHANNELING_ITEM` (220): `StartChanneling(Item item)`
//! * `PLAYER_ENTRY_TRY_UPDATE_CHANNEL` (221): `TryUpdateChannel(Projectile projectile)`
//! * `PLAYER_ENTRY_TRY_CANCEL_CHANNEL` (222): `TryCancelChannel(Projectile projectile)`
//! * `PLAYER_ENTRY_TRY_USING_FOXSPARKS_ABILITY` (223): `TryUsingFoxsparksAbility(bool normalFoxparks) -> bool`
//!
//! Source (pristine Player.cs, ~1288 lines): ItemCheckWrapped 32104-32147, ItemCheck 43007-43763, ItemCheck_HandleMount 53651-53679, ItemCheck_AutoReuseLogic 53605-53631, ItemCheck_HackHoldStyles 53570-53603, TryAllowingItemReuse 53633-53649, ApplyReuseDelay 53563-53568, ItemCheck_StartActualUse 52377-52419, AnimatePlayerAndGetItemFrame 43790-43805, TryUsingFoxsparksAbility 43765-43788, ItemCheck_ManageRightClickFeatures 31831-32009, ItemCheck_ManageRightClickFeatures_ShieldRaise 32011-32045, TryTogglingShield 32047-32070, ChangeDir 42498-42523, StartChanneling 53681-53685, StartChanneling 53687-53697, TryUpdateChannel 53699-53702, TryCancelChannel 53704-53710.
//!
//! Ids: presentation and service `player_unit_id(13, 0..=999)` = 213000..=213999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit13Use.cs` (`PresentationUnit13` / `ServiceUnit13`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_APPLY_REUSE_DELAY | PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (host, ctx, rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_ITEM_CHECK_WRAPPED => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_ITEM_CHECK => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_HANDLE_MOUNT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_AUTO_REUSE_LOGIC => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_HACK_HOLD_STYLES => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE => try_allowing_item_reuse(state, ctx),
        PLAYER_ENTRY_APPLY_REUSE_DELAY => apply_reuse_delay(state),
        PLAYER_ENTRY_START_ACTUAL_USE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_ANIMATE_AND_GET_ITEM_FRAME => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_MANAGE_RIGHT_CLICK_FEATURES => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TRY_TOGGLING_SHIELD => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_CHANGE_DIR => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_START_CHANNELING_ITEM => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TRY_UPDATE_CHANNEL => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TRY_CANCEL_CHANNEL => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TRY_USING_FOXSPARKS_ABILITY => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `ApplyReuseDelay()` (pristine 53563).
fn apply_reuse_delay(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    r.item_animation = r.reuse_delay;
    r.item_time = r.reuse_delay;
    r.reuse_delay = 0;
    finish(state, done())
}

/// `TryAllowingItemReuse(Item sItem)` (pristine 53633).
fn try_allowing_item_reuse(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = ArgReader::args(state).item()?;
    let item = ctx.item(row).ok_or(PLAYER_ERR_TABLE)?;
    let s = item.record;
    let r = &mut state.record;
    let mut flag = false;
    if r.auto_reuse_glove != 0 {
        flag |= s.melee != 0 && s.type_ != 3030;
        flag |= s.summon != 0 && item.set(PLAYER_ITEM_SET_SUMMONER_WEAPON_SCALES_WITH_ATTACK_SPEED);
    }
    if (r.stress_ball != 0 || r.auto_reuse_all_weapons != 0) && s.damage > 0 && (s.channel == 0 || r.channel == 0) {
        flag = true;
    }
    if flag {
        r.release_use_item = 1;
    }
    finish(state, done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, run_item_entry};

    #[test]
    fn reuse_delay_and_reuse_permission() {
        let mut items = item_table();
        let mut record = PlayerRecord { reuse_delay: 7, ..PlayerRecord::default() };
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_APPLY_REUSE_DELAY, PlayerCommand::default(), record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!(({ state.record.item_animation }, { state.record.item_time }, { state.record.reuse_delay }), (7, 7, 0));
        // A melee weapon with the glove allows reuse; the Valkyrie Yoyo (3030) does not.
        items[3].record.melee = 1;
        items[3].record.type_ = 3029;
        record.auto_reuse_glove = 1;
        let args = OutWriter::done().item(3).build().unwrap();
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE, args, record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!({ state.record.release_use_item }, 1);
        items[3].record.type_ = 3030;
        let (_, state, _) = run_item_entry(PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE, args, record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!({ state.record.release_use_item }, 0);
        // A row that maps no item is a table error (the host runs the entry managed).
        let args = OutWriter::done().item(PLAYER_ITEM_ROW_LOOSE_0).build().unwrap();
        let (status, _, _) = run_item_entry(PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE, args, record, PlayerFacts::default(), PlayerWorldInput::default(), &mut items);
        assert_eq!(status, PLAYER_ERR_TABLE);
        assert!(admits(PLAYER_ENTRY_APPLY_REUSE_DELAY) && admits(PLAYER_ENTRY_TRY_ALLOWING_ITEM_REUSE) && !admits(PLAYER_ENTRY_ITEM_CHECK));
    }
}
