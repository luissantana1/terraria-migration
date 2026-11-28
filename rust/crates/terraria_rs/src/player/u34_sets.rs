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

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_UPDATE_SNAKE_BAND | PLAYER_ENTRY_UPDATE_AMMO_CYCLER | PLAYER_ENTRY_UPDATE_SENTRY_BACKPACK | PLAYER_ENTRY_CAP_ATTACK_SPEEDS)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_UPDATE_ARMOR_SETS => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_TIMER_CRIT => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_SNAPPING_STONE => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_SNAKE_BAND => update_snake_band(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_AMMO_CYCLER => update_ammo_cycler(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_SENTRY_BACKPACK => update_sentry_backpack(state, host, ctx, rng),
        PLAYER_ENTRY_UPDATE_HARPY_CHARM => Err(PLAYER_ERR_NOT_ADMITTED),
        PLAYER_ENTRY_UPDATE_MAX_TURRETS => Err(PLAYER_ERR_NOT_ADMITTED),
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
}
