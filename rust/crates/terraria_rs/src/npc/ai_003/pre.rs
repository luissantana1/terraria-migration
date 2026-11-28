//! Style 3, pristine NPC.cs 56497..57691: the gnome stone check and the per-type blocks before the shared walk
//! (466, 166, 461, 586, 379/380, 383, 482, 631, 480, 471, 419, 415, 428, 427, 590/591, 111).
//!
//! Locals over yields: scratch[0..3] the gnome (stone, tile x, tile y, solid floor); scratch[0] the 379/380/111 leader
//! index; scratch_f[0..1] the 471 dust origin.

use super::util::*;
use super::*;

pub(crate) const PH_START: u16 = 0;
const PH_GNOME_WIND: u16 = 1;
const PH_GNOME_STONE: u16 = 2;
const PH_GNOME_DUST_DONE: u16 = 3;
const PH_GNOME_PLACED: u16 = 4;
const PH_466: u16 = 10;
const PH_166: u16 = 20;
const PH_461: u16 = 30;
const PH_461_KB: u16 = 31;
const PH_586: u16 = 40;
const PH_586_FX: u16 = 41;
const PH_379: u16 = 50;
const PH_379_PEER: u16 = 51;
const PH_383: u16 = 60;
const PH_383_SPAWNED: u16 = 61;
const PH_383_SHIELD: u16 = 62;
const PH_482: u16 = 70;
const PH_631: u16 = 80;
const PH_631_SHOT: u16 = 81;
const PH_631_END: u16 = 82;
const PH_480: u16 = 90;
const PH_480_CHARGE: u16 = 91;
const PH_480_GAZE_FX: u16 = 92;
const PH_480_GAZE: u16 = 93;
const PH_471: u16 = 100;
const PH_471_SPAWN30: u16 = 101;
const PH_471_KB: u16 = 102;
const PH_471_MODES: u16 = 103;
const PH_471_SPAWN472: u16 = 104;
const PH_471_DUST: u16 = 105;
const PH_419: u16 = 110;
const PH_415: u16 = 120;
const PH_415_DUST: u16 = 121;
const PH_415_SPAWN: u16 = 122;
const PH_428: u16 = 130;
const PH_428_TRANSFORM: u16 = 131;
const PH_428_DUST: u16 = 132;
const PH_427: u16 = 140;
const PH_427_TRANSFORM: u16 = 141;
const PH_427_DUST: u16 = 142;
const PH_590: u16 = 150;
const PH_590_DONE: u16 = 151;
const PH_111: u16 = 160;

const NEXT: u16 = super::mid::PH_START;

/// `AI_003_Gnomes_ShouldTurnToStone`: `Some` when it is known natively, `None` when it needs `InAPlaceWithWind` (day,
/// not remix; the host answers S_WIND).
pub(crate) fn gnome_should_turn_to_stone(r: &NpcRecord, input: &NpcAiInput) -> Option<bool> {
    if input.remix_world != 0 {
        return Some(r.position_y / 16.0 > (input.max_tiles_y - 350) as f32);
    }
    if input.day_time != 0 {
        return None;
    }
    Some(false)
}

pub(crate) fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        PH_START => {
            let r = &mut state.record;
            let p = tp(ctx, r.target)?;
            if p.position_y + p.height as f32 == r.position_y + r.height as f32 {
                r.direction_y = -1;
            }
            state.extra[0] = 0;
            if r.npc_type == 624 {
                return Ok(match gnome_should_turn_to_stone(r, &input) {
                    Some(stone) => {
                        state.scratch[0] = stone as i32;
                        Flow::Go(PH_GNOME_STONE)
                    }
                    None => Flow::Yield(PH_GNOME_WIND, svc(S_WIND, 0, 0)),
                });
            }
            Ok(Flow::Go(PH_466))
        }
        PH_GNOME_WIND => {
            state.scratch[0] = (take(host)?.bool_value != 0) as i32;
            Ok(Flow::Go(PH_GNOME_STONE))
        }
        PH_GNOME_STONE => {
            if state.scratch[0] == 0 {
                return Ok(Flow::Go(PH_466));
            }
            let r = &state.record;
            let (cx, _) = r.center();
            let num = (cx / 16.0) as i32;
            let num2 = (bottom(r).1 / 16.0) as i32;
            // SolidTileAllowBottomSlope only reads the grid: it is evaluated before the first puff, which draws on the host.
            let solid = wg_solid_allow_bottom_slope(num, num2)?;
            state.scratch[1] = num;
            state.scratch[2] = num2;
            state.scratch[3] = solid as i32;
            Ok(Flow::Yield(PH_GNOME_DUST_DONE, pres(P_GNOME_DUST, if solid { 6 } else { 1 })))
        }
        PH_GNOME_DUST_DONE => {
            take(host)?;
            if state.scratch[3] != 0 && input.net_mode != 1 {
                return Ok(Flow::Yield(PH_GNOME_PLACED, svc(S_GNOME_PLACE, state.scratch[1], state.scratch[2])));
            }
            Ok(Flow::Go(PH_466))
        }
        PH_GNOME_PLACED => {
            if take(host)?.bool_value != 0 {
                let r = &mut state.record;
                r.life = 0;
                r.active = 0;
                return Ok(Flow::Done);
            }
            Ok(Flow::Go(PH_466))
        }
        PH_466 => {
            if state.record.npc_type != 466 {
                return Ok(Flow::Go(PH_166));
            }
            let num5 = 200;
            if state.record.ai[2] == 0.0 {
                state.record.alpha = num5;
                target_closest(&mut state.record, ctx, true)?;
                let r = &mut state.record;
                let p = tp(ctx, r.target)?;
                let (cx, cy) = r.center();
                let (px, py) = p.center();
                if p.dead == 0 && len(px - cx, py - cy) < 170.0 {
                    r.ai[2] = -16.0;
                }
                if r.velocity_x != 0.0 || r.velocity_y < 0.0 || r.velocity_y > 2.0 || r.just_hit != 0 {
                    r.ai[2] = -16.0;
                }
                return Ok(Flow::Done);
            }
            let r = &mut state.record;
            if r.ai[2] < 0.0 {
                if r.alpha > 0 {
                    r.alpha -= num5 / 16;
                    if r.alpha < 0 {
                        r.alpha = 0;
                    }
                }
                r.ai[2] += 1.0;
                if r.ai[2] == 0.0 {
                    r.ai[2] = 1.0;
                    r.velocity_x = (r.direction * 2) as f32;
                }
                return Ok(Flow::Done);
            }
            r.alpha = 0;
            Ok(Flow::Go(PH_166))
        }
        PH_166 => {
            if state.record.npc_type != 166 {
                return Ok(Flow::Go(PH_461));
            }
            if input.net_mode != 1 && nmax(rng, 240)? == 0 {
                let v = nrange(rng, -480, -60)?;
                let r = &mut state.record;
                r.ai[2] = v as f32;
                r.net_update = 1;
            }
            if state.record.ai[2] < 0.0 {
                target_closest(&mut state.record, ctx, true)?;
                let r = &mut state.record;
                if r.just_hit != 0 {
                    r.ai[2] = 0.0;
                }
                let p = tp(ctx, r.target)?;
                if can_hit_centers(r, &p, 1)? {
                    r.ai[2] = 0.0;
                }
            }
            let r = &mut state.record;
            if r.ai[2] < 0.0 {
                r.velocity_x *= 0.9;
                zero_small_vx(r, 0.1);
                r.ai[2] += 1.0;
                if r.ai[2] == 0.0 {
                    r.velocity_x = r.direction as f32 * 0.1;
                }
                return Ok(Flow::Done);
            }
            Ok(Flow::Go(PH_461))
        }
        PH_461 => {
            if state.record.npc_type != 461 {
                return Ok(Flow::Go(PH_586));
            }
            if state.record.wet != 0 {
                {
                    let r = &mut state.record;
                    r.knock_back_resist = 0.0;
                    r.ai[3] = -0.10101;
                    r.no_gravity = 1;
                    let (cx, cy) = r.center();
                    r.width = 34;
                    r.height = 24;
                    r.position_x = cx - (r.width / 2) as f32;
                    r.position_y = cy - (r.height / 2) as f32;
                }
                target_closest(&mut state.record, ctx, true)?;
                return swim(state, ctx, false);
            }
            Ok(Flow::Yield(PH_461_KB, svc_f(S_KB, 0.4, 0.0)))
        }
        PH_461_KB => {
            take(host)?;
            let r = &mut state.record;
            r.no_gravity = 0;
            let (cx, cy) = r.center();
            r.width = 18;
            r.height = 40;
            r.position_x = cx - (r.width / 2) as f32;
            r.position_y = cy - (r.height / 2) as f32;
            if r.ai[3] == -0.10101 {
                r.ai[3] = 0.0;
                let mut num7 = len(r.velocity_x, r.velocity_y);
                num7 *= 2.0;
                if num7 > 10.0 {
                    num7 = 10.0;
                }
                let (nx, ny) = xna_normalize(r.velocity_x, r.velocity_y);
                r.velocity_x = nx * num7;
                r.velocity_y = ny * num7;
                if r.velocity_x < 0.0 {
                    r.direction = -1;
                }
                if r.velocity_x > 0.0 {
                    r.direction = 1;
                }
                r.sprite_direction = r.direction;
            }
            Ok(Flow::Go(PH_586))
        }
        PH_586 => {
            if state.record.npc_type != 586 {
                return Ok(Flow::Go(PH_379));
            }
            let burst = state.record.alpha == 255;
            if burst {
                target_closest(&mut state.record, ctx, true)?;
                let r = &mut state.record;
                r.sprite_direction = r.direction;
                r.velocity_y = -6.0;
                r.net_update = 1;
            }
            let r = &mut state.record;
            r.alpha -= 15;
            if r.alpha < 0 {
                r.alpha = 0;
            }
            // The burst reads only position/velocity, which the alpha update leaves alone: one presentation does both.
            Ok(Flow::Yield(PH_586_FX, pres(P_586_FX, burst as i32)))
        }
        PH_586_FX => {
            take(host)?;
            if state.record.wet != 0 {
                {
                    let r = &mut state.record;
                    r.knock_back_resist = 0.0;
                    r.ai[3] = -0.10101;
                    r.no_gravity = 1;
                    let (cx, cy) = r.center();
                    r.position_x = cx - (r.width / 2) as f32;
                    r.position_y = cy - (r.height / 2) as f32;
                }
                target_closest(&mut state.record, ctx, true)?;
                return swim(state, ctx, true);
            }
            let r = &mut state.record;
            r.no_gravity = 0;
            let (cx, cy) = r.center();
            r.position_x = cx - (r.width / 2) as f32;
            r.position_y = cy - (r.height / 2) as f32;
            if r.ai[3] == -0.10101 {
                r.ai[3] = 0.0;
                let mut num10 = len(r.velocity_x, r.velocity_y);
                num10 *= 2.0;
                if num10 > 15.0 {
                    num10 = 15.0;
                }
                let (nx, ny) = xna_normalize(r.velocity_x, r.velocity_y);
                r.velocity_x = nx * num10;
                r.velocity_y = ny * num10;
                if r.velocity_x < 0.0 {
                    r.direction = -1;
                }
                if r.velocity_x > 0.0 {
                    r.direction = 1;
                }
                r.sprite_direction = r.direction;
            }
            Ok(Flow::Go(PH_379))
        }
        PH_379 => {
            let ty = state.record.npc_type;
            if ty != 379 && ty != 380 {
                return Ok(Flow::Go(PH_383));
            }
            if state.record.ai[3] < 0.0 {
                let r = &mut state.record;
                r.direction_y = -1;
                set_flag(state, F_JUMP, false);
                let r = &mut state.record;
                r.damage = 0;
                r.velocity_x *= 0.93;
                zero_small_vx(r, 0.1);
                let num11 = (-r.ai[3] - 1.0) as i32;
                let (lx, _) = peer(ctx, num11)?.center();
                let (cx, _) = r.center();
                let num12 = sign(lx - cx)?;
                if num12 != r.direction {
                    r.velocity_x = 0.0;
                    r.direction = num12;
                    r.net_update = 1;
                }
                if r.just_hit != 0 && input.net_mode != 1 {
                    // Main.npc[num11].localAI[0] is not in the peer table: the host checks it and sets it.
                    return Ok(Flow::Yield(PH_379_PEER, svc(S_PEER_LOCALAI, num11, 0)));
                }
                return Ok(cultist_wait(state));
            }
            let r = &mut state.record;
            if r.ai[0] >= 1000.0 {
                r.ai[0] = 0.0;
            }
            r.damage = r.def_damage;
            Ok(Flow::Go(PH_383))
        }
        PH_379_PEER => {
            take(host)?;
            Ok(cultist_wait(state))
        }
        PH_383 => {
            let r = &state.record;
            if r.npc_type == 383 && r.ai[2] == 0.0 && r.local_ai[0] == 0.0 && input.net_mode != 1 {
                return Ok(Flow::Yield(PH_383_SPAWNED, svc(S_383_SPAWN, 0, 0)));
            }
            Ok(Flow::Go(PH_383_SHIELD))
        }
        PH_383_SPAWNED => {
            take(host)?;
            Ok(Flow::Go(PH_383_SHIELD))
        }
        PH_383_SHIELD => {
            if state.record.npc_type == 383 {
                let num14 = state.record.ai[2] as i32 - 1;
                let shielded = num14 != -1 && {
                    let n = peer(ctx, num14)?;
                    n.active != 0 && n.npc_type == 384
                };
                let r = &mut state.record;
                if shielded {
                    r.dont_take_damage = 1;
                } else {
                    r.dont_take_damage = 0;
                    r.ai[2] = 0.0;
                    if r.local_ai[0] == -1.0 {
                        r.local_ai[0] = 180.0;
                    }
                    if r.local_ai[0] > 0.0 {
                        r.local_ai[0] -= 1.0;
                    }
                }
            }
            Ok(Flow::Go(PH_482))
        }
        PH_482 => {
            if state.record.npc_type != 482 {
                return Ok(Flow::Go(PH_631));
            }
            let r = &mut state.record;
            let num15 = 300.0f32;
            let num16 = 120.0f32;
            r.dont_take_damage = 0;
            if r.ai[2] < 0.0 {
                r.dont_take_damage = 1;
                r.ai[2] += 1.0;
                r.velocity_x *= 0.9;
                if (r.velocity_x.abs() as f64) < 0.001 {
                    r.velocity_x = 0.001 * r.direction as f32;
                }
                if r.velocity_y.abs() > 1.0 {
                    r.ai[2] += 10.0;
                }
                if r.ai[2] >= 0.0 {
                    r.net_update = 1;
                    r.velocity_x += r.direction as f32 * 0.3;
                }
                return Ok(Flow::Done);
            }
            if r.ai[2] < num15 {
                if r.just_hit != 0 {
                    r.ai[2] += 15.0;
                }
                r.ai[2] += 1.0;
            } else if r.velocity_y == 0.0 {
                r.ai[2] = -num16;
                r.net_update = 1;
            }
            Ok(Flow::Go(PH_631))
        }
        PH_631 => {
            if state.record.npc_type != 631 {
                return Ok(Flow::Go(PH_480));
            }
            {
                let t = state.record.target;
                let retarget = t < 0 || t == 255 || {
                    let p = tp(ctx, t)?;
                    p.dead != 0 || p.active == 0
                };
                if retarget {
                    let face = state.record.ai[2] > 0.0;
                    target_closest(&mut state.record, ctx, face)?;
                }
            }
            let r = &mut state.record;
            let player = tp(ctx, r.target)?;
            let (cx, cy) = r.center();
            let (px, py) = player.center();
            let flag2 = player.dead == 0 && player.active != 0 && len(cx - px, cy - py) < 320.0;
            let num17 = 100.0f32;
            let num18 = 32.0f32;
            if r.ai[2] == 0.0 {
                r.ai[3] = 65.0;
                if flag2 && can_hit_player_first(r, &player)? {
                    r.ai[2] = num17;
                    r.ai[3] = 0.0;
                    r.velocity_x = r.direction as f32 * 0.01;
                    r.net_update = 1;
                }
                return Ok(Flow::Go(PH_480));
            }
            if r.ai[2] < num17 {
                r.ai[2] += 1.0;
                r.velocity_x *= 0.9;
                if (r.velocity_x.abs() as f64) < 0.001 {
                    r.velocity_x = 0.0;
                }
                if r.velocity_y.abs() > 1.0 {
                    r.ai[2] = 0.0;
                }
                if r.ai[2] == num17 - num18 / 2.0 && input.net_mode != 1 && !hitbox_intersects(r, &player) && can_hit_player_first(r, &player)? {
                    let num19 = 8.0f32;
                    let (c5x, c5y) = r.center();
                    let (dx, dy) = xna_normalize(px - c5x, py - c5y);
                    let (mut v5x, mut v5y) = (dx * num19, dy * num19);
                    if v5x.is_nan() || v5y.is_nan() {
                        v5x = r.direction as f32 * num19;
                        v5y = 0.0;
                    }
                    let num20 = 20;
                    let (rx, ry) = random_vector2(rng, -0.8, 0.8);
                    let (vx, vy) = safe_normalize(v5x + rx, v5y + ry);
                    let c = projectile(state, c5x, c5y, vx * num19, vy * num19, 909, num20, 1.0, 0.0, 0.0);
                    return Ok(Flow::Yield(PH_631_SHOT, c));
                }
                return Ok(Flow::Go(PH_631_END));
            }
            if r.velocity_y == 0.0 && flag2 && (hitbox_intersects(r, &player) || can_hit_player_first(r, &player)?) {
                r.ai[2] = num17 - num18;
                r.net_update = 1;
            }
            Ok(Flow::Go(PH_480))
        }
        PH_631_SHOT => {
            take(host)?;
            Ok(Flow::Go(PH_631_END))
        }
        PH_631_END => {
            let r = &mut state.record;
            if r.ai[2] >= 100.0 {
                r.ai[2] = 100.0;
                r.ai[3] = 0.0;
                r.velocity_x = r.direction as f32 * 0.01;
                r.net_update = 1;
            }
            Ok(Flow::Done)
        }
        PH_480 => {
            if state.record.npc_type != 480 {
                return Ok(Flow::Go(PH_471));
            }
            medusa(state, ctx)
        }
        PH_480_CHARGE => {
            take(host)?;
            Ok(Flow::Done)
        }
        PH_480_GAZE_FX => {
            take(host)?;
            if input.net_mode == 2 {
                return Ok(Flow::Done);
            }
            Ok(Flow::Yield(PH_480_GAZE, svc(S_480_GAZE, 0, 0)))
        }
        PH_480_GAZE => {
            take(host)?;
            Ok(Flow::Done)
        }
        PH_471 => {
            if state.record.npc_type != 471 {
                return Ok(Flow::Go(PH_419));
            }
            let r = &mut state.record;
            if r.ai[3] < 0.0 {
                r.knock_back_resist = 0.0;
                r.defense = (r.def_defense as f64 * 1.1) as i32;
                r.no_gravity = 1;
                r.no_tile_collide = 1;
                if r.velocity_x < 0.0 {
                    r.direction = -1;
                } else if r.velocity_x > 0.0 {
                    r.direction = 1;
                }
                r.rotation = r.velocity_x * 0.1;
                if input.net_mode != 1 {
                    r.local_ai[3] += 1.0;
                    let threshold = nrange(rng, 20, 180)?;
                    let r = &mut state.record;
                    if r.local_ai[3] > threshold as f32 {
                        r.local_ai[3] = 0.0;
                        let (mut c6x, mut c6y) = r.center();
                        c6x += r.velocity_x;
                        c6y += r.velocity_y;
                        return Ok(Flow::Yield(PH_471_SPAWN30, spawn_npc(c6x as i32, c6y as i32, 30, 0, 255)));
                    }
                }
                return Ok(Flow::Go(PH_471_MODES));
            }
            r.local_ai[3] = 0.0;
            Ok(Flow::Yield(PH_471_KB, svc_f(S_KB, 0.35, 0.0)))
        }
        PH_471_SPAWN30 => {
            take(host)?;
            Ok(Flow::Go(PH_471_MODES))
        }
        PH_471_KB => {
            take(host)?;
            let r = &mut state.record;
            r.rotation *= 0.9;
            r.defense = r.def_defense;
            r.no_gravity = 0;
            r.no_tile_collide = 0;
            Ok(Flow::Go(PH_471_MODES))
        }
        PH_471_MODES => goblin_summoner(state, ctx),
        PH_471_SPAWN472 => {
            take(host)?;
            let (x, y) = (state.scratch_f[0], state.scratch_f[1]);
            let mut c = pres(P_471_DUST, 0);
            c.floats[0] = x;
            c.floats[1] = y;
            Ok(Flow::Yield(PH_471_DUST, c))
        }
        PH_471_DUST => {
            take(host)?;
            Ok(Flow::Done)
        }
        PH_419 => {
            if state.record.npc_type != 419 {
                return Ok(Flow::Go(PH_415));
            }
            {
                let r = &mut state.record;
                r.reflects_projectiles = 0;
                r.taken_damage_multiplier = 1.0;
                if r.ai[2] > 0.0 {
                    r.ai[2] -= 1.0;
                }
            }
            let num40 = 6.0f32;
            let num41 = 10.0f32;
            let num42 = 16.0f32;
            if state.record.ai[2] == 0.0 {
                let p = tp(ctx, state.record.target)?;
                if facing(&state.record, &p) && can_hit_centers(&state.record, &p, 1)? {
                    state.record.ai[2] = -1.0;
                    state.record.net_update = 1;
                    target_closest(&mut state.record, ctx, true)?;
                }
                return Ok(Flow::Go(PH_415));
            }
            let a2 = state.record.ai[2];
            if a2 < 0.0 && a2 > -num40 {
                let r = &mut state.record;
                r.ai[2] -= 1.0;
                r.velocity_x *= 0.9;
                return Ok(Flow::Done);
            }
            if a2 == -num40 {
                state.record.ai[2] -= 1.0;
                target_closest(&mut state.record, ctx, true)?;
                let r = &mut state.record;
                let p = tp(ctx, r.target)?;
                let (ptx, pty) = p_top(&p);
                let (cx, cy) = r.center();
                let (mut vx, mut vy) = xna_normalize(ptx - cx, (pty + -30.0) - cy);
                if vx.is_nan() || vy.is_nan() {
                    let (nx, ny) = xna_normalize(r.sprite_direction as f32, -1.0);
                    vx = nx;
                    vy = ny;
                }
                r.velocity_x = vx * num42;
                r.velocity_y = vy * num42;
                r.net_update = 1;
                return Ok(Flow::Done);
            }
            if a2 < -num40 {
                let r = &mut state.record;
                r.ai[2] -= 1.0;
                if r.velocity_y == 0.0 {
                    r.ai[2] = 60.0;
                } else if r.ai[2] < -num40 - num41 {
                    r.velocity_y += 0.15;
                    if r.velocity_y > 24.0 {
                        r.velocity_y = 24.0;
                    }
                }
                r.reflects_projectiles = 1;
                r.taken_damage_multiplier = 3.0;
                if r.just_hit != 0 {
                    r.ai[2] = 60.0;
                    r.net_update = 1;
                }
                return Ok(Flow::Done);
            }
            Ok(Flow::Go(PH_415))
        }
        PH_415 => {
            if state.record.npc_type != 415 {
                return Ok(Flow::Go(PH_428));
            }
            let num43 = 42.0f32;
            let num44 = 18.0f32;
            {
                let r = &mut state.record;
                if r.just_hit != 0 {
                    r.ai[2] = 120.0;
                    r.net_update = 1;
                }
                if r.ai[2] > 0.0 {
                    r.ai[2] -= 1.0;
                }
            }
            if state.record.ai[2] == 0.0 {
                let num45 = count_npcs(ctx, 516);
                if num45 > 6 {
                    state.record.ai[2] = 90.0;
                } else {
                    let p = tp(ctx, state.record.target)?;
                    if facing(&state.record, &p) && can_hit_centers(&state.record, &p, 1)? {
                        state.record.ai[2] = -1.0;
                        state.record.net_update = 1;
                        target_closest(&mut state.record, ctx, true)?;
                    }
                }
                return Ok(Flow::Go(PH_428));
            }
            let a2 = state.record.ai[2];
            if a2 < 0.0 && a2 > -num43 {
                state.record.ai[2] -= 1.0;
                if state.record.ai[2] == -num43 {
                    let v = nmax(rng, 10)?;
                    state.record.ai[2] = (180 + 30 * v) as f32;
                }
                let r = &mut state.record;
                r.velocity_x *= 0.8;
                let a2 = r.ai[2];
                if a2 == -num44 || a2 == -num44 - 8.0 || a2 == -num44 - 16.0 {
                    return Ok(Flow::Yield(PH_415_DUST, pres(P_415_DUST, 0)));
                }
                return Ok(Flow::Done);
            }
            Ok(Flow::Go(PH_428))
        }
        PH_415_DUST => {
            take(host)?;
            let r = &mut state.record;
            if r.velocity_x > -0.5 && r.velocity_x < 0.5 {
                r.velocity_x = 0.0;
            }
            if input.net_mode != 1 {
                let (cx, cy) = r.center();
                let c = spawn_npc(cx as i32 + r.sprite_direction * 45, cy as i32 + 8, 516, 0, r.target);
                return Ok(Flow::Yield(PH_415_SPAWN, c));
            }
            Ok(Flow::Done)
        }
        PH_415_SPAWN => {
            take(host)?;
            Ok(Flow::Done)
        }
        PH_428 => {
            if state.record.npc_type != 428 {
                return Ok(Flow::Go(PH_427));
            }
            state.record.local_ai[0] += 1.0;
            if state.record.local_ai[0] >= 300.0 {
                let (cx, cy) = state.record.center();
                let num47 = cx as i32 / 16 - 1;
                let num48 = cy as i32 / 16 - 1;
                if !solid_tiles(&input, num47, num47 + 2, num48, num48 + 1)? && input.net_mode != 1 {
                    let r = &mut state.record;
                    r.life = r.life_max;
                    return Ok(Flow::Yield(PH_428_TRANSFORM, svc(S_TRANSFORM, 427, 1)));
                }
            }
            let l = state.record.local_ai[0];
            let num49 = if l < 60.0 {
                16
            } else if l < 120.0 {
                8
            } else if l < 180.0 {
                4
            } else if l < 240.0 {
                2
            } else {
                1
            };
            if nmax(rng, num49)? == 0 {
                return Ok(Flow::Yield(PH_428_DUST, pres(P_428_DUST, 0)));
            }
            Ok(Flow::Go(PH_427))
        }
        PH_428_TRANSFORM | PH_427_TRANSFORM => {
            take(host)?;
            state.record.local_ai[0] = 0.0;
            Ok(Flow::Done)
        }
        PH_428_DUST | PH_427_DUST => {
            take(host)?;
            Ok(Flow::Go(if state.phase == PH_428_DUST { PH_427 } else { PH_590 }))
        }
        PH_427 => {
            if state.record.npc_type != 427 {
                return Ok(Flow::Go(PH_590));
            }
            {
                let r = &mut state.record;
                r.local_ai[0] += 1.0;
                r.local_ai[0] += r.velocity_x.abs() / 2.0;
            }
            if state.record.local_ai[0] >= 1200.0 && input.net_mode != 1 {
                let (cx, cy) = state.record.center();
                let num50 = cx as i32 / 16 - 2;
                let num51 = cy as i32 / 16 - 3;
                if !solid_tiles(&input, num50, num50 + 4, num51, num51 + 4)? {
                    let r = &mut state.record;
                    r.life = r.life_max;
                    return Ok(Flow::Yield(PH_427_TRANSFORM, svc(S_TRANSFORM, 426, 1)));
                }
            }
            let l = state.record.local_ai[0];
            let num52 = if l < 360.0 {
                32
            } else if l < 720.0 {
                16
            } else if l < 1080.0 {
                6
            } else if l < 1440.0 {
                2
            } else {
                1
            };
            if nmax(rng, num52)? == 0 {
                return Ok(Flow::Yield(PH_427_DUST, pres(P_427_DUST, 0)));
            }
            Ok(Flow::Go(PH_590))
        }
        PH_590 => {
            // Both torch blocks only light, draw (Next(30) gates) and dust: the host runs them whole.
            match state.record.npc_type {
                590 => Ok(Flow::Yield(PH_590_DONE, pres(P_590, 0))),
                591 => Ok(Flow::Yield(PH_590_DONE, pres(P_591, 0))),
                _ => Ok(Flow::Go(PH_111)),
            }
        }
        PH_590_DONE => {
            take(host)?;
            Ok(Flow::Go(PH_111))
        }
        PH_111 => {
            if state.record.npc_type != 111 {
                return Ok(Flow::Go(NEXT));
            }
            if state.record.ai[3] < 0.0 {
                target_closest(&mut state.record, ctx, false)?;
            }
            {
                let r = &mut state.record;
                if r.ai[3] < 0.0 {
                    let p = tp(ctx, r.target)?;
                    let (cx, cy) = r.center();
                    let (px, py) = p.center();
                    if r.just_hit != 0 || len(cx - px, cy - py) < 200.0 {
                        r.ai[3] = 0.0;
                        r.ai[0] = 0.0;
                        r.net_update = 1;
                    }
                }
            }
            if state.record.ai[3] < 0.0 {
                state.record.direction_y = -1;
                set_flag(state, F_JUMP, false);
                let r = &mut state.record;
                r.velocity_x *= 0.93;
                zero_small_vx(r, 0.1);
                let num56 = (-r.ai[3] - 1.0) as i32;
                let leader = peer(ctx, num56)?;
                let (lx, _) = leader.center();
                let (cx, _) = r.center();
                let num57 = sign(lx - cx)?;
                if num57 != r.direction {
                    r.velocity_x = 0.0;
                    r.direction = num57;
                    r.net_update = 1;
                }
                return Ok(cultist_wait(state));
            }
            let r = &mut state.record;
            if r.ai[0] >= 1000.0 {
                r.ai[0] = 0.0;
            }
            Ok(Flow::Go(NEXT))
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// The waiting tail of 379/380/111 with `ai[3] < 0`: the 1000..1300 cycle, then return.
fn cultist_wait(state: &mut NpcAiState) -> Flow {
    let r = &mut state.record;
    if r.ai[0] < 1000.0 {
        r.ai[0] = 1000.0;
    }
    r.ai[0] += 1.0;
    if r.ai[0] >= 1300.0 {
        r.ai[0] = 1000.0;
        r.net_update = 1;
    }
    Flow::Done
}

/// The wet swim of 461 (`blood = false`) and 586 (`blood = true`), after TargetClosest; always returns.
fn swim(state: &mut NpcAiState, ctx: &NpcContext, blood: bool) -> Step {
    let r = &mut state.record;
    if r.collide_x != 0 {
        r.velocity_x = -r.old_velocity_x;
    }
    if r.velocity_x < 0.0 {
        r.direction = -1;
    }
    if r.velocity_x > 0.0 {
        r.direction = 1;
    }
    let p = tp(ctx, r.target)?;
    let (px, py) = p.center();
    if can_hit_points(r.position_x, r.position_y, r.width, r.height, px, py, 1, 1)? {
        let (cx, cy) = r.center();
        let (mut vx, mut vy) = xna_normalize(px - cx, py - cy);
        if blood {
            let mut num8 = 1.0f32;
            num8 += (cy - py).abs() / 40.0;
            num8 = num8.clamp(5.0, 20.0);
            vx *= num8;
            vy *= num8;
            let (nx, ny) = if r.velocity_y > 0.0 { blend(r.velocity_x, r.velocity_y, 29.0, vx, vy, 30.0) } else { blend(r.velocity_x, r.velocity_y, 4.0, vx, vy, 5.0) };
            r.velocity_x = nx;
            r.velocity_y = ny;
        } else {
            vx *= 5.0;
            vy *= 5.0;
            let (nx, ny) = blend(r.velocity_x, r.velocity_y, 19.0, vx, vy, 20.0);
            r.velocity_x = nx;
            r.velocity_y = ny;
        }
        return Ok(Flow::Done);
    }
    let mut num6 = 5.0f32;
    if r.velocity_y > 0.0 {
        num6 = 3.0;
    }
    if r.velocity_y < 0.0 {
        num6 = 8.0;
    }
    let (nx, ny) = xna_normalize(r.direction as f32, -1.0);
    let (v2x, v2y) = (nx * num6, ny * num6);
    let (vx, vy) = if num6 < 5.0 { blend(r.velocity_x, r.velocity_y, 24.0, v2x, v2y, 25.0) } else { blend(r.velocity_x, r.velocity_y, 9.0, v2x, v2y, 10.0) };
    r.velocity_x = vx;
    r.velocity_y = vy;
    Ok(Flow::Done)
}

/// Type 480 (medusa): the gaze windup and the gaze itself.
fn medusa(state: &mut NpcAiState, ctx: &NpcContext) -> Step {
    let input = state.input;
    let r = &mut state.record;
    let mut num21 = 180.0f32;
    let mut num22 = 300.0f32;
    let mut num23 = 180.0f32;
    let num25 = 20.0f32;
    if r.life < r.life_max / 3 {
        num21 = 120.0;
        num22 = 240.0;
        num23 = 240.0;
    }
    if r.ai[2] > 0.0 {
        r.ai[2] -= 1.0;
        return Ok(Flow::Go(PH_471));
    }
    if r.ai[2] == 0.0 {
        let p = tp(ctx, r.target)?;
        let (cx, cy) = r.center();
        let (px, py) = p.center();
        if facing(r, &p) && r.velocity_y == 0.0 && len(cx - px, cy - py) < 900.0 && can_hit_centers(r, &p, 1)? {
            r.ai[2] = -num23 - num25;
            r.net_update = 1;
        }
        return Ok(Flow::Go(PH_471));
    }
    if r.ai[2] < 0.0 && r.ai[2] < -num23 {
        r.velocity_x *= 0.9;
        if r.velocity_y < -2.0 || r.velocity_y > 4.0 || r.just_hit != 0 {
            r.ai[2] = num21;
        } else {
            r.ai[2] += 1.0;
            if r.ai[2] == 0.0 {
                r.ai[2] = num22;
            }
        }
        let num26 = r.ai[2] + num23 + num25;
        let bits = (num26 == 1.0) as i32 | (((num26 < num25) as i32) << 1);
        let mut c = pres(P_480_CHARGE, bits);
        c.floats[0] = num26;
        return Ok(Flow::Yield(PH_480_CHARGE, c));
    }
    if r.ai[2] < 0.0 && r.ai[2] >= -num23 {
        r.velocity_x *= 0.9;
        if r.velocity_y < -2.0 || r.velocity_y > 4.0 || r.just_hit != 0 {
            r.ai[2] = num21;
        } else {
            r.ai[2] += 1.0;
            if r.ai[2] == 0.0 {
                r.ai[2] = num22;
            }
        }
        let num29 = r.ai[2] + num23;
        let mut c = pres(P_480_GAZE_FX, 0);
        c.floats[0] = num29;
        let _ = input;
        return Ok(Flow::Yield(PH_480_GAZE_FX, c));
    }
    Ok(Flow::Go(PH_471))
}

/// Type 471 (goblin summoner) after the knockback/defense update: the ai[3] modes.
fn goblin_summoner(state: &mut NpcAiState, ctx: &NpcContext) -> Step {
    let input = state.input;
    if state.record.ai[3] == 1.0 {
        let r = &mut state.record;
        r.knock_back_resist = 0.0;
        r.defense += 10;
    }
    let a3 = state.record.ai[3];
    if a3 == -1.0 {
        target_closest(&mut state.record, ctx, true)?;
        let r = &mut state.record;
        let p = tp(ctx, r.target)?;
        let mut num32 = 8.0f32;
        let num33 = 40.0f32;
        let (cx, cy) = r.center();
        let (px, py) = p.center();
        let (mut vx, mut vy) = (px - cx, py - cy);
        let num34 = len(vx, vy);
        num32 += num34 / 200.0;
        let (nx, ny) = xna_normalize(vx, vy);
        vx = nx * num32;
        vy = ny * num32;
        let (bx, by) = blend(r.velocity_x, r.velocity_y, num33 - 1.0, vx, vy, num33);
        r.velocity_x = bx;
        r.velocity_y = by;
        if num34 < 500.0 && !solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
            r.ai[3] = 0.0;
            r.ai[2] = 0.0;
        }
        return Ok(Flow::Done);
    }
    if a3 == -2.0 {
        {
            let r = &mut state.record;
            r.velocity_y -= 0.2;
            if r.velocity_y < -10.0 {
                r.velocity_y = -10.0;
            }
        }
        let p = tp(ctx, state.record.target)?;
        let (_, cy) = state.record.center();
        if p.center().1 - cy > 200.0 {
            target_closest(&mut state.record, ctx, true)?;
            let r = &mut state.record;
            r.ai[3] = -3.0;
            let p = tp(ctx, r.target)?;
            let (cx, _) = r.center();
            r.ai[2] = if p.center().0 > cx { 1.0 } else { -1.0 };
        }
        state.record.velocity_x *= 0.99;
        return Ok(Flow::Done);
    }
    if a3 == -3.0 {
        if state.record.direction == 0 {
            target_closest(&mut state.record, ctx, true)?;
        }
        let r = &mut state.record;
        if r.ai[2] == 0.0 {
            r.ai[2] = r.direction as f32;
        }
        r.velocity_y *= 0.9;
        r.velocity_x += r.ai[2] * 0.3;
        if r.velocity_x > 10.0 {
            r.velocity_x = 10.0;
        }
        if r.velocity_x < -10.0 {
            r.velocity_x = -10.0;
        }
        let p = tp(ctx, r.target)?;
        let (cx, _) = r.center();
        let num35 = p.center().0 - cx;
        if (r.ai[2] < 0.0 && num35 > 300.0) || (r.ai[2] > 0.0 && num35 < -300.0) {
            r.ai[3] = -4.0;
            r.ai[2] = 0.0;
        } else if num35.abs() > 800.0 {
            r.ai[3] = -1.0;
            r.ai[2] = 0.0;
        }
        return Ok(Flow::Done);
    }
    if a3 == -4.0 {
        let r = &mut state.record;
        r.ai[2] += 1.0;
        r.velocity_y += 0.1;
        if len(r.velocity_x, r.velocity_y) > 4.0 {
            r.velocity_x *= 0.9;
            r.velocity_y *= 0.9;
        }
        let (cx, cy) = r.center();
        let num36 = cx as i32 / 16;
        let num37 = (r.position_y + r.height as f32 + 12.0) as i32 / 16;
        let mut flag4 = false;
        for l in num36 - 1..=num36 + 1 {
            let c = cell(l, num37)?;
            if c.active && c.solid {
                flag4 = true;
            }
        }
        let p = tp(ctx, r.target)?;
        if flag4 && !solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
            r.ai[3] = 0.0;
            r.ai[2] = 0.0;
        } else if r.ai[2] > 300.0 || cy > p.center().1 + 200.0 {
            r.ai[3] = -1.0;
            r.ai[2] = 0.0;
        }
        return goblin_summoner_dead_check(state, ctx);
    }
    if a3 == 1.0 {
        let r = &mut state.record;
        let (c7x, mut c7y) = r.center();
        c7y -= 70.0;
        r.velocity_x *= 0.8;
        r.ai[2] += 1.0;
        state.scratch_f[0] = c7x;
        state.scratch_f[1] = c7y;
        let r = &mut state.record;
        if r.ai[2] == 60.0 {
            if input.net_mode != 1 {
                return Ok(Flow::Yield(PH_471_SPAWN472, spawn_npc(c7x as i32, c7y as i32 + 18, 472, 0, 255)));
            }
        } else if r.ai[2] >= 90.0 {
            r.ai[3] = -2.0;
            r.ai[2] = 0.0;
        }
        let mut c = pres(P_471_DUST, 0);
        c.floats[0] = c7x;
        c.floats[1] = c7y;
        return Ok(Flow::Yield(PH_471_DUST, c));
    }
    let r = &mut state.record;
    r.ai[2] += 1.0;
    let num39 = 10;
    let count = count_npcs(ctx, 472);
    if r.velocity_y == 0.0 && count < num39 {
        if r.ai[2] >= 180.0 {
            r.ai[2] = 0.0;
            r.ai[3] = 1.0;
        }
    } else {
        if count >= num39 {
            r.ai[2] += 1.0;
        }
        if r.ai[2] >= 360.0 {
            r.ai[2] = 0.0;
            r.ai[3] = -2.0;
            r.velocity_y -= 3.0;
        }
    }
    if r.target >= 0 {
        let p = tp(ctx, r.target)?;
        let (cx, cy) = r.center();
        let (px, py) = p.center();
        if p.dead == 0 && len(px - cx, py - cy) > 800.0 {
            r.ai[3] = -1.0;
            r.ai[2] = 0.0;
        }
    }
    goblin_summoner_dead_check(state, ctx)
}

fn goblin_summoner_dead_check(state: &mut NpcAiState, ctx: &NpcContext) -> Step {
    if tp(ctx, state.record.target)?.dead != 0 {
        target_closest(&mut state.record, ctx, true)?;
        if tp(ctx, state.record.target)?.dead != 0 {
            encourage_despawn(&mut state.record, 1);
        }
    }
    Ok(Flow::Go(PH_419))
}
