//! NPC AI style 117, `NPC.AI_117_BloodNautilus` (pristine NPC.cs 47702): the Dreadnautilus (618).
//!
//! Phases:
//!   0  start: localAI[0] init, the ambient dust (`Next(4) == 0` -> presentation 11700) -> 1.
//!   1  targeting (TargetClosest, the dead/far re-target), GetTargetData, then the `ai[0]` switch:
//!        -1 the rise: the dust ring (11701) -> 10, else 10 inline;
//!         0 the hover; its attack pick may play Item170 (11702) -> 90, else 90 inline;
//!         1 the blood blast: Item172 at ai[1] == 89 (11703) -> 20, else 20 inline;
//!         2 the spit: -> 30 inline;  3 the summon: -> 40 inline; other: 90.
//!   10 case -1 after the ring -> 90.
//!   20 case 1 dust (11704 charge / 11705 blast) -> 21.   21 the ai[1] tick -> 90.
//!   30 case 2 charge dust (`Next(4) != 0` -> 11706) -> 33; the volley: small dust (11707) -> 31, else 31 inline.
//!   31 the volley start (`(int)num13 == 0`): kick, burst dust (11708) -> 32, else 33.
//!   32 the projectiles (service 11700, server/single only) -> 33, else 33 inline.
//!   33 the ai[1] tick -> 90.
//!   40 case 3: the glow (`Next(3)`, presentation 11709) -> 41.   41 call for help (service 11701) -> 42.  42 tick -> 90.
//!   90 the attack switch (`num9`), TargetClosest, reflectsProjectiles; done.
//!
//! Ids (all dust bodies run in C# with their own draws, inside `position += netOffset`):
//!   presentation 11700  ambient dust 5 (Dust.NewDustDirect + NextFloat scale).
//!   presentation 11701  the 36-dust ring.
//!   presentation 11702  SoundEngine.PlaySound(SoundID.Item170, Center).
//!   presentation 11703  SoundEngine.PlaySound(SoundID.Item172, Center).
//!   presentation 11704  case 1 charge dusts (dust 16 pair).   11705  case 1 blast dusts (4 x dust 5 pair).
//!   presentation 11706  case 2 charge dusts (dust 16 pair).   11707  case 2 volley dusts (5 x dust 5 pair).
//!   presentation 11708  case 2 burst dusts (20 x dust 5 pair).
//!   presentation 11709  case 3: AddLight(Center, (1, .5, .5) * f0); i1 = 1 also the dust 5.
//!   service 11700       case 2 projectiles: Next(5, 11) x type 814 (NextVector2Square spread, damage 30/25).
//!   service 11701       BloodNautilus_CallForHelp() (draws, tile checks, the 813 projectile).
//! Locals that survive a yield: scratch[0] num9, scratch[1] flag (reflects), scratch_f[0..2] the aimed target centre.

use super::*;
use std::f32::consts::PI;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_AMBIENT_DUST: i32 = npc_family_id(117, 0);
pub const P_RING: i32 = npc_family_id(117, 1);
pub const P_SOUND_170: i32 = npc_family_id(117, 2);
pub const P_SOUND_172: i32 = npc_family_id(117, 3);
pub const P_BLAST_CHARGE: i32 = npc_family_id(117, 4);
pub const P_BLAST_DUST: i32 = npc_family_id(117, 5);
pub const P_SPIT_CHARGE: i32 = npc_family_id(117, 6);
pub const P_SPIT_SMALL: i32 = npc_family_id(117, 7);
pub const P_SPIT_BURST: i32 = npc_family_id(117, 8);
pub const P_GLOW: i32 = npc_family_id(117, 9);
pub const S_SPIT_PROJECTILES: i32 = npc_family_id(117, 0);
pub const S_CALL_FOR_HELP: i32 = npc_family_id(117, 1);

const MOVE_SPEED: f32 = 0.15;
const NUM: f32 = 7.5;
const NUM2: f32 = 60.0;
const NUM3: f32 = 90.0;
const NUM4: f32 = 180.0;
const NUM5: f32 = 90.0;
const NUM6: f32 = 90.0;
const NUM7: i32 = 3;
const NUM8: f32 = 180.0;
const MOUTH_TILT: f32 = 0.47123894;

fn cmd(kind: u16, id: i32, i1: i32) -> NpcCommand {
    let mut c = NpcCommand::new(kind);
    c.ints[0] = id;
    c.ints[1] = i1;
    c
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(Some(c))
}

fn rng_err<T>(r: Result<T, ()>) -> Result<T, i32> {
    r.map_err(|_| NPC_ERR_RNG)
}

fn wrap_angle(mut angle: f32) -> f32 {
    angle %= std::f32::consts::TAU;
    if angle <= -PI {
        angle += std::f32::consts::TAU;
    } else if angle > PI {
        angle -= std::f32::consts::TAU;
    }
    angle
}

/// `Utils.AngleTowards`.
fn angle_towards(cur: f32, target: f32, max: f32) -> f32 {
    let mut cur = wrap_angle(cur);
    let target = wrap_angle(target);
    if cur < target {
        if target - cur > PI {
            cur += PI * 2.0;
        }
    } else if cur - target > PI {
        cur -= PI * 2.0;
    }
    cur += (target - cur).clamp(-max, max);
    wrap_angle(cur)
}

/// `Utils.AngleLerp`.
fn angle_lerp(cur: f32, target: f32, amount: f32) -> f32 {
    let lerp = |a: f32, b: f32| a + (b - a) * amount;
    let angle = if target < cur {
        let n = target + PI * 2.0;
        if n - cur > cur - target {
            lerp(cur, target)
        } else {
            lerp(cur, n)
        }
    } else if !(target > cur) {
        return cur;
    } else {
        let n = target - PI * 2.0;
        if target - cur > cur - n {
            lerp(cur, n)
        } else {
            lerp(cur, target)
        }
    };
    wrap_angle(angle)
}

fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// `Vector2.Normalize`.
fn normalize(x: f32, y: f32) -> (f32, f32) {
    xna_normalize(x, y)
}

/// `Center` with `position += netOffset` in effect.
fn net_center(r: &NpcRecord) -> (f32, f32) {
    (r.position_x + r.net_offset_x + r.width as f32 / 2.0, r.position_y + r.net_offset_y + r.height as f32 / 2.0)
}

/// `BloodNautilus_GetMouthPositionAndRotation`: the mouth direction (the position is only used by host dust).
fn mouth_direction(r: &NpcRecord) -> (f32, f32) {
    let mut num = r.rotation + MOUTH_TILT * r.sprite_direction as f32;
    if r.sprite_direction == -1 {
        num += PI;
    }
    ((num as f64).cos() as f32, (num as f64).sin() as f32)
}

/// `NPC.SimpleFlyMovement`.
fn simple_fly_movement(r: &mut NpcRecord, dx: f32, dy: f32, speed: f32) {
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

/// `GetTargetData().Center` (the default target is at the origin).
fn aimed_target_center(r: &NpcRecord, ctx: &NpcContext) -> Result<(f32, f32), i32> {
    if !has_valid_target(r, ctx) {
        return Ok((0.0, 0.0));
    }
    if ctx.input.uses_new_targeting != 0 && r.has_npc_target() {
        let n = ctx.npc(r.translated_target_index()).ok_or(NPC_ERR_TABLE)?;
        return Ok((n.position_x + n.width as f32 / 2.0, n.position_y + n.height as f32 / 2.0));
    }
    let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    Ok(p.center())
}

/// The facing block shared by cases 0 and 2: `direction`, the aim angle, and the sprite flip.
fn face_and_aim(r: &mut NpcRecord, tx: f32, ty: f32, away: bool) -> f32 {
    let (cx, cy) = r.center();
    let (dx, dy) = if away { normalize(cx - tx, cy - ty) } else { normalize(tx - cx, ty - cy) };
    let mut angle = to_rotation(dx, dy) - MOUTH_TILT * r.sprite_direction as f32;
    if r.sprite_direction == -1 {
        angle += PI;
    }
    angle
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == 0) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    loop {
        if let Some(c) = step(state, ctx, rng)? {
            return Ok(c);
        }
    }
}

fn step(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            state.scratch[0] = -1;
            state.scratch[1] = 0;
            let r = &mut state.record;
            if r.local_ai[0] == 0.0 {
                r.local_ai[0] = 1.0;
                r.alpha = 255;
                if input.net_mode != 1 {
                    r.ai[0] = -1.0;
                    r.net_update = 1;
                }
            }
            if r.ai[0] != -1.0 && rng_err(rng.next_max(4))? == 0 {
                return wait(state, 1, cmd(NPC_CMD_PRESENTATION, P_AMBIENT_DUST, 0));
            }
            state.phase = 1;
        }
        1 => {
            if state.record.target == 255 {
                target_closest(&mut state.record, ctx, true)?;
                state.record.ai[2] = state.record.direction as f32;
            }
            {
                let r = &state.record;
                let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
                let (pcx, pcy) = p.center();
                let (cx, cy) = r.center();
                if p.dead != 0 || length(pcx - cx, pcy - cy) > 2000.0 {
                    target_closest(&mut state.record, ctx, true)?;
                }
            }
            let (mut tx, mut ty) = aimed_target_center(&state.record, ctx)?;
            if input.day_time != 0 || input.blood_moon == 0 {
                tx = 0.0;
                ty = 0.0;
            }
            state.scratch_f[0] = tx;
            state.scratch_f[1] = ty;
            let r = &mut state.record;
            match r.ai[0] as i32 {
                -1 => {
                    r.velocity_x *= 0.98;
                    r.velocity_y *= 0.98;
                    let (cx, _) = r.center();
                    let d = tx - cx;
                    let num17 = if d > 0.0 { 1 } else if d < 0.0 { -1 } else { 0 };
                    if d.is_nan() {
                        return Err(NPC_ERR_BAD_STATE); // Math.Sign(NaN) throws
                    }
                    if num17 != 0 {
                        r.direction = num17;
                        r.sprite_direction = -r.direction;
                    }
                    if r.local_ai[1] == 0.0 && r.alpha < 100 {
                        r.local_ai[1] = 1.0;
                        return wait(state, 10, cmd(NPC_CMD_PRESENTATION, P_RING, 0));
                    }
                    state.phase = 10;
                }
                0 => {
                    let (cx, cy) = r.center();
                    let (dx, dy) = (tx + (0.0 - r.ai[2]) * 300.0, ty + -200.0);
                    if length(dx - cx, dy - cy) > 50.0 {
                        let (nx, ny) = normalize(dx - cx, dy - cy);
                        simple_fly_movement(r, nx * NUM, ny * NUM, MOVE_SPEED);
                    }
                    r.direction = if cx < tx { 1 } else { -1 };
                    let mut num15 = face_and_aim(r, tx, ty, false);
                    if r.sprite_direction != r.direction {
                        r.sprite_direction = r.direction;
                        r.rotation = 0.0 - r.rotation;
                        num15 = 0.0 - num15;
                    }
                    r.rotation = angle_towards(r.rotation, num15, 0.02);
                    r.ai[1] += 1.0;
                    if r.ai[1] > NUM2 {
                        let num16 = r.ai[3] as i32;
                        if num16 % 7 == 3 {
                            state.scratch[0] = 3;
                        } else {
                            state.scratch[0] = if num16 % 2 == 0 { 2 } else { 1 };
                            return wait(state, 90, cmd(NPC_CMD_PRESENTATION, P_SOUND_170, 0));
                        }
                    }
                    state.phase = 90;
                }
                1 => {
                    if r.ai[1] < NUM3 && r.ai[1] == NUM3 - 1.0 {
                        return wait(state, 20, cmd(NPC_CMD_PRESENTATION, P_SOUND_172, 0));
                    }
                    state.phase = 20;
                }
                2 => state.phase = 30,
                3 => state.phase = 40,
                _ => state.phase = 90,
            }
        }
        10 => {
            let solid = {
                let r = &state.record;
                if r.ai[2] > 5.0 {
                    Some(solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)?)
                } else {
                    None
                }
            };
            let r = &mut state.record;
            if let Some(solid) = solid {
                r.velocity_y = -2.5;
                r.alpha -= 10;
                if solid {
                    r.alpha += 15;
                    if r.alpha > 150 {
                        r.alpha = 150;
                    }
                }
                if r.alpha < 0 {
                    r.alpha = 0;
                }
            }
            r.ai[2] += 1.0;
            if r.ai[2] >= 50.0 {
                r.ai = [0.0; 4];
                r.net_update = 1;
            }
            state.phase = 90;
        }
        20 => {
            let (tx, ty) = (state.scratch_f[0], state.scratch_f[1]);
            let r = &mut state.record;
            let (cx, _) = r.center();
            r.direction = if !(cx < tx) { 1 } else { -1 };
            let mut num20 = face_and_aim(r, tx, ty, true);
            let flag2 = r.ai[1] < NUM3;
            if (r.sprite_direction != r.direction) & flag2 {
                r.sprite_direction = r.direction;
                r.rotation = 0.0 - r.rotation;
                num20 = 0.0 - num20;
            }
            if r.ai[1] < NUM3 {
                state.scratch[1] = 1;
                r.velocity_x *= 0.95;
                r.velocity_y *= 0.95;
                r.rotation = angle_lerp(r.rotation, num20, 0.02);
                return wait(state, 21, cmd(NPC_CMD_PRESENTATION, P_BLAST_CHARGE, 0));
            } else if r.ai[1] < NUM3 + NUM4 {
                r.rotation = angle_lerp(r.rotation, num20, 0.05);
                let (mx, my) = mouth_direction(r);
                let (cx, cy) = net_center(r);
                if length(cx - tx, cy - ty) > 150.0 {
                    let (nx, ny) = normalize(tx - cx, ty - cy);
                    r.velocity_x = mx * -16.0 + nx * 1.5;
                    r.velocity_y = my * -16.0 + ny * 1.5;
                }
                return wait(state, 21, cmd(NPC_CMD_PRESENTATION, P_BLAST_DUST, 0));
            }
            state.phase = 21;
        }
        21 => {
            let r = &mut state.record;
            r.ai[1] += 1.0;
            if r.ai[1] >= NUM3 + NUM4 {
                state.scratch[0] = 0;
            }
            state.phase = 90;
        }
        30 => {
            let (tx, ty) = (state.scratch_f[0], state.scratch_f[1]);
            let r = &mut state.record;
            let (cx, _) = r.center();
            r.direction = if cx < tx { 1 } else { -1 };
            let mut num12 = face_and_aim(r, tx, ty, false);
            if r.sprite_direction != r.direction {
                r.sprite_direction = r.direction;
                r.rotation = 0.0 - r.rotation;
                num12 = 0.0 - num12;
            }
            r.rotation = angle_lerp(r.rotation, num12, 0.2);
            if r.ai[1] < NUM5 {
                r.velocity_x *= 0.95;
                r.velocity_y *= 0.95;
                if rng_err(rng.next_max(4))? != 0 {
                    return wait(state, 33, cmd(NPC_CMD_PRESENTATION, P_SPIT_CHARGE, 0));
                }
                state.phase = 33;
            } else if r.ai[1] < NUM5 + NUM6 {
                r.velocity_x *= 0.9;
                r.velocity_y *= 0.9;
                let period = NUM6 / NUM7 as f32;
                let num13 = (r.ai[1] - NUM5) % period;
                state.scratch_f[2] = num13;
                if num13 < period * 0.8 {
                    return wait(state, 31, cmd(NPC_CMD_PRESENTATION, P_SPIT_SMALL, 0));
                }
                state.phase = 31;
            } else {
                state.phase = 33;
            }
        }
        31 => {
            let r = &mut state.record;
            if state.scratch_f[2] as i32 == 0 {
                let (mx, my) = mouth_direction(r);
                r.velocity_x += mx * -8.0;
                r.velocity_y += my * -8.0;
                return wait(state, 32, cmd(NPC_CMD_PRESENTATION, P_SPIT_BURST, 0));
            }
            state.phase = 33;
        }
        32 => {
            if input.net_mode != 1 {
                return wait(state, 33, cmd(NPC_CMD_SERVICE, S_SPIT_PROJECTILES, 0));
            }
            state.phase = 33;
        }
        33 => {
            let r = &mut state.record;
            r.ai[1] += 1.0;
            if r.ai[1] >= NUM5 + NUM6 {
                state.scratch[0] = 0;
            }
            state.phase = 90;
        }
        40 => {
            let tx = state.scratch_f[0];
            let r = &mut state.record;
            let (cx, _) = r.center();
            r.direction = if cx < tx { 1 } else { -1 };
            r.sprite_direction = r.direction;
            if r.ai[1] < NUM8 {
                let num10 = (1.0 - r.ai[1] / NUM8 * 1.5).clamp(0.0, 1.0);
                let _ = num10; // velocity = Lerp(velocity, (0, -1.5 * num10), 0.03) is overwritten by Vector2.Zero
                r.velocity_x = 0.0;
                r.velocity_y = 0.0;
                r.rotation = angle_lerp(r.rotation, 0.0, 0.02);
                let t = r.ai[1] / NUM8;
                let num11 = ((t - 0.0) / (0.5 - 0.0)) * ((t - 1.0) / (0.5 - 1.0));
                let dust = rng_err(rng.next_max(3))? != 0;
                let mut c = cmd(NPC_CMD_PRESENTATION, P_GLOW, dust as i32);
                c.floats[0] = num11;
                return wait(state, 41, c);
            }
            state.phase = 41;
        }
        41 => {
            let a = state.record.ai[1];
            if a == 10.0 || a == 20.0 || a == 30.0 {
                return wait(state, 42, cmd(NPC_CMD_SERVICE, S_CALL_FOR_HELP, 0));
            }
            state.phase = 42;
        }
        42 => {
            let r = &mut state.record;
            r.ai[1] += 1.0;
            if r.ai[1] >= NUM8 {
                state.scratch[0] = 0;
            }
            state.phase = 90;
        }
        90 => {
            let num9 = state.scratch[0];
            if num9 != -1 {
                {
                    let r = &mut state.record;
                    r.ai[0] = num9 as f32;
                    r.ai[1] = 0.0;
                    r.ai[2] = 0.0;
                    r.net_update = 1;
                }
                target_closest(&mut state.record, ctx, true)?;
                let r = &mut state.record;
                if num9 == 0 {
                    r.ai[2] = r.direction as f32;
                } else {
                    r.ai[3] += 1.0;
                }
            }
            state.record.reflects_projectiles = state.scratch[1] as u8;
            state.phase = 99;
            state.waiting = NPC_CMD_DONE;
            return Ok(Some(NpcCommand::new(NPC_CMD_DONE)));
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(record: NpcRecord, input: NpcAiInput) -> (NpcRecord, Vec<(u16, i32)>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 1500.0, position_y: 900.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(11);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 117, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push((c.kind, c.ints[0]));
            assert!(out.len() < 32);
            let h = NpcHostResult { record: state.record, ..NpcHostResult::default() };
            c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    fn nautilus() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 618, ai_style: 117, position_x: 1000.0, position_y: 1000.0, width: 100, height: 100, target: 255, old_target: 255, direction: 1, sprite_direction: 1, life: 100, life_max: 100, ..NpcRecord::default() }
    }

    fn night_blood_moon() -> NpcAiInput {
        NpcAiInput { blood_moon: 1, ..NpcAiInput::default() }
    }

    #[test]
    fn first_tick_initialises_and_rises() {
        let (r, _cs) = run(nautilus(), night_blood_moon());
        assert_eq!({ r.local_ai }[0], 1.0);
        assert_eq!({ r.ai }[0], -1.0);
        assert_eq!({ r.target }, 0);
        assert_eq!({ r.ai }[2], 2.0, "ai[2] = direction (1), then the rise counts once");
        assert_eq!({ r.direction }, 1);
        assert_eq!({ r.sprite_direction }, -1);
    }

    #[test]
    fn hover_picks_an_attack_after_the_timer() {
        let mut n = nautilus();
        n.local_ai[0] = 1.0;
        n.target = 0;
        n.ai = [0.0, 60.0, 1.0, 0.0];
        let (r, cs) = run(n, night_blood_moon());
        assert!(cs.contains(&(NPC_CMD_PRESENTATION, P_SOUND_170)));
        assert_eq!({ r.ai }[0], 2.0);
        assert_eq!({ r.ai }[3], 1.0);
        assert!(r.velocity_x != 0.0 || r.velocity_y != 0.0);
    }

    #[test]
    fn spit_volley_kicks_and_spawns() {
        let mut n = nautilus();
        n.local_ai[0] = 1.0;
        n.target = 0;
        n.ai = [2.0, 90.0, 0.0, 1.0];
        let (r, cs) = run(n, night_blood_moon());
        assert!(cs.contains(&(NPC_CMD_PRESENTATION, P_SPIT_BURST)));
        assert!(cs.contains(&(NPC_CMD_SERVICE, S_SPIT_PROJECTILES)));
        assert_eq!({ r.ai }[1], 91.0);
    }

    #[test]
    fn summon_calls_for_help_and_blast_reflects() {
        let mut n = nautilus();
        n.local_ai[0] = 1.0;
        n.target = 0;
        n.ai = [3.0, 10.0, 0.0, 3.0];
        let (r, cs) = run(n, night_blood_moon());
        assert!(cs.contains(&(NPC_CMD_SERVICE, S_CALL_FOR_HELP)));
        assert_eq!(({ r.velocity_x }, { r.velocity_y }), (0.0, 0.0));
        let mut n = nautilus();
        n.local_ai[0] = 1.0;
        n.target = 0;
        n.ai = [1.0, 89.0, 0.0, 1.0];
        let (r, cs) = run(n, night_blood_moon());
        assert_eq!(cs.iter().filter(|c| c.1 == P_SOUND_172 || c.1 == P_BLAST_CHARGE).count(), 2);
        assert_eq!(r.reflects_projectiles, 1);
    }
}
