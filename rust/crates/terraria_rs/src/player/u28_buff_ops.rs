//! ABI 34 unit 28 `buff_ops`. **Partly ported**: `AddBuff`, `DelBuff`, `ClearBuff`, `FindBuffIndex`, `CountBuffs`, `UpdateProjectileCaches`, `ResetProjectileCaches`, `UpdateImmunity`, `AdjustRemainingPotionSickness` (admitted per entry).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_ADD_BUFF` (448): `AddBuff(int type, int time, bool fromNetPvP = false)` (**ported**)
//! * `PLAYER_ENTRY_DEL_BUFF` (449): `DelBuff(int b)` (**ported**)
//! * `PLAYER_ENTRY_CLEAR_BUFF` (450): `ClearBuff(int type)` (**ported**)
//! * `PLAYER_ENTRY_FIND_BUFF_INDEX` (451): `FindBuffIndex(int type) -> int` (**ported**)
//! * `PLAYER_ENTRY_COUNT_BUFFS` (452): `CountBuffs() -> int` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_HUNGER_BUFFS` (453): `UpdateHungerBuffs()`
//! * `PLAYER_ENTRY_TRY_TO_RESET_HUNGER` (454): `TryToResetHungerToNeutral()`
//! * `PLAYER_ENTRY_UPDATE_STARVING_STATE` (455): `UpdateStarvingState(bool withEmote)`
//! * `PLAYER_ENTRY_UPDATE_PROJECTILE_CACHES` (456): `UpdateProjectileCaches(int i)` (**ported**)
//! * `PLAYER_ENTRY_RESET_PROJECTILE_CACHES` (457): `ResetProjectileCaches()` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_IMMUNITY` (458): `UpdateImmunity()` (**ported**)
//! * `PLAYER_ENTRY_ADJUST_POTION_SICKNESS` (459): `AdjustRemainingPotionSickness()` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_ABIGAIL_STATUS` (460): `UpdateAbigailStatus()`
//! * `PLAYER_ENTRY_UPDATE_STORM_TIGER_STATUS` (461): `UpdateStormTigerStatus()`
//!
//! Source (pristine Player.cs, ~560 lines): FindBuffIndex 5239-5253, AddBuff 5255-5290 and its helpers 5292-5441, DelBuff 5443-5462, ClearBuff 5464-5473, CountBuffs 5475-5486 (these in `player/buffs.rs`), TryToResetHungerToNeutral 12169-12184, UpdateHungerBuffs 12186-12238, UpdateStarvingState 12240-12270, UpdateProjectileCaches 12272-12303, ResetProjectileCaches 12305-12313, FindNewestAI_164Minion 12348-12360, UpdateAbigailStatus 12362-12381, UpdateStormTigerStatus 12383-12423, GetDesiredStormTigerMinionRank 12425-12442, UpdateImmunity 18970-19008, AdjustRemainingPotionSickness 29189-29202.
//!
//! Ids: presentation and service `player_unit_id(28, 0..=999)` = 228000..=228999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit28BuffOps.cs` (`PresentationUnit28` / `ServiceUnit28`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_ADD_BUFF | PLAYER_ENTRY_DEL_BUFF | PLAYER_ENTRY_CLEAR_BUFF | PLAYER_ENTRY_FIND_BUFF_INDEX | PLAYER_ENTRY_COUNT_BUFFS | PLAYER_ENTRY_UPDATE_PROJECTILE_CACHES | PLAYER_ENTRY_RESET_PROJECTILE_CACHES | PLAYER_ENTRY_UPDATE_IMMUNITY | PLAYER_ENTRY_ADJUST_POTION_SICKNESS)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_ADD_BUFF => add_buff(state, host, ctx, rng),
        PLAYER_ENTRY_DEL_BUFF => del_buff(state, host, ctx, rng),
        PLAYER_ENTRY_CLEAR_BUFF => clear_buff(state, host, ctx, rng),
        PLAYER_ENTRY_FIND_BUFF_INDEX => find_buff_index(state, host, ctx, rng),
        PLAYER_ENTRY_COUNT_BUFFS => count_buffs(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_HUNGER_BUFFS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_TRY_TO_RESET_HUNGER => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_STARVING_STATE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_PROJECTILE_CACHES => update_projectile_caches(state, host, ctx, rng),
        PLAYER_ENTRY_RESET_PROJECTILE_CACHES => reset_projectile_caches(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_IMMUNITY => update_immunity(state, host, ctx, rng),
        PLAYER_ENTRY_ADJUST_POTION_SICKNESS => adjust_potion_sickness(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_ABIGAIL_STATUS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_STORM_TIGER_STATUS => Err(PLAYER_ERR_NOT_ADMITTED),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Ported entries (N34-001). The buff-list operations themselves are `player/buffs.rs` (shared: every unit calls them
// inline).

/// `AddBuff(int type, int time, bool fromNetPvP)` (pristine 5255): `buffs::add_buff`; its only host effect (a remote
/// client's PvP forward, NET_SEND 55) is yielded.
fn add_buff(state: &mut PlayerState, host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let mut a = ArgReader::args(state);
            let (t, time, from_net_pvp) = (a.int()?, a.int()?, a.bool()?);
            let input = state.input;
            match buffs::add_buff(&mut state.record, &input, t, time, from_net_pvp)? {
                Some(c) => yield_at(state, 1, c),
                None => finish(state, done()),
            }
        }
        (1, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `DelBuff(int b)` (pristine 5443).
fn del_buff(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let b = ArgReader::args(state).int()?;
    buffs::del_buff(&mut state.record, b)?;
    finish(state, done())
}

/// `ClearBuff(int type)` (pristine 5464).
fn clear_buff(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let t = ArgReader::args(state).int()?;
    buffs::clear_buff(&mut state.record, t)?;
    finish(state, done())
}

/// `FindBuffIndex(int type)` (pristine 5239).
fn find_buff_index(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let t = ArgReader::args(state).int()?;
    let k = buffs::find_buff_index(&state.record, t)?;
    finish(state, OutWriter::done().int(k).build()?)
}

/// `CountBuffs()` (pristine 5475).
fn count_buffs(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let n = buffs::count_buffs(&state.record);
    finish(state, OutWriter::done().int(n).build()?)
}

/// `UpdateProjectileCaches(int i)` (pristine 12272): over the context's projectile rows (the host repacks them before
/// this entry, so they are live).
fn update_projectile_caches(state: &mut PlayerState, _host: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let i = ArgReader::args(state).int()?;
    let r = &mut state.record;
    let mut counts = r.owned_projectile_counts;
    for j in 0..PROJECTILE_SLOTS as i32 {
        let p = ctx.projectile(j).ok_or(PLAYER_ERR_TABLE)?;
        if p.active == 0 || p.owner != i {
            continue;
        }
        let slot = usize::try_from(p.projectile_type).ok().and_then(|t| counts.get_mut(t)).ok_or(PLAYER_ERR_TABLE)?;
        *slot = slot.wrapping_add(1);
        match p.projectile_type {
            831 => {
                if r.highest_storm_tiger_gem_original_damage < p.original_damage {
                    r.highest_storm_tiger_gem_original_damage = p.original_damage;
                }
            }
            970 => {
                if r.highest_abigail_counter_original_damage < p.original_damage {
                    r.highest_abigail_counter_original_damage = p.original_damage;
                }
            }
            _ => {}
        }
    }
    r.owned_projectile_counts = counts;
    finish(state, done())
}

/// `ResetProjectileCaches()` (pristine 12305).
fn reset_projectile_caches(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    r.highest_storm_tiger_gem_original_damage = 0;
    r.highest_abigail_counter_original_damage = 0;
    let mut counts = r.owned_projectile_counts;
    counts.iter_mut().for_each(|c| *c = 0);
    r.owned_projectile_counts = counts;
    finish(state, done())
}

/// `UpdateImmunity()` (pristine 18970).
fn update_immunity(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    if r.immune != 0 {
        r.immune_time -= 1;
        if r.immune_time <= 0 {
            r.immune = 0;
            r.immune_no_blink = 0;
        }
        if r.immune_no_blink != 0 {
            r.immune_alpha = 0;
        } else {
            r.immune_alpha += r.immune_alpha_direction * 50;
            if r.immune_alpha <= 50 {
                r.immune_alpha_direction = 1;
            } else if r.immune_alpha >= 205 {
                r.immune_alpha_direction = -1;
            }
        }
    } else {
        r.immune_alpha = 0;
    }
    let mut cooldowns = r.hurt_cooldowns;
    for c in cooldowns.iter_mut() {
        if *c > 0 {
            *c -= 1;
        }
    }
    r.hurt_cooldowns = cooldowns;
    finish(state, done())
}

/// `AdjustRemainingPotionSickness()` (pristine 29189); `PhilosopherStoneDurationMultiplier` is 0.75f (pristine 2389).
fn adjust_potion_sickness(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    if state.record.who_am_i == state.input.my_player {
        let num = buffs::find_buff_index(&state.record, 21)?;
        if num != -1 {
            let mut num2 = state.record.buff_time_at(num) as f32;
            let multiplier = 0.75f32;
            num2 = if state.record.p_stone == 0 { num2 / multiplier } else { num2 * multiplier };
            buffs::set_buff_time(&mut state.record, num, num2 as i32)?;
        }
    }
    finish(state, done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{resume, run_entry};

    #[test]
    fn buff_ops_entries_run_natively() {
        buffs::tests::install_test_table();
        let input = PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() };
        let args = PlayerCommand { ints: [2, 600, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let (status, state, c) = run_entry(PLAYER_ENTRY_ADD_BUFF, args, PlayerRecord::default(), PlayerFacts::default(), input);
        assert_eq!((status, { c.kind }, state.record.buff_type_at(0), state.record.buff_time_at(0)), (0, PLAYER_CMD_DONE, 2, 600));
        let args = PlayerCommand { ints: [2, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let (status, _, c) = run_entry(PLAYER_ENTRY_FIND_BUFF_INDEX, args, state.record, PlayerFacts::default(), input);
        assert_eq!((status, { c.ints }[0]), (0, 0));
        // A remote client forwards a PvP buff (NET_SEND), then finishes.
        let client = PlayerWorldInput { net_mode: 1, my_player: 4, ..input };
        let args = PlayerCommand { ints: [20, 60, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let (status, state, c) = run_entry(PLAYER_ENTRY_ADD_BUFF, args, PlayerRecord::default(), PlayerFacts::default(), client);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_NET_SEND));
        let (status, _, c) = resume(&state, PlayerHostResult::default());
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn immunity_ticks_and_potion_sickness_scales() {
        buffs::tests::install_test_table();
        let input = PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() };
        let r = PlayerRecord { immune: 1, immune_time: 1, immune_alpha: 30, immune_alpha_direction: 1, hurt_cooldowns: [2, 0, 1, 0, 0, 0], ..PlayerRecord::default() };
        let (status, state, _) = run_entry(PLAYER_ENTRY_UPDATE_IMMUNITY, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!((status, state.record.immune, state.record.immune_alpha, state.record.immune_alpha_direction, { state.record.hurt_cooldowns }), (0, 0, 80, 1, [1, 0, 0, 0, 0, 0]));
        let mut r = PlayerRecord { p_stone: 1, ..PlayerRecord::default() };
        buffs::set_buff_type(&mut r, 0, 21).unwrap();
        buffs::set_buff_time(&mut r, 0, 3600).unwrap();
        let (status, state, _) = run_entry(PLAYER_ENTRY_ADJUST_POTION_SICKNESS, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!((status, state.record.buff_time_at(0)), (0, 2700));
        let mut counts = r.owned_projectile_counts;
        counts[5] = 3;
        let r = PlayerRecord { owned_projectile_counts: counts, highest_abigail_counter_original_damage: 9, ..PlayerRecord::default() };
        let (status, state, _) = run_entry(PLAYER_ENTRY_RESET_PROJECTILE_CACHES, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!((status, { state.record.owned_projectile_counts }[5], state.record.highest_abigail_counter_original_damage), (0, 0, 0));
    }
}
