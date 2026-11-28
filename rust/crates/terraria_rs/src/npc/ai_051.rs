//! NPC AI style 51: Plantera's bulb body (pristine NPC.cs `if (aiStyle == 51)`, line 31984), as a phase machine over
//! the shared pump (npc.rs).
//!
//! Phases:
//!   0  start: TargetClosest, the dead/timeLeft block, then service 5100 (sets `NPC.plantBoss`, answers ZoneJungle) -> 1.
//!   1  the one-time hook spawn (`localAI[0] == 0`, three SPAWN_NPC 263, start = whoAmI) -> 2 (loop) / 3.
//!   3  hook centroid: from the context table, or (when hooks were spawned in this call and the table is stale) from
//!      services 5101 x/y -> 4/5.
//!   6  movement, rotation, defense, then the damage service 5102 -> 7.
//!   7  phase-1 (life > lifeMax/2): localAI counters, draws, CanHit, the projectile damage service 5103 -> 8, the
//!      SPAWN_PROJECTILE -> 9, service 5104 (timeLeft = 300) -> done.
//!   20 phase-2: the tentacle spawns (SPAWN_NPC 264 loops, service 5105 for ai[3]) and the random extra tentacle,
//!      the gore presentation 5100, the spore counter and the SPAWN_NPC 265 + service 5106 (velocity, netUpdate).
//!
//! Ids:
//!   presentation 5100  the three gores 378/379/380 at random points of the hitbox (draws in C#).
//!   service 5100       `NPC.plantBoss = whoAmI`; bool = `Main.player[i1].ZoneJungle`.
//!   service 5101       int = count, float = sum of Center.X (i1 = 0) / Center.Y (i1 = 1) over the first three active
//!                      aiStyle 52 NPCs (as the pristine loop).
//!   service 5102       int = `GetAttackDamage_ScaledByDifficulty(f0)`.
//!   service 5103       int = `GetAttackDamage_ForProjectiles(f0, f1)`.
//!   service 5104       `Main.projectile[i1].timeLeft = i2`.
//!   service 5105       `Main.npc[i1].ai[3] = f0`.
//!   service 5106       `Main.npc[i1].velocity = (f0, f1)`, `netUpdate = true`.
//!
//! Locals that survive a yield: extra[0] flag56 (enraged), extra[1] flag57 (target dead), extra[2] ZoneJungle,
//! extra[3] loop counter, extra[4] hooks spawned in this call, extra[5] outer NPC index (expert tentacles),
//! extra[6] inner counter, extra[7] num810; scratch[0] hook count, scratch[1] projectile type, scratch[2] damage;
//! scratch_f[0] hook sum X, scratch_f[0..4] projectile velocity/origin.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_GORE: i32 = npc_family_id(51, 0);
pub const S_SETUP: i32 = npc_family_id(51, 0);
pub const S_HOOK_SUM: i32 = npc_family_id(51, 1);
pub const S_DMG_SCALED: i32 = npc_family_id(51, 2);
pub const S_DMG_PROJ: i32 = npc_family_id(51, 3);
pub const S_PROJ_TIMELEFT: i32 = npc_family_id(51, 4);
pub const S_SET_AI3: i32 = npc_family_id(51, 5);
pub const S_SET_VEL: i32 = npc_family_id(51, 6);

const ACTIVE_TIME: i32 = 750; // NPC.activeTime

const PH_START: u16 = 0;
const PH_SETUP_DONE: u16 = 1;
const PH_HOOK_SPAWNED: u16 = 2;
const PH_CENTROID: u16 = 3;
const PH_SUM_X: u16 = 4;
const PH_SUM_Y: u16 = 5;
const PH1_DAMAGE: u16 = 7;
const PH1_PROJ_DAMAGE: u16 = 8;
const PH1_PROJ_SPAWNED: u16 = 9;
const PH1_TIMELEFT: u16 = 10;
const PH2_DAMAGE: u16 = 20;
const PH2_TENTACLE_LOOP: u16 = 21;
const PH2_TENTACLE_SPAWNED: u16 = 22;
const PH2_EXPERT_LOOP: u16 = 23;
const PH2_EXPERT_SPAWNED: u16 = 24;
const PH2_EXPERT_AI3: u16 = 25;
const PH2_RANDOM_SPAWNED: u16 = 26;
const PH2_GORE: u16 = 27;
const PH2_SPORE_SPAWNED: u16 = 28;
const PH2_SPORE_VEL: u16 = 29;
const PH_DONE: u16 = 99;

fn rng_err<T>(r: Result<T, impl std::fmt::Debug>) -> Result<T, i32> {
    r.map_err(|_| NPC_ERR_RNG)
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(Some(c))
}

fn service(id: i32, i1: i32, i2: i32, f0: f32, f1: f32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c.ints[1] = i1;
    c.ints[2] = i2;
    c.floats[0] = f0;
    c.floats[1] = f1;
    c
}

fn spawn_npc(x: i32, y: i32, ty: i32, start: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SPAWN_NPC);
    c.ints[0] = x;
    c.ints[1] = y;
    c.ints[2] = ty;
    c.ints[3] = start;
    c.ints[4] = 255;
    c.ints[5] = 0;
    c
}

fn spawn_at_center(r: &NpcRecord, ty: i32, start: i32) -> NpcCommand {
    let (cx, cy) = r.center();
    spawn_npc(cx as i32, cy as i32, ty, start)
}

fn answer(host: &mut Option<NpcHostResult>) -> Result<NpcHostResult, i32> {
    host.take().ok_or(NPC_ERR_BAD_STATE)
}

fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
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

fn finish(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        PH_START => {
            let r = &mut state.record;
            let mut flag56 = false;
            let mut flag57 = false;
            target_closest(r, ctx, true)?;
            let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            if p.dead != 0 {
                flag57 = true;
                flag56 = true;
            } else if input.net_mode != 1 && r.target >= 0 && r.target < 255 {
                let (cx, cy) = r.center();
                let (pcx, pcy) = p.center();
                if r.time_left < ACTIVE_TIME && len(cx - pcx, cy - pcy) < 4800.0 {
                    r.time_left = ACTIVE_TIME;
                }
            }
            state.extra[0] = flag56 as i32;
            state.extra[1] = flag57 as i32;
            let t = state.record.target;
            wait(state, PH_SETUP_DONE, service(S_SETUP, t, 0, 0.0, 0.0))
        }
        PH_SETUP_DONE => {
            let h = answer(host)?;
            state.extra[2] = (h.bool_value != 0) as i32;
            state.extra[4] = 0;
            if state.record.local_ai[0] == 0.0 && input.net_mode != 1 {
                state.record.local_ai[0] = 1.0;
                state.extra[3] = 1;
                state.extra[4] = 1;
                let c = spawn_at_center(&state.record, 263, state.record.who_am_i);
                return wait(state, PH_HOOK_SPAWNED, c);
            }
            state.phase = PH_CENTROID;
            Ok(None)
        }
        PH_HOOK_SPAWNED => {
            answer(host)?;
            if state.extra[3] < 3 {
                state.extra[3] += 1;
                let c = spawn_at_center(&state.record, 263, state.record.who_am_i);
                return wait(state, PH_HOOK_SPAWNED, c);
            }
            state.phase = PH_CENTROID;
            Ok(None)
        }
        PH_CENTROID => {
            if state.extra[4] != 0 {
                // The context table predates the spawns of this call: ask the host.
                return wait(state, PH_SUM_X, service(S_HOOK_SUM, 0, 0, 0.0, 0.0));
            }
            let mut sx = 0.0f32;
            let mut sy = 0.0f32;
            let mut n = 0;
            for peer in ctx.npcs.iter() {
                if peer.active != 0 && peer.ai_style == 52 {
                    let (cx, cy) = peer.center();
                    sx += cx;
                    sy += cy;
                    n += 1;
                    if n > 2 {
                        break;
                    }
                }
            }
            movement(state, ctx, sx, sy, n)
        }
        PH_SUM_X => {
            let h = answer(host)?;
            state.scratch[0] = h.int_value;
            state.scratch_f[0] = h.float_value;
            wait(state, PH_SUM_Y, service(S_HOOK_SUM, 1, 0, 0.0, 0.0))
        }
        PH_SUM_Y => {
            let h = answer(host)?;
            let (sx, n) = (state.scratch_f[0], state.scratch[0]);
            movement(state, ctx, sx, h.float_value, n)
        }
        PH1_DAMAGE => {
            let h = answer(host)?;
            state.record.damage = h.int_value;
            if input.net_mode == 1 {
                return finish(state);
            }
            let flag56 = state.extra[0] != 0;
            let r = &mut state.record;
            let life = r.life as f64;
            let life_max = r.life_max as f64;
            r.local_ai[1] += 1.0;
            if life < life_max * 0.9 {
                r.local_ai[1] += 1.0;
            }
            if life < life_max * 0.8 {
                r.local_ai[1] += 1.0;
            }
            if life < life_max * 0.7 {
                r.local_ai[1] += 1.0;
            }
            if life < life_max * 0.6 {
                r.local_ai[1] += 1.0;
            }
            if flag56 {
                r.local_ai[1] += 3.0;
            }
            if input.expert_mode != 0 {
                r.local_ai[1] += 1.0;
            }
            if input.expert_mode != 0 && r.just_hit != 0 && rng_err(rng.next_max(2))? == 0 {
                r.local_ai[3] = 1.0;
            }
            if input.get_good_world != 0 {
                r.local_ai[1] += 1.0;
            }
            if !(r.local_ai[1] > 80.0) {
                return finish(state);
            }
            r.local_ai[1] = 0.0;
            let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
            let mut flag58 = can_hit_player(r, &p)?;
            if r.local_ai[3] > 0.0 {
                flag58 = true;
                r.local_ai[3] = 0.0;
            }
            if !flag58 {
                return finish(state);
            }
            let (vx, vy) = r.center();
            let num802 = if input.expert_mode != 0 { 17.0f32 } else { 15.0f32 };
            let mut num803 = p.position_x + p.width as f32 * 0.5 - vx;
            let mut num804 = p.position_y + p.height as f32 * 0.5 - vy;
            let mut num805 = len(num803, num804);
            num805 = num802 / num805;
            num803 *= num805;
            num804 *= num805;
            let mut num806 = 22;
            let mut num807 = 275;
            let (max2, max3) = if input.expert_mode != 0 { (2, 6) } else { (4, 8) };
            if life < life_max * 0.8 && rng_err(rng.next_max(max2))? == 0 {
                num806 = 27;
                r.local_ai[1] = -30.0;
                num807 = 276;
            } else if life < life_max * 0.8 && rng_err(rng.next_max(max3))? == 0 {
                num806 = 31;
                r.local_ai[1] = -120.0;
                num807 = 277;
            }
            if flag56 {
                num806 *= 2;
            }
            state.scratch[1] = num807;
            state.scratch_f[0] = num803;
            state.scratch_f[1] = num804;
            state.scratch_f[2] = vx + num803 * 3.0;
            state.scratch_f[3] = vy + num804 * 3.0;
            wait(state, PH1_PROJ_DAMAGE, service(S_DMG_PROJ, 0, 0, num806 as f32, num806 as f32 * 0.9))
        }
        PH1_PROJ_DAMAGE => {
            let h = answer(host)?;
            let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
            c.floats[0] = state.scratch_f[2];
            c.floats[1] = state.scratch_f[3];
            c.floats[2] = state.scratch_f[0];
            c.floats[3] = state.scratch_f[1];
            c.floats[4] = 0.0;
            c.ints[0] = state.scratch[1];
            c.ints[1] = h.int_value;
            c.ints[2] = input.my_player;
            wait(state, PH1_PROJ_SPAWNED, c)
        }
        PH1_PROJ_SPAWNED => {
            let h = answer(host)?;
            if state.scratch[1] != 277 {
                return wait(state, PH1_TIMELEFT, service(S_PROJ_TIMELEFT, h.int_value, 300, 0.0, 0.0));
            }
            finish(state)
        }
        PH1_TIMELEFT => {
            answer(host)?;
            finish(state)
        }
        PH2_DAMAGE => {
            let h = answer(host)?;
            state.record.damage = h.int_value;
            if input.net_mode != 1 {
                if state.record.local_ai[0] == 1.0 {
                    state.record.local_ai[0] = 2.0;
                    let mut num810 = 8;
                    if input.get_good_world != 0 {
                        num810 += 6;
                    }
                    state.extra[7] = num810;
                    state.extra[3] = 0;
                    state.phase = PH2_TENTACLE_LOOP;
                    return Ok(None);
                } else if input.expert_mode != 0 && rng_err(rng.next_max(60))? == 0 {
                    let num816 = ctx.npcs.iter().filter(|n| n.active != 0 && n.npc_type == 264 && n.ai[3] == 0.0).count() as i32;
                    if num816 < 8 && rng_err(rng.next_max((num816 + 1) * 10))? <= 1 {
                        let c = spawn_at_center(&state.record, 264, state.record.who_am_i);
                        return wait(state, PH2_RANDOM_SPAWNED, c);
                    }
                }
            }
            state.phase = PH2_GORE;
            Ok(None)
        }
        PH2_TENTACLE_LOOP => {
            if state.extra[3] < state.extra[7] {
                state.extra[3] += 1;
                let c = spawn_at_center(&state.record, 264, state.record.who_am_i);
                return wait(state, PH2_TENTACLE_SPAWNED, c);
            }
            if input.expert_mode != 0 {
                state.extra[5] = 0;
                state.extra[6] = 0;
                state.phase = PH2_EXPERT_LOOP;
            } else {
                state.phase = PH2_GORE;
            }
            Ok(None)
        }
        PH2_TENTACLE_SPAWNED => {
            answer(host)?;
            state.phase = PH2_TENTACLE_LOOP;
            Ok(None)
        }
        PH2_EXPERT_LOOP => {
            // for num813 over Main.npc with aiStyle 52: num810 / 2 - 1 tentacles each, ai[3] = num813 + 1.
            let per = state.extra[7] / 2 - 1;
            while (state.extra[5] as usize) < NPC_SLOTS.min(ctx.npcs.len()) {
                let i = state.extra[5] as usize;
                let n = &ctx.npcs[i];
                if n.active != 0 && n.ai_style == 52 && state.extra[6] < per {
                    state.extra[6] += 1;
                    let c = spawn_at_center(&state.record, 264, state.record.who_am_i);
                    return wait(state, PH2_EXPERT_SPAWNED, c);
                }
                state.extra[5] += 1;
                state.extra[6] = 0;
            }
            state.phase = PH2_GORE;
            Ok(None)
        }
        PH2_EXPERT_SPAWNED => {
            let h = answer(host)?;
            let v = (state.extra[5] + 1) as f32;
            wait(state, PH2_EXPERT_AI3, service(S_SET_AI3, h.int_value, 0, v, 0.0))
        }
        PH2_EXPERT_AI3 => {
            answer(host)?;
            state.phase = PH2_EXPERT_LOOP;
            Ok(None)
        }
        PH2_RANDOM_SPAWNED => {
            answer(host)?;
            state.phase = PH2_GORE;
            Ok(None)
        }
        PH2_GORE => {
            // Re-entered after the gore yield with the host answer pending: take it.
            if host.is_some() {
                answer(host)?;
            } else if state.record.local_ai[2] == 0.0 {
                state.record.local_ai[2] = 1.0;
                let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
                c.ints[0] = P_GORE;
                return wait(state, PH2_GORE, c);
            }
            if input.net_mode == 1 {
                return finish(state);
            }
            let r = &mut state.record;
            let life = r.life as f64;
            let life_max = r.life_max as f64;
            r.local_ai[1] += 1.0;
            if life < life_max * 0.4 {
                r.local_ai[1] += 1.0;
            }
            if life < life_max * 0.3 {
                r.local_ai[1] += 1.0;
            }
            if life < life_max * 0.2 {
                r.local_ai[1] += 1.0;
            }
            if life < life_max * 0.1 {
                r.local_ai[1] += 1.0;
            }
            if r.local_ai[1] >= 350.0 {
                let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
                let num819 = 8.0f32;
                let vx = r.position_x + r.width as f32 * 0.5;
                let vy = r.position_y + r.height as f32 * 0.5;
                let mut num820 = p.position_x + p.width as f32 * 0.5 - vx + rng_err(rng.next_range(-10, 11))? as f32;
                let mut num821 = (num820 * 0.2).abs();
                let mut num822 = p.position_y + p.height as f32 * 0.5 - vy + rng_err(rng.next_range(-10, 11))? as f32;
                if num822 > 0.0 {
                    num821 = 0.0;
                }
                num822 -= num821;
                let mut num823 = len(num820, num822);
                num823 = num819 / num823;
                num820 *= num823;
                num822 *= num823;
                state.scratch_f[0] = num820;
                state.scratch_f[1] = num822;
                let c = spawn_at_center(&state.record, 265, 0);
                return wait(state, PH2_SPORE_SPAWNED, c);
            }
            finish(state)
        }
        PH2_SPORE_SPAWNED => {
            let h = answer(host)?;
            let (vx, vy) = (state.scratch_f[0], state.scratch_f[1]);
            wait(state, PH2_SPORE_VEL, service(S_SET_VEL, h.int_value, 0, vx, vy))
        }
        PH2_SPORE_VEL => {
            answer(host)?;
            state.record.local_ai[1] = 0.0;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// From `num789 /= num791` through the damage service of either phase.
fn movement(state: &mut NpcAiState, ctx: &NpcContext, sum_x: f32, sum_y: f32, count: i32) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let mut flag56 = state.extra[0] != 0;
    let flag57 = state.extra[1] != 0;
    let jungle = state.extra[2] != 0;
    let r = &mut state.record;
    let p = *ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    let mut num789 = sum_x / count as f32;
    let mut num790 = sum_y / count as f32;
    let mut num793 = 2.5f32;
    let mut num794 = 0.025f32;
    if r.life < r.life_max / 2 {
        num793 = 5.0;
        num794 = 0.05;
    }
    if r.life < r.life_max / 4 {
        num793 = 7.0;
    }
    let underworld = input.max_tiles_y - 200;
    if !jungle || (p.position_y as f64) < input.world_surface * 16.0 || p.position_y > (underworld * 16) as f32 {
        flag56 = true;
        num793 += 8.0;
        num794 = 0.15;
    }
    if input.expert_mode != 0 {
        num793 += 1.0;
        num793 *= 1.1;
        num794 += 0.01;
        num794 *= 1.1;
    }
    if input.get_good_world != 0 {
        num793 *= 1.15;
        num794 *= 1.15;
    }
    let (pcx, pcy) = p.center();
    let mut num795 = pcx - num789;
    let mut num796 = pcy - num790;
    if flag57 {
        num796 *= -1.0;
        num795 *= -1.0;
        num793 += 8.0;
    }
    let mut num797 = len(num795, num796);
    let mut num798 = 500;
    if flag56 {
        num798 += 350;
    }
    if input.expert_mode != 0 {
        num798 += 150;
    }
    if num797 >= num798 as f32 {
        num797 = num798 as f32 / num797;
        num795 *= num797;
        num796 *= num797;
    }
    num789 += num795;
    num790 += num796;
    let (cx, cy) = r.center();
    num795 = num789 - cx;
    num796 = num790 - cy;
    num797 = len(num795, num796);
    if num797 < num793 {
        num795 = r.velocity_x;
        num796 = r.velocity_y;
    } else {
        num797 = num793 / num797;
        num795 *= num797;
        num796 *= num797;
    }
    if r.velocity_x < num795 {
        r.velocity_x += num794;
        if r.velocity_x < 0.0 && num795 > 0.0 {
            r.velocity_x += num794 * 2.0;
        }
    } else if r.velocity_x > num795 {
        r.velocity_x -= num794;
        if r.velocity_x > 0.0 && num795 < 0.0 {
            r.velocity_x -= num794 * 2.0;
        }
    }
    if r.velocity_y < num796 {
        r.velocity_y += num794;
        if r.velocity_y < 0.0 && num796 > 0.0 {
            r.velocity_y += num794 * 2.0;
        }
    } else if r.velocity_y > num796 {
        r.velocity_y -= num794;
        if r.velocity_y > 0.0 && num796 < 0.0 {
            r.velocity_y -= num794 * 2.0;
        }
    }
    let (cx, cy) = r.center();
    r.rotation = to_rotation(pcx - cx, pcy - cy) + 1.57;
    state.extra[0] = flag56 as i32;
    if r.life > r.life_max / 2 {
        r.defense = 36;
        let mut num801 = 50;
        if flag56 {
            r.defense *= 2;
            num801 *= 2;
        }
        return wait(state, PH1_DAMAGE, service(S_DMG_SCALED, 0, 0, num801 as f32, 0.0));
    }
    r.defense = 10;
    let mut num809 = 70;
    if flag56 {
        r.defense *= 4;
        num809 *= 2;
    }
    wait(state, PH2_DAMAGE, service(S_DMG_SCALED, 0, 0, num809 as f32, 0.0))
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
        ps[0] = NpcPlayer { active: 1, position_x: 900.0, position_y: 9000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let mut ns = vec![NpcPeer::default(); NPC_SLOTS];
        for i in 1..4 {
            ns[i] = NpcPeer { active: 1, ai_style: 52, npc_type: 263, position_x: 500.0 + i as f32 * 50.0, position_y: 8800.0, width: 24, height: 24, ..NpcPeer::default() };
        }
        World { ps, ns }
    }

    fn plantera(life: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: 262, ai_style: 51, width: 86, height: 86, scale: 1.0, position_x: 600.0, position_y: 8800.0, life, life_max: 30000, time_left: 10, target: 255, old_target: 255, local_ai: [1.0, 0.0, 0.0, 0.0], ..NpcRecord::default() }
    }

    fn drive(state: &mut NpcAiState, w: &World, rng: &mut UnifiedRandom) -> Vec<(u16, i32)> {
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &w.ps, npcs: &w.ns };
        let mut seen = vec![];
        let mut c = advance(state, None, &ctx, rng).unwrap();
        while c.kind != NPC_CMD_DONE {
            seen.push((c.kind, c.ints[0]));
            let mut h = NpcHostResult::default();
            match (c.kind, c.ints[0]) {
                (NPC_CMD_SERVICE, S_SETUP) => h.bool_value = 1,
                (NPC_CMD_SERVICE, S_DMG_SCALED) | (NPC_CMD_SERVICE, S_DMG_PROJ) => h.int_value = c.floats[0] as i32,
                (NPC_CMD_SERVICE, S_HOOK_SUM) => {
                    h.int_value = 3;
                    h.float_value = 1800.0;
                }
                (NPC_CMD_SPAWN_NPC, _) | (NPC_CMD_SPAWN_PROJECTILE, _) => h.int_value = 10,
                _ => {}
            }
            h.record = state.record;
            h.record_changed = 1;
            h.rng = state.rng;
            c = advance(state, Some(&h), &ctx, rng).unwrap();
            assert!(seen.len() < 100);
        }
        seen
    }

    fn new_state(r: NpcRecord) -> NpcAiState {
        NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 51, record: r, input: NpcAiInput { max_tiles_y: 1200, world_surface: 300.0, ..NpcAiInput::default() }, ..NpcAiState::default() }
    }

    #[test]
    fn phase_one_moves_and_sets_damage() {
        let w = world();
        let mut state = new_state(plantera(30000));
        let mut rng = UnifiedRandom::new(5);
        let seen = drive(&mut state, &w, &mut rng);
        assert_eq!(seen[0], (NPC_CMD_SERVICE, S_SETUP));
        assert_eq!(seen[1], (NPC_CMD_SERVICE, S_DMG_SCALED));
        assert_eq!({ state.record.damage }, 50);
        assert_eq!({ state.record.defense }, 36);
        assert_eq!({ state.record.time_left }, ACTIVE_TIME);
        assert!({ state.record.velocity_x } != 0.0);
        assert_eq!({ state.record.local_ai }[1], 1.0);
    }

    #[test]
    fn first_tick_spawns_hooks_and_asks_for_the_centroid() {
        let w = world();
        let mut r = plantera(30000);
        r.local_ai[0] = 0.0;
        let mut state = new_state(r);
        let mut rng = UnifiedRandom::new(5);
        let seen = drive(&mut state, &w, &mut rng);
        assert_eq!(seen.iter().filter(|s| s.0 == NPC_CMD_SPAWN_NPC).count(), 3);
        assert!(seen.contains(&(NPC_CMD_SERVICE, S_HOOK_SUM)));
        assert_eq!({ state.record.local_ai }[0], 1.0);
    }

    #[test]
    fn phase_two_spawns_tentacles_and_gores() {
        let w = world();
        let mut r = plantera(10000);
        r.local_ai[1] = 400.0;
        let mut state = new_state(r);
        state.input.expert_mode = 1;
        let mut rng = UnifiedRandom::new(9);
        let seen = drive(&mut state, &w, &mut rng);
        // 8 tentacles + 3 hooks * 3 expert tentacles (each with an ai[3] service), the gore, the spore.
        assert_eq!(seen.iter().filter(|s| *s == &(NPC_CMD_SERVICE, S_SET_AI3)).count(), 9);
        assert_eq!(seen.iter().filter(|s| s.0 == NPC_CMD_SPAWN_NPC).count(), 8 + 9 + 1);
        assert!(seen.contains(&(NPC_CMD_PRESENTATION, P_GORE)));
        assert!(seen.contains(&(NPC_CMD_SERVICE, S_SET_VEL)));
        assert_eq!({ state.record.local_ai }[0], 2.0);
        assert_eq!({ state.record.local_ai }[1], 0.0);
        assert_eq!({ state.record.local_ai }[2], 1.0);
    }
}
