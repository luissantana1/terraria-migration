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
use super::buffs::{clear_buff, del_buff, find_buff_index};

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
        PLAYER_ENTRY_UPDATE_HARPY_CHARM => update_harpy_charm(state, host),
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

/// `UpdateArmorSets(int i)` (pristine 16417). Phases: 0 the set effect (CALL 648), 1 the native `Always_*` methods (the
/// beetle orbs draw from `Main.rand`), 2 `ApplyArmorSoundAndDustChanges` (CALL 560), 3 DONE.
fn update_armor_sets(state: &mut PlayerState, _host: Option<&PlayerHostResult>, _ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => yield_at(state, 1, call(PLAYER_CALL_SET_BONUS_EFFECT)),
        1 => {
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
            yield_at(state, 2, call(PLAYER_CALL_APPLY_ARMOR_SOUND_AND_DUST))
        }
        2 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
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

/// `Update_HarpyCharm()` (pristine 28662): the cooldown here, `HarpyCharmEffect()` (reflected CALL 566) otherwise.
fn update_harpy_charm(state: &mut PlayerState, _host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            if state.record.acc_harpy_charm_cooldown > 0 {
                state.record.acc_harpy_charm_cooldown -= 1;
                return finish(state, done());
            }
            yield_at(state, 1, call(PLAYER_CALL_HARPY_CHARM_EFFECT))
        }
        1 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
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
        let (_, c, _) = run(PLAYER_ENTRY_UPDATE_HARPY_CHARM, PlayerRecord::default(), input);
        assert_eq!({ c.ints }[0], PLAYER_CALL_HARPY_CHARM_EFFECT);
        let (_, c, _) = run(PLAYER_ENTRY_UPDATE_MAX_TURRETS, PlayerRecord { who_am_i: 1, ..PlayerRecord::default() }, PlayerWorldInput { my_player: 0, ..input });
        assert_eq!({ c.kind } as i32, PLAYER_CMD_DONE as i32);
        let (_, c, _) = run(PLAYER_ENTRY_UPDATE_MAX_TURRETS, PlayerRecord { who_am_i: 1, ..PlayerRecord::default() }, PlayerWorldInput { my_player: 1, ..input });
        assert_eq!({ c.ints }[0], PLAYER_CALL_MAX_TURRETS_BODY);
    }

    #[test]
    fn armor_sets_start_with_the_effect_call() {
        let (status, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_UPDATE_ARMOR_SETS, PlayerCommand::default(), PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!(status, 0);
        assert_eq!({ c.ints }[0], PLAYER_CALL_SET_BONUS_EFFECT);
    }
}
