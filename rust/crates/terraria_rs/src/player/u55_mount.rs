//! ABI 42 unit 55 `mount` (plans/61 unit 44c): `Mount.Dismount` (880), `SetMount` (881), `TryDismount` (882),
//! `CheckMountBuff` (883) and `TryEarlyDismount` (884), **ported**. The mount is `state.statics.mount` (the packed
//! `Player.mount`); the rewriter mode `mount-unit-boundaries` wraps the managed methods, so every caller (the existing
//! CALLs 160, 161, 169, 180, 639, the item use, the network) reaches these bodies when the mount is the player's own.
//!
//! Pristine: Mount.cs Dismount 6214, SetMount 6269, FinalizeMountData 6390, CanDismountWithResult 6690, TryDismount
//! 6201-6212, CheckMountBuff 5341, TryEarlyDismount 6705, Reset 680; Collision.TryChangingSizeFromBottomCenter 2495.
//!
//! Native: the buffs (`buffs::clear_buff`, `find_buff_index`, `add_buff`), the size change over the held grid (writing the
//! `Collision` statics), `Reset`, the mount-specific objects, the `PlayerSize` delegates. Host: `NetMessage.SendData(13)`
//! (NET_SEND), and CALL [`PLAYER_CALL_MOUNT_FX`] for what is presentation or outside the record: `StopPettingAnimal`,
//! `DoSpawnDust` (client dust, draws `Main.rand` there), the `shadowPos` shifts, the PalChillet sound and the achievement.
//!
//! Args: Dismount ints[0] ignoreEffect; SetMount ints[0] the mount type. TryDismount returns its bool in DONE ints[0].
//! Locals: locals[0] ignoreEffect of the dismount, locals[1] the DONE value, locals[2] `Cart` before the dismount.

use super::buffs;
use super::mount::{dont_dismount_when_cced, mount_count, player_size, SPEC_DRILL, SPEC_EXTRA_FRAME, SPEC_NONE, SPEC_SELECTIVE_FLYING};
use super::*;
use crate::tile_grid::TrsRectangle;

/// Admitted: the five entries.
pub const ADMITTED: bool = true;

/// Per-entry admission.
pub fn admits(entry: i32) -> bool {
    ADMITTED
        && matches!(
            entry,
            PLAYER_ENTRY_MOUNT_DISMOUNT | PLAYER_ENTRY_MOUNT_SET_MOUNT | PLAYER_ENTRY_MOUNT_TRY_DISMOUNT | PLAYER_ENTRY_MOUNT_CHECK_BUFF
                | PLAYER_ENTRY_MOUNT_TRY_EARLY_DISMOUNT | PLAYER_ENTRY_MOUNT_UPDATE_FRAME | PLAYER_ENTRY_MOUNT_UPDATE_EFFECTS
                | PLAYER_ENTRY_MOUNT_HOVER | PLAYER_ENTRY_MOUNT_UPDATE_DRILL | PLAYER_ENTRY_MOUNT_USE_DRILL | PLAYER_ENTRY_MOUNT_USE_ABILITY
                | PLAYER_ENTRY_MOUNT_AIM_ABILITY | PLAYER_ENTRY_MOUNT_START_ABILITY_CHARGE
        )
}

// Phases. The dismount body is shared: Dismount starts at D_START, the checks jump there when they dismount.
const D_START: u16 = 100;
const D_DUST: u16 = 101;
const D_RESET: u16 = 102;
const D_SIZE: u16 = 103;
const D_DONE: u16 = 104;
const S_BUFF: u16 = 1;
const S_SIZE: u16 = 2;
const S_SHADOWS: u16 = 3;
const S_SPECIFIC: u16 = 4;
const S_ACHIEVEMENT: u16 = 5;
const S_DONE: u16 = 6;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let entry = state.args.kind as i32;
    match entry {
        PLAYER_ENTRY_MOUNT_UPDATE_FRAME => return super::u55_mount_frame::update_frame(state, rng),
        PLAYER_ENTRY_MOUNT_UPDATE_EFFECTS => return super::u55_mount_frame::update_effects(state, host, ctx, rng),
        PLAYER_ENTRY_MOUNT_HOVER => return super::u55_mount_ability::hover(state, host),
        PLAYER_ENTRY_MOUNT_UPDATE_DRILL => return super::u55_mount_ability::update_drill(state),
        PLAYER_ENTRY_MOUNT_USE_DRILL => return super::u55_mount_ability::use_drill(state, host),
        PLAYER_ENTRY_MOUNT_USE_ABILITY => return super::u55_mount_ability::use_ability(state, rng),
        PLAYER_ENTRY_MOUNT_AIM_ABILITY => return super::u55_mount_ability::aim_ability(state),
        PLAYER_ENTRY_MOUNT_START_ABILITY_CHARGE => return super::u55_mount_ability::start_ability_charge(state),
        _ => {}
    }
    if state.phase >= D_START {
        return dismount(state);
    }
    match entry {
        PLAYER_ENTRY_MOUNT_DISMOUNT => {
            state.locals[0] = (state.args.ints[0] != 0) as i32;
            state.locals[1] = 0;
            state.phase = D_START;
            dismount(state)
        }
        PLAYER_ENTRY_MOUNT_SET_MOUNT => set_mount(state),
        PLAYER_ENTRY_MOUNT_TRY_DISMOUNT => {
            // TryDismount: TryDismountWithResult(...) == Succeeded.
            if can_dismount(state)? {
                return begin_dismount(state, 1);
            }
            finish(state, done_with(0, 0.0))
        }
        PLAYER_ENTRY_MOUNT_CHECK_BUFF => {
            // `if (_type != -1 && mountedPlayer.FindBuffIndex(_data.buff) == -1) TryDismount(mountedPlayer);`
            let m = state.statics.mount;
            if m.type_ != -1 {
                let buff = m.row().map_err(|_| PLAYER_ERR_MOUNT)?.buff;
                if buffs::find_buff_index(&state.record, buff)? == -1 && can_dismount(state)? {
                    return begin_dismount(state, 0);
                }
            }
            finish(state, done())
        }
        PLAYER_ENTRY_MOUNT_TRY_EARLY_DISMOUNT => {
            // `if (Active && _data.dismountsOnItemUse && CanDismount(player)) Dismount(player);`
            let m = state.statics.mount;
            if m.is_active() && m.row().map_err(|_| PLAYER_ERR_MOUNT)?.dismounts_on_item_use && can_dismount(state)? {
                return begin_dismount(state, 0);
            }
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

fn begin_dismount(state: &mut PlayerState, result: i32) -> Result<PlayerCommand, i32> {
    state.locals[0] = 0;
    state.locals[1] = result;
    state.phase = D_START;
    dismount(state)
}

/// The CALL of the host's mount effects ([`PLAYER_CALL_MOUNT_FX`]): op in ints[1], its argument in ints[2], floats[0..4].
fn fx(op: i32, arg: i32, floats: [f32; 4]) -> PlayerCommand {
    let mut c = call(PLAYER_CALL_MOUNT_FX);
    c.ints[1] = op;
    c.ints[2] = arg;
    let mut f = c.floats;
    f[..4].copy_from_slice(&floats);
    c.floats = f;
    c
}

/// `NetMessage.SendData(13, -1, -1, null, whoAmI)`, when pristine sends it: `!isDisplayDollOrInanimate && whoAmI ==
/// Main.myPlayer`.
fn player_sync(state: &PlayerState) -> Option<PlayerCommand> {
    let r = &state.record;
    if r.is_display_doll_or_inanimate != 0 || r.who_am_i != state.input.my_player {
        return None;
    }
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = 13;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = r.who_am_i;
    Some(c)
}

/// `Hitbox`: `new Rectangle((int)position.X, (int)position.Y, width, height)`.
fn hitbox(r: &PlayerRecord) -> TrsRectangle {
    TrsRectangle { x: r.position_x as i32, y: r.position_y as i32, width: r.width, height: r.height }
}

/// `Collision.TryChangingSizeFromBottomCenter(mountedPlayer.Hitbox, 20, 42, out changedHitbox)` over the held grid; the
/// `Collision` statics it writes go to `state.statics`.
fn try_changing_size(state: &mut PlayerState) -> Result<(bool, TrsRectangle), i32> {
    let hit = hitbox(&state.record);
    let (max_x, max_y) = (state.input.max_tiles_x, state.input.max_tiles_y);
    let s = &mut state.statics;
    let mut flags = [
        s.collision_flag(COLLISION_UP),
        s.collision_flag(COLLISION_DOWN),
        s.collision_flag(COLLISION_STAIR),
        s.collision_flag(COLLISION_STAIR_FALL),
        s.collision_flag(COLLISION_SLOPING),
    ];
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    let out = crate::tile_grid::try_changing_size_from_bottom_center(g, &mut flags, hit, 20, 42, max_x, max_y)?;
    let [up, down, stair, stair_fall, sloping] = flags;
    s.set_slope_collision(stair, stair_fall, sloping, up, down);
    Ok(out)
}

/// `CanDismount(mountingPlayer)`: `CanDismountWithResult(...) == Succeeded`.
fn can_dismount(state: &mut PlayerState) -> Result<bool, i32> {
    let r = &state.record;
    let cced = r.frozen != 0 || r.webbed != 0 || r.stoned != 0;
    if dont_dismount_when_cced(state.statics.mount.type_) && cced {
        return Ok(false);
    }
    Ok(try_changing_size(state)?.0)
}

/// `Dismount(mountedPlayer, ignoreEffect)`; DONE carries locals[1] (TryDismount's true).
fn dismount(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    loop {
        match state.phase {
            D_START => {
                let mut m = state.statics.mount;
                if !m.is_active() {
                    return finish(state, done_with(state.locals[1], 0.0));
                }
                let cart = m.cart();
                m.active = 0;
                let buff = m.row().map_err(|_| PLAYER_ERR_MOUNT)?.buff;
                buffs::clear_buff(&mut state.record, buff)?;
                m.set_specific(SPEC_NONE);
                let r = &mut state.record;
                if matches!(m.type_, 55 | 56) && r.no_items != 0 && r.cursed == 0 {
                    r.no_items = 0;
                }
                if cart {
                    r.cart_flip = 0;
                    r.last_boost_x = 0.0;
                    r.last_boost_y = 0.0;
                }
                r.full_rotation = 0.0;
                r.full_rotation_origin_x = 0.0;
                r.full_rotation_origin_y = 0.0;
                state.statics.mount = m;
                // `if (petting.isPetting && petting.mount) StopPettingAnimal();` (the petting state is the host's).
                return yield_at(state, D_DUST, fx(MOUNT_FX_STOP_PETTING, 0, [0.0; 4]));
            }
            D_DUST => {
                state.phase = D_RESET;
                if state.locals[0] == 0 {
                    return yield_at(state, D_RESET, fx(MOUNT_FX_SPAWN_DUST, 1, [0.0; 4]));
                }
            }
            D_RESET => {
                let mut m = state.statics.mount;
                m.reset();
                state.statics.mount = m;
                state.phase = D_SIZE;
                if let Some(c) = player_sync(state) {
                    return yield_at(state, D_SIZE, c);
                }
            }
            D_SIZE => {
                let (fits, changed) = try_changing_size(state)?;
                let r = &mut state.record;
                if fits {
                    let (vx, vy) = (changed.x as f32 - r.position_x, changed.y as f32 - r.position_y);
                    r.position_x += vx;
                    r.position_y += vy;
                    r.width = 20;
                    r.height = 42;
                    return yield_at(state, D_DONE, fx(MOUNT_FX_SHADOWS, 0, [vx, vy, 0.0, 0.0]));
                }
                r.position_y += r.height as f32;
                r.width = 20;
                r.height = 42;
                r.position_y -= r.height as f32;
                state.phase = D_DONE;
            }
            D_DONE => return finish(state, done_with(state.locals[1], 0.0)),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// `SetMount(m, mountedPlayer)` and `FinalizeMountData(m, mountedPlayer)`.
fn set_mount(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let m_type = state.args.ints[0];
    loop {
        match state.phase {
            0 => {
                let mut m = state.statics.mount;
                if m.type_ == m_type || m_type <= -1 || m_type >= mount_count() || (m_type == 5 && state.record.wet != 0) {
                    return finish(state, done());
                }
                if m.is_active() {
                    let buff = m.row().map_err(|_| PLAYER_ERR_MOUNT)?.buff;
                    buffs::clear_buff(&mut state.record, buff)?;
                    let r = &mut state.record;
                    if m.any_track_rider() {
                        r.cart_flip = 0;
                        r.last_boost_x = 0.0;
                        r.last_boost_y = 0.0;
                    }
                    r.full_rotation = 0.0;
                    r.full_rotation_origin_x = 0.0;
                    r.full_rotation_origin_y = 0.0;
                    m.set_specific(SPEC_NONE);
                } else {
                    m.active = 1;
                }
                m.fly_time = 0;
                m.type_ = m_type;
                m.data_type = m_type;
                m.fatigue_max = m.row().map_err(|_| PLAYER_ERR_MOUNT)?.fatigue_max as f32;
                state.statics.mount = m;
                state.phase = S_BUFF;
                if let Some(c) = player_sync(state) {
                    return yield_at(state, S_BUFF, c);
                }
            }
            S_BUFF => {
                let buff = state.statics.mount.row().map_err(|_| PLAYER_ERR_MOUNT)?.buff;
                let input = state.input;
                state.phase = S_SIZE;
                if let Some(c) = buffs::add_buff(&mut state.record, &input, buff, 3600, false)? {
                    return yield_at(state, S_SIZE, c);
                }
            }
            S_SIZE => {
                let mut m = state.statics.mount;
                m.flip_draw = 0;
                let row = m.row().map_err(|_| PLAYER_ERR_MOUNT)?;
                let r = &mut state.record;
                if m.type_ == 44 {
                    r.velocity_x *= 0.2;
                    r.velocity_y *= 0.2;
                    r.dash = 0;
                    r.dash_type = 0;
                    r.dash_delay = 0;
                    r.dash_time = 0;
                }
                if m.type_ == 9 && m.ability_cooldown < 20 {
                    m.ability_cooldown = 20;
                }
                if m.type_ == 46 && m.ability_cooldown < 40 {
                    m.ability_cooldown = 40;
                }
                state.statics.mount = m;
                // The shadow shift is `shadowPos[i] = (shadowPos[i] + add) - sub` (two loops in pristine; per element the same).
                let shadows = match player_size(row.player_size).map_err(|_| PLAYER_ERR_MOUNT)? {
                    Some((sx, sy)) => {
                        let (bx, by) = (r.position_x + r.width as f32 / 2.0, r.position_y + r.height as f32);
                        let add = ((r.width / 2) as f32, r.height as f32);
                        r.width = sx as i32;
                        r.height = sy as i32;
                        r.position_x = bx - sx / 2.0;
                        r.position_y = by - r.height as f32;
                        [add.0, add.1, (r.width / 2) as f32, r.height as f32]
                    }
                    None => {
                        let add = r.height as f32;
                        r.position_y += r.height as f32;
                        r.height = 42 + row.height_boost;
                        r.position_y -= r.height as f32;
                        [0.0, add, 0.0, r.height as f32]
                    }
                };
                return yield_at(state, S_SHADOWS, fx(MOUNT_FX_SHADOWS, 0, shadows));
            }
            S_SHADOWS => {
                // ResetAdvancedShadows(); the drills' rotation origin; the PalChillet sound (62..=65).
                let t = state.statics.mount.type_;
                let r = &mut state.record;
                r.available_advanced_shadows_count = 0;
                if t == 7 || t == 8 {
                    r.full_rotation_origin_x = (r.width / 2) as f32;
                    r.full_rotation_origin_y = (r.height / 2) as f32;
                }
                state.phase = S_SPECIFIC;
                if (62..=65).contains(&t) {
                    return yield_at(state, S_SPECIFIC, fx(MOUNT_FX_PAL_CHILLET_SOUND, 0, [0.0; 4]));
                }
            }
            S_SPECIFIC => {
                let mut m = state.statics.mount;
                match m.type_ {
                    8 => m.set_specific(SPEC_DRILL),
                    35 => m.set_specific(SPEC_EXTRA_FRAME),
                    54 => m.set_specific(SPEC_SELECTIVE_FLYING),
                    _ => {}
                }
                // FinalizeMountData: a display doll's drill diode points its way.
                if m.type_ == 8 && state.record.is_display_doll_or_inanimate != 0 {
                    m.drill_diode_rotation = if state.record.direction == -1 { std::f32::consts::PI } else { 0.0 };
                }
                state.statics.mount = m;
                return yield_at(state, S_ACHIEVEMENT, fx(MOUNT_FX_SPAWN_DUST, 0, [0.0; 4]));
            }
            S_ACHIEVEMENT => {
                state.phase = S_DONE;
                if state.statics.mount.type_ == 38 && state.record.who_am_i == state.input.my_player {
                    return yield_at(state, S_DONE, fx(MOUNT_FX_ACHIEVEMENT, 32, [0.0; 4]));
                }
            }
            S_DONE => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::mount_data_table::mount_data;
    use crate::player::mount_record::MountRecord;
    use crate::player::tests::{resume, tables_empty};
    use crate::player::tests_grid::{grid_tiles, solid_below};

    /// Run `entry` to DONE on a 64 x 128 grid with ground from row 40 (y 640), every command answered with nothing.
    fn drive(entry: i32, ints: &[i32], mount: MountRecord, record: PlayerRecord) -> (Box<PlayerState>, Vec<PlayerCommand>) {
        buffs::tests::install_test_table();
        let (ps, ns, js) = tables_empty();
        let mut args = PlayerCommand { kind: entry as u16, ..PlayerCommand::default() };
        for (k, v) in ints.iter().enumerate() {
            args.ints[k] = *v;
        }
        let statics = PlayerStatics { mount, ..PlayerStatics::default() };
        let input = PlayerWorldInput { my_player: 255, net_mode: 2, max_tiles_x: 64, max_tiles_y: 128, ..PlayerWorldInput::default() };
        let mut state = Box::new(PlayerState::default());
        let mut command = PlayerCommand::default();
        let status = trs_player_update_start(&args, &record, &PlayerFacts::default(), &statics, &input, &PlayerRng::default(), ps.as_ptr(), 255, ns.as_ptr(), 200, js.as_ptr(), 1000, std::ptr::null_mut(), 0, &mut *state, &mut command);
        assert_eq!(status, 0);
        let mut out = vec![command];
        for _ in 0..32 {
            if command.kind == PLAYER_CMD_DONE {
                return (state, out);
            }
            let (status, next, c) = resume(&state, PlayerHostResult::default());
            assert_eq!(status, 0);
            state = next;
            command = c;
            out.push(c);
        }
        panic!("no DONE");
    }

    /// A 64 x 128 grid of solid dirt (type 0) from row 40 down, and at row `ceiling` when given (as u11's floor grid).
    fn ground(ceiling: Option<usize>) -> std::sync::MutexGuard<'static, ()> {
        let guard = grid_tiles(64, 128, |_, y| {
            let mut t = solid_below(y, 40);
            if Some(y) == ceiling {
                t.s_header = 0x20;
            }
            t
        });
        let mut solid = [0u8; 1024];
        solid[0] = 1;
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), zero.as_ptr(), 1024), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_closed_door_rules(zero.as_ptr(), 1024), 0);
        let (conveyor, ints) = ([0i8; 1024], [0i32; 1024]);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_collision_completion_rules(conveyor.as_ptr(), zero.as_ptr(), zero.as_ptr(), zero.as_ptr(), ints.as_ptr(), zero.as_ptr(), 1024), 0);
        guard
    }

    fn standing() -> PlayerRecord {
        PlayerRecord { who_am_i: 0, position_x: 800.0, position_y: 598.0, width: 20, height: 42, ..Default::default() }
    }

    fn idle() -> MountRecord {
        let mut m = MountRecord::default();
        m.reset();
        m.data_type = -1;
        m
    }

    #[test]
    fn set_mount_takes_the_row_size_and_buff() {
        let _g = ground(None);
        // Bunny (type 0): no PlayerSize, heightBoost 20, buff 90; the bottom stays at 640.
        let (state, out) = drive(PLAYER_ENTRY_MOUNT_SET_MOUNT, &[0], idle(), standing());
        let m = state.statics.mount;
        assert_eq!(({ m.type_ }, { m.data_type }, { m.active }, { state.record.height }, { state.record.position_y }), (0, 0, 1, 62, 578.0));
        assert!(buffs::find_buff_index(&state.record, 90).unwrap() >= 0);
        let fx_ops: Vec<i32> = out.iter().filter(|c| c.kind == PLAYER_CMD_CALL).map(|c| { c.ints }[1]).collect();
        assert_eq!(fx_ops, vec![MOUNT_FX_SHADOWS, MOUNT_FX_SPAWN_DUST]);
        // Bat (PlayerSize 20 x 18) from the bottom centre.
        let bat = (0..mount_count()).find(|t| mount_data(*t).map_or(false, |r| r.player_size == 1)).unwrap();
        let (state, _) = drive(PLAYER_ENTRY_MOUNT_SET_MOUNT, &[bat], idle(), standing());
        assert_eq!(({ state.record.width }, { state.record.height }, { state.record.position_x }, { state.record.position_y }), (20, 18, 800.0, 622.0));
        // The drill gets its specific object, beams aimed at -1, and the rotation origin.
        let (state, _) = drive(PLAYER_ENTRY_MOUNT_SET_MOUNT, &[8], idle(), standing());
        let m = state.statics.mount;
        assert_eq!(({ m.spec_kind }, { m.drill_beam0_cur_tile_target_x }, { m.drill_beam7_cur_tile_target_y }, { m.drill_beam7_cooldown }), (SPEC_DRILL, -1, -1, 0));
        assert_eq!({ state.record.full_rotation_origin_x }, 10.0);
        // Out of range: nothing.
        let (state, out) = drive(PLAYER_ENTRY_MOUNT_SET_MOUNT, &[mount_count()], idle(), standing());
        assert_eq!((out.len(), { state.statics.mount.active }), (1, 0));
    }

    #[test]
    fn dismount_resets_clears_the_buff_and_stands_up() {
        let _g = ground(None);
        let (mounted, _) = drive(PLAYER_ENTRY_MOUNT_SET_MOUNT, &[0], idle(), standing());
        let (state, out) = drive(PLAYER_ENTRY_MOUNT_TRY_DISMOUNT, &[], mounted.statics.mount, mounted.record);
        let m = state.statics.mount;
        assert_eq!(({ out.last().unwrap().ints }[0], { m.active }, { m.type_ }, { m.data_type }, { m.idle_time_next }), (1, 0, -1, 0, -1));
        assert_eq!(buffs::find_buff_index(&state.record, 90).unwrap(), -1);
        assert_eq!(({ state.record.width }, { state.record.height }, { state.record.position_y }), (20, 42, 598.0));
        // ignoreEffect: no dust CALL.
        let (_, out) = drive(PLAYER_ENTRY_MOUNT_DISMOUNT, &[1], mounted.statics.mount, mounted.record);
        assert!(!out.iter().any(|c| c.kind == PLAYER_CMD_CALL && { c.ints }[1] == MOUNT_FX_SPAWN_DUST));
        // CheckMountBuff with the buff present: nothing; without it: dismount.
        let (state, _) = drive(PLAYER_ENTRY_MOUNT_CHECK_BUFF, &[], mounted.statics.mount, mounted.record);
        assert_eq!({ state.statics.mount.active }, 1);
        let mut unbuffed = mounted.record;
        buffs::clear_buff(&mut unbuffed, 90).unwrap();
        let (state, _) = drive(PLAYER_ENTRY_MOUNT_CHECK_BUFF, &[], mounted.statics.mount, unbuffed);
        assert_eq!({ state.statics.mount.active }, 0);
        // A CCed snail (55) cannot dismount.
        let mut snail = mounted.statics.mount;
        snail.type_ = 55;
        let (state, out) = drive(PLAYER_ENTRY_MOUNT_TRY_DISMOUNT, &[], snail, PlayerRecord { frozen: 1, ..mounted.record });
        assert_eq!(({ out.last().unwrap().ints }[0], { state.statics.mount.active }), (0, 1));
    }

    #[test]
    fn dismount_under_a_low_ceiling_fails_the_check() {
        // A ceiling at row 38 (y 608): a rat-sized player at the floor cannot grow to 42.
        let _g = ground(Some(38));
        let rat = (0..mount_count()).find(|t| mount_data(*t).map_or(false, |r| r.player_size == 3)).unwrap();
        let mut m = idle();
        m.active = 1;
        m.type_ = rat;
        m.data_type = rat;
        let small = PlayerRecord { position_y: 626.0, width: 14, height: 14, ..standing() };
        let (state, out) = drive(PLAYER_ENTRY_MOUNT_TRY_DISMOUNT, &[], m, small);
        assert_eq!(({ out.last().unwrap().ints }[0], { state.statics.mount.active }), (0, 1));
    }

    #[test]
    fn unit_55_admits_its_thirteen_entries() {
        for e in 880..=892 {
            assert!(player_admitted(e), "{e}");
        }
        assert!(!player_admitted(893));
        assert!(!player_admitted(700));
    }
}
