//! NPC AI style 27: the Wall of Flesh (pristine NPC.cs 25800).
//!
//! Phases:
//!   0  the world-edge kill; service 2700 (`NetUpdateLowPriority()`, the first-tick reset and the read of
//!      `Main.wofDrawAreaBottom/Top`) -> 1.
//!   1  getGoodWorld's leech spawn: `Next(180)`, the tile search, SPAWN_NPC 24 -> 2 (NET_SEND 23 -> 3), else 3.
//!   3  the hungry timer: SPAWN_NPC 117 (start 1) -> 4, service 2701 sets its velocity -> 5; else 5.
//!   5  the roar timer (SOUND 4/10) -> 6.
//!   6  the draw area scans on the native grid; service 2702 stores the areas and `Main.wofNPCIndex`, the move and
//!      targeting; a dead target long enough: SOUND 4/10 -> 8 (`life = 0`, `active = false`, NET_SEND 28 -> 9);
//!      the expert eye spawn (SPAWN_NPC 115) -> 7; else 7.
//!   7  the first-tick spawns: two mouths (SPAWN_NPC 114) and eleven eyes (SPAWN_NPC 115), extra[2] counts -> done.
//!
//! Ids:
//!   service 2700  i1 = 1: reset both draw areas to -1 first; `NetUpdateLowPriority()`; int = wofDrawAreaBottom,
//!                 float = wofDrawAreaTop.
//!   service 2701  `Main.npc[i1].velocity.X = f0` (i1 in 0..=200).
//!   service 2702  `Main.wofDrawAreaTop = i1`, `Main.wofDrawAreaBottom = i2`, `Main.wofNPCIndex = i3`.
//! Scratch: extra[0] = draw area bottom, extra[1] = top, extra[2] = spawn loop counter, scratch_f[0] = num381.

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_BEGIN: i32 = npc_family_id(27, 0);
pub const S_SET_VX: i32 = npc_family_id(27, 1);
pub const S_STORE: i32 = npc_family_id(27, 2);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let server = input.net_mode != 1;
    match state.phase {
        0 => {
            let r = &mut state.record;
            if r.position_x < 160.0 || r.position_x > ((input.max_tiles_x - 10) * 16) as f32 {
                r.active = 0;
            }
            let reset = r.local_ai[0] == 0.0;
            if reset {
                r.local_ai[0] = 1.0;
            }
            wait(state, 1, svc(S_BEGIN, &[reset as i32], &[]))
        }
        1 => {
            let h = answer(host)?;
            state.extra[0] = h.int_value;
            state.extra[1] = h.float_value as i32;
            if input.get_good_world != 0 && server && draw_max(rng, 180)? == 0 && count_npcs(ctx, 24) < 4 {
                let r = &state.record;
                for _ in 0..1000 {
                    let (cx, cy) = r.center();
                    let mut num366 = (cx / 16.0) as i32;
                    let mut num367 = (cy / 16.0) as i32;
                    if r.target >= 0 {
                        let (px, py) = player_at(ctx, r.target).center();
                        num366 = (px / 16.0) as i32;
                        num367 = (py / 16.0) as i32;
                    }
                    num366 += draw_range(rng, -50, 51)?;
                    num367 += draw_range(rng, -50, 51)?;
                    while num367 < input.max_tiles_y - 10 && !solid_tile(num366, num367)? {
                        num367 += 1;
                    }
                    num367 -= 1;
                    if !solid_tile(num366, num367)? {
                        return wait(state, 2, spawn_npc(num366 * 16 + 8, num367 * 16, 24, 0, [0.0; 4], 255));
                    }
                }
            }
            goto(state, 3)
        }
        2 => {
            let idx = answer(host)?.int_value;
            if input.net_mode == 2 && idx < NPC_SLOTS as i32 {
                return wait(state, 30, net_send(23, idx, 0.0));
            }
            goto(state, 3)
        }
        30 | 3 => {
            *host = None;
            let r = &mut state.record;
            r.ai[1] += 1.0;
            if r.ai[2] == 0.0 {
                if (r.life as f64) < r.life_max as f64 * 0.5 {
                    r.ai[1] += 1.0;
                }
                if (r.life as f64) < r.life_max as f64 * 0.2 {
                    r.ai[1] += 1.0;
                }
                if r.ai[1] > 2700.0 {
                    r.ai[2] = 1.0;
                }
            }
            let num369 = 60;
            if r.ai[2] > 0.0 && r.ai[1] > num369 as f32 {
                let mut num370 = 3;
                if (r.life as f64) < r.life_max as f64 * 0.3 {
                    num370 += 1;
                }
                r.ai[2] += 1.0;
                r.ai[1] = 0.0;
                if r.ai[2] > num370 as f32 {
                    r.ai[2] = 0.0;
                }
                if server && count_npcs(ctx, 117) < 10 {
                    let x = (r.position_x + (r.width / 2) as f32) as i32;
                    let y = (r.position_y + (r.height / 2) as f32 + 20.0) as i32;
                    return wait(state, 4, spawn_npc(x, y, 117, 1, [0.0; 4], 255));
                }
            }
            goto(state, 5)
        }
        4 => {
            let idx = answer(host)?.int_value;
            let vx = (state.record.direction * 8) as f32;
            wait(state, 50, svc(S_SET_VX, &[idx], &[vx]))
        }
        50 | 5 => {
            *host = None;
            let r = &mut state.record;
            r.local_ai[3] += 1.0;
            if r.local_ai[3] >= (600 + draw_max(rng, 1000)?) as f32 {
                r.local_ai[3] = -(draw_max(rng, 200)? as f32);
                let c = sound(4, r.position_x as i32, r.position_y as i32, 10);
                return wait(state, 6, c);
            }
            goto(state, 6)
        }
        6 => {
            *host = None;
            areas(state)?;
            let (top, bottom, who) = (state.extra[1], state.extra[0], state.record.who_am_i);
            wait(state, 60, svc(S_STORE, &[top, bottom, who], &[]))
        }
        60 => {
            answer(host)?;
            if let Some(c) = movement(state, ctx, rng)? {
                return Ok(Some(c));
            }
            goto(state, 7)
        }
        8 => {
            answer(host)?;
            let r = &mut state.record;
            r.life = 0;
            r.active = 0;
            if server {
                let who = r.who_am_i;
                return wait(state, 9, net_send(28, who, -1.0));
            }
            finish(state)
        }
        9 => {
            answer(host)?;
            finish(state)
        }
        70 | 7 => {
            *host = None;
            let r = &mut state.record;
            if state.phase == 7 {
                if !(server && r.local_ai[0] == 1.0) {
                    return finish(state);
                }
                r.local_ai[0] = 2.0;
                state.extra[2] = 0;
                state.phase = 70;
            }
            let k = state.extra[2];
            state.extra[2] = k + 1;
            let who = r.who_am_i as f32;
            let cy = r.center().1;
            let x = r.position_x as i32;
            let c = match k {
                0 => spawn_npc(x, ((cy + state.extra[1] as f32) / 2.0) as i32, 114, who as i32, [1.0, 0.0, 0.0, 0.0], 255),
                1 => spawn_npc(x, ((cy + state.extra[0] as f32) / 2.0) as i32, 114, who as i32, [-1.0, 0.0, 0.0, 0.0], 255),
                2..=12 => spawn_npc(x, ((cy + state.extra[0] as f32) / 2.0) as i32, 115, who as i32, [(k - 2) as f32 * 0.1 - 0.05, 0.0, 0.0, 0.0], 255),
                _ => return finish(state),
            };
            wait(state, 70, c)
        }
        71 => {
            answer(host)?;
            goto(state, 7)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// One draw-area edge scan: count solid or wet cells across the wall's width.
fn scan_row(input: &NpcAiInput, x0: i32, x1: i32, y: i32, count: &mut i32) -> Result<(), i32> {
    for x in x0..=x1 {
        if in_world(input, x, y, 2) && (solid_tile(x, y)? || tile_liquid(x, y)? > 0) {
            *count += 1;
        }
    }
    Ok(())
}

fn approach(area: i32, goal: i32) -> i32 {
    let mut a = area;
    if a == -1 {
        a = goal;
    } else if a > goal {
        a -= 1;
        if a < goal {
            a = goal;
        }
    } else if a < goal {
        a += 1;
        if a > goal {
            a = goal;
        }
    }
    a
}

/// The draw area scans (`Main.wofDrawAreaBottom/Top` live in extra[0]/extra[1] until service 2702 stores them).
fn areas(state: &mut NpcAiState) -> Result<(), i32> {
    let input = state.input;
    let r = &state.record;
    let underworld = input.max_tiles_y - 200;
    let num372 = underworld + 10;
    let num373 = num372 + 70;
    let num374 = (r.position_x / 16.0) as i32;
    let num375 = ((r.position_x + r.width as f32) / 16.0) as i32;
    let num376 = ((r.position_y + (r.height / 2) as f32) / 16.0) as i32;
    let mut num377 = 0;
    let mut num378 = num376 + 7;
    while num377 < 15 && num378 > underworld {
        num378 += 1;
        if num378 > input.max_tiles_y - 10 {
            num378 = input.max_tiles_y - 10;
            break;
        }
        if num378 < num372 {
            continue;
        }
        scan_row(&input, num374, num375, num378, &mut num377)?;
    }
    num378 += 4;
    let mut bottom = approach(state.extra[0], num378 * 16);
    num377 = 0;
    num378 = num376 - 7;
    while num377 < 15 && num378 < input.max_tiles_y - 10 {
        num378 -= 1;
        if num378 <= 10 {
            num378 = 10;
            break;
        }
        if num378 > num373 {
            continue;
        }
        if num378 < num372 {
            num378 = num372;
            break;
        }
        scan_row(&input, num374, num375, num378, &mut num377)?;
    }
    num378 -= 4;
    let mut top = approach(state.extra[1], num378 * 16);
    let lo = num372 as f32 * 16.0;
    let hi = num373 as f32 * 16.0;
    top = (top as f32).clamp(lo, hi) as i32;
    bottom = (bottom as f32).clamp(lo, hi) as i32;
    if top > bottom - 160 {
        top = bottom - 160;
    } else if bottom < top + 160 {
        bottom = top + 160;
    }
    state.extra[0] = bottom;
    state.extra[1] = top;
    Ok(())
}

/// After the areas: the vertical lock, the speed, targeting, the death check, rotation and the expert eye spawn.
fn movement(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let (bottom, top) = (state.extra[0], state.extra[1]);
    let r = &mut state.record;
    let num381 = ((bottom + top) / 2 - r.height / 2) as f32;
    state.scratch_f[0] = num381;
    if r.position_y > num381 + 1.0 {
        r.velocity_y = -1.0;
    } else if r.position_y < num381 - 1.0 {
        r.velocity_y = 1.0;
    }
    r.velocity_y = 0.0;
    r.position_y = num381;
    let mut num382 = 1.5f32;
    let lf = r.life as f64;
    let lm = r.life_max as f64;
    if lf < lm * 0.75 {
        num382 += 0.25;
    }
    if lf < lm * 0.5 {
        num382 += 0.4;
    }
    if lf < lm * 0.25 {
        num382 += 0.5;
    }
    if lf < lm * 0.1 {
        num382 += 0.6;
    }
    let expert = input.expert_mode != 0;
    for (f, add) in [(0.66, 0.3f32), (0.33, 0.3), (0.05, 0.6), (0.035, 0.6), (0.025, 0.6)] {
        if lf < lm * f && expert {
            num382 += add;
        }
    }
    if expert {
        num382 *= 1.35;
        num382 += 0.35;
    }
    if input.get_good_world != 0 {
        num382 *= 1.1;
        num382 += 0.2;
    }
    if r.velocity_x == 0.0 {
        target_closest(r, ctx, true)?;
        let p = player_at(ctx, r.target);
        if p.dead != 0 {
            // The pristine loop reads Main.player[target] on every pass: one player decides it.
            let mut num384 = 0;
            if p.active != 0 {
                let (cx, _) = r.center();
                num384 = if cx < p.center().0 { 1 } else { -1 };
            }
            r.direction = num384;
        }
        r.velocity_x = r.direction as f32;
    }
    if r.velocity_x < 0.0 {
        r.velocity_x = -num382;
        r.direction = -1;
    } else {
        r.velocity_x = num382;
        r.direction = 1;
    }
    let p = player_at(ctx, r.target);
    if p.dead != 0 || p.gross == 0 {
        target_closest_wof(r, ctx, true)?;
    }
    let p = player_at(ctx, r.target);
    if p.dead != 0 {
        r.local_ai[1] += 1.0 / 180.0;
        if r.local_ai[1] >= 1.0 {
            let c = sound(4, r.position_x as i32, r.position_y as i32, 10);
            return wait(state, 8, c);
        }
    } else {
        r.local_ai[1] = (r.local_ai[1] - 1.0 / 30.0).clamp(0.0, 1.0);
    }
    r.sprite_direction = r.direction;
    let v33x = r.position_x + r.width as f32 * 0.5;
    let v33y = r.position_y + r.height as f32 * 0.5;
    let mut num387 = p.position_x + (p.width / 2) as f32 - v33x;
    let mut num388 = p.position_y + (p.height / 2) as f32 - v33y;
    let num389 = len(num387, num388);
    num387 *= num389;
    num388 *= num389;
    let pcx = p.position_x + (p.width / 2) as f32;
    let mcx = r.position_x + (r.width / 2) as f32;
    if r.direction > 0 {
        if pcx > mcx {
            r.rotation = ((-num388) as f64).atan2((-num387) as f64) as f32 + 3.14;
        } else {
            r.rotation = 0.0;
        }
    } else if pcx < mcx {
        r.rotation = (num388 as f64).atan2(num387 as f64) as f32 + 3.14;
    } else {
        r.rotation = 0.0;
    }
    if expert && input.net_mode != 1 {
        let mut num391 = (1.0 + r.life as f32 / r.life_max as f32 * 10.0) as i32;
        num391 *= num391;
        if num391 < 400 {
            num391 = (num391 * 19 + 400) / 20;
        }
        if num391 < 60 {
            num391 = (num391 * 3 + 60) / 4;
        }
        if num391 < 20 {
            num391 = (num391 + 20) / 2;
        }
        num391 = (num391 as f64 * 0.7) as i32;
        if draw_max(rng, num391)? == 0 {
            let mut taken = [0f32; 10];
            let mut num392 = 0usize;
            for n in ctx.npcs.iter().take(NPC_SLOTS) {
                if num392 < 10 && n.active != 0 && n.npc_type == 115 {
                    taken[num392] = n.ai[0];
                    num392 += 1;
                }
            }
            let max_value = 1 + num392 as i32 * 2;
            if num392 < 10 && draw_max(rng, max_value)? <= 1 {
                let mut num394 = -1;
                for _ in 0..1000 {
                    let num396 = draw_max(rng, 10)?;
                    let num397 = num396 as f32 * 0.1 - 0.05;
                    if !taken[..num392].contains(&num397) {
                        num394 = num396;
                        break;
                    }
                }
                if num394 >= 0 {
                    let who = r.who_am_i;
                    let c = spawn_npc(r.position_x as i32, num381 as i32, 115, who, [num394 as f32 * 0.1 - 0.05, 0.0, 0.0, 0.0], 255);
                    return wait(state, 71, c);
                }
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::super::ai_016::kit::testing::*;
    use super::*;

    fn wof() -> NpcRecord {
        let mut n = npc(27, 113);
        n.position_x = 300.0;
        n.width = 100;
        n.height = 300;
        n.life = 8000;
        n.life_max = 8000;
        n
    }

    fn host(c: &NpcCommand, _: &mut NpcRecord) -> NpcHostResult {
        if c.kind == NPC_CMD_SERVICE && c.ints[0] == S_BEGIN {
            return NpcHostResult { int_value: -1, float_value: -1.0, ..NpcHostResult::default() };
        }
        NpcHostResult { int_value: 50, ..NpcHostResult::default() }
    }

    #[test]
    fn first_tick_sets_the_areas_and_spawns_the_mouths_and_eyes() {
        with_grid(|| {
            let (ps, ns) = world();
            let input = NpcAiInput { max_tiles_y: 300, ..input() };
            let (r, cs) = run(advance, wof(), input, &ps, &ns, 1, host).unwrap();
            let k = ids(&cs);
            assert_eq!(k[0], (NPC_CMD_SERVICE, S_BEGIN));
            assert!(k.contains(&(NPC_CMD_SERVICE, S_STORE)));
            assert_eq!(k.iter().filter(|c| c.0 == NPC_CMD_SPAWN_NPC).count(), 13);
            assert_eq!({ r.local_ai }[0], 2.0);
            assert!({ r.velocity_x } > 0.0, "moves toward the player");
            let store = cs.iter().find(|c| c.ints[0] == S_STORE && c.kind == NPC_CMD_SERVICE).unwrap();
            let (top, bottom) = (store.ints[1], store.ints[2]);
            assert_eq!((top, bottom), (1600, 1760), "clamped to the underworld band, 160 apart");
        });
    }
}
