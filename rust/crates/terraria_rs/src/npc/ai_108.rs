//! NPC AI style 108, `NPC.AI_108_DivingFlyer` (pristine NPC.cs 66211): the Old One's Army wyverns (558..560) and
//! kobold gliders (574, 575), plus any other type routed to the style (generic constants).
//!
//! Phases:
//!   0  start: `rotation = velocity.ToRotation()`, then service 10800 (TargetClosestOldOnesInvasion + GetTargetData) -> 1.
//!   1  target centre into scratch_f[0..2]; portal fade-in (flag5): `localAI[0] == 0` alpha 255, `localAI[0] == 30`
//!      presentation 10800 (portal sound) -> 2.
//!   2  fade-in: `localAI[0]++`, alpha; presentation 10801 (the spawn dust loop with its draws) when it has iterations -> 3.
//!   3  flock push (flag4, over the peer table), sprite direction, rotation wrap; then per `ai[0]`:
//!        0: service 10801 (knockback multiplier) -> 4;  1: dive wind-up (presentation 10802 at ai[1] == num5) -> 5;
//!        2: dive (presentation 10803, the kobold ignite loop, at ai[1] >= 20) -> 6;  4: recover -> 7.
//!   4  `ai[0] == 0`: approach / start the dive -> 7.
//!   5  `ai[0] == 1`: launch with the two native draws -> 7.
//!   6  `ai[0] == 2`: steer / end the dive / hit a wall -> 7.
//!   7  presentation 10804: the tracked-sound position updates (writes localAI[1], localAI[2]) -> 8.
//!   8  proximity trigger; `ai[0] == 3` grows the hitbox and asks service 10802 (damage) -> 9.
//!   9  damage, alpha; kobold explosion dust/gore (presentation 10805) on ai[1] == 0 -> 10.
//!  10  `ai[1]++`; at 3 presentation 10806 (Item14 sound, life 0, HitEffect, active false) -> done.
//!
//! Ids (style 108 block):
//!   presentation 10800  `SoundEngine.PlayTrackedSound(DD2_EtherianPortalSpawnEnemy, Center)`.
//!   presentation 10801  the spawn dust loop: i1 = iterations, i2 = maxValue (draws in C#).
//!   presentation 10802  dive sounds per type, into localAI[1] / localAI[2] (the wyvern's `Next(5)` draw in C#).
//!   presentation 10803  kobold ignite loop: start it into localAI[2] or move it.
//!   presentation 10804  tracked-sound bookkeeping at the end of the tick.
//!   presentation 10805  the kobold explosion dust and gore (draws in C#).
//!   presentation 10806  `PlaySound(Item14, position)`, `life = 0`, `HitEffect()`, `active = false`.
//!   service 10800       TargetClosestOldOnesInvasion, then GetTargetData().Center: float_value = X, int_value = Y bits.
//!   service 10801       float_value = GetKnockbackMultiplier_ScaledByDifficulty(f0).
//!   service 10802       int_value = GetAttackDamage_ScaledByDifficulty(f0).
//! Scratch: scratch_f[0], scratch_f[1] = the target centre (live for the whole call).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_PORTAL_SOUND: i32 = npc_family_id(108, 0);
pub const P_SPAWN_DUST: i32 = npc_family_id(108, 1);
pub const P_DIVE_SOUND: i32 = npc_family_id(108, 2);
pub const P_IGNITE_LOOP: i32 = npc_family_id(108, 3);
pub const P_TRACK_SOUNDS: i32 = npc_family_id(108, 4);
pub const P_EXPLODE_DUST: i32 = npc_family_id(108, 5);
pub const P_DIE: i32 = npc_family_id(108, 6);
pub const S_TARGET: i32 = npc_family_id(108, 0);
pub const S_KNOCKBACK: i32 = npc_family_id(108, 1);
pub const S_DAMAGE: i32 = npc_family_id(108, 2);

const PI: f32 = std::f32::consts::PI;
const PH_DONE: u16 = 99;

/// The per-type constants of the method's prologue.
#[derive(Clone, Copy, Debug)]
struct Consts {
    kb: f32,
    num: f32,
    num2: f32,
    num3: f32,
    num4: f32,
    num5: f32,
    num6: f32,
    num7: i32,
    num8: f32,
    num9: f32,
    num10: f32,
    num11: f32,
    num12: f32,
    num13: f32,
    flag: bool,
    flag2: bool,
    num14: i32,
    flag3: bool,
    flag4: bool,
    num15: f32,
    num16: f32,
    flag5: bool,
}

fn consts(t: i32) -> Consts {
    let mut c = Consts {
        kb: 0.4,
        num: 10.0,
        num2: 200.0,
        num3: 750.0,
        num4: 30.0,
        num5: 30.0,
        num6: 0.95,
        num7: 50,
        num8: 14.0,
        num9: 30.0,
        num10: 100.0,
        num11: 20.0,
        num12: 0.0,
        num13: 7.0,
        flag: true,
        flag2: true,
        num14: 120,
        flag3: false,
        flag4: false,
        num15: 0.05,
        num16: 0.0,
        flag5: false,
    };
    match t {
        558 | 559 | 560 => {
            c.flag4 = true;
            c.kb = match t {
                559 => 0.5,
                560 => 0.2,
                _ => 0.7,
            };
            c.num = 3.0;
            c.num2 = 400.0;
            c.num3 = 500.0;
            c.num4 = 90.0;
            c.num5 = 20.0;
            c.num6 = 0.95;
            c.num7 = 0;
            c.num8 = 8.0;
            c.num9 = 30.0;
            c.num10 = 150.0;
            c.num11 = 60.0;
            c.num12 = 0.05;
            c.num13 = 6.0;
            c.flag2 = false;
            c.flag5 = true;
        }
        574 | 575 => {
            c.flag4 = true;
            c.kb = if t == 575 { 0.4 } else { 0.6 };
            c.num = 4.0;
            c.num2 = 400.0;
            c.num3 = 500.0;
            c.num4 = 90.0;
            c.num5 = 30.0;
            c.num6 = 0.95;
            c.num7 = 3;
            c.num8 = 8.0;
            c.num9 = 30.0;
            c.num10 = 150.0;
            c.num11 = 10.0;
            c.num12 = 0.05;
            c.num13 = 0.0;
            c.num16 = -0.1;
            c.flag3 = true;
            c.flag5 = true;
        }
        _ => {}
    }
    // `num12 *= num11` (after the prologue; only the dive reads it).
    c.num12 *= c.num11;
    c
}

fn is_kobold(t: i32) -> bool {
    t == 574 || t == 575
}
fn is_wyvern(t: i32) -> bool {
    matches!(t, 558 | 559 | 560)
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = phase;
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

fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

fn draw_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| NPC_ERR_RNG)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let mut host = host.copied();
    if host.is_none() != (state.phase == 0) {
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

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let k = consts(state.record.npc_type);
    match state.phase {
        0 => {
            let r = &mut state.record;
            r.rotation = to_rotation(r.velocity_x, r.velocity_y);
            wait(state, 1, service(S_TARGET))
        }
        1 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            state.scratch_f[0] = h.float_value;
            state.scratch_f[1] = f32::from_bits(h.int_value as u32);
            if k.flag5 {
                let r = &mut state.record;
                if r.local_ai[0] == 0.0 {
                    r.alpha = 255;
                }
                if r.local_ai[0] == 30.0 {
                    return wait(state, 2, presentation(P_PORTAL_SOUND));
                }
            }
            state.phase = 2;
            Ok(None)
        }
        2 => {
            state.phase = 3;
            if k.flag5 && state.record.local_ai[0] < 60.0 {
                let r = &mut state.record;
                r.local_ai[0] += 1.0;
                r.alpha -= 5;
                if r.alpha < 0 {
                    r.alpha = 0;
                }
                let num17 = r.local_ai[0] as i32 / 10;
                let max_value = if r.npc_type == 576 || r.npc_type == 577 { 1 } else { 5 };
                if num17 > 0 {
                    let mut c = presentation(P_SPAWN_DUST);
                    c.ints[1] = num17;
                    c.ints[2] = max_value;
                    return wait(state, 3, c);
                }
            }
            Ok(None)
        }
        3 => {
            flock(&mut state.record, ctx, &k);
            let r = &mut state.record;
            if r.velocity_x != 0.0 && !r.velocity_x.is_nan() {
                r.sprite_direction = if r.velocity_x > 0.0 { -1 } else { 1 };
            }
            if r.rotation < -PI / 2.0 {
                r.rotation += PI;
            }
            if r.rotation > PI / 2.0 {
                r.rotation -= PI;
            }
            let a0 = r.ai[0];
            if a0 == 0.0 {
                let mut c = service(S_KNOCKBACK);
                c.floats[0] = k.kb;
                wait(state, 4, c)
            } else if a0 == 1.0 {
                r.knock_back_resist = 0.0;
                r.velocity_x *= k.num6;
                r.velocity_y *= k.num6;
                r.velocity_y += k.num16;
                r.ai[1] += 1.0;
                if r.ai[1] == k.num5 && (is_wyvern(r.npc_type) || is_kobold(r.npc_type)) {
                    return wait(state, 5, presentation(P_DIVE_SOUND));
                }
                state.phase = 5;
                Ok(None)
            } else if a0 == 2.0 {
                if r.ai[1] >= 20.0 && is_kobold(r.npc_type) {
                    return wait(state, 6, presentation(P_IGNITE_LOOP));
                }
                state.phase = 6;
                Ok(None)
            } else {
                if a0 == 4.0 {
                    r.ai[1] -= 3.0;
                    if r.ai[1] <= 0.0 {
                        r.ai[0] = 0.0;
                        r.ai[1] = 0.0;
                        r.net_update = 1;
                    }
                    r.velocity_x *= 0.95;
                    r.velocity_y *= 0.95;
                }
                state.phase = 7;
                Ok(None)
            }
        }
        4 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            let (tx, ty) = (state.scratch_f[0], state.scratch_f[1]);
            approach(&mut state.record, &k, h.float_value, tx, ty)?;
            state.phase = 7;
            Ok(None)
        }
        5 => {
            host.take();
            let r = &mut state.record;
            if r.ai[1] >= k.num5 {
                r.ai[0] = 2.0;
                r.ai[1] = 0.0;
                r.net_update = 1;
                let dx = draw_range(rng, -k.num7, k.num7 + 1)?;
                let dy = draw_range(rng, -k.num7, k.num7 + 1)?;
                let x = r.ai[2] + dx as f32 * 0.04;
                let y = r.ai[3] + dy as f32 * 0.04;
                let (nx, ny) = xna_normalize(x, y);
                r.velocity_x = nx * k.num8;
                r.velocity_y = ny * k.num8;
            }
            state.phase = 7;
            Ok(None)
        }
        6 => {
            host.take();
            let (tx, ty) = (state.scratch_f[0], state.scratch_f[1]);
            dive(&mut state.record, &k, tx, ty, ctx)?;
            state.phase = 7;
            Ok(None)
        }
        7 => wait(state, 8, presentation(P_TRACK_SOUNDS)),
        8 => {
            host.take();
            let (tx, ty) = (state.scratch_f[0], state.scratch_f[1]);
            let r = &mut state.record;
            let (cx, cy) = r.center();
            if k.flag2 && r.ai[0] != 3.0 && len(cx - tx, cy - ty) < 64.0 {
                r.ai[0] = 3.0;
                r.ai[1] = 0.0;
                r.ai[2] = 0.0;
                r.ai[3] = 0.0;
                r.net_update = 1;
            }
            if r.ai[0] != 3.0 {
                return finish(state);
            }
            r.position_x = cx;
            r.position_y = cy;
            r.width = 192;
            r.height = 192;
            r.position_x -= (r.width / 2) as f32;
            r.position_y -= (r.height / 2) as f32;
            r.velocity_x = 0.0;
            r.velocity_y = 0.0;
            let mut c = service(S_DAMAGE);
            c.floats[0] = 80.0;
            wait(state, 9, c)
        }
        9 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            let r = &mut state.record;
            r.damage = h.int_value;
            r.alpha = 255;
            if r.ai[1] == 0.0 && is_kobold(r.npc_type) {
                return wait(state, 10, presentation(P_EXPLODE_DUST));
            }
            state.phase = 10;
            Ok(None)
        }
        10 => {
            host.take();
            let r = &mut state.record;
            r.ai[1] += 1.0;
            if r.ai[1] >= 3.0 {
                return wait(state, 11, presentation(P_DIE));
            }
            finish(state)
        }
        11 => {
            host.take();
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn finish(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

/// The flag4 loop over `Main.npc` (the peer table).
fn flock(r: &mut NpcRecord, ctx: &NpcContext, k: &Consts) {
    if !k.flag4 {
        return;
    }
    let me = r.who_am_i;
    for (j, n) in ctx.npcs.iter().enumerate() {
        if j as i32 != me && n.active != 0 && n.npc_type == r.npc_type && (r.position_x - n.position_x).abs() + (r.position_y - n.position_y).abs() < r.width as f32 {
            if r.position_x < n.position_x {
                r.velocity_x -= k.num15;
            } else {
                r.velocity_x += k.num15;
            }
            if r.position_y < n.position_y {
                r.velocity_y -= k.num15;
            } else {
                r.velocity_y += k.num15;
            }
        }
    }
}

/// `ai[0] == 0`.
fn approach(r: &mut NpcRecord, k: &Consts, kb: f32, tx: f32, ty: f32) -> Result<(), i32> {
    r.knock_back_resist = kb;
    let num19 = k.num;
    let (cx, cy) = r.center();
    let (vx, vy) = (tx - cx, ty - cy);
    let (v2x, v2y) = (vx - 0.0 * k.num2, vy - k.num2);
    let num20 = len(vx, vy);
    let (nx, ny) = xna_normalize(vx, vy);
    let (vx, vy) = (nx * num19, ny * num19);
    let (n2x, n2y) = xna_normalize(v2x, v2y);
    let (v2x, v2y) = (n2x * num19, n2y * num19);
    let mut flag6 = can_hit_points(cx, cy, 1, 1, tx, ty, 1, 1)?;
    if r.ai[3] >= k.num14 as f32 {
        flag6 = true;
    }
    let num21 = 8.0f32;
    flag6 = flag6 && to_rotation(vx, vy) > PI / num21 && to_rotation(vx, vy) < PI - PI / num21;
    if num20 > k.num3 || !flag6 {
        r.velocity_x = (r.velocity_x * (k.num4 - 1.0) + v2x) / k.num4;
        r.velocity_y = (r.velocity_y * (k.num4 - 1.0) + v2y) / k.num4;
        if ty < r.center().1 {
            r.velocity_y -= 0.2;
            if r.velocity_y < -10.0 {
                r.velocity_y = -10.0;
            }
        }
        if !flag6 {
            r.ai[3] += 1.0;
            if r.ai[3] == k.num14 as f32 {
                r.net_update = 1;
            }
        } else {
            r.ai[3] = 0.0;
        }
    } else {
        r.ai[0] = 1.0;
        r.ai[2] = vx;
        r.ai[3] = vy;
        r.net_update = 1;
    }
    Ok(())
}

/// `ai[0] == 2` after the ignite-loop host call.
fn dive(r: &mut NpcRecord, k: &Consts, tx: f32, ty: f32, ctx: &NpcContext) -> Result<(), i32> {
    r.knock_back_resist = 0.0;
    let num22 = k.num9;
    r.ai[1] += 1.0;
    let (cx, cy) = r.center();
    let mut flag7 = len(cx - tx, cy - ty) > k.num10 && cy > ty;
    if k.flag3 {
        flag7 = false;
    }
    if ((r.ai[1] >= num22) & flag7) || len(r.velocity_x, r.velocity_y) < k.num13 {
        r.ai[0] = 0.0;
        r.ai[1] = 0.0;
        r.ai[2] = 0.0;
        r.ai[3] = 0.0;
        r.velocity_x = fna_div(r.velocity_x, 2.0);
        r.velocity_y = fna_div(r.velocity_y, 2.0);
        r.net_update = 1;
        if k.flag {
            r.ai[1] = 45.0;
            r.ai[0] = 4.0;
        }
    } else {
        let (mut v4x, mut v4y) = xna_normalize(tx - cx, ty - cy);
        if v4x.is_nan() || v4y.is_nan() {
            v4x = r.direction as f32;
            v4y = 0.0;
        }
        let speed = len(r.velocity_x, r.velocity_y) + k.num12;
        let nx = r.velocity_x * (k.num11 - 1.0) + v4x * speed;
        let ny = r.velocity_y * (k.num11 - 1.0) + v4y * speed;
        r.velocity_x = fna_div(nx, k.num11);
        r.velocity_y = fna_div(ny, k.num11);
    }
    if k.flag2 && solid_collision(r.position_x, r.position_y, r.width, r.height, false, ctx.input)? {
        r.ai[0] = 3.0;
        r.ai[1] = 0.0;
        r.ai[2] = 0.0;
        r.ai[3] = 0.0;
        r.net_update = 1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 900.0, position_y: 300.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn flyer(t: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: t, ai_style: 108, width: 40, height: 40, scale: 1.0, position_x: 600.0, position_y: 300.0, velocity_x: 2.0, velocity_y: 1.0, life: 100, life_max: 100, direction: 1, target: 0, ..NpcRecord::default() }
    }

    /// Drive one call; `answer` gives the host result per (kind, id). Returns the commands seen, or the error.
    fn drive(state: &mut NpcAiState, rng: &mut UnifiedRandom, answer: impl Fn(u16, i32) -> NpcHostResult) -> Result<Vec<(u16, i32)>, i32> {
        let (ps, ns) = world();
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut seen = vec![];
        let mut c = advance(state, None, &ctx, rng)?;
        while c.kind != NPC_CMD_DONE {
            seen.push((c.kind, c.ints[0]));
            let mut h = answer(c.kind, c.ints[0]);
            h.record = state.record;
            c = advance(state, Some(&h), &ctx, rng)?;
            assert!(seen.len() < 20);
        }
        Ok(seen)
    }

    fn target_at(x: f32, y: f32) -> impl Fn(u16, i32) -> NpcHostResult {
        move |kind, id| match (kind, id) {
            (NPC_CMD_SERVICE, S_TARGET) => NpcHostResult { float_value: x, int_value: y.to_bits() as i32, ..NpcHostResult::default() },
            (NPC_CMD_SERVICE, S_KNOCKBACK) => NpcHostResult { float_value: 0.5, ..NpcHostResult::default() },
            (NPC_CMD_SERVICE, S_DAMAGE) => NpcHostResult { int_value: 80, ..NpcHostResult::default() },
            _ => NpcHostResult::default(),
        }
    }

    #[test]
    fn wyvern_windup_launches_with_two_draws() {
        let mut r = flyer(558);
        r.ai[0] = 1.0;
        r.ai[1] = 19.0;
        r.ai[2] = 3.0;
        r.ai[3] = 0.0;
        r.local_ai[0] = 60.0;
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 108, record: r, ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(5);
        let seen = drive(&mut state, &mut rng, target_at(900.0, 320.0)).unwrap();
        assert_eq!(seen[0], (NPC_CMD_SERVICE, S_TARGET));
        assert!(seen.contains(&(NPC_CMD_PRESENTATION, P_DIVE_SOUND)));
        assert_eq!(*seen.last().unwrap(), (NPC_CMD_PRESENTATION, P_TRACK_SOUNDS));
        let r = state.record;
        assert_eq!({ r.ai }[0], 2.0);
        assert!((len(r.velocity_x, r.velocity_y) - 8.0).abs() < 1e-4);
        // num7 = 0: Next(0, 1) twice.
        let mut reference = UnifiedRandom::new(5);
        reference.next_range(0, 1).unwrap();
        reference.next_range(0, 1).unwrap();
        assert_eq!(NpcRng::from_rng(&rng), NpcRng::from_rng(&reference));
    }

    #[test]
    fn spawn_fade_in_and_dive_recovery() {
        let mut r = flyer(558);
        r.local_ai[0] = 30.0;
        r.ai[0] = 2.0;
        r.velocity_x = 0.0;
        r.velocity_y = 0.0;
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 108, record: r, ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(1);
        // The wyvern dive needs no tile probe (flag2 false), so this runs without a grid.
        let seen = drive(&mut state, &mut rng, target_at(900.0, 320.0)).unwrap();
        assert!(seen.contains(&(NPC_CMD_PRESENTATION, P_PORTAL_SOUND)));
        assert!(seen.contains(&(NPC_CMD_PRESENTATION, P_SPAWN_DUST)));
        let r = state.record;
        assert_eq!({ r.local_ai }[0], 31.0);
        // Speed 0 < num13 (6): the dive ends into the recovery state.
        assert_eq!(({ r.ai }[0], { r.ai }[1]), (4.0, 45.0));
    }

    #[test]
    fn generic_flyer_explodes_near_the_target() {
        let mut r = flyer(1);
        r.ai[0] = 4.0;
        r.ai[1] = 10.0;
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 108, record: r, ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(1);
        let (cx, cy) = r.center();
        let seen = drive(&mut state, &mut rng, target_at(cx + 10.0, cy)).unwrap();
        assert!(seen.contains(&(NPC_CMD_SERVICE, S_DAMAGE)));
        let r = state.record;
        assert_eq!(({ r.width }, { r.height }, { r.damage }, { r.alpha }), (192, 192, 80, 255));
        assert_eq!({ r.ai }[0], 3.0);
        assert_eq!({ r.ai }[1], 1.0);
        assert_eq!(r.center(), (cx, cy));
    }
}
