//! Plan 72 10b-8 part 1 (unit 58, entry 928): `Player.WingFrame(bool wingFlap)` ported, pristine Player.cs 29722-30826.
//!
//! The frame logic (`wingFrame`, `wingFrameCounter`, `rocketDelay2`) is native. Every dust, sound and light block of the
//! method is one presentation of this unit (ids below), queued in pristine order and played after the logic (see
//! `pres_queue.rs`): the blocks read the position, velocity, direction, `gravDir`, `cWings` and the player's colours, none of
//! which `WingFrame` changes, and the two helpers that read `wingFrame` (`ChickenBonesWingDust` and its two copies) are the
//! last statement of their branch. Every `Main.rand` draw of the method (wings 29, 30, 33, 45) sits inside a presentation
//! block, so this unit draws nothing itself and the draws keep their order against `Dust.NewDust`'s.
//!
//! Wings 47, 49 and 50 call `GetWingsFunctionalityForVisuals(wingsLogic, ..)`, whose `canHoverBoostHorizontally` needs
//! `GetWingStats(wingsLogic).DownHoverSpeedOverride`: one CALL [`PLAYER_CALL_GET_WING_STATS`] (floats[3]).
//!
//! Args: ints[0] = `wingFlap`.
//!
//! Presentation ids (the C# side is `PlayerUnit58Frame.cs`): [`WF_SOUND`] i1 = the `SoundID.Item` number (13, 24), position of
//! the player; [`WF_ROCKET_DUST`] i1 = `flag`, i2 = the dust count; [`WF_30_DUST`], [`WF_33_DUST`], [`WF_38_DUST`], [`WF_29_DUST`],
//! [`WF_45_DUST`] i1 = `flag`; [`WF_39_DUST`] i1 = the dust count; [`WF_CHICKEN_DUST`], [`WF_HEROIC_DUST`], [`WF_KAZZY_DUST`]
//! i1 = `flag`, i2 = `justSwitched`.

use super::pres_queue::*;
use super::u11_liquid::should_float_in_water;
use super::*;

pub const WF_SOUND: i32 = player_unit_id(PLAYER_UNIT_FRAME, 0);
pub const WF_ROCKET_DUST: i32 = player_unit_id(PLAYER_UNIT_FRAME, 1);
pub const WF_30_DUST: i32 = player_unit_id(PLAYER_UNIT_FRAME, 2);
pub const WF_CHICKEN_DUST: i32 = player_unit_id(PLAYER_UNIT_FRAME, 3);
pub const WF_HEROIC_DUST: i32 = player_unit_id(PLAYER_UNIT_FRAME, 4);
pub const WF_KAZZY_DUST: i32 = player_unit_id(PLAYER_UNIT_FRAME, 5);
pub const WF_45_DUST: i32 = player_unit_id(PLAYER_UNIT_FRAME, 6);
pub const WF_39_DUST: i32 = player_unit_id(PLAYER_UNIT_FRAME, 7);
pub const WF_33_DUST: i32 = player_unit_id(PLAYER_UNIT_FRAME, 8);
pub const WF_38_DUST: i32 = player_unit_id(PLAYER_UNIT_FRAME, 9);
pub const WF_29_DUST: i32 = player_unit_id(PLAYER_UNIT_FRAME, 10);

/// One block of the method, in pristine order: `(id, a, b)`.
pub type Block = (i32, i32, i32);

/// Phase after the `GetWingStats` CALL.
const P_STATS: u16 = 1;

fn hover_up(r: &PlayerRecord) -> bool {
    r.control_up != 0 || r.try_keeping_hovering_up != 0
}

fn hover_down(r: &PlayerRecord) -> bool {
    r.control_down != 0 || r.try_keeping_hovering_down != 0
}

/// `ShouldDrawWingsThatAreAlwaysAnimated()` (pristine 31036), `ignoreMounts` false.
pub fn always_animated(r: &PlayerRecord, f: &PlayerFacts) -> bool {
    r.velocity_y != 0.0 && r.grappling_at(0) <= -1 && (r.wet == 0 || !should_float_in_water(r, f)) && f.mount(PLAYER_MOUNT_CAN_USE_WINGS)
}

/// `canHover` and `canBoost` of `GetWingsFunctionalityForVisuals` (pristine 29715); `canHoverBoostHorizontally` comes from
/// `GetWingStats` and is passed in.
fn can_hover(w: i32) -> bool {
    matches!(w, 22 | 30 | 31 | 28 | 33 | 35 | 44 | 45)
}

fn can_boost(w: i32) -> bool {
    matches!(w, 44 | 45)
}

/// True for the wings whose branch needs `canHoverBoostHorizontally`.
pub fn needs_wing_stats(wings: i32) -> bool {
    matches!(wings, 47 | 49 | 50)
}

/// Frame counter ladder shared by wings 22, 12 and 24: sets `wingFrame` from `wingFrameCounter` against `n` and returns true
/// when the method returns. `steps` are the frames for `< n`, `< 2n`, `< 3n`, `< 4n - 1`; at the end `last` is set and the
/// counter resets.
fn ladder(r: &mut PlayerRecord, n: i32, steps: [i32; 4], last: i32) {
    let c = r.wing_frame_counter;
    if c < n {
        r.wing_frame = steps[0];
    } else if c < n * 2 {
        r.wing_frame = steps[1];
    } else if c < n * 3 {
        r.wing_frame = steps[2];
    } else if c < n * 4 - 1 {
        r.wing_frame = steps[3];
    } else {
        r.wing_frame = last;
        r.wing_frame_counter = 0;
    }
}

/// The three-step ladder of wing 22's idle and hover frames (`< n`, `< 2n`, `< 3n - 1`).
fn ladder3(r: &mut PlayerRecord, n: i32, a: i32, b: i32, last: i32) {
    let c = r.wing_frame_counter;
    if c < n {
        r.wing_frame = a;
    } else if c < n * 2 {
        r.wing_frame = b;
    } else if c < n * 3 - 1 {
        r.wing_frame = a;
    } else {
        r.wing_frame = last;
        r.wing_frame_counter = 0;
    }
}

/// The frame logic of wings 47, 49 and 50 (pristine 30262-30518): returns `justSwitched`.
fn chicken_like(r: &mut PlayerRecord, wing_flap: bool, hbh: bool, wings: i32) -> bool {
    let wl = r.wings_logic;
    let (can_hover, can_boost) = (can_hover(wl), can_boost(wl));
    let kazzy = wings == 50;
    let mut flag3 = false;
    let mut flag4 = true;
    let mut num = 0;
    if wing_flap {
        if r.velocity_y * r.grav_dir > 0.0 {
            num = 2;
        } else if can_boost && hover_up(r) {
            num = 3;
        } else if !can_hover || !hover_down(r) {
            num = 4;
        } else {
            num = if !hbh || (r.control_left == 0 && r.control_right == 0) { 6 } else { 4 };
        }
    } else if r.velocity_y != 0.0 {
        num = if kazzy { 5 } else { 6 };
        if r.velocity_y * r.grav_dir > 0.0 {
            flag3 = r.control_jump != 0 && r.is_performing_jump_down_dash == 0;
            if flag3 {
                num = 3;
                if r.wing_frame == 1 {
                    flag4 = false;
                }
            } else if r.wing_frame == 2 {
                flag4 = false;
            }
        }
    } else {
        flag4 = false;
        r.wing_frame = 0;
    }
    let mut just_switched = false;
    if flag4 {
        if r.wing_frame == 0 {
            r.wing_frame = 2;
        }
        r.wing_frame_counter += 1;
        if r.wing_frame_counter >= num {
            just_switched = true;
            r.wing_frame_counter = 0;
            if kazzy {
                if r.wing_frame == 1 {
                    r.wing_frame = 3;
                } else if r.wing_frame == 2 && flag3 {
                    r.wing_frame = 1;
                } else {
                    r.wing_frame += 1;
                    if r.wing_frame > 9 {
                        r.wing_frame = 2;
                    }
                }
            } else if r.wing_frame == 1 {
                r.wing_frame = 10;
            } else if r.wing_frame == 3 && flag3 {
                r.wing_frame = 1;
            } else {
                r.wing_frame += 1;
                if r.wing_frame > 10 {
                    r.wing_frame = 2;
                }
            }
        }
    } else {
        r.wing_frame_counter = 0;
    }
    just_switched
}

/// `WingFrame(bool wingFlap)` (pristine 29722): the frame logic. `hbh` is `canHoverBoostHorizontally` (only read for wings 47,
/// 49, 50). Returns the blocks to play, in pristine order.
pub fn wing_frame(r: &mut PlayerRecord, f: &PlayerFacts, wing_flap: bool, hbh: bool) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let wings = r.wings;
    let flag = (r.wings_logic != wings) as i32;
    let jump = r.jump;
    if wings == 4 {
        if wing_flap || jump > 0 {
            r.rocket_delay2 -= 1;
            if r.rocket_delay2 <= 0 {
                out.push((WF_SOUND, 13, 0));
                r.rocket_delay2 = 60;
            }
            let num = if hover_up(r) { 4 } else { 2 };
            out.push((WF_ROCKET_DUST, flag, num));
            r.wing_frame_counter += 1;
            if r.wing_frame_counter > 4 {
                r.wing_frame += 1;
                r.wing_frame_counter = 0;
                if r.wing_frame >= 3 {
                    r.wing_frame = 0;
                }
            }
        } else if r.control_jump == 0 || r.velocity_y == 0.0 {
            r.wing_frame = 3;
        }
        return out;
    }
    if wings == 28 && always_animated(r, f) {
        // Lighting.AddLight(Bottom, 0.3, 0.1, 0.4) when `!flag && velocity.Y != 0`: a light, queued as the 28 block.
        if flag == 0 && r.velocity_y != 0.0 {
            out.push((WF_LIGHT_28, 0, 0));
        }
        return out;
    }
    if wings == 22 {
        if r.control_jump == 0 {
            r.wing_frame = 0;
            r.wing_frame_counter = 0;
        } else if r.wing_time > 0.0 {
            if hover_down(r) {
                if r.velocity_x != 0.0 {
                    r.wing_frame_counter += 1;
                    ladder(r, 2, [1, 2, 3, 2], 2);
                } else {
                    r.wing_frame_counter += 1;
                    ladder3(r, 6, 4, 5, 4);
                }
            } else {
                r.wing_frame_counter += 1;
                ladder(r, 2, [4, 5, 6, 5], 5);
            }
        } else {
            r.wing_frame_counter += 1;
            ladder3(r, 6, 4, 5, 4);
        }
        return out;
    }
    if wings == 12 {
        if wing_flap || jump > 0 {
            r.wing_frame_counter += 1;
            ladder(r, 5, [1, 2, 3, 2], 2);
        } else if r.velocity_y != 0.0 {
            r.wing_frame = 2;
        } else {
            r.wing_frame = 0;
        }
        return out;
    }
    if wings == 24 {
        if wing_flap || jump > 0 {
            r.wing_frame_counter += 1;
            let n = 1;
            let c = r.wing_frame_counter;
            if c < n {
                r.wing_frame = 1;
            } else if c < n * 2 {
                r.wing_frame = 2;
            } else if c < n * 3 {
                r.wing_frame = 3;
            } else {
                r.wing_frame = 2;
                if c >= n * 4 - 1 {
                    r.wing_frame_counter = 0;
                }
            }
        } else if r.velocity_y != 0.0 {
            if r.control_jump != 0 {
                r.wing_frame_counter += 1;
                let n = 3;
                let c = r.wing_frame_counter;
                if c < n {
                    r.wing_frame = 1;
                } else if c < n * 2 {
                    r.wing_frame = 2;
                } else if c < n * 3 {
                    r.wing_frame = 3;
                } else {
                    r.wing_frame = 2;
                    if c >= n * 4 - 1 {
                        r.wing_frame_counter = 0;
                    }
                }
            } else if r.wing_time == 0.0 {
                r.wing_frame = 0;
            } else {
                r.wing_frame = 1;
            }
        } else {
            r.wing_frame = 0;
        }
        return out;
    }
    if wings == 30 {
        let mut flag2 = false;
        if wing_flap || jump > 0 {
            r.wing_frame_counter += 1;
            if r.wing_frame_counter >= 2 * 3 {
                r.wing_frame_counter = 0;
            }
            r.wing_frame = 1 + r.wing_frame_counter / 2;
            flag2 = true;
        } else if r.velocity_y != 0.0 {
            if r.control_jump != 0 {
                r.wing_frame_counter += 1;
                if r.wing_frame_counter >= 2 * 3 {
                    r.wing_frame_counter = 0;
                }
                r.wing_frame = 1 + r.wing_frame_counter / 2;
                flag2 = true;
            } else {
                r.wing_frame = 0;
            }
        } else {
            r.wing_frame = 0;
        }
        if flag2 {
            out.push((WF_30_DUST, flag, 0));
        }
        return out;
    }
    if wings == 34 && always_animated(r, f) {
        let (a, b, c) = (4, 9, 6);
        let n = if wing_flap || jump > 0 {
            a
        } else if r.velocity_y != 0.0 {
            if r.control_jump != 0 {
                b
            } else {
                c
            }
        } else {
            a
        };
        r.wing_frame_counter += 1;
        if r.wing_frame_counter >= n * 6 {
            r.wing_frame_counter = 0;
        }
        r.wing_frame = r.wing_frame_counter / n;
        return out;
    }
    if wings == 51 {
        let (num17, num18) = (2, 8);
        if wing_flap || jump > 0 {
            r.wing_frame_counter += 1;
            let n = 4;
            if r.wing_frame_counter >= n * num18 {
                r.wing_frame_counter = n * num17;
            }
            r.wing_frame = r.wing_frame_counter / n;
        } else if r.velocity_y != 0.0 {
            let n = if r.control_jump != 0 { 6 } else { 8 };
            r.wing_frame_counter += 1;
            if r.wing_frame_counter >= n * num18 {
                r.wing_frame_counter = n * num17;
            }
            r.wing_frame = r.wing_frame_counter / n;
        } else {
            r.wing_frame = 0;
            r.wing_frame_counter = 0;
        }
        return out;
    }
    if needs_wing_stats(wings) {
        let js = chicken_like(r, wing_flap, hbh, wings);
        let id = match wings {
            47 => WF_CHICKEN_DUST,
            49 => WF_HEROIC_DUST,
            _ => WF_KAZZY_DUST,
        };
        out.push((id, flag, js as i32));
        return out;
    }
    if wings == 45 && always_animated(r, f) {
        if r.wing_time > 0.0 {
            r.rocket_delay2 -= 1;
            if r.rocket_delay2 <= 0 {
                out.push((WF_SOUND, 24, 0));
                r.rocket_delay2 = 30;
            }
        }
        if r.velocity_y == 0.0 {
            r.wing_frame_counter = 0;
            r.wing_frame = 0;
        } else {
            r.wing_frame_counter += 1;
            let n = if r.wing_time == 0.0 { 5 } else { 3 };
            if r.wing_frame_counter >= n * 6 {
                r.wing_frame_counter = 0;
            }
            r.wing_frame = r.wing_frame_counter / n;
        }
        out.push((WF_45_DUST, 0, 0));
        return out;
    }
    if wings == 44 && always_animated(r, f) {
        let n = 5;
        if wing_flap || jump > 0 {
            r.wing_frame_counter += 1;
            if r.wing_frame_counter >= n * 6 {
                r.wing_frame_counter = 0;
            }
            r.wing_frame = 1 + r.wing_frame_counter / n;
        } else if r.velocity_y != 0.0 {
            if r.control_jump != 0 {
                r.wing_frame = 2;
            } else if should_float_in_water(r, f) && r.wet != 0 {
                r.wing_frame = 0;
            } else {
                r.wing_frame = 3;
            }
        } else {
            r.wing_frame_counter += 1;
            if r.wing_frame_counter >= n * 6 {
                r.wing_frame_counter = 0;
            }
            r.wing_frame = 1 + r.wing_frame_counter / n;
        }
        return out;
    }
    if wings == 39 && always_animated(r, f) {
        let n = if wing_flap || jump > 0 {
            4
        } else if r.velocity_y != 0.0 {
            if r.control_jump != 0 {
                9
            } else {
                6
            }
        } else {
            4
        };
        r.wing_frame_counter += 1;
        if r.wing_frame_counter >= n * 6 {
            r.wing_frame_counter = 0;
        }
        r.wing_frame = r.wing_frame_counter / n;
        let mut count = 1;
        if r.wing_frame == 3 {
            count = 5;
        }
        if r.velocity_y == 0.0 {
            count = 0;
        }
        out.push((WF_39_DUST, count, 0));
        return out;
    }
    if wings == 33 {
        let mut flag9 = false;
        if wing_flap || jump > 0 {
            flag9 = true;
        } else if r.velocity_y != 0.0 && r.control_jump != 0 {
            flag9 = true;
        }
        if flag9 {
            out.push((WF_33_DUST, flag, 0));
        }
        return out;
    }
    if wings == 38 {
        let mut flag10 = false;
        if wing_flap || jump > 0 {
            r.wing_frame_counter += 1;
            if r.wing_frame_counter >= 32 {
                r.wing_frame_counter = 0;
            }
            r.wing_frame = 1 + r.wing_frame_counter / 8;
            if r.wing_frame == 4 {
                r.wing_frame = 2;
            }
            flag10 = true;
        } else if r.velocity_y != 0.0 {
            if r.control_jump != 0 {
                r.wing_frame_counter += 1;
                if r.wing_frame_counter >= 32 {
                    r.wing_frame_counter = 0;
                }
                r.wing_frame = 1 + r.wing_frame_counter / 8;
                if r.wing_frame == 4 {
                    r.wing_frame = 2;
                }
                flag10 = true;
            } else {
                r.wing_frame = 0;
            }
        } else {
            r.wing_frame = 0;
        }
        if flag10 {
            out.push((WF_38_DUST, flag, 0));
        }
        return out;
    }
    // The generic ladder (pristine 30699-30825).
    let mut num35 = 4;
    let mut num36 = 4;
    let mut num37 = 0;
    let num38 = 0;
    let num39 = 1;
    if wings == 43 {
        num36 = 7;
        num37 = 1;
        num35 = 3;
    }
    if wings == 48 {
        num36 = 8;
        num37 = 0;
        num35 = 2;
    }
    if wings == 32 {
        num35 = 3;
    }
    if wing_flap || jump > 0 {
        r.wing_frame_counter += 1;
        if r.wing_frame_counter > num35 {
            r.wing_frame += 1;
            r.wing_frame_counter = 0;
            if r.wing_frame >= num36 {
                r.wing_frame = num37;
            }
        }
    } else if r.velocity_y != 0.0 {
        r.wing_frame = num39;
        if wings == 32 {
            r.wing_frame = 3;
        }
        if wings == 43 {
            r.wing_frame = 2;
            if should_float_in_water(r, f) && r.wet != 0 {
                r.wing_frame = num38;
            }
        }
        if wings == 49 {
            r.wing_frame = 1;
            if should_float_in_water(r, f) && r.wet != 0 {
                r.wing_frame = num38;
            }
        }
        if wings == 29 {
            out.push((WF_29_DUST, flag, 0));
        }
    } else {
        r.wing_frame = num38;
    }
    out
}

/// Presentation: wings 28's `Lighting.AddLight(Bottom, 0.3f, 0.1f, 0.4f)` (pristine 29749).
pub const WF_LIGHT_28: i32 = player_unit_id(PLAYER_UNIT_FRAME, 11);

pub fn admits(entry: i32) -> bool {
    entry == PLAYER_ENTRY_WING_FRAME
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, _ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            pq_clear(state);
            let flap = state.args.ints[0] != 0;
            if needs_wing_stats(state.record.wings) {
                let mut c = call(PLAYER_CALL_GET_WING_STATS);
                c.ints[1] = state.record.wings_logic;
                return yield_at(state, P_STATS, c);
            }
            run(state, flap, false)
        }
        (P_STATS, Some(h)) => {
            let hbh = h.floats[3] != -1.0;
            let flap = state.args.ints[0] != 0;
            run(state, flap, hbh)
        }
        (PQ_PHASE, Some(_)) => pq_drive(state),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn run(state: &mut PlayerState, flap: bool, hbh: bool) -> Result<PlayerCommand, i32> {
    let facts = state.facts;
    let blocks = wing_frame(&mut state.record, &facts, flap, hbh);
    for (id, a, b) in blocks {
        pq_push(state, id, a, b, 0, 0.0, 0.0)?;
    }
    pq_drive(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(wings: i32) -> PlayerRecord {
        PlayerRecord { wings, wings_logic: wings, grav_dir: 1.0, ..PlayerRecord::default() }
    }

    #[test]
    fn rocket_boots_count_the_frame_and_queue_sound_and_dust() {
        let mut r = PlayerRecord { rocket_delay2: 1, wing_frame_counter: 4, ..rec(4) };
        let blocks = wing_frame(&mut r, &PlayerFacts::default(), true, false);
        assert_eq!(blocks, vec![(WF_SOUND, 13, 0), (WF_ROCKET_DUST, 0, 2)]);
        assert_eq!(({ r.rocket_delay2 }, { r.wing_frame }, { r.wing_frame_counter }), (60, 1, 0));
        // Hovering up makes four dust.
        let mut r = PlayerRecord { control_up: 1, rocket_delay2: 30, ..rec(4) };
        assert_eq!(wing_frame(&mut r, &PlayerFacts::default(), true, false), vec![(WF_ROCKET_DUST, 0, 4)]);
        // Not flapping, on the ground or not holding jump: the closed frame.
        let mut r = PlayerRecord { control_jump: 1, velocity_y: 0.0, ..rec(4) };
        wing_frame(&mut r, &PlayerFacts::default(), false, false);
        assert_eq!({ r.wing_frame }, 3);
    }

    #[test]
    fn generic_wings_cycle_and_hold() {
        let mut r = rec(3);
        for _ in 0..6 {
            wing_frame(&mut r, &PlayerFacts::default(), true, false);
        }
        // counter > 4 advances the frame: after 5 steps frame 1, counter 0; the sixth step counts 1.
        assert_eq!(({ r.wing_frame }, { r.wing_frame_counter }), (1, 1));
        let mut f = PlayerRecord { velocity_y: 1.0, ..rec(32) };
        wing_frame(&mut f, &PlayerFacts::default(), false, false);
        assert_eq!({ f.wing_frame }, 3);
        let mut g = PlayerRecord { wing_frame: 5, ..rec(3) };
        wing_frame(&mut g, &PlayerFacts::default(), false, false);
        assert_eq!({ g.wing_frame }, 0);
    }

    #[test]
    fn wings_29_queue_their_rand_block_only_when_falling() {
        let mut r = PlayerRecord { velocity_y: 2.0, ..rec(29) };
        assert_eq!(wing_frame(&mut r, &PlayerFacts::default(), false, false), vec![(WF_29_DUST, 0, 0)]);
        assert_eq!({ r.wing_frame }, 1);
        let mut r = rec(29);
        assert!(wing_frame(&mut r, &PlayerFacts::default(), false, false).is_empty());
    }

    #[test]
    fn wing_22_ladders() {
        let mut r = PlayerRecord { control_jump: 1, wing_time: 10.0, velocity_x: 1.0, control_down: 1, ..rec(22) };
        wing_frame(&mut r, &PlayerFacts::default(), false, false);
        assert_eq!(({ r.wing_frame }, { r.wing_frame_counter }), (1, 1));
        wing_frame(&mut r, &PlayerFacts::default(), false, false);
        assert_eq!(({ r.wing_frame }, { r.wing_frame_counter }), (2, 2));
        wing_frame(&mut r, &PlayerFacts::default(), false, false);
        wing_frame(&mut r, &PlayerFacts::default(), false, false);
        // Counter 4 = 2 * 2 is not yet below 4 * 2 - 1: frame 2 (the `< 7` step is next at counter 6).
        assert_eq!(({ r.wing_frame }, { r.wing_frame_counter }), (3, 4));
        wing_frame(&mut r, &PlayerFacts::default(), false, false);
        wing_frame(&mut r, &PlayerFacts::default(), false, false);
        wing_frame(&mut r, &PlayerFacts::default(), false, false);
        // Counter 7 reaches `4 * n - 1`: frame 2 and the counter resets.
        assert_eq!(({ r.wing_frame }, { r.wing_frame_counter }), (2, 0));
        let mut off = PlayerRecord { wing_frame: 3, wing_frame_counter: 9, ..rec(22) };
        wing_frame(&mut off, &PlayerFacts::default(), false, false);
        assert_eq!(({ off.wing_frame }, { off.wing_frame_counter }), (0, 0));
    }

    #[test]
    fn chicken_wings_step_through_ten_frames_with_the_switch_flag() {
        let mut r = PlayerRecord { velocity_y: 1.0, wing_frame: 2, ..rec(47) };
        // Falling, jump not held: flag4 stays true unless frame 2 (frame 2 holds).
        let b = wing_frame(&mut r, &PlayerFacts::default(), false, false);
        assert_eq!(b, vec![(WF_CHICKEN_DUST, 0, 0)]);
        assert_eq!(({ r.wing_frame }, { r.wing_frame_counter }), (2, 0));
        let mut r = PlayerRecord { velocity_y: -1.0, wing_frame: 4, wing_frame_counter: 5, ..rec(47) };
        let b = wing_frame(&mut r, &PlayerFacts::default(), true, false);
        // Flapping rising, no hover: threshold 4; counter 6 >= 4 switches to frame 5.
        assert_eq!(b, vec![(WF_CHICKEN_DUST, 0, 1)]);
        assert_eq!({ r.wing_frame }, 5);
        let mut k = PlayerRecord { velocity_y: -1.0, wing_frame: 9, wing_frame_counter: 5, ..rec(50) };
        let b = wing_frame(&mut k, &PlayerFacts::default(), true, false);
        assert_eq!(b, vec![(WF_KAZZY_DUST, 0, 1)]);
        assert_eq!({ k.wing_frame }, 2);
    }

    #[test]
    fn always_animated_wings_need_air_and_mount_leave() {
        let f = PlayerFacts { mount_flags: PLAYER_MOUNT_CAN_USE_WINGS, ..PlayerFacts::default() };
        let mut r = PlayerRecord { velocity_y: 1.0, grappling: [-1; 20], ..rec(45) };
        let b = wing_frame(&mut r, &f, false, false);
        assert_eq!(b, vec![(WF_45_DUST, 0, 0)]);
        assert_eq!({ r.wing_frame_counter }, 1);
        // Without the wings-allowed flag the generic ladder runs instead.
        let mut r = PlayerRecord { velocity_y: 1.0, grappling: [-1; 20], ..rec(45) };
        assert!(wing_frame(&mut r, &PlayerFacts::default(), false, false).is_empty());
        assert_eq!({ r.wing_frame }, 1);
    }

    #[test]
    fn the_pump_asks_for_wing_stats_then_plays_the_blocks() {
        let args = PlayerCommand { ints: [1, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let r = PlayerRecord { velocity_y: -1.0, wing_frame: 4, wing_frame_counter: 5, ..rec(47) };
        let (st, mut state, c) = crate::player::tests::run_entry(PLAYER_ENTRY_WING_FRAME, args, r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!((st, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_CALL, PLAYER_CALL_GET_WING_STATS, 47));
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut rng = UnifiedRandom::new(1);
        let mut h = PlayerHostResult::default();
        h.floats[3] = -1.0;
        let c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (PLAYER_CMD_PRESENTATION, WF_CHICKEN_DUST, 0, 1));
        let c = advance(&mut state, Some(&PlayerHostResult::default()), &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }
}
