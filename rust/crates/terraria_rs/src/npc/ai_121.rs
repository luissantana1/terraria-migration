//! NPC AI style 121, Queen Slime (pristine `NPC.AI_121_QueenSlime` with `_FlyMovement` and `_GetDustColor`, NPC.cs
//! ~45674), as a phase machine over the shared pump (npc.rs).
//!
//! Native: the whole state machine, the flight (`AI_121_QueenSlime_FlyMovement`, with its CanHit and sloped-tile
//! probes on the native grid), CanHitLine, the size change, targeting and every `Main.rand` draw outside host calls.
//! Host: the light, the teleport spot search (`AI_015_KingSlime_FindTeleportSpot`, private; it writes localAI[1..3]),
//! the dust and gore (their colour draws in C#), the slam (sound, shockwave projectile, dust), the crystal ring, the
//! idle sound, and the minion burst when hurt (all its draws in C#). C# side: csharp/common/PortDiag/NpcStyle121.cs.
//!
//! Locals across yields: extra[0] `flag` (hidden), extra[1] `flag2` (second phase), extra[2] `num13` (slam delay),
//! scratch_f[0] `num3` (the scale target).

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation: `Lighting.AddLight(Center, 1, 0.7, 0.9)`.
pub const P_LIGHT: i32 = npc_family_id(121, 0);
/// Presentation: the case 1 (reappear) dust, ten with `velocity *= 2`.
pub const P_APPEAR_DUST: i32 = npc_family_id(121, 1);
/// Presentation: the case 2 (vanish) gore 1258.
pub const P_GORE: i32 = npc_family_id(121, 2);
/// Presentation: the case 2 (vanish) dust, ten with `velocity *= 0.5`.
pub const P_VANISH_DUST: i32 = npc_family_id(121, 3);
/// Presentation: the case 4 falling dust (four, the draws in C#).
pub const P_FALL_DUST: i32 = npc_family_id(121, 4);
/// Presentation: the case 5 charge dust (four, the draws in C#).
pub const P_CHARGE_DUST: i32 = npc_family_id(121, 5);
/// Service: bool = `AI_015_KingSlime_FindTeleportSpot(i1 != 0, ref localAI[1], ref localAI[2])`.
pub const S_TELEPORT: i32 = npc_family_id(121, 0);
/// Service: the landing slam: Item167 sound, projectile 922 (damage i1, unless a client), twenty dust.
pub const S_SLAM: i32 = npc_family_id(121, 1);
/// Service: the crystal ring: i2 projectiles 926 (damage i3) on a circle of i1 steps.
pub const S_RING: i32 = npc_family_id(121, 2);
/// Service: the minion burst when hurt (draws, spawns, SetDefaults, SendData in C#).
pub const S_MINIONS: i32 = npc_family_id(121, 3);

const PH_TELEPORT: u16 = 1;
const PH_TELEPORTED: u16 = 2;
const PH_SWITCH: u16 = 3;
const PH_CASE2_B: u16 = 4;
const PH_CASE4_B: u16 = 5;
const PH_POST: u16 = 6;
const PH_POST2: u16 = 7;
const PH_DONE: u16 = 8;

const RING_DAMAGE: i32 = 30;
const SLAM_DAMAGE: i32 = 40;
const LEASH_TILES: f32 = 500.0;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

/// `AI_121_QueenSlime_FlyMovement`.
fn fly(r: &mut NpcRecord, ctx: &NpcContext) -> Result<(), i32> {
    r.no_tile_collide = 1;
    r.no_gravity = 1;
    let speed = 12.0f32;
    let mut acc = 0.085f32;
    let hover = 250.0f32;
    target_closest(r, ctx, true)?;
    let (cx, cy) = r.center();
    let p = player(ctx, r.target);
    let (pcx, pcy) = p.center();
    let (mut dx, mut dy);
    if r.time_left > 10 {
        if !can_hit_player(r, &p)? {
            let mut found = false;
            dx = 0.0;
            dy = 0.0;
            for i in 0..16 {
                let up = (16 * i) as f32;
                let (tx, ty) = (((pcx + 0.0) as i32) >> 4, ((pcy + (0.0 - up)) as i32) >> 4);
                if crate::tile_grid::projectile_tile_solid_block(tx, ty, false, u16::MAX)? {
                    dx = pcx + 0.0 - cx;
                    dy = pcy + (0.0 - up + 16.0) - cy;
                    found = true;
                    break;
                }
            }
            if !found {
                dx = pcx - cx;
                dy = pcy - cy;
            }
        } else {
            dx = pcx + 0.0 - cx;
            dy = pcy + (0.0 - hover) - cy;
        }
    } else {
        dx = cx + 500.0 * r.direction as f32 - cx;
        dy = cy + (0.0 - hover) - cy;
    }
    let l = len(dx, dy);
    if dx.abs() < 40.0 {
        dx = r.velocity_x;
    }
    let lim = speed - 2.0;
    if l > 100.0 && ((r.velocity_x < 0.0 - lim && dx > 0.0) || (r.velocity_x > lim && dx < 0.0)) {
        acc *= 2.0;
    }
    if l < 40.0 {
        dx = r.velocity_x;
        dy = r.velocity_y;
    } else if l < 80.0 {
        let (nx, ny) = normalize(dx, dy);
        dx = nx * (speed * 0.65);
        dy = ny * (speed * 0.65);
    } else {
        let (nx, ny) = normalize(dx, dy);
        dx = nx * speed;
        dy = ny * speed;
    }
    simple_fly_movement(r, (dx, dy), acc);
    r.rotation = r.velocity_x * 0.1;
    if r.rotation > 0.5 {
        r.rotation = 0.5;
    }
    if r.rotation < -0.5 {
        r.rotation = -0.5;
    }
    Ok(())
}

fn near(r: &NpcRecord, p: &NpcPlayer) -> bool {
    let (cx, _) = r.center();
    let (pcx, _) = p.center();
    (cx - pcx).abs() / 16.0 <= LEASH_TILES
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let client = input.net_mode == 1;
    match state.phase {
        0 => {
            let r = &mut state.record;
            state.scratch_f[0] = 1.0;
            state.extra[0] = 0;
            state.extra[1] = (r.life <= r.life_max / 2) as i32;
            if r.local_ai[0] == 0.0 {
                r.ai[1] = -100.0;
                r.local_ai[0] = r.life_max as f32;
                target_closest(r, ctx, true)?;
                r.net_update = 1;
            }
            yld(state, PH_TELEPORT, pres(P_LIGHT, &[], &[]))
        }
        PH_TELEPORT => {
            let flag2 = state.extra[1] != 0;
            let r = &mut state.record;
            let far = |r: &NpcRecord| {
                let p = player(ctx, r.target);
                let (cx, _) = r.center();
                p.dead != 0 || (cx - p.center().0).abs() / 16.0 > LEASH_TILES
            };
            if far(r) {
                target_closest(r, ctx, true)?;
                if far(r) {
                    encourage_despawn(r, 10);
                    let (pcx, _) = player(ctx, r.target).center();
                    let (cx, _) = r.center();
                    r.direction = if pcx < cx { 1 } else { -1 };
                }
            }
            let p = player(ctx, r.target);
            if p.dead == 0 && r.time_left > 10 && !flag2 && r.ai[3] >= 300.0 && r.ai[0] == 0.0 && r.velocity_y == 0.0 {
                r.ai[0] = 2.0;
                r.ai[1] = 0.0;
                if !client {
                    r.net_update = 1;
                    target_closest(r, ctx, false)?;
                    let p = player(ctx, r.target);
                    let (pcx, pcy) = p.center();
                    let (cx, cy) = r.center();
                    let mut anti_cheese = false;
                    if r.ai[3] >= 360.0 || len(pcx - cx, pcy - cy) > 2000.0 {
                        if r.ai[3] >= 360.0 {
                            r.ai[3] = 360.0;
                        }
                        anti_cheese = true;
                    }
                    return yld(state, PH_TELEPORTED, svc(S_TELEPORT, &[anti_cheese as i32], &[]));
                }
            }
            goto(state, PH_SWITCH)
        }
        PH_TELEPORTED => {
            if answer(host)?.bool_value == 0 {
                state.record.ai[3] = 0.0;
            }
            goto(state, PH_SWITCH)
        }
        PH_SWITCH => switch(state, ctx, rng),
        PH_CASE2_B => {
            let flag = state.extra[0] != 0;
            let r = &mut state.record;
            if r.ai[1] >= 60.0 && !client {
                let (bx, by) = (r.local_ai[1], r.local_ai[2]);
                r.position_x = bx - r.width as f32 / 2.0;
                r.position_y = by - r.height as f32;
                r.ai[0] = 1.0;
                r.ai[1] = 0.0;
                r.net_update = 1;
            }
            if client && r.ai[1] >= 120.0 {
                r.ai[0] = 1.0;
                r.ai[1] = 0.0;
            }
            if !flag {
                return yld(state, PH_POST, pres(P_VANISH_DUST, &[], &[]));
            }
            goto(state, PH_POST)
        }
        PH_CASE4_B => {
            let flag2 = state.extra[1] != 0;
            let n13 = state.extra[2] as f32;
            let r = &mut state.record;
            r.velocity_x *= 0.8;
            let n16 = r.ai[1];
            r.ai[1] += 1.0;
            if r.ai[1] >= n13 {
                if n16 < n13 {
                    r.net_update = 1;
                }
                if flag2 && r.ai[1] > n13 + 120.0 {
                    r.ai[0] = 0.0;
                    r.ai[1] = 0.0;
                    r.ai[2] = 0.0;
                    r.velocity_y *= 0.8;
                    r.net_update = 1;
                    return goto(state, PH_POST);
                }
                r.velocity_y += 1.0;
                let mut cap = 14.0f32;
                if input.get_good_world != 0 {
                    r.velocity_y += 1.0;
                    cap = 15.99;
                }
                if r.velocity_y == 0.0 {
                    r.velocity_y = 0.01;
                }
                if r.velocity_y >= cap {
                    r.velocity_y = cap;
                }
            } else {
                r.velocity_y *= 0.8;
            }
            goto(state, PH_POST)
        }
        PH_POST => {
            let flag = state.extra[0] as u8;
            let num3 = state.scratch_f[0];
            let r = &mut state.record;
            r.dont_take_damage = flag;
            r.hide = flag;
            if num3 != r.scale {
                r.position_x += (r.width / 2) as f32;
                r.position_y += r.height as f32;
                r.scale = num3;
                r.width = (114.0 * r.scale) as i32;
                r.height = (100.0 * r.scale) as i32;
                r.position_x -= (r.width / 2) as f32;
                r.position_y -= r.height as f32;
            }
            if r.life <= 0 {
                return done(state);
            }
            if next_max(rng, 360)? == 0 {
                let (x, y) = (r.position_x as i32, r.position_y as i32);
                return yld(state, PH_POST2, sound(65, x, y, 1));
            }
            goto(state, PH_POST2)
        }
        PH_POST2 => {
            if client {
                return done(state);
            }
            let flag2 = state.extra[1] != 0;
            let r = &mut state.record;
            if r.local_ai[0] >= (r.life_max / 2) as f32 && r.life < r.life_max / 2 {
                r.local_ai[0] = r.life as f32;
                r.ai[0] = 0.0;
                r.ai[1] = 0.0;
                r.ai[2] = 0.0;
                r.net_update = 1;
            }
            let n20 = if flag2 { (r.life_max as f32 * 0.015) as i32 } else { (r.life_max as f32 * 0.02) as i32 };
            if !(((r.life + n20) as f32) < r.local_ai[0]) {
                return done(state);
            }
            r.local_ai[0] = r.life as f32;
            yld(state, PH_DONE, svc(S_MINIONS, &[], &[]))
        }
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// From the line-of-sight tick to the end of the switch; yields at most one host command (resuming at the case's
/// continuation or PH_POST).
fn switch(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let client = input.net_mode == 1;
    let good = input.get_good_world != 0;
    let flag2 = state.extra[1] != 0;
    let r = &mut state.record;
    {
        let p = player(ctx, r.target);
        let (cx, cy) = r.center();
        let (pcx, pcy) = p.center();
        let blocked = !flag2 && (!crate::tile_grid::projectile_can_hit_line(cx, cy, 0, 0, pcx, pcy, 0, 0, input.max_tiles_x, input.max_tiles_y)? || (r.position_y - (p.position_y + p.height as f32)).abs() > 320.0);
        if blocked {
            r.ai[3] += 1.5;
        } else {
            let n5 = r.ai[3];
            r.ai[3] -= 1.0;
            if r.ai[3] < 0.0 {
                if !client && n5 > 0.0 {
                    r.net_update = 1;
                }
                r.ai[3] = 0.0;
            }
        }
    }
    if r.time_left <= 10 && ((flag2 && r.ai[0] != 0.0) || (!flag2 && r.ai[0] != 3.0)) {
        r.ai[0] = if flag2 { 0.0 } else { 3.0 };
        r.ai[1] = 0.0;
        r.ai[2] = 0.0;
        r.ai[3] = 0.0;
        r.net_update = 1;
    }
    r.no_tile_collide = 0;
    r.no_gravity = 0;
    if flag2 {
        r.local_ai[3] += 1.0;
        if r.local_ai[3] >= 24.0 {
            r.local_ai[3] = 0.0;
        }
        if r.ai[0] == 4.0 && r.ai[2] == 1.0 {
            r.local_ai[3] = 6.0;
        }
        if r.ai[0] == 5.0 && r.ai[2] != 1.0 {
            r.local_ai[3] = 7.0;
        }
    }
    match r.ai[0] as i32 {
        0 => {
            if flag2 {
                fly(r, ctx)?;
            } else {
                r.no_tile_collide = 0;
                r.no_gravity = 0;
                if r.velocity_y == 0.0 {
                    r.velocity_x *= 0.8;
                    if (r.velocity_x as f64) > -0.1 && (r.velocity_x as f64) < 0.1 {
                        r.velocity_x = 0.0;
                    }
                }
            }
            if !(r.time_left <= 10 || (!flag2 && r.velocity_y != 0.0)) {
                r.ai[1] += 1.0;
                let n10 = if flag2 { 120.0 } else { 60.0 };
                if r.ai[1] > n10 {
                    r.ai[1] = 0.0;
                    if flag2 {
                        let p = player(ctx, r.target);
                        let n11 = next_max(rng, 2)?;
                        r.ai[0] = if n11 != 1 { 4.0 } else { 5.0 };
                        if r.ai[0] == 4.0 {
                            r.ai[2] = 1.0;
                            let (pcx, _) = p.center();
                            let (cx, _) = r.center();
                            if p.active != 0 && p.dead == 0 && (p.position_y + (p.height as f32) < r.position_y + r.height as f32 || (pcx - cx).abs() > 250.0) {
                                r.ai[0] = 5.0;
                                r.ai[2] = 0.0;
                            }
                        }
                    } else {
                        r.ai[0] = match next_max(rng, 3)? {
                            1 => 4.0,
                            2 => 5.0,
                            _ => 3.0,
                        };
                    }
                    r.net_update = 1;
                }
            }
            goto(state, PH_POST)
        }
        1 => {
            r.rotation = 0.0;
            r.ai[1] += 1.0;
            let t = clamp(r.ai[1] / 30.0, 0.0, 1.0);
            state.scratch_f[0] = 0.5 + t * 0.5;
            if r.ai[1] >= 30.0 && !client {
                r.ai[0] = 0.0;
                r.ai[1] = 0.0;
                r.net_update = 1;
                target_closest(r, ctx, true)?;
            }
            if client && r.ai[1] >= 60.0 {
                r.ai[0] = 0.0;
                r.ai[1] = 0.0;
                target_closest(r, ctx, true)?;
            }
            yld(state, PH_POST, pres(P_APPEAR_DUST, &[], &[]))
        }
        2 => {
            r.rotation = 0.0;
            r.ai[1] += 1.0;
            let t = clamp((60.0 - r.ai[1]) / 60.0, 0.0, 1.0);
            state.scratch_f[0] = 0.5 + t * 0.5;
            if r.ai[1] >= 60.0 {
                state.extra[0] = 1;
            }
            if r.ai[1] == 60.0 {
                return yld(state, PH_CASE2_B, pres(P_GORE, &[], &[]));
            }
            goto(state, PH_CASE2_B)
        }
        3 => {
            r.rotation = 0.0;
            if r.velocity_y == 0.0 {
                r.velocity_x *= 0.8;
                if (r.velocity_x as f64) > -0.1 && (r.velocity_x as f64) < 0.1 {
                    r.velocity_x = 0.0;
                }
                r.ai[1] += 4.0;
                if (r.life as f64) < r.life_max as f64 * 0.66 {
                    r.ai[1] += 4.0;
                }
                if (r.life as f64) < r.life_max as f64 * 0.33 {
                    r.ai[1] += 4.0;
                }
                if r.ai[1] >= 0.0 {
                    r.net_update = 1;
                    target_closest(r, ctx, true)?;
                    let dir = r.direction as f32;
                    if r.ai[2] == 3.0 {
                        r.velocity_y = -13.0;
                        r.velocity_x += 3.5 * dir;
                        r.ai[1] = 0.0;
                        r.ai[2] = 0.0;
                        if r.time_left > 10 {
                            r.ai[0] = 0.0;
                        } else {
                            r.ai[1] = -60.0;
                        }
                    } else if r.ai[2] == 2.0 {
                        r.velocity_y = -6.0;
                        r.velocity_x += 4.5 * dir;
                        r.ai[1] = -40.0;
                        r.ai[2] += 1.0;
                    } else {
                        r.velocity_y = -8.0;
                        r.velocity_x += 4.0 * dir;
                        r.ai[1] = -40.0;
                        r.ai[2] += 1.0;
                    }
                }
            } else if r.target < 255 {
                let cap = if good { 7.0f32 } else { 3.0 };
                let d = r.direction;
                if (d == 1 && r.velocity_x < cap) || (d == -1 && r.velocity_x > 0.0 - cap) {
                    if (d == -1 && (r.velocity_x as f64) < 0.1) || (d == 1 && (r.velocity_x as f64) > -0.1) {
                        r.velocity_x += 0.2 * d as f32;
                    } else {
                        r.velocity_x *= 0.93;
                    }
                }
            }
            goto(state, PH_POST)
        }
        4 => {
            r.rotation *= 0.9;
            r.no_tile_collide = 1;
            r.no_gravity = 1;
            if r.ai[2] == 1.0 {
                r.no_tile_collide = 0;
                r.no_gravity = 0;
                let mut n13 = if flag2 { 10 } else { 30 };
                if good {
                    n13 = 0;
                }
                state.extra[2] = n13;
                if r.velocity_y == 0.0 {
                    r.ai[0] = 0.0;
                    r.ai[1] = 0.0;
                    r.ai[2] = 0.0;
                    r.net_update = 1;
                    return yld(state, PH_CASE4_B, svc(S_SLAM, &[SLAM_DAMAGE], &[]));
                } else if r.ai[1] >= n13 as f32 {
                    return yld(state, PH_CASE4_B, pres(P_FALL_DUST, &[], &[]));
                }
                return goto(state, PH_CASE4_B);
            }
            if !client && r.ai[1] == 0.0 {
                target_closest(r, ctx, true)?;
                r.net_update = 1;
            }
            r.ai[1] += 1.0;
            if r.ai[1] >= 30.0 {
                if r.ai[1] >= 60.0 {
                    r.ai[1] = 60.0;
                    if !client {
                        r.ai[1] = 0.0;
                        r.ai[2] = 1.0;
                        r.velocity_y = -3.0;
                        r.net_update = 1;
                    }
                }
                let p = player(ctx, r.target);
                let (mut tx, mut ty) = r.center();
                if p.dead == 0 && p.active != 0 && near(r, &p) {
                    (tx, ty) = p.center();
                }
                ty -= 384.0;
                if r.velocity_y == 0.0 {
                    let (cx, cy) = r.center();
                    let (nx, ny) = safe_normalize(tx - cx, ty - cy, (0.0, 0.0));
                    r.velocity_x = nx * 20.0;
                    r.velocity_y = ny * 20.0;
                } else {
                    r.velocity_y *= 0.95;
                }
            }
            goto(state, PH_POST)
        }
        5 => {
            r.rotation *= 0.9;
            r.no_tile_collide = 1;
            r.no_gravity = 1;
            if flag2 {
                r.ai[3] = 0.0;
            }
            if r.ai[2] == 1.0 {
                r.ai[1] += 1.0;
                if !(r.ai[1] >= 10.0) {
                    return goto(state, PH_POST);
                }
                let mut ring = None;
                if !client {
                    let n6 = if good { 15 } else { 10 };
                    let n7 = if flag2 { n6 } else { 6 };
                    ring = Some(svc(S_RING, &[n6, n7, RING_DAMAGE], &[]));
                }
                r.ai[0] = 0.0;
                r.ai[1] = 0.0;
                r.ai[2] = 0.0;
                r.net_update = 1;
                return match ring {
                    Some(c) => yld(state, PH_POST, c),
                    None => goto(state, PH_POST),
                };
            }
            if !client && r.ai[1] == 0.0 {
                target_closest(r, ctx, true)?;
                r.net_update = 1;
            }
            r.ai[1] += 1.0;
            if r.ai[1] >= 50.0 {
                r.ai[1] = 50.0;
                if !client {
                    r.ai[1] = 0.0;
                    r.ai[2] = 1.0;
                    r.net_update = 1;
                }
            }
            // The dust reads only the centre; the flight changes only the velocity, so it runs first.
            if flag2 {
                fly(r, ctx)?;
            }
            yld(state, PH_POST, pres(P_CHARGE_DUST, &[flag2 as i32], &[]))
        }
        _ => goto(state, PH_POST),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_012::kit::test_support::*;
    use super::*;

    fn queen() -> NpcRecord {
        let mut r = record(121, 657);
        r.width = 114;
        r.height = 100;
        r.local_ai[0] = 1000.0;
        r
    }

    #[test]
    fn grounded_queen_settles_and_counts() {
        let (ps, ns) = kit_tables();
        let input = NpcAiInput { max_tiles_x: 8400, max_tiles_y: 2400, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 121, input, record: queen(), ..NpcAiState::default() };
        let c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        assert_eq!((c.kind, c.ints[0]), (NPC_CMD_PRESENTATION, P_LIGHT));
        // The line-of-sight probe needs the native grid; without one production falls back to managed.
        let h = NpcHostResult { record: state.record, record_changed: 1, ..NpcHostResult::default() };
        let _ = advance(&mut state, Some(&h), &ctx, &mut rng);
    }

    #[test]
    fn post_resizes_and_bursts_minions_when_hurt() {
        let (ps, ns) = kit_tables();
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(3);
        let mut r = queen();
        r.life = 900; // 900 + 20 < 1000
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 121, input, record: r, phase: PH_POST, waiting: NPC_CMD_PRESENTATION, ..NpcAiState::default() };
        state.scratch_f[0] = 0.5;
        let h = NpcHostResult { record: state.record, record_changed: 1, ..NpcHostResult::default() };
        let mut c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("post");
        if c.kind == NPC_CMD_SOUND {
            let h2 = NpcHostResult { record: state.record, record_changed: 1, ..NpcHostResult::default() };
            c = advance(&mut state, Some(&h2), &ctx, &mut rng).expect("post2");
        }
        assert_eq!((c.kind, c.ints[0]), (NPC_CMD_SERVICE, S_MINIONS));
        assert_eq!(({ state.record.width }, { state.record.height }), (57, 50));
        assert_eq!({ state.record.local_ai }[0], 900.0);
    }
}
