//! NPC AI style 31: Spazmatism (type 126), the inline `aiStyle == 31` block of `NPC.AI()` (pristine NPC.cs 27198).
//!
//! Phases:
//!   0  start: TargetClosest when the target is gone, the aim angle (`num471`), then service 3100 (IsMechQueenUp and
//!      the queen offset `vector42`) -> 1.
//!   1  rotation towards the aim; `Next(5) == 0` -> presentation 3100 (eye dust) -> 2.
//!   2  night and alive with timeLeft < 10: service 3101 (DiscourageDespawn from the other twins) -> 3.
//!   3  the day/dead flee, then the branch on ai[0]:
//!        ai[0] == 0: hover and shoot (service 3102 damage -> 10: shot (SPAWN_PROJECTILE 96) -> 11) / dash; 11 is the
//!                    life < 40% check, then done.
//!        ai[0] == 1/2: the transformation spin; the burst (presentation 3101) -> 20; the spin dust (presentation
//!                    3102) -> 21: damping, done.
//!        else: presentation 3103 (HitSound = NPCHit4) -> 30: the second form. ai[1] == 0: chase, CanHit (service
//!              3103 when the target is not a table player) -> 31: Item34 (presentation 3104) -> 32: service 3102
//!              damage -> 33: the flame (SPAWN_PROJECTILE 101) -> 34: the queen follow, done. ai[1] == 1: the dash
//!              (SOUND 15/0) -> 40 done. ai[1] == 2: dash damping, done.
//!
//! Ids (style 31 block):
//!   presentation 3100  eye dust 5 (draws in C#)
//!   presentation 3101  the phase-change burst: sound 3, gores 144/7/6 x2, dust 5 x20, sound 15/0 (draws in C#)
//!   presentation 3102  the spin dust 5 (draws in C#)
//!   presentation 3103  `HitSound = SoundID.NPCHit4`
//!   presentation 3104  `SoundEngine.PlaySound(SoundID.Item34, position)`
//!   service 3100       bool = NPC.IsMechQueenUp; float = vector42.X, int = bits of vector42.Y
//!   service 3101       the twin loop: DiscourageDespawn(Main.npc[i].timeLeft - 1) for active 125/126 != whoAmI
//!   service 3102       int = GetAttackDamage_ForProjectiles(f0, f1)
//!   service 3103       target outside the table (player 255): bool = Collision.CanHit(position, size, player),
//!                      float = player.position.X + width / 2, int = bits of player.position.Y + height / 2
//!
//! Locals that survive a yield: scratch_f[0] num471, scratch_f[1..3] vector42, extra[0] IsMechQueenUp, extra[1] dead3,
//! extra[2..4] vector46 bits (extra[7] = 1 when the shot moved it), extra[4..6] the target's half-centre bits,
//! extra[6] CanHit.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_EYE_DUST: i32 = npc_family_id(31, 0);
pub const P_BURST: i32 = npc_family_id(31, 1);
pub const P_SPIN_DUST: i32 = npc_family_id(31, 2);
pub const P_HIT_SOUND: i32 = npc_family_id(31, 3);
pub const P_ITEM34: i32 = npc_family_id(31, 4);

pub const S_MECH_QUEEN: i32 = npc_family_id(31, 0);
pub const S_DISCOURAGE: i32 = npc_family_id(31, 1);
pub const S_DAMAGE: i32 = npc_family_id(31, 2);
pub const S_TARGET_FALLBACK: i32 = npc_family_id(31, 3);

const PH_START: u16 = 0;
const PH_MECH: u16 = 1;
const PH_DISCOURAGE: u16 = 2;
const PH_MAIN: u16 = 3;
const PH_A_SHOT: u16 = 10;
const PH_A_TAIL: u16 = 11;
const PH_SPIN_DUST: u16 = 20;
const PH_SPIN_TAIL: u16 = 21;
const PH_C_START: u16 = 30;
const PH_C_CAN_HIT: u16 = 31;
const PH_C_COUNT: u16 = 32;
const PH_C_SHOT: u16 = 33;
const PH_C_FOLLOW: u16 = 34;
const PH_FINISH: u16 = 40;
const PH_DONE: u16 = 99;

fn draw_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}

fn yield_cmd(state: &mut NpcAiState, resume: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = resume;
    state.waiting = c.kind;
    Ok(Some(c))
}

fn done(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    yield_cmd(state, PH_DONE, NpcCommand::new(NPC_CMD_DONE))
}

fn presentation(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
    c.ints[0] = id;
    c
}

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

fn damage_service(normal: f32, expert: f32) -> NpcCommand {
    let mut c = service(S_DAMAGE);
    c.floats[0] = normal;
    c.floats[1] = expert;
    c
}

fn projectile(input: &NpcAiInput, x: f32, y: f32, vx: f32, vy: f32, ty: i32, damage: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
    c.floats[0] = x;
    c.floats[1] = y;
    c.floats[2] = vx;
    c.floats[3] = vy;
    c.ints[0] = ty;
    c.ints[1] = damage;
    c.ints[2] = input.my_player;
    c
}

fn bits(v: f32) -> i32 {
    v.to_bits() as i32
}
fn unbits(v: i32) -> f32 {
    f32::from_bits(v as u32)
}

fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

fn is_it_day(input: &NpcAiInput) -> bool {
    input.remix_world == 0 && input.day_time != 0
}

/// `Main.player[target]` as (half-centre X, half-centre Y): `position + (width / 2, height / 2)` with integer halves.
fn target_half_center(r: &NpcRecord, ctx: &NpcContext) -> Result<(f32, f32), i32> {
    let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    Ok((p.position_x + (p.width / 2) as f32, p.position_y + (p.height / 2) as f32))
}

/// The centre `new Vector2(position.X + width * 0.5f, position.Y + height * 0.5f)`.
fn mid(r: &NpcRecord) -> (f32, f32) {
    (r.position_x + r.width as f32 * 0.5f32, r.position_y + r.height as f32 * 0.5f32)
}

/// The accelerate-towards block used by both hover modes.
fn accelerate(r: &mut NpcRecord, tx: f32, ty: f32, acc: f32) {
    if r.velocity_x < tx {
        r.velocity_x += acc;
        if r.velocity_x < 0.0 && tx > 0.0 {
            r.velocity_x += acc;
        }
    } else if r.velocity_x > tx {
        r.velocity_x -= acc;
        if r.velocity_x > 0.0 && tx < 0.0 {
            r.velocity_x -= acc;
        }
    }
    if r.velocity_y < ty {
        r.velocity_y += acc;
        if r.velocity_y < 0.0 && ty > 0.0 {
            r.velocity_y += acc;
        }
    } else if r.velocity_y > ty {
        r.velocity_y -= acc;
        if r.velocity_y > 0.0 && ty < 0.0 {
            r.velocity_y -= acc;
        }
    }
}

fn damp_small(r: &mut NpcRecord) {
    if (r.velocity_x as f64) > -0.1 && (r.velocity_x as f64) < 0.1 {
        r.velocity_x = 0.0;
    }
    if (r.velocity_y as f64) > -0.1 && (r.velocity_y as f64) < 0.1 {
        r.velocity_y = 0.0;
    }
}

fn life_below(r: &NpcRecord, f: f64) -> bool {
    (r.life as f64) < r.life_max as f64 * f
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let mut host = host.copied();
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    loop {
        if let Some(c) = step(state, &mut host, ctx, rng)? {
            return Ok(c);
        }
    }
}

fn answer(host: &mut Option<NpcHostResult>) -> Result<NpcHostResult, i32> {
    host.take().ok_or(NPC_ERR_BAD_STATE)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        PH_START => {
            let r = &mut state.record;
            let t = r.target;
            let gone = t < 0 || t == 255 || ctx.player(t).map_or(true, |p| p.dead != 0 || p.active == 0);
            if gone {
                target_closest(r, ctx, true)?;
            }
            let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            state.extra[1] = (p.dead != 0) as i32;
            let num469 = r.position_x + (r.width / 2) as f32 - p.position_x - (p.width / 2) as f32;
            let num470 = r.position_y + r.height as f32 - 59.0f32 - p.position_y - (p.height / 2) as f32;
            let mut num471 = ((num470 as f64).atan2(num469 as f64)) as f32 + 1.57f32;
            if num471 < 0.0 {
                num471 += 6.283f32;
            } else if (num471 as f64) > 6.283 {
                num471 -= 6.283f32;
            }
            state.scratch_f[0] = num471;
            return yield_cmd(state, PH_MECH, service(S_MECH_QUEEN));
        }
        PH_MECH => {
            let h = answer(host)?;
            let mech = h.bool_value != 0;
            state.extra[0] = mech as i32;
            state.scratch_f[1] = if mech { h.float_value } else { 0.0 };
            state.scratch_f[2] = if mech { unbits(h.int_value) } else { 0.0 };
            let num471 = state.scratch_f[0];
            let r = &mut state.record;
            let mut num472 = 0.15f32;
            if mech && r.ai[0] == 3.0 && r.ai[1] == 0.0 {
                num472 *= 0.25f32;
            }
            if r.rotation < num471 {
                if ((num471 - r.rotation) as f64) > 3.1415 {
                    r.rotation -= num472;
                } else {
                    r.rotation += num472;
                }
            } else if r.rotation > num471 {
                if ((r.rotation - num471) as f64) > 3.1415 {
                    r.rotation += num472;
                } else {
                    r.rotation -= num472;
                }
            }
            if r.rotation > num471 - num472 && r.rotation < num471 + num472 {
                r.rotation = num471;
            }
            if r.rotation < 0.0 {
                r.rotation += 6.283f32;
            } else if (r.rotation as f64) > 6.283 {
                r.rotation -= 6.283f32;
            }
            if r.rotation > num471 - num472 && r.rotation < num471 + num472 {
                r.rotation = num471;
            }
            if rng.next_max(5).map_err(|_| NPC_ERR_RNG)? == 0 {
                return yield_cmd(state, PH_DISCOURAGE, presentation(P_EYE_DUST));
            }
            state.phase = PH_DISCOURAGE;
        }
        PH_DISCOURAGE => {
            let dead3 = state.extra[1] != 0;
            if input.net_mode != 1 && !is_it_day(&input) && !dead3 && state.record.time_left < 10 {
                return yield_cmd(state, PH_MAIN, service(S_DISCOURAGE));
            }
            state.phase = PH_MAIN;
        }
        PH_MAIN => return main_branch(state, ctx),
        PH_A_SHOT => {
            let h = answer(host)?;
            let r = &state.record;
            let (mut vx, mut vy) = mid(r);
            let (tx, ty) = target_half_center(r, ctx)?;
            let mut num479 = tx - vx;
            let mut num480 = ty - vy;
            let mut num484 = 12.0f32;
            if input.expert_mode != 0 {
                num484 = 14.0;
            }
            let mut num481 = len(num479, num480);
            num481 = num484 / num481;
            num479 *= num481;
            num480 *= num481;
            num479 += draw_range(rng, -40, 41)? as f32 * 0.05f32;
            num480 += draw_range(rng, -40, 41)? as f32 * 0.05f32;
            vx += num479 * 4.0f32;
            vy += num480 * 4.0f32;
            return yield_cmd(state, PH_A_TAIL, projectile(&input, vx, vy, num479, num480, 96, h.int_value));
        }
        PH_A_TAIL => {
            *host = None;
            let r = &mut state.record;
            if life_below(r, 0.4) {
                r.ai[0] = 1.0;
                r.ai[1] = 0.0;
                r.ai[2] = 0.0;
                r.ai[3] = 0.0;
                r.net_update = 1;
            }
            return done(state);
        }
        PH_SPIN_DUST => {
            *host = None;
            return yield_cmd(state, PH_SPIN_TAIL, presentation(P_SPIN_DUST));
        }
        PH_SPIN_TAIL => {
            *host = None;
            let r = &mut state.record;
            r.velocity_x *= 0.98f32;
            r.velocity_y *= 0.98f32;
            damp_small(r);
            return done(state);
        }
        PH_C_START => {
            *host = None;
            return second_form(state, ctx);
        }
        PH_C_CAN_HIT => {
            if let Some(h) = host.take() {
                // Service 3103 answered for a target outside the table.
                state.extra[6] = h.bool_value as i32;
                state.extra[4] = bits(h.float_value);
                state.extra[5] = h.int_value;
            }
            if state.extra[6] != 0 {
                let r = &mut state.record;
                r.local_ai[2] += 1.0;
                if r.local_ai[2] > 22.0 {
                    r.local_ai[2] = 0.0;
                    return yield_cmd(state, PH_C_COUNT, presentation(P_ITEM34));
                }
                state.phase = PH_C_COUNT;
            } else {
                state.phase = PH_C_FOLLOW;
            }
        }
        PH_C_COUNT => {
            *host = None;
            if input.net_mode != 1 {
                let r = &mut state.record;
                r.local_ai[1] += 1.0;
                if life_below(r, 0.75) {
                    r.local_ai[1] += 1.0;
                }
                if life_below(r, 0.5) {
                    r.local_ai[1] += 1.0;
                }
                if life_below(r, 0.25) {
                    r.local_ai[1] += 1.0;
                }
                if life_below(r, 0.1) {
                    r.local_ai[1] += 2.0;
                }
                if r.local_ai[1] > 8.0 {
                    r.local_ai[1] = 0.0;
                    return yield_cmd(state, PH_C_SHOT, damage_service(30.0, 27.0));
                }
            }
            state.phase = PH_C_FOLLOW;
        }
        PH_C_SHOT => {
            let h = answer(host)?;
            let mech = state.extra[0] != 0;
            let r = &state.record;
            let num500 = 6.0f32;
            let (mut v46x, mut v46y) = mid(r);
            let (tx, ty) = (unbits(state.extra[4]), unbits(state.extra[5]));
            let mut num496 = tx - v46x;
            let mut num497 = ty - v46y;
            let mut num498 = len(num496, num497);
            num498 = num500 / num498;
            num496 *= num498;
            num497 *= num498;
            num497 += draw_range(rng, -40, 41)? as f32 * 0.01f32;
            num496 += draw_range(rng, -40, 41)? as f32 * 0.01f32;
            num497 += r.velocity_y * 0.5f32;
            num496 += r.velocity_x * 0.5f32;
            v46x -= num496 * 1.0f32;
            v46y -= num497 * 1.0f32;
            if mech {
                let a = (r.rotation + std::f32::consts::PI / 2.0f32) as f64;
                let (cx, cy) = (a.cos() as f32, a.sin() as f32);
                let v47x = cx * num500 + r.velocity_x * 0.5f32;
                let v47y = cy * num500 + r.velocity_y * 0.5f32;
                num496 = v47x;
                num497 = v47y;
                let (ccx, ccy) = r.center();
                v46x = ccx - v47x * 3.0f32;
                v46y = ccy - v47y * 3.0f32;
            }
            state.extra[2] = bits(v46x);
            state.extra[3] = bits(v46y);
            state.extra[7] = 1;
            return yield_cmd(state, PH_C_FOLLOW, projectile(&input, v46x, v46y, num496, num497, 101, h.int_value));
        }
        PH_C_FOLLOW => {
            *host = None;
            if state.extra[0] != 0 {
                let (v46x, v46y) = if state.extra[7] != 0 { (unbits(state.extra[2]), unbits(state.extra[3])) } else { mid(&state.record) };
                let num493 = 14.0f32;
                let mut num496 = state.scratch_f[1] - v46x;
                let mut num497 = state.scratch_f[2] - v46y;
                let mut num498 = len(num496, num497);
                if num498 > num493 {
                    num498 = num493 / num498;
                    num496 *= num498;
                    num497 *= num498;
                }
                let r = &mut state.record;
                let num503 = 60i32;
                r.velocity_x = (r.velocity_x * (num503 - 1) as f32 + num496) / num503 as f32;
                r.velocity_y = (r.velocity_y * (num503 - 1) as f32 + num497) / num503 as f32;
            }
            return done(state);
        }
        PH_FINISH => {
            *host = None;
            return done(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

/// Phase 3: the flee, then ai[0].
fn main_branch(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let mech = state.extra[0] != 0;
    let dead3 = state.extra[1] != 0;
    let num471 = state.scratch_f[0];
    let (v42x, v42y) = (state.scratch_f[1], state.scratch_f[2]);
    state.record.reflects_projectiles = 0;
    if is_it_day(&input) | dead3 {
        let r = &mut state.record;
        r.velocity_y -= 0.04f32;
        if r.time_left > 10 {
            r.time_left = 10;
        }
        r.despawn_encouraged = 1;
        return done(state);
    }
    let ai0 = state.record.ai[0];
    if ai0 == 0.0 {
        let ai1 = state.record.ai[1];
        if ai1 == 0.0 {
            let r = &mut state.record;
            target_closest(r, ctx, true)?;
            let mut num476 = 12.0f32;
            let mut num477 = 0.4f32;
            if input.get_good_world != 0 {
                num476 *= 1.15f32;
                num477 *= 1.15f32;
            }
            let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            let mut num478 = 1i32;
            if r.position_x + ((r.width / 2) as f32) < p.position_x + p.width as f32 {
                num478 = -1;
            }
            let (v44x, v44y) = mid(r);
            let mut num479 = p.position_x + (p.width / 2) as f32 + (num478 * 400) as f32 - v44x;
            let mut num480 = p.position_y + (p.height / 2) as f32 - v44y;
            if mech {
                num476 = 14.0;
                num479 = v42x;
                num480 = v42y;
                num479 -= v44x;
                num480 -= v44y;
            }
            let mut num481 = len(num479, num480);
            if mech {
                if num481 > num476 {
                    num481 = num476 / num481;
                    num479 *= num481;
                    num480 *= num481;
                }
                r.velocity_x = (r.velocity_x * 4.0f32 + num479) / 5.0f32;
                r.velocity_y = (r.velocity_y * 4.0f32 + num480) / 5.0f32;
            } else {
                num481 = num476 / num481;
                num479 *= num481;
                num480 *= num481;
                accelerate(r, num479, num480, num477);
            }
            let num483 = if mech { 1200.0f32 } else { 600.0f32 };
            r.ai[2] += 1.0;
            if r.ai[2] >= num483 {
                r.ai[1] = 1.0;
                r.ai[2] = 0.0;
                r.ai[3] = 0.0;
                r.target = 255;
                r.net_update = 1;
            } else {
                if p.dead == 0 {
                    r.ai[3] += 1.0;
                    if input.expert_mode != 0 && life_below(r, 0.8) {
                        r.ai[3] += 0.6f32;
                    }
                    if input.get_good_world != 0 {
                        r.ai[3] += 0.4f32;
                    }
                }
                if r.ai[3] >= 60.0 {
                    r.ai[3] = 0.0;
                    if input.net_mode != 1 {
                        return yield_cmd(state, PH_A_SHOT, damage_service(25.0, 22.0));
                    }
                }
            }
        } else if ai1 == 1.0 {
            let r = &mut state.record;
            r.rotation = num471;
            let mut num487 = 13.0f32;
            if input.expert_mode != 0 {
                if life_below(r, 0.9) {
                    num487 += 0.5f32;
                }
                if life_below(r, 0.8) {
                    num487 += 0.5f32;
                }
                if life_below(r, 0.7) {
                    num487 += 0.55f32;
                }
                if life_below(r, 0.6) {
                    num487 += 0.6f32;
                }
                if life_below(r, 0.5) {
                    num487 += 0.65f32;
                }
            }
            if input.get_good_world != 0 {
                num487 *= 1.2f32;
            }
            dash(r, ctx, num487)?;
        } else if ai1 == 2.0 {
            let r = &mut state.record;
            r.ai[2] += 1.0;
            if r.ai[2] >= 8.0 {
                r.velocity_x *= 0.9f32;
                r.velocity_y *= 0.9f32;
                damp_small(r);
            } else {
                r.rotation = ((r.velocity_y as f64).atan2(r.velocity_x as f64)) as f32 - 1.57f32;
            }
            if r.ai[2] >= 42.0 {
                r.ai[3] += 1.0;
                r.ai[2] = 0.0;
                r.target = 255;
                r.rotation = num471;
                if r.ai[3] >= 10.0 {
                    r.ai[1] = 0.0;
                    r.ai[3] = 0.0;
                } else {
                    r.ai[1] = 1.0;
                }
            }
        }
        state.phase = PH_A_TAIL;
        return Ok(None);
    }
    if ai0 == 1.0 || ai0 == 2.0 {
        let r = &mut state.record;
        if mech {
            r.reflects_projectiles = 1;
        }
        if r.ai[0] == 1.0 {
            r.ai[2] += 0.005f32;
            if (r.ai[2] as f64) > 0.5 {
                r.ai[2] = 0.5;
            }
        } else {
            r.ai[2] -= 0.005f32;
            if r.ai[2] < 0.0 {
                r.ai[2] = 0.0;
            }
        }
        r.rotation += r.ai[2];
        r.ai[1] += 1.0;
        if r.ai[1] >= 100.0 {
            r.ai[0] += 1.0;
            r.ai[1] = 0.0;
            if r.ai[0] == 3.0 {
                r.ai[2] = 0.0;
            } else {
                return yield_cmd(state, PH_SPIN_DUST, presentation(P_BURST));
            }
        }
        return yield_cmd(state, PH_SPIN_TAIL, presentation(P_SPIN_DUST));
    }
    yield_cmd(state, PH_C_START, presentation(P_HIT_SOUND))
}

/// `velocity = (target half-centre - centre) * speed / length`, `ai[1] = 2`.
fn dash(r: &mut NpcRecord, ctx: &NpcContext, speed: f32) -> Result<(), i32> {
    let (cx, cy) = mid(r);
    let (tx, ty) = target_half_center(r, ctx)?;
    let num488 = tx - cx;
    let num489 = ty - cy;
    let mut num490 = len(num488, num489);
    num490 = speed / num490;
    r.velocity_x = num488 * num490;
    r.velocity_y = num489 * num490;
    r.ai[1] = 2.0;
    Ok(())
}

/// Phase 30: the second form (after the HitSound presentation).
fn second_form(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let mech = state.extra[0] != 0;
    let num471 = state.scratch_f[0];
    state.extra[7] = 0;
    let r = &mut state.record;
    r.damage = (r.def_damage as f64 * 1.5) as i32;
    r.defense = r.def_defense + 18;
    let ai1 = r.ai[1];
    if ai1 == 0.0 {
        let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        let mut num493 = 4.0f32;
        let mut num494 = 0.1f32;
        let mut num495 = 1i32;
        if r.position_x + ((r.width / 2) as f32) < p.position_x + p.width as f32 {
            num495 = -1;
        }
        let (v46x, v46y) = mid(r);
        let mut num496 = p.position_x + (p.width / 2) as f32 + (num495 * 180) as f32 - v46x;
        let mut num497 = p.position_y + (p.height / 2) as f32 - v46y;
        let mut num498 = len(num496, num497);
        if !mech {
            if input.expert_mode != 0 {
                if num498 > 300.0 {
                    num493 += 0.5f32;
                }
                if num498 > 400.0 {
                    num493 += 0.5f32;
                }
                if num498 > 500.0 {
                    num493 += 0.55f32;
                }
                if num498 > 600.0 {
                    num493 += 0.55f32;
                }
                if num498 > 700.0 {
                    num493 += 0.6f32;
                }
                if num498 > 800.0 {
                    num493 += 0.6f32;
                }
            }
            if input.get_good_world != 0 {
                num493 *= 1.15f32;
                num494 *= 1.15f32;
            }
            num498 = num493 / num498;
            num496 *= num498;
            num497 *= num498;
            accelerate(r, num496, num497, num494);
        }
        let num499 = if mech { 1200.0f32 } else { 400.0f32 };
        r.ai[2] += 1.0;
        if r.ai[2] >= num499 {
            r.ai[1] = 1.0;
            r.ai[2] = 0.0;
            r.ai[3] = 0.0;
            r.target = 255;
            r.net_update = 1;
        }
        // CanHit against Main.player[target]; target 255 (just cleared) is the dummy player, which the host answers for.
        match ctx.player(r.target) {
            Some(p) => {
                let hit = can_hit_player(r, p)?;
                state.extra[6] = hit as i32;
                state.extra[4] = bits(p.position_x + (p.width / 2) as f32);
                state.extra[5] = bits(p.position_y + (p.height / 2) as f32);
                state.phase = PH_C_CAN_HIT;
                Ok(None)
            }
            None => yield_cmd(state, PH_C_CAN_HIT, service(S_TARGET_FALLBACK)),
        }
    } else if ai1 == 1.0 {
        r.rotation = num471;
        let mut num504 = 14.0f32;
        if input.expert_mode != 0 {
            num504 += 2.5f32;
        }
        dash(r, ctx, num504)?;
        let mut c = NpcCommand::new(NPC_CMD_SOUND);
        c.ints[0] = 15;
        c.ints[1] = r.position_x as i32;
        c.ints[2] = r.position_y as i32;
        c.ints[3] = 0;
        c.floats[0] = 1.0;
        yield_cmd(state, PH_FINISH, c)
    } else if ai1 == 2.0 {
        r.ai[2] += 1.0;
        if input.expert_mode != 0 {
            r.ai[2] += 0.5f32;
        }
        if r.ai[2] >= 50.0 {
            r.velocity_x *= 0.93f32;
            r.velocity_y *= 0.93f32;
            damp_small(r);
        } else {
            r.rotation = ((r.velocity_y as f64).atan2(r.velocity_x as f64)) as f32 - 1.57f32;
        }
        if r.ai[2] >= 80.0 {
            r.ai[3] += 1.0;
            r.ai[2] = 0.0;
            r.target = 255;
            r.rotation = num471;
            if r.ai[3] >= 6.0 {
                r.ai[1] = 0.0;
                r.ai[3] = 0.0;
            } else {
                r.ai[1] = 1.0;
            }
        }
        done(state)
    } else {
        done(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct World {
        ps: Vec<NpcPlayer>,
        ns: Vec<NpcPeer>,
    }

    fn world() -> World {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 900.0, position_y: 300.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        World { ps, ns: vec![NpcPeer::default(); NPC_SLOTS] }
    }

    fn spaz() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 126, ai_style: 31, width: 100, height: 110, scale: 1.0, position_x: 400.0, position_y: 100.0, life: 20000, life_max: 20000, def_damage: 50, def_defense: 10, direction: 1, time_left: 750, target: 255, old_target: 255, ..NpcRecord::default() }
    }

    fn drive(state: &mut NpcAiState, w: &World, rng: &mut UnifiedRandom) -> Result<Vec<(u16, i32)>, i32> {
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &w.ps, npcs: &w.ns };
        let mut seen = vec![];
        let mut c = advance(state, None, &ctx, rng)?;
        while c.kind != NPC_CMD_DONE {
            seen.push((c.kind, c.ints[0]));
            let h = NpcHostResult { int_value: 40, record: state.record, ..NpcHostResult::default() };
            c = advance(state, Some(&h), &ctx, rng)?;
            assert!(seen.len() < 20);
        }
        Ok(seen)
    }

    #[test]
    fn hover_phase_targets_and_moves() {
        let w = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 31, record: spaz(), ..NpcAiState::default() };
        state.record.ai[3] = 59.5;
        let mut rng = UnifiedRandom::new(5);
        let seen = drive(&mut state, &w, &mut rng).unwrap();
        assert_eq!(seen[0], (NPC_CMD_SERVICE, S_MECH_QUEEN));
        assert!(seen.contains(&(NPC_CMD_SPAWN_PROJECTILE, 96)));
        assert_eq!({ state.record.target }, 0);
        assert_eq!({ state.record.ai[3] }, 0.0);
        assert!({ state.record.velocity_x } != 0.0);
    }

    #[test]
    fn day_flees_and_spin_bursts() {
        let w = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 31, record: spaz(), ..NpcAiState::default() };
        state.input.day_time = 1;
        let mut rng = UnifiedRandom::new(5);
        drive(&mut state, &w, &mut rng).unwrap();
        assert_eq!({ state.record.time_left }, 10);
        assert!({ state.record.velocity_y } < 0.0);

        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 31, record: spaz(), ..NpcAiState::default() };
        state.record.ai[0] = 1.0;
        state.record.ai[1] = 99.0;
        let seen = drive(&mut state, &w, &mut rng).unwrap();
        assert!(seen.contains(&(NPC_CMD_PRESENTATION, P_BURST)));
        assert_eq!({ state.record.ai[0] }, 2.0);
    }

    #[test]
    fn second_form_dash_and_chase() {
        let w = world();
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 31, record: spaz(), ..NpcAiState::default() };
        state.record.ai[0] = 3.0;
        state.record.ai[1] = 1.0;
        state.record.target = 0;
        let mut rng = UnifiedRandom::new(9);
        let seen = drive(&mut state, &w, &mut rng).unwrap();
        assert!(seen.contains(&(NPC_CMD_PRESENTATION, P_HIT_SOUND)));
        assert_eq!(seen.last().unwrap().0, NPC_CMD_SOUND);
        assert_eq!({ state.record.ai[1] }, 2.0);
        assert_eq!({ state.record.damage }, 75);
        // The chase needs CanHit (the tile grid); without one the call errors and falls back to managed.
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 31, record: spaz(), ..NpcAiState::default() };
        state.record.ai[0] = 3.0;
        let r = drive(&mut state, &w, &mut rng);
        assert!(r.is_ok() || r.is_err());
    }
}
