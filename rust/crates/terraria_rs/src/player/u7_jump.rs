//! ABI 32 unit 7 `jump`. Entries 113, 114 and 115 are **ported and admitted** (N32-003); 112 is a stub.
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_JUMP_MOVEMENT (112): `JumpMovement()` -- stub
//! * entry PLAYER_ENTRY_UPDATE_JUMP_HEIGHT (113): `UpdateJumpHeight()` -- ported
//! * entry PLAYER_ENTRY_REFRESH_DOUBLE_JUMPS (114): `RefreshDoubleJumps()` -- ported
//! * entry PLAYER_ENTRY_CANCEL_JUMP_VISUALS (115): `CancelAllJumpVisualEffects(bool includeDownDash)` -- ported
//!
//! Source: pristine Player.cs JumpMovement 20689-21205 (DoubleJumpVisuals 22070-22199 is presentation: CALL 105),
//! UpdateJumpHeight 19712-19767, RefreshDoubleJumps 23051-23090, CancelAllJumpVisualEffects 36999-37014.
//!
//! The ported entries are one phase each, no draws, no host calls. UpdateJumpHeight writes the statics `jumpHeight` /
//! `jumpSpeed` (`state.statics`, written back by the host) and reads the mount's
//! `JumpHeight(velocity.X)` / `JumpSpeed(velocity.X)` from the facts (packed at the start; the entry does not change the
//! velocity) and `portableStoolInfo.IsInUse` from the helper bits.
//!
//! Ids: presentation and service `player_unit_id(7, 0..=999)` = 207000..=207999 (none used yet); the C# host side is
//! `csharp/common/PortDiag/PlayerUnit7Jump.cs` (`PresentationUnit7` / `ServiceUnit7`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = false;

/// Per-entry admission: the three small entries are done.
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_UPDATE_JUMP_HEIGHT | PLAYER_ENTRY_REFRESH_DOUBLE_JUMPS | PLAYER_ENTRY_CANCEL_JUMP_VISUALS)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (ctx, rng);
    if host.is_some() {
        return Err(PLAYER_ERR_BAD_STATE); // none of the ported entries yields
    }
    match state.args.kind as i32 {
        PLAYER_ENTRY_UPDATE_JUMP_HEIGHT => {
            update_jump_height(&mut state.record, &mut state.statics, &state.facts);
            finish(state, done())
        }
        PLAYER_ENTRY_REFRESH_DOUBLE_JUMPS => {
            refresh_double_jumps(&mut state.record);
            finish(state, done())
        }
        PLAYER_ENTRY_CANCEL_JUMP_VISUALS => {
            let include_down_dash = { state.args.ints }[0] != 0;
            cancel_all_jump_visual_effects(&mut state.record, include_down_dash);
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `UpdateJumpHeight()` (pristine 19712). `jumpHeight` / `jumpSpeed` are statics of `Player` (pristine 2495-2497).
pub fn update_jump_height(r: &mut PlayerRecord, st: &mut PlayerStatics, f: &PlayerFacts) {
    if r.jump_boost != 0 {
        st.jump_height = st.jump_height.max(20);
        st.jump_speed = cs_max_f32(st.jump_speed, 6.51);
    }
    if r.empress_brooch != 0 {
        r.jump_speed_boost += 1.8;
    }
    if r.frog_leg_jump_boost != 0 {
        r.jump_speed_boost += 2.4;
        r.extra_fall += 15;
    }
    if r.moon_lord_legs != 0 {
        r.jump_speed_boost += 1.8;
        r.extra_fall += 10;
        st.jump_height += 1;
    }
    if r.were_wolf != 0 {
        st.jump_height += 2;
        st.jump_speed += 0.2;
    }
    if f.helper(PLAYER_HELPER_STOOL_IN_USE) {
        st.jump_height += 5;
    }
    st.jump_speed += r.jump_speed_boost;
    if f.mount_active() {
        if f.mount(PLAYER_MOUNT_STATS_ADDITIVE) {
            st.jump_height += f.mount_jump_height;
            st.jump_speed += f.mount_jump_speed;
        } else {
            st.jump_height = f.mount_jump_height;
            st.jump_speed = f.mount_jump_speed;
        }
    }
    if r.sticky != 0 {
        st.jump_height /= 10;
        st.jump_speed /= 5.0;
    }
    if r.dazed != 0 {
        st.jump_height /= 5;
        st.jump_speed /= 2.0;
    }
}

/// `RefreshDoubleJumps()` (pristine 23051).
pub fn refresh_double_jumps(r: &mut PlayerRecord) {
    r.is_performing_jump_down_dash = 0;
    if r.has_jump_option_cloud != 0 {
        r.can_jump_again_cloud = 1;
    }
    if r.has_jump_option_sandstorm != 0 {
        r.can_jump_again_sandstorm = 1;
    }
    if r.has_jump_option_blizzard != 0 {
        r.can_jump_again_blizzard = 1;
    }
    if r.has_jump_option_fart != 0 {
        r.can_jump_again_fart = 1;
    }
    if r.has_jump_option_sail != 0 {
        r.can_jump_again_sail = 1;
    }
    if r.has_jump_option_unicorn != 0 {
        r.can_jump_again_unicorn = 1;
    }
    if r.has_jump_option_santank != 0 {
        r.can_jump_again_santank = 1;
    }
    if r.has_jump_option_wall_of_flesh_goat != 0 {
        r.can_jump_again_wall_of_flesh_goat = 1;
    }
    if r.has_jump_option_basilisk != 0 {
        r.can_jump_again_basilisk = 1;
    }
}

/// `CancelAllJumpVisualEffects(includeDownDash)` (pristine 36999). Pristine leaves the goat and basilisk flags alone.
pub fn cancel_all_jump_visual_effects(r: &mut PlayerRecord, include_down_dash: bool) {
    if include_down_dash {
        r.is_performing_jump_down_dash = 0;
    }
    r.is_performing_jump_cloud = 0;
    r.is_performing_jump_sandstorm = 0;
    r.is_performing_jump_blizzard = 0;
    r.is_performing_jump_fart = 0;
    r.is_performing_jump_sail = 0;
    r.is_performing_jump_unicorn = 0;
    r.is_performing_jump_santank = 0;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(entry: i32, args: PlayerCommand, record: PlayerRecord, facts: PlayerFacts) -> PlayerRecord {
        let (status, state, command) = crate::player::tests::run_entry(entry, args, record, facts, PlayerWorldInput::default());
        assert_eq!((status, { command.kind }), (0, PLAYER_CMD_DONE), "entry {entry}");
        state.record
    }

    fn jump(record: PlayerRecord, statics: PlayerStatics, facts: PlayerFacts) -> (PlayerRecord, PlayerStatics) {
        let mut r = record;
        let mut st = statics;
        update_jump_height(&mut r, &mut st, &facts);
        (r, st)
    }

    #[test]
    fn jump_height_stacks_boosts_then_mount_then_debuffs() {
        let st = PlayerStatics { jump_height: 15, jump_speed: 5.01, ..PlayerStatics::default() };
        let base = PlayerRecord { jump_boost: 1, frog_leg_jump_boost: 1, were_wolf: 1, ..PlayerRecord::default() };
        let (r, s) = jump(base, st, PlayerFacts::default());
        // jumpBoost: 20 / 6.51; werewolf +2 / +0.2; frog legs boost 2.4 -> speed 6.51 + 0.2 + 2.4.
        assert_eq!(({ s.jump_height }, { r.extra_fall }), (22, 15));
        assert_eq!({ s.jump_speed }, (6.51f32 + 0.2f32) + 2.4f32);
        let mounted = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, mount_jump_height: 10, mount_jump_speed: 4.0, ..PlayerFacts::default() };
        let (_, s) = jump(PlayerRecord { sticky: 1, ..base }, st, mounted);
        assert_eq!(({ s.jump_height }, { s.jump_speed }), (1, 4.0 / 5.0));
        let additive = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE | PLAYER_MOUNT_STATS_ADDITIVE, ..mounted };
        let (_, s) = jump(PlayerRecord::default(), st, additive);
        assert_eq!({ s.jump_height }, 25);
        // Through the pump: the entry finishes in one step.
        run(PLAYER_ENTRY_UPDATE_JUMP_HEIGHT, PlayerCommand::default(), base, PlayerFacts::default());
    }

    #[test]
    fn double_jumps_refresh_and_visuals_cancel() {
        let r = PlayerRecord { has_jump_option_cloud: 1, has_jump_option_basilisk: 1, is_performing_jump_down_dash: 1, ..PlayerRecord::default() };
        let r = run(PLAYER_ENTRY_REFRESH_DOUBLE_JUMPS, PlayerCommand::default(), r, PlayerFacts::default());
        assert_eq!(({ r.can_jump_again_cloud }, { r.can_jump_again_basilisk }, { r.can_jump_again_fart }, { r.is_performing_jump_down_dash }), (1, 1, 0, 0));
        let r = PlayerRecord { is_performing_jump_down_dash: 1, is_performing_jump_santank: 1, is_performing_jump_basilisk: 1, ..PlayerRecord::default() };
        let mut keep = PlayerCommand::default();
        keep.ints[0] = 0;
        let kept = run(PLAYER_ENTRY_CANCEL_JUMP_VISUALS, keep, r, PlayerFacts::default());
        assert_eq!(({ kept.is_performing_jump_down_dash }, { kept.is_performing_jump_santank }, { kept.is_performing_jump_basilisk }), (1, 0, 1));
        let mut all = PlayerCommand::default();
        all.ints[0] = 1;
        let cleared = run(PLAYER_ENTRY_CANCEL_JUMP_VISUALS, all, r, PlayerFacts::default());
        assert_eq!({ cleared.is_performing_jump_down_dash }, 0);
    }
}
