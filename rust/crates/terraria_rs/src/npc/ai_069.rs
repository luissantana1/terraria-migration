//! NPC AI style 69, `NPC.AI_069_DukeFishron` (pristine NPC.cs 49357): Duke Fishron (type 370).
//!
//! Native: the whole simulation (stats per stage, targeting and despawn, rotation easing, the alpha / solid-collision
//! fade, every attack state, the teleport of state 12, the trail reset). The style has no `Main.rand` draw outside
//! host calls; the dash dust and the sharknado spawn draw in C#.
//!
//! Phases (one branch of the `ai[0]` chain per call; extra[0] = the branch taken, extra[1] = flag6,
//! scratch[0] = num6, the dash length):
//!   0   prelude and branch; yields per branch below, else straight to 90.
//!   10  state -1 after the roar ring (presentation 6900, then SOUND 29/20 -> 11); 11 the tail.
//!   20  dash dust (states 1, 6, 11: presentation 6901) -> the dash tail.
//!   30  state 2 after the roar (SOUND 29/20) -> 31: SOUND 4/19 on every 4th tick -> 32: SPAWN_NPC 371 -> 33 tail.
//!   40  state 3 after SOUND 29/9 -> 41/42: the two type 385 projectiles -> 43 tail.
//!   50  state 4 tail (after SOUND 29/20).
//!   60  state 7: after SOUND 29/20 -> 61: SOUND 4/19 -> 62: service 6900 (sharknado) -> 63 tail.
//!   70  state 8: after SOUND 29/20 -> 71: the type 385 projectile -> 72 tail.
//!   80  state 9 tail; 81 state 12 tail (teleport); 82 state 13 tail.
//!   90  `dontTakeDamage = !flag7`; done.
//!
//! Ids:
//!   presentation 6900  the 36 roar dusts (172) of state -1, from `npc.velocity` / `npc.Center` (no draws).
//!   presentation 6901  the 7 dash dusts (172) of states 1/6/11 (`Main.rand.NextDouble`, `Next(3, 8)` in C#).
//!   service 6900       state 7's sharknado: NewNPC 371 + target/velocity/netUpdate + `ai[3] = Next(80, 121) / 100f`.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_ROAR_RING: i32 = npc_family_id(69, 0);
pub const P_DASH_DUST: i32 = npc_family_id(69, 1);
pub const S_SHARKNADO: i32 = npc_family_id(69, 0);

const PI: f32 = std::f32::consts::PI;
const TWO_PI: f32 = PI * 2.0;

const PH_START: u16 = 0;
const PH_M1_SOUND: u16 = 10;
const PH_M1_TAIL: u16 = 11;
const PH_DASH_TAIL: u16 = 20;
const PH2_SPLASH: u16 = 30;
const PH2_SPAWN: u16 = 31;
const PH2_TAIL_PRE: u16 = 32;
const PH2_TAIL: u16 = 33;
const PH3_PROJ: u16 = 40;
const PH3_PROJ2: u16 = 41;
const PH3_TAIL: u16 = 43;
const PH4_TAIL: u16 = 50;
const PH7_SPLASH: u16 = 60;
const PH7_SPAWN: u16 = 61;
const PH7_SERVICE: u16 = 62;
const PH7_TAIL: u16 = 63;
const PH8_PROJ: u16 = 70;
const PH8_TAIL: u16 = 72;
const PH9_TAIL: u16 = 80;
const PH12_TAIL: u16 = 81;
const PH13_TAIL: u16 = 82;
const PH_END: u16 = 90;

const NUM8: f32 = 80.0;
const NUM9: f32 = 4.0;
const NUM10: f32 = 0.3;
const NUM11: f32 = 5.0;
const NUM12: i32 = 90;
const NUM13: i32 = 180;
const NUM14: i32 = 180;
const NUM15: i32 = 30;
const NUM16: i32 = 120;
const NUM17: f32 = 4.0;
const NUM19: f32 = 20.0;
const NUM21: f32 = 75.0;

fn num20() -> f32 {
    TWO_PI / (NUM16 / 2) as f32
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

fn projectile(input: &NpcAiInput, x: f32, y: f32, vx: f32, vy: f32, ai: [f32; 3]) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
    c.floats[0] = x;
    c.floats[1] = y;
    c.floats[2] = vx;
    c.floats[3] = vy;
    c.floats[4] = 0.0;
    c.floats[5] = ai[0];
    c.floats[6] = ai[1];
    c.floats[7] = ai[2];
    c.ints[0] = 385;
    c.ints[1] = 0;
    c.ints[2] = input.my_player;
    c
}

/// `Math.Sign(float)`: NaN throws in C#; here it is an error (the call falls back to managed).
fn sign(x: f32) -> Result<i32, i32> {
    if x.is_nan() {
        Err(NPC_ERR_BAD_STATE)
    } else if x > 0.0 {
        Ok(1)
    } else if x < 0.0 {
        Ok(-1)
    } else {
        Ok(0)
    }
}

fn player_center(state: &NpcAiState, ctx: &NpcContext) -> Result<(f32, f32), i32> {
    Ok(ctx.player(state.record.target).ok_or(NPC_ERR_TABLE)?.center())
}

/// `NPC.SimpleFlyMovement` (also the inlined copies of states 0, 2 and 5).
fn fly(r: &mut NpcRecord, dx: f32, dy: f32, speed: f32) {
    if r.velocity_x < dx {
        r.velocity_x += speed;
        if r.velocity_x < 0.0 && dx > 0.0 {
            r.velocity_x += speed;
        }
    } else if r.velocity_x > dx {
        r.velocity_x -= speed;
        if r.velocity_x > 0.0 && dx < 0.0 {
            r.velocity_x -= speed;
        }
    }
    if r.velocity_y < dy {
        r.velocity_y += speed;
        if r.velocity_y < 0.0 && dy > 0.0 {
            r.velocity_y += speed;
        }
    } else if r.velocity_y > dy {
        r.velocity_y -= speed;
        if r.velocity_y > 0.0 && dy < 0.0 {
            r.velocity_y -= speed;
        }
    }
}

/// `Vector2.Normalize(player.Center + new Vector2(ai[1], -200f) - center - velocity) * speed`.
fn hover_target(r: &NpcRecord, pc: (f32, f32), c: (f32, f32), speed: f32) -> (f32, f32) {
    let x = pc.0 + r.ai[1] - c.0 - r.velocity_x;
    let y = pc.1 + -200.0 - c.1 - r.velocity_y;
    let (nx, ny) = xna_normalize(x, y);
    (nx * speed, ny * speed)
}

/// `velocity *= 0.98f; velocity.Y = MathHelper.Lerp(velocity.Y, 0f, 0.02f)`.
fn brake(r: &mut NpcRecord) {
    r.velocity_x *= 0.98;
    r.velocity_y *= 0.98;
    r.velocity_y = r.velocity_y + (0.0 - r.velocity_y) * 0.02;
}

fn clamp_alpha(r: &mut NpcRecord, max: i32) {
    if r.alpha < 0 {
        r.alpha = 0;
    }
    if r.alpha > max {
        r.alpha = max;
    }
}

fn solid_fade(r: &mut NpcRecord, input: &NpcAiInput) -> Result<(), i32> {
    if solid_collision(r.position_x, r.position_y, r.width, r.height, false, input)? {
        r.alpha += 15;
    } else {
        r.alpha -= 15;
    }
    clamp_alpha(r, 150);
    Ok(())
}

/// The "face the player while hovering" block of states 0/5/10 (`clear_trail` for state 10).
fn face_hover(r: &mut NpcRecord, s: i32, clear_trail: bool) {
    if s != 0 {
        if r.ai[2] == 0.0 && s != r.direction {
            r.rotation += PI;
            if clear_trail {
                r.old_pos_x = [0.0; NPC_TRAIL_SLOTS];
                r.old_pos_y = [0.0; NPC_TRAIL_SLOTS];
            }
        }
        r.direction = s;
        if r.sprite_direction != -r.direction {
            r.rotation += PI;
        }
        r.sprite_direction = -r.direction;
    }
}

/// `velocity = Normalize(player.Center - center) * speed; rotation = atan2(velocity)`, then the facing fix-up.
fn dash_at(r: &mut NpcRecord, pc: (f32, f32), c: (f32, f32), speed: f32, s: i32) {
    let (nx, ny) = xna_normalize(pc.0 - c.0, pc.1 - c.1);
    r.velocity_x = nx * speed;
    r.velocity_y = ny * speed;
    r.rotation = (r.velocity_y as f64).atan2(r.velocity_x as f64) as f32;
    if s != 0 {
        r.direction = s;
        if r.sprite_direction == 1 {
            r.rotation += PI;
        }
        r.sprite_direction = -r.direction;
    }
}

fn set_state(r: &mut NpcRecord, a0: f32) {
    r.ai[0] = a0;
    r.ai[1] = 0.0;
    r.ai[2] = 0.0;
}

/// The stage parameters (computed from the record before any yield; only num6 is needed after one).
struct Params {
    num3: i32,
    num4: f32,
    num5: f32,
    num6: i32,
    num7: f32,
    flag: bool,
    flag2: bool,
}

fn params(r: &mut NpcRecord, expert: bool) -> Params {
    let num = if expert { 1.2f32 } else { 1.0 };
    let flag = (r.life as f64) <= r.life_max as f64 * 0.5;
    let flag2 = expert && (r.life as f64) <= r.life_max as f64 * 0.15;
    let flag3 = r.ai[0] > 4.0;
    let flag4 = r.ai[0] > 9.0;
    let num2 = if flag3 { 3 } else { 5 };
    let flag5 = r.ai[3] < (num2 * 2) as f32;
    if flag4 {
        r.damage = (r.def_damage as f32 * 1.1 * num) as i32;
        r.defense = 0;
    } else if flag3 {
        r.damage = (r.def_damage as f32 * 1.2 * num) as i32;
        r.defense = (r.def_defense as f32 * 0.8) as i32;
    } else {
        r.damage = r.def_damage;
        r.defense = r.def_defense;
    }
    let mut num3 = if expert { 40 } else { 60 };
    let mut num4 = if expert { 0.55f32 } else { 0.45 };
    let mut num5 = if expert { 8.5f32 } else { 7.5 };
    if flag4 {
        num4 = 0.7;
        num5 = 12.0;
        num3 = 30;
    } else if flag3 & flag5 {
        num4 = if expert { 0.6 } else { 0.5 };
        num5 = if expert { 10.0 } else { 8.0 };
        num3 = if expert { 40 } else { 20 };
    } else if flag5 && !flag3 && !flag4 {
        num3 = 30;
    }
    let mut num6 = if expert { 28 } else { 30 };
    let mut num7 = if expert { 17.0f32 } else { 16.0 };
    if flag4 {
        num6 = 25;
        num7 = 27.0;
    } else if flag5 & flag3 {
        num6 = if expert { 27 } else { 30 };
        if expert {
            num7 = 21.0;
        }
    }
    Params { num3, num4, num5, num6, num7, flag, flag2 }
}

// Branch codes in extra[0].
const B_NONE: i32 = 0;
const B_M1: i32 = 1;
const B_ZERO: i32 = 2;
const B_DASH: i32 = 3;
const B_TWO: i32 = 4;
const B_THREE: i32 = 5;
const B_FOUR: i32 = 6;
const B_FIVE: i32 = 7;
const B_SEVEN: i32 = 8;
const B_EIGHT: i32 = 9;
const B_NINE: i32 = 10;
const B_TEN: i32 = 11;
const B_TWELVE: i32 = 12;
const B_THIRTEEN: i32 = 13;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = rng; // no native draws in this style
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    loop {
        if let Some(c) = step(state, ctx)? {
            return Ok(c);
        }
    }
}

fn step(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        PH_START => prelude(state, ctx),
        PH_M1_SOUND => {
            let (cx, cy) = state.record.center();
            yield_cmd(state, PH_M1_TAIL, sound(29, cx, cy, 20))
        }
        PH_M1_TAIL => {
            let r = &mut state.record;
            r.ai[2] += 1.0;
            if r.ai[2] >= NUM21 {
                r.ai[0] = 0.0;
                r.ai[1] = 0.0;
                r.ai[2] = 0.0;
                r.net_update = 1;
            }
            state.phase = PH_END;
            Ok(None)
        }
        PH_DASH_TAIL => {
            let num6 = state.scratch[0];
            let r = &mut state.record;
            let a0 = r.ai[0];
            r.ai[2] += 1.0;
            if r.ai[2] >= num6 as f32 {
                let (next, add) = if a0 == 1.0 {
                    (0.0, 2.0)
                } else if a0 == 6.0 {
                    (5.0, 2.0)
                } else {
                    (10.0, 1.0)
                };
                set_state(r, next);
                r.ai[3] += add;
                r.net_update = 1;
            }
            state.phase = PH_END;
            Ok(None)
        }
        PH2_SPLASH | PH7_SPLASH => {
            let next = if state.phase == PH2_SPLASH { PH2_SPAWN } else { PH7_SPAWN };
            let tail = if state.phase == PH2_SPLASH { PH2_TAIL } else { PH7_TAIL };
            let num = if state.phase == PH2_SPLASH { NUM9 } else { NUM17 };
            if state.record.ai[2] % num == 0.0 {
                let (cx, cy) = state.record.center();
                return yield_cmd(state, next, sound(4, cx, cy, 19));
            }
            state.phase = tail;
            Ok(None)
        }
        PH2_SPAWN => {
            if input.net_mode != 1 {
                let pc = player_center(state, ctx)?;
                let r = &state.record;
                let c = r.center();
                let (nx, ny) = xna_normalize(pc.0 - c.0, pc.1 - c.1);
                let w = (r.width + 20) as f32;
                let vx = fna_div(nx * w, 2.0) + c.0;
                let vy = fna_div(ny * w, 2.0) + c.1;
                let mut cmd = NpcCommand::new(NPC_CMD_SPAWN_NPC);
                cmd.ints[0] = vx as i32;
                cmd.ints[1] = vy as i32 + 45;
                cmd.ints[2] = 371;
                cmd.ints[3] = 0;
                cmd.ints[4] = 255;
                cmd.ints[5] = 0;
                return yield_cmd(state, PH2_TAIL_PRE, cmd);
            }
            state.phase = PH2_TAIL;
            Ok(None)
        }
        PH2_TAIL_PRE | PH2_TAIL => {
            let pc = player_center(state, ctx)?;
            let r = &mut state.record;
            let c = r.center();
            let s = sign(pc.0 - c.0)?;
            if s != 0 {
                r.direction = s;
                if r.sprite_direction != -r.direction {
                    r.rotation += PI;
                }
                r.sprite_direction = -r.direction;
            }
            r.ai[2] += 1.0;
            if r.ai[2] >= NUM8 {
                set_state(r, 0.0);
                r.net_update = 1;
            }
            state.phase = PH_END;
            Ok(None)
        }
        PH3_PROJ => {
            if input.net_mode != 1 && state.record.ai[2] == (NUM12 - 30) as f32 {
                let r = &state.record;
                let c = r.center();
                let (rx, ry) = ((r.rotation as f64).cos() as f32, (r.rotation as f64).sin() as f32);
                let w = (r.width + 20) as f32;
                let x = fna_div(rx * r.direction as f32 * w, 2.0) + c.0;
                let y = fna_div(ry * 0.0 * w, 2.0) + c.1;
                state.scratch_f[0] = x;
                state.scratch_f[1] = y;
                let cmd = projectile(&input, x, y, (r.direction * 2) as f32, 8.0, [0.0; 3]);
                return yield_cmd(state, PH3_PROJ2, cmd);
            }
            state.phase = PH3_TAIL;
            Ok(None)
        }
        PH3_PROJ2 => {
            let d = state.record.direction;
            let cmd = projectile(&input, state.scratch_f[0], state.scratch_f[1], (-d * 2) as f32, 8.0, [0.0; 3]);
            yield_cmd(state, PH3_TAIL, cmd)
        }
        PH3_TAIL | PH8_TAIL => {
            let back = if state.phase == PH3_TAIL { 0.0 } else { 5.0 };
            let r = &mut state.record;
            r.ai[2] += 1.0;
            if r.ai[2] >= NUM12 as f32 {
                set_state(r, back);
                r.net_update = 1;
            }
            state.phase = PH_END;
            Ok(None)
        }
        PH4_TAIL | PH9_TAIL => {
            let (limit, next) = if state.phase == PH4_TAIL { (NUM13, 5.0) } else { (NUM14, 10.0) };
            let r = &mut state.record;
            r.ai[2] += 1.0;
            if r.ai[2] >= limit as f32 {
                set_state(r, next);
                r.ai[3] = 0.0;
                r.net_update = 1;
            }
            state.phase = PH_END;
            Ok(None)
        }
        PH7_SPAWN => {
            if input.net_mode != 1 {
                let mut cmd = NpcCommand::new(NPC_CMD_SERVICE);
                cmd.ints[0] = S_SHARKNADO;
                return yield_cmd(state, PH7_SERVICE, cmd);
            }
            state.phase = PH7_TAIL;
            Ok(None)
        }
        PH7_SERVICE | PH7_TAIL | PH13_TAIL => {
            let back = if state.phase == PH13_TAIL { 10.0 } else { 5.0 };
            let r = &mut state.record;
            let n20 = num20();
            let ang = (0.0 - n20) * r.direction as f32;
            let (vx, vy) = rotated_by(r.velocity_x, r.velocity_y, ang as f64);
            r.velocity_x = vx;
            r.velocity_y = vy;
            r.rotation -= n20 * r.direction as f32;
            r.ai[2] += 1.0;
            if r.ai[2] >= NUM16 as f32 {
                set_state(r, back);
                if back == 10.0 {
                    r.ai[3] += 1.0;
                }
                r.net_update = 1;
            }
            state.phase = PH_END;
            Ok(None)
        }
        PH8_PROJ => {
            if input.net_mode != 1 && state.record.ai[2] == (NUM12 - 30) as f32 {
                let r = &state.record;
                let c = r.center();
                let flag6 = state.extra[1] as f32;
                let cmd = projectile(&input, c.0, c.1, 0.0, 0.0, [1.0, (r.target + 1) as f32, flag6]);
                return yield_cmd(state, PH8_TAIL, cmd);
            }
            state.phase = PH8_TAIL;
            Ok(None)
        }
        PH12_TAIL => {
            let pc = player_center(state, ctx)?;
            let r = &mut state.record;
            if input.net_mode != 1 && r.ai[2] == (NUM15 / 2) as f32 {
                let c = r.center();
                if r.ai[1] == 0.0 {
                    r.ai[1] = (300 * sign(c.0 - pc.0)?) as f32;
                }
                let vx = pc.0 + (0.0 - r.ai[1]);
                let vy = pc.1 + -200.0;
                r.position_x = vx - r.width as f32 / 2.0;
                r.position_y = vy - r.height as f32 / 2.0;
                let s = sign(pc.0 - vx)?;
                face_hover(r, s, true);
            }
            r.ai[2] += 1.0;
            if r.ai[2] >= NUM15 as f32 {
                set_state(r, 10.0);
                r.ai[3] += 1.0;
                if r.ai[3] >= 9.0 {
                    r.ai[3] = 0.0;
                }
                r.net_update = 1;
            }
            state.phase = PH_END;
            Ok(None)
        }
        PH_END => {
            let flag7 = !matches!(state.extra[0], B_M1 | B_FOUR | B_NINE | B_TWELVE);
            state.record.dont_take_damage = (!flag7) as u8;
            state.phase = PH_END + 1;
            state.waiting = NPC_CMD_DONE;
            Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// Everything up to the `ai[0]` chain, then the chosen branch up to its first host call.
fn prelude(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let expert = input.expert_mode != 0;
    let p = params(&mut state.record, expert);
    let mut num3 = p.num3;
    let mut num7 = p.num7;
    state.scratch[0] = p.num6;
    let center = state.record.center();
    // `Player player = Main.player[target]` indexes before the check: a negative target throws in C#.
    let t = state.record.target;
    if t < 0 || t > 255 {
        return Err(NPC_ERR_BAD_STATE);
    }
    let retarget = t == 255 || {
        let pl = ctx.player(t).ok_or(NPC_ERR_TABLE)?;
        let pc = pl.center();
        pl.dead != 0 || pl.active == 0 || distance(pc, center) > 5600.0
    };
    if retarget {
        target_closest(&mut state.record, ctx, true)?;
        state.record.net_update = 1;
    }
    let pl = *ctx.player(state.record.target).ok_or(NPC_ERR_TABLE)?;
    let pc = pl.center();
    let dead = pl.dead != 0;
    {
        let r = &mut state.record;
        if dead || distance(pc, center) > 5600.0 {
            r.velocity_y -= 0.4;
            if r.time_left > 10 {
                r.time_left = 10;
            }
            r.despawn_encouraged = 1;
            r.ai[0] = if r.ai[0] > 4.0 { 5.0 } else { 0.0 };
            r.ai[2] = 0.0;
        }
    }
    let flag6 = pl.position_y < 800.0
        || (pl.position_y as f64) > input.world_surface * 16.0
        || (pl.position_x > 6400.0 && pl.position_x < (input.max_tiles_x * 16 - 6400) as f32);
    state.extra[1] = flag6 as i32;
    let r = &mut state.record;
    if flag6 {
        num3 = 10;
        r.damage = r.def_damage * 2;
        r.defense = r.def_defense * 2;
        num7 += 6.0;
    }
    if r.local_ai[0] == 0.0 {
        r.local_ai[0] = 1.0;
        r.alpha = 255;
        r.rotation = 0.0;
        if input.net_mode != 1 {
            r.ai[0] = -1.0;
            r.net_update = 1;
        }
    }
    // Rotation easing.
    let mut num22 = ((pc.1 - center.1) as f64).atan2((pc.0 - center.0) as f64) as f32;
    if r.sprite_direction == 1 {
        num22 += PI;
    }
    if num22 < 0.0 {
        num22 += TWO_PI;
    }
    if num22 > TWO_PI {
        num22 -= TWO_PI;
    }
    let a0 = r.ai[0];
    if a0 == -1.0 || a0 == 3.0 || a0 == 4.0 || a0 == 8.0 {
        num22 = 0.0;
    }
    let mut num23 = 0.04f32;
    if a0 == 1.0 || a0 == 6.0 || a0 == 7.0 {
        num23 = 0.0;
    }
    if a0 == 3.0 || a0 == 4.0 || a0 == 8.0 {
        num23 = 0.01;
    }
    if r.rotation < num22 {
        if ((num22 - r.rotation) as f64) > std::f64::consts::PI {
            r.rotation -= num23;
        } else {
            r.rotation += num23;
        }
    }
    if r.rotation > num22 {
        if ((r.rotation - num22) as f64) > std::f64::consts::PI {
            r.rotation += num23;
        } else {
            r.rotation -= num23;
        }
    }
    if r.rotation > num22 - num23 && r.rotation < num22 + num23 {
        r.rotation = num22;
    }
    if r.rotation < 0.0 {
        r.rotation += TWO_PI;
    }
    if r.rotation > TWO_PI {
        r.rotation -= TWO_PI;
    }
    if r.rotation > num22 - num23 && r.rotation < num22 + num23 {
        r.rotation = num22;
    }
    if a0 != -1.0 && a0 < 9.0 {
        solid_fade(r, &input)?;
    }

    let num4 = p.num4;
    let num5 = p.num5;
    let a2 = r.ai[2];
    if a0 == -1.0 {
        state.extra[0] = B_M1;
        let r = &mut state.record;
        r.velocity_x *= 0.98;
        r.velocity_y *= 0.98;
        let s = sign(pc.0 - center.0)?;
        if s != 0 {
            r.direction = s;
            r.sprite_direction = -r.direction;
        }
        if r.ai[2] > 20.0 {
            r.velocity_y = -2.0;
            r.alpha -= 5;
            if solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
                r.alpha += 15;
            }
            clamp_alpha(r, 150);
        }
        if r.ai[2] == (NUM12 - 30) as f32 {
            return yield_cmd(state, PH_M1_SOUND, presentation(P_ROAR_RING));
        }
        state.phase = PH_M1_TAIL;
        return Ok(None);
    }
    if a0 == 0.0 && !dead {
        state.extra[0] = B_ZERO;
        let r = &mut state.record;
        if r.ai[1] == 0.0 {
            r.ai[1] = (300 * sign(center.0 - pc.0)?) as f32;
        }
        let (dx, dy) = hover_target(r, pc, center, num5);
        fly(r, dx, dy, num4);
        let s = sign(pc.0 - center.0)?;
        face_hover(r, s, false);
        r.ai[2] += 1.0;
        if r.ai[2] >= num3 as f32 {
            let mut choice = 0;
            match r.ai[3] as i32 {
                0..=9 => choice = 1,
                10 => {
                    r.ai[3] = 1.0;
                    choice = 2;
                }
                11 => {
                    r.ai[3] = 0.0;
                    choice = 3;
                }
                _ => {}
            }
            if flag6 && choice == 2 {
                choice = 3;
            }
            if p.flag {
                choice = 4;
            }
            match choice {
                1 => {
                    set_state(r, 1.0);
                    dash_at(r, pc, center, num7, s);
                }
                2 => set_state(r, 2.0),
                3 => {
                    set_state(r, 3.0);
                    if flag6 {
                        r.ai[2] = (NUM12 - 40) as f32;
                    }
                }
                4 => set_state(r, 4.0),
                _ => {}
            }
            r.net_update = 1;
        }
        state.phase = PH_END;
        return Ok(None);
    }
    if a0 == 1.0 || a0 == 6.0 {
        state.extra[0] = B_DASH;
        return yield_cmd(state, PH_DASH_TAIL, presentation(P_DASH_DUST));
    }
    if a0 == 2.0 {
        state.extra[0] = B_TWO;
        let r = &mut state.record;
        if r.ai[1] == 0.0 {
            r.ai[1] = (300 * sign(center.0 - pc.0)?) as f32;
        }
        let (dx, dy) = hover_target(r, pc, center, NUM11);
        fly(r, dx, dy, NUM10);
        if r.ai[2] == 0.0 {
            return yield_cmd(state, PH2_SPLASH, sound(29, center.0, center.1, 20));
        }
        state.phase = PH2_SPLASH;
        return Ok(None);
    }
    if a0 == 3.0 {
        state.extra[0] = B_THREE;
        let r = &mut state.record;
        brake(r);
        if r.ai[2] == (NUM12 - 30) as f32 {
            return yield_cmd(state, PH3_PROJ, sound(29, center.0, center.1, 9));
        }
        state.phase = PH3_PROJ;
        return Ok(None);
    }
    if a0 == 4.0 {
        state.extra[0] = B_FOUR;
        brake(&mut state.record);
        if a2 == (NUM13 - 60) as f32 {
            return yield_cmd(state, PH4_TAIL, sound(29, center.0, center.1, 20));
        }
        state.phase = PH4_TAIL;
        return Ok(None);
    }
    if a0 == 5.0 && !dead {
        state.extra[0] = B_FIVE;
        let r = &mut state.record;
        if r.ai[1] == 0.0 {
            r.ai[1] = (300 * sign(center.0 - pc.0)?) as f32;
        }
        let (dx, dy) = hover_target(r, pc, center, num5);
        fly(r, dx, dy, num4);
        let s = sign(pc.0 - center.0)?;
        face_hover(r, s, false);
        r.ai[2] += 1.0;
        if r.ai[2] >= num3 as f32 {
            let mut choice = 0;
            match r.ai[3] as i32 {
                0..=5 => choice = 1,
                6 => {
                    r.ai[3] = 1.0;
                    choice = 2;
                }
                7 => {
                    r.ai[3] = 0.0;
                    choice = 3;
                }
                _ => {}
            }
            if p.flag2 {
                choice = 4;
            }
            if flag6 && choice == 2 {
                choice = 3;
            }
            match choice {
                1 => {
                    set_state(r, 6.0);
                    dash_at(r, pc, center, num7, s);
                }
                2 => {
                    dash_at(r, pc, center, NUM19, s);
                    set_state(r, 7.0);
                }
                3 => set_state(r, 8.0),
                4 => set_state(r, 9.0),
                _ => {}
            }
            r.net_update = 1;
        }
        state.phase = PH_END;
        return Ok(None);
    }
    if a0 == 7.0 {
        state.extra[0] = B_SEVEN;
        if a2 == 0.0 {
            return yield_cmd(state, PH7_SPLASH, sound(29, center.0, center.1, 20));
        }
        state.phase = PH7_SPLASH;
        return Ok(None);
    }
    if a0 == 8.0 {
        state.extra[0] = B_EIGHT;
        brake(&mut state.record);
        if a2 == (NUM12 - 30) as f32 {
            return yield_cmd(state, PH8_PROJ, sound(29, center.0, center.1, 20));
        }
        state.phase = PH8_PROJ;
        return Ok(None);
    }
    if a0 == 9.0 {
        state.extra[0] = B_NINE;
        let r = &mut state.record;
        if r.ai[2] < (NUM14 - 90) as f32 {
            solid_fade(r, &input)?;
        } else if r.alpha < 255 {
            r.alpha += 4;
            if r.alpha > 255 {
                r.alpha = 255;
            }
        }
        brake(r);
        if r.ai[2] == (NUM14 - 60) as f32 {
            return yield_cmd(state, PH9_TAIL, sound(29, center.0, center.1, 20));
        }
        state.phase = PH9_TAIL;
        return Ok(None);
    }
    if a0 == 10.0 && !dead {
        state.extra[0] = B_TEN;
        let r = &mut state.record;
        r.chaseable = 0;
        if r.alpha < 255 {
            r.alpha += 25;
            if r.alpha > 255 {
                r.alpha = 255;
            }
        }
        if r.ai[1] == 0.0 {
            r.ai[1] = (360 * sign(center.0 - pc.0)?) as f32;
        }
        let (dx, dy) = hover_target(r, pc, center, num5);
        fly(r, dx, dy, num4);
        let s = sign(pc.0 - center.0)?;
        face_hover(r, s, true);
        r.ai[2] += 1.0;
        if r.ai[2] >= num3 as f32 {
            let choice = match r.ai[3] as i32 {
                0 | 2 | 3 | 5 | 6 | 7 => 1,
                1 | 4 | 8 => 2,
                _ => 0,
            };
            match choice {
                1 => {
                    set_state(r, 11.0);
                    dash_at(r, pc, center, num7, s);
                }
                2 => set_state(r, 12.0),
                _ => {}
            }
            r.net_update = 1;
        }
        state.phase = PH_END;
        return Ok(None);
    }
    if a0 == 11.0 {
        state.extra[0] = B_DASH;
        let r = &mut state.record;
        r.chaseable = 1;
        r.alpha -= 25;
        if r.alpha < 0 {
            r.alpha = 0;
        }
        return yield_cmd(state, PH_DASH_TAIL, presentation(P_DASH_DUST));
    }
    if a0 == 12.0 {
        state.extra[0] = B_TWELVE;
        let r = &mut state.record;
        r.chaseable = 0;
        if r.alpha < 255 {
            r.alpha += 17;
            if r.alpha > 255 {
                r.alpha = 255;
            }
        }
        brake(r);
        if r.ai[2] == (NUM15 / 2) as f32 {
            return yield_cmd(state, PH12_TAIL, sound(29, center.0, center.1, 20));
        }
        state.phase = PH12_TAIL;
        return Ok(None);
    }
    if a0 == 13.0 {
        state.extra[0] = B_THIRTEEN;
        if a2 == 0.0 {
            return yield_cmd(state, PH13_TAIL, sound(29, center.0, center.1, 20));
        }
        state.phase = PH13_TAIL;
        return Ok(None);
    }
    state.extra[0] = B_NONE;
    state.phase = PH_END;
    Ok(None)
}

/// `Vector2.Distance`: the squared sum in float, the root in double.
fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = a.0 - b.0;
    let dy = a.1 - b.1;
    ((dx * dx + dy * dy) as f64).sqrt() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables(px: f32, py: f32) -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: px, position_y: py, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn duke() -> NpcRecord {
        NpcRecord {
            active: 1,
            npc_type: 370,
            ai_style: 69,
            position_x: 300.0,
            position_y: 300.0,
            width: 150,
            height: 100,
            direction: 1,
            target: 255,
            old_target: 255,
            life: 60000,
            life_max: 60000,
            def_damage: 100,
            def_defense: 50,
            time_left: 750,
            ..NpcRecord::default()
        }
    }

    fn input() -> NpcAiInput {
        NpcAiInput { net_mode: 0, max_tiles_x: 64, max_tiles_y: 64, world_surface: 1000.0, ..NpcAiInput::default() }
    }

    fn with_grid<T>(f: impl FnOnce() -> T) -> T {
        let _g = crate::tile_grid::tests::TEST_GRID_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let mut tiles = std::ptr::null_mut();
        assert_eq!(crate::tile_grid::trs_tile_grid_allocate(64, 64, std::mem::size_of::<crate::tile_grid::TileRecord>() as i32, &mut tiles), 0);
        let solid = [0u8; 512];
        let top = [0u8; 512];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), top.as_ptr(), 512), 0);
        f()
    }

    fn run(record: NpcRecord, input: NpcAiInput, player: (f32, f32)) -> (NpcRecord, Vec<NpcCommand>) {
        with_grid(|| {
            let (ps, ns) = tables(player.0, player.1);
            let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
            let mut rng = UnifiedRandom::new(5);
            let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 69, input, record, ..NpcAiState::default() };
            let mut out = Vec::new();
            let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
            while c.kind != NPC_CMD_DONE {
                out.push(c);
                assert!(out.len() < 16, "runaway pump");
                let h = NpcHostResult { record: state.record, record_changed: 1, ..NpcHostResult::default() };
                c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
            }
            (state.record, out)
        })
    }

    fn kinds(cs: &[NpcCommand]) -> Vec<(u16, i32)> {
        cs.iter().map(|c| (c.kind, c.ints[0])).collect()
    }

    #[test]
    fn first_tick_enters_the_roar_state() {
        let (r, cs) = run(duke(), input(), (500.0, 900.0));
        assert!(cs.is_empty());
        assert_eq!({ r.ai }[0], -1.0, "localAI[0] == 0 starts the spawn roar");
        assert_eq!({ r.ai }[2], 1.0);
        assert_eq!({ r.target }, 0);
        assert_eq!({ r.dont_take_damage }, 1);
        assert_eq!({ r.sprite_direction }, -1);
    }

    #[test]
    fn roar_tick_rings_and_sounds() {
        let mut d = duke();
        d.local_ai[0] = 1.0;
        d.ai = [-1.0, 0.0, 60.0, 0.0];
        d.target = 0;
        let (r, cs) = run(d, input(), (500.0, 900.0));
        assert_eq!(kinds(&cs), vec![(NPC_CMD_PRESENTATION, P_ROAR_RING), (NPC_CMD_SOUND, 29)]);
        assert_eq!({ cs[1].ints }[3], 20);
        assert_eq!({ r.velocity_y }, -2.0);
        assert_eq!({ r.ai }[2], 61.0);
    }

    #[test]
    fn hover_picks_a_dash_when_the_timer_runs_out() {
        let mut d = duke();
        d.local_ai[0] = 1.0;
        d.ai = [0.0, 0.0, 29.0, 0.0];
        d.target = 0;
        let (r, cs) = run(d, input(), (500.0, 900.0));
        assert!(cs.is_empty());
        assert_eq!({ r.ai }[0], 1.0);
        assert_eq!({ r.dont_take_damage }, 0);
        let (vx, vy) = (r.velocity_x, r.velocity_y);
        assert!(((vx * vx + vy * vy).sqrt() - 16.0).abs() < 1e-3);
        // Dash tick: dust presentation, then the tail.
        let (r2, cs2) = run(r, input(), (500.0, 900.0));
        assert_eq!(kinds(&cs2), vec![(NPC_CMD_PRESENTATION, P_DASH_DUST)]);
        assert_eq!({ r2.ai }[2], 1.0);
    }

    #[test]
    fn bubble_state_sounds_and_spawns_sharkrons() {
        let mut d = duke();
        d.local_ai[0] = 1.0;
        d.ai = [2.0, 300.0, 0.0, 0.0];
        d.target = 0;
        let (r, cs) = run(d, input(), (500.0, 900.0));
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SOUND, 29), (NPC_CMD_SOUND, 4), (NPC_CMD_SPAWN_NPC, { cs[2].ints }[0])]);
        assert_eq!({ cs[2].ints }[2], 371);
        assert_eq!({ r.ai }[2], 1.0);
    }

    #[test]
    fn tornado_state_fires_two_projectiles() {
        let mut d = duke();
        d.local_ai[0] = 1.0;
        d.ai = [3.0, 0.0, 60.0, 0.0];
        d.target = 0;
        let (_, cs) = run(d, input(), (500.0, 900.0));
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SOUND, 29), (NPC_CMD_SPAWN_PROJECTILE, 385), (NPC_CMD_SPAWN_PROJECTILE, 385)]);
        assert_eq!({ cs[1].floats }[2], -({ cs[2].floats }[2]));
    }

    #[test]
    fn sharknado_and_teleport_states_run() {
        let mut d = duke();
        d.local_ai[0] = 1.0;
        d.ai = [7.0, 0.0, 0.0, 0.0];
        d.velocity_x = 20.0;
        d.target = 0;
        let (r, cs) = run(d, input(), (500.0, 900.0));
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SOUND, 29), (NPC_CMD_SOUND, 4), (NPC_CMD_SERVICE, S_SHARKNADO)]);
        assert!({ r.velocity_y } != 0.0, "velocity rotates");
        let mut d = duke();
        d.local_ai[0] = 1.0;
        d.ai = [12.0, 0.0, 15.0, 8.0];
        d.target = 0;
        let (r, cs) = run(d, input(), (500.0, 900.0));
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SOUND, 29)]);
        let (cx, cy) = r.center();
        assert_eq!((cx, cy), (510.0 + 300.0, 921.0 - 200.0), "teleported to the far side above the player");
        assert_eq!(({ r.ai }[2], { r.ai }[3]), (16.0, 8.0));
    }

    #[test]
    fn dead_player_makes_it_leave() {
        let mut d = duke();
        d.local_ai[0] = 1.0;
        d.ai = [6.0, 0.0, 3.0, 0.0];
        d.target = 0;
        let input = input();
        let mut ps = tables(500.0, 900.0).0;
        ps[0].dead = 1;
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let r2 = with_grid(|| {
            let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
            let mut rng = UnifiedRandom::new(1);
            let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 69, input, record: d, ..NpcAiState::default() };
            let mut c = advance(&mut state, None, &ctx, &mut rng).unwrap();
            while c.kind != NPC_CMD_DONE {
                let h = NpcHostResult { record: state.record, record_changed: 1, ..NpcHostResult::default() };
                c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
            }
            state.record
        });
        assert_eq!({ r2.ai }[0], 5.0);
        assert_eq!({ r2.time_left }, 10);
        assert_eq!({ r2.despawn_encouraged }, 1);
    }
}
