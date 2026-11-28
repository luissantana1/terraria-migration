//! NPC AI style 88: Mothron (pristine NPC.cs `if (aiStyle == 88)`, line 38233), as a phase machine over the shared
//! pump (npc.rs).
//!
//! Phases:
//!   0  start: service 8800 (the difficulty-scaled knockback) -> 1.
//!   1  the whole state machine natively (eclipse/target checks, states -1, 0, 1, 2, 3, 3.1, 3.2, 4.1, 4.2).
//!      State 4 yields service 8801 (the egg spot search, which touches tiles and draws) -> done.
//!      State 4.2 at the spawn tick yields SPAWN_NPC 478 -> 2, service 8802 (netUpdate of the egg) -> 3, the tail -> done.
//!
//! Ids:
//!   service 8800  float = `GetKnockbackMultiplier_ScaledByDifficulty(f0)`.
//!   service 8801  the `ai[0] == 4f` search loop (pristine, draws in C#; i1 = flag98): on success writes
//!                 ai[0] = 4.1, ai[1], ai[2] on the NPC.
//!   service 8802  `Main.npc[i1].netUpdate = true`.
//! Locals that survive a yield: scratch_f[0..2] = vector176 (state 4.2).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_KNOCKBACK: i32 = npc_family_id(88, 0);
pub const S_SPOT_SEARCH: i32 = npc_family_id(88, 1);
pub const S_NET_UPDATE_NPC: i32 = npc_family_id(88, 2);

const NUM1302: i32 = 7;

const PH_START: u16 = 0;
const PH_MAIN: u16 = 1;
const PH_EGG_SPAWNED: u16 = 2;
const PH_EGG_NET: u16 = 3;
const PH_SEARCHED: u16 = 4;
const PH_DONE: u16 = 99;

fn rng_err<T>(r: Result<T, impl std::fmt::Debug>) -> Result<T, i32> {
    r.map_err(|_| NPC_ERR_RNG)
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn finish(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

fn service(id: i32, i1: i32, f0: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c.ints[1] = i1;
    c.floats[0] = f0;
    c
}

fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `(velocity * (n - 1f) + v) / n` with the FNA reciprocal divide.
fn blend(r: &mut NpcRecord, vx: f32, vy: f32, n: f32) {
    r.velocity_x = fna_div(r.velocity_x * (n - 1.0) + vx, n);
    r.velocity_y = fna_div(r.velocity_y * (n - 1.0) + vy, n);
}

fn normalize(x: f32, y: f32) -> (f32, f32) {
    xna_normalize(x, y)
}

fn zero_ai(r: &mut NpcRecord) {
    r.ai = [0.0; 4];
    r.net_update = 1;
}

fn count_npcs(ctx: &NpcContext, ty: i32) -> i32 {
    ctx.npcs.iter().filter(|n| n.active != 0 && n.npc_type == ty).count() as i32
}

fn bounce(r: &mut NpcRecord) {
    if r.collide_x != 0 {
        r.velocity_x *= (0.0 - r.old_velocity_x) * 0.5;
        if r.velocity_x > 4.0 {
            r.velocity_x = 4.0;
        }
        if r.velocity_x < -4.0 {
            r.velocity_x = -4.0;
        }
    }
    if r.collide_y != 0 {
        r.velocity_y *= (0.0 - r.old_velocity_y) * 0.5;
        if r.velocity_y > 4.0 {
            r.velocity_y = 4.0;
        }
        if r.velocity_y < -4.0 {
            r.velocity_y = -4.0;
        }
    }
}

fn target<'a>(r: &NpcRecord, ctx: &NpcContext<'a>) -> Result<&'a NpcPlayer, i32> {
    ctx.player(r.target).ok_or(NPC_ERR_TABLE)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    let input = state.input;
    match (state.phase, host) {
        (PH_START, None) => {
            let r = &mut state.record;
            r.no_tile_collide = 0;
            r.no_gravity = 1;
            wait(state, PH_MAIN, service(S_KNOCKBACK, 0, 0.2))
        }
        (PH_MAIN, Some(h)) => {
            state.record.knock_back_resist = h.float_value;
            main(state, ctx, rng, &input)
        }
        (PH_EGG_SPAWNED, Some(h)) => wait(state, PH_EGG_NET, service(S_NET_UPDATE_NPC, h.int_value, 0.0)),
        (PH_EGG_NET, Some(_)) => {
            let (vx, vy) = (state.scratch_f[0], state.scratch_f[1]);
            tail_42(&mut state.record, vx, vy);
            finish(state)
        }
        (PH_SEARCHED, Some(_)) => finish(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn main(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, input: &NpcAiInput) -> Result<NpcCommand, i32> {
    let net_client = input.net_mode == 1;
    let r = &mut state.record;
    r.damage = r.def_damage;
    if input.eclipse == 0 && !net_client {
        if r.ai[0] != -1.0 {
            r.net_update = 1;
        }
        r.ai[0] = -1.0;
    } else if r.target < 0 || ctx.player(r.target).map_or(true, |p| p.dead != 0 || p.active == 0) {
        target_closest(r, ctx, true)?;
        let p = target(r, ctx)?;
        let (pcx, pcy) = p.center();
        let (cx, cy) = r.center();
        if !net_client && (p.dead != 0 || len(pcx - cx, pcy - cy) > 3000.0) {
            if r.ai[0] != -1.0 {
                r.net_update = 1;
            }
            r.ai[0] = -1.0;
        }
    } else {
        let p = target(r, ctx)?;
        let (pcx, pcy) = p.center();
        let (cx, cy) = r.center();
        if !net_client && r.ai[0] > 1.0 && len(pcx - cx, pcy - cy) > 1000.0 {
            if r.ai[0] != 1.0 {
                r.net_update = 1;
            }
            r.ai[0] = 1.0;
        }
    }
    let a0 = r.ai[0];
    if a0 == -1.0 {
        r.velocity_x = fna_div(r.velocity_x * 9.0 + 0.0, 10.0);
        r.velocity_y = fna_div(r.velocity_y * 9.0 + -8.0, 10.0);
        r.no_tile_collide = 1;
        r.dont_take_damage = 1;
    } else if a0 == 0.0 {
        target_closest(r, ctx, true)?;
        let p = *target(r, ctx)?;
        let (pcx, pcy) = p.center();
        let (cx, _) = r.center();
        if cx < pcx - 2.0 {
            r.direction = 1;
        }
        if cx > pcx + 2.0 {
            r.direction = -1;
        }
        r.sprite_direction = r.direction;
        r.rotation = fna_div_scalar(r.rotation * 9.0 + r.velocity_x * 0.1, 10.0);
        bounce(r);
        let (cx, cy) = r.center();
        let mut vx = pcx - cx;
        let mut vy = pcy - cy;
        vy -= 200.0;
        let l = len(vx, vy);
        if l > 800.0 {
            r.ai[0] = 1.0;
            r.ai[1] = 0.0;
            r.ai[2] = 0.0;
            r.ai[3] = 0.0;
            r.net_update = 1;
        } else if l > 80.0 {
            let (nx, ny) = normalize(vx, vy);
            vx = nx * 6.0;
            vy = ny * 6.0;
            blend(r, vx, vy, 30.0);
        } else if len(r.velocity_x, r.velocity_y) > 2.0 {
            r.velocity_x *= 0.95;
            r.velocity_y *= 0.95;
        } else if len(r.velocity_x, r.velocity_y) < 1.0 {
            r.velocity_x *= 1.05;
            r.velocity_y *= 1.05;
        }
        if net_client {
            return finish(state);
        }
        r.ai[1] += 1.0;
        if r.just_hit != 0 {
            r.ai[1] += rng_err(rng.next_range(10, 30))? as f32;
        }
        if !(r.ai[1] >= 180.0) {
            return finish(state);
        }
        r.ai[1] = 0.0;
        r.ai[2] = 0.0;
        r.ai[3] = 0.0;
        r.net_update = 1;
        let mut guard = 0;
        while r.ai[0] == 0.0 {
            guard += 1;
            if guard > 100_000 {
                return Err(NPC_ERR_BAD_STATE);
            }
            let num1305 = rng_err(rng.next_max(3))?;
            if num1305 == 0 {
                let (cx, cy) = r.center();
                if can_hit_points(cx, cy, 1, 1, pcx, pcy, 1, 1)? {
                    r.ai[0] = 2.0;
                    continue;
                }
            }
            match num1305 {
                1 => r.ai[0] = 3.0,
                2 => {
                    if count_npcs(ctx, 478) + count_npcs(ctx, 479) < NUM1302 {
                        r.ai[0] = 4.0;
                    }
                }
                _ => {}
            }
        }
    } else if a0 == 1.0 {
        r.collide_x = 0;
        r.collide_y = 0;
        r.no_tile_collide = 1;
        r.knock_back_resist = 0.0;
        if r.target < 0 || ctx.player(r.target).map_or(true, |p| p.active == 0 || p.dead != 0) {
            target_closest(r, ctx, true)?;
        }
        if r.velocity_x < 0.0 {
            r.direction = -1;
        } else if r.velocity_x > 0.0 {
            r.direction = 1;
        }
        r.sprite_direction = r.direction;
        r.rotation = fna_div_scalar(r.rotation * 9.0 + r.velocity_x * 0.08, 10.0);
        let p = target(r, ctx)?;
        let (pcx, pcy) = p.center();
        let (cx, cy) = r.center();
        let vx = pcx - cx;
        let vy = pcy - cy;
        if !net_client && len(vx, vy) < 300.0 && !solid_collision(r.position_x, r.position_y, r.width, r.height, false, input)? {
            zero_ai(r);
        }
        let num1306 = 7.0 + len(vx, vy) / 100.0;
        let (nx, ny) = normalize(vx, vy);
        blend(r, nx * num1306, ny * num1306, 25.0);
    } else if a0 == 2.0 {
        r.damage = (r.def_damage as f64 * 0.5) as i32;
        r.knock_back_resist = 0.0;
        if r.target < 0 || ctx.player(r.target).map_or(true, |p| p.active == 0 || p.dead != 0) {
            target_closest(r, ctx, true)?;
            zero_ai(r);
        }
        let p = *target(r, ctx)?;
        let (pcx, pcy) = p.center();
        let (cx, _) = r.center();
        if pcx - 10.0 < cx {
            r.direction = -1;
        } else if pcx + 10.0 > cx {
            r.direction = 1;
        }
        r.sprite_direction = r.direction;
        r.rotation = fna_div_scalar(r.rotation * 4.0 + r.velocity_x * 0.1, 5.0);
        bounce(r);
        let (cx, cy) = r.center();
        let vx = pcx - cx;
        let mut vy = pcy - cy;
        vy -= 20.0;
        r.ai[2] += 1.0f32 / 45.0;
        if input.expert_mode != 0 {
            r.ai[2] += 1.0f32 / 60.0;
        }
        let num1308 = 4.0 + r.ai[2] + len(vx, vy) / 120.0;
        let (nx, ny) = normalize(vx, vy);
        blend(r, nx * num1308, ny * num1308, 20.0);
        if !net_client {
            r.ai[1] += 1.0;
            let (cx, cy) = r.center();
            if r.ai[1] > 240.0 || !can_hit_points(cx, cy, 1, 1, pcx, pcy, 1, 1)? {
                zero_ai(r);
            }
        }
    } else if a0 == 3.0 {
        r.knock_back_resist = 0.0;
        r.no_tile_collide = 1;
        r.direction = if r.velocity_x < 0.0 { -1 } else { 1 };
        r.sprite_direction = r.direction;
        r.rotation = fna_div_scalar(r.rotation * 4.0 + r.velocity_x * 0.07, 5.0);
        let p = target(r, ctx)?;
        let (pcx, pcy) = p.center();
        let (cx, cy) = r.center();
        let mut vx = pcx - cx;
        let mut vy = pcy - cy;
        vy -= 12.0;
        if cx > pcx {
            vx += 400.0;
        } else {
            vx -= 400.0;
        }
        if !net_client && (cx - pcx).abs() > 350.0 && (cy - pcy).abs() < 20.0 {
            r.ai[0] = 3.1;
            r.ai[1] = 0.0;
            r.net_update = 1;
        }
        r.ai[1] += 1.0f32 / 30.0;
        let num1310 = 8.0 + r.ai[1];
        let (nx, ny) = normalize(vx, vy);
        blend(r, nx * num1310, ny * num1310, 4.0);
    } else if a0 == 3.1f32 {
        r.knock_back_resist = 0.0;
        r.no_tile_collide = 1;
        r.rotation = fna_div_scalar(r.rotation * 4.0 + r.velocity_x * 0.07, 5.0);
        let p = target(r, ctx)?;
        let (pcx, pcy) = p.center();
        let (cx, cy) = r.center();
        let vx = pcx - cx;
        let mut vy = pcy - cy;
        vy -= 12.0;
        let (nx, ny) = normalize(vx, vy);
        let (vx, vy) = (nx * 16.0, ny * 16.0);
        blend(r, vx, vy, 8.0);
        r.direction = if r.velocity_x < 0.0 { -1 } else { 1 };
        r.sprite_direction = r.direction;
        r.ai[1] += 1.0;
        if !net_client && r.ai[1] > 10.0 {
            r.velocity_x = vx;
            r.velocity_y = vy;
            r.direction = if r.velocity_x < 0.0 { -1 } else { 1 };
            r.ai[0] = 3.2;
            r.ai[1] = r.direction as f32;
            r.net_update = 1;
        }
    } else if a0 == 3.2f32 {
        r.damage = (r.def_damage as f64 * 1.3) as i32;
        r.collide_x = 0;
        r.collide_y = 0;
        r.knock_back_resist = 0.0;
        r.no_tile_collide = 1;
        r.ai[2] += 1.0f32 / 30.0;
        r.velocity_x = (16.0 + r.ai[2]) * r.ai[1];
        let p = target(r, ctx)?;
        let (pcx, _) = p.center();
        let (cx, _) = r.center();
        if (r.ai[1] > 0.0 && cx > pcx + 260.0) || (r.ai[1] < 0.0 && cx < pcx - 260.0) {
            if !net_client && !solid_collision(r.position_x, r.position_y, r.width, r.height, false, input)? {
                zero_ai(r);
            } else if !net_client && (cx - pcx).abs() > 800.0 {
                r.ai[0] = 1.0;
                r.ai[1] = 0.0;
                r.ai[2] = 0.0;
                r.ai[3] = 0.0;
                r.net_update = 1;
            }
        }
        r.rotation = fna_div_scalar(r.rotation * 4.0 + r.velocity_x * 0.07, 5.0);
    } else if a0 == 4.0 {
        let (_, cy) = r.center();
        let flag98 = ((cy / 16.0) as f64) < input.world_surface;
        target_closest(r, ctx, true)?;
        if !net_client {
            r.ai[0] = 0.0;
            r.ai[1] = 0.0;
            r.ai[2] = 0.0;
            r.net_update = 1;
            return wait(state, PH_SEARCHED, service(S_SPOT_SEARCH, flag98 as i32, 0.0));
        }
        r.net_update = 1;
    } else if a0 == 4.1f32 {
        if r.velocity_x < -2.0 {
            r.direction = -1;
        } else if r.velocity_x > 2.0 {
            r.direction = 1;
        }
        r.sprite_direction = r.direction;
        r.rotation = fna_div_scalar(r.rotation * 9.0 + r.velocity_x * 0.1, 10.0);
        r.no_tile_collide = 1;
        let tx = r.ai[1] as i32;
        let ty = r.ai[2] as i32;
        let x4 = (tx * 16 + 8) as f32;
        let y4 = (ty * 16 - 20) as f32;
        let (cx, cy) = r.center();
        let mut vx = x4 - cx;
        let mut vy = y4 - cy;
        let mut num1322 = 6.0 + len(vx, vy) / 150.0;
        if num1322 > 10.0 {
            num1322 = 10.0;
        }
        if len(vx, vy) < 10.0 {
            r.ai[0] = 4.2;
            r.net_update = 1;
        }
        if (vx == 0.0 && vy == 0.0) || vx.is_nan() || vy.is_nan() {
            vx = 0.0;
            vy = 0.0;
        } else {
            let (nx, ny) = normalize(vx, vy);
            vx = nx;
            vy = ny;
        }
        blend(r, vx * num1322, vy * num1322, 10.0);
        if len(r.velocity_x, r.velocity_y) > num1322 {
            let (nx, ny) = normalize(r.velocity_x, r.velocity_y);
            r.velocity_x = nx * num1322;
            r.velocity_y = ny * num1322;
        }
    } else if a0 == 4.2f32 {
        r.rotation = fna_div_scalar(r.rotation * 9.0 + r.velocity_x * 0.1, 10.0);
        r.knock_back_resist = 0.0;
        r.no_tile_collide = 1;
        let tx = r.ai[1] as i32;
        let ty = r.ai[2] as i32;
        let x5 = (tx * 16 + 8) as f32;
        let y5 = (ty * 16 - 20) as f32;
        let (cx, cy) = r.center();
        let vx = x5 - cx;
        let vy = y5 - cy;
        if !net_client && len(vx, vy) < 4.0 {
            let mut num1328 = 70;
            if input.expert_mode != 0 {
                num1328 = (num1328 as f64 * 0.75) as i32;
            }
            r.ai[3] += 1.0;
            if r.ai[3] == num1328 as f32 {
                state.scratch_f[0] = vx;
                state.scratch_f[1] = vy;
                let mut c = NpcCommand::new(NPC_CMD_SPAWN_NPC);
                c.ints[0] = tx * 16 + 8;
                c.ints[1] = ty * 16;
                c.ints[2] = 478;
                c.ints[3] = r.who_am_i;
                c.ints[4] = 255;
                return wait(state, PH_EGG_SPAWNED, c);
            } else if r.ai[3] == (num1328 * 2) as f32 {
                r.ai[0] = 0.0;
                r.ai[1] = 0.0;
                r.ai[2] = 0.0;
                r.ai[3] = 0.0;
                r.net_update = 1;
                if count_npcs(ctx, 478) + count_npcs(ctx, 479) < NUM1302 && rng_err(rng.next_max(3))? != 0 {
                    r.ai[0] = 4.0;
                } else if solid_collision(r.position_x, r.position_y, r.width, r.height, false, input)? {
                    r.ai[0] = 1.0;
                }
            }
        }
        tail_42(r, vx, vy);
    }
    finish(state)
}

/// The end of state 4.2: clamp vector176 to 4, blend with n = 2, clamp the velocity to 4.
fn tail_42(r: &mut NpcRecord, mut vx: f32, mut vy: f32) {
    let num1326 = 4.0f32;
    if len(vx, vy) > num1326 {
        let (nx, ny) = normalize(vx, vy);
        vx = nx * num1326;
        vy = ny * num1326;
    }
    blend(r, vx, vy, 2.0);
    if len(r.velocity_x, r.velocity_y) > num1326 {
        let (nx, ny) = normalize(r.velocity_x, r.velocity_y);
        r.velocity_x = nx * num1326;
        r.velocity_y = ny * num1326;
    }
}

/// A plain float division (`(rotation * 9f + x) / 10f` on floats is an IEEE divide, not the Vector2 reciprocal).
fn fna_div_scalar(x: f32, d: f32) -> f32 {
    x / d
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

    fn mothron(a0: f32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: 477, ai_style: 88, width: 130, height: 90, scale: 1.0, position_x: 600.0, position_y: 300.0, life: 1000, life_max: 1000, def_damage: 100, target: 0, old_target: 0, ai: [a0, 0.0, 0.0, 0.0], ..NpcRecord::default() }
    }

    fn drive(state: &mut NpcAiState, w: &World, rng: &mut UnifiedRandom) -> Vec<(u16, i32)> {
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &w.ps, npcs: &w.ns };
        let mut seen = vec![];
        let mut c = advance(state, None, &ctx, rng).unwrap();
        while c.kind != NPC_CMD_DONE {
            seen.push((c.kind, c.ints[0]));
            let mut h = NpcHostResult::default();
            if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_KNOCKBACK {
                h.float_value = c.floats[0];
            }
            h.record = state.record;
            h.record_changed = 1;
            c = advance(state, Some(&h), &ctx, rng).unwrap();
            assert!(seen.len() < 10);
        }
        seen
    }

    fn new_state(r: NpcRecord, eclipse: bool) -> NpcAiState {
        NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 88, record: r, input: NpcAiInput { eclipse: eclipse as u8, world_surface: 300.0, ..NpcAiInput::default() }, ..NpcAiState::default() }
    }

    #[test]
    fn no_eclipse_flies_away() {
        let w = world();
        let mut state = new_state(mothron(0.0), false);
        let mut rng = UnifiedRandom::new(1);
        let seen = drive(&mut state, &w, &mut rng);
        assert_eq!(seen, vec![(NPC_CMD_SERVICE, S_KNOCKBACK)]);
        assert_eq!({ state.record.ai }[0], -1.0);
        assert!({ state.record.velocity_y } < 0.0);
        assert_eq!({ state.record.dont_take_damage }, 1);
        assert_eq!({ state.record.knock_back_resist }, 0.2);
    }

    #[test]
    fn hover_state_steers_towards_the_player() {
        let w = world();
        let mut state = new_state(mothron(0.0), true);
        let mut rng = UnifiedRandom::new(1);
        drive(&mut state, &w, &mut rng);
        assert_eq!({ state.record.direction }, 1);
        assert!({ state.record.velocity_x } > 0.0);
        assert_eq!({ state.record.ai }[1], 1.0);
    }

    #[test]
    fn charge_and_egg_states_run() {
        let w = world();
        let mut state = new_state(mothron(3.0), true);
        let mut rng = UnifiedRandom::new(1);
        drive(&mut state, &w, &mut rng);
        assert!({ state.record.velocity_x } < 0.0, "charges from the far side");
        let mut state = new_state(mothron(4.0), true);
        let seen = drive(&mut state, &w, &mut rng);
        assert_eq!(seen[1], (NPC_CMD_SERVICE, S_SPOT_SEARCH));
        let mut r = mothron(4.2);
        r.ai[1] = 40.0;
        r.ai[2] = 20.0;
        r.ai[3] = 69.0;
        r.position_x = 40.0 * 16.0 + 8.0 - 65.0;
        r.position_y = 20.0 * 16.0 - 20.0 - 45.0;
        let mut state = new_state(r, true);
        let seen = drive(&mut state, &w, &mut rng);
        assert_eq!(seen[1].0, NPC_CMD_SPAWN_NPC);
        assert_eq!(seen[2], (NPC_CMD_SERVICE, S_NET_UPDATE_NPC));
    }
}
