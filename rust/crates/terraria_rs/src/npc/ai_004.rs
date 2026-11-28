//! NPC AI style 4: the Eye of Cthulhu (pristine NPC.cs 20017, the inline `aiStyle == 4` block of `AI()`), as a phase
//! machine over the shared pump (npc.rs).
//!
//! Native: targeting, the rotation chase, every stage's movement, the dash/charge state machine, the expert frenzy
//! aim, and every `Main.rand` draw outside host calls (the dust roll, the servant spray in stage 2, the stage 3 dash
//! jitter and the `ai[3]` re-rolls). Host: dust, gore and sounds, the servant spawn, `NetUpdateIgnoreSpamLimit`
//! (`netSpam` is not in the record) and the difficulty-scaled contact damage. C# side: csharp/common/PortDiag/NpcStyle4.cs.
//!
//! Phases:
//!   0  START: flags, TargetClosest when the target is gone, rotation chase, `Next(5)` dust roll (P_DUST) -> 1.
//!   1  MAIN: day/dead despawn (done), else the stage branch:
//!        stage 0: hover + servant summon (S_SUMMON) / dash setup (S_NETSPAM) / dash -> 2.
//!        stage 1/2: spin; expert servant spray (S_SUMMON) -> 3.
//!        stage 3: defense, then S_DAMAGE -> 10.
//!   2  stage 0 tail: the life check (S_NETSPAM) -> done.
//!   3  stage 1/2 after the spray: the 100-tick transition (P_BURST on entering stage 2) -> 4.
//!   4  the per-tick spin dust (P_SPIN_DUST) -> 5.   5  spin damping, done.
//!  10  stage 3 with the damage answer: ai[1] branches; 0 and 5 inline, 1 sound -> 11, 2/3 maybe S_NETSPAM -> 19,
//!      4 sound (ai[2] == 0) -> 13.
//!  11  stage 3 dash setup after the sound -> S_NETSPAM -> 19.
//!  13  stage 3 frenzy dash; at its end S_NETSPAM -> 14.   14  the dash counter; getGoodWorld sound 15 -> 15 / 19.
//!  15  the getGoodWorld re-spin fields -> 19.        19  tail (flag3 && ai[1] == 5 -> 3), done.
//!
//! Locals that survive a yield: extra[0] `dead`, extra[1] flag2, extra[2] flag3, scratch_f[0] num7 (the aim angle),
//! scratch_f[1] num62 (the frenzy dash length).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Presentation ids (style 4 block, npc.rs).
pub const P_DUST: i32 = npc_family_id(4, 0); // the ambient dust 5 (velocity scaled 0.5 / 0.1); draws in C#
pub const P_BURST: i32 = npc_family_id(4, 1); // stage 2 entry: sound 3, 6 gores, 20 dusts, sound 15 (draws in C#)
pub const P_SPIN_DUST: i32 = npc_family_id(4, 2); // stage 1/2 per-tick dust with random velocity (draws in C#)

// Service ids.
pub const S_NETSPAM: i32 = npc_family_id(4, 0); // npc.NetUpdateIgnoreSpamLimit()
pub const S_DAMAGE: i32 = npc_family_id(4, 1); // int = GetAttackDamage_CappedAtMaster(LerpBetweenFinalValues(f0, f1))
pub const S_SUMMON: i32 = npc_family_id(4, 2); // NewNPC(5) at (f0, f1) with velocity (f2, f3) + SendData when
                                               // netMode != 1, i1 = 1 sound 3, then 10 dusts (draws in C#)

const PH_START: u16 = 0;
const PH_MAIN: u16 = 1;
const PH_S0_TAIL: u16 = 2;
const PH_SPIN_TRANSITION: u16 = 3;
const PH_SPIN_DUST: u16 = 4;
const PH_SPIN_DAMP: u16 = 5;
const PH_S3: u16 = 10;
const PH_S3_DASH: u16 = 11;
const PH_S3_FRENZY: u16 = 13;
const PH_S3_FRENZY_END: u16 = 14;
const PH_S3_GOOD: u16 = 15;
const PH_S3_TAIL: u16 = 19;
const PH_FINISH: u16 = 98; // after a final S_NETSPAM
const PH_DONE: u16 = 99;

fn draw_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}
fn draw_max(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| NPC_ERR_RNG)
}

fn yield_cmd(state: &mut NpcAiState, resume: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = resume;
    state.waiting = c.kind;
    Ok(Some(c))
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

/// `SoundEngine.PlaySound(type, x, y, style)` with the default volume and pitch.
fn sound(ty: i32, x: f32, y: f32, style: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SOUND);
    c.ints[0] = ty;
    c.ints[1] = x as i32;
    c.ints[2] = y as i32;
    c.ints[3] = style;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    c
}

fn summon(x: f32, y: f32, vx: f32, vy: f32, with_sound: bool) -> NpcCommand {
    let mut c = service(S_SUMMON);
    c.ints[1] = with_sound as i32;
    c.floats[0] = x;
    c.floats[1] = y;
    c.floats[2] = vx;
    c.floats[3] = vy;
    c
}

/// `(float)Math.Sqrt(x * x + y * y)` with the float sum.
fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `new Vector2(position.X + width * 0.5f, position.Y + height * 0.5f)`.
fn mid(r: &NpcRecord) -> (f32, f32) {
    (r.position_x + r.width as f32 * 0.5, r.position_y + r.height as f32 * 0.5)
}

/// `Main.player[target].position + (width / 2, height / 2)` with integer halves.
fn player_mid(p: &NpcPlayer) -> (f32, f32) {
    (p.position_x + (p.width / 2) as f32, p.position_y + (p.height / 2) as f32)
}

fn target_player<'a>(r: &NpcRecord, ctx: &NpcContext<'a>) -> Result<&'a NpcPlayer, i32> {
    ctx.player(r.target).ok_or(NPC_ERR_TABLE)
}

/// The accelerate-towards block shared by the hover phases.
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

fn snap_small(r: &mut NpcRecord) {
    if (r.velocity_x as f64) > -0.1 && (r.velocity_x as f64) < 0.1 {
        r.velocity_x = 0.0;
    }
    if (r.velocity_y as f64) > -0.1 && (r.velocity_y as f64) < 0.1 {
        r.velocity_y = 0.0;
    }
}

fn scale_velocity(r: &mut NpcRecord, f: f32) {
    r.velocity_x *= f;
    r.velocity_y *= f;
}

fn velocity_rotation(r: &mut NpcRecord) {
    r.rotation = to_rotation(r.velocity_x, r.velocity_y) - 1.57f32;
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

fn done(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let expert = input.expert_mode != 0;
    let good = input.get_good_world != 0;
    match state.phase {
        PH_START => {
            let r = &mut state.record;
            let flag2 = expert && (r.life as f64) < r.life_max as f64 * 0.12;
            let flag3 = expert && (r.life as f64) < r.life_max as f64 * 0.04;
            let num4 = if flag3 { 10.0f32 } else { 20.0f32 };
            let need_target = r.target < 0 || r.target == 255 || ctx.player(r.target).map_or(true, |p| p.dead != 0 || p.active == 0);
            if need_target {
                target_closest(r, ctx, true)?;
            }
            let p = target_player(r, ctx)?;
            let dead = p.dead != 0;
            let num5 = r.position_x + (r.width / 2) as f32 - p.position_x - (p.width / 2) as f32;
            let num6 = r.position_y + r.height as f32 - 59.0 - p.position_y - (p.height / 2) as f32;
            let mut num7 = to_rotation(num5, num6) + 1.57f32;
            if num7 < 0.0 {
                num7 += 6.283f32;
            } else if (num7 as f64) > 6.283 {
                num7 -= 6.283f32;
            }
            let (a0, a1, a2) = (r.ai[0], r.ai[1], r.ai[2]);
            let mut num8 = 0.0f32;
            if a0 == 0.0 && a1 == 0.0 {
                num8 = 0.02;
            }
            if a0 == 0.0 && a1 == 2.0 && a2 > 40.0 {
                num8 = 0.05;
            }
            if a0 == 3.0 && a1 == 0.0 {
                num8 = 0.05;
            }
            if a0 == 3.0 && a1 == 2.0 && a2 > 40.0 {
                num8 = 0.08;
            }
            if a0 == 3.0 && a1 == 4.0 && a2 > num4 {
                num8 = 0.15;
            }
            if a0 == 3.0 && a1 == 5.0 {
                num8 = 0.05;
            }
            if expert {
                num8 *= 1.5;
            }
            if flag3 && expert {
                num8 = 0.0;
            }
            if r.rotation < num7 {
                if ((num7 - r.rotation) as f64) > 3.1415 {
                    r.rotation -= num8;
                } else {
                    r.rotation += num8;
                }
            } else if r.rotation > num7 {
                if ((r.rotation - num7) as f64) > 3.1415 {
                    r.rotation += num8;
                } else {
                    r.rotation -= num8;
                }
            }
            if r.rotation > num7 - num8 && r.rotation < num7 + num8 {
                r.rotation = num7;
            }
            if r.rotation < 0.0 {
                r.rotation += 6.283f32;
            } else if (r.rotation as f64) > 6.283 {
                r.rotation -= 6.283f32;
            }
            if r.rotation > num7 - num8 && r.rotation < num7 + num8 {
                r.rotation = num7;
            }
            state.extra[0] = dead as i32;
            state.extra[1] = flag2 as i32;
            state.extra[2] = flag3 as i32;
            state.scratch_f[0] = num7;
            if draw_max(rng, 5)? == 0 {
                return yield_cmd(state, PH_MAIN, presentation(P_DUST));
            }
            state.phase = PH_MAIN;
        }
        PH_MAIN => {
            let dead = state.extra[0] != 0;
            let flag2 = state.extra[1] != 0;
            let flag3 = state.extra[2] != 0;
            let num7 = state.scratch_f[0];
            let r = &mut state.record;
            r.reflects_projectiles = 0;
            let is_day = input.remix_world == 0 && input.day_time != 0;
            if is_day | dead {
                r.velocity_y -= 0.04f32;
                if r.time_left > 10 {
                    r.time_left = 10;
                }
                r.despawn_encouraged = 1;
                return done(state);
            }
            if r.ai[0] == 0.0 {
                return stage0(state, ctx, num7);
            }
            if r.ai[0] == 1.0 || r.ai[0] == 2.0 {
                return spin(state, rng);
            }
            r.defense = 0;
            let num37 = 23.0f32;
            let mut num38 = 18.0f32;
            if expert {
                if flag2 {
                    r.defense = -15;
                }
                if flag3 {
                    num38 = 20.0;
                    r.defense = -30;
                }
            }
            let mut c = service(S_DAMAGE);
            c.floats[0] = num37;
            c.floats[1] = num38;
            return yield_cmd(state, PH_S3, c);
        }
        PH_S0_TAIL => {
            let r = &mut state.record;
            let num28 = if expert { 0.65f32 } else { 0.5f32 };
            if (r.life as f32) < r.life_max as f32 * num28 {
                r.ai = [1.0, 0.0, 0.0, 0.0];
                return yield_cmd(state, PH_FINISH, service(S_NETSPAM));
            }
            return done(state);
        }
        PH_SPIN_TRANSITION => {
            let r = &mut state.record;
            if r.ai[1] >= 100.0 {
                if r.ai[3] == 1.0 {
                    r.ai[3] = 0.0;
                    r.ai[1] = 0.0;
                } else {
                    r.ai[0] += 1.0;
                    r.ai[1] = 0.0;
                    if r.ai[0] == 3.0 {
                        r.ai[2] = 0.0;
                    } else {
                        return yield_cmd(state, PH_SPIN_DUST, presentation(P_BURST));
                    }
                }
            }
            state.phase = PH_SPIN_DUST;
        }
        PH_SPIN_DUST => {
            return yield_cmd(state, PH_SPIN_DAMP, presentation(P_SPIN_DUST));
        }
        PH_SPIN_DAMP => {
            let r = &mut state.record;
            r.velocity_x *= 0.98f32;
            r.velocity_y *= 0.98f32;
            snap_small(r);
            return done(state);
        }
        PH_S3 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            state.record.damage = h.int_value;
            return stage3(state, ctx, rng);
        }
        PH_S3_DASH => {
            let num7 = state.scratch_f[0];
            let r = &mut state.record;
            r.rotation = num7;
            let mut num44 = 6.8f32;
            if expert && r.ai[3] == 1.0 {
                num44 *= 1.15;
            }
            if expert && r.ai[3] == 2.0 {
                num44 *= 1.3;
            }
            if good {
                num44 *= 1.2;
            }
            let p = target_player(r, ctx)?;
            let (vx, vy) = mid(r);
            let (px, py) = player_mid(p);
            let num45 = px - vx;
            let num46 = py - vy;
            let num47 = num44 / len(num45, num46);
            r.velocity_x = num45 * num47;
            r.velocity_y = num46 * num47;
            r.ai[1] = 2.0;
            return yield_cmd(state, PH_S3_TAIL, service(S_NETSPAM));
        }
        PH_S3_FRENZY => {
            let num62 = state.scratch_f[1];
            let r = &mut state.record;
            r.ai[2] += 1.0;
            let p = target_player(r, ctx)?;
            if r.ai[2] == num62 && len(r.position_x - p.position_x, r.position_y - p.position_y) < 200.0 {
                r.ai[2] -= 1.0;
            }
            if r.ai[2] >= num62 {
                scale_velocity(r, 0.95);
                snap_small(r);
            } else {
                velocity_rotation(r);
            }
            let num63 = num62 + 13.0;
            if r.ai[2] >= num63 {
                return yield_cmd(state, PH_S3_FRENZY_END, service(S_NETSPAM));
            }
            state.phase = PH_S3_TAIL;
        }
        PH_S3_FRENZY_END => {
            let r = &mut state.record;
            r.ai[3] += 1.0;
            r.ai[2] = 0.0;
            if r.ai[3] >= 5.0 {
                r.ai[1] = 0.0;
                r.ai[3] = 0.0;
                if r.target >= 0 && good {
                    let p = target_player(r, ctx)?;
                    // Collision.CanHit(position, width, height, player.position, width, height): the NPC's size twice.
                    if can_hit_points(r.position_x, r.position_y, r.width, r.height, p.position_x, p.position_y, r.width, r.height)? {
                        let c = sound(15, r.position_x, r.position_y, 0);
                        return yield_cmd(state, PH_S3_GOOD, c);
                    }
                }
            } else {
                r.ai[1] = 3.0;
            }
            state.phase = PH_S3_TAIL;
        }
        PH_S3_GOOD => {
            let r = &mut state.record;
            r.ai = [2.0, 0.0, 0.0, 1.0];
            r.net_update = 1;
            state.phase = PH_S3_TAIL;
        }
        PH_S3_TAIL => {
            let flag3 = state.extra[2] != 0;
            let r = &mut state.record;
            if flag3 && r.ai[1] == 5.0 {
                r.ai[1] = 3.0;
            }
            return done(state);
        }
        PH_FINISH => return done(state),
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

/// Stage 0 (`ai[0] == 0`): hover above the player and summon servants, then three dashes.
fn stage0(state: &mut NpcAiState, ctx: &NpcContext, num7: f32) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let expert = input.expert_mode != 0;
    let good = input.get_good_world != 0;
    let r = &mut state.record;
    if r.ai[1] == 0.0 {
        let mut num10 = 5.0f32;
        let mut num11 = 0.04f32;
        if expert {
            num11 = 0.15;
            num10 = 7.0;
        }
        if good {
            num11 += 0.05;
            num10 += 1.0;
        }
        let p = target_player(r, ctx)?;
        let (vx, vy) = mid(r);
        let (px, py) = player_mid(p);
        let mut num12 = px - vx;
        let mut num13 = py - 200.0 - vy;
        let mut num14 = len(num12, num13);
        let num15 = num14;
        num14 = num10 / num14;
        num12 *= num14;
        num13 *= num14;
        accelerate(r, num12, num13, num11);
        r.ai[2] += 1.0;
        let mut num16 = 600.0f32;
        if expert {
            num16 *= 0.35;
        }
        if r.ai[2] >= num16 {
            r.ai[1] = 1.0;
            r.ai[2] = 0.0;
            r.ai[3] = 0.0;
            r.target = 255;
            r.net_update = 1;
        } else if (r.position_y + (r.height as f32) < p.position_y && num15 < 500.0) || (expert && num15 < 500.0) {
            if p.dead == 0 {
                r.ai[3] += 1.0;
            }
            let mut num17 = 110.0f32;
            if expert {
                num17 *= 0.4;
            }
            if good {
                num17 *= 0.8;
            }
            if r.ai[3] >= num17 {
                r.ai[3] = 0.0;
                r.rotation = num7;
                let num18 = if expert { 6.0f32 } else { 5.0f32 };
                let num19 = px - vx;
                let num20 = py - vy;
                let num21 = num18 / len(num19, num20);
                let v3x = num19 * num21;
                let v3y = num20 * num21;
                let v2x = vx + v3x * 10.0;
                let v2y = vy + v3y * 10.0;
                return yield_cmd(state, PH_S0_TAIL, summon(v2x, v2y, v3x, v3y, true));
            }
        }
    } else if r.ai[1] == 1.0 {
        r.rotation = num7;
        let mut num23 = if expert { 7.0f32 } else { 6.0f32 };
        if good {
            num23 += 1.0;
        }
        let p = target_player(r, ctx)?;
        let (vx, vy) = mid(r);
        let (px, py) = player_mid(p);
        let num24 = px - vx;
        let num25 = py - vy;
        let num26 = num23 / len(num24, num25);
        r.velocity_x = num24 * num26;
        r.velocity_y = num25 * num26;
        r.ai[1] = 2.0;
        return yield_cmd(state, PH_S0_TAIL, service(S_NETSPAM));
    } else if r.ai[1] == 2.0 {
        r.ai[2] += 1.0;
        if r.ai[2] >= 40.0 {
            scale_velocity(r, 0.98);
            if expert {
                scale_velocity(r, 0.985);
            }
            if good {
                scale_velocity(r, 0.99);
            }
            snap_small(r);
        } else {
            velocity_rotation(r);
        }
        let mut num27 = if expert { 100 } else { 150 };
        if good {
            num27 -= 15;
        }
        if r.ai[2] >= num27 as f32 {
            r.ai[3] += 1.0;
            r.ai[2] = 0.0;
            r.target = 255;
            r.rotation = num7;
            if r.ai[3] >= 3.0 {
                r.ai[1] = 0.0;
                r.ai[3] = 0.0;
            } else {
                r.ai[1] = 1.0;
            }
        }
    }
    state.phase = PH_S0_TAIL;
    Ok(None)
}

/// Stages 1 and 2 (`ai[0]` 1 or 2): the spin, with the expert servant spray.
fn spin(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let expert = input.expert_mode != 0;
    let good = input.get_good_world != 0;
    let r = &mut state.record;
    if r.ai[0] == 1.0 || r.ai[3] == 1.0 {
        r.ai[2] += 0.005;
        if (r.ai[2] as f64) > 0.5 {
            r.ai[2] = 0.5;
        }
    } else {
        r.ai[2] -= 0.005;
        if r.ai[2] < 0.0 {
            r.ai[2] = 0.0;
        }
    }
    r.rotation += r.ai[2];
    r.ai[1] += 1.0;
    if good {
        r.reflects_projectiles = 1;
    }
    let mut num29 = 20;
    if good && r.life < r.life_max / 3 {
        num29 = 10;
    }
    if expert && r.ai[1] % num29 as f32 == 0.0 {
        let num30 = 5.0f32;
        let (vx, vy) = mid(r);
        let mut num31 = draw_range(rng, -200, 200)? as f32;
        let mut num32 = draw_range(rng, -200, 200)? as f32;
        if good {
            num31 *= 3.0;
            num32 *= 3.0;
        }
        let num33 = num30 / len(num31, num32);
        let v7x = num31 * num33;
        let v7y = num32 * num33;
        let v6x = vx + v7x * 10.0;
        let v6y = vy + v7y * 10.0;
        return yield_cmd(state, PH_SPIN_TRANSITION, summon(v6x, v6y, v7x, v7y, false));
    }
    state.phase = PH_SPIN_TRANSITION;
    Ok(None)
}

/// Stage 3 (`ai[0] == 3`), after the damage answer.
fn stage3(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let expert = input.expert_mode != 0;
    let good = input.get_good_world != 0;
    let flag2 = state.extra[1] != 0;
    let flag3 = state.extra[2] != 0;
    let num4 = if flag3 { 10.0f32 } else { 20.0f32 };
    let num7 = state.scratch_f[0];
    let r = &mut state.record;
    if (r.ai[1] == 0.0) & flag2 {
        r.ai[1] = 5.0;
    }
    if r.ai[1] == 0.0 {
        let mut num39 = 6.0f32;
        let mut num40 = 0.07f32;
        let p = target_player(r, ctx)?;
        let (vx, vy) = mid(r);
        let (px, py) = player_mid(p);
        let mut num41 = px - vx;
        let mut num42 = py - 120.0 - vy;
        let mut num43 = len(num41, num42);
        if num43 > 400.0 && expert {
            num39 += 1.0;
            num40 += 0.05;
            if num43 > 600.0 {
                num39 += 1.0;
                num40 += 0.05;
                if num43 > 800.0 {
                    num39 += 1.0;
                    num40 += 0.05;
                }
            }
        }
        if good {
            num39 += 1.0;
            num40 += 0.1;
        }
        num43 = num39 / num43;
        num41 *= num43;
        num42 *= num43;
        accelerate(r, num41, num42, num40);
        r.ai[2] += 1.0;
        if r.ai[2] >= 200.0 {
            r.ai[1] = 1.0;
            r.ai[2] = 0.0;
            r.ai[3] = 0.0;
            if expert && (r.life as f64) < r.life_max as f64 * 0.35 {
                r.ai[1] = 3.0;
            }
            r.target = 255;
            r.net_update = 1;
        }
        if expert & flag3 {
            target_closest(r, ctx, true)?;
            r.net_update = 1;
            r.ai[1] = 3.0;
            r.ai[2] = 0.0;
            r.ai[3] -= 1000.0;
        }
    } else if r.ai[1] == 1.0 {
        let c = sound(36, r.position_x, r.position_y, 0);
        return yield_cmd(state, PH_S3_DASH, c);
    } else if r.ai[1] == 2.0 {
        let num48 = if expert { 50.0f32 } else { 40.0f32 };
        r.ai[2] += 1.0;
        if r.ai[2] >= num48 {
            scale_velocity(r, 0.97);
            if expert {
                scale_velocity(r, 0.98);
            }
            snap_small(r);
        } else {
            velocity_rotation(r);
        }
        let num49 = if expert { 90 } else { 130 };
        if r.ai[2] >= num49 as f32 {
            r.ai[3] += 1.0;
            r.ai[2] = 0.0;
            r.target = 255;
            r.rotation = num7;
            if r.ai[3] >= 3.0 {
                r.ai[1] = 0.0;
                r.ai[3] = 0.0;
                if expert && input.net_mode != 1 && (r.life as f64) < r.life_max as f64 * 0.5 {
                    r.ai[1] = 3.0;
                    r.ai[3] += draw_range(rng, 1, 4)? as f32;
                }
                return yield_cmd(state, PH_S3_TAIL, service(S_NETSPAM));
            } else {
                r.ai[1] = 1.0;
            }
        }
    } else if r.ai[1] == 3.0 {
        let p = *target_player(r, ctx)?;
        let (pcx, pcy) = p.center();
        let (_, cy) = r.center();
        if ((r.ai[3] == 4.0) & flag2) && cy > pcy {
            target_closest(r, ctx, true)?;
            r.ai[1] = 0.0;
            r.ai[2] = 0.0;
            r.ai[3] = 0.0;
            return yield_cmd(state, PH_S3_TAIL, service(S_NETSPAM));
        } else if input.net_mode != 1 {
            let _ = pcx;
            target_closest(r, ctx, true)?;
            frenzy_aim(r, ctx, rng, flag3)?;
            r.ai[1] = 4.0;
            return yield_cmd(state, PH_S3_TAIL, service(S_NETSPAM));
        }
    } else if r.ai[1] == 4.0 {
        state.scratch_f[1] = num4;
        if r.ai[2] == 0.0 {
            let c = sound(36, r.position_x, r.position_y, -1);
            return yield_cmd(state, PH_S3_FRENZY, c);
        }
        state.phase = PH_S3_FRENZY;
        return Ok(None);
    } else if r.ai[1] == 5.0 {
        let num64 = 600.0f32;
        let num65 = 9.0f32;
        let num66 = 0.3f32;
        let p = target_player(r, ctx)?;
        let (vx, vy) = mid(r);
        let (px, py) = player_mid(p);
        let mut num67 = px - vx;
        let mut num68 = py + num64 - vy;
        let num69 = num65 / len(num67, num68);
        num67 *= num69;
        num68 *= num69;
        accelerate(r, num67, num68, num66);
        r.ai[2] += 1.0;
        if r.ai[2] >= 70.0 {
            target_closest(r, ctx, true)?;
            r.ai[1] = 3.0;
            r.ai[2] = -1.0;
            r.ai[3] = draw_range(rng, -3, 1)? as f32;
            r.net_update = 1;
        }
    }
    state.phase = PH_S3_TAIL;
    Ok(None)
}

/// The aimed dash of stage 3 (`ai[1] == 3`, not a client), after `TargetClosest`.
fn frenzy_aim(r: &mut NpcRecord, ctx: &NpcContext, rng: &mut UnifiedRandom, flag3: bool) -> Result<(), i32> {
    let p = *target_player(r, ctx)?;
    let mut num50 = 20.0f32;
    let (vx, vy) = mid(r);
    let (px, py) = player_mid(&p);
    let mut num51 = px - vx;
    let mut num52 = py - vy;
    let mut num53 = p.velocity_x.abs() + p.velocity_y.abs() / 4.0;
    num53 += 10.0 - num53;
    if num53 < 5.0 {
        num53 = 5.0;
    }
    if num53 > 15.0 {
        num53 = 15.0;
    }
    if r.ai[2] == -1.0 && !flag3 {
        num53 *= 4.0;
        num50 *= 1.3;
    }
    if flag3 {
        num53 *= 2.0;
    }
    num51 -= p.velocity_x * num53;
    num52 -= p.velocity_y * num53 / 4.0;
    num51 *= 1.0 + draw_range(rng, -10, 11)? as f32 * 0.01;
    num52 *= 1.0 + draw_range(rng, -10, 11)? as f32 * 0.01;
    if flag3 {
        num51 *= 1.0 + draw_range(rng, -10, 11)? as f32 * 0.01;
        num52 *= 1.0 + draw_range(rng, -10, 11)? as f32 * 0.01;
    }
    let mut num54 = len(num51, num52);
    let num55 = num54;
    num54 = num50 / num54;
    r.velocity_x = num51 * num54;
    r.velocity_y = num52 * num54;
    r.velocity_x += draw_range(rng, -20, 21)? as f32 * 0.1;
    r.velocity_y += draw_range(rng, -20, 21)? as f32 * 0.1;
    let (pcx, pcy) = p.center();
    if flag3 {
        r.velocity_x += draw_range(rng, -50, 51)? as f32 * 0.1;
        r.velocity_y += draw_range(rng, -50, 51)? as f32 * 0.1;
        let mut num56 = r.velocity_x.abs();
        let mut num57 = r.velocity_y.abs();
        let (cx, cy) = r.center();
        if cx > pcx {
            num57 *= -1.0;
        }
        if cy > pcy {
            num56 *= -1.0;
        }
        r.velocity_x = num57 + r.velocity_x;
        r.velocity_y = num56 + r.velocity_y;
        let (nx, ny) = xna_normalize(r.velocity_x, r.velocity_y);
        r.velocity_x = nx * num50;
        r.velocity_y = ny * num50;
        r.velocity_x += draw_range(rng, -20, 21)? as f32 * 0.1;
        r.velocity_y += draw_range(rng, -20, 21)? as f32 * 0.1;
    } else if num55 < 100.0 {
        if r.velocity_x.abs() > r.velocity_y.abs() {
            let mut num58 = r.velocity_x.abs();
            let mut num59 = r.velocity_y.abs();
            let (cx, cy) = r.center();
            if cx > pcx {
                num59 *= -1.0;
            }
            if cy > pcy {
                num58 *= -1.0;
            }
            r.velocity_x = num59;
            r.velocity_y = num58;
        }
    } else if r.velocity_x.abs() > r.velocity_y.abs() {
        let mut num60 = (r.velocity_x.abs() + r.velocity_y.abs()) / 2.0;
        let mut num61 = num60;
        let (cx, cy) = r.center();
        if cx > pcx {
            num61 *= -1.0;
        }
        if cy > pcy {
            num60 *= -1.0;
        }
        r.velocity_x = num61;
        r.velocity_y = num60;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 1000.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn eye() -> NpcRecord {
        NpcRecord {
            active: 1,
            npc_type: 4,
            ai_style: 4,
            position_x: 900.0,
            position_y: 600.0,
            width: 100,
            height: 110,
            direction: 1,
            target: 255,
            old_target: 255,
            life: 2800,
            life_max: 2800,
            time_left: 750,
            boss: 1,
            scale: 1.0,
            ..NpcRecord::default()
        }
    }

    fn run(record: NpcRecord, input: NpcAiInput, seed: i32, mut host: impl FnMut(&NpcCommand) -> NpcHostResult) -> (NpcRecord, Vec<(u16, i32)>) {
        let (ps, ns) = tables();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(seed);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 4, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push((c.kind, c.ints[0]));
            assert!(out.len() < 16, "runaway pump");
            let mut h = host(&c);
            h.record = state.record;
            h.rng = NpcRng::from_rng(&rng);
            c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    fn ok(_: &NpcCommand) -> NpcHostResult {
        NpcHostResult::default()
    }

    fn night() -> NpcAiInput {
        NpcAiInput { day_time: 0, net_mode: 0, ..NpcAiInput::default() }
    }

    #[test]
    fn stage0_hovers_towards_the_player_and_targets() {
        let (r, cs) = run(eye(), night(), 1, ok);
        assert_eq!({ r.target }, 0);
        assert_eq!({ r.ai }[2], 1.0);
        assert!({ r.velocity_x } > 0.0 && { r.velocity_y } > 0.0);
        assert!(cs.iter().all(|c| *c == (NPC_CMD_PRESENTATION, P_DUST)));
    }

    #[test]
    fn day_despawns() {
        let input = NpcAiInput { day_time: 1, ..night() };
        let (r, _) = run(eye(), input, 1, ok);
        assert_eq!({ r.time_left }, 10);
        assert_eq!({ r.despawn_encouraged }, 1);
        assert_eq!({ r.velocity_y }, -0.04);
    }

    #[test]
    fn stage0_summons_a_servant_when_close() {
        let mut e = eye();
        e.position_x = 960.0;
        e.position_y = 800.0;
        e.ai = [0.0, 0.0, 0.0, 109.0];
        let (r, cs) = run(e, night(), 2, ok);
        assert!(cs.contains(&(NPC_CMD_SERVICE, S_SUMMON)));
        assert_eq!({ r.ai }[3], 0.0);
    }

    #[test]
    fn stage0_dash_setup_and_phase_change_at_half_life() {
        let mut e = eye();
        e.ai = [0.0, 1.0, 0.0, 0.0];
        e.target = 0;
        let (r, cs) = run(e, night(), 3, ok);
        assert!(cs.contains(&(NPC_CMD_SERVICE, S_NETSPAM)));
        assert_eq!({ r.ai }[1], 2.0);
        let mut e = eye();
        e.life = 1000;
        let (r, _) = run(e, night(), 3, ok);
        assert_eq!({ r.ai }, [1.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn spin_enters_stage2_with_the_burst_and_stage3_after() {
        let mut e = eye();
        e.ai = [1.0, 99.0, 0.5, 0.0];
        let (r, cs) = run(e, night(), 4, ok);
        assert!(cs.contains(&(NPC_CMD_PRESENTATION, P_BURST)));
        assert_eq!(cs.last(), Some(&(NPC_CMD_PRESENTATION, P_SPIN_DUST)));
        assert_eq!({ r.ai }[0], 2.0);
        let mut e = eye();
        e.ai = [2.0, 99.0, 0.5, 0.0];
        let (r, cs) = run(e, night(), 4, ok);
        assert!(!cs.contains(&(NPC_CMD_PRESENTATION, P_BURST)));
        assert_eq!({ r.ai }[0], 3.0);
        assert_eq!({ r.ai }[2], 0.0);
    }

    #[test]
    fn expert_spin_sprays_servants() {
        let mut e = eye();
        e.ai = [1.0, 19.0, 0.0, 0.0];
        let input = NpcAiInput { expert_mode: 1, ..night() };
        let (_, cs) = run(e, input, 5, ok);
        assert!(cs.contains(&(NPC_CMD_SERVICE, S_SUMMON)));
    }

    #[test]
    fn stage3_asks_for_damage_and_dashes() {
        let mut e = eye();
        e.ai = [3.0, 1.0, 0.0, 0.0];
        let (r, cs) = run(e, night(), 6, |c| NpcHostResult { int_value: if c.ints[0] == S_DAMAGE && c.kind == NPC_CMD_SERVICE { 23 } else { 0 }, ..NpcHostResult::default() });
        assert!(cs.contains(&(NPC_CMD_SERVICE, S_DAMAGE)));
        assert!(cs.contains(&(NPC_CMD_SOUND, 36)));
        assert_eq!({ r.damage }, 23);
        assert_eq!({ r.defense }, 0);
        assert_eq!({ r.ai }[1], 2.0);
        let speed = len(r.velocity_x, r.velocity_y);
        assert!((speed - 6.8).abs() < 1e-3);
    }

    #[test]
    fn expert_frenzy_aims_and_counts_down() {
        let input = NpcAiInput { expert_mode: 1, ..night() };
        let mut e = eye();
        e.life = 300; // below 12%: flag2
        e.ai = [3.0, 3.0, -1.0, 0.0];
        let (r, _) = run(e, input, 7, ok);
        assert_eq!({ r.ai }[1], 4.0);
        assert!(len(r.velocity_x, r.velocity_y) > 5.0);
        assert_eq!({ r.defense }, -15);
        let mut e = eye();
        e.life = 100; // below 4%: flag3, frenzy length 10
        e.ai = [3.0, 4.0, 22.0, 4.0];
        let (r, cs) = run(e, input, 8, ok);
        assert!(cs.contains(&(NPC_CMD_SERVICE, S_NETSPAM)));
        assert_eq!({ r.ai }[1], 0.0);
        assert_eq!({ r.defense }, -30);
    }
}
