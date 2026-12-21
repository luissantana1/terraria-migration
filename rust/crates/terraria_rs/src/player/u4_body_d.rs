//! ABI 32 unit 4 `body_d`: segment D of `Player.Update(int i)` (entry 16), phases 3000..=3999. **Ported.**
//!
//! Source: pristine Player.cs 27156-27868.
//! * Phase [`body::D_MID_BRANCH`] (3000) = pristine 27156 `else if (!flag19)` inside the `CCed`-else branch: mount
//!   hover / mount flight, slow fall, the wing glide (wing dust and wing frames), cart ramps (27156-27559), then the max
//!   fall speed clamp (27560-27595) that closes the branch. Segment C enters here when its rocket-boot test
//!   (`if (rocketDelay > 0)`) was false. **If C ran the rocket branch** it must still enter here (the clamp at
//!   27560 is D's) with `locals[BODY_FLAG19] = 1`: `flag19` is not read after 27156 except by that `else if`, so a true
//!   `flag19` skips exactly the `else if` and runs the clamp, which is what pristine does after the rocket branch.
//! * Phase [`body::D_AFTER_BRANCH`] (3500) = pristine 27600 (after the `pulley` / `grappling` / else statement): wing
//!   slowdown for hover wings, `GrabItems`, `LookForTileInteractions`, the Wall of Flesh tongue, the local-player block
//!   27681-27825 (WOFTongue, quick grapple, NPC chat / sign UI, minecart ramming NPCs, Update_NPCCollision, hurt tiles,
//!   shimmer unstuck), the left/right control timers, GrappleMovement / StickyMovement / CheckDrowning, and the
//!   reverse-gravity water-walk reset. Ends with `body::segment_next(state, SEGMENT_E)`.
//!
//! Locals: `flag19` / `flag20` come from C (`locals[BODY_FLAG19]` / `locals[BODY_FLAG20]`) and are read only at phase
//! 3000, before any yield. D's own locals live in `scratch` / `scratch_f` across its yields (D uses none of its
//! `locals` block 24..=27).
//!
//! Draw order: `Main.rand` draws that decide whether a wing dust spawns are native; the dust itself (with any draws
//! inside `Dust.NewDust` or after it) is a presentation command, so the order is pristine's. The wing 26 and wing 37
//! blocks are each one presentation command including their own draws (they only spawn dust; `wingFrame = 2` is
//! native). The minecart crit draw `Main.rand.Next(1, 101)` is native; `GetMinecartDamage` (which draws through
//! `Main.DamageVar`) is CALL 133.
//!
//! Ids: presentation and service `player_unit_id(4, 0..=999)` = 204000..=204999; the C# host side is
//! `csharp/common/PortDiag/PlayerUnit4BodyD.cs` (`PresentationUnit4` / `ServiceUnit4`).

use super::body::{BODY_FLAG19, BODY_FLAG20, D_AFTER_BRANCH, D_MID_BRANCH, SEGMENT_E};
use super::*;

/// The whole segment is ported.
pub const ADMITTED: bool = true;

// Services (SERVICE, i0 = id).
/// `Main.wofNPCIndex` -> int_value.
pub const D_SERVICE_WOF_NPC_INDEX: i32 = player_unit_id(4, 0);
/// The local player's UI checks, pristine 27698-27740 unchanged: close the NPC chat when out of reach
/// (`SetTalkNPC(-1)`, sound 11), close the sign when out of reach, `Main.editSign` / `Main.editChest` text input.
pub const D_SERVICE_LOCAL_UI: i32 = player_unit_id(4, 1);
/// Minecart ram, NPC i1, player slot i2: int_value = `Main.npc[i1].immune[i2]`, float_value = `knockBackResist`.
pub const D_SERVICE_RAM_NPC_INFO: i32 = player_unit_id(4, 2);
/// Minecart ram after the hit, NPC i1, player slot i2: `Main.npc[i1].immune[i2] = 30`; when the NPC is no longer
/// active, `AchievementsHelper.HandleSpecialEvent(this, 9)`.
pub const D_SERVICE_RAM_NPC_HIT: i32 = player_unit_id(4, 3);

// Presentation (PRESENTATION, i0 = id); the host reads position, size, direction, wings and cWings from the player.
pub const D_PRES_WING10_DUST: i32 = player_unit_id(4, 100); // 27250 dust 76
pub const D_PRES_WING34_DUST: i32 = player_unit_id(4, 101); // 27262 dust 261
pub const D_PRES_WING51_DUST: i32 = player_unit_id(4, 102); // 27276 dust 261, orange
pub const D_PRES_WING9_DUST: i32 = player_unit_id(4, 103); // 27298 dust 6
pub const D_PRES_WING29_DUST: i32 = player_unit_id(4, 104); // 27311 dust 6 (+ its own `Main.rand.Next(10)` fadeIn draw)
pub const D_PRES_WING6_DUST: i32 = player_unit_id(4, 105); // 27329 dust 55
pub const D_PRES_WING5_DUST: i32 = player_unit_id(4, 106); // 27342 dust 58
pub const D_PRES_WING4_SOUND: i32 = player_unit_id(4, 107); // 27355 SoundID.Item13 at position
pub const D_PRES_WING4_DUST: i32 = player_unit_id(4, 108); // 27370 dust 6 at (f0, f1)
pub const D_PRES_WING26_DUST: i32 = player_unit_id(4, 109); // 27446-27474 (its own `Main.rand.Next(2)`)
pub const D_PRES_WING37_DUST: i32 = player_unit_id(4, 110); // 27478-27515 (its own NextFloat / SelectRandom / Next(3))

// Phases. 3000 and 3500 are the hand-over points (body.rs); the rest are D's resume points.
const P_HOVER_FLIGHT: u16 = 3002; // after mount.Flight()
const P_FLIGHT_WING_STATS: u16 = 3003; // after GetWingStats (mount 54)
const P_WING_GLIDE: u16 = 3010; // wing dust chain start (velocity.Y > 0)
const P_W34_ASK: u16 = 3011;
const P_W34: u16 = 3012; // after ShouldDrawWingsThatAreAlwaysAnimated()
const P_W51: u16 = 3013;
const P_W9: u16 = 3014;
const P_W29: u16 = 3015;
const P_W6: u16 = 3016;
const P_W4: u16 = 3017;
const P_W4_DUST: u16 = 3018;
const P_W4_FRAME: u16 = 3019;
const P_WING_GRAVITY: u16 = 3080;
const P_MAX_FALL: u16 = 3090;
const P_LOOK: u16 = 3501;
const P_TONGUE: u16 = 3502;
const P_TONGUE_WOF: u16 = 3503;
const P_TONGUE_PULL: u16 = 3504;
const P_TONGUE_DEL_BUFF: u16 = 3505;
const P_LOCAL: u16 = 3510;
const P_HOOK: u16 = 3511;
const P_HOOK_DONE: u16 = 3512;
const P_LOCAL_UI: u16 = 3513;
const P_CART: u16 = 3514;
const P_RAM_LOOP: u16 = 3520;
const P_RAM_INFO: u16 = 3521;
const P_RAM_CAN_HIT: u16 = 3522;
const P_RAM_CRIT: u16 = 3523;
const P_RAM_APPLIED: u16 = 3525;
const P_RAM_NEXT: u16 = 3526;
const P_NPC_COLLISION: u16 = 3530;
const P_HURT_TILE: u16 = 3531;
const P_HURT_TILE_ANSWER: u16 = 3532;
const P_SHIMMER_UNSTUCK: u16 = 3533;
const P_TIMERS: u16 = 3540;
const P_STICKY: u16 = 3541;
const P_DROWNING: u16 = 3542;
const P_TAIL: u16 = 3543;

// scratch slots
const S_INDEX: usize = 0; // DelBuff loop index / ram loop NPC index
const S_RECT: usize = 1; // 1..=4: the ram rectangle (x, y, w, h)
const S_CRIT: usize = 5;
const SF_NUM44: usize = 0; // mount flight acceleration
const SF_NUM45: usize = 1; // mount flight speed
const SF_KB_RESIST: usize = 2;

fn hover_down(r: &PlayerRecord) -> bool {
    r.control_down != 0 || r.try_keeping_hovering_down != 0
}

fn hover_up(r: &PlayerRecord) -> bool {
    r.control_up != 0 || r.try_keeping_hovering_up != 0
}

/// FNA `Vector2.Length()`: the float sum, `Math.Sqrt` in double.
fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// XNA `Rectangle.Intersects`.
fn intersects(a: [i32; 4], b: [i32; 4]) -> bool {
    b[0] < a[0] + a[2] && a[0] < b[0] + b[2] && b[1] < a[1] + a[3] && a[1] < b[1] + b[3]
}

/// XNA `Rectangle.Intersect` (empty when they do not overlap).
fn intersect(a: [i32; 4], b: [i32; 4]) -> [i32; 4] {
    let right = (a[0] + a[2]).min(b[0] + b[2]);
    let left = a[0].max(b[0]);
    let top = a[1].max(b[1]);
    let bottom = (a[1] + a[3]).min(b[1] + b[3]);
    if right > left && bottom > top {
        [left, top, right - left, bottom - top]
    } else {
        [0, 0, 0, 0]
    }
}

fn draw(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| PLAYER_ERR_RNG)
}

/// `velocity.Y += gravity / 3f * gravDir` and the one-third max fall clamp (27206-27219 and 27546-27558).
fn third_gravity(r: &mut PlayerRecord) {
    r.velocity_y += r.gravity / 3.0 * r.grav_dir;
    if r.grav_dir == 1.0 {
        if r.velocity_y > r.max_fall_speed / 3.0 && !hover_down(r) {
            r.velocity_y = r.max_fall_speed / 3.0;
        }
    } else if r.velocity_y < -r.max_fall_speed / 3.0 && !hover_up(r) {
        r.velocity_y = -r.max_fall_speed / 3.0;
    }
}

/// Mount flight with `num44` / `num45` (27189-27200).
fn mount_flight(r: &mut PlayerRecord, num44: f32, num45: f32) {
    if r.velocity_y > 0.0 {
        r.velocity_y -= num44 * 5.0;
    } else if r.velocity_y > -num45 * 1.5 {
        r.velocity_y -= num44;
    }
    if r.velocity_y < -num45 * 1.5 {
        r.velocity_y = -num45 * 1.5;
    }
}

/// The wing frames of the glide when the wings are not 4 (27392-27536). Returns the wing 26 / 37 dust presentation.
fn glide_wing_frames(r: &mut PlayerRecord) -> Option<i32> {
    let wings = r.wings;
    if wings == 22 || wings == 28 {
        return None;
    }
    if wings == 30 {
        r.wing_frame_counter += 1;
        let n = 5;
        if r.wing_frame_counter >= n * 3 {
            r.wing_frame_counter = 0;
        }
        r.wing_frame = 1 + r.wing_frame_counter / n;
    } else if wings == 34 {
        r.wing_frame_counter += 1;
        let n = 7;
        if r.wing_frame_counter >= n * 6 {
            r.wing_frame_counter = 0;
        }
        r.wing_frame = r.wing_frame_counter / n;
    } else if wings != 51 && wings != 47 {
        if wings == 48 {
            r.wing_frame = 3;
        } else if wings != 45 {
            if wings == 40 {
                r.wing_frame = 0;
            } else if wings == 44 {
                r.wing_frame = 2;
            } else if wings == 39 {
                r.wing_frame_counter += 1;
                let n = 12;
                if r.wing_frame_counter >= n * 6 {
                    r.wing_frame_counter = 0;
                }
                r.wing_frame = r.wing_frame_counter / n;
            } else if wings == 26 {
                r.wing_frame = 2;
                return Some(D_PRES_WING26_DUST);
            } else if wings == 37 {
                r.wing_frame = 2;
                return Some(D_PRES_WING37_DUST);
            } else if wings != 24 {
                if wings == 43 {
                    r.wing_frame = 1;
                } else if wings != 49 && wings != 50 {
                    r.wing_frame = if wings == 12 { 3 } else { 2 };
                }
            }
        }
    }
    None
}

/// The max fall speed clamp that closes the `CCed`-else branch (27560-27595).
fn max_fall_clamp(r: &mut PlayerRecord, f: &PlayerFacts) {
    if f.mount_active() && f.mount_type == 5 {
        return;
    }
    let mfs = r.max_fall_speed;
    let slow = r.slow_fall != 0;
    if r.grav_dir == 1.0 {
        if r.velocity_y > mfs {
            r.velocity_y = mfs;
        }
        if slow && r.velocity_y > mfs / 3.0 && !hover_down(r) {
            r.velocity_y = mfs / 3.0;
        }
        if slow && r.velocity_y > mfs / 5.0 && hover_up(r) {
            r.velocity_y = mfs / 10.0;
        }
    } else {
        if r.velocity_y < -mfs {
            r.velocity_y = -mfs;
        }
        if slow && r.velocity_y < -mfs / 3.0 && !hover_down(r) {
            r.velocity_y = -mfs / 3.0;
        }
        if slow && r.velocity_y < -mfs / 5.0 && hover_up(r) {
            r.velocity_y = -mfs / 10.0;
        }
    }
}

/// Hover-wing slowdown (27604-27624).
fn hover_wing_slowdown(r: &mut PlayerRecord) {
    let can_use_wing_abilities = r.merman == 0 && r.is_performing_jump_down_dash == 0;
    let wl = r.wings_logic;
    let held = hover_down(r) && r.control_jump != 0 && r.wing_time > 0.0;
    if matches!(wl, 22 | 28 | 30 | 31 | 33 | 35 | 37 | 45) && held && can_use_wing_abilities {
        let num71 = if wl == 45 { 0.8 } else { 0.9 };
        r.velocity_y *= num71;
        if r.velocity_y > -2.0 && r.velocity_y < 1.0 {
            r.velocity_y = 1E-05;
        }
    }
    if wl == 37 && hover_down(r) && r.control_jump != 0 && r.wing_time > 0.0 && can_use_wing_abilities {
        r.velocity_y *= 0.92;
        if r.velocity_y > -2.0 && r.velocity_y < 1.0 {
            r.velocity_y = 1E-05;
        }
    }
}

/// The left/right release flags and double-tap timers (27826-27857).
fn control_timers(r: &mut PlayerRecord) {
    if r.control_right != 0 {
        r.release_right = 0;
    } else {
        r.release_right = 1;
        r.right_timer = 7;
    }
    if r.control_left != 0 {
        r.release_left = 0;
    } else {
        r.release_left = 1;
        r.left_timer = 7;
    }
    r.release_down = (r.control_down == 0) as u8;
    if r.right_timer > 0 {
        r.right_timer -= 1;
    } else if r.control_right != 0 {
        r.right_timer = 7;
    }
    if r.left_timer > 0 {
        r.left_timer -= 1;
    } else if r.control_left != 0 {
        r.left_timer = 7;
    }
}

fn call1(id: i32, a1: i32) -> PlayerCommand {
    let mut c = call(id);
    c.ints[1] = a1;
    c
}

fn service2(id: i32, a1: i32, a2: i32) -> PlayerCommand {
    let mut c = service(id);
    c.ints[1] = a1;
    c.ints[2] = a2;
    c
}

fn ram_rect(state: &PlayerState) -> [i32; 4] {
    let s = state.scratch;
    [s[S_RECT], s[S_RECT + 1], s[S_RECT + 2], s[S_RECT + 3]]
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    // A state inside a nested entry (plan 72 10b-8, `nested.rs`) is not this unit's.
    if let Some(r) = super::nested::intercept(state, host, ctx, rng) {
        return r;
    }
    if let Some(h) = host {
        if h.status != 0 {
            return Err(PLAYER_ERR_BAD_HOST);
        }
    }
    let mut host = host;
    let i = { state.args.ints }[0];
    for _ in 0..512 {
        let h = host.take();
        let answer = || h.ok_or(PLAYER_ERR_BAD_STATE);
        let local = ctx.input.my_player == state.record.who_am_i;
        match state.phase {
            // ---------------------------------------------------------------------------------------------------
            // 27156: `else if (!flag19)`.
            D_MID_BRANCH => {
                let flag19 = { state.locals }[BODY_FLAG19] != 0;
                let flag20 = { state.locals }[BODY_FLAG20] != 0;
                let f = state.facts;
                let r = &mut state.record;
                state.phase = P_MAX_FALL;
                if flag19 {
                    continue;
                }
                if f.mount(PLAYER_MOUNT_CAN_HOVER) {
                    return yield_at(state, P_MAX_FALL, call(PLAYER_CALL_MOUNT_HOVER));
                } else if f.mount(PLAYER_MOUNT_CAN_FLY) && r.control_jump != 0 && r.jump == 0 {
                    // ABI 42: mount.Flight() runs natively on the packed mount (was CALL 162): true continues at
                    // P_HOVER_FLIGHT, false falls to a third of the gravity, as pristine's `else`.
                    let mut mount = state.statics.mount;
                    let flew = mount.flight();
                    state.statics.mount = mount;
                    state.facts.mount_fly_time = mount.fly_time;
                    if flew {
                        state.phase = P_HOVER_FLIGHT;
                    } else {
                        third_gravity(&mut state.record);
                    }
                    continue;
                } else if r.slow_fall != 0 && !hover_down(r) && !flag20 {
                    if hover_up(r) {
                        r.gravity = r.gravity / 10.0 * r.grav_dir;
                    } else {
                        r.gravity = r.gravity / 3.0 * r.grav_dir;
                    }
                    r.velocity_y += r.gravity;
                } else if r.wings_logic > 0 && r.control_jump != 0 && r.velocity_y > 0.0 && !flag20 {
                    r.fall_start = (r.position_y / 16.0) as i32;
                    state.phase = if r.velocity_y > 0.0 { P_WING_GLIDE } else { P_WING_GRAVITY };
                } else if r.cart_ramp_time <= 0 {
                    r.velocity_y += r.gravity * r.grav_dir;
                } else {
                    r.cart_ramp_time -= 1;
                }
            }
            // Reached only when mount.Flight() returned true (D_MID_BRANCH).
            P_HOVER_FLIGHT => {
                let f = state.facts;
                let r = &mut state.record;
                state.phase = P_MAX_FALL;
                {
                    if hover_down(r) {
                        r.velocity_y *= 0.9;
                        if r.velocity_y > -1.0 && (r.velocity_y as f64) < 0.5 {
                            r.velocity_y = 1E-05;
                        }
                    } else {
                        let num44 = 0.1f32;
                        let mut num45 = state.statics.jump_speed;
                        if f.mount_type == 50 {
                            num45 *= 0.5;
                        }
                        if f.mount_type == 56 || f.mount_type == 61 {
                            num45 /= 1.5;
                        }
                        if f.mount_type == 54 && r.wings_logic > 0 {
                            let wl = r.wings_logic;
                            state.scratch_f[SF_NUM44] = num44;
                            state.scratch_f[SF_NUM45] = num45;
                            return yield_at(state, P_FLIGHT_WING_STATS, call1(PLAYER_CALL_GET_WING_STATS, wl));
                        }
                        mount_flight(r, num44, num45);
                    }
                }
            }
            P_FLIGHT_WING_STATS => {
                let h = answer()?;
                let floats = { h.floats };
                let num45 = floats[0] / 1.5;
                let num44 = state.scratch_f[SF_NUM44] * floats[1];
                mount_flight(&mut state.record, num44, num45);
                state.phase = P_MAX_FALL;
            }
            // ---------------------------------------------------------------------------------------------------
            // 27234: the wing glide; velocity.Y > 0: dust and wing frames.
            P_WING_GLIDE => {
                state.phase = P_W34_ASK;
                if state.record.wings == 10 && draw(rng, 3)? == 0 {
                    return yield_at(state, P_W34_ASK, presentation(D_PRES_WING10_DUST));
                }
            }
            P_W34_ASK => {
                state.phase = P_W51;
                if state.record.wings == 34 {
                    return yield_at(state, P_W34, call1(PLAYER_CALL_SHOULD_DRAW_WINGS_ALWAYS_ANIMATED, 0));
                }
            }
            P_W34 => {
                let h = answer()?;
                state.phase = P_W51;
                if h.bool_value != 0 && draw(rng, 3)? == 0 {
                    return yield_at(state, P_W51, presentation(D_PRES_WING34_DUST));
                }
            }
            P_W51 => {
                state.phase = P_W9;
                if state.record.wings == 51 && draw(rng, 5)? == 0 {
                    return yield_at(state, P_W9, presentation(D_PRES_WING51_DUST));
                }
                // wings 40 / 44: `ShouldDrawWingsThatAreAlwaysAnimated()` with the result unused (a pure getter): skipped.
            }
            P_W9 => {
                state.phase = P_W29;
                if state.record.wings == 9 && draw(rng, 3)? == 0 {
                    return yield_at(state, P_W29, presentation(D_PRES_WING9_DUST));
                }
            }
            P_W29 => {
                state.phase = P_W6;
                if state.record.wings == 29 && draw(rng, 3)? == 0 {
                    return yield_at(state, P_W6, presentation(D_PRES_WING29_DUST));
                }
            }
            P_W6 => {
                state.phase = P_W4;
                if state.record.wings == 6 {
                    if draw(rng, 10)? == 0 {
                        return yield_at(state, P_W4, presentation(D_PRES_WING6_DUST));
                    }
                } else if state.record.wings == 5 && draw(rng, 6)? == 0 {
                    return yield_at(state, P_W4, presentation(D_PRES_WING5_DUST));
                }
            }
            P_W4 => {
                let r = &mut state.record;
                if r.wings == 4 {
                    state.phase = P_W4_DUST;
                    r.rocket_delay2 -= 1;
                    if r.rocket_delay2 <= 0 {
                        r.rocket_delay2 = 60;
                        return yield_at(state, P_W4_DUST, presentation(D_PRES_WING4_SOUND));
                    }
                } else {
                    state.phase = P_WING_GRAVITY;
                    if let Some(id) = glide_wing_frames(r) {
                        return yield_at(state, P_WING_GRAVITY, presentation(id));
                    }
                }
            }
            P_W4_DUST => {
                let r = &state.record;
                let half = (r.width / 2) as f32;
                let mut x3 = r.position_x + half + 16.0;
                if r.direction > 0 {
                    x3 = r.position_x + half - 26.0;
                }
                let mut num60 = r.position_y + r.height as f32 - 18.0;
                if draw(rng, 2)? == 1 {
                    x3 = r.position_x + half + 8.0;
                    if r.direction > 0 {
                        x3 = r.position_x + half - 20.0;
                    }
                    num60 += 6.0;
                }
                let mut c = presentation(D_PRES_WING4_DUST);
                c.floats[0] = x3;
                c.floats[1] = num60;
                return yield_at(state, P_W4_FRAME, c);
            }
            P_W4_FRAME => {
                let r = &mut state.record;
                r.wing_frame_counter += 1;
                if r.wing_frame_counter > 4 {
                    r.wing_frame += 1;
                    r.wing_frame_counter = 0;
                    if r.wing_frame >= 3 {
                        r.wing_frame = 0;
                    }
                }
                state.phase = P_WING_GRAVITY;
            }
            P_WING_GRAVITY => {
                third_gravity(&mut state.record);
                state.phase = P_MAX_FALL;
            }
            P_MAX_FALL => {
                max_fall_clamp(&mut state.record, &state.facts);
                state.phase = D_AFTER_BRANCH;
            }
            // ---------------------------------------------------------------------------------------------------
            // 27600: after the pulley / grappling / else statement.
            D_AFTER_BRANCH => {
                let f = state.facts;
                let r = &mut state.record;
                if f.mount_active() && !f.mount(PLAYER_MOUNT_CAN_USE_WINGS) {
                    r.wing_frame = 0;
                }
                hover_wing_slowdown(r);
                state.phase = P_LOOK;
                if r.dead == 0 {
                    return yield_at(state, P_LOOK, call1(PLAYER_CALL_GRAB_ITEMS, i));
                }
            }
            P_LOOK => return yield_at(state, P_TONGUE, call(PLAYER_CALL_LOOK_FOR_TILE_INTERACTIONS)),
            P_TONGUE => {
                if state.record.tongued != 0 {
                    return yield_at(state, P_TONGUE_WOF, call1(PLAYER_CALL_STOP_VANITY_ACTIONS, 1));
                }
                state.phase = P_LOCAL;
            }
            P_TONGUE_WOF => return yield_at(state, P_TONGUE_PULL, service(D_SERVICE_WOF_NPC_INDEX)),
            P_TONGUE_PULL => {
                let wof = answer()?.int_value;
                let expert = ctx.input.has(PLAYER_WORLD_EXPERT);
                let r = &mut state.record;
                let mut flag22 = false;
                match ctx.npc(wof).filter(|n| wof >= 0 && n.active != 0 && n.npc_type == 113) {
                    Some(npc) => {
                        let (ncx, ncy) = npc.center();
                        let num72 = ncx + (npc.direction * 200) as f32;
                        let y5 = ncy;
                        let (cx, cy) = r.center();
                        let mut num73 = num72 - cx;
                        let mut num74 = y5 - cy;
                        let num75 = ((num73 * num73 + num74 * num74) as f64).sqrt() as f32;
                        let mut num76 = 11.0f32;
                        if expert {
                            let value = 22.0f32;
                            let amount = cs_min_f32(1.0, length(npc.velocity_x, npc.velocity_y) / 5.0);
                            num76 = num76 + (value - num76) * amount;
                        }
                        let num77 = if num75 > num76 {
                            num76 / num75
                        } else {
                            flag22 = true;
                            1.0
                        };
                        num73 *= num77;
                        num74 *= num77;
                        r.velocity_x = num73;
                        r.velocity_y = num74;
                    }
                    None => flag22 = true,
                }
                if flag22 && local {
                    state.scratch[S_INDEX] = 0;
                    state.phase = P_TONGUE_DEL_BUFF;
                } else {
                    state.phase = P_LOCAL;
                }
            }
            P_TONGUE_DEL_BUFF => {
                let start = state.scratch[S_INDEX];
                state.phase = P_LOCAL;
                for k in start.max(0)..PLAYER_BUFF_SLOTS as i32 {
                    if state.record.buff_type_at(k) == 38 {
                        state.scratch[S_INDEX] = k + 1;
                        return yield_at(state, P_TONGUE_DEL_BUFF, call1(PLAYER_CALL_DEL_BUFF, k));
                    }
                }
            }
            // ---------------------------------------------------------------------------------------------------
            // 27681: `if (Main.myPlayer == whoAmI)`.
            P_LOCAL => {
                if local {
                    return yield_at(state, P_HOOK, call(PLAYER_CALL_WOF_TONGUE));
                }
                state.phase = P_TIMERS;
            }
            P_HOOK => {
                let r = &mut state.record;
                state.phase = P_LOCAL_UI;
                if r.control_hook != 0 {
                    if r.release_hook != 0 {
                        return yield_at(state, P_HOOK_DONE, call(PLAYER_CALL_QUICK_GRAPPLE));
                    }
                    r.release_hook = 0;
                } else {
                    r.release_hook = 1;
                }
            }
            P_HOOK_DONE => {
                state.record.release_hook = 0;
                state.phase = P_LOCAL_UI;
            }
            P_LOCAL_UI => return yield_at(state, P_CART, service(D_SERVICE_LOCAL_UI)),
            P_CART => {
                let f = state.facts;
                let r = &state.record;
                state.phase = P_NPC_COLLISION;
                if f.mount_active() && f.mount(PLAYER_MOUNT_CART) && length(r.velocity_x, r.velocity_y) > 4.0 {
                    let mut rect = [r.position_x as i32, r.position_y as i32, r.width, r.height];
                    if r.velocity_x < -1.0 {
                        rect[0] -= 15;
                    }
                    if r.velocity_x > 1.0 {
                        rect[2] += 15;
                    }
                    if r.velocity_x < -10.0 {
                        rect[0] -= 10;
                    }
                    if r.velocity_x > 10.0 {
                        rect[2] += 10;
                    }
                    if r.velocity_y < -1.0 {
                        rect[1] -= 10;
                    }
                    if r.velocity_y > 1.0 {
                        rect[3] += 10;
                    }
                    for (k, v) in rect.into_iter().enumerate() {
                        state.scratch[S_RECT + k] = v;
                    }
                    state.scratch[S_INDEX] = 0;
                    state.phase = P_RAM_LOOP;
                }
            }
            P_RAM_LOOP => {
                // Pristine tests active, dontTakeDamage, friendly, immune[i], CanNPCBeHit.., Intersects: all side-effect
                // free, so the table checks run first and the host is asked only for NPCs the rectangle touches.
                let rect = ram_rect(state);
                state.phase = P_NPC_COLLISION;
                for n in state.scratch[S_INDEX].max(0)..NPC_SLOTS as i32 {
                    let Some(npc) = ctx.npc(n) else { break };
                    let hitbox = [npc.position_x as i32, npc.position_y as i32, npc.width, npc.height];
                    if npc.active != 0 && npc.dont_take_damage == 0 && npc.friendly == 0 && intersects(rect, hitbox) {
                        state.scratch[S_INDEX] = n;
                        return yield_at(state, P_RAM_INFO, service2(D_SERVICE_RAM_NPC_INFO, n, i));
                    }
                }
            }
            P_RAM_INFO => {
                let h = answer()?;
                let n = state.scratch[S_INDEX];
                state.scratch_f[SF_KB_RESIST] = h.float_value;
                if h.int_value == 0 {
                    return yield_at(state, P_RAM_CAN_HIT, call1(PLAYER_CALL_CAN_NPC_BE_HIT, n));
                }
                state.phase = P_RAM_NEXT;
            }
            P_RAM_CAN_HIT => {
                let h = answer()?;
                if h.bool_value == 0 {
                    state.phase = P_RAM_NEXT;
                    continue;
                }
                let n = state.scratch[S_INDEX];
                let r = &state.record;
                let mut num80 = r.melee_crit as f32;
                if num80 < r.ranged_crit as f32 {
                    num80 = r.ranged_crit as f32;
                }
                if num80 < r.magic_crit as f32 {
                    num80 = r.magic_crit as f32;
                }
                let crit = rng.next_range(1, 101).map_err(|_| PLAYER_ERR_RNG)? as f32 <= num80;
                let npc = ctx.npc(n).ok_or(PLAYER_ERR_TABLE)?;
                let hit = intersect(ram_rect(state), [npc.position_x as i32, npc.position_y as i32, npc.width, npc.height]);
                let mut c = call(PLAYER_CALL_TRY_CONSUMING_TIMER_CRIT);
                for (k, v) in hit.into_iter().enumerate() {
                    c.ints[1 + k] = v;
                }
                c.ints[5] = crit as i32;
                return yield_at(state, P_RAM_CRIT, c);
            }
            P_RAM_CRIT => {
                let h = answer()?;
                state.scratch[S_CRIT] = (h.bool_value != 0) as i32;
                let r = &state.record;
                let current_speed = length(r.velocity_x, r.velocity_y) / r.max_run_speed;
                // ABI 42 unit 48: GetMinecartDamage natively (was CALL 133); its DamageVar draws Main.rand here.
                let super_cart = r.unlocked_super_cart != 0 && r.enabled_super_cart != 0;
                let (damage, mut knockback) = super::mount::minecart_damage(
                    state.statics.mount.type_,
                    super_cart,
                    r.luck,
                    ctx.input.has(PLAYER_WORLD_HARD_MODE),
                    ctx.input.has(PLAYER_WORLD_EXPERT),
                    current_speed,
                    rng,
                )?;
                let num81 = if state.record.velocity_x < 0.0 { -1 } else { 1 };
                let kbr = state.scratch_f[SF_KB_RESIST];
                if kbr < 1.0 && kbr > 0.0 {
                    knockback /= kbr;
                }
                state.phase = P_RAM_APPLIED;
                if local {
                    let mut c = call(PLAYER_CALL_APPLY_DAMAGE_TO_NPC);
                    c.ints[1] = state.scratch[S_INDEX];
                    c.ints[2] = damage;
                    c.ints[3] = num81;
                    c.ints[4] = state.scratch[S_CRIT];
                    c.ints[5] = 2343;
                    c.floats[0] = knockback;
                    return yield_at(state, P_RAM_APPLIED, c);
                }
            }
            P_RAM_APPLIED => return yield_at(state, P_RAM_NEXT, service2(D_SERVICE_RAM_NPC_HIT, state.scratch[S_INDEX], i)),
            P_RAM_NEXT => {
                state.scratch[S_INDEX] += 1;
                state.phase = P_RAM_LOOP;
            }
            P_NPC_COLLISION => return yield_at(state, P_HURT_TILE, call(PLAYER_CALL_UPDATE_NPC_COLLISION)),
            P_HURT_TILE => {
                if state.record.shimmering == 0 {
                    return yield_at(state, P_HURT_TILE_ANSWER, call(PLAYER_CALL_GET_HURT_TILE));
                }
                state.phase = P_SHIMMER_UNSTUCK;
            }
            P_HURT_TILE_ANSWER => {
                let ints = { answer()?.ints };
                state.phase = P_SHIMMER_UNSTUCK;
                if ints[0] >= 0 {
                    let mut c = call(PLAYER_CALL_APPLY_TOUCH_DAMAGE);
                    c.ints[1] = ints[0];
                    c.ints[2] = ints[1];
                    c.ints[3] = ints[2];
                    return yield_at(state, P_SHIMMER_UNSTUCK, c);
                }
            }
            P_SHIMMER_UNSTUCK => return yield_at(state, P_TIMERS, call(PLAYER_CALL_TRY_TO_SHIMMER_UNSTUCK)),
            // ---------------------------------------------------------------------------------------------------
            // 27826: control timers, then the movement CALLs.
            P_TIMERS => {
                control_timers(&mut state.record);
                return super::nested::begin(state, ctx, rng, PLAYER_ENTRY_GRAPPLE_MOVEMENT, [0; 8], P_STICKY, call(PLAYER_CALL_GRAPPLE_MOVEMENT));
            }
            P_STICKY => return super::nested::begin(state, ctx, rng, PLAYER_ENTRY_STICKY_MOVEMENT, [0; 8], P_DROWNING, call(PLAYER_CALL_STICKY_MOVEMENT)),
            P_DROWNING => return yield_at(state, P_TAIL, call(PLAYER_CALL_CHECK_DROWNING)),
            P_TAIL => {
                let r = &mut state.record;
                if r.grav_dir == -1.0 {
                    r.water_walk = 0;
                    r.water_walk2 = 0;
                }
                return body::segment_next(state, SEGMENT_E);
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx_run(state: &mut PlayerState, host: Option<&PlayerHostResult>, input: &PlayerWorldInput) -> Result<PlayerCommand, i32> {
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let ctx = PlayerContext { input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut rng = UnifiedRandom::new(1);
        advance(state, host, &ctx, &mut rng)
    }

    fn base_state(phase: u16) -> Box<PlayerState> {
        let mut s = Box::new(PlayerState::default());
        s.phase = phase;
        s.input.my_player = 255; // the server: a remote player
        s.record.who_am_i = 0;
        s.record.grav_dir = 1.0;
        s.record.gravity = 0.4;
        s.record.max_fall_speed = 10.0;
        s.record.width = 20;
        s.record.height = 42;
        s
    }

    /// Run the segment to its hand-over, answering every command with a default (ok, false, 0) host result.
    fn run_to_end(state: &mut PlayerState, input: &PlayerWorldInput) -> Vec<(u16, i32)> {
        let mut seen = Vec::new();
        let mut host: Option<PlayerHostResult> = None;
        for _ in 0..64 {
            let c = ctx_run(state, host.as_ref(), input).expect("segment step");
            if c.kind == body::SEGMENT_NEXT {
                return seen;
            }
            seen.push((c.kind, { c.ints }[0]));
            host = Some(PlayerHostResult { record: state.record, record_changed: 1, ..PlayerHostResult::default() });
        }
        panic!("segment D did not hand over");
    }

    #[test]
    fn falling_player_gets_gravity_clamp_and_the_tail_calls() {
        let mut s = base_state(D_MID_BRANCH);
        s.record.velocity_y = 9.9;
        s.record.dead = 0;
        let input = s.input;
        let seen = run_to_end(&mut s, &input);
        assert_eq!({ s.record.velocity_y }, 10.0, "gravity then the max fall clamp");
        assert_eq!({ s.phase }, SEGMENT_E);
        let calls: Vec<i32> = seen.iter().map(|&(_, id)| id).collect();
        assert_eq!(calls, vec![PLAYER_CALL_GRAB_ITEMS, PLAYER_CALL_LOOK_FOR_TILE_INTERACTIONS, PLAYER_CALL_GRAPPLE_MOVEMENT, PLAYER_CALL_STICKY_MOVEMENT, PLAYER_CALL_CHECK_DROWNING]);
        assert_eq!(({ s.record.release_right }, { s.record.right_timer }, { s.record.release_down }), (1, 6, 1));
    }

    #[test]
    fn flag19_skips_the_else_if_but_keeps_the_clamp() {
        let mut s = base_state(D_MID_BRANCH);
        s.locals[BODY_FLAG19] = 1;
        s.record.velocity_y = 12.0;
        let input = s.input;
        run_to_end(&mut s, &input);
        assert_eq!({ s.record.velocity_y }, 10.0);
    }

    #[test]
    fn slow_fall_divides_gravity_and_cart_ramp_counts_down() {
        let mut s = base_state(D_MID_BRANCH);
        s.record.slow_fall = 1;
        let input = s.input;
        run_to_end(&mut s, &input);
        assert_eq!({ s.record.gravity }, 0.4f32 / 3.0 * 1.0);
        let mut s = base_state(D_MID_BRANCH);
        s.record.cart_ramp_time = 3;
        run_to_end(&mut s, &input);
        assert_eq!(({ s.record.cart_ramp_time }, { s.record.velocity_y }), (2, 0.0));
    }

    #[test]
    fn wing_glide_frames_and_third_gravity() {
        let mut s = base_state(D_MID_BRANCH);
        s.record.wings_logic = 30;
        s.record.wings = 30;
        s.record.control_jump = 1;
        s.record.velocity_y = 1.0;
        s.record.position_y = 320.0;
        let input = s.input;
        run_to_end(&mut s, &input);
        assert_eq!(({ s.record.wing_frame }, { s.record.wing_frame_counter }, { s.record.fall_start }), (1, 1, 20));
        assert_eq!({ s.record.velocity_y }, 1.0 + 0.4f32 / 3.0);
    }

    #[test]
    fn mount_flight_with_the_wing_stats_call() {
        let mut s = base_state(D_MID_BRANCH);
        s.facts.mount_flags = PLAYER_MOUNT_ACTIVE | PLAYER_MOUNT_CAN_FLY;
        s.facts.mount_type = 54;
        s.record.wings_logic = 3;
        s.record.control_jump = 1;
        s.record.velocity_y = -1.0;
        let input = s.input;
        // ABI 42: Flight() is native: with fly time left it counts down and goes on to the wing stats CALL.
        s.statics.mount.fly_time = 5;
        let c = ctx_run(&mut s, None, &input).unwrap();
        assert_eq!(({ c.ints }[0], { c.ints }[1]), (PLAYER_CALL_GET_WING_STATS, 3));
        assert_eq!({ s.statics.mount.fly_time }, 4);
        let mut h = PlayerHostResult { record: s.record, record_changed: 1, ..PlayerHostResult::default() };
        h.floats[0] = 6.0;
        h.floats[1] = 2.0;
        let c = ctx_run(&mut s, Some(&h), &input).unwrap();
        assert_eq!({ c.ints }[0], PLAYER_CALL_GRAB_ITEMS);
        // velocity.Y = -1 > -(6 / 1.5) * 1.5 = -6: minus num44 = 0.1 * 2.
        assert_eq!({ s.record.velocity_y }, -1.0 - 0.2);
    }

    #[test]
    fn wing4_glide_sounds_dusts_and_animates() {
        let mut s = base_state(D_MID_BRANCH);
        s.record.wings_logic = 4;
        s.record.wings = 4;
        s.record.control_jump = 1;
        s.record.velocity_y = 1.0;
        s.record.rocket_delay2 = 1;
        s.record.wing_frame_counter = 4;
        let input = s.input;
        let seen = run_to_end(&mut s, &input);
        assert_eq!(seen[0], (PLAYER_CMD_PRESENTATION, D_PRES_WING4_SOUND));
        assert_eq!(seen[1], (PLAYER_CMD_PRESENTATION, D_PRES_WING4_DUST));
        assert_eq!(({ s.record.rocket_delay2 }, { s.record.wing_frame }, { s.record.wing_frame_counter }), (60, 1, 0));
    }

    #[test]
    fn local_player_runs_the_local_block() {
        let mut s = base_state(D_AFTER_BRANCH);
        s.input.my_player = 0;
        s.record.control_hook = 1;
        s.record.release_hook = 1;
        s.record.dead = 1;
        let input = s.input;
        let seen = run_to_end(&mut s, &input);
        let ids: Vec<i32> = seen.iter().map(|&(_, id)| id).collect();
        assert_eq!(
            ids,
            vec![
                PLAYER_CALL_LOOK_FOR_TILE_INTERACTIONS,
                PLAYER_CALL_WOF_TONGUE,
                PLAYER_CALL_QUICK_GRAPPLE,
                D_SERVICE_LOCAL_UI,
                PLAYER_CALL_UPDATE_NPC_COLLISION,
                PLAYER_CALL_GET_HURT_TILE,
                PLAYER_CALL_APPLY_TOUCH_DAMAGE, // the default answer is hurt tile type 0
                PLAYER_CALL_TRY_TO_SHIMMER_UNSTUCK,
                PLAYER_CALL_GRAPPLE_MOVEMENT,
                PLAYER_CALL_STICKY_MOVEMENT,
                PLAYER_CALL_CHECK_DROWNING,
            ]
        );
        assert_eq!({ s.record.release_hook }, 0);
    }

    #[test]
    fn tongue_without_wall_of_flesh_deletes_the_tongue_buff() {
        let mut s = base_state(D_AFTER_BRANCH);
        s.input.my_player = 0;
        s.record.tongued = 1;
        s.record.dead = 1;
        let mut buffs = [0i32; 44];
        buffs[2] = 38;
        s.record.buff_type = buffs;
        let input = s.input;
        let mut host: Option<PlayerHostResult> = None;
        let mut ids = Vec::new();
        for _ in 0..8 {
            let c = ctx_run(&mut s, host.as_ref(), &input).unwrap();
            ids.push({ c.ints }[0]);
            let mut h = PlayerHostResult { record: s.record, record_changed: 1, ..PlayerHostResult::default() };
            if { c.ints }[0] == D_SERVICE_WOF_NPC_INDEX {
                h.int_value = -1;
            }
            if { c.ints }[0] == PLAYER_CALL_DEL_BUFF {
                assert_eq!({ c.ints }[1], 2);
                h.record.buff_type = [0; 44];
            }
            host = Some(h);
        }
        assert_eq!(&ids[..5], &[PLAYER_CALL_LOOK_FOR_TILE_INTERACTIONS, PLAYER_CALL_STOP_VANITY_ACTIONS, D_SERVICE_WOF_NPC_INDEX, PLAYER_CALL_DEL_BUFF, PLAYER_CALL_WOF_TONGUE]);
    }

    #[test]
    fn rectangle_helpers_match_xna() {
        assert!(intersects([0, 0, 10, 10], [9, 9, 5, 5]));
        assert!(!intersects([0, 0, 10, 10], [10, 0, 5, 5]));
        assert_eq!(intersect([0, 0, 10, 10], [5, 6, 10, 10]), [5, 6, 5, 4]);
        assert_eq!(intersect([0, 0, 10, 10], [20, 0, 1, 1]), [0, 0, 0, 0]);
    }

    #[test]
    fn unknown_phase_and_failed_host_are_errors() {
        let mut s = base_state(3999);
        let input = s.input;
        assert_eq!(ctx_run(&mut s, None, &input), Err(PLAYER_ERR_BAD_STATE));
        let mut s = base_state(P_LOOK);
        let h = PlayerHostResult { status: 1, ..PlayerHostResult::default() };
        assert_eq!(ctx_run(&mut s, Some(&h), &input), Err(PLAYER_ERR_BAD_HOST));
    }
}
