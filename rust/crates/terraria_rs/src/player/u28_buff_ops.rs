//! ABI 34 unit 28 `buff_ops`. **Partly ported**: `AddBuff`, `DelBuff`, `ClearBuff`, `FindBuffIndex`, `CountBuffs`, `UpdateProjectileCaches`, `ResetProjectileCaches`, `UpdateImmunity`, `AdjustRemainingPotionSickness` (admitted per entry).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_ADD_BUFF` (448): `AddBuff(int type, int time, bool fromNetPvP = false)` (**ported**)
//! * `PLAYER_ENTRY_DEL_BUFF` (449): `DelBuff(int b)` (**ported**)
//! * `PLAYER_ENTRY_CLEAR_BUFF` (450): `ClearBuff(int type)` (**ported**)
//! * `PLAYER_ENTRY_FIND_BUFF_INDEX` (451): `FindBuffIndex(int type) -> int` (**ported**)
//! * `PLAYER_ENTRY_COUNT_BUFFS` (452): `CountBuffs() -> int` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_HUNGER_BUFFS` (453): `UpdateHungerBuffs()` (**ported**)
//! * `PLAYER_ENTRY_TRY_TO_RESET_HUNGER` (454): `TryToResetHungerToNeutral()` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_STARVING_STATE` (455): `UpdateStarvingState(bool withEmote)` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_PROJECTILE_CACHES` (456): `UpdateProjectileCaches(int i)` (**ported**)
//! * `PLAYER_ENTRY_RESET_PROJECTILE_CACHES` (457): `ResetProjectileCaches()` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_IMMUNITY` (458): `UpdateImmunity()` (**ported**)
//! * `PLAYER_ENTRY_ADJUST_POTION_SICKNESS` (459): `AdjustRemainingPotionSickness()` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_ABIGAIL_STATUS` (460): `UpdateAbigailStatus()` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_STORM_TIGER_STATUS` (461): `UpdateStormTigerStatus()` (**ported**)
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
    ADMITTED || matches!(entry, PLAYER_ENTRY_ADD_BUFF | PLAYER_ENTRY_DEL_BUFF | PLAYER_ENTRY_CLEAR_BUFF | PLAYER_ENTRY_FIND_BUFF_INDEX | PLAYER_ENTRY_COUNT_BUFFS | PLAYER_ENTRY_UPDATE_PROJECTILE_CACHES | PLAYER_ENTRY_RESET_PROJECTILE_CACHES | PLAYER_ENTRY_UPDATE_IMMUNITY | PLAYER_ENTRY_ADJUST_POTION_SICKNESS | PLAYER_ENTRY_UPDATE_HUNGER_BUFFS | PLAYER_ENTRY_TRY_TO_RESET_HUNGER | PLAYER_ENTRY_UPDATE_STARVING_STATE | PLAYER_ENTRY_UPDATE_ABIGAIL_STATUS | PLAYER_ENTRY_UPDATE_STORM_TIGER_STATUS)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_ADD_BUFF => add_buff(state, host, ctx, rng),
        PLAYER_ENTRY_DEL_BUFF => del_buff(state, host, ctx, rng),
        PLAYER_ENTRY_CLEAR_BUFF => clear_buff(state, host, ctx, rng),
        PLAYER_ENTRY_FIND_BUFF_INDEX => find_buff_index(state, host, ctx, rng),
        PLAYER_ENTRY_COUNT_BUFFS => count_buffs(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_HUNGER_BUFFS => update_hunger_buffs(state, host, ctx, rng),
        PLAYER_ENTRY_TRY_TO_RESET_HUNGER => try_to_reset_hunger(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_STARVING_STATE => update_starving_state(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_PROJECTILE_CACHES => update_projectile_caches(state, host, ctx, rng),
        PLAYER_ENTRY_RESET_PROJECTILE_CACHES => reset_projectile_caches(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_IMMUNITY => update_immunity(state, host, ctx, rng),
        PLAYER_ENTRY_ADJUST_POTION_SICKNESS => adjust_potion_sickness(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_ABIGAIL_STATUS => update_abigail_status(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_STORM_TIGER_STATUS => update_storm_tiger_status(state, host, ctx, rng),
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

// ---------------------------------------------------------------------------------------------------------------------
// Integration gate I2 (N34-002): the hunger, starving and projectile-owner statuses. Each managed statement is native
// (record writes, reads of the projectile rows) or a CALL: the local emote and the Hungry sound (presentation), the
// projectile kill (CALL 626), the projectile spawn from a projectile's source (CALL 633) and its localAI[0] write (CALL
// 634). A pristine NullReferenceException (FindNewestAI_164Minion finds no owned minion) is CALL 630.

/// The Hunger / Starving duration: `Main.remixWorld && Main.dontStarveWorld` ? 28800 : 18000.
fn hunger_time(ctx: &PlayerContext) -> i32 {
    if ctx.input.has(PLAYER_WORLD_DONT_STARVE) && ctx.input.has(PLAYER_WORLD_REMIX) { 28800 } else { 18000 }
}

/// `AddBuff(type, time)` with the default `fromNetPvP = false`. Returns the yielded NET_SEND when the buff forwards (none
/// on the local player, but the command is yielded regardless so the entry stays whole).
fn add_buff_default(state: &mut PlayerState, ctx: &PlayerContext, t: i32, time: i32, resume: u16) -> Result<Option<PlayerCommand>, i32> {
    match buffs::add_buff(&mut state.record, ctx.input, t, time, false)? {
        Some(c) => Ok(Some(yield_at(state, resume, c)?)),
        None => Ok(None),
    }
}

/// `UpdateHungerBuffs()` (pristine 12186). Phases: 0 prologue, 1 loop head, 2 branch on buffType, 9 next slot, 10..12
/// buffType 332, 20..24 buffType 333, 30 buffType 334.
fn update_hunger_buffs(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = host;
    let dont_starve = ctx.input.has(PLAYER_WORLD_DONT_STARVE);
    let mut p = state.phase;
    loop {
        match p {
            0 => {
                state.locals[0] = 0;
                p = 1;
            }
            1 => {
                if state.locals[0] >= PLAYER_BUFF_SLOTS as i32 {
                    return finish(state, done());
                }
                p = 2;
            }
            2 => {
                let i = state.locals[0];
                let r = &state.record;
                if buffs::buff_type_checked(r, i)? <= 0 || buffs::buff_time_checked(r, i)? <= 0 {
                    p = 9;
                    continue;
                }
                p = match buffs::buff_type_checked(r, i)? {
                    332 => 10,
                    333 => 20,
                    334 => 30,
                    _ => 9,
                };
            }
            9 => {
                state.locals[0] += 1;
                p = 1;
            }
            10 => {
                let i = state.locals[0];
                let r = &state.record;
                if !(buffs::buff_time_checked(r, i)? <= 2 && r.who_am_i == ctx.input.my_player) {
                    p = 12;
                    continue;
                }
                if let Some(c) = add_buff_default(state, ctx, 333, hunger_time(ctx), 11)? {
                    return Ok(c);
                }
                p = 11;
            }
            11 => return yield_at(state, 12, OutWriter::call(PLAYER_CALL_EMOTE_LOCAL_PLAYER).int(147).build()?),
            12 => {
                if !dont_starve {
                    let i = state.locals[0];
                    buffs::set_buff_time(&mut state.record, i, 0)?;
                }
                p = 9;
            }
            20 => {
                let i = state.locals[0];
                let r = &state.record;
                if !(buffs::buff_time_checked(r, i)? <= 2 && r.who_am_i == ctx.input.my_player) {
                    p = 24;
                    continue;
                }
                if let Some(c) = add_buff_default(state, ctx, 334, 5, 21)? {
                    return Ok(c);
                }
                p = 21;
            }
            21 => return yield_at(state, 22, OutWriter::call(PLAYER_CALL_EMOTE_LOCAL_PLAYER).int(148).build()?),
            22 => return yield_at(state, 23, OutWriter::call(PLAYER_CALL_PLAY_HUNGRY_SOUND).build()?),
            23 => p = 24,
            24 => {
                if !dont_starve {
                    let i = state.locals[0];
                    buffs::set_buff_time(&mut state.record, i, 0)?;
                }
                p = 9;
            }
            30 => {
                if !dont_starve {
                    let i = state.locals[0];
                    buffs::set_buff_time(&mut state.record, i, 0)?;
                }
                p = 9;
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// `TryToResetHungerToNeutral()` (pristine 12169): zeroes the hunger buffs' time; when any was set, runs
/// `UpdateHungerBuffs()` (entry 453, through its entry CALL).
fn try_to_reset_hunger(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let mut flag = false;
            for i in 0..PLAYER_BUFF_SLOTS as i32 {
                let r = &mut state.record;
                let t = buffs::buff_type_checked(r, i)?;
                if t > 0 && buffs::buff_time_checked(r, i)? > 0 && (t == 332 || t == 333 || t == 334) {
                    buffs::set_buff_time(r, i, 0)?;
                    flag = true;
                }
            }
            if flag {
                return yield_at(state, 1, OutWriter::call(PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_UPDATE_HUNGER_BUFFS).build()?);
            }
            finish(state, done())
        }
        1 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `UpdateStarvingState(bool withEmote)` (pristine 12240). Phases: 0 body, 1 after the AddBuff yield, 2 after the emote.
fn update_starving_state(state: &mut PlayerState, _host: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let with_emote = ArgReader::args(state).bool()?;
            state.locals[1] = with_emote as i32;
            if state.record.who_am_i != ctx.input.my_player {
                return finish(state, done());
            }
            let mut fed = false;
            for i in 0..PLAYER_BUFF_SLOTS as i32 {
                let r = &state.record;
                if buffs::buff_time_checked(r, i)? > 0 && buffs::buff_has(buffs::buff_type_checked(r, i)?, buffs::BUFF_IS_FED_STATE)? {
                    fed = true;
                    break;
                }
            }
            if fed {
                return finish(state, done());
            }
            if let Some(c) = add_buff_default(state, ctx, 332, hunger_time(ctx), 1)? {
                return Ok(c);
            }
            starving_emote(state)
        }
        1 => starving_emote(state),
        2 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn starving_emote(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    if state.locals[1] != 0 {
        return yield_at(state, 2, OutWriter::call(PLAYER_CALL_EMOTE_LOCAL_PLAYER).int(146).build()?);
    }
    finish(state, done())
}

/// `FindNewestAI_164Minion(type)` (pristine 12348) over the projectile rows: the index of the owned active projectile of
/// `type` with the lowest localAI[1] (the first of equal ones), or `None`.
fn find_newest_minion(ctx: &PlayerContext, owner: i32, t: i32) -> Result<Option<(i32, f32)>, i32> {
    let mut best: Option<(i32, f32, f32)> = None;
    for j in 0..PROJECTILE_SLOTS as i32 {
        let p = ctx.projectile(j).ok_or(PLAYER_ERR_TABLE)?;
        if p.active == 0 || p.owner != owner || p.projectile_type != t {
            continue;
        }
        let replace = match best {
            None => true,
            Some((_, _, best_local_ai1)) => best_local_ai1 > p.local_ai[1],
        };
        if replace {
            best = Some((j, p.knock_back, p.local_ai[1]));
        }
    }
    Ok(best.map(|(j, knock_back, _)| (j, knock_back)))
}

/// The pristine statement `projectile2.GetProjectileSource_FromThis()` on a null projectile2: CALL 630, then BAD_STATE.
fn throw_null_reference(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    yield_at(state, 9, OutWriter::call(PLAYER_CALL_THROW_PRISTINE).int(PLAYER_THROW_NULL_REFERENCE).build()?)
}

/// `Projectile.NewProjectile(src.GetProjectileSource_FromThis(), Center, Vector2.Zero, type, 0, src.knockBack, whoAmI, ai0,
/// ai1)` (CALL 633); the caller resumes with the new index in `int_value`.
fn spawn_from_source(state: &mut PlayerState, src: i32, knock_back: f32, t: i32, resume: u16, ai1: f32) -> Result<PlayerCommand, i32> {
    let (cx, cy) = state.record.center();
    let owner = state.record.who_am_i;
    let c = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE_FROM_SOURCE)
        .int(src)
        .int(t)
        .int(0)
        .int(owner)
        .float(cx)
        .float(cy)
        .float(0.0)
        .float(0.0)
        .float(knock_back)
        .float(0.0)
        .float(ai1)
        .build()?;
    yield_at(state, resume, c)
}

/// `UpdateAbigailStatus()` (pristine 12362). Phases: 0 body, 1 kill-loop head, 2 after a kill, 3 after the spawn,
/// 9 the NullReferenceException.
fn update_abigail_status(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = host;
    let owner = state.record.who_am_i;
    let mut p = state.phase;
    loop {
        match p {
            0 => {
                if state.record.owned_projectile_counts[970] < 1 {
                    state.locals[0] = 0;
                    p = 1;
                    continue;
                }
                if state.record.owned_projectile_counts[963] < 1 {
                    return match find_newest_minion(ctx, owner, 970)? {
                        Some((src, knock_back)) => spawn_from_source(state, src, knock_back, 963, 3, 0.0),
                        None => throw_null_reference(state),
                    };
                }
                return finish(state, done());
            }
            1 => {
                let j = state.locals[0];
                if j >= PROJECTILE_SLOTS as i32 {
                    return finish(state, done());
                }
                let row = ctx.projectile(j).ok_or(PLAYER_ERR_TABLE)?;
                if row.active != 0 && row.owner == owner && row.projectile_type == 963 {
                    return yield_at(state, 2, OutWriter::call(PLAYER_CALL_PROJECTILE_KILL).int(j).build()?);
                }
                state.locals[0] += 1;
            }
            2 => {
                state.locals[0] += 1;
                p = 1;
            }
            3 => return finish(state, done()),
            9 => return Err(PLAYER_ERR_BAD_STATE),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// `UpdateStormTigerStatus()` (pristine 12383). locals[1] = the desired minion type (833, 834, 835, or -1). Phases: 0
/// body, 1 kill-loop head, 2 after a kill, 3 after the spawn (sets localAI[0] = 60f), 4 after that write, 9 the NRE.
fn update_storm_tiger_status(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let owner = state.record.who_am_i;
    let mut p = state.phase;
    loop {
        match p {
            0 => {
                let counts = state.record.owned_projectile_counts;
                let rank = if counts[831] > 6 {
                    3
                } else if counts[831] > 3 {
                    2
                } else if counts[831] > 0 {
                    1
                } else {
                    0
                };
                let num = match rank {
                    1 => 833,
                    2 => 834,
                    3 => 835,
                    _ => -1,
                };
                state.locals[1] = num;
                let mut flag = num == -1;
                for n2 in [833, 834, 835] {
                    if n2 != num && counts[n2 as usize] >= 1 {
                        flag = true;
                        break;
                    }
                }
                if flag {
                    state.locals[0] = 0;
                    p = 1;
                    continue;
                }
                if counts[num as usize] < 1 {
                    return match find_newest_minion(ctx, owner, 831)? {
                        Some((src, knock_back)) => spawn_from_source(state, src, knock_back, num, 3, 1.0),
                        None => throw_null_reference(state),
                    };
                }
                return finish(state, done());
            }
            1 => {
                let j = state.locals[0];
                if j >= PROJECTILE_SLOTS as i32 {
                    return finish(state, done());
                }
                let row = ctx.projectile(j).ok_or(PLAYER_ERR_TABLE)?;
                if row.active != 0 && row.owner == owner && row.projectile_type != state.locals[1] && matches!(row.projectile_type, 833 | 834 | 835) {
                    return yield_at(state, 2, OutWriter::call(PLAYER_CALL_PROJECTILE_KILL).int(j).build()?);
                }
                state.locals[0] += 1;
            }
            2 => {
                state.locals[0] += 1;
                p = 1;
            }
            3 => {
                // `Main.projectile[num3].localAI[0] = 60f`: num3 is the index NewProjectile returned.
                let index = host.ok_or(PLAYER_ERR_BAD_STATE)?.int_value;
                return yield_at(state, 4, OutWriter::call(PLAYER_CALL_SET_PROJECTILE_LOCAL_AI0).int(index).float(60.0).build()?);
            }
            4 => return finish(state, done()),
            9 => return Err(PLAYER_ERR_BAD_STATE),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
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

    /// Drives an entry over projectile rows (`rows`: (index, row)): the first command, then one resume per host result.
    /// Each step is the command or the error the entry returned.
    fn drive(entry: i32, args: PlayerCommand, record: PlayerRecord, rows: &[(usize, PlayerProjectilePeer)], hosts: &[PlayerHostResult]) -> (Vec<Result<PlayerCommand, i32>>, Box<PlayerState>) {
        buffs::tests::install_test_table();
        let input = PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() };
        let (ps, ns, mut js) = crate::player::tests::tables_empty();
        for (j, row) in rows {
            js[*j] = *row;
        }
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = Vec::new();
        let mut state = Box::new(PlayerState { record, input, version: PLAYER_STATE_VERSION, args: PlayerCommand { kind: entry as u16, ..args }, ..PlayerState::default() });
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &cells };
        let mut rng = UnifiedRandom::new(3);
        let mut out = vec![advance(&mut state, None, &ctx, &mut rng)];
        for h in hosts {
            out.push(advance(&mut state, Some(h), &ctx, &mut rng));
        }
        (out, state)
    }

    fn proj(t: i32, owner: i32, local_ai1: f32, knock_back: f32) -> PlayerProjectilePeer {
        PlayerProjectilePeer { active: 1, owner, projectile_type: t, local_ai: [0.0, local_ai1, 0.0], knock_back, ..PlayerProjectilePeer::default() }
    }

    #[test]
    fn hunger_buffs_emote_and_reset_natively() {
        // Buff 332 at 2 ticks: AddBuff(333, 18000), the local emote 147; the slot's time is zeroed (not Don't Starve).
        let mut r = PlayerRecord::default();
        buffs::set_buff_type(&mut r, 0, 332).unwrap();
        buffs::set_buff_time(&mut r, 0, 2).unwrap();
        let (out, state) = drive(PLAYER_ENTRY_UPDATE_HUNGER_BUFFS, PlayerCommand::default(), r, &[], &[PlayerHostResult::default()]);
        let kinds: Vec<(i32, i32)> = out.iter().map(|x| { let c = x.unwrap(); ({ c.kind } as i32, { c.ints }[0]) }).collect();
        assert_eq!(kinds, vec![(PLAYER_CMD_CALL as i32, PLAYER_CALL_EMOTE_LOCAL_PLAYER), (PLAYER_CMD_DONE as i32, 0)]);
        // The hunger buffs are one fed state: AddBuff(333) replaces the 332 in slot 0, and the slot's time is then zeroed (pristine).
        assert_eq!((state.record.buff_type_at(0), state.record.buff_time_at(0)), (333, 0));
    }

    #[test]
    fn hunger_sound_and_starving_emote_are_calls() {
        // Buff 333 at 1 tick: AddBuff(334, 5), the emote 148, then the Hungry sound (CALL 632).
        let mut r = PlayerRecord::default();
        buffs::set_buff_type(&mut r, 0, 333).unwrap();
        buffs::set_buff_time(&mut r, 0, 1).unwrap();
        let (out, state) = drive(PLAYER_ENTRY_UPDATE_HUNGER_BUFFS, PlayerCommand::default(), r, &[], &[PlayerHostResult::default(), PlayerHostResult::default()]);
        let c0 = out[0].unwrap();
        assert_eq!(({ c0.kind }, { c0.ints }[0], { c0.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_EMOTE_LOCAL_PLAYER, 148));
        assert_eq!({ out[1].unwrap().ints }[0], PLAYER_CALL_PLAY_HUNGRY_SOUND);
        assert_eq!({ out[2].unwrap().kind }, PLAYER_CMD_DONE);
        assert_eq!((state.record.buff_type_at(0), state.record.buff_time_at(0)), (334, 0));

        // UpdateStarvingState(true) with no fed buff: AddBuff(332, 18000) (local player), the emote 146, then DONE.
        let args = PlayerCommand { ints: [1, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let (out, state) = drive(PLAYER_ENTRY_UPDATE_STARVING_STATE, args, PlayerRecord::default(), &[], &[PlayerHostResult::default()]);
        let c0 = out[0].unwrap();
        assert_eq!(({ c0.kind }, { c0.ints }[0], { c0.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_EMOTE_LOCAL_PLAYER, 146));
        assert_eq!((state.record.buff_type_at(0), state.record.buff_time_at(0)), (332, 18000));
        assert_eq!({ out[1].unwrap().kind }, PLAYER_CMD_DONE);

        // Another player's record: a no-op.
        let args = PlayerCommand { ints: [1, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let (out, _) = drive(PLAYER_ENTRY_UPDATE_STARVING_STATE, args, PlayerRecord { who_am_i: 4, ..PlayerRecord::default() }, &[], &[]);
        assert_eq!({ out[0].unwrap().kind }, PLAYER_CMD_DONE);

        // TryToResetHungerToNeutral: a set hunger buff is zeroed and UpdateHungerBuffs runs as entry 453 (its entry CALL).
        let mut r = PlayerRecord::default();
        buffs::set_buff_type(&mut r, 0, 334).unwrap();
        buffs::set_buff_time(&mut r, 0, 5).unwrap();
        let (out, state) = drive(PLAYER_ENTRY_TRY_TO_RESET_HUNGER, PlayerCommand::default(), r, &[], &[PlayerHostResult::default()]);
        let c0 = out[0].unwrap();
        assert_eq!(({ c0.kind }, { c0.ints }[0]), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_UPDATE_HUNGER_BUFFS));
        assert_eq!((state.record.buff_time_at(0), { out[1].unwrap().kind }), (0, PLAYER_CMD_DONE));
        let (out, _) = drive(PLAYER_ENTRY_TRY_TO_RESET_HUNGER, PlayerCommand::default(), PlayerRecord::default(), &[], &[]);
        assert_eq!({ out[0].unwrap().kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn abigail_and_storm_tiger_statuses_use_projectile_calls() {
        // Abigail: no Abigail counter owned, one Abigail minion (963) owned: kill it (CALL 626 on index 5).
        let (out, _) = drive(PLAYER_ENTRY_UPDATE_ABIGAIL_STATUS, PlayerCommand::default(), PlayerRecord::default(), &[(5, proj(963, 0, 0.0, 0.0))], &[PlayerHostResult::default()]);
        let c0 = out[0].unwrap();
        assert_eq!(({ c0.kind }, { c0.ints }[0], { c0.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_PROJECTILE_KILL, 5));
        assert_eq!({ out[1].unwrap().kind }, PLAYER_CMD_DONE);

        // Abigail counter owned (970), no minion: spawn 963 from the newest 970 (localAI[1] 2 over 3): CALL 633 on index 7.
        let mut counts = [0i32; 1136];
        counts[970] = 1;
        let r = PlayerRecord { owned_projectile_counts: counts, ..PlayerRecord::default() };
        let rows = [(3, proj(970, 0, 3.0, 9.0)), (7, proj(970, 0, 2.0, 4.5))];
        let (out, _) = drive(PLAYER_ENTRY_UPDATE_ABIGAIL_STATUS, PlayerCommand::default(), r, &rows, &[PlayerHostResult::default()]);
        let c0 = out[0].unwrap();
        assert_eq!(({ c0.kind }, { c0.ints }[0], { c0.ints }[1], { c0.ints }[2], { c0.floats }[4]), (PLAYER_CMD_CALL, PLAYER_CALL_NEW_PROJECTILE_FROM_SOURCE, 7, 963, 4.5));
        assert_eq!({ out[1].unwrap().kind }, PLAYER_CMD_DONE);

        // No owned minion to take the source from: the pristine NullReferenceException (CALL 630), then BAD_STATE.
        let (out, _) = drive(PLAYER_ENTRY_UPDATE_ABIGAIL_STATUS, PlayerCommand::default(), r, &[], &[PlayerHostResult::default()]);
        let c0 = out[0].unwrap();
        assert_eq!(({ c0.kind }, { c0.ints }[0], { c0.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_THROW_PRISTINE, PLAYER_THROW_NULL_REFERENCE));
        assert_eq!(out[1], Err(PLAYER_ERR_BAD_STATE));

        // Storm Tiger: no tiger owned (rank 0): the storm tigers that are not wanted are killed; one tiger 834 at index 4.
        let (out, _) = drive(PLAYER_ENTRY_UPDATE_STORM_TIGER_STATUS, PlayerCommand::default(), PlayerRecord::default(), &[(4, proj(834, 0, 0.0, 0.0))], &[PlayerHostResult::default()]);
        let c0 = out[0].unwrap();
        assert_eq!(({ c0.kind }, { c0.ints }[0], { c0.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_PROJECTILE_KILL, 4));

        // Rank 1 (one 831 owned), no 833 owned: spawn 833 from the 831 (CALL 633), then localAI[0] = 60 (CALL 634) on the index it returned.
        let mut counts = [0i32; 1136];
        counts[831] = 1;
        let r = PlayerRecord { owned_projectile_counts: counts, ..PlayerRecord::default() };
        let (out, _) = drive(PLAYER_ENTRY_UPDATE_STORM_TIGER_STATUS, PlayerCommand::default(), r, &[(9, proj(831, 0, 1.0, 3.0))], &[PlayerHostResult { int_value: 77, ..PlayerHostResult::default() }, PlayerHostResult::default()]);
        let c0 = out[0].unwrap();
        assert_eq!(({ c0.kind }, { c0.ints }[0], { c0.ints }[1], { c0.ints }[2], { c0.floats }[6]), (PLAYER_CMD_CALL, PLAYER_CALL_NEW_PROJECTILE_FROM_SOURCE, 9, 833, 1.0));
        let c1 = out[1].unwrap();
        assert_eq!(({ c1.ints }[0], { c1.ints }[1], { c1.floats }[0]), (PLAYER_CALL_SET_PROJECTILE_LOCAL_AI0, 77, 60.0));
        assert_eq!({ out[2].unwrap().kind }, PLAYER_CMD_DONE);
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
