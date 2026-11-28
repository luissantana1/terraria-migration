//! NPC AI style 110, `NPC.AI_110_Betsy` (pristine NPC.cs 62568): Betsy's attack cycle (hover, wind gust, flame
//! breath, fireball volley, spin dive, roar and summons).
//!
//! Phases:
//!   0  `NPCUtils.TargetClosestBetsy` (service 11000; refreshes an NPC target's peer row) -> 1.
//!   1  the state arm of ai[0]: 0 wait, 1 hover + pick (draw), 2 gust (sound 11000 -> 2), 3 breath (sound follow
//!      11001 -> 3), 4 volley, 5 spin, 6 roar.
//!   3  breath: approach, the breath start (service 11001: projectile 687 + tracked sound) -> 4, the push.
//!   5  volley: the fireball (SPAWN_PROJECTILE 686) -> 6.
//!   7  spin: sound (11002) -> 8.
//!   9  roar: scream (11003), stomp dust (11004), summons (service 11002) -> 10.
//!   20 the tail: wing frame, rotation toward the target, then the tracked-sound check (service 11003); done.
//!
//! Ids:
//!   presentation 11000 `PlayTrackedSound(DD2_BetsyWindAttack, Center)`; 11001 the breath sound follows Center;
//!   11002 `DD2_BetsyFlyingCircleAttack`; 11003 `DD2_BetsyScream`; 11004 the ground-shake tile dust and gore (draws
//!   in C#).
//!   service 11000 `TargetClosestBetsy(this, false)`; 11001 the breath: `NewProjectile(Center, velocity, 687, 35, 0,
//!   myPlayer, 0, whoAmI)` (not a client) and `localAI[2] = PlayTrackedSound(DD2_BetsyFlameBreath, Center)`; 11002
//!   the summon block (`CountNPCS(560) > 4` check, wyvern spawns around her and at the crystal guards, draws in C#);
//!   11003 `localAI[2] = SlotId.Invalid` when the tracked sound is gone.
//!
//! Locals across yields: scratch_f[0] num2 (wing speed).

use super::ai_006::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_GUST_SOUND: i32 = npc_family_id(110, 0);
pub const P_BREATH_FOLLOW: i32 = npc_family_id(110, 1);
pub const P_SPIN_SOUND: i32 = npc_family_id(110, 2);
pub const P_SCREAM: i32 = npc_family_id(110, 3);
pub const P_STOMP: i32 = npc_family_id(110, 4);
pub const S_TARGET: i32 = npc_family_id(110, 0);
pub const S_BREATH: i32 = npc_family_id(110, 1);
pub const S_SUMMON: i32 = npc_family_id(110, 2);
pub const S_SOUND_CHECK: i32 = npc_family_id(110, 3);

const PH_START: u16 = 0;
const PH_MAIN: u16 = 1;
const PH_GUST: u16 = 2;
const PH_BREATH: u16 = 3;
const PH_BREATH_TAIL: u16 = 4;
const PH_VOLLEY_TAIL: u16 = 6;
const PH_SPIN_TAIL: u16 = 8;
const PH_ROAR: u16 = 9;
const PH_ROAR_STOMP: u16 = 10;
const PH_ROAR_SUMMON: u16 = 11;
const PH_ROAR_TAIL: u16 = 12;
const PH_TAIL: u16 = 20;

const NUM13: f32 = 40.0;
const NUM15: f32 = 40.0 + 80.0;
const NUM17: f32 = 60.0;
const NUM21: i32 = 60;
const NUM22: f32 = 60.0;
const NUM23: f32 = 60.0 + 60.0 + 60.0;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

/// `Entity.DirectionTo(dest)`.
fn direction_to(r: &NpcRecord, x: f32, y: f32) -> (f32, f32) {
    let (cx, cy) = r.center();
    normalize(x - cx, y - cy)
}

/// `NPC.SimpleFlyMovement`.
fn simple_fly(r: &mut NpcRecord, dx: f32, dy: f32, s: f32) {
    if r.velocity_x < dx {
        r.velocity_x += s;
        if r.velocity_x < 0.0 && dx > 0.0 {
            r.velocity_x += s;
        }
    } else if r.velocity_x > dx {
        r.velocity_x -= s;
        if r.velocity_x > 0.0 && dx < 0.0 {
            r.velocity_x -= s;
        }
    }
    if r.velocity_y < dy {
        r.velocity_y += s;
        if r.velocity_y < 0.0 && dy > 0.0 {
            r.velocity_y += s;
        }
    } else if r.velocity_y > dy {
        r.velocity_y -= s;
        if r.velocity_y > 0.0 && dy < 0.0 {
            r.velocity_y -= s;
        }
    }
}

fn reset(r: &mut NpcRecord) {
    r.ai[0] = 1.0;
    r.ai[1] = 0.0;
    r.ai[2] = 0.0;
}

fn face_dir(r: &NpcRecord, tcx: f32) -> i32 {
    if r.center().0 < tcx {
        1
    } else {
        -1
    }
}

/// Aim (`DirectionTo(target)`), face it and set the rotation (attack starts 2 and 5).
fn aim_dash(r: &mut NpcRecord, tc: (f32, f32), speed: f32) {
    let (vx, vy) = direction_to(r, tc.0, tc.1);
    r.sprite_direction = if vx > 0.0 { 1 } else { -1 };
    r.rotation = atan2(vy, vx);
    if r.sprite_direction == -1 {
        r.rotation += PI;
    }
    r.velocity_x = vx * speed;
    r.velocity_y = vy * speed;
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        PH_START => yield_cmd(state, PH_MAIN, service(S_TARGET, &[], &[])),
        PH_MAIN => {
            state.scratch_f[0] = 1.0;
            let tc = target_data(&state.record, ctx)?.center();
            let r = &mut state.record;
            let a0 = r.ai[0];
            if a0 == 0.0 {
                r.ai[1] += 1.0;
                if r.ai[1] >= 10.0 {
                    r.ai[1] = 0.0;
                    r.ai[0] = 1.0;
                    r.ai[2] = 0.0;
                    r.net_update = 1;
                }
            } else if a0 == 1.0 {
                hover(r, tc, rng)?;
            } else if a0 == 2.0 {
                if r.ai[1] == 0.0 {
                    return yield_cmd(state, PH_GUST, presentation(P_GUST_SOUND, &[], &[]));
                }
                return goto(state, PH_GUST);
            } else if a0 == 3.0 {
                return yield_cmd(state, PH_BREATH, presentation(P_BREATH_FOLLOW, &[], &[]));
            } else if a0 == 4.0 {
                return volley(state, tc);
            } else if a0 == 5.0 {
                let num26 = PI * 2.0 * (1.0f32 / 60.0);
                let dir = r.direction as f32;
                let (vx, vy) = rotated_by(r.velocity_x, r.velocity_y, (-num26 * dir) as f64);
                r.velocity_x = vx;
                r.velocity_y = vy;
                r.position_y -= 0.1;
                let (dx, dy) = direction_to(r, tc.0, tc.1);
                r.position_x += dx * 10.0;
                r.position_y += dy * 10.0;
                r.rotation -= num26 * dir;
                state.scratch_f[0] *= 0.7;
                if state.record.ai[1] == 1.0 {
                    return yield_cmd(state, PH_SPIN_TAIL, presentation(P_SPIN_SOUND, &[], &[]));
                }
                return goto(state, PH_SPIN_TAIL);
            } else if a0 == 6.0 {
                if r.ai[1] == 0.0 {
                    let (dx, dy) = direction_to(r, tc.0, tc.1 - 200.0);
                    simple_fly(r, dx * 7.5 * 2.0, dy * 7.5 * 2.0, 0.45 * 2.0);
                    let d = face_dir(r, tc.0);
                    r.direction = d;
                    r.sprite_direction = d;
                    r.ai[2] += 1.0;
                    let (cx, cy) = r.center();
                    if len(cx - tc.0, cy - tc.1) < 350.0 || r.ai[2] >= 180.0 {
                        r.ai[1] = 1.0;
                        r.net_update = 1;
                    }
                    return goto(state, PH_ROAR_TAIL);
                }
                if r.ai[1] == 1.0 {
                    return yield_cmd(state, PH_ROAR, presentation(P_SCREAM, &[], &[]));
                }
                return goto(state, PH_ROAR);
            }
            goto(state, PH_TAIL)
        }
        PH_GUST => {
            let r = &mut state.record;
            r.ai[1] += 1.0;
            if r.ai[1] >= 30.0 {
                reset(r);
            }
            goto(state, PH_TAIL)
        }
        PH_BREATH => breath(state, ctx),
        PH_BREATH_TAIL => {
            let tc = target_data(&state.record, ctx)?.center();
            let r = &mut state.record;
            if r.ai[1] >= NUM13 {
                state.scratch_f[0] = 1.5;
                if (tc.0 - r.center().0).abs() > 550.0 && r.velocity_x.abs() < 20.0 {
                    r.velocity_x += sign(r.velocity_x) as f32 * 0.5;
                }
            }
            if r.ai[1] >= NUM15 {
                reset(r);
            }
            goto(state, PH_TAIL)
        }
        PH_VOLLEY_TAIL => {
            let r = &mut state.record;
            if r.ai[1] > NUM23 - NUM22 {
                r.velocity_y -= 0.1;
            }
            r.ai[1] += 1.0;
            if r.ai[1] >= NUM23 {
                reset(r);
            }
            goto(state, PH_TAIL)
        }
        PH_SPIN_TAIL => {
            let r = &mut state.record;
            r.ai[1] += 1.0;
            if r.ai[1] >= 60.0 {
                reset(r);
                r.velocity_x = fna_div(r.velocity_x, 2.0);
                r.velocity_y = fna_div(r.velocity_y, 2.0);
            }
            goto(state, PH_TAIL)
        }
        PH_ROAR => {
            let r = &mut state.record;
            let num30 = 20.0;
            let m = if r.ai[1] < num30 { 0.95 } else { 0.98 };
            r.velocity_x *= m;
            r.velocity_y *= m;
            if r.ai[1] == num30 {
                if r.velocity_y > 0.0 {
                    r.velocity_y /= 3.0;
                }
                r.velocity_y -= 3.0;
            }
            state.scratch_f[0] *= 0.85;
            let a1 = state.record.ai[1];
            if a1 == 20.0 || a1 == 25.0 || a1 == 30.0 {
                return yield_cmd(state, PH_ROAR_STOMP, presentation(P_STOMP, &[], &[]));
            }
            goto(state, PH_ROAR_STOMP)
        }
        PH_ROAR_STOMP => {
            let a1 = state.record.ai[1];
            if (a1 == 20.0 || a1 == 45.0 || a1 == 70.0) && input.net_mode != 1 {
                return yield_cmd(state, PH_ROAR_SUMMON, service(S_SUMMON, &[], &[]));
            }
            goto(state, PH_ROAR_SUMMON)
        }
        PH_ROAR_SUMMON => {
            state.record.ai[1] += 1.0;
            goto(state, PH_ROAR_TAIL)
        }
        PH_ROAR_TAIL => {
            let r = &mut state.record;
            if r.ai[1] >= 90.0 {
                reset(r);
            }
            goto(state, PH_TAIL)
        }
        PH_TAIL => {
            tail(state, ctx)?;
            yield_cmd(state, PH_FINISH, service(S_SOUND_CHECK, &[], &[]))
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// `Math.Sign(float)`.
fn sign(v: f32) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

fn hover(r: &mut NpcRecord, tc: (f32, f32), rng: &mut UnifiedRandom) -> Result<(), i32> {
    if r.ai[2] == 0.0 {
        r.ai[2] = face_dir(r, tc.0) as f32;
    }
    let (dx, dy) = (tc.0 + -r.ai[2] * 300.0, tc.1 + -200.0);
    let (vx, vy) = direction_to(r, dx, dy);
    simple_fly(r, vx * 7.5, vy * 7.5, 0.45);
    let d = face_dir(r, tc.0);
    r.direction = d;
    r.sprite_direction = d;
    r.ai[1] += 1.0;
    if r.ai[1] >= 30.0 {
        if r.ai[3] == 5.0 && draw_max(rng, 3)? == 0 {
            r.ai[3] += 1.0;
        }
        let num32 = match r.ai[3] as i32 {
            0 | 1 | 3 => 2,
            2 => 3,
            4 => 4,
            5 => 5,
            6 => 3,
            7 => 6,
            _ => 1,
        };
        r.ai[0] = num32 as f32;
        r.ai[1] = 0.0;
        r.ai[2] = 0.0;
        r.ai[3] += 1.0;
        r.net_update = 1;
        if r.ai[3] >= 8.0 {
            r.ai[3] = 0.0;
        }
        match num32 {
            2 => aim_dash(r, tc, 23.0),
            3 => {
                let x = if tc.0 > r.center().0 { 1.0f32 } else { -1.0 };
                r.sprite_direction = if x > 0.0 { 1 } else { -1 };
                r.velocity_x = x * -2.0;
                r.velocity_y = 0.0 * -2.0;
            }
            5 => aim_dash(r, tc, 32.0),
            _ => {}
        }
    }
    Ok(())
}

fn breath(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let tc = target_data(&state.record, ctx)?.center();
    let r = &mut state.record;
    r.ai[1] += 1.0;
    let num33 = face_dir(r, tc.0);
    r.ai[2] = num33 as f32;
    let num12 = 12.0f32;
    if r.ai[1] < NUM13 {
        let (v4x, v4y) = (tc.0 + num33 as f32 * -600.0, tc.1 + -250.0);
        let (dx, dy) = direction_to(r, v4x, v4y);
        let (v5x, v5y) = (dx * num12, dy * num12);
        let (cx, cy) = r.center();
        if len(cx - v4x, cy - v4y) < num12 {
            r.position_x = v4x - r.width as f32 / 2.0;
            r.position_y = v4y - r.height as f32 / 2.0;
        } else {
            r.position_x += v5x;
            r.position_y += v5y;
        }
        let (cx, cy) = r.center();
        if len(v4x - cx, v4y - cy) < 16.0 {
            r.ai[1] = NUM13 - 1.0;
        }
        state.scratch_f[0] = 1.5;
    }
    let r = &mut state.record;
    if r.ai[1] == NUM13 {
        let num34 = if tc.0 > r.center().0 { 1 } else { -1 };
        r.velocity_x = num34 as f32 * 10.0;
        r.velocity_y = 0.0 * 10.0;
        r.direction = num34;
        r.sprite_direction = num34;
        return yield_cmd(state, PH_BREATH_TAIL, service(S_BREATH, &[], &[]));
    }
    goto(state, PH_BREATH_TAIL)
}

fn volley(state: &mut NpcAiState, tc: (f32, f32)) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let r = &mut state.record;
    let num35 = face_dir(r, tc.0);
    r.ai[2] = num35 as f32;
    if r.ai[1] < NUM17 {
        let (v6x, v6y) = (tc.0 + num35 as f32 * -1500.0, tc.1 + -350.0);
        let (dx, dy) = direction_to(r, v6x, v6y);
        let (vx, vy) = (dx * 13.0, dy * 13.0);
        let amount = 1.0f32 / 30.0;
        r.velocity_x += (vx - r.velocity_x) * amount;
        r.velocity_y += (vy - r.velocity_y) * amount;
        let d = face_dir(r, tc.0);
        r.direction = d;
        r.sprite_direction = d;
        let (cx, cy) = r.center();
        if len(v6x - cx, v6y - cy) < 16.0 {
            r.ai[1] = NUM17 - 1.0;
        }
        state.scratch_f[0] = 1.5;
    } else if r.ai[1] == NUM17 {
        let (mut vx, mut vy) = direction_to(r, tc.0, tc.1);
        vy *= 0.25;
        (vx, vy) = safe_normalize(vx, vy, (1.0 * r.direction as f32, 0.0 * r.direction as f32));
        r.sprite_direction = if vx > 0.0 { 1 } else { -1 };
        r.rotation = atan2(vy, vx);
        if r.sprite_direction == -1 {
            r.rotation += PI;
        }
        r.velocity_x = vx * 12.0;
        r.velocity_y = vy * 12.0;
    } else {
        r.position_x += direction_to(r, tc.0, tc.1).0 * 7.0;
        r.position_y += direction_to(r, tc.0, tc.1 + -400.0).1 * 6.0;
        if r.ai[1] <= NUM23 - NUM22 {
            state.scratch_f[0] = 1.5;
        }
        let r = &mut state.record;
        let (cx, cy) = r.center();
        let (ox, oy) = rotated_by((110.0 + 30.0) * r.direction as f32, 20.0, r.rotation as f64);
        let (v7x, v7y) = (cx + ox, cy + oy);
        let num38 = (r.ai[1] - NUM17 + 1.0) as i32;
        if num38 <= NUM21 && num38 % 10 == 0 && input.net_mode != 1 {
            let (vx, vy) = (r.velocity_x, r.velocity_y);
            return yield_cmd(state, PH_VOLLEY_TAIL, projectile(v7x, v7y, vx, vy, 686, 35, 0.0, input.my_player, [0.0; 3]));
        }
    }
    goto(state, PH_VOLLEY_TAIL)
}

fn tail(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let num2 = state.scratch_f[0];
    let tc = target_data(&state.record, ctx)?.center();
    let r = &mut state.record;
    r.local_ai[0] += num2;
    if r.local_ai[0] >= 36.0 {
        r.local_ai[0] = 0.0;
    }
    r.local_ai[1] += 1.0;
    if r.local_ai[1] >= 60.0 {
        r.local_ai[1] = 0.0;
    }
    let (dx, dy) = direction_to(r, tc.0, tc.1);
    let mut num46 = atan2(dy, dx);
    let mut num47 = 0.04f32;
    match r.ai[0] as i32 {
        2 | 5 => num47 = 0.0,
        3 => {
            num47 = 0.01;
            num46 = 0.0;
            if r.sprite_direction == -1 {
                num46 -= PI;
            }
            if r.ai[1] >= NUM13 {
                num46 += r.sprite_direction as f32 * PI / 12.0;
                num47 = 0.05;
            }
        }
        4 => {
            num47 = 0.01;
            num46 = PI;
            if r.sprite_direction == 1 {
                num46 += PI;
            }
        }
        6 => {
            num47 = 0.02;
            num46 = 0.0;
            if r.sprite_direction == -1 {
                num46 -= PI;
            }
        }
        _ => {}
    }
    if r.sprite_direction == -1 {
        num46 += PI;
    }
    if num47 != 0.0 {
        r.rotation = angle_towards(r.rotation, num46, num47);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_006::kit::test_support::*;
    use super::*;

    fn betsy() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 551, ai_style: 110, position_x: 3000.0, position_y: 600.0, width: 100, height: 100, target: 0, life: 1000, life_max: 1000, ..NpcRecord::default() }
    }

    #[test]
    fn hover_picks_the_next_attack_and_tail_checks_the_sound() {
        let (ps, ns) = test_tables();
        let mut b = betsy();
        b.ai = [1.0, 29.0, 1.0, 0.0];
        let (r, cs) = run(110, b, NpcAiInput::default(), &ps, &ns, 2, ok).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_TARGET), (NPC_CMD_SERVICE, S_SOUND_CHECK)]);
        assert_eq!({ r.ai }, [2.0, 0.0, 0.0, 1.0], "ai[3] 0 -> attack 2 (gust dash)");
        assert!({ r.velocity_x } > 0.0, "dash toward the player at x 4000");
    }

    #[test]
    fn breath_and_volley_fire() {
        let (ps, ns) = test_tables();
        let mut b = betsy();
        b.ai = [3.0, 39.0, 0.0, 0.0];
        let (_, cs) = run(110, b, NpcAiInput::default(), &ps, &ns, 2, ok).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_TARGET), (NPC_CMD_PRESENTATION, P_BREATH_FOLLOW), (NPC_CMD_SERVICE, S_BREATH), (NPC_CMD_SERVICE, S_SOUND_CHECK)]);
        let mut b = betsy();
        b.ai = [4.0, 69.0, 0.0, 0.0];
        b.direction = 1;
        let (r, cs) = run(110, b, NpcAiInput::default(), &ps, &ns, 2, ok).unwrap();
        assert_eq!({ cs[1].kind }, NPC_CMD_SPAWN_PROJECTILE);
        assert_eq!({ r.ai }[1], 70.0);
    }
}
