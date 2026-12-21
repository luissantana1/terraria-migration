//! ABI 32 unit 3 `body_c`: segment C of `Player.Update(int i)` (entry 16), phases 2000..=2999. **Ported.**
//!
//! Source: pristine Player.cs 26498-27155: `if (pulley) {..} else if (grappling[0] == -1 && !tongued) {..} else {..}`
//! up to (not including) `else if (!flag19)` (27156): the pulley/rope block, the movement-speed modifiers, mount speeds,
//! HorizontalMovement / JumpMovement / DashMovement / wall / CarpetMovement (CALLs), gravity control, flag19 / flag20,
//! CCed, wing flight start, rocket boots.
//!
//! Hand-over (body.rs):
//! * pulley, grappled/tongued (`else { UpdateControlHolds(); }`, pristine 27596, run here) and CCed paths:
//!   `segment_next(D_AFTER_BRANCH)` (pristine 27600);
//! * the CCed-else path: `segment_next(D_MID_BRANCH)` at `else if (!flag19)` with `locals[BODY_FLAG19]` /
//!   `locals[BODY_FLAG20]`. When the preceding `if (rocketDelay > 0)` branch was taken (run here), `else if (!flag19)`
//!   must not run: C hands over at D_MID_BRANCH with `locals[BODY_FLAG19] = 1`. That is exact, because flag19 is dead
//!   after 27156 (its only later read is that condition), and D then continues at 27561 as pristine does.
//!
//! No `Main.rand` draws in this range. Locals living across a yield use `scratch` / `scratch_f` (cleared at hand-over).
//!
//! Ids: presentation and service `player_unit_id(3, 0..=999)` = 203000..=203999; the C# host side is
//! `csharp/common/PortDiag/PlayerUnit3BodyC.cs` (`PresentationUnit3` / `ServiceUnit3`).
//! * 203000 PRES_SOUND_ITEM8: `SoundEngine.PlaySound(SoundID.Item8, position)` (gravity flip)
//! * 203001 PRES_SOUND_ITEM32: `SoundID.Item32` (wing flap)
//! * 203002 PRES_SOUND_ITEM13: `SoundID.Item13` (rocket boots)
//! * 203003 PRES_SOUND_ITEM24: `SoundID.Item24` (rocket boots)
//! * 203100 SVC_IS_ROPE: i1 = x, i2..i4 = y -> ints[0..3] = `WorldGen.IsRope(x, y)` for each y
//! * 203101 SVC_PULLEY_CAMERA: local player only: if i1 `Main.cameraX = Main.cameraX + f0 - f1`; then
//!   `Main.cameraX += f2 - f3; Main.cameraX = MathHelper.Clamp(Main.cameraX, -32f, 32f)`
//! * 203102 SVC_MOUNT_FISHRON_SPECIAL: bool `MountFishronSpecial`
//! * 203103 (Minecart.OnTrack) is native since ABI 42 unit 47 (`minecart::player_on_track`).

use super::body::{segment_next, BODY_FLAG19, BODY_FLAG20, D_AFTER_BRANCH, D_MID_BRANCH, SEGMENT_C};
use super::*;

/// The whole segment is ported.
pub const ADMITTED: bool = true;

pub const PRES_SOUND_ITEM8: i32 = player_unit_id(3, 0);
pub const PRES_SOUND_ITEM32: i32 = player_unit_id(3, 1);
pub const PRES_SOUND_ITEM13: i32 = player_unit_id(3, 2);
pub const PRES_SOUND_ITEM24: i32 = player_unit_id(3, 3);
pub const SVC_IS_ROPE: i32 = player_unit_id(3, 100);
pub const SVC_PULLEY_CAMERA: i32 = player_unit_id(3, 101);
pub const SVC_MOUNT_FISHRON_SPECIAL: i32 = player_unit_id(3, 102);

// Phases ("the step to run now"). A step reached through a yield reads the host answer.
const P_START: u16 = SEGMENT_C; // 2000
// pulley
const P_PULLEY_ROPE: u16 = 2010; // IsRope answers
const P_PULLEY_REFRESH: u16 = 2011; // CALL RefreshDoubleJumps
const P_PULLEY_FIELDS: u16 = 2012; // fields, CALL DashMovement
const P_PULLEY_HOLDS: u16 = 2013; // CALL UpdateControlHolds
const P_HAND_AFTER: u16 = 2014; // segment_next(D_AFTER_BRANCH)
// main branch
const P_MODIFIERS: u16 = 2100; // after WingAirLogicTweaks: speed modifiers, mount speeds
const P_FISHRON: u16 = 2101; // MountFishronSpecial answer
const P_ROLLER: u16 = 2102; // roller skates CALL
const P_ABILITY: u16 = 2103; // CALL mount.AbilityRecovery
const P_CART: u16 = 2104; // cart check (OnTrack service)
const P_DRILL: u16 = 2106; // mount type 8: UpdateDrill
const P_HORIZONTAL: u16 = 2107; // CALL HorizontalMovement
const P_GRAVITY: u16 = 2108; // gravity control
const P_HOVER: u16 = 2109; // mount hover start, CALL UpdateControlHolds
const P_JUMP: u16 = 2110; // sandStorm = false, CALL JumpMovement
const P_AFTER_JUMP: u16 = 2111; // wing/rocket time, CancelAllJumpVisualEffects(false)
const P_DASH: u16 = 2112; // CALL DashMovement
const P_WALL: u16 = 2113; // CALL WallClimbMovement / WallslideMovement
const P_CARPET: u16 = 2114; // CALL CarpetMovement
const P_DOUBLE_JUMP_VISUALS: u16 = 2115; // CALL DoubleJumpVisuals
const P_FLAGS: u16 = 2116; // canRocket, flight reset (CALL mount.ResetFlightTime)
const P_FLAG19: u16 = 2117; // flag19 / flag20, CCed split
const P_CCED: u16 = 2118; // CCed: gravity, CancelAllJumpVisualEffects()
const P_WING_MOVEMENT: u16 = 2120; // CALL WingMovement
const P_WING_FRAME: u16 = 2121; // CALL WingFrame(flag19)
const P_ROCKETS: u16 = 2122; // cart ramp, rocket time to wing time, flap sound
const P_ROCKET_BOOTS: u16 = 2123; // rocket boots start (sound)
const P_ROCKET_COUNTERS: u16 = 2124; // counters, rocketDelay split
const P_ROCKET_DELAY: u16 = 2125; // after RocketBootVisuals: the rocketDelay > 0 branch
// grappled / tongued
const P_GRAPPLED_DONE: u16 = 2020;

// scratch slots
const S_NUM36: usize = 0;
const S_NUM37: usize = 1;
const S_FLAG19: usize = 2;
const S_FLAG20: usize = 3;
const S_CAM_A: usize = 4;
const SF_CAM_A_POS: usize = 0;
const SF_CAM_A_X: usize = 1;
const SF_CAM_B_POS: usize = 2;
const SF_CAM_B_X: usize = 3;

fn b(v: u8) -> bool {
    v != 0
}

/// `mount.CanUseWings` (true without a mount).
fn can_use_wings(f: &PlayerFacts) -> bool {
    !f.mount_active() || f.mount(PLAYER_MOUNT_CAN_USE_WINGS)
}

/// `Player.CCed`.
fn cced(r: &PlayerRecord) -> bool {
    b(r.frozen) || b(r.webbed) || b(r.stoned)
}

fn trying_to_hover_down(r: &PlayerRecord) -> bool {
    b(r.control_down) || b(r.try_keeping_hovering_down)
}

fn trying_to_hover_up(r: &PlayerRecord) -> bool {
    b(r.control_up) || b(r.try_keeping_hovering_up)
}

/// DoubleJumpVisuals' branch choice (pristine Player.cs 22070), in the handler's order, as a mask: 1 cloud, 2 sandstorm,
/// 4 fart, 8 unicorn, 16 sail, 32 blizzard; 64 when the sandstorm gore is due (miscCounter % 3 == 0). The one state write,
/// `sandStorm = true`, is made here, in the sandstorm branch. The mask is the deferred part's payload.
fn double_jump_visuals_write(r: &mut PlayerRecord) -> i32 {
    let down = r.grav_dir == 1f32 && r.velocity_y < 0f32;
    let up = r.grav_dir == -1f32 && r.velocity_y > 0f32;
    let dir = down || up;
    let sail_dir = (r.grav_dir == 1f32 && r.velocity_y < 1f32) || (r.grav_dir == -1f32 && r.velocity_y > 1f32);
    let mut mask = 0;
    if b(r.is_performing_jump_cloud) && b(r.has_jump_option_cloud) && !b(r.can_jump_again_cloud) && (b(r.can_jump_again_sandstorm) || !b(r.has_jump_option_sandstorm)) && dir {
        mask |= 1;
    }
    if b(r.is_performing_jump_sandstorm) && b(r.has_jump_option_sandstorm) && !b(r.can_jump_again_sandstorm) && dir {
        mask |= 2;
        r.sand_storm = 1;
        if r.misc_counter % 3 == 0 {
            mask |= 64;
        }
    }
    if b(r.is_performing_jump_fart) && b(r.has_jump_option_fart) && !b(r.can_jump_again_fart) && dir {
        mask |= 4;
    }
    if b(r.is_performing_jump_unicorn) && b(r.has_jump_option_unicorn) && !b(r.can_jump_again_unicorn) && dir {
        mask |= 8;
    }
    if b(r.is_performing_jump_sail) && b(r.has_jump_option_sail) && !b(r.can_jump_again_sail) && sail_dir {
        mask |= 16;
    }
    if b(r.is_performing_jump_blizzard) && b(r.has_jump_option_blizzard) && !b(r.can_jump_again_blizzard) && dir {
        mask |= 32;
    }
    mask
}

fn call_b(id: i32, v: bool) -> PlayerCommand {
    let mut c = call(id);
    c.ints[1] = v as i32;
    c
}

fn solid(px: f32, py: f32, w: i32, h: i32, input: &PlayerWorldInput) -> Result<bool, i32> {
    solid_collision(px, py, w, h, false, input)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    // A state inside a nested entry (plan 72 10b-8, `nested.rs`) is not this unit's.
    if let Some(r) = super::nested::intercept(state, host, ctx, rng) {
        return r;
    }
    let _ = rng; // no draws in segment C
    if let Some(h) = host {
        if h.status != 0 {
            return Err(PLAYER_ERR_BAD_HOST);
        }
    }
    let mut host = host;
    loop {
        let h = host.take();
        let input = *ctx.input;
        let f = state.facts;
        match state.phase {
            P_START => {
                if h.is_some() {
                    return Err(PLAYER_ERR_BAD_STATE);
                }
                if b(state.record.pulley) {
                    return pulley_start(state);
                } else if state.record.grappling_at(0) == -1 && !b(state.record.tongued) {
                    let r = &state.record;
                    if r.wings_logic > 0 && r.velocity_y != 0.0 && !b(r.merman) && can_use_wings(&f) {
                        return yield_at(state, P_MODIFIERS, call(PLAYER_CALL_WING_AIR_LOGIC_TWEAKS));
                    }
                    state.phase = P_MODIFIERS;
                } else {
                    return yield_at(state, P_GRAPPLED_DONE, call(PLAYER_CALL_UPDATE_CONTROL_HOLDS));
                }
            }
            P_GRAPPLED_DONE | P_HAND_AFTER => return hand_over(state, D_AFTER_BRANCH),

            // ---- pulley (26498-26702) ----
            P_PULLEY_ROPE => {
                let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
                pulley_ropes(state, h, &input)?;
                if { state.args.ints }[0] == input.my_player {
                    let mut c = service(SVC_PULLEY_CAMERA);
                    c.ints[1] = state.scratch[S_CAM_A];
                    c.floats[0] = state.scratch_f[SF_CAM_A_POS];
                    c.floats[1] = state.scratch_f[SF_CAM_A_X];
                    c.floats[2] = state.scratch_f[SF_CAM_B_POS];
                    c.floats[3] = state.scratch_f[SF_CAM_B_X];
                    return yield_at(state, P_PULLEY_REFRESH, c);
                }
                state.phase = P_PULLEY_REFRESH;
            }
            P_PULLEY_REFRESH => return yield_at(state, P_PULLEY_FIELDS, call(PLAYER_CALL_REFRESH_DOUBLE_JUMPS)),
            P_PULLEY_FIELDS => {
                let r = &mut state.record;
                r.can_carpet = 1;
                r.carpet_frame = -1;
                r.wing_time = r.wing_time_max as f32;
                r.rocket_time = r.rocket_time_max;
                r.rocket_delay = 0;
                r.rocket_frame = 0;
                r.can_rocket = 0;
                r.rocket_release = 0;
                // Plan 72 10b-8 nested driver, group 2: the movement entries run inside the Update pump (were CALLs 1, 6, 10).
                return super::nested::begin(state, ctx, rng, PLAYER_ENTRY_DASH_MOVEMENT, [0; 8], P_PULLEY_HOLDS, call(PLAYER_CALL_DASH_MOVEMENT));
            }
            P_PULLEY_HOLDS => return yield_at(state, P_HAND_AFTER, call(PLAYER_CALL_UPDATE_CONTROL_HOLDS)),

            // ---- grappling[0] == -1 && !tongued (26703-27155) ----
            P_MODIFIERS => {
                speed_modifiers(&mut state.record, &f);
                if !f.mount_active() {
                    state.phase = P_HORIZONTAL;
                    continue;
                }
                mount_speeds(&mut state.record, &f);
                if f.mount_type == 12 {
                    return yield_at(state, P_FISHRON, service(SVC_MOUNT_FISHRON_SPECIAL));
                }
                state.phase = P_ROLLER;
            }
            P_FISHRON => {
                let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
                if h.bool_value == 0 {
                    let r = &mut state.record;
                    r.run_acceleration /= 2.0;
                    r.max_run_speed /= 2.0;
                }
                state.phase = P_ROLLER;
            }
            P_ROLLER => {
                // MountID.Sets.IsRollerSkates = {57, 58, 59, 60}
                if (57..=60).contains(&{ f.mount_type }) {
                    return yield_at(state, P_ABILITY, call(PLAYER_CALL_ROLLER_SKATE_MOVEMENT));
                }
                state.phase = P_ABILITY;
            }
            P_ABILITY => {
                // ABI 42: mount.AbilityRecovery() runs natively on the packed mount (was CALL 165).
                let mut mount = state.statics.mount;
                mount.ability_recovery().map_err(|_| PLAYER_ERR_MOUNT)?;
                state.statics.mount = mount;
                state.phase = P_CART;
            }
            P_CART => {
                state.phase = P_DRILL;
                if !(f.mount(PLAYER_MOUNT_CART) && state.record.velocity_y == 0.0) {
                    continue;
                }
                // ABI 42 unit 47: Minecart.OnTrack natively (was service SVC_MINECART_ON_TRACK).
                let on = super::minecart::player_on_track(&state.record, &state.facts)?;
                let r = &mut state.record;
                if !on {
                    r.full_rotation = 0.0;
                    r.on_wrong_ground = 1;
                    r.run_slowdown = 0.2;
                    if (b(r.control_left) && b(r.release_left)) || (b(r.control_right) && b(r.release_right)) {
                        return yield_at(state, P_DRILL, call(PLAYER_CALL_MOUNT_TRY_DISMOUNT));
                    }
                } else {
                    r.run_slowdown = r.run_acceleration;
                    r.on_wrong_ground = 0;
                }
                state.phase = P_DRILL;
            }
            P_DRILL => {
                if f.mount_active() && f.mount_type == 8 {
                    let mut c = call(PLAYER_CALL_MOUNT_UPDATE_DRILL);
                    c.ints[1] = state.record.control_up as i32;
                    c.ints[2] = state.record.control_down as i32;
                    return yield_at(state, P_HORIZONTAL, c);
                }
                state.phase = P_HORIZONTAL;
            }
            P_HORIZONTAL => return super::nested::begin(state, ctx, rng, PLAYER_ENTRY_HORIZONTAL_MOVEMENT, [0; 8], P_GRAVITY, call(PLAYER_CALL_HORIZONTAL_MOVEMENT)),
            P_GRAVITY => {
                let flag18 = !f.mount_active();
                let r = &mut state.record;
                if r.forced_gravity > 0 {
                    r.grav_dir = -1.0;
                } else if (b(r.grav_control) & flag18) || (b(r.grav_control2) & flag18) {
                    // gravControl and gravControl2 run the same code.
                    if b(r.control_up) && b(r.release_up) {
                        r.grav_dir = if r.grav_dir == 1.0 { -1.0 } else { 1.0 };
                        r.fall_start = (r.position_y / 16.0) as i32;
                        r.jump = 0;
                        return yield_at(state, P_HOVER, presentation(PRES_SOUND_ITEM8));
                    }
                } else {
                    r.grav_dir = 1.0;
                }
                state.phase = P_HOVER;
            }
            P_HOVER => {
                let r = &mut state.record;
                if r.velocity_y == 0.0 && f.mount_active() && f.mount(PLAYER_MOUNT_CAN_HOVER) && b(r.control_up) && b(r.release_up) {
                    r.velocity_y = 0.0 - (f.mount_acceleration + r.gravity + 0.001);
                }
                return yield_at(state, P_JUMP, call(PLAYER_CALL_UPDATE_CONTROL_HOLDS));
            }
            P_JUMP => {
                state.record.sand_storm = 0;
                return super::nested::begin(state, ctx, rng, PLAYER_ENTRY_JUMP_MOVEMENT, [0; 8], P_AFTER_JUMP, call(PLAYER_CALL_JUMP_MOVEMENT));
            }
            P_AFTER_JUMP => {
                let r = &mut state.record;
                if r.wings_logic == 0 {
                    r.wing_time = 0.0;
                }
                if r.rocket_boots == 0 {
                    r.rocket_time = 0;
                }
                if r.jump == 0 {
                    return yield_at(state, P_DASH, call_b(PLAYER_CALL_CANCEL_JUMP_VISUALS, false));
                }
                state.phase = P_DASH;
            }
            P_DASH => return super::nested::begin(state, ctx, rng, PLAYER_ENTRY_DASH_MOVEMENT, [0; 8], P_WALL, call(PLAYER_CALL_DASH_MOVEMENT)),
            P_WALL => {
                let id = if f.mount_active() && f.mount_type == 55 { PLAYER_CALL_WALL_CLIMB_MOVEMENT } else { PLAYER_CALL_WALLSLIDE_MOVEMENT };
                return yield_at(state, P_CARPET, call(id));
            }
            P_CARPET => return yield_at(state, P_DOUBLE_JUMP_VISUALS, call(PLAYER_CALL_CARPET_MOVEMENT)),
            P_DOUBLE_JUMP_VISUALS => {
                // Step 1d part 7: DoubleJumpVisuals' branch choice and its one state write (sandStorm) are native; the
                // dust, gore and random draws are the deferred CALL PLAYER_CALL_DOUBLE_JUMP_DUST.
                let mask = double_jump_visuals_write(&mut state.record);
                if mask == 0 {
                    state.phase = P_FLAGS;
                } else {
                    let mut c = call(PLAYER_CALL_DOUBLE_JUMP_DUST);
                    c.ints[1] = mask;
                    c.ints[2] = state.record.jump;
                    return yield_at(state, P_FLAGS, c);
                }
            }
            P_FLAGS => {
                let jump_speed = state.statics.jump_speed;
                let r = &mut state.record;
                if r.wings_logic > 0 || f.mount_active() {
                    r.sand_storm = 0;
                }
                if ((r.grav_dir == 1.0 && r.velocity_y > 0.0 - jump_speed) || (r.grav_dir == -1.0 && r.velocity_y < jump_speed)) && r.velocity_y != 0.0 {
                    r.can_rocket = 1;
                }
                if ((r.velocity_y == 0.0 || b(r.sliding)) && b(r.release_jump)) || (b(r.auto_jump) && b(r.just_jumped)) {
                    r.wing_time = r.wing_time_max as f32;
                    // ABI 42: mount.ResetFlightTime(this) runs natively on the packed mount (was CALL 170).
                    let (velocity_x, wing_time_max) = (r.velocity_x, r.wing_time_max);
                    let mut mount = state.statics.mount;
                    mount.reset_flight_time(velocity_x, wing_time_max).map_err(|_| PLAYER_ERR_MOUNT)?;
                    state.statics.mount = mount;
                    state.facts.mount_fly_time = mount.fly_time;
                }
                state.phase = P_FLAG19;
            }
            P_FLAG19 => {
                let r = &mut state.record;
                let mut flag19 = false;
                if r.wings_logic > 0 && b(r.control_jump) {
                    r.full_rotation = 0.0;
                }
                if r.wings_logic > 0 && b(r.control_jump) && r.wing_time > 0.0 && r.jump == 0 && r.velocity_y != 0.0 {
                    flag19 = true;
                }
                if matches!(r.wings_logic, 22 | 28 | 30 | 32 | 29 | 33 | 35 | 37 | 45) && b(r.control_jump) && trying_to_hover_down(r) && r.wing_time > 0.0 {
                    flag19 = true;
                }
                let flag20 = b(r.is_performing_jump_down_dash);
                if flag20 {
                    flag19 = false;
                }
                state.scratch[S_FLAG19] = flag19 as i32;
                state.scratch[S_FLAG20] = flag20 as i32;
                if cced(&state.record) {
                    if f.mount_active() {
                        return yield_at(state, P_CCED, call(PLAYER_CALL_MOUNT_TRY_DISMOUNT));
                    }
                    state.phase = P_CCED;
                } else if flag19 {
                    match super::u59_visuals::inline_presentation(PLAYER_ENTRY_WING_AIR_VISUALS, &state.record, &f, ctx.input) {
                        Some(c) => return yield_at(state, P_WING_MOVEMENT, c),
                        None => state.phase = P_WING_MOVEMENT,
                    }
                } else {
                    state.phase = P_WING_FRAME;
                }
            }
            P_CCED => {
                let r = &mut state.record;
                r.velocity_y += r.gravity;
                if r.velocity_y > r.max_fall_speed {
                    r.velocity_y = r.max_fall_speed;
                }
                r.sand_storm = 0;
                return yield_at(state, P_HAND_AFTER, call_b(PLAYER_CALL_CANCEL_JUMP_VISUALS, true));
            }
            P_WING_MOVEMENT => return yield_at(state, P_WING_FRAME, call(PLAYER_CALL_WING_MOVEMENT)),
            P_WING_FRAME => {
                let flag19 = state.scratch[S_FLAG19] != 0;
                let mut ints = [0i32; 8];
                ints[0] = flag19 as i32;
                return super::nested::begin(state, ctx, rng, PLAYER_ENTRY_WING_FRAME, ints, P_ROCKETS, call_b(PLAYER_CALL_WING_FRAME, flag19));
            }
            P_ROCKETS => {
                let flag19 = state.scratch[S_FLAG19] != 0;
                let r = &mut state.record;
                if r.velocity_y == 0.0 {
                    r.cart_ramp_time = 0;
                }
                if r.wings_logic > 0 && r.rocket_boots != 0 && r.velocity_y != 0.0 && r.rocket_time != 0 {
                    let num42 = 6;
                    let num43 = r.rocket_time.wrapping_mul(num42);
                    r.wing_time += num43 as f32;
                    if r.wing_time > r.wing_time_max.wrapping_add(num43) as f32 {
                        r.wing_time = r.wing_time_max.wrapping_add(num43) as f32;
                    }
                    r.rocket_time = 0;
                }
                if flag19 && !matches!(r.wings, 4 | 22 | 0 | 24 | 28 | 30 | 33 | 45) {
                    let mut flag21 = r.wing_frame == 3;
                    if r.wings == 43 || r.wings == 44 {
                        flag21 = r.wing_frame == 4;
                    }
                    if r.wings == 49 {
                        flag21 = r.wing_frame == 5;
                    }
                    if flag21 {
                        let play = !b(r.flap_sound);
                        r.flap_sound = 1;
                        if play {
                            // pristine plays the sound before setting flapSound; the sound does not read it.
                            return yield_at(state, P_ROCKET_BOOTS, presentation(PRES_SOUND_ITEM32));
                        }
                    } else {
                        r.flap_sound = 0;
                    }
                }
                state.phase = P_ROCKET_BOOTS;
            }
            P_ROCKET_BOOTS => {
                let r = &mut state.record;
                if r.velocity_y == 0.0 || b(r.sliding) || (b(r.auto_jump) && b(r.just_jumped)) {
                    r.rocket_time = r.rocket_time_max;
                }
                if b(r.empress_brooch) {
                    r.rocket_time = r.rocket_time_max;
                }
                let can_use_boot_flying_abilities = !b(r.is_performing_jump_down_dash);
                if (r.wing_time == 0.0 || r.wings_logic == 0) && r.rocket_boots != 0 && b(r.control_jump) && r.rocket_delay == 0 && b(r.can_rocket) && b(r.rocket_release) && can_use_boot_flying_abilities {
                    if r.rocket_time > 0 {
                        r.rocket_time -= 1;
                        r.rocket_delay = 10;
                        if r.rocket_delay2 <= 0 {
                            if r.rocket_boots == 1 {
                                r.rocket_delay2 = 30;
                            } else if matches!(r.rocket_boots, 2 | 5 | 3 | 4) {
                                r.rocket_delay2 = 15;
                            }
                        }
                        if r.rocket_sound_delay <= 0 {
                            if r.vanity_rocket_boots == 1 || r.vanity_rocket_boots == 5 {
                                r.rocket_sound_delay = 30;
                                return yield_at(state, P_ROCKET_COUNTERS, presentation(PRES_SOUND_ITEM13));
                            } else if matches!(r.vanity_rocket_boots, 2 | 3 | 4 | 6) {
                                r.rocket_sound_delay = 15;
                                return yield_at(state, P_ROCKET_COUNTERS, presentation(PRES_SOUND_ITEM24));
                            }
                        }
                    } else {
                        r.can_rocket = 0;
                    }
                }
                state.phase = P_ROCKET_COUNTERS;
            }
            P_ROCKET_COUNTERS => {
                let r = &mut state.record;
                if r.rocket_sound_delay > 0 {
                    r.rocket_sound_delay -= 1;
                }
                if r.rocket_delay2 > 0 {
                    r.rocket_delay2 -= 1;
                }
                if r.rocket_delay == 0 {
                    r.rocket_frame = 0;
                }
                if r.rocket_delay > 0 {
                    r.rocket_frame = 1;
                    if let Some(c) = super::u59_visuals::inline_presentation(PLAYER_ENTRY_ROCKET_BOOT_VISUALS, r, &f, ctx.input) {
                        return yield_at(state, P_ROCKET_DELAY, c);
                    }
                    state.phase = P_ROCKET_DELAY;
                    continue;
                }
                // `else if (!flag19)` (27156) is D's.
                let (flag19, flag20) = (state.scratch[S_FLAG19], state.scratch[S_FLAG20]);
                state.locals[BODY_FLAG19] = flag19;
                state.locals[BODY_FLAG20] = flag20;
                return segment_next(state, D_MID_BRANCH);
            }
            P_ROCKET_DELAY => {
                let jump_speed = state.statics.jump_speed;
                rocket_delay_branch(&mut state.record, jump_speed);
                // The `if (rocketDelay > 0)` branch ran: D must skip `else if (!flag19)`. flag19 is dead after that
                // condition, so handing it over as true is exact.
                state.locals[BODY_FLAG19] = 1;
                state.locals[BODY_FLAG20] = state.scratch[S_FLAG20];
                return segment_next(state, D_MID_BRANCH);
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// Every non-mid-branch path: flag19 / flag20 are not read past 27600, but hand them over clean.
fn hand_over(state: &mut PlayerState, phase: u16) -> Result<PlayerCommand, i32> {
    state.locals[BODY_FLAG19] = state.scratch[S_FLAG19];
    state.locals[BODY_FLAG20] = state.scratch[S_FLAG20];
    segment_next(state, phase)
}

/// Pulley prologue (26498-26518): the rope queries go to the host in one service.
fn pulley_start(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    r.fall_start = (r.position_y as i32) / 16;
    r.wing_frame = 0;
    if r.wings == 4 {
        r.wing_frame = 3;
    }
    let num36 = (r.position_x + (r.width / 2) as f32) as i32 / 16;
    let num37 = (r.position_y - 16.0) as i32 / 16;
    let num38 = (r.position_y - 8.0) as i32 / 16;
    state.scratch[S_NUM36] = num36;
    state.scratch[S_NUM37] = num37;
    let mut c = service(SVC_IS_ROPE);
    c.ints[1] = num36;
    c.ints[2] = num38 - 1;
    c.ints[3] = num38 + 1;
    c.ints[4] = num37;
    yield_at(state, P_PULLEY_ROPE, c)
}

/// Pulley body (26519-26717) up to `RefreshDoubleJumps()`. The two `Main.cameraX` updates (local player only) are
/// collected in scratch for one service; nothing in between reads the camera.
fn pulley_ropes(state: &mut PlayerState, h: &PlayerHostResult, input: &PlayerWorldInput) -> Result<(), i32> {
    let num36 = state.scratch[S_NUM36];
    let num37 = state.scratch[S_NUM37];
    let flag16 = { h.ints }[0] != 0 || { h.ints }[1] != 0;
    let mut flag15 = true;
    let r = &mut state.record;
    let mut cam_a: Option<(f32, f32)> = None;
    if { h.ints }[2] == 0 {
        flag15 = false;
        if r.velocity_y < 0.0 {
            r.velocity_y = 0.0;
        }
    }
    let (w, ht) = (r.width, r.height);
    if flag16 {
        if b(r.control_up) & flag15 {
            let mut x = r.position_x;
            let y3 = r.position_y - r.velocity_y.abs() - 2.0;
            if solid(x, y3, w, ht, input)? {
                x = (num36 * 16 + 8 - w / 2 + 6) as f32;
                if !solid(x, y3, w, (ht as f32 + r.velocity_y.abs() + 2.0) as i32, input)? {
                    cam_a = Some((r.position_x, x));
                    r.pulley_dir = 2;
                    r.direction = 1;
                    r.position_x = x;
                    r.velocity_x = 0.0;
                } else {
                    x = (num36 * 16 + 8 - w / 2 + -6) as f32;
                    if !solid(x, y3, w, (ht as f32 + r.velocity_y.abs() + 2.0) as i32, input)? {
                        cam_a = Some((r.position_x, x));
                        r.pulley_dir = 2;
                        r.direction = -1;
                        r.position_x = x;
                        r.velocity_x = 0.0;
                    }
                }
            }
            if r.velocity_y > 0.0 {
                r.velocity_y *= 0.7;
            }
            if r.velocity_y > -3.0 {
                r.velocity_y -= 0.2;
            } else {
                r.velocity_y -= 0.02;
            }
            if r.velocity_y < -8.0 {
                r.velocity_y = -8.0;
            }
        } else if b(r.control_down) {
            let mut x2 = r.position_x;
            let y4 = r.position_y;
            if solid(x2, y4, w, (ht as f32 + r.velocity_y.abs() + 2.0) as i32, input)? {
                x2 = (num36 * 16 + 8 - w / 2 + 6) as f32;
                if !solid(x2, y4, w, (ht as f32 + r.velocity_y.abs() + 2.0) as i32, input)? {
                    cam_a = Some((r.position_x, x2));
                    r.pulley_dir = 2;
                    r.direction = 1;
                    r.position_x = x2;
                    r.velocity_x = 0.0;
                } else {
                    x2 = (num36 * 16 + 8 - w / 2 + -6) as f32;
                    if !solid(x2, y4, w, (ht as f32 + r.velocity_y.abs() + 2.0) as i32, input)? {
                        cam_a = Some((r.position_x, x2));
                        r.pulley_dir = 2;
                        r.direction = -1;
                        r.position_x = x2;
                        r.velocity_x = 0.0;
                    }
                }
            }
            if r.velocity_y < 0.0 {
                r.velocity_y *= 0.7;
            }
            if r.velocity_y < 3.0 {
                r.velocity_y += 0.2;
            } else {
                r.velocity_y += 0.1;
            }
            if r.velocity_y > r.max_fall_speed {
                r.velocity_y = r.max_fall_speed;
            }
        } else {
            r.velocity_y *= 0.7;
            if (r.velocity_y as f64) > -0.1 && (r.velocity_y as f64) < 0.1 {
                r.velocity_y = 0.0;
            }
        }
    } else if b(r.control_down) {
        r.rope_count = 10;
        r.pulley = 0;
        r.velocity_y = 1.0;
    } else {
        r.velocity_y = 0.0;
        r.position_y = (num37 * 16 + 22) as f32;
    }
    let mut num39 = (num36 * 16 + 8 - w / 2) as f32;
    if r.pulley_dir == 1 {
        num39 = (num36 * 16 + 8 - w / 2) as f32;
    }
    if r.pulley_dir == 2 {
        num39 = (num36 * 16 + 8 - w / 2 + 6 * r.direction) as f32;
    }
    let cam_b = (r.position_x, num39);
    r.position_x = num39;
    r.pulley_frame_counter += (r.velocity_y * 0.75).abs();
    if r.velocity_y != 0.0 {
        r.pulley_frame_counter += 0.75;
    }
    if r.pulley_frame_counter > 10.0 {
        r.pulley_frame += 1;
        r.pulley_frame_counter = 0.0;
    }
    if r.pulley_frame > 1 {
        r.pulley_frame = 0;
    }
    let (a_pos, a_x) = cam_a.unwrap_or((0.0, 0.0));
    state.scratch[S_CAM_A] = cam_a.is_some() as i32;
    state.scratch_f[SF_CAM_A_POS] = a_pos;
    state.scratch_f[SF_CAM_A_X] = a_x;
    state.scratch_f[SF_CAM_B_POS] = cam_b.0;
    state.scratch_f[SF_CAM_B_X] = cam_b.1;
    Ok(())
}

/// 26707-26821: accessory, floor and jump speed modifiers.
fn speed_modifiers(r: &mut PlayerRecord, f: &PlayerFacts) {
    if b(r.empress_brooch) {
        r.run_acceleration *= 1.75;
    }
    if b(r.has_magiluminescence) && r.velocity_y == 0.0 {
        r.run_acceleration *= 1.75;
        r.max_run_speed *= 1.15;
        r.acc_run_speed *= 1.15;
        r.run_slowdown *= 1.75;
    }
    if b(r.shadow_armor) {
        r.run_acceleration *= 1.75;
        r.max_run_speed *= 1.15;
        r.acc_run_speed *= 1.15;
        r.run_slowdown *= 1.75;
    }
    if f.mount_active() && f.mount_type == 43 && r.velocity_y != 0.0 {
        r.run_slowdown = 0.0;
    }
    if b(r.sticky) {
        r.max_run_speed *= 0.25;
        r.run_acceleration *= 0.25;
        r.run_slowdown *= 2.0;
        if r.velocity_x > r.max_run_speed {
            r.velocity_x = r.max_run_speed;
        }
        if r.velocity_x < 0.0 - r.max_run_speed {
            r.velocity_x = 0.0 - r.max_run_speed;
        }
    } else if b(r.powerrun) {
        r.max_run_speed *= 3.5;
        r.run_acceleration *= 1.0;
        r.run_slowdown *= 2.0;
    } else if b(r.running_on_sand) && b(r.desert_boots) {
        let num40 = 1.75f32;
        r.max_run_speed *= num40;
        r.acc_run_speed *= num40;
        r.run_acceleration *= num40;
        r.run_slowdown *= num40;
    } else if b(r.slippy2) {
        r.run_acceleration *= 0.6;
        r.run_slowdown = 0.0;
        if b(r.ice_skate) {
            r.run_acceleration *= 3.5;
            r.max_run_speed *= 1.25;
        }
    } else if b(r.slippy) {
        r.run_acceleration *= 0.7;
        if b(r.ice_skate) {
            r.run_acceleration *= 3.5;
            r.max_run_speed *= 1.25;
        } else {
            r.run_slowdown *= 0.1;
        }
    }
    if b(r.sand_storm) {
        r.run_acceleration *= 1.5;
        r.max_run_speed *= 2.0;
    }
    let jumps = [
        (r.is_performing_jump_blizzard, r.has_jump_option_blizzard, 3.0f32, 1.5f32),
        (r.is_performing_jump_fart, r.has_jump_option_fart, 3.0, 1.75),
        (r.is_performing_jump_unicorn, r.has_jump_option_unicorn, 3.0, 1.5),
        (r.is_performing_jump_santank, r.has_jump_option_santank, 3.0, 1.5),
        (r.is_performing_jump_wall_of_flesh_goat, r.has_jump_option_wall_of_flesh_goat, 3.0, 1.5),
        (r.is_performing_jump_basilisk, r.has_jump_option_basilisk, 3.0, 1.5),
        (r.is_performing_jump_sail, r.has_jump_option_sail, 1.5, 1.25),
    ];
    for (performing, has, acc, max) in jumps {
        if b(performing) && b(has) {
            r.run_acceleration *= acc;
            r.max_run_speed *= max;
        }
    }
    if r.carpet_frame != -1 {
        r.run_acceleration *= 1.25;
        r.max_run_speed *= 1.5;
    }
    if f.held_type == 3106 && r.stealth < 1.0 {
        let num41 = r.max_run_speed / 2.0 * (1.0 - r.stealth);
        r.max_run_speed -= num41;
        r.acc_run_speed = r.max_run_speed;
    }
}

/// 26822-26853 (mount active): wings off, mount speeds. The fishron halving, roller skates, ability recovery, cart and
/// drill follow as their own steps.
fn mount_speeds(r: &mut PlayerRecord, f: &PlayerFacts) {
    let wings_ok = can_use_wings(f);
    if !wings_ok {
        r.run_slowdown = 0.2;
    }
    r.rocket_boots = 0;
    r.vanity_rocket_boots = 0;
    if !wings_ok {
        r.wings = 0;
        r.wings_logic = 0;
    }
    let flag17 = wings_ok && r.wings_logic > 0 && r.velocity_y != 0.0;
    if f.mount(PLAYER_MOUNT_STATS_ADDITIVE) {
        r.max_run_speed += f.mount_run_speed;
        r.acc_run_speed += f.mount_dash_speed;
        r.run_acceleration += f.mount_acceleration;
    } else if flag17 {
        r.max_run_speed = cs_max_f32(r.max_run_speed, f.mount_run_speed);
        r.acc_run_speed = cs_max_f32(r.acc_run_speed, f.mount_dash_speed);
        r.run_acceleration = cs_max_f32(r.run_acceleration, f.mount_acceleration);
    } else {
        r.max_run_speed = f.mount_run_speed;
        r.acc_run_speed = f.mount_dash_speed;
        r.run_acceleration = f.mount_acceleration;
    }
}

/// 27104-27155: the `if (rocketDelay > 0)` branch after `RocketBootVisuals()`.
fn rocket_delay_branch(r: &mut PlayerRecord, jump_speed: f32) {
    if r.rocket_delay == 0 {
        r.release_jump = 1;
    }
    r.rocket_delay -= 1;
    r.velocity_y -= 0.1 * r.grav_dir;
    if r.grav_dir == 1.0 {
        if r.velocity_y > 0.0 {
            r.velocity_y -= 0.5;
        } else if (r.velocity_y as f64) > ((0.0 - jump_speed) as f64) * 0.5 {
            r.velocity_y -= 0.1;
        }
        if r.velocity_y < (0.0 - jump_speed) * 1.5 {
            r.velocity_y = (0.0 - jump_speed) * 1.5;
        }
    } else {
        if r.velocity_y < 0.0 {
            r.velocity_y += 0.5;
        } else if (r.velocity_y as f64) < (jump_speed as f64) * 0.5 {
            r.velocity_y += 0.1;
        }
        if r.velocity_y > jump_speed * 1.5 {
            r.velocity_y = jump_speed * 1.5;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> PlayerCommand {
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let input = state.input;
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut rng = UnifiedRandom::new(1);
        advance(state, host, &ctx, &mut rng).expect("segment C step")
    }

    fn at_c(record: PlayerRecord, facts: PlayerFacts) -> Box<PlayerState> {
        let mut s = Box::new(PlayerState { version: PLAYER_STATE_VERSION, phase: SEGMENT_C, record, facts, ..PlayerState::default() });
        s.args.ints[0] = 0;
        s.input.my_player = 255;
        s
    }

    /// Run the segment, answering every host command with `answer`, until it hands over; returns the CALL / service /
    /// presentation ids in order.
    fn run_to_hand_over(state: &mut PlayerState, answer: impl Fn(&PlayerCommand) -> PlayerHostResult) -> Vec<i32> {
        let mut seen = Vec::new();
        let mut c = step(state, None);
        for _ in 0..64 {
            if c.kind == body::SEGMENT_NEXT {
                return seen;
            }
            seen.push({ c.ints }[0]);
            let h = answer(&c);
            c = step(state, Some(&h));
        }
        panic!("segment C did not hand over: {seen:?}");
    }

    #[test]
    fn grappled_runs_control_holds_then_hands_over_after_the_branch() {
        let mut s = at_c(PlayerRecord { grappling: [0; 20], ..PlayerRecord::default() }, PlayerFacts::default());
        let ids = run_to_hand_over(&mut s, |_| PlayerHostResult::default());
        assert_eq!(ids, vec![PLAYER_CALL_UPDATE_CONTROL_HOLDS]);
        assert_eq!({ s.phase }, D_AFTER_BRANCH);
    }

    #[test]
    fn walking_path_calls_movement_in_pristine_order_and_hands_over_mid_branch() {
        let mut r = PlayerRecord { grappling: [-1; 20], grav_dir: 1.0, gravity: 0.4, max_fall_speed: 10.0, run_acceleration: 0.08, max_run_speed: 3.0, carpet_frame: -1, ..PlayerRecord::default() };
        r.shadow_armor = 1;
        r.wings_logic = 3;
        r.velocity_y = 1.0;
        let mut s = at_c(r, PlayerFacts::default());
        s.statics.jump_speed = 5.01;
        let ids = run_to_hand_over(&mut s, |_| PlayerHostResult::default());
        assert_eq!(
            ids,
            vec![
                PLAYER_CALL_WING_AIR_LOGIC_TWEAKS,
                PLAYER_CALL_HORIZONTAL_MOVEMENT,
                PLAYER_CALL_UPDATE_CONTROL_HOLDS,
                PLAYER_CALL_JUMP_MOVEMENT,
                PLAYER_CALL_CANCEL_JUMP_VISUALS,
                PLAYER_CALL_DASH_MOVEMENT,
                PLAYER_CALL_WALLSLIDE_MOVEMENT,
                PLAYER_CALL_CARPET_MOVEMENT,
                PLAYER_CALL_WING_FRAME,
            ]
        );
        assert_eq!({ s.phase }, D_MID_BRANCH);
        assert_eq!(({ s.record.max_run_speed }, { s.record.run_acceleration }), (3.0f32 * 1.15, 0.08f32 * 1.75));
        assert_eq!({ s.record.can_rocket }, 1);
        assert_eq!(({ s.locals }[BODY_FLAG19], { s.locals }[BODY_FLAG20]), (0, 0));
    }

    #[test]
    fn rocket_delay_branch_hands_over_with_flag19_set() {
        let mut r = PlayerRecord { grappling: [-1; 20], grav_dir: 1.0, velocity_y: 2.0, carpet_frame: -1, rocket_delay: 5, ..PlayerRecord::default() };
        r.jump = 1;
        let mut s = at_c(r, PlayerFacts::default());
        s.statics.jump_speed = 5.01;
        let ids = run_to_hand_over(&mut s, |_| PlayerHostResult::default());
        // RocketBootVisuals runs inline (no vanity boots: no presentation, no CALL); the hand-over comes after WingFrame.
        assert_eq!(*ids.last().unwrap(), PLAYER_CALL_WING_FRAME);
        assert_eq!(({ s.phase }, { s.locals }[BODY_FLAG19]), (D_MID_BRANCH, 1));
        assert_eq!(({ s.record.rocket_delay }, { s.record.rocket_frame }), (4, 1));
        assert_eq!({ s.record.velocity_y }, 2.0f32 - 0.1 * 1.0 - 0.5);
    }

    #[test]
    fn cced_mounted_dismounts_and_falls() {
        let r = PlayerRecord { grappling: [-1; 20], grav_dir: 1.0, gravity: 0.4, max_fall_speed: 10.0, carpet_frame: -1, frozen: 1, jump: 1, ..PlayerRecord::default() };
        let f = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE | PLAYER_MOUNT_CAN_USE_WINGS, mount_type: 6, mount_run_speed: 2.0, ..PlayerFacts::default() };
        let mut s = at_c(r, f);
        let ids = run_to_hand_over(&mut s, |_| PlayerHostResult::default());
        // ABI 42: AbilityRecovery is native (no CALL 165 before HorizontalMovement).
        assert_eq!(&ids[..2], &[PLAYER_CALL_HORIZONTAL_MOVEMENT, PLAYER_CALL_UPDATE_CONTROL_HOLDS]);
        assert_eq!(&ids[ids.len() - 2..], &[PLAYER_CALL_MOUNT_TRY_DISMOUNT, PLAYER_CALL_CANCEL_JUMP_VISUALS]);
        assert_eq!({ s.phase }, D_AFTER_BRANCH);
        assert_eq!(({ s.record.velocity_y }, { s.record.max_run_speed }), (0.4, 2.0));
    }

    /// Step 1d part 7: the sandstorm branch choice and its write are native; the mask is the deferred payload.
    #[test]
    fn double_jump_visuals_mask_and_sandstorm_write() {
        let mut r = PlayerRecord::default();
        r.grav_dir = 1.0;
        r.velocity_y = -2.0;
        r.is_performing_jump_sandstorm = 1;
        r.has_jump_option_sandstorm = 1;
        r.misc_counter = 6;
        assert_eq!(double_jump_visuals_write(&mut r), 2 | 64, "sandstorm and its gore (miscCounter % 3 == 0)");
        assert_eq!(r.sand_storm, 1);
        // Not falling in the jump's direction: nothing is due and nothing is written.
        r.sand_storm = 0;
        r.velocity_y = 2.0;
        assert_eq!(double_jump_visuals_write(&mut r), 0);
        assert_eq!(r.sand_storm, 0);
        // Sail uses its own velocity threshold (1f), and the gore gate is off for miscCounter 7.
        r.is_performing_jump_sandstorm = 0;
        r.is_performing_jump_sail = 1;
        r.has_jump_option_sail = 1;
        r.velocity_y = 0.5;
        r.misc_counter = 7;
        assert_eq!(double_jump_visuals_write(&mut r), 16);
        assert_eq!(r.sand_storm, 0);
    }

    #[test]
    fn gravity_flip_plays_item8() {
        let r = PlayerRecord { grappling: [-1; 20], grav_dir: 1.0, carpet_frame: -1, grav_control: 1, control_up: 1, release_up: 1, position_y: 320.0, jump: 3, ..PlayerRecord::default() };
        let mut s = at_c(r, PlayerFacts::default());
        let ids = run_to_hand_over(&mut s, |_| PlayerHostResult::default());
        assert_eq!(&ids[..2], &[PLAYER_CALL_HORIZONTAL_MOVEMENT, PRES_SOUND_ITEM8]);
        assert_eq!(({ s.record.grav_dir }, { s.record.fall_start }), (-1.0, 20));
    }

    #[test]
    fn pulley_holds_on_the_rope_without_a_grid_query() {
        // Not on a rope above (flag16 false), no input: hang at the rope's knot.
        let r = PlayerRecord { pulley: 1, position_x: 100.0, position_y: 200.0, width: 20, height: 42, velocity_y: 3.0, wing_time_max: 50, rocket_time_max: 7, ..PlayerRecord::default() };
        let mut s = at_c(r, PlayerFacts::default());
        let ids = run_to_hand_over(&mut s, |_| PlayerHostResult::default());
        assert_eq!(ids, vec![SVC_IS_ROPE, PLAYER_CALL_REFRESH_DOUBLE_JUMPS, PLAYER_CALL_DASH_MOVEMENT, PLAYER_CALL_UPDATE_CONTROL_HOLDS]);
        assert_eq!({ s.phase }, D_AFTER_BRANCH);
        let num36 = (100 + 10) / 16;
        assert_eq!(({ s.record.position_x }, { s.record.position_y }, { s.record.velocity_y }), ((num36 * 16 + 8 - 10) as f32, ((200 - 16) / 16 * 16 + 22) as f32, 0.0));
        assert_eq!(({ s.record.wing_time }, { s.record.rocket_time }, { s.record.carpet_frame }, { s.record.fall_start }), (50.0, 7, -1, 12));
    }

    #[test]
    fn local_pulley_sends_the_camera_service() {
        let r = PlayerRecord { pulley: 1, position_x: 100.0, position_y: 200.0, width: 20, height: 42, ..PlayerRecord::default() };
        let mut s = at_c(r, PlayerFacts::default());
        s.input.my_player = 0;
        let ids = run_to_hand_over(&mut s, |_| PlayerHostResult::default());
        assert_eq!(&ids[..2], &[SVC_IS_ROPE, SVC_PULLEY_CAMERA]);
    }
}
