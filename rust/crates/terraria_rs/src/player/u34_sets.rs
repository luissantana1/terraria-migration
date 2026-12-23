//! ABI 34 unit 34 `sets`. **Partly ported**: `Update_SnakeBand`, `Update_AmmoCycler`, `Update_SentryBackpack`, `CapAttackSpeeds` (admitted per entry).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_UPDATE_ARMOR_SETS` (544): `UpdateArmorSets(int i)`
//! * `PLAYER_ENTRY_UPDATE_TIMER_CRIT` (545): `Update_TimerCrit()`
//! * `PLAYER_ENTRY_UPDATE_SNAPPING_STONE` (546): `Update_SnappingStone()`
//! * `PLAYER_ENTRY_UPDATE_SNAKE_BAND` (547): `Update_SnakeBand()` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_AMMO_CYCLER` (548): `Update_AmmoCycler()` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_SENTRY_BACKPACK` (549): `Update_SentryBackpack()` (**ported**)
//! * `PLAYER_ENTRY_UPDATE_HARPY_CHARM` (550): `Update_HarpyCharm()`
//! * `PLAYER_ENTRY_UPDATE_MAX_TURRETS` (551): `UpdateMaxTurrets()`
//! * `PLAYER_ENTRY_CAP_ATTACK_SPEEDS` (552): `CapAttackSpeeds()` (**ported**)
//!
//! Source (pristine Player.cs, ~790 lines): UpdateArmorSets 16417-16426, UpdateArmorSets_Always_* 16428-16477 and 16554-16611, ApplySetBonus_Stardust 16452-16469, ApplySetBonus_Solar 16479-16552, ApplySetBonus_BeetleDefense 16613-16641, ApplySetBonus_BeetleDamage 16643-16695, the `ArmorSetBonuses.Benefits` effects (DataStructures/ArmorSetBonuses.cs 10-312, 64 methods, `ARMOR_SET_BENEFITS`), UpdateForbiddenSetLock 57604 (reflected CALL 574 until ported), Update_TimerCrit 28535-28576, Update_SnappingStone 28611-28636, Update_SnakeBand 28638-28644, Update_AmmoCycler 28646-28652, Update_SentryBackpack 28654-28660, Update_HarpyCharm 28662-28673, HarpyCharmEffect 28675-28726 (reflected CALL 566 until ported), UpdateMaxTurrets 53790-53818, CapAttackSpeeds 29275-29280, TurnAttackSpeedToUseTimeMultiplier 29282-29293.
//!
//! Ids: presentation and service `player_unit_id(34, 0..=999)` = 234000..=234999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit34Sets.cs` (`PresentationUnit34` / `ServiceUnit34`).

use super::*;
use super::buffs::{add_buff, buff_type_checked, clear_buff, del_buff, find_buff_index};
use super::set_bit;
use super::set_effects;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED
        || matches!(
            entry,
            PLAYER_ENTRY_UPDATE_ARMOR_SETS
                | PLAYER_ENTRY_UPDATE_TIMER_CRIT
                | PLAYER_ENTRY_UPDATE_SNAPPING_STONE
                | PLAYER_ENTRY_UPDATE_SNAKE_BAND
                | PLAYER_ENTRY_UPDATE_AMMO_CYCLER
                | PLAYER_ENTRY_UPDATE_SENTRY_BACKPACK
                | PLAYER_ENTRY_UPDATE_HARPY_CHARM
                | PLAYER_ENTRY_UPDATE_MAX_TURRETS
                | PLAYER_ENTRY_CAP_ATTACK_SPEEDS
        )
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_UPDATE_ARMOR_SETS => update_armor_sets(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_TIMER_CRIT => update_timer_crit(state, host),
        PLAYER_ENTRY_UPDATE_SNAPPING_STONE => update_snapping_stone(state, host),
        PLAYER_ENTRY_UPDATE_SNAKE_BAND => update_snake_band(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_AMMO_CYCLER => update_ammo_cycler(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_SENTRY_BACKPACK => update_sentry_backpack(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_HARPY_CHARM => update_harpy_charm(state, host, ctx),
        PLAYER_ENTRY_UPDATE_MAX_TURRETS => update_max_turrets(state, host),
        PLAYER_ENTRY_CAP_ATTACK_SPEEDS => cap_attack_speeds(state, host, ctx, rng),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Ported entries (N34-001).

/// `Update_SnakeBand()` (pristine 28638).
fn update_snake_band(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    if r.repeat_whips_reset_cooldown > 0 {
        r.repeat_whips_reset_cooldown -= 1;
        if r.repeat_whips_reset_cooldown == 0 {
            r.repeat_whip_swings = -1;
        }
    }
    finish(state, done())
}

/// `Update_AmmoCycler()` (pristine 28646).
fn update_ammo_cycler(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    if r.ammo_cycling_cooldown > 0 {
        r.ammo_cycling_cooldown -= 1;
        if r.ammo_cycling_cooldown == 0 {
            r.ammo_cycling_offset = 0;
        }
    }
    finish(state, done())
}

/// `Update_SentryBackpack()` (pristine 28654).
fn update_sentry_backpack(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    if r.acc_sentry_backpack_grab_cooldown > 0 {
        r.acc_sentry_backpack_grab_cooldown -= 1;
    }
    finish(state, done())
}

/// `TurnAttackSpeedToUseTimeMultiplier(float speed)` (pristine 29282).
fn turn_attack_speed_to_use_time_multiplier(speed: f32) -> f32 {
    let mut speed = speed;
    if speed > 3.0 {
        speed = 3.0;
    }
    if speed != 0.0 {
        speed = 1.0 / speed;
    }
    speed
}

/// `CapAttackSpeeds()` (pristine 29275).
fn cap_attack_speeds(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    let num = r.melee_speed;
    r.melee_speed = turn_attack_speed_to_use_time_multiplier(num);
    r.summoner_weapon_speed_bonus = turn_attack_speed_to_use_time_multiplier(num + r.summoner_weapon_speed_bonus);
    finish(state, done())
}

// ---------------------------------------------------------------------------------------------------------------------
// ABI 34 gate I5 (plans/58): UpdateArmorSets (544), Update_TimerCrit (545), Update_SnappingStone (546), Update_HarpyCharm
// (550), UpdateMaxTurrets (551). The set bonus effect itself (`ArmorSetBonuses.GetCompleteSet(..)?.Effect(this)`, a
// delegate that runs managed code) is CALL 648; the sounds and dust of the timer crit and the snapping stone are CALLs 649
// and 650; the harpy charm body is the existing reflected CALL 566, the armor sound and dust is 560, and the turret
// removal loop is CALL 651.

/// `UpdateArmorSets(int i)` (pristine 16417): the complete set's effect (native, the effect steps below), then the `Always_*`
/// methods, then `ApplyArmorSoundAndDustChanges` (CALL 560). Phases: 0 the set lookup (scratch[4] = the benefit index, -1 for
/// none), 10..=13 the effect's steps (phase = 10 + step), 20 the `Always_*` methods, 21 CALL 560 returned, 22 DONE.
fn update_armor_sets(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    use super::hooks;
    loop {
        match state.phase {
            0 => {
                // A registered set is tried first; its effect replaces vanilla's (platform step 0b, `player::hooks`).
                if !hooks::ARMOR_SET_HOOKS.is_empty() {
                    let parts = |k| rec_or_air_type(ctx, PLAYER_ITEM_ROW_ARMOR + k);
                    if let Some((i, set)) = hooks::complete_armor_set(parts(0), parts(1), parts(2)) {
                        match hooks::start(i as i32, set.effect, state, ctx, rng)? {
                            Some(c) => return Ok(c),
                            None => {
                                state.phase = 20;
                                continue;
                            }
                        }
                    }
                }
                state.scratch[4] = complete_set_benefit(state, ctx)?;
                state.phase = 10;
            }
            hooks::HOOK_PHASE..=hooks::HOOK_PHASE_END => {
                let set = usize::try_from(hooks::key(state)).ok().and_then(hooks::armor_set_at).ok_or(PLAYER_ERR_BAD_STATE)?;
                match hooks::step(set.effect, state, host, ctx, rng)? {
                    Some(c) => return Ok(c),
                    None => state.phase = 20,
                }
            }
            10..=13 => {
                let b = state.scratch[4];
                if b < 0 {
                    state.phase = 20;
                    continue;
                }
                match run_set_effect(state, ctx, b as usize, state.phase - 10)? {
                    SetStep::Done => state.phase = 20,
                    SetStep::Next(n) => state.phase = 10 + n,
                    SetStep::Yield(c, n) => return yield_at(state, 10 + n, c),
                }
            }
            20 => {
                always_beetle(&mut state.record, rng)?;
                let r = &mut state.record;
                if r.set_solar == 0 {
                    r.solar_counter = 0;
                }
                if r.set_stardust == 0 {
                    let idx = find_buff_index(r, 187)?;
                    if idx != -1 {
                        del_buff(r, idx)?;
                    }
                }
                if r.set_chlorophyte == 0 {
                    clear_buff(r, 60)?;
                }
                if r.set_vortex == 0 {
                    r.vortex_stealth_active = 0;
                }
                return yield_at(state, 21, call(PLAYER_CALL_APPLY_ARMOR_SOUND_AND_DUST));
            }
            21 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ABI 34 gate I5b (plans/58): `ArmorSetBonuses.GetCompleteSet` and the set effects, native.
//
// The lookup. `SetsContaining[k]` is built by three passes over `All` (grouped by Head, then Body, then Legs); each pass
// overwrites the entries of its keys. So the candidates of an item type are: the entries with Legs == item when item is a
// Legs key, else with Body == item when it is a Body key, else with Head == item when it is a Head key, else none. The
// first candidate (table order) whose needed parts all match is the complete set; the head item is tried first.

/// `SetsContaining[item]` (see above) as indices into [`SET_ENTRIES`].
fn set_candidates(item: i32) -> Vec<usize> {
    use super::set_table::SET_ENTRIES;
    if item == 0 {
        return Vec::new();
    }
    let pick = |part: fn(&(u8, i32, i32, i32)) -> i32| -> Vec<usize> { SET_ENTRIES.iter().enumerate().filter(|(_, e)| part(e) == item).map(|(i, _)| i).collect() };
    let legs = pick(|e| e.3);
    if !legs.is_empty() {
        return legs;
    }
    let body = pick(|e| e.2);
    if !body.is_empty() {
        return body;
    }
    pick(|e| e.1)
}

/// `GetCompleteSet(new QueryContext(this))` (pristine ArmorSetBonuses.cs): the benefit index of the first complete set, -1
/// for none. The head and body items are the effective armor rows 0 and 1 (`GetEffectiveArmor`).
fn complete_set_benefit(state: &PlayerState, ctx: &PlayerContext) -> Result<i32, i32> {
    let _ = state;
    Ok(complete_set_for(rec_or_air_type(ctx, PLAYER_ITEM_ROW_ARMOR), rec_or_air_type(ctx, PLAYER_ITEM_ROW_ARMOR + 1), rec_or_air_type(ctx, PLAYER_ITEM_ROW_ARMOR + 2)))
}

/// The lookup of [`complete_set_benefit`] on the three armor types.
pub fn complete_set_for(head: i32, body: i32, legs: i32) -> i32 {
    use super::set_table::SET_ENTRIES;
    for item in [head, body] {
        for i in set_candidates(item) {
            let (b, h, bo, l) = SET_ENTRIES[i];
            let mut needed = 0;
            let mut found = 0;
            for (want, have) in [(h, head), (bo, body), (l, legs)] {
                if want != 0 {
                    needed += 1;
                    if want == have {
                        found += 1;
                    }
                }
            }
            if needed == found {
                return b as i32;
            }
        }
    }
    -1
}

/// The `type` of the effective armor row `row` (0 for air or an empty row, like `TryGetType`).
fn rec_or_air_type(ctx: &PlayerContext, row: i32) -> i32 {
    ctx.item(row).map(|v| v.record.type_).unwrap_or(0)
}

/// One step of a set effect: done, continue at a step natively, or yield a command and resume at a step.
enum SetStep {
    Done,
    Next(u16),
    Yield(PlayerCommand, u16),
}

/// `AddBuff(t, time)` on this player (native), as a step result: a net command yields, else the caller continues.
fn set_buff(state: &mut PlayerState, t: i32, time: i32, next: u16) -> Result<SetStep, i32> {
    let input = state.input;
    match add_buff(&mut state.record, &input, t, time, false)? {
        Some(c) => Ok(SetStep::Yield(c, next)),
        None => Ok(SetStep::Next(next)),
    }
}

/// The steps of benefit `b` (an index into `ARMOR_SET_BENEFITS`). Plain effects are one step (set_effects.rs); the managed
/// statements are CALLs at the step after them (no rule of the pristine order is changed).
fn run_set_effect(state: &mut PlayerState, ctx: &PlayerContext, b: usize, step: u16) -> Result<SetStep, i32> {
    let name = *ARMOR_SET_BENEFITS.get(b).ok_or(PLAYER_ERR_BAD_STATE)?;
    if step == 0 && super::set_effects::plain_effect(&mut state.record, b) {
        return Ok(SetStep::Done);
    }
    match (name, step) {
        ("Vortex", 0) => {
            state.record.set_vortex = 1;
            Ok(SetStep::Done)
        }
        ("Bee", 0) => {
            state.record.minion_damage += 0.1f32;
            let sel = state.facts.selected_item;
            let (item, _) = rec_at_or_air(ctx, sel);
            if state.record.item_animation > 0 && item.type_ == 1121 {
                return Ok(SetStep::Yield(call(PLAYER_CALL_BEE_ACHIEVEMENT), 1));
            }
            Ok(SetStep::Done)
        }
        ("Nebula", 0) => {
            let r = &mut state.record;
            if r.nebula_cd > 0 {
                r.nebula_cd -= 1;
            }
            r.set_nebula = 1;
            Ok(SetStep::Done)
        }
        ("Molten", 0) => {
            let r = &mut state.record;
            r.melee_damage += 0.1f32;
            r.fire_walk = 1;
            if r.vampire_burning_in_sunlight == 0 {
                { let mut w = r.buff_immune; set_bit(&mut w, 24, true); r.buff_immune = w; }
            }
            Ok(SetStep::Done)
        }
        ("ObsidianOutlaw", 0) => {
            let r = &mut state.record;
            r.minion_damage += 0.15f32;
            r.whip_range_multiplier += 0.3f32;
            let num = 1.15f32;
            let num2 = 1f32 / num;
            r.whip_use_time_multiplier *= num2;
            Ok(SetStep::Done)
        }
        ("ChlorophyteMelee", 0) | ("ChlorophyteSummon", 0) | ("Chlorophyte", 0) => set_buff(state, 60, 5, 1),
        ("ChlorophyteMelee", 1) => {
            state.record.set_chlorophyte = 1;
            state.record.endurance += 0.05f32;
            Ok(SetStep::Done)
        }
        ("ChlorophyteSummon", 1) => {
            state.record.set_chlorophyte = 1;
            state.record.max_minions += 2;
            Ok(SetStep::Done)
        }
        ("Chlorophyte", 1) => {
            state.record.set_chlorophyte = 1;
            Ok(SetStep::Done)
        }
        ("Forbidden", 0) => {
            state.record.set_forbidden = 1;
            // UpdateForbiddenSetLock (pristine 57604), native: more than one of this player's type-656 projectiles.
            let who = state.record.who_am_i;
            crate::player::fresh(crate::player::LAZY_ENTITIES);
            let count = ctx.projectiles.iter().filter(|p| p.active != 0 && p.projectile_type == 656 && p.owner == who).count();
            state.record.set_forbidden_cooldown_locked = (count > 1) as u8;
            // Lighting.AddLight(Center, 0.8, 0.7, 0.2) stays managed (CALL 659).
            Ok(SetStep::Yield(call(PLAYER_CALL_FORBIDDEN_LOCK_LIGHT), 1))
        }
        ("Forbidden", 1) => Ok(SetStep::Done),
        ("Stardust", 0) => {
            state.record.set_stardust = 1;
            if state.record.who_am_i != state.input.my_player {
                return Ok(SetStep::Done);
            }
            if find_buff_index(&state.record, 187)? == -1 {
                return set_buff(state, 187, 3600, 1);
            }
            Ok(SetStep::Next(1))
        }
        ("Stardust", 1) => {
            if state.record.owned_projectile_counts[623] < 1 {
                return Ok(SetStep::Yield(call(PLAYER_CALL_STARDUST_PROJECTILE), 2));
            }
            Ok(SetStep::Done)
        }
        ("Stardust", 2) => Ok(SetStep::Done),
        ("Solar", 0) => {
            {
                let r = &mut state.record;
                r.endurance += 0.12f32;
                r.set_solar = 1;
                r.solar_counter += 1;
            }
            let num = 180;
            let shields = state.record.solar_shields;
            if state.record.solar_counter >= num {
                if shields > 0 && shields < 3 {
                    for i in 0..PLAYER_BUFF_SLOTS as i32 {
                        let t = buff_type_checked(&state.record, i)?;
                        if (170..=171).contains(&t) {
                            del_buff(&mut state.record, i)?;
                        }
                    }
                }
                if shields < 3 {
                    return set_buff(state, 170 + shields, 5, 1);
                }
                state.record.solar_counter = num;
            }
            Ok(SetStep::Next(3))
        }
        ("Solar", 1) => Ok(SetStep::Yield(call(PLAYER_CALL_SOLAR_DUST_BURST), 2)),
        ("Solar", 2) => {
            state.record.solar_counter = 0;
            Ok(SetStep::Next(3))
        }
        ("Solar", 3) => {
            solar_shields(state);
            Ok(SetStep::Done)
        }
        ("BeetleDefense", 0) => {
            let r = &mut state.record;
            r.beetle_defense = 1;
            r.beetle_counter += 1f32;
            let num = 180;
            if !(r.beetle_counter >= num as f32) {
                return Ok(SetStep::Done);
            }
            let orbs = r.beetle_orbs;
            if orbs > 0 && orbs < 3 {
                for i in 0..PLAYER_BUFF_SLOTS as i32 {
                    let t = buff_type_checked(&state.record, i)?;
                    if (95..=96).contains(&t) {
                        del_buff(&mut state.record, i)?;
                    }
                }
            }
            if orbs < 3 {
                return set_buff(state, 95 + orbs, 5, 1);
            }
            state.record.beetle_counter = num as f32;
            Ok(SetStep::Done)
        }
        ("BeetleDefense", 1) => {
            state.record.beetle_counter = 0f32;
            Ok(SetStep::Done)
        }
        ("BeetleDamage", 0) => {
            let r = &mut state.record;
            r.beetle_offense = 1;
            r.beetle_counter -= 3f32;
            r.beetle_counter -= (r.beetle_countdown / 20) as f32;
            r.beetle_countdown += 1;
            if r.beetle_counter < 0f32 {
                r.beetle_counter = 0f32;
            }
            let top = (400 + 1200 + 3600 + 1200) as f32;
            if r.beetle_counter > top {
                r.beetle_counter = top;
            }
            let num = if r.beetle_counter > (400 + 1200 + 3600) as f32 {
                3
            } else if r.beetle_counter > (400 + 1200) as f32 {
                2
            } else if r.beetle_counter > 400f32 {
                1
            } else {
                0
            };
            state.scratch[6] = num;
            if num > 0 {
                return set_buff(state, 97 + num, 5, 1);
            }
            Ok(SetStep::Next(1))
        }
        ("BeetleDamage", 1) => {
            let num = state.scratch[6];
            let r = &mut state.record;
            let orbs = r.beetle_orbs;
            if num < orbs {
                r.beetle_countdown = 0;
            } else if num > orbs {
                r.beetle_counter += 200f32;
            }
            if num == orbs || orbs <= 0 {
                return Ok(SetStep::Done);
            }
            for i in 0..PLAYER_BUFF_SLOTS as i32 {
                let t = buff_type_checked(&state.record, i)?;
                if (98..=100).contains(&t) && t != 97 + num {
                    del_buff(&mut state.record, i)?;
                }
            }
            Ok(SetStep::Done)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `rec_at` for an item row that may be missing (air): the record only.
fn rec_at_or_air(ctx: &PlayerContext, row: i32) -> (ItemRecord, u64) {
    match ctx.item(row) {
        Some(v) => (v.record, v.sets),
        None => (ItemRecord::default(), 0),
    }
}

/// `ApplySetBonus_Solar` after the counter (pristine 16520-16552): the shield positions and velocities, the dash flags.
fn solar_shields(state: &mut PlayerState) {
    let facts = state.facts;
    let r = &mut state.record;
    let shields = r.solar_shields.clamp(0, 3);
    for k in shields as usize..3 {
        r.solar_shield_pos_x[k] = 0f32;
        r.solar_shield_pos_y[k] = 0f32;
    }
    for l in 0..shields as usize {
        r.solar_shield_pos_x[l] += r.solar_shield_vel_x[l];
        r.solar_shield_pos_y[l] += r.solar_shield_vel_y[l];
        let a = r.misc_counter as f32 / 100f32 * (std::f32::consts::PI * 2f32) + l as f32 * (std::f32::consts::PI * 2f32 / shields as f32);
        let (cx, cy) = ((a as f64).cos() as f32, (a as f64).sin() as f32);
        let mut vx = cx * 6f32;
        let vy = cy * 6f32;
        vx = (r.direction * 20) as f32;
        if facts.mount_active() {
            if facts.mount_type == 52 {
                vx = (r.direction * 50) as f32;
            }
            if facts.mount_type == 54 {
                vx = (r.direction * 54) as f32;
            }
            if facts.mount_type == 56 || facts.mount_type == 61 {
                vx = (r.direction * 40) as f32;
            }
        }
        r.solar_shield_vel_x[l] = (vx - r.solar_shield_pos_x[l]) * 0.2f32;
        r.solar_shield_vel_y[l] = (vy - r.solar_shield_pos_y[l]) * 0.2f32;
    }
    if r.dash_delay >= 0 {
        r.solar_dashing = 0;
        r.solar_dash_consumed_flare = 0;
    }
    let flag = r.solar_dashing != 0 && r.dash_delay < 0;
    if shields > 0 || flag {
        r.dash_type = 3;
    }
}

/// `UpdateArmorSets_Always_Beetle()` (pristine 16554): the beetle orbs' motion, one draw pair per orb.
fn always_beetle(r: &mut PlayerRecord, rng: &mut UnifiedRandom) -> Result<(), i32> {
    if r.beetle_defense == 0 && r.beetle_offense == 0 {
        r.beetle_counter = 0.0;
        return Ok(());
    }
    r.beetle_frame_counter += 1;
    if r.beetle_frame_counter >= 1 {
        r.beetle_frame_counter = 0;
        r.beetle_frame += 1;
        if r.beetle_frame > 2 {
            r.beetle_frame = 0;
        }
    }
    let orbs = r.beetle_orbs.clamp(0, 3) as usize;
    for i in orbs..3 {
        r.beetle_pos_x[i] = 0.0;
        r.beetle_pos_y[i] = 0.0;
    }
    for j in 0..orbs {
        r.beetle_pos_x[j] += r.beetle_vel_x[j];
        r.beetle_pos_y[j] += r.beetle_vel_y[j];
        r.beetle_vel_x[j] += rng.next_range(-100, 101).map_err(|_| PLAYER_ERR_RNG)? as f32 * 0.005f32;
        r.beetle_vel_y[j] += rng.next_range(-100, 101).map_err(|_| PLAYER_ERR_RNG)? as f32 * 0.005f32;
        let mut x = r.beetle_pos_x[j];
        let mut y = r.beetle_pos_y[j];
        let mut num = (x * x + y * y).sqrt();
        if num > 100f32 {
            num = 20f32 / num;
            x *= -num;
            y *= -num;
            let num2 = 10f32;
            r.beetle_vel_x[j] = (r.beetle_vel_x[j] * (num2 - 1f32) + x) / num2;
            r.beetle_vel_y[j] = (r.beetle_vel_y[j] * (num2 - 1f32) + y) / num2;
        } else if num > 30f32 {
            num = 10f32 / num;
            x *= -num;
            y *= -num;
            let num3 = 20f32;
            r.beetle_vel_x[j] = (r.beetle_vel_x[j] * (num3 - 1f32) + x) / num3;
            r.beetle_vel_y[j] = (r.beetle_vel_y[j] * (num3 - 1f32) + y) / num3;
        }
        let x = r.beetle_vel_x[j];
        let y = r.beetle_vel_y[j];
        let num = (x * x + y * y).sqrt();
        if num > 2f32 {
            r.beetle_vel_x[j] *= 0.9f32;
            r.beetle_vel_y[j] *= 0.9f32;
        }
        r.beetle_pos_x[j] -= r.velocity_x * 0.25f32;
        r.beetle_pos_y[j] -= r.velocity_y * 0.25f32;
    }
    Ok(())
}

/// `Update_TimerCrit()` (pristine 28535). Phase 0 the recharge arithmetic; the full-charge effects are CALL 649.
fn update_timer_crit(state: &mut PlayerState, _host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let num = 1000f32;
            let using_or_reusing = {
                let r = &state.record;
                if r.item_animation <= 0 && r.reuse_delay <= 0 && r.channel == 0 { r.pending_item_reuse != 0 } else { true }
            };
            let r = &mut state.record;
            if !(r.acc_timer_crit_charge < num) {
                return finish(state, done());
            }
            if r.acc_timer_crit_charge < 0f32 {
                r.acc_timer_crit_charge += 1f32;
                return finish(state, done());
            }
            let num3 = 3f32;
            let num4 = 3f32;
            let speed = (r.velocity_x * r.velocity_x + r.velocity_y * r.velocity_y).sqrt();
            let num5 = 3f32 + (if using_or_reusing { 0f32 } else { num3 }) + (if speed < 0.1f32 { num4 } else { 0f32 });
            r.acc_timer_crit_charge += num5;
            if !(r.acc_timer_crit_charge >= num) {
                return finish(state, done());
            }
            r.acc_timer_crit_charge = num;
            if r.acc_timer_crit != 0 {
                return yield_at(state, 1, call(PLAYER_CALL_TIMER_CRIT_EFFECTS));
            }
            finish(state, done())
        }
        1 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `Update_SnappingStone()` (pristine 28611). The recharge sound and particle are CALL 650 with the accessory kind
/// (1 snapping stone, 2 pyroclast, 3 armlet of ruin).
fn update_snapping_stone(state: &mut PlayerState, _host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let r = &mut state.record;
            if r.acc_snapping_stone_cooldown <= 0 {
                return finish(state, done());
            }
            r.acc_snapping_stone_cooldown -= 1;
            if r.acc_snapping_stone_cooldown != 0 {
                return finish(state, done());
            }
            let kind = if r.acc_snapping_stone != 0 {
                1
            } else if r.acc_pyroclast != 0 {
                2
            } else if r.acc_armlet_of_ruin != 0 {
                3
            } else {
                0
            };
            if kind == 0 {
                return finish(state, done());
            }
            yield_at(state, 1, OutWriter::call(PLAYER_CALL_SNAPPING_STONE_RECHARGE).int(kind).build()?)
        }
        1 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `Update_HarpyCharm()` (pristine 28662) and `HarpyCharmEffect()` (pristine 28675), native (ABI 34 gate I9 audit; the
/// reflected CALL 566 is no longer used). Phases: 0 the cooldown; 1 the candidate loop over the projectile rows (scratch[0] =
/// the slot, scratch_f[0] = the best distance, scratch[1] = the best slot, scratch[2] = the best NPC); 2 after
/// FindTargetWithLineOfSight (CALL 675, answer int_value); 3 the choice, ApplyHarpyCharm (CALL 676); 4 the cooldown reset.
fn update_harpy_charm(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    loop {
        match state.phase {
            0 => {
                if state.record.acc_harpy_charm_cooldown > 0 {
                    state.record.acc_harpy_charm_cooldown -= 1;
                    return finish(state, done());
                }
                if state.record.acc_harpy_charm == 0 {
                    return finish(state, done());
                }
                state.scratch[0] = 0;
                state.scratch[1] = -1;
                state.scratch[2] = -1;
                state.scratch_f[0] = f32::MAX;
                state.phase = 1;
            }
            1 => {
                let i = state.scratch[0];
                if i >= 1000 {
                    state.phase = 3;
                    continue;
                }
                let r = state.record;
                let peer = ctx.projectile(i).ok_or(PLAYER_ERR_TABLE)?;
                // pristine 28690: active, arrow, owner, aiStyle 1 and not HarpyCharmed (bit 0 of ai[2]).
                let harpy_charmed = peer.ai[2].to_bits() & 1 != 0;
                if peer.active == 0 || peer.flags & PLAYER_PROJ_ARROW == 0 || peer.owner != r.who_am_i || peer.ai_style != 1 || harpy_charmed {
                    state.scratch[0] = i + 1;
                    continue;
                }
                let (cx, cy) = peer.center();
                let (px, py) = r.center();
                let (dx, dy) = (cx - px, cy - py);
                let dist = (dx * dx + dy * dy).sqrt();
                let num = 400f32;
                let num2 = 1200f32;
                if !(dist < num) && !(dist >= state.scratch_f[0]) && !(dist > num2) {
                    state.extra[12] = dist.to_bits() as i32;
                    return yield_at(state, 2, OutWriter::call(PLAYER_CALL_PROJECTILE_FIND_TARGET_LOS).int(i).int(1600).build()?);
                }
                state.scratch[0] = i + 1;
            }
            2 => {
                let i = state.scratch[0];
                let ans = host.map(|h| h.int_value).unwrap_or(-1);
                if ans >= 0 {
                    state.scratch_f[0] = f32::from_bits(state.extra[12] as u32);
                    state.scratch[1] = i;
                    state.scratch[2] = ans;
                }
                state.scratch[0] = i + 1;
                state.phase = 1;
            }
            3 => {
                let r = state.record;
                if state.scratch[1] < 0 {
                    state.phase = 4;
                    continue;
                }
                let item_id = if r.has_phoenix_quiver != 0 {
                    6181
                } else if r.acc_seraph_necklace != 0 {
                    6180
                } else {
                    6166
                };
                return yield_at(state, 4, OutWriter::call(PLAYER_CALL_PROJECTILE_APPLY_HARPY_CHARM).int(state.scratch[1]).int(state.scratch[2]).int(item_id).build()?);
            }
            4 => {
                // pristine 28727: accHarpyCharmCooldown = num4 (90, or 72 with the seraph necklace).
                state.record.acc_harpy_charm_cooldown = if state.record.acc_seraph_necklace != 0 { (90f32 * 0.8f32) as i32 } else { 90 };
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// `UpdateMaxTurrets()` (pristine 53790): the owner only; the turret removal is CALL 651.
fn update_max_turrets(state: &mut PlayerState, _host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            if state.input.my_player != state.record.who_am_i {
                return finish(state, done());
            }
            yield_at(state, 1, call(PLAYER_CALL_MAX_TURRETS_BODY))
        }
        1 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::run_entry;

    #[test]
    fn accessory_ticks_and_attack_speed_caps() {
        let input = PlayerWorldInput::default();
        let r = PlayerRecord { repeat_whips_reset_cooldown: 1, repeat_whip_swings: 4, ammo_cycling_cooldown: 1, ammo_cycling_offset: 2, acc_sentry_backpack_grab_cooldown: 3, melee_speed: 1.25, summoner_weapon_speed_bonus: 2.0, ..PlayerRecord::default() };
        let (_, s, _) = run_entry(PLAYER_ENTRY_UPDATE_SNAKE_BAND, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!((s.record.repeat_whips_reset_cooldown, s.record.repeat_whip_swings), (0, -1));
        let (_, s, _) = run_entry(PLAYER_ENTRY_UPDATE_AMMO_CYCLER, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!({ s.record.ammo_cycling_offset }, 0);
        let (_, s, _) = run_entry(PLAYER_ENTRY_UPDATE_SENTRY_BACKPACK, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!({ s.record.acc_sentry_backpack_grab_cooldown }, 2);
        let (_, s, _) = run_entry(PLAYER_ENTRY_CAP_ATTACK_SPEEDS, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!((s.record.melee_speed, s.record.summoner_weapon_speed_bonus), (1.0 / 1.25, 1.0 / 3.0));
    }

    fn run(entry: i32, r: PlayerRecord, input: PlayerWorldInput) -> (i32, PlayerCommand, PlayerRecord) {
        let (status, state, c) = run_entry(entry, PlayerCommand::default(), r, PlayerFacts::default(), input);
        (status, c, state.record)
    }

    #[test]
    fn timer_crit_and_snapping_stone_and_harpy_and_turrets() {
        let input = PlayerWorldInput::default();
        let r = PlayerRecord { acc_timer_crit_charge: 990.0, ..PlayerRecord::default() };
        let (status, c, rec) = run(PLAYER_ENTRY_UPDATE_TIMER_CRIT, r, input);
        assert_eq!((status, { c.kind } as i32), (0, PLAYER_CMD_DONE as i32));
        assert_eq!({ rec.acc_timer_crit_charge }, 999.0);
        let r = PlayerRecord { acc_timer_crit_charge: 995.0, acc_timer_crit: 1, ..PlayerRecord::default() };
        let (_, c, rec) = run(PLAYER_ENTRY_UPDATE_TIMER_CRIT, r, input);
        assert_eq!(({ c.ints }[0], { rec.acc_timer_crit_charge }), (PLAYER_CALL_TIMER_CRIT_EFFECTS, 1000.0));
        let r = PlayerRecord { acc_snapping_stone_cooldown: 1, acc_snapping_stone: 1, ..PlayerRecord::default() };
        let (_, c, rec) = run(PLAYER_ENTRY_UPDATE_SNAPPING_STONE, r, input);
        assert_eq!(({ c.ints }[0], { c.ints }[1], { rec.acc_snapping_stone_cooldown }), (PLAYER_CALL_SNAPPING_STONE_RECHARGE, 1, 0));
        let r = PlayerRecord { acc_harpy_charm_cooldown: 3, ..PlayerRecord::default() };
        let (_, c, rec) = run(PLAYER_ENTRY_UPDATE_HARPY_CHARM, r, input);
        assert_eq!(({ c.kind } as i32, { rec.acc_harpy_charm_cooldown }), (PLAYER_CMD_DONE as i32, 2));
        // Without the charm (acc_harpy_charm 0) HarpyCharmEffect returns at once (native, ABI 34 gate I9 audit).
        let (_, c, _) = run(PLAYER_ENTRY_UPDATE_HARPY_CHARM, PlayerRecord::default(), input);
        assert_eq!({ c.kind } as i32, PLAYER_CMD_DONE as i32);
        let (_, c, _) = run(PLAYER_ENTRY_UPDATE_MAX_TURRETS, PlayerRecord { who_am_i: 1, ..PlayerRecord::default() }, PlayerWorldInput { my_player: 0, ..input });
        assert_eq!({ c.kind } as i32, PLAYER_CMD_DONE as i32);
        let (_, c, _) = run(PLAYER_ENTRY_UPDATE_MAX_TURRETS, PlayerRecord { who_am_i: 1, ..PlayerRecord::default() }, PlayerWorldInput { my_player: 1, ..input });
        assert_eq!({ c.ints }[0], PLAYER_CALL_MAX_TURRETS_BODY);
    }

    #[test]
    fn armor_sets_without_a_set_go_to_the_sound_call() {
        let (status, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_UPDATE_ARMOR_SETS, PlayerCommand::default(), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!(status, 0);
        // No complete set (no armor rows): no effect, the Always_* methods, then ApplyArmorSoundAndDustChanges (CALL 560).
        assert_eq!({ c.ints }[0], PLAYER_CALL_APPLY_ARMOR_SOUND_AND_DUST);
    }

    #[test]
    fn set_lookup_matches_the_pristine_order() {
        let shroomite = ARMOR_SET_BENEFITS.iter().position(|&n| n == "Shroomite").unwrap() as i32;
        let solar = ARMOR_SET_BENEFITS.iter().position(|&n| n == "Solar").unwrap() as i32;
        assert_eq!(complete_set_for(1548, 1549, 1550), shroomite);
        assert_eq!(complete_set_for(1546, 1549, 1550), shroomite);
        assert_eq!(complete_set_for(1548, 0, 0), -1, "one piece is not a set");
        assert_eq!(complete_set_for(0, 0, 0), -1);
        assert_eq!(complete_set_for(2763, 2764, 2765), solar);
    }

    #[test]
    fn set_effects_steps() {
        let mut st = PlayerState::default();
        // Solar with no counter: counter 1, no burst, the shield pass runs (step 3 done).
        st.record.solar_counter = 0;
        assert!(matches!(run_set_effect(&mut st, &empty_ctx(&PlayerWorldInput::default()), solar_index(), 0).unwrap(), SetStep::Next(3)));
        assert!(matches!(run_set_effect(&mut st, &empty_ctx(&PlayerWorldInput::default()), solar_index(), 3).unwrap(), SetStep::Done));
        assert_eq!(st.record.set_solar, 1);
        assert!((st.record.endurance - 0.12).abs() < 1e-6);
        // Stardust for a player that is not mine: flag only.
        st.record.who_am_i = 1;
        st.input.my_player = 0;
        assert!(matches!(run_set_effect(&mut st, &empty_ctx(&PlayerWorldInput::default()), name_index("Stardust"), 0).unwrap(), SetStep::Done));
        assert_eq!(st.record.set_stardust, 1);
        // Beetle damage with no counter: the countdown ticks, no buff.
        let mut st = PlayerState::default();
        assert!(matches!(run_set_effect(&mut st, &empty_ctx(&PlayerWorldInput::default()), name_index("BeetleDamage"), 0).unwrap(), SetStep::Next(1)));
        assert!(matches!(run_set_effect(&mut st, &empty_ctx(&PlayerWorldInput::default()), name_index("BeetleDamage"), 1).unwrap(), SetStep::Done));
        assert_eq!(({ st.record.beetle_countdown }, { st.record.beetle_offense }), (1, 1));
    }

    fn empty_ctx(input: &PlayerWorldInput) -> PlayerContext<'_> {
        PlayerContext { input, players: &[], npcs: &[], projectiles: &[], items: &[] }
    }

    fn name_index(n: &str) -> usize {
        ARMOR_SET_BENEFITS.iter().position(|&x| x == n).unwrap()
    }

    fn solar_index() -> usize {
        name_index("Solar")
    }
}
