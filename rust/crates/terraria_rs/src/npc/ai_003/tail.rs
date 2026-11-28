//! Style 3, pristine NPC.cs 60524..60991: the ground probe (flag5), the step-up, doors, jumps and the type 120 teleport.
//!
//! Locals over yields: scratch[0..1] the door tile (num200, num201).

use super::util::*;
use super::*;

pub(crate) const PH_START: u16 = 4000;
const PH_STEP_UP: u16 = 4001;
const PH_DOOR_FACTS: u16 = 4010;
const PH_DOOR_DONE: u16 = 4011;
const PH_TELEPORT: u16 = 4020;
const PH_TELEPORTED: u16 = 4021;

/// The probe types that look one tile further ahead (`(width / 2 + 16) * direction`).
fn far_probe(t: i32) -> bool {
    matches!(t, 109 | 163 | 164 | 199 | 236 | 239 | 257 | 258 | 290 | 391 | 425 | 427 | 426 | 580 | 508 | 415 | 530 | 532 | 582)
}

/// `flag25`: the types that lose their door progress unless it is a blood moon.
fn door_patient(t: i32) -> bool {
    matches!(
        t,
        3 | 691 | 430 | 590 | 331 | 332 | 132 | 161 | 186 | 187 | 188 | 189 | 200 | 223 | 320 | 321 | 319 | 21 | 324 | 323 | 322 | 44 | 196 | 167 | 77 | 197 | 202 | 203
            | 449 | 450 | 451 | 452 | 481 | 201 | 635
    )
}

/// `!tile.nactive() || !Main.tileSolid[type] || Main.tileSolidTop[type]`.
fn open(c: &Cell) -> bool {
    !c.nactive || !c.solid || c.solid_top
}

/// The door/jump probe tile.
fn probe(r: &NpcRecord) -> (i32, i32) {
    let mut num200 = ((r.position_x + (r.width / 2) as f32 + (15 * r.direction) as f32) / 16.0) as i32;
    let num201 = ((r.position_y + r.height as f32 - 15.0) / 16.0) as i32;
    if far_probe(r.npc_type) {
        num200 = ((r.position_x + (r.width / 2) as f32 + ((r.width / 2 + 16) * r.direction) as f32) / 16.0) as i32;
    }
    (num200, num201)
}

pub(crate) fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        PH_START => {
            if state.record.velocity_y == 0.0 || flag(state, F_JUMP) {
                let r = &state.record;
                let num187 = (r.position_y + r.height as f32 + 7.0) as i32 / 16;
                let num188 = (r.position_y - 9.0) as i32 / 16;
                let num189 = r.position_x as i32 / 16;
                let num190 = (r.position_x + r.width as f32) as i32 / 16;
                let num191 = (r.position_x + 8.0) as i32 / 16;
                let num192 = (r.position_x + r.width as f32 - 8.0) as i32 / 16;
                let mut flag24 = false;
                let mut flag5 = flag(state, F5);
                for x in num191..=num192 {
                    let tile = cell(x, num187)?;
                    let tile2 = cell(x, num188)?;
                    if x >= num189 && x <= num190 && !tile.present {
                        flag24 = true;
                        continue;
                    }
                    if tile2.present && wg_solid_no_platforms(x, num188)? {
                        flag5 = false;
                        break;
                    }
                    if !flag24 && x >= num189 && x <= num190 && tile.nactive && tile.solid {
                        flag5 = true;
                    }
                }
                set_flag(state, F5, flag5);
                let r = &mut state.record;
                if !flag5 && r.velocity_y < 0.0 {
                    r.velocity_y = 0.0;
                }
                if flag24 {
                    return Ok(Flow::Done);
                }
            }
            if state.record.npc_type == 428 {
                set_flag(state, F5, false);
            }
            Ok(Flow::Go(PH_STEP_UP))
        }
        PH_STEP_UP => {
            step_up_probe(state)?;
            if flag(state, F5) {
                return door_or_jump(state, ctx);
            }
            if flag(state, F8) {
                let r = &mut state.record;
                r.ai[1] = 0.0;
                r.ai[2] = 0.0;
            }
            Ok(Flow::Go(PH_TELEPORT))
        }
        PH_DOOR_FACTS => {
            let facts = take(host)?.int_value;
            let (num200, num201) = (state.scratch[0], state.scratch[1]);
            let t = state.record.npc_type;
            let flag25 = door_patient(t);
            let flag26 = facts & FACT_GRAVEYARD != 0 && nmax(rng, 60)? == 0;
            let mut flag27 = false;
            let r = &state.record;
            if r.target >= 0 {
                let p = tp(ctx, r.target)?;
                if p.dead == 0 && p.ghost == 0 && facts & FACT_UNBREAKABLE_WALLS != 0 {
                    flag27 = true;
                }
            }
            let mut flag28 = ((input.blood_moon == 0 || input.get_good_world != 0) && !flag26) & flag25;
            if flag27 {
                flag28 = false;
            }
            let door = cell(num200, num201 - 1)?;
            let r = &mut state.record;
            if flag28 {
                r.ai[1] = 0.0;
            }
            r.velocity_x = 0.5 * (-r.direction) as f32;
            let num202 = if door.ty == 388 { 2.0 } else { 5.0 };
            r.ai[1] += num202;
            if flag27 {
                r.ai[1] += 6.0;
            } else if t == 27 {
                r.ai[1] += 1.0;
            } else if matches!(t, 31 | 294 | 295 | 296) {
                r.ai[1] += 6.0;
            }
            r.ai[2] = 0.0;
            let mut flag29 = false;
            if r.ai[1] >= 10.0 {
                flag29 = true;
                r.ai[1] = 10.0;
            }
            if t == 460 {
                flag29 = true;
            }
            let mut c = svc(S_DOOR, num200, num201 - 1);
            c.ints[3] = flag29 as i32;
            c.ints[4] = num58(r);
            Ok(Flow::Yield(PH_DOOR_DONE, c))
        }
        PH_DOOR_DONE => {
            take(host)?;
            Ok(Flow::Go(PH_TELEPORT))
        }
        PH_TELEPORT => {
            let r = &state.record;
            if input.net_mode != 1 && r.npc_type == 120 && r.ai[3] >= num58(r) as f32 {
                return Ok(Flow::Yield(PH_TELEPORTED, svc(S_120_TELEPORT, 0, 0)));
            }
            Ok(Flow::Done)
        }
        PH_TELEPORTED => {
            take(host)?;
            Ok(Flow::Done)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// 60565..60641: climb a one-tile ledge while walking.
fn step_up_probe(state: &mut NpcAiState) -> Result<(), i32> {
    let input = state.input;
    let r = &mut state.record;
    if !(r.velocity_y >= 0.0 && (r.npc_type != 580 || r.direction_y != 1)) {
        return Ok(());
    }
    let mut num194 = 0;
    if r.velocity_x < 0.0 {
        num194 = -1;
    }
    if r.velocity_x > 0.0 {
        num194 = 1;
    }
    let v39x = r.position_x + r.velocity_x;
    let v39y = r.position_y;
    let num195 = ((v39x + (r.width / 2) as f32 + ((r.width / 2 + 1) * num194) as f32) / 16.0) as i32;
    let num196 = ((v39y + r.height as f32 - 1.0) / 16.0) as i32;
    if !in_world(&input, num195, num196, 4) {
        return Ok(());
    }
    let c0 = cell(num195, num196)?;
    let c1 = cell(num195, num196 - 1)?;
    let c2 = cell(num195, num196 - 2)?;
    let c3 = cell(num195, num196 - 3)?;
    let _c4 = cell(num195, num196 + 1)?;
    let c5 = cell(num195 - num194, num196 - 3)?;
    let x0 = (num195 * 16) as f32;
    let ok = x0 < v39x + r.width as f32
        && ((num195 * 16 + 16) as f32) > v39x
        && ((c0.nactive && !c0.top_slope() && !c1.top_slope() && c0.solid && !c0.solid_top) || (c1.half && c1.nactive))
        && (!c1.nactive || !c1.solid || c1.solid_top || (c1.half && open(&cell(num195, num196 - 4)?)))
        && open(&c2)
        && open(&c3)
        && (!c5.nactive || !c5.solid);
    if ok {
        let mut num197 = (num196 * 16) as f32;
        if c0.half {
            num197 += 8.0;
        }
        if c1.half {
            num197 -= 8.0;
        }
        if num197 < v39y + r.height as f32 {
            let num198 = v39y + r.height as f32 - num197;
            let mut num199 = 16.1f32;
            if matches!(r.npc_type, 163 | 164 | 236 | 239 | 530) {
                num199 += 8.0;
            }
            if num198 <= num199 {
                r.gfx_off_y += r.position_y + r.height as f32 - num197;
                r.position_y = num197 - r.height as f32;
                r.step_speed = if num198 < 9.0 { 1.0 } else { 2.0 };
            }
        }
    }
    Ok(())
}

/// `if (flag5)`: the door at head height, or the jumps.
fn door_or_jump(state: &mut NpcAiState, ctx: &NpcContext) -> Step {
    let input = state.input;
    let flag6 = flag(state, F6);
    let flag8 = flag(state, F8);
    let (num200, num201) = probe(&state.record);
    let dir = state.record.direction;
    let c0 = cell(num200, num201)?;
    let c1 = cell(num200, num201 - 1)?;
    cell(num200, num201 - 2)?;
    cell(num200, num201 - 3)?;
    cell(num200, num201 + 1)?;
    cell(num200 + dir, num201 - 1)?;
    cell(num200 + dir, num201 + 1)?;
    cell(num200 - dir, num201 + 1)?;
    if c1.nactive && (c1.ty == 10 || c1.ty == 388) && flag8 {
        let r = &mut state.record;
        r.ai[2] += 1.0;
        r.ai[3] = 0.0;
        if r.ai[2] >= 60.0 {
            if r.target < 0 {
                return Err(NPC_ERR_TABLE);
            }
            state.scratch[0] = num200;
            state.scratch[1] = num201;
            // ZoneGraveyard and insideUnbreakableWalls are not in the context table.
            return Ok(Flow::Yield(PH_DOOR_FACTS, svc(S_PLAYER_FACTS, state.record.target, 0)));
        }
        return Ok(Flow::Go(PH_TELEPORT));
    }
    let t = state.record.npc_type;
    let mut num203 = state.record.sprite_direction;
    if t == 425 {
        num203 *= -1;
    }
    let r = &mut state.record;
    if (r.velocity_x < 0.0 && num203 == -1) || (r.velocity_x > 0.0 && num203 == 1) {
        if r.height >= 32 && wg_solid_no_platforms(num200, num201 - 2)? {
            if wg_solid_no_platforms(num200, num201 - 3)? {
                r.velocity_y = -8.0;
            } else {
                r.velocity_y = -7.0;
            }
            r.net_update = 1;
        } else if wg_solid_no_platforms(num200, num201 - 1)? {
            if t == 624 {
                r.velocity_y = -8.0;
                let num204 = (r.position_y + r.height as f32) as i32 / 16;
                let (cx, _) = r.center();
                if wg_solid_tile(cx as i32 / 16, num204 - 8)? {
                    r.direction *= -1;
                    r.sprite_direction = r.direction;
                    r.velocity_x = (3 * r.direction) as f32;
                }
            } else {
                r.velocity_y = -6.0;
            }
            r.net_update = 1;
        } else if r.position_y + r.height as f32 - (num201 * 16) as f32 > 20.0 && !c0.top_slope() && wg_solid_no_platforms(num200, num201)? {
            r.velocity_y = -5.0;
            r.net_update = 1;
        } else if r.direction_y < 0 && t != 67 && !wg_solid_allow_bottom_slope(num200, num201 + 1)? && !wg_solid_allow_bottom_slope(num200 + r.direction, num201 + 1)? {
            r.velocity_y = -8.0;
            r.velocity_x *= 1.5;
            r.net_update = 1;
        } else if flag8 {
            r.ai[1] = 0.0;
            r.ai[2] = 0.0;
        }
        if r.velocity_y == 0.0 && flag6 && r.ai[3] == 1.0 {
            r.velocity_y = -5.0;
        }
        if r.velocity_y == 0.0 && (input.expert_mode != 0 || t == 586) {
            let p = tp(ctx, r.target)?;
            let (cx, _) = r.center();
            let (px, _) = p.center();
            if p_bottom(&p).1 < top(r).1 && (cx - px).abs() < (p.width * 3) as f32 && can_hit_player(r, &p)? {
                if t == 586 {
                    let num205 = ((bottom(r).1 - 16.0 - p_bottom(&p).1) / 16.0) as i32;
                    if num205 < 14 && can_hit_player(r, &p)? {
                        r.velocity_y = if num205 < 7 {
                            -8.8
                        } else if num205 < 8 {
                            -9.2
                        } else if num205 < 9 {
                            -9.7
                        } else if num205 < 10 {
                            -10.3
                        } else if num205 < 11 {
                            -10.6
                        } else {
                            -11.0
                        };
                    }
                }
                if r.velocity_y == 0.0 {
                    let num206 = 6;
                    if p_bottom(&p).1 > top(r).1 - (num206 * 16) as f32 {
                        r.velocity_y = -7.9;
                    } else {
                        let num207 = (cx / 16.0) as i32;
                        let num208 = (bottom(r).1 / 16.0) as i32 - 1;
                        let mut y = num208;
                        while y > num208 - num206 {
                            let c = cell(num207, y)?;
                            if c.present && c.nactive && c.platform {
                                r.velocity_y = -7.9;
                                break;
                            }
                            y -= 1;
                        }
                    }
                }
            }
        }
    }
    if (matches!(t, 31 | 294 | 295 | 296 | 47 | 77 | 104 | 168 | 196 | 385 | 389 | 464 | 470) || (524..=527).contains(&t)) && r.velocity_y == 0.0 {
        let p = tp(ctx, r.target)?;
        let num210 = 100.0f32;
        let num211 = 50.0f32;
        let dx = (r.position_x + (r.width / 2) as f32 - (p.position_x + (p.width / 2) as f32)).abs();
        let dy = (r.position_y + (r.height / 2) as f32 - (p.position_y + (p.height / 2) as f32)).abs();
        if dx < num210 && dy < num211 && ((r.direction > 0 && r.velocity_x >= 1.0) || (r.direction < 0 && r.velocity_x <= -1.0)) {
            r.velocity_x *= 2.0;
            if r.velocity_x > 3.0 {
                r.velocity_x = 3.0;
            }
            if r.velocity_x < -3.0 {
                r.velocity_x = -3.0;
            }
            r.velocity_y = -4.0;
            r.net_update = 1;
        }
    }
    if t == 120 && r.velocity_y < 0.0 {
        r.velocity_y *= 1.1;
    }
    if t == 287 && r.velocity_y == 0.0 {
        let p = tp(ctx, r.target)?;
        let dx = (r.position_x + (r.width / 2) as f32 - (p.position_x + (p.width / 2) as f32)).abs();
        let dy = (r.position_y + (r.height / 2) as f32 - (p.position_y + (p.height / 2) as f32)).abs();
        if dx < 150.0 && dy < 50.0 && ((r.direction > 0 && r.velocity_x >= 1.0) || (r.direction < 0 && r.velocity_x <= -1.0)) {
            r.velocity_x = (8 * r.direction) as f32;
            r.velocity_y = -4.0;
            r.net_update = 1;
        }
    }
    if t == 287 && r.velocity_y < 0.0 {
        r.velocity_x *= 1.2;
        r.velocity_y *= 1.1;
    }
    if t == 460 && r.velocity_y < 0.0 {
        r.velocity_x *= 1.3;
        r.velocity_y *= 1.1;
    }
    Ok(Flow::Go(PH_TELEPORT))
}
