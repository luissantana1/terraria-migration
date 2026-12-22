//! ABI 32 unit 5 `body_e`: segment E of `Player.Update(int i)` (entry 16), phases 4000..=4999. **Ported.**
//!
//! Source: pristine Player.cs 27869-28533: lava contact and damage, water / honey / shimmer entry and exit (splashes,
//! buff removal), wet counters, mounts in liquid, gfxOffY smoothing, ice / cracked brick breaks, step up / down,
//! minecart tracks, collision (Wet/Dry/Sloping CALLs), touching tiles, bouncing blocks, detonators, conveyor belts,
//! `Collision.up` / `down`, floor visuals, switch tiles, pressure plates, borders, ItemCheckWrapped / PlayerFrame CALLs,
//! stat caps and the tail. Ends the entry with DONE. The entry is admitted only when units 1..=5 all set `ADMITTED`.
//!
//! Native: `Collision.LavaCollision`, `Collision.WetCollision`, `Collision.StepDown` / `StepUp` (tile grid, no grid =
//! `PLAYER_ERR_GRID`), and all the field arithmetic. No `Main.rand` draws natively (the splash dust draws happen inside
//! the presentation commands, in C#, in pristine order).
//!
//! Locals across yields (cleared by the hand-over, so free here): `extra[0]` flag bits (`F_*`), `extra[1]` the
//! DelBuff loop index, `extra[2]` the lava buff time (`num84`); `scratch_f[0]` `vector4.X`, `scratch_f[1]`
//! `vector7.X`, `scratch_f[2]` the velocity X saved around the extra DryCollision calls.
//!
//! Ids (`player_unit_id(5, n)`, C# side `csharp/common/PortDiag/PlayerUnit5BodyE.cs`):
//! * presentation 205000..=205006: the liquid splashes (dust + sound; the shimmer ones draw `Main.rand.Next(6)` per dust)
//!   and the `DebugOptions.ShowSections` rectangle;
//! * service 205100..=205107: the shimmer-buff tile check, `ZoneSnow`, the minecart track block, `StepConveyorBelt`,
//!   `AchievementsHelper.HandleRunning`, `Minecart.HitTrackSwitch`, `Collision.up` / `down`, `Collision.SwitchTiles`.

use super::*;

/// The whole segment is ported.
pub const ADMITTED: bool = true;

// Presentation ids.
/// Shimmer entry splash: 50 dust 308 (one `Main.rand.Next(6)` colour each), sound 19 style 2.
pub const PRES_SPLASH_ENTER_SHIMMER: i32 = player_unit_id(5, 0);
/// Honey splash (entry and exit are the same): 20 dust 152, sound 19.
pub const PRES_SPLASH_HONEY: i32 = player_unit_id(5, 1);
/// Water entry splash: 50 `Dust.dustWater()`, sound 19 style 0.
pub const PRES_SPLASH_ENTER_WATER: i32 = player_unit_id(5, 2);
/// Lava splash (entry and exit are the same): 20 dust 35, sound 19.
pub const PRES_SPLASH_LAVA: i32 = player_unit_id(5, 3);
/// Shimmer exit splash: 50 dust 308 scale 0.75 (one `Main.rand.Next(6)` each), sound 19 style 3.
pub const PRES_SPLASH_EXIT_SHIMMER: i32 = player_unit_id(5, 4);
/// Water exit splash: 50 `Dust.dustWater()` from the hitbox middle, sound 19 style 0.
pub const PRES_SPLASH_EXIT_WATER: i32 = player_unit_id(5, 5);
/// `if (DebugOptions.ShowSections) DebugVisualizer.World.AddRectangle(..)` (local player only).
pub const PRES_DEBUG_SECTIONS: i32 = player_unit_id(5, 6);

// Service ids.
/// bool_value = `!shimmerUnstuckHelper.ShouldUnstuck` and the shimmer tile under the player above the underworld.
pub const SVC_SHIMMER_BUFF_CHECK: i32 = player_unit_id(5, 100);
/// bool_value = `ZoneSnow` (`zone1[5]`, a BitsByte the record does not hold).
pub const SVC_ZONE_SNOW: i32 = player_unit_id(5, 101);
/// Retired in ABI 42 unit 47: the track block is native (`minecart_block`); the id stays unused.
pub const SVC_MINECART_TRACK: i32 = player_unit_id(5, 102);
/// `Collision.StepConveyorBelt(this, gravDir)`.
pub const SVC_STEP_CONVEYOR_BELT: i32 = player_unit_id(5, 103);
/// `AchievementsHelper.HandleRunning(f0)`.
pub const SVC_HANDLE_RUNNING: i32 = player_unit_id(5, 104);
/// `Minecart.HitTrackSwitch(position, width, height, MinecartSettings)`.
pub const SVC_HIT_TRACK_SWITCH: i32 = player_unit_id(5, 105);
/// ints[0] = `Collision.up`, ints[1] = `Collision.down` (statics the collision CALLs leave behind).
pub const SVC_COLLISION_UP_DOWN: i32 = player_unit_id(5, 106);
/// `Collision.SwitchTiles(this, position, width, height, oldPosition, 5)`.
pub const SVC_SWITCH_TILES: i32 = player_unit_id(5, 107);

// Phases (resume points), in pristine order.
const START: u16 = body::SEGMENT_E; // 4000, pristine 27869
const LAVA_HURT: u16 = 4001;
const AFTER_LAVA: u16 = 4002;
const SHIMMER_CHECKED: u16 = 4003;
const HONEY: u16 = 4004;
const HONEY_SET: u16 = 4005;
const WET_BRANCH: u16 = 4006;
const DEL_FIRE: u16 = 4007;
const STINKY: u16 = 4008;
const DEL_STINK: u16 = 4009;
const ENTER_WET: u16 = 4010;
const ENTER_WET_SET: u16 = 4011;
const EXIT_WET: u16 = 4020;
const LIQUID_TAIL: u16 = 4030;
const MOUNT_WET: u16 = 4031;
const SNOW: u16 = 4032;
const SNOW_CHECKED: u16 = 4033;
const GFX: u16 = 4034;
const BRICK: u16 = 4035;
const SLOPE_DOWN: u16 = 4036;
const STEPS: u16 = 4037;
const COLLIDE_SETUP: u16 = 4038;
const MINECART_DONE: u16 = 4039;
const NET_OFFSET: u16 = 4040;
const MOVE: u16 = 4041;
const AFTER_DRY: u16 = 4042;
const SLIME_RESTORE: u16 = 4043;
const MOUNT43: u16 = 4044;
const MOUNT43_RESTORE: u16 = 4045;
const DOWN_DASH: u16 = 4046;
const DOWN_DASH_RESTORE: u16 = 4047;
const TOUCHING: u16 = 4050;
const BOUNCE: u16 = 4051;
const DETONATOR: u16 = 4052;
const SLOPING: u16 = 4053;
const CONVEYOR: u16 = 4054;
const RUNNING: u16 = 4055;
const TRACK_SWITCH: u16 = 4056;
const HIT_SWITCH: u16 = 4057;
const SLIDE: u16 = 4058;
const UP_DOWN: u16 = 4059;
const SWITCH: u16 = 4060;
const PLATE: u16 = 4061;
const BORDERS: u16 = 4062;
const RIGHT_CLICK: u16 = 4063;
const ITEM_CHECK: u16 = 4064;
const FRAME: u16 = 4065;
const BEHEAD: u16 = 4066;
const DRILL: u16 = 4067;
const CAPS: u16 = 4068;
const SHADOWS: u16 = 4069;
const DEBUG: u16 = 4070;
const END: u16 = 4071;
const TRACK_LANDING: u16 = 4072;
const TRACK_JUMP: u16 = 4073;
const TRACK_BUMP: u16 = 4074;

// Flag bits in extra[0] (pristine local names).
const F23: i32 = 1 << 0; // wet at the segment start
const F24: i32 = 1 << 1; // lavaWet at the segment start
const F25: i32 = 1 << 2; // lava contact
const F26: i32 = 1 << 3; // lavaTime may refill
const F27: i32 = 1 << 4; // wet contact
const F28: i32 = 1 << 5; // honey contact (Collision.honey)
const F_SHIMMER: i32 = 1 << 6; // shimmer contact (Collision.shimmer)
const F_MOUNT_BLOCK: i32 = 1 << 7; // inside `if (mount.Active)` (pristine 28176)
const F_FALLING: i32 = 1 << 8;
const F31: i32 = 1 << 9; // ignorePlats
const F_FALL_THROUGH: i32 = 1 << 10;
const F33: i32 = 1 << 11; // hit a track switch
const F34: i32 = 1 << 12; // running achievement
const F_TRACK_JUMP: i32 = 1 << 13; // the track block's jumping sound is due
const F_TRACK_BUMP: i32 = 1 << 14; // the track block's bumper sound is due

const LAVA_COOLDOWN: usize = 4; // ImmunityCooldownID.Lava

fn flag(state: &PlayerState, bit: i32) -> bool {
    state.extra[0] & bit != 0
}

fn set_flag(state: &mut PlayerState, bit: i32, value: bool) {
    if value {
        state.extra[0] |= bit;
    } else {
        state.extra[0] &= !bit;
    }
}

/// `mount.Type` (-1 when the mount is not active: `Mount.Reset`).
fn mount_type(f: &PlayerFacts) -> i32 {
    if f.mount_active() { f.mount_type } else { -1 }
}

/// `Player.IsRidingTracks`.
fn is_riding_tracks(r: &PlayerRecord, f: &PlayerFacts) -> bool {
    f.mount_active() && (f.mount(PLAYER_MOUNT_CART) || (f.mount(PLAYER_MOUNT_CAN_GRIND_RAILS) && r.on_track != 0))
}

/// `Player.ShouldFloatInWater`.
fn should_float_in_water(r: &PlayerRecord, f: &PlayerFacts) -> bool {
    if r.can_float_in_water != 0 && r.control_down == 0 {
        if f.mount_active() {
            return f.mount_type == 37;
        }
        return true;
    }
    false
}

/// `Player.SlimeDontHyperJump`.
fn slime_dont_hyper_jump(r: &PlayerRecord, f: &PlayerFacts) -> bool {
    f.mount_active() && f.mount(PLAYER_MOUNT_SLIME) && r.wet_slime > 0 && r.control_jump == 0
}

/// `Player.isLockedToATile`.
fn is_locked_to_a_tile(f: &PlayerFacts) -> bool {
    f.helper(PLAYER_HELPER_SITTING) || f.helper(PLAYER_HELPER_SLEEPING)
}

fn lava_collision(px: f32, py: f32, width: i32, height: i32, input: &PlayerWorldInput) -> Result<bool, i32> {
    crate::tile_grid::projectile_lava_collision(px, py, width, height, input.max_tiles_x, input.max_tiles_y).map_err(|_| PLAYER_ERR_GRID)
}

fn call1(id: i32, a1: i32) -> PlayerCommand {
    let mut c = call(id);
    c.ints[1] = a1;
    c
}

fn add_buff(kind: i32, time: i32) -> PlayerCommand {
    let mut c = call(PLAYER_CALL_ADD_BUFF);
    c.ints[1] = kind;
    c.ints[2] = time;
    c.ints[3] = 0;
    c
}

fn collision_call(state: &PlayerState, id: i32) -> PlayerCommand {
    let mut c = call(id);
    c.ints[1] = flag(state, F_FALL_THROUGH) as i32;
    c.ints[2] = flag(state, F31) as i32;
    c
}

/// The `if (mount.Active && mount.AnyTrackRider)` block (pristine 28306-28384) on the record: Minecart.TrackCollision and
/// TrackRotation over the held grid (`minecart`). The delegate calls it makes are left for the phases after it: the
/// landing count in extra[3] with the position and the scaled velocity they saw in scratch_f[2..6] (the landing sound
/// and the sparks run inside TrackCollision, before it writes `position` / `velocity`), and the jumping and bumper sounds
/// as flags. Sets F33 (a pressure plate hit by the owner).
fn minecart_block(state: &mut PlayerState, flag32: bool, my: i32) -> Result<(), i32> {
    use super::minecart::{on_grid, settings_of, track_collision, track_rotation};
    let s = settings_of(&state.facts);
    let gravity = state.statics.default_gravity;
    let m = state.statics.mount;
    // DelegateMethods.Minecart.rotation / rotationOrigin as the block sets them (the landing sparks read them).
    state.scratch_f[6] = state.record.full_rotation;
    state.scratch_f[7] = state.record.full_rotation_origin_x;
    state.extra[4] = state.record.full_rotation_origin_y.to_bits() as i32;
    let r = &mut state.record;
    r.fart_kart_cloud_delay = 0.max(r.fart_kart_cloud_delay - 1);
    let num109 = if r.ignore_water != 0 || r.merman != 0 {
        1.0
    } else if r.shimmer_wet != 0 || r.honey_wet != 0 {
        0.25
    } else if r.wet == 0 {
        1.0
    } else {
        0.5
    };
    let (vector5, vector6) = ((r.position_x, r.position_y), (r.velocity_x, r.velocity_y));
    r.velocity_x *= num109;
    r.velocity_y *= num109;
    let (down, up) = (r.control_down != 0, r.control_up != 0);
    let out = on_grid(|g| {
        track_collision(g, &s, gravity, (r.position_x, r.position_y), (r.velocity_x, r.velocity_y), (r.last_boost_x, r.last_boost_y), r.width, r.height, down, up, r.fall_start2, false)
    })?;
    state.extra[3] = out.landings;
    state.scratch_f[2] = r.position_x;
    state.scratch_f[3] = r.position_y;
    state.scratch_f[4] = r.velocity_x;
    state.scratch_f[5] = r.velocity_y;
    (r.position_x, r.position_y) = out.position;
    (r.velocity_x, r.velocity_y) = (vector_div(out.velocity.0, num109), vector_div(out.velocity.1, num109));
    (r.last_boost_x, r.last_boost_y) = out.last_boost;
    let bit = |k: u8| out.bits & (1 << k) != 0;
    if !m.cart() && !bit(2) && !bit(0) && !bit(4) && !bit(5) {
        (r.position_x, r.position_y) = vector5;
        (r.velocity_x, r.velocity_y) = vector6;
    }
    if bit(0) {
        r.on_track = 1;
        let p = (r.position_x + r.velocity_x, r.position_y + r.velocity_y);
        let (gfx, rotation) = on_grid(|g| track_rotation(g, &s, gravity, p, r.width, r.height, down, up))?;
        r.gfx_off_y = gfx;
        r.full_rotation = rotation;
        r.full_rotation_origin_x = (r.width / 2) as f32;
        r.full_rotation_origin_y = r.height as f32;
    }
    let jump = flag32 && r.on_track == 0;
    let mut bump = false;
    if bit(1) {
        if r.control_left != 0 || r.control_right != 0 {
            r.cart_flip = (r.cart_flip == 0) as u8;
        }
        if r.velocity_x > 0.0 {
            r.direction = 1;
        } else if r.velocity_x < 0.0 {
            r.direction = -1;
        }
        bump = true;
    }
    let flag33 = bit(3) && r.who_am_i == my;
    if bit(2) {
        r.cart_ramp_time = ((r.velocity_x.abs() / m.run_speed().map_err(|_| PLAYER_ERR_MOUNT)?).min(1.0) * 20.0) as i32;
    }
    if bit(4) {
        r.track_boost -= 4.0;
    }
    if bit(5) {
        r.track_boost += 4.0;
    }
    set_flag(state, F33, flag33);
    set_flag(state, F_TRACK_JUMP, jump);
    set_flag(state, F_TRACK_BUMP, bump);
    Ok(())
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    // A state inside a nested entry (plan 72 10b-8, `nested.rs`) is not this unit's.
    if let Some(r) = super::nested::intercept(state, host, ctx, rng) {
        return r;
    }
    let _ = rng;
    if let Some(h) = host {
        if { h.status } != 0 {
            return Err(PLAYER_ERR_BAD_HOST);
        }
    }
    let mut host = host;
    let input = ctx.input;
    let i = { state.args.ints }[0];
    let my = input.my_player;
    for _ in 0..256 {
        let h = host.take();
        match state.phase {
            START => {
                if h.is_some() {
                    return Err(PLAYER_ERR_BAD_STATE);
                }
                state.extra[0] = 0;
                let mut fl = 0;
                let r = &mut state.record;
                if r.wet != 0 {
                    fl |= F23;
                }
                if r.lava_wet != 0 {
                    fl |= F24;
                }
                let mut num82 = r.height;
                if r.water_walk != 0 {
                    num82 -= 6;
                }
                let flag25 = if r.shimmering == 0 { lava_collision(r.position_x, r.position_y, r.width, num82, input)? } else { false };
                r.lava_wet = flag25 as u8;
                if flag25 {
                    fl |= F25;
                }
                let mut flag26 = true;
                r.lava_immune = (r.lava_immune != 0 || (r.ash_wood_bonus != 0 && r.lava_rose != 0)) as u8;
                let mut hurt: Option<(i32, i32)> = None;
                if flag25 && r.lava_immune == 0 {
                    flag26 = false;
                    if my == i && r.hurt_cooldowns[LAVA_COOLDOWN] <= 0 {
                        if r.lava_time > 0 {
                            r.lava_time -= 1;
                        } else {
                            let remix = input.has(PLAYER_WORLD_REMIX);
                            let mut num83 = 80;
                            let mut num84 = 420;
                            if remix {
                                num83 = 200;
                                num84 = 630;
                            }
                            if r.ash_wood_bonus != 0 {
                                if remix {
                                    num83 = 145;
                                }
                                num83 /= 2;
                                num84 -= 210;
                            }
                            if r.lava_rose != 0 {
                                num83 -= 45;
                                num84 -= 210;
                            }
                            hurt = Some((num83, num84));
                        }
                    }
                }
                if flag26 {
                    fl |= F26;
                }
                state.extra[0] = fl;
                if let Some((num83, num84)) = hurt {
                    state.extra[2] = num84;
                    let mut c = call(PLAYER_CALL_HURT_BY_OTHER);
                    c.ints[1] = 2; // PlayerDeathReason.ByOther(2)
                    c.ints[2] = num83;
                    c.ints[3] = 0; // hitDirection
                    c.ints[4] = 0; // pvp
                    c.ints[5] = 0; // quiet
                    c.ints[6] = 0; // Crit
                    c.ints[7] = LAVA_COOLDOWN as i32;
                    return yield_at(state, LAVA_HURT, c);
                }
                state.phase = AFTER_LAVA;
            }
            LAVA_HURT => {
                let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
                let ints = { h.ints };
                let num85 = ints_to_f64(ints[0], ints[1]);
                let num84 = state.extra[2];
                if num84 > 0 && num85 > 0.0 {
                    return yield_at(state, AFTER_LAVA, add_buff(24, num84));
                }
                state.phase = AFTER_LAVA;
            }
            AFTER_LAVA => {
                let f26 = flag(state, F26);
                let r = &mut state.record;
                if f26 && r.lava_time < r.lava_max {
                    r.lava_time += 1;
                }
                if r.lava_time > r.lava_max {
                    r.lava_time = r.lava_max;
                }
                let (flag27, flag28, shimmer) = wet_collision(r.position_x, r.position_y, r.width, r.height, input)?;
                state.statics.set_wet_collision(flag28, shimmer);
                let mut ask_shimmer = false;
                if shimmer {
                    r.shimmer_wet = 1;
                    ask_shimmer = r.who_am_i == my && r.shimmer_immune == 0;
                }
                set_flag(state, F27, flag27);
                set_flag(state, F28, flag28);
                set_flag(state, F_SHIMMER, shimmer);
                if ask_shimmer {
                    return yield_at(state, SHIMMER_CHECKED, service(SVC_SHIMMER_BUFF_CHECK));
                }
                state.phase = HONEY;
            }
            SHIMMER_CHECKED => {
                let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
                if h.bool_value != 0 {
                    return yield_at(state, HONEY, add_buff(353, 60));
                }
                state.phase = HONEY;
            }
            HONEY => {
                if flag(state, F28) && state.record.shimmering == 0 {
                    return yield_at(state, HONEY_SET, add_buff(48, 1800));
                }
                state.phase = WET_BRANCH;
            }
            HONEY_SET => {
                state.record.honey_wet = 1;
                state.phase = WET_BRANCH;
            }
            WET_BRANCH => {
                if flag(state, F27) {
                    let r = &state.record;
                    if (r.on_fire != 0 || r.on_fire3 != 0) && r.lava_wet == 0 {
                        state.extra[1] = 0;
                        state.phase = DEL_FIRE;
                    } else {
                        state.phase = STINKY;
                    }
                } else {
                    state.phase = EXIT_WET;
                }
            }
            DEL_FIRE | DEL_STINK => {
                let fire = state.phase == DEL_FIRE;
                loop {
                    let k = state.extra[1];
                    if !(0..PLAYER_BUFF_SLOTS as i32).contains(&k) {
                        state.phase = if fire { STINKY } else { ENTER_WET };
                        break;
                    }
                    state.extra[1] = k + 1;
                    let t = state.record.buff_type_at(k);
                    let hit = if fire { t == 24 || t == 323 } else { t == 120 };
                    if hit {
                        let phase = state.phase;
                        return yield_at(state, phase, call1(PLAYER_CALL_DEL_BUFF, k));
                    }
                }
            }
            STINKY => {
                if state.record.stinky != 0 {
                    state.extra[1] = 0;
                    state.phase = DEL_STINK;
                } else {
                    state.phase = ENTER_WET;
                }
            }
            ENTER_WET => {
                if state.record.wet != 0 {
                    state.phase = LIQUID_TAIL;
                    continue;
                }
                state.phase = ENTER_WET_SET;
                let f25 = flag(state, F25);
                let r = &mut state.record;
                if r.wet_count == 0 {
                    r.wet_count = 10;
                    if r.shimmering == 0 {
                        let id = if !f25 {
                            if r.shimmer_wet != 0 {
                                PRES_SPLASH_ENTER_SHIMMER
                            } else if r.honey_wet != 0 {
                                PRES_SPLASH_HONEY
                            } else {
                                PRES_SPLASH_ENTER_WATER
                            }
                        } else {
                            PRES_SPLASH_LAVA
                        };
                        return yield_at(state, ENTER_WET_SET, presentation(id));
                    }
                }
            }
            ENTER_WET_SET => {
                let float = should_float_in_water(&state.record, &state.facts);
                let r = &mut state.record;
                r.wet = 1;
                if float {
                    r.velocity_y /= 2.0;
                    if r.velocity_y > 3.0 {
                        r.velocity_y = 3.0;
                    }
                }
                state.phase = LIQUID_TAIL;
            }
            EXIT_WET => {
                state.phase = LIQUID_TAIL;
                let f24 = flag(state, F24);
                let jump_height = state.statics.jump_height;
                let r = &mut state.record;
                if r.wet != 0 {
                    r.wet = 0;
                    if r.jump > jump_height / 5 && r.wet_slime == 0 {
                        r.jump = jump_height / 5;
                    }
                    if r.wet_count == 0 {
                        r.wet_count = 10;
                        if r.shimmering == 0 {
                            let id = if !f24 {
                                if r.shimmer_wet != 0 {
                                    PRES_SPLASH_EXIT_SHIMMER
                                } else if r.honey_wet != 0 {
                                    PRES_SPLASH_HONEY
                                } else {
                                    PRES_SPLASH_EXIT_WATER
                                }
                            } else {
                                PRES_SPLASH_LAVA
                            };
                            return yield_at(state, LIQUID_TAIL, presentation(id));
                        }
                    }
                }
            }
            LIQUID_TAIL => {
                let (f28, shimmer) = (flag(state, F28), flag(state, F_SHIMMER));
                let r = &mut state.record;
                if !f28 {
                    r.honey_wet = 0;
                }
                if !shimmer {
                    r.shimmer_wet = 0;
                }
                if r.wet == 0 {
                    r.lava_wet = 0;
                    r.honey_wet = 0;
                    r.shimmer_wet = 0;
                }
                if r.wet_count > 0 {
                    r.wet_count -= 1;
                }
                if r.wet_slime > 0 {
                    r.wet_slime -= 1;
                }
                let active = state.facts.mount_active();
                set_flag(state, F_MOUNT_BLOCK, active);
                state.phase = MOUNT_WET;
                if active && state.record.dripping != 0 && state.facts.mount_type == 56 && state.record.who_am_i == my {
                    return yield_at(state, MOUNT_WET, call(PLAYER_CALL_MOUNT_TRY_DISMOUNT));
                }
            }
            MOUNT_WET => {
                state.phase = SNOW;
                if flag(state, F_MOUNT_BLOCK) && state.record.wet != 0 {
                    match mount_type(&state.facts) {
                        5 | 7 | 56 => {
                            if state.record.who_am_i == my {
                                return yield_at(state, SNOW, call(PLAYER_CALL_MOUNT_TRY_DISMOUNT));
                            }
                        }
                        3 | 50 => {
                            let r = &mut state.record;
                            r.wet_slime = 30;
                            if r.velocity_y > 2.0 {
                                r.velocity_y *= 0.9;
                            }
                            r.velocity_y -= 0.5;
                            if r.velocity_y < -4.0 {
                                r.velocity_y = -4.0;
                            }
                        }
                        _ => {}
                    }
                }
            }
            SNOW => {
                let r = &state.record;
                state.phase = GFX;
                // `Main.expertMode && ZoneSnow && wet && ..`: ZoneSnow is a pure read, asked last.
                if input.has(PLAYER_WORLD_EXPERT) && r.wet != 0 && r.lava_wet == 0 && r.honey_wet == 0 && r.arctic_diving_gear == 0 && r.environment_buff_immunity_timer == 0 {
                    return yield_at(state, SNOW_CHECKED, service(SVC_ZONE_SNOW));
                }
            }
            SNOW_CHECKED => {
                let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.phase = GFX;
                if h.bool_value != 0 {
                    return yield_at(state, GFX, add_buff(46, 150));
                }
            }
            GFX => {
                let f23 = flag(state, F23);
                let mtype = mount_type(&state.facts);
                let r = &mut state.record;
                let num107 = 1.0f32 + r.velocity_x.abs() / 3.0;
                if r.gfx_off_y > 0.0 {
                    r.gfx_off_y -= num107 * r.step_speed;
                    if r.gfx_off_y < 0.0 {
                        r.gfx_off_y = 0.0;
                    }
                } else if r.gfx_off_y < 0.0 {
                    r.gfx_off_y += num107 * r.step_speed;
                    if r.gfx_off_y > 0.0 {
                        r.gfx_off_y = 0.0;
                    }
                }
                if r.gfx_off_y > 32.0 {
                    r.gfx_off_y = 32.0;
                }
                if r.gfx_off_y < -32.0 {
                    r.gfx_off_y = -32.0;
                }
                if (r.wet == 0 && f23) && mtype == 49 && r.control_jump != 0 && r.velocity_y < -4.0 {
                    r.velocity_y *= 2.0;
                    r.velocity_x *= 2.0;
                    r.velocity_x = clamp_f32(r.velocity_x, -16.0, 16.0);
                    r.velocity_y = clamp_f32(r.velocity_y, -16.0, 16.0);
                }
                state.phase = SLOPE_DOWN;
                if my == i {
                    if state.record.ice_skate == 0 {
                        return yield_at(state, BRICK, call(PLAYER_CALL_CHECK_ICE_BREAK));
                    }
                    return yield_at(state, SLOPE_DOWN, call(PLAYER_CALL_CHECK_CRACKED_BRICK_BREAK));
                }
            }
            BRICK => {
                return yield_at(state, SLOPE_DOWN, call(PLAYER_CALL_CHECK_CRACKED_BRICK_BREAK));
            }
            SLOPE_DOWN => {
                if state.record.shimmering == 0 {
                    return yield_at(state, STEPS, call(PLAYER_CALL_SLOPE_DOWN_MOVEMENT));
                }
                state.phase = COLLIDE_SETUP;
            }
            STEPS => {
                let f = state.facts;
                let mtype = mount_type(&f);
                let mut flag29 = matches!(mtype, 7 | 8 | 12 | 44 | 49);
                let mut flag30 = mtype == 48;
                if !f.mount_active() {
                    flag29 = false;
                    flag30 = false;
                }
                let r = &mut state.record;
                let grav_dir = r.grav_dir as i32;
                if r.velocity_y == r.gravity && !is_riding_tracks(r, &f) && !flag30 && !flag29 {
                    let water_walk = r.water_walk != 0 || r.water_walk2 != 0;
                    step_down(r, input, grav_dir, water_walk)?;
                }
                if r.grav_dir == -1.0 {
                    if (r.carpet_frame != -1 || r.velocity_y <= r.gravity) && r.control_up == 0 {
                        let up = r.control_up != 0;
                        step_up(r, input, grav_dir, up, 0)?;
                    }
                } else if (r.carpet_frame != -1 || r.velocity_y >= r.gravity) && r.control_down == 0 && !is_riding_tracks(r, &f) && !flag29 && r.grappling[0] == -1 {
                    let up = r.control_up != 0;
                    step_up(r, input, grav_dir, up, 0)?;
                }
                state.phase = COLLIDE_SETUP;
            }
            COLLIDE_SETUP => {
                let f = state.facts;
                let mtype = mount_type(&f);
                let r = &mut state.record;
                r.old_position_x = r.position_x;
                r.old_position_y = r.position_y;
                r.old_direction = r.direction;
                let mut falling = false;
                if r.velocity_y > r.gravity {
                    falling = true;
                }
                if r.velocity_y < -r.gravity {
                    falling = true;
                }
                let vector4_x = r.velocity_x;
                let num108 = r.slide_dir;
                r.slide_dir = 0;
                let mut flag31 = false;
                let mut fall_through = r.control_down != 0;
                flag31 |= f.mount_active() && mtype == 55 && num108 != 0;
                let mount_forces = f.mount_active() && (f.mount(PLAYER_MOUNT_CART) || matches!(mtype, 12 | 7 | 8 | 23 | 44 | 48));
                if (r.grav_dir == -1.0) | mount_forces | (r.going_down_with_grapple != 0) | (r.pulley != 0) {
                    flag31 = true;
                    fall_through = true;
                }
                let flag32 = r.on_track != 0;
                r.on_track = 0;
                state.scratch_f[0] = vector4_x;
                set_flag(state, F_FALLING, falling);
                set_flag(state, F31, flag31);
                set_flag(state, F_FALL_THROUGH, fall_through);
                set_flag(state, F33, false);
                state.phase = NET_OFFSET;
                if f.mount_active() && f.mount(PLAYER_MOUNT_ANY_TRACK_RIDER) {
                    // ABI 42 unit 47: the track block natively (was service SVC_MINECART_TRACK); its delegate calls go
                    // out after it, in pristine order (TRACK_LANDING, TRACK_JUMP, TRACK_BUMP).
                    minecart_block(state, flag32, my)?;
                    state.phase = TRACK_LANDING;
                }
            }
            TRACK_LANDING => {
                state.phase = TRACK_JUMP;
                let n = state.extra[3];
                if n > 0 {
                    state.extra[3] = 0;
                    let mut c = call(PLAYER_CALL_MOUNT_FX);
                    c.ints[1] = MOUNT_FX_TRACK_LANDING;
                    c.ints[2] = n;
                    let mut fl = c.floats;
                    let origin_y = f32::from_bits(state.extra[4] as u32);
                    fl[..7].copy_from_slice(&[state.scratch_f[2], state.scratch_f[3], state.scratch_f[4], state.scratch_f[5], state.scratch_f[6], state.scratch_f[7], origin_y]);
                    c.floats = fl;
                    return yield_at(state, TRACK_JUMP, c);
                }
            }
            TRACK_JUMP => {
                state.phase = TRACK_BUMP;
                if flag(state, F_TRACK_JUMP) {
                    let mut c = call(PLAYER_CALL_MOUNT_FX);
                    c.ints[1] = MOUNT_FX_TRACK_JUMP_SOUND;
                    return yield_at(state, TRACK_BUMP, c);
                }
            }
            TRACK_BUMP => {
                state.phase = NET_OFFSET;
                if flag(state, F_TRACK_BUMP) {
                    let mut c = call(PLAYER_CALL_MOUNT_FX);
                    c.ints[1] = MOUNT_FX_TRACK_BUMPER_SOUND;
                    return yield_at(state, NET_OFFSET, c);
                }
            }
            MINECART_DONE => return Err(PLAYER_ERR_BAD_STATE),
            NET_OFFSET => {
                let flag34 = state.record.who_am_i == my && !state.facts.mount_active();
                set_flag(state, F34, flag34);
                let r = &mut state.record;
                state.scratch_f[1] = r.position_x;
                if r.vortex_debuff != 0 {
                    let (cx, _) = r.center();
                    let a = cx % 120.0 / 120.0 * (std::f32::consts::PI * 2.0);
                    r.velocity_y = r.velocity_y * 0.8 + ((a as f64).cos() as f32) * 5.0 * 0.2;
                }
                let c = collision_call(state, PLAYER_CALL_UPDATE_NET_OFFSET);
                return yield_at(state, MOVE, c);
            }
            MOVE => {
                const NUM110: f32 = 0.5;
                const NUM111: f32 = 0.5;
                const MOVEMENT_SPEED: f32 = 0.25;
                const NUM112: f32 = 0.375;
                let r = &mut state.record;
                if r.tongued != 0 {
                    r.position_x += r.velocity_x;
                    r.position_y += r.velocity_y;
                    set_flag(state, F34, false);
                    state.phase = TOUCHING;
                } else if r.shimmering != 0 {
                    r.position_x += r.velocity_x * NUM112;
                    r.position_y += r.velocity_y * NUM112;
                    state.phase = TOUCHING;
                } else {
                    let speed = if r.shimmer_wet != 0 {
                        Some(NUM112)
                    } else if r.honey_wet != 0 && r.ignore_water == 0 {
                        Some(MOVEMENT_SPEED)
                    } else if r.wet != 0 && r.merman == 0 && r.ignore_water == 0 && r.trident == 0 {
                        Some(if r.lava_wet != 0 { NUM111 } else { NUM110 })
                    } else {
                        None
                    };
                    return match speed {
                        Some(s) => {
                            let mut c = collision_call(state, PLAYER_CALL_WET_COLLISION);
                            c.floats[0] = s;
                            yield_at(state, DOWN_DASH, c)
                        }
                        None => {
                            let c = collision_call(state, PLAYER_CALL_DRY_COLLISION);
                            yield_at(state, AFTER_DRY, c)
                        }
                    };
                }
            }
            AFTER_DRY => {
                let f = state.facts;
                let r = &mut state.record;
                state.phase = MOUNT43;
                if f.mount_active() && f.mount(PLAYER_MOUNT_SLIME) && r.velocity_y != 0.0 && !slime_dont_hyper_jump(r, &f) {
                    state.scratch_f[2] = r.velocity_x;
                    r.velocity_x = 0.0;
                    let c = collision_call(state, PLAYER_CALL_DRY_COLLISION);
                    return yield_at(state, SLIME_RESTORE, c);
                }
            }
            SLIME_RESTORE | MOUNT43_RESTORE | DOWN_DASH_RESTORE => {
                state.record.velocity_x = state.scratch_f[2];
                state.phase = match state.phase {
                    SLIME_RESTORE => MOUNT43,
                    MOUNT43_RESTORE => DOWN_DASH,
                    _ => TOUCHING,
                };
            }
            MOUNT43 => {
                let f = state.facts;
                let r = &mut state.record;
                state.phase = DOWN_DASH;
                if f.mount_active() && f.mount_type == 43 && r.velocity_y != 0.0 {
                    state.scratch_f[2] = r.velocity_x;
                    r.velocity_x = 0.0;
                    let c = collision_call(state, PLAYER_CALL_DRY_COLLISION);
                    return yield_at(state, MOUNT43_RESTORE, c);
                }
            }
            DOWN_DASH => {
                let r = &mut state.record;
                state.phase = TOUCHING;
                if r.is_performing_jump_down_dash != 0 && r.velocity_y != 0.0 {
                    state.scratch_f[2] = r.velocity_x;
                    r.velocity_x = 0.0;
                    let c = collision_call(state, PLAYER_CALL_DRY_COLLISION);
                    return yield_at(state, DOWN_DASH_RESTORE, c);
                }
            }
            TOUCHING => return yield_at(state, BOUNCE, call(PLAYER_CALL_UPDATE_TOUCHING_TILES)),
            BOUNCE => {
                let falling = flag(state, F_FALLING) as i32;
                return yield_at(state, DETONATOR, call1(PLAYER_CALL_TRY_BOUNCING_BLOCKS, falling));
            }
            DETONATOR => return yield_at(state, SLOPING, call(PLAYER_CALL_TRY_LANDING_ON_DETONATOR)),
            SLOPING => {
                if state.record.shimmering == 0 && state.record.tongued == 0 {
                    let c = collision_call(state, PLAYER_CALL_SLOPING_COLLISION);
                    return yield_at(state, CONVEYOR, c);
                }
                state.phase = RUNNING;
            }
            CONVEYOR => {
                state.phase = RUNNING;
                if !is_locked_to_a_tile(&state.facts) {
                    return yield_at(state, RUNNING, service(SVC_STEP_CONVEYOR_BELT));
                }
            }
            RUNNING => {
                state.phase = TRACK_SWITCH;
                if flag(state, F34) && state.record.velocity_y == 0.0 {
                    let mut c = service(SVC_HANDLE_RUNNING);
                    c.floats[0] = (state.record.position_x - state.scratch_f[1]).abs();
                    return yield_at(state, TRACK_SWITCH, c);
                }
            }
            TRACK_SWITCH => {
                if flag(state, F33) {
                    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
                    c.ints[0] = 13;
                    c.ints[1] = -1;
                    c.ints[2] = -1;
                    c.ints[3] = state.record.who_am_i;
                    return yield_at(state, HIT_SWITCH, c);
                }
                state.phase = SLIDE;
            }
            HIT_SWITCH => return yield_at(state, SLIDE, service(SVC_HIT_TRACK_SWITCH)),
            SLIDE => {
                let vector4_x = state.scratch_f[0];
                let r = &mut state.record;
                if vector4_x != r.velocity_x {
                    if vector4_x < 0.0 {
                        r.slide_dir = -1;
                    } else if vector4_x > 0.0 {
                        r.slide_dir = 1;
                    }
                }
                return yield_at(state, UP_DOWN, service(SVC_COLLISION_UP_DOWN));
            }
            UP_DOWN => {
                let h = h.ok_or(PLAYER_ERR_BAD_STATE)?;
                let ints = { h.ints };
                let (up, down) = (ints[0] != 0, ints[1] != 0);
                let r = &mut state.record;
                if r.grav_dir == 1.0 && up {
                    r.velocity_y = 0.01;
                    if r.merman == 0 {
                        r.jump = 0;
                    }
                } else if r.grav_dir == -1.0 && down {
                    r.velocity_y = -0.01;
                    if r.merman == 0 {
                        r.jump = 0;
                    }
                }
                state.phase = SWITCH;
                if r.velocity_y == 0.0 && r.grappling[0] == -1 {
                    let falling = flag(state, F_FALLING) as i32;
                    return yield_at(state, SWITCH, call1(PLAYER_CALL_FLOOR_VISUALS, falling));
                }
            }
            SWITCH => {
                state.phase = PLATE;
                if state.record.who_am_i == my && state.record.shimmering == 0 {
                    return yield_at(state, PLATE, service(SVC_SWITCH_TILES));
                }
            }
            PLATE => return yield_at(state, BORDERS, call(PLAYER_CALL_PRESSURE_PLATE_UPDATE)),
            BORDERS => return yield_at(state, RIGHT_CLICK, call(PLAYER_CALL_BORDERS_MOVEMENT)),
            RIGHT_CLICK => {
                state.record.num_minions = 0;
                state.record.slots_minions = 0.0;
                state.phase = ITEM_CHECK;
                if input.net_mode != 2 && mount_type(&state.facts) != 8 {
                    return yield_at(state, ITEM_CHECK, call(PLAYER_CALL_MANAGE_RIGHT_CLICK));
                }
            }
            ITEM_CHECK => return yield_at(state, FRAME, call1(PLAYER_CALL_ITEM_CHECK_WRAPPED, i)),
            FRAME => return super::nested::begin(state, ctx, rng, PLAYER_ENTRY_PLAYER_FRAME, [0; 8], BEHEAD, call(PLAYER_CALL_PLAYER_FRAME)),
            BEHEAD => {
                if let Some(c) = super::u59_visuals::inline_presentation(PLAYER_ENTRY_DEAD_CELLS_BEHEADED, &state.record, &state.facts, input) {
                    return yield_at(state, DRILL, c);
                }
                state.phase = DRILL;
            }
            DRILL => {
                state.phase = CAPS;
                if mount_type(&state.facts) == 8 {
                    return yield_at(state, CAPS, call(PLAYER_CALL_MOUNT_USE_DRILL));
                }
            }
            CAPS => {
                let r = &mut state.record;
                if r.stat_life > r.stat_life_max2 {
                    r.stat_life = r.stat_life_max2;
                }
                if r.stat_mana > r.stat_mana_max2 {
                    r.stat_mana = r.stat_mana_max2;
                }
                r.grappling[0] = -1;
                r.grap_count = 0;
                // Plan 72 10b-8 last stop: UpdateReleaseUseTile native (was CALL 126).
                super::u63_small::release_use_tile(&mut state.record);
                state.phase = SHADOWS;
            }
            SHADOWS => {
                if let Some(c) = super::u59_visuals::inline_presentation(PLAYER_ENTRY_UPDATE_ADVANCED_SHADOWS, &state.record, &state.facts, input) {
                    return yield_at(state, DEBUG, c);
                }
                state.phase = DEBUG;
            }
            DEBUG => {
                if state.record.who_am_i == my {
                    return yield_at(state, END, presentation(PRES_DEBUG_SECTIONS));
                }
                state.phase = END;
            }
            END => {
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

/// `Utils.Clamp<float>(value, min, max)`: max is tested first.
fn clamp_f32(value: f32, min: f32, max: f32) -> f32 {
    if value > max {
        max
    } else if value < min {
        min
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::tables_empty;
    use crate::player::tests_grid::{grid_tiles, solid_below};

    const W: i32 = 40;
    const H: i32 = 120; // the liquid scans stop at maxTilesY - 40

    fn input(my_player: i32) -> PlayerWorldInput {
        PlayerWorldInput { my_player, max_tiles_x: W, max_tiles_y: H, net_mode: 2, ..PlayerWorldInput::default() }
    }

    fn standing() -> PlayerRecord {
        let mut r = PlayerRecord { position_x: 320.0, position_y: 30.0 * 16.0 - 42.0, width: 20, height: 42, grav_dir: 1.0, gravity: 0.4, step_speed: 1.0, carpet_frame: -1, lava_max: 420, ..PlayerRecord::default() };
        r.grappling = [-1; 20];
        r
    }

    /// Run segment E from phase 4000, answering every command with `answer(command)`; returns the commands (DONE last).
    fn run(record: PlayerRecord, facts: PlayerFacts, input: PlayerWorldInput, mut answer: impl FnMut(&PlayerCommand, &mut PlayerState) -> PlayerHostResult) -> (Result<Vec<PlayerCommand>, i32>, Box<PlayerState>) {
        let (ps, ns, js) = tables_empty();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut state = Box::new(PlayerState { version: PLAYER_STATE_VERSION, phase: START, record, facts, input, ..PlayerState::default() });
        state.args.kind = PLAYER_ENTRY_UPDATE as u16;
        let mut rng = UnifiedRandom::new(5);
        let mut out = Vec::new();
        let mut host: Option<PlayerHostResult> = None;
        for _ in 0..200 {
            match advance(&mut state, host.as_ref(), &ctx, &mut rng) {
                Ok(c) => {
                    out.push(c);
                    if c.kind == PLAYER_CMD_DONE {
                        return (Ok(out), state);
                    }
                    host = Some(answer(&c, &mut state));
                }
                Err(e) => return (Err(e), state),
            }
        }
        (Err(-99), state)
    }

    fn ids(cs: &[PlayerCommand]) -> Vec<(u16, i32)> {
        cs.iter().map(|c| (c.kind, { c.ints }[0])).collect()
    }

    fn floor_grid(liquid_rows: Option<(usize, u8, u8)>) -> std::sync::MutexGuard<'static, ()> {
        grid_tiles(W, H, move |_, y| {
            let mut t = solid_below(y, 30);
            if let Some((from, amount, header)) = liquid_rows {
                if y >= from && y < 30 {
                    t.liquid = amount;
                    t.b_header = header;
                }
            }
            t
        })
    }

    #[test]
    fn without_a_usable_grid_the_segment_fails_to_managed() {
        // A world larger than the native grid stands for "no usable grid": the collision helpers refuse it.
        let _g = floor_grid(None);
        let big = PlayerWorldInput { max_tiles_x: W + 100, ..input(255) };
        let (res, _) = run(standing(), PlayerFacts::default(), big, |_, _| PlayerHostResult::default());
        assert_eq!(res, Err(PLAYER_ERR_GRID));
    }

    #[test]
    fn remote_dry_idle_runs_the_tail_in_pristine_order() {
        let _g = floor_grid(None);
        let (res, s) = run(standing(), PlayerFacts::default(), input(255), |c, _| {
            let mut h = PlayerHostResult::default();
            if c.kind == PLAYER_CMD_SERVICE && { c.ints }[0] == SVC_COLLISION_UP_DOWN {
                h.ints = [0; 8];
            }
            h
        });
        let cs = res.unwrap();
        let call = |id| (PLAYER_CMD_CALL, id);
        let svc = |id| (PLAYER_CMD_SERVICE, id);
        assert_eq!(
            ids(&cs),
            vec![
                call(PLAYER_CALL_SLOPE_DOWN_MOVEMENT),
                call(PLAYER_CALL_UPDATE_NET_OFFSET),
                call(PLAYER_CALL_DRY_COLLISION),
                call(PLAYER_CALL_UPDATE_TOUCHING_TILES),
                call(PLAYER_CALL_TRY_BOUNCING_BLOCKS),
                call(PLAYER_CALL_TRY_LANDING_ON_DETONATOR),
                call(PLAYER_CALL_SLOPING_COLLISION),
                svc(SVC_STEP_CONVEYOR_BELT),
                svc(SVC_COLLISION_UP_DOWN),
                call(PLAYER_CALL_FLOOR_VISUALS),
                call(PLAYER_CALL_PRESSURE_PLATE_UPDATE),
                call(PLAYER_CALL_BORDERS_MOVEMENT),
                call(PLAYER_CALL_ITEM_CHECK_WRAPPED),
                // `PlayerFrame` as the nested entry 929: its services and the set-dust presentation (was CALL 89).
                svc(super::u58_player_frame::PF_SVC_VISIBLE_ACCESSORIES),
                svc(super::u58_player_frame::PF_SVC_SET_MATCH),
                svc(super::u58_player_frame::PF_SVC_SET_MATCH),
                svc(super::u58_player_frame::PF_SVC_SET_MATCH),
                svc(super::u58_player_frame::PF_SVC_ARMOR_EFFECTS),
                svc(super::u58_player_frame::PF_SVC_SOUND_DUST),
                (PLAYER_CMD_PRESENTATION, super::u58_player_frame::PF_PRESENT_SET_DUST),
                svc(super::u58_player_frame::PF_SVC_FOOTBALL),
                (PLAYER_CMD_PRESENTATION, super::super::u59_visuals::PV_ADVANCED_SHADOWS),
                (PLAYER_CMD_DONE, 0),
            ]
        );
        assert_eq!(({ s.record.grappling }[0], { s.record.grap_count }, { s.record.wet }, { s.record.old_position_y }), (-1, 0, 0, 30.0 * 16.0 - 42.0));
        assert_eq!({ s.waiting }, PLAYER_CMD_DONE);
    }

    #[test]
    fn entering_water_splashes_once_and_counts_down() {
        let _g = floor_grid(Some((20, 255, 0)));
        let r = PlayerRecord { velocity_y: 4.0, can_float_in_water: 1, ..standing() };
        let (res, s) = run(r, PlayerFacts::default(), input(255), |_, _| PlayerHostResult::default());
        let cs = res.unwrap();
        assert_eq!(ids(&cs)[0], (PLAYER_CMD_PRESENTATION, PRES_SPLASH_ENTER_WATER));
        // Wet: WetCollision with the water speed instead of DryCollision.
        let wet = cs.iter().find(|c| c.kind == PLAYER_CMD_CALL && { c.ints }[0] == PLAYER_CALL_WET_COLLISION).unwrap();
        assert_eq!({ wet.floats }[0], 0.5);
        assert!(!cs.iter().any(|c| c.kind == PLAYER_CMD_CALL && { c.ints }[0] == PLAYER_CALL_DRY_COLLISION));
        assert_eq!(({ s.record.wet }, { s.record.wet_count }, { s.record.velocity_y }), (1, 9, 2.0));
    }

    #[test]
    fn local_player_in_lava_is_hurt_then_burns() {
        let _g = floor_grid(Some((20, 255, 0x20)));
        let r = PlayerRecord { who_am_i: 0, ..standing() };
        let (res, s) = run(r, PlayerFacts::default(), input(0), |c, _| {
            let mut h = PlayerHostResult::default();
            if c.kind == PLAYER_CMD_CALL && { c.ints }[0] == PLAYER_CALL_HURT_BY_OTHER {
                let (lo, hi) = f64_to_ints(80.0);
                h.ints[0] = lo;
                h.ints[1] = hi;
            }
            h
        });
        let cs = res.unwrap();
        assert_eq!({ cs[0].ints }, [PLAYER_CALL_HURT_BY_OTHER, 2, 80, 0, 0, 0, 0, 4]);
        assert_eq!(&{ cs[1].ints }[..3], &[PLAYER_CALL_ADD_BUFF, 24, 420]);
        assert_eq!(ids(&cs)[2], (PLAYER_CMD_PRESENTATION, PRES_SPLASH_LAVA));
        assert_eq!(({ s.record.lava_wet }, { s.record.lava_time }), (1, 0));
        // The local player also checks ice / bricks and switch tiles, and draws the debug sections.
        assert!(cs.iter().any(|c| c.kind == PLAYER_CMD_CALL && { c.ints }[0] == PLAYER_CALL_CHECK_ICE_BREAK));
        assert!(cs.iter().any(|c| c.kind == PLAYER_CMD_SERVICE && { c.ints }[0] == SVC_SWITCH_TILES));
        assert_eq!(ids(&cs)[cs.len() - 2], (PLAYER_CMD_PRESENTATION, PRES_DEBUG_SECTIONS));
    }

    #[test]
    fn water_removes_fire_buffs_in_slot_order() {
        let _g = floor_grid(Some((20, 255, 0)));
        let mut r = PlayerRecord { on_fire: 1, wet: 1, ..standing() };
        r.buff_type[0] = 24;
        r.buff_type[1] = 24;
        r.buff_type[2] = 323;
        let (res, _) = run(r, PlayerFacts::default(), input(255), |c, s| {
            // Emulate DelBuff's shift: the later buffs move down one slot.
            if c.kind == PLAYER_CMD_CALL && { c.ints }[0] == PLAYER_CALL_DEL_BUFF {
                let k = { c.ints }[1] as usize;
                let mut b = s.record.buff_type;
                b.copy_within(k + 1.., k);
                b[43] = 0;
                s.record.buff_type = b;
            }
            PlayerHostResult::default()
        });
        let cs = res.unwrap();
        let dels: Vec<i32> = cs.iter().filter(|c| c.kind == PLAYER_CMD_CALL && { c.ints }[0] == PLAYER_CALL_DEL_BUFF).map(|c| { c.ints }[1]).collect();
        // Pristine's loop skips the buff that slides into the slot just cleared.
        assert_eq!(dels, vec![0, 1]);
    }

    #[test]
    fn minecart_block_runs_native_and_sends_its_jumping_sound() {
        // A cart on plain ground (no track tile): TrackCollision finds no track, so the cart leaves the track it was on
        // and the jumping sound is due; no pressure plate, so no track switch.
        let _g = floor_grid(None);
        let facts = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE | PLAYER_MOUNT_CART | PLAYER_MOUNT_ANY_TRACK_RIDER, mount_type: 6, ..PlayerFacts::default() };
        let r = PlayerRecord { on_track: 1, who_am_i: 3, ..standing() };
        let (res, s) = run(r, facts, input(255), |_, _| PlayerHostResult::default());
        let cs = res.unwrap();
        let k = ids(&cs);
        assert!(!k.contains(&(PLAYER_CMD_SERVICE, SVC_MINECART_TRACK)));
        assert!(!k.contains(&(PLAYER_CMD_SERVICE, SVC_HIT_TRACK_SWITCH)));
        assert!(cs.iter().any(|c| c.kind == PLAYER_CMD_CALL && { c.ints }[0] == PLAYER_CALL_MOUNT_FX && { c.ints }[1] == MOUNT_FX_TRACK_JUMP_SOUND));
        // A cart forces fallThrough / ignorePlats on the collision calls.
        let dry = cs.iter().find(|c| c.kind == PLAYER_CMD_CALL && { c.ints }[0] == PLAYER_CALL_DRY_COLLISION).unwrap();
        assert_eq!((&{ dry.ints }[1..3]), &[1, 1]);
        assert_eq!({ s.record.on_track }, 0);
    }
}
