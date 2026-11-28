//! Style 7, the `ai[0]` machine: idle (0), walk (1), the short waits (2/11), the paired and resting states (3, 4, 5,
//! 8, 9, 16, 17, 20..23), the listening states (6, 7, 18, 19), the attacks (10, 12, 13, 14, 15) and the aura (24).

use super::*;

fn flag8(t: i32) -> bool {
    t == 300 || t == 447 || t == 610
}
fn flag9(t: i32) -> bool {
    t == 616 || t == 617 || t == 625
}
fn flag10(t: i32) -> bool {
    t == 361 || t == 445 || t == 687
}
fn flag12(t: i32) -> bool {
    flag9(t) || flag10(t)
}

/// The `ai[0]` dispatch (pristine `if (ai[0] == 0f) ... else if ...`).
pub(super) fn dispatch(state: &mut NpcAiState, l: &mut L, _ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Flow, i32> {
    let net = state.input.net_mode;
    let r = &mut state.record;
    let a = r.ai[0];
    if a == 0.0 {
        return Ok(Flow::Go(ph::IDLE));
    }
    if a == 1.0 {
        return Ok(Flow::Go(ph::WALK));
    }
    if a == 2.0 || a == 11.0 {
        if net != 1 {
            r.local_ai[3] -= 1.0;
            if next_max(rng, 60)? == 0 && r.local_ai[3] == 0.0 {
                r.local_ai[3] = 60.0;
                r.direction *= -1;
                r.net_update = 1;
            }
        }
        r.ai[1] -= 1.0;
        r.velocity_x *= 0.8;
        if r.ai[1] <= 0.0 {
            r.local_ai[3] = 40.0;
            r.ai[0] = 0.0;
            r.ai[1] = (60 + next_max(rng, 60)?) as f32;
            r.net_update = 1;
        }
        return Ok(Flow::Go(ph::TAIL));
    }
    if [3.0, 4.0, 5.0, 8.0, 9.0, 16.0, 17.0, 20.0, 21.0, 22.0, 23.0].contains(&a) {
        r.velocity_x *= 0.8;
        r.ai[1] -= 1.0;
        if a == 8.0 && ((r.ai[1] < 60.0) & l.has(b::F17)) {
            r.ai[1] = 180.0;
            r.net_update = 1;
        }
        if a == 5.0 {
            let bx = r.position_x + r.width as f32 / 2.0;
            let by = r.position_y + r.height as f32 - 2.0;
            let (cx, cy) = ((bx as i32) >> 4, (by as i32) >> 4);
            match crate::tile_grid::projectile_golf_cell(cx, cy)? {
                Some(tile) if tile.tile_type != 15 && tile.tile_type != 497 => r.ai[1] = 0.0,
                _ => return Ok(Flow::Yield(ph::STAY_B, svc(S_SIT_ADD, &[cx, cy], &[]))),
            }
        }
        return Ok(Flow::Go(ph::STAY_B));
    }
    if a == 6.0 || a == 7.0 || a == 18.0 || a == 19.0 {
        if a == 18.0 && (r.local_ai[3] < 1.0 || r.local_ai[3] > 2.0) {
            r.local_ai[3] = 2.0;
        }
        r.velocity_x *= 0.8;
        r.ai[1] -= 1.0;
        let num39 = r.ai[2] as i32;
        l.t[0] = num39;
        return Ok(Flow::Yield(ph::TALK_B, svc(S_LISTENER_LOST, &[num39], &[])));
    }
    if a == 10.0 {
        return Ok(Flow::Go(ph::ATK10));
    }
    if a == 12.0 {
        return Ok(Flow::Go(ph::ATK12));
    }
    if a == 13.0 {
        return Ok(Flow::Go(ph::ATK13));
    }
    if a == 14.0 {
        return Ok(Flow::Go(ph::ATK14));
    }
    if a == 15.0 {
        return Ok(Flow::Go(ph::ATK15));
    }
    if a == 24.0 {
        r.velocity_x *= 0.8;
        r.ai[1] -= 1.0;
        r.local_ai[3] += 1.0;
        r.direction = 1;
        r.sprite_direction = 1;
        return Ok(Flow::Yield(ph::ATK24_B, pres(P_AURA, &[], &[1.0])));
    }
    Ok(Flow::Go(ph::TAIL))
}

/// The end of an attack: `ai[0] = (localAI[2] == 8 & flag17) ? 8 : 0` and the cool-down draws.
fn attack_done(r: &mut NpcRecord, l: &L, rng: &mut UnifiedRandom, base: i32, spread: i32) -> Result<(), i32> {
    r.ai[0] = if (r.local_ai[2] == 8.0) & l.has(b::F17) { 8.0 } else { 0.0 };
    r.ai[1] = (base + next_max(rng, spread)?) as f32;
    r.ai[2] = 0.0;
    let v = (base / 2 + next_max(rng, spread)?) as f32;
    r.local_ai[3] = v;
    r.local_ai[1] = v;
    r.net_update = 1;
    Ok(())
}

/// `num57` / `num69`: the danger on the side the NPC faces, when it faces the closer side.
fn faced_target(r: &NpcRecord, l: &L) -> i32 {
    let mut n = -1;
    if l.num14 == 1 && r.sprite_direction == 1 {
        n = l.num16;
    }
    if l.num14 == -1 && r.sprite_direction == -1 {
        n = l.num15;
    }
    n
}

pub(super) fn step(phase: u16, state: &mut NpcAiState, l: &mut L, ans: Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Flow, i32> {
    let input = state.input;
    let net = input.net_mode;
    let r = &mut state.record;
    let t = r.npc_type;
    let flag = l.has(b::FLAG);
    let flag5 = l.has(b::FLAG5);
    let flag17 = l.has(b::F17);
    match phase {
        ph::STAY_B => {
            if r.ai[1] <= 0.0 {
                r.ai[0] = 0.0;
                r.ai[1] = (60 + next_max(rng, 60)?) as f32;
                r.ai[2] = 0.0;
                r.local_ai[3] = (30 + next_max(rng, 60)?) as f32;
                r.net_update = 1;
            }
            Ok(Flow::Go(ph::TAIL))
        }
        ph::TALK_B => {
            let lost = ans.ok_or(NPC_ERR_BAD_STATE)?.bool_value != 0;
            if lost {
                r.ai[1] = 0.0;
            }
            if r.ai[1] > 0.0 {
                let p = ctx.player(l.t[0]).ok_or(NPC_ERR_TABLE)?;
                let num40 = if r.center().0 < p.center().0 { 1 } else { -1 };
                if num40 != r.direction {
                    r.net_update = 1;
                }
                r.direction = num40;
            } else {
                r.ai[0] = 0.0;
                r.ai[1] = (60 + next_max(rng, 60)?) as f32;
                r.ai[2] = 0.0;
                r.local_ai[3] = (30 + next_max(rng, 60)?) as f32;
                r.net_update = 1;
            }
            Ok(Flow::Go(ph::TAIL))
        }
        ph::IDLE => {
            if flag5 && l.num8 != 0 && !flag17 && !l.has(b::F16) {
                r.direction = l.num8;
            }
            if r.stinky != 0 {
                r.ai[0] = 1.0;
            }
            if r.local_ai[3] > 0.0 {
                r.local_ai[3] -= 1.0;
            }
            let num20 = if t == 638 { 60 } else { 120 };
            l.t[0] = num20;
            if (flag10(t) | is_town_slime(t)) && r.wet != 0 {
                r.ai[0] = 1.0;
                r.ai[1] = (200 + next_range(rng, 500, 700)?) as f32;
                r.ai[2] = 0.0;
                r.local_ai[3] = 0.0;
                r.net_update = 1;
                return Ok(Flow::Go(ph::IDLE_END));
            }
            if flag && !flag5 && !town_critter(t) {
                if net != 1 {
                    if l.num6 == l.floor_x && l.num7 == l.floor_y {
                        if r.velocity_x != 0.0 {
                            r.net_update = 1;
                        }
                        if r.velocity_x > 0.1 {
                            r.velocity_x -= 0.1;
                        } else if r.velocity_x < -0.1 {
                            r.velocity_x += 0.1;
                        } else {
                            r.velocity_x = 0.0;
                            return Ok(Flow::Yield(ph::IDLE_PET, svc(S_TRY_SIT, &[l.floor_x, l.floor_y], &[])));
                        }
                        return Ok(Flow::Go(ph::IDLE_PET));
                    }
                    r.direction = if l.num6 > l.floor_x { -1 } else { 1 };
                    r.ai[0] = 1.0;
                    r.ai[1] = (200 + next_max(rng, 200)?) as f32;
                    r.ai[2] = 0.0;
                    r.local_ai[3] = 0.0;
                    r.net_update = 1;
                }
                return Ok(Flow::Go(ph::IDLE_END));
            }
            if flag8(t) {
                r.velocity_x *= 0.5;
            }
            if r.velocity_x > 0.1 {
                r.velocity_x -= 0.1;
            } else if r.velocity_x < -0.1 {
                r.velocity_x += 0.1;
            } else {
                r.velocity_x = 0.0;
            }
            if net != 1 {
                if !flag5 && is_town_pet(t) && r.ai[1] >= 100.0 && r.ai[1] <= 150.0 {
                    pet_idle(r, &input, rng, num20)?;
                }
                if r.ai[1] > 0.0 {
                    r.ai[1] -= 1.0;
                }
                let (tx, ty) = probe_tile(r);
                let drowning = r.wet != 0 && !flag12(t);
                let flags = flag12(t) as i32 | (drowning as i32) << 1 | (drowning as i32) << 2;
                return Ok(Flow::Yield(ph::IDLE_WALK, svc(S_WALK_PREDICT, &[l.num6, l.floor_x, flags, tx, ty], &[])));
            }
            Ok(Flow::Go(ph::IDLE_END))
        }
        ph::IDLE_PET => {
            if is_town_pet(t) {
                pet_idle(r, &input, rng, l.t[0] * 4)?;
            }
            Ok(Flow::Go(ph::IDLE_END))
        }
        ph::IDLE_WALK => {
            let h = ans.ok_or(NPC_ERR_BAD_STATE)?.int_value;
            let avoid2 = h & 2 != 0;
            let drown3 = h & 4 != 0;
            let mut flag21 = true;
            if r.wet != 0 && !flag12(t) && drown3 {
                r.ai[0] = 1.0;
                r.ai[1] = (200 + next_max(rng, 300)?) as f32;
                r.ai[2] = 0.0;
                if town_critter(t) {
                    r.ai[1] += next_range(rng, 200, 400)? as f32;
                }
                r.local_ai[3] = 0.0;
                r.net_update = 1;
            }
            if avoid2 {
                flag21 = false;
            }
            if r.ai[1] <= 0.0 {
                if flag21 && !avoid2 {
                    r.ai[0] = 1.0;
                    r.ai[1] = (200 + next_max(rng, 300)?) as f32;
                    r.ai[2] = 0.0;
                    if town_critter(t) {
                        r.ai[1] += next_range(rng, 200, 400)? as f32;
                    }
                    r.local_ai[3] = 0.0;
                    r.net_update = 1;
                } else {
                    r.direction *= -1;
                    r.ai[1] = (60 + next_max(rng, 120)?) as f32;
                    r.net_update = 1;
                }
            }
            Ok(Flow::Go(ph::IDLE_END))
        }
        ph::IDLE_END => {
            if net != 1 && (!flag || good_resting_spot(r, &input, l.num6, l.num7, l.floor_x, l.floor_y)) {
                let (n6, fx) = (l.num6, l.floor_x);
                if n6 < fx - 25 || n6 > fx + 25 {
                    if r.local_ai[3] == 0.0 {
                        if n6 < fx - 50 && r.direction == -1 {
                            r.direction = 1;
                            r.net_update = 1;
                        } else if n6 > fx + 50 && r.direction == 1 {
                            r.direction = -1;
                            r.net_update = 1;
                        }
                    }
                } else if next_max(rng, 80)? == 0 && r.local_ai[3] == 0.0 {
                    r.local_ai[3] = 200.0;
                    r.direction *= -1;
                    r.net_update = 1;
                }
            }
            Ok(Flow::Go(ph::TAIL))
        }
        ph::WALK => {
            if ((net != 1) & flag) && good_resting_spot(r, &input, l.num6, l.num7, l.floor_x, l.floor_y) && !town_critter(t) {
                r.ai[0] = 0.0;
                r.ai[1] = (200 + next_max(rng, 200)?) as f32;
                r.local_ai[3] = 60.0;
                r.net_update = 1;
                return Ok(Flow::Go(ph::TAIL));
            }
            if !flag12(t) {
                return Ok(Flow::Yield(ph::WALK_B, svc(S_DROWN, &[], &[])));
            }
            Ok(Flow::Go(ph::WALK_B))
        }
        ph::WALK_B => {
            let flag22 = if flag12(t) { false } else { ans.ok_or(NPC_ERR_BAD_STATE)?.bool_value != 0 };
            l.set(b::F22, flag22);
            if !flag22 {
                let (n6, fx) = (l.num6, l.floor_x);
                if net != 1 && r.homeless == 0 && !l.has(b::DUNGEON) && (n6 < fx - 35 || n6 > fx + 35) {
                    if r.position_x < (fx * 16) as f32 && r.direction == -1 {
                        r.ai[1] -= 5.0;
                    } else if r.position_x > (fx * 16) as f32 && r.direction == 1 {
                        r.ai[1] -= 5.0;
                    }
                }
                r.ai[1] -= 1.0;
            }
            if r.ai[1] <= 0.0 {
                r.ai[0] = 0.0;
                r.ai[1] = (300 + next_max(rng, 300)?) as f32;
                r.ai[2] = 0.0;
                if town_critter(t) {
                    r.ai[1] -= next_max(rng, 100)? as f32;
                } else {
                    r.ai[1] += next_max(rng, 900)? as f32;
                }
                r.local_ai[3] = 60.0;
                r.net_update = 1;
            }
            if r.close_door != 0 {
                let cx16 = (r.position_x + (r.width / 2) as f32) / 16.0;
                if cx16 > (r.door_x + 2) as f32 || cx16 < (r.door_x - 2) as f32 {
                    return Ok(Flow::Yield(ph::WALK_C, svc(S_CLOSE_DOOR, &[], &[])));
                }
            }
            Ok(Flow::Go(ph::WALK_C))
        }
        ph::WALK_C => walk_move(state, l, rng),
        ph::WALK_D => walk_ground(state, l, ans, rng),
        ph::WALK_DOOR => {
            if ans.ok_or(NPC_ERR_BAD_STATE)?.bool_value == 0 {
                r.direction *= -1;
                r.net_update = 1;
            }
            Ok(Flow::Go(ph::WALK_STUCK))
        }
        ph::WALK_STUCK => {
            if r.old_position_x == r.position_x && r.old_position_y == r.position_y && r.old_velocity_x == r.velocity_x + 0.0 && !flag17 {
                return Ok(Flow::Yield(ph::WALK_STUCK_B, svc(S_GRAVITY, &[], &[])));
            }
            Ok(Flow::Go(ph::TAIL))
        }
        ph::WALK_STUCK_B => {
            let g = ans.ok_or(NPC_ERR_BAD_STATE)?.float_value;
            if r.old_velocity_y == r.velocity_y + g {
                let old = r.local_ai[2];
                r.local_ai[2] += 1.0;
                if old >= 30.0 {
                    r.local_ai[2] = 0.0;
                    if net != 1 {
                        r.ai[0] = 1.0;
                        r.ai[1] = (200 + next_max(rng, 300)?) as f32;
                        r.ai[2] = 0.0;
                        if town_critter(t) {
                            r.ai[1] += next_range(rng, 200, 400)? as f32;
                        }
                        r.direction *= -1;
                        r.velocity_x *= -1.0;
                        r.net_update = 1;
                    }
                }
            }
            Ok(Flow::Go(ph::TAIL))
        }
        ph::ATK10 => {
            let at = attack_time(t);
            if at as f32 == r.ai[1] {
                r.frame_counter = 0.0;
                r.local_ai[3] = 0.0;
            }
            // (projectile, damage, speed, fire tick, cool-down, spread, aim lift, knockBack)
            let (p, dmg, speed, tick, cool, spread, lift, kb): (i32, i32, f32, i32, i32, i32, f32, f32) = match t {
                38 => (30, 20, 6.0, 10, 180, 120, 16.0, 7.0),
                633 => (880, 15, 24.0, 1, 15, 10, 0.0, 7.0),
                550 => (669, 24, 6.0, 10, 120, 60, 16.0, 9.0),
                588 => (721, 15, 8.0, 5, 20, 10, 16.0, 9.0),
                208 => (588, 30, 6.0, 10, 60, 120, 16.0, 6.0),
                17 => (48, 12, 9.0, 10, 60, 60, 16.0, 1.5),
                369 => (520, 10, 12.0, 10, 0, 1, 16.0, 3.0),
                453 => (21, 14, 14.0, 10, 0, 1, 16.0, 3.0),
                107 => (24, 15, 5.0, 10, 60, 60, 16.0, 1.0),
                124 => (582, 11, 10.0, 1, 30, 30, 0.0, 3.5),
                18 => (583, 8, 8.0, 1, 15, 10, 10.0, 2.0),
                142 => (589, 22, 7.0, 1, 10, 1, 10.0, 2.0),
                _ => (0, 0, 0.0, 0, 0, 0, 0.0, 0.0),
            };
            let range = danger_detect_range(t) as f32;
            r.velocity_x *= 0.8;
            r.ai[1] -= 1.0;
            r.local_ai[3] += 1.0;
            l.t[1] = cool;
            l.t[2] = spread;
            if r.local_ai[3] == tick as f32 && net != 1 {
                return Ok(Flow::Yield(ph::ATK10_B, svc(S_FIRE_THROW, &[p, dmg, l.num14, l.num15, l.num16], &[speed, lift, range, 0.0, kb])));
            }
            Ok(Flow::Go(ph::ATK10_B))
        }
        ph::ATK10_B | ph::ATK12_B | ph::ATK14_C => {
            if r.ai[1] <= 0.0 {
                attack_done(r, l, rng, l.t[1], l.t[2])?;
            }
            Ok(Flow::Go(ph::TAIL))
        }
        ph::ATK12 => {
            let at = attack_time(t);
            if at as f32 == r.ai[1] {
                r.frame_counter = 0.0;
                r.local_ai[3] = 0.0;
            }
            let num57 = faced_target(r, l);
            let hard = input.hard_mode != 0;
            let la3 = r.local_ai[3];
            // (projectile, damage, speed, fire tick, cool-down, spread, knockBack, aim lift, spread radius, flag29)
            let (mut p, mut dmg, mut speed, mut tick, mut cool, mut spread, mut kb, mut lift, mut jitter, mut flag29) = (0, 0, 0.0f32, 0, 0, 0, 0.0f32, 0, 0.0f32, false);
            let mut check229 = false;
            let raise = |tick: &mut i32, flag29: &mut bool, to: i32| {
                if la3 > *tick as f32 {
                    *tick = to;
                    *flag29 = true;
                }
            };
            match t {
                19 => {
                    (p, speed, dmg, cool, spread, kb, tick, jitter) = (14, 13.0, 24, 14, 4, 3.0, 1, 0.5);
                    if at as f32 == r.ai[1] {
                        r.frame_counter = 0.0;
                        r.local_ai[3] = 0.0;
                    }
                    if hard {
                        dmg = 15;
                        let la = r.local_ai[3];
                        for to in [10, 20, 30] {
                            if la > tick as f32 {
                                tick = to;
                                flag29 = true;
                            }
                        }
                    }
                }
                227 => {
                    (p, speed, dmg, cool, spread, kb, tick, jitter) = (587, 10.0, 8, 10, 1, 1.75, 1, 0.5);
                    raise(&mut tick, &mut flag29, 12);
                    raise(&mut tick, &mut flag29, 24);
                    if hard {
                        dmg += 2;
                    }
                }
                368 => {
                    (p, speed, dmg, cool, spread, kb, tick, jitter) = (14, 13.0, 24, 12, 5, 2.0, 1, 0.2);
                    if hard {
                        dmg = 30;
                        p = 357;
                    }
                }
                22 => {
                    speed = 10.0;
                    dmg = 12;
                    tick = 1;
                    if hard {
                        p = 2;
                        cool = 15;
                        spread = 10;
                        dmg += 6;
                    } else {
                        p = 1;
                        cool = 30;
                        spread = 20;
                    }
                    kb = 2.75;
                    lift = 4;
                    jitter = 0.7;
                }
                228 => (p, speed, dmg, tick, cool, spread, kb, lift, jitter) = (267, 14.0, 20, 1, 10, 1, 3.0, 6, 0.4),
                178 => {
                    (p, speed, dmg, cool, spread, kb, tick) = (242, 13.0, if hard { 15 } else { 11 }, 10, 1, 2.0, 1);
                    raise(&mut tick, &mut flag29, 8);
                    raise(&mut tick, &mut flag29, 16);
                    jitter = 0.3;
                }
                229 => {
                    (p, speed, dmg, cool, spread, kb, tick, jitter) = (14, 14.0, 24, 10, 1, 2.0, 1, 0.7);
                    for to in [16, 24, 32, 40, 48] {
                        raise(&mut tick, &mut flag29, to);
                    }
                    check229 = la3 == 0.0 && num57 != -1;
                }
                209 => {
                    p = [134, 133, 135][next_max(rng, 3)? as usize];
                    tick = 1;
                    match p {
                        135 => (speed, dmg, cool, spread, kb, jitter) = (12.0, 30, 30, 10, 7.0, 0.2),
                        133 => (speed, dmg, cool, spread, kb, jitter) = (10.0, 25, 10, 1, 6.0, 0.2),
                        _ => (speed, dmg, cool, spread, kb, jitter) = (13.0, 20, 20, 10, 4.0, 0.1),
                    }
                }
                _ => {}
            }
            r.velocity_x *= 0.8;
            r.ai[1] -= 1.0;
            r.local_ai[3] += 1.0;
            l.t[1] = cool;
            l.t[2] = spread;
            let at_tick = r.local_ai[3] == tick as f32;
            let fire = at_tick && net != 1;
            let aim = at_tick & flag29 && num57 != -1;
            if fire || aim {
                let bits = fire as i32 | (aim as i32) << 1 | (check229 as i32) << 2;
                return Ok(Flow::Yield(ph::ATK12_B, svc(S_FIRE_SHOOT, &[p, dmg, num57, lift, bits], &[speed, jitter, kb])));
            }
            Ok(Flow::Go(ph::ATK12_B))
        }
        ph::ATK13 => {
            r.velocity_x *= 0.8;
            if attack_time(t) as f32 == r.ai[1] {
                r.frame_counter = 0.0;
            }
            r.ai[1] -= 1.0;
            r.local_ai[3] += 1.0;
            if r.local_ai[3] == 1.0 && net != 1 {
                return Ok(Flow::Yield(ph::ATK13_B, svc(S_FIRE_HEAL, &[], &[])));
            }
            Ok(Flow::Go(ph::ATK13_B))
        }
        ph::ATK13_B => {
            if r.ai[1] <= 0.0 {
                r.ai[0] = 0.0;
                r.ai[1] = (10 + next_max(rng, 10)?) as f32;
                r.ai[2] = 0.0;
                r.local_ai[3] = (5 + next_max(rng, 10)?) as f32;
                r.net_update = 1;
            }
            Ok(Flow::Go(ph::TAIL))
        }
        ph::ATK14 => {
            if attack_time(t) as f32 == r.ai[1] {
                r.frame_counter = 0.0;
                r.local_ai[3] = 0.0;
            }
            let num69 = faced_target(r, l);
            // (projectile, speed, damage, fire tick, cool-down, spread, knockBack, aim lift, jitter)
            let (p, speed, dmg, mut tick, cool, spread, kb, lift, jitter): (i32, f32, i32, i32, i32, i32, f32, f32, f32) = match t {
                54 => (585, 10.0, 16, 30, 20, 15, 2.0, 0.0, 1.0),
                108 => (15, 6.0, 18, 15, 15, 5, 3.0, 20.0, 0.0),
                160 => (590, 0.0, 40, 15, 10, 1, 3.0, 0.0, 0.0),
                663 => (950, 0.0, if input.hard_mode != 0 { 20 } else { 15 }, 15, 0, 0, 3.0, 0.0, 0.0),
                20 => (586, 0.0, 0, 24, 10, 1, 3.0, 0.0, 0.0),
                _ => (0, 0.0, 0, 0, 0, 0, 0.0, 0.0, 0.0),
            };
            if t == 160 {
                while r.local_ai[3] > tick as f32 {
                    tick += 15;
                }
            }
            if t == 663 {
                while r.local_ai[3] > tick as f32 {
                    tick += 10;
                }
            }
            let range = danger_detect_range(t) as f32;
            r.velocity_x *= 0.8;
            r.ai[1] -= 1.0;
            r.local_ai[3] += 1.0;
            l.t[1] = cool;
            l.t[2] = spread;
            if r.local_ai[3] == tick as f32 && net != 1 {
                return Ok(Flow::Yield(ph::ATK14_B, svc(S_FIRE_MAGIC, &[p, dmg, num69], &[speed, lift, range, jitter, kb])));
            }
            Ok(Flow::Go(ph::ATK14_B))
        }
        ph::ATK14_B => Ok(Flow::Yield(ph::ATK14_C, pres(P_AURA, &[], &[1.0]))),
        ph::ATK15 => {
            if attack_time(t) as f32 == r.ai[1] {
                r.frame_counter = 0.0;
                r.local_ai[3] = 0.0;
            }
            // (damage, item width/height, cool-down, spread, knockBack)
            let (dmg, size, cool, spread, kb): (i32, i32, i32, i32, f32) = match t {
                207 => (11, 32, 12, 6, 4.25),
                441 => (9, 28, 9, 3, 3.5),
                353 => (10, 32, 15, 8, 5.0),
                _ if is_town_pet(t) => (10, 32, 15, 8, 3.0),
                _ => (0, 0, 0, 0, 0.0),
            };
            r.velocity_x *= 0.8;
            r.ai[1] -= 1.0;
            l.t[1] = cool;
            l.t[2] = spread;
            if net != 1 {
                return Ok(Flow::Yield(ph::ATK15_B, svc(S_SWING, &[dmg, size, size], &[kb])));
            }
            Ok(Flow::Go(ph::ATK15_B))
        }
        ph::ATK15_B => {
            if r.ai[1] > 0.0 {
                return Ok(Flow::Go(ph::TAIL));
            }
            l.set(b::F30, false);
            if flag17 {
                let num85 = -l.num14;
                let (cx, cy) = r.center();
                let clear = can_hit_points(cx, cy, 0, 0, cx + (num85 as f32) * 32.0, cy + 0.0 * 32.0, 0, 0)?;
                if !clear || r.local_ai[2] == 8.0 {
                    l.set(b::F30, true);
                    return Ok(Flow::Yield(ph::ATK15_C, svc(S_SWING_NEXT, &[l.num14, l.num15, l.num16], &[])));
                }
            }
            Ok(Flow::Go(ph::ATK15_C))
        }
        ph::ATK15_C => {
            let mut flag30 = l.has(b::F30);
            if flag30 {
                let h = ans.ok_or(NPC_ERR_BAD_STATE)?;
                if h.int_value != -1 {
                    r.ai[0] = 15.0;
                    r.ai[1] = attack_time(t) as f32;
                    r.ai[2] = 0.0;
                    r.local_ai[3] = 0.0;
                    r.direction = dir_int(h.bool_value != 0);
                    r.net_update = 1;
                } else {
                    flag30 = false;
                }
            }
            if !flag30 {
                attack_done(r, l, rng, l.t[1], l.t[2])?;
            }
            Ok(Flow::Go(ph::TAIL))
        }
        ph::ATK24_B => {
            if r.ai[1] <= 0.0 {
                r.ai[0] = 0.0;
                r.ai[1] = 480.0;
                r.ai[2] = 0.0;
                r.local_ai[1] = 480.0;
                r.net_update = 1;
            }
            Ok(Flow::Go(ph::TAIL))
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// `ai[0] == 1`: the walk speeds, StepDown/StepUp, then the grounded probes (walk prediction) or the town slimes'
/// air check.
fn walk_move(state: &mut NpcAiState, l: &mut L, rng: &mut UnifiedRandom) -> Result<Flow, i32> {
    let input = state.input;
    let r = &mut state.record;
    let t = r.npc_type;
    let flag17 = l.has(b::F17);
    let flag22 = l.has(b::F22);
    let wet = r.wet != 0;
    let (mut num21, mut num22) = (1.0f32, 0.07f32);
    if (t == 614) & flag17 {
        num21 = 1.5;
        num22 = 0.1;
    } else if t == 299 || t == 539 || t == 538 || (639..=645).contains(&t) {
        num21 = 1.5;
    } else if flag9(t) {
        if wet {
            num22 = 1.0;
            num21 = 2.0;
        } else {
            num22 = 0.07;
            num21 = 0.5;
        }
    }
    if t == 625 {
        if wet {
            num22 = 1.0;
            num21 = 2.5;
        } else {
            num22 = 0.07;
            num21 = 0.2;
        }
    }
    if flag8(t) {
        num21 = 2.0;
        num22 = 1.0;
    }
    if r.friendly != 0 && (flag17 | flag22) {
        num21 = 1.5;
        let num23 = 1.0 - r.life as f32 / r.life_max as f32;
        num21 += num23 * 0.9;
        num22 = 0.1;
    }
    if is_town_slime(t) && wet {
        num21 = 2.0;
        num22 = 0.2;
    }
    if flag10(t) && wet {
        if r.velocity_x.abs() < 0.05 && r.velocity_y.abs() < 0.05 {
            r.velocity_x += num21 * 10.0 * r.direction as f32;
        } else {
            r.velocity_x *= 0.9;
        }
    } else if r.velocity_x < -num21 || r.velocity_x > num21 {
        if r.velocity_y == 0.0 {
            r.velocity_x *= 0.8;
            r.velocity_y *= 0.8;
        }
    } else if r.velocity_x < num21 && r.direction == 1 {
        r.velocity_x += num22;
        if r.velocity_x > num21 {
            r.velocity_x = num21;
        }
    } else if r.velocity_x > -num21 && r.direction == -1 {
        r.velocity_x -= num22;
        if r.velocity_x > num21 {
            r.velocity_x = num21;
        }
    }
    let mut flag23 = true;
    if (r.home_tile_y * 16 - 32) as f32 > r.position_y {
        flag23 = false;
    }
    if !flag23 && r.velocity_y == 0.0 {
        step_down(r, &input, 1, false)?;
    }
    if r.velocity_y >= 0.0 {
        step_up(r, &input, 1, flag23, 1)?;
    }
    if r.velocity_y == 0.0 {
        let (num24, num25) = probe_tile(r);
        l.t[1] = num24;
        l.t[2] = num25;
        let flags = flag12(t) as i32 | (flag22 as i32) << 1;
        return Ok(Flow::Yield(ph::WALK_D, svc(S_WALK_PREDICT, &[l.num6, l.floor_x, flags, num24, num25], &[])));
    }
    if is_town_slime(t) && !wet {
        let num34 = (r.center().0 / 16.0) as i32;
        let num35 = ((r.position_y + r.height as f32 - 16.0) / 16.0) as i32;
        let mut num36 = 0;
        for dx in -1..=1 {
            for dy in 1..=6 {
                let c = tile_safely(num34 + dx, num35 + dy)?;
                if c.liquid > 0 || (c.nactive && c.solid) {
                    num36 += 1;
                }
            }
        }
        if num36 <= 2 {
            if r.velocity_x != 0.0 {
                r.net_update = 1;
            }
            r.velocity_x *= 0.2;
            r.ai[0] = 0.0;
            r.ai[1] = (50 + next_max(rng, 50)?) as f32;
            r.ai[2] = 0.0;
            r.local_ai[3] = 40.0;
        }
    }
    Ok(Flow::Go(ph::WALK_STUCK))
}

/// The grounded part of `ai[0] == 1` after the walk prediction: the drowning hop, the edge stop, the stuck flip, the
/// door use and the jumps.
fn walk_ground(state: &mut NpcAiState, l: &mut L, ans: Option<NpcHostResult>, rng: &mut UnifiedRandom) -> Result<Flow, i32> {
    let input = state.input;
    let net = input.net_mode;
    let r = &mut state.record;
    let t = r.npc_type;
    let flag = l.has(b::FLAG);
    let flag17 = l.has(b::F17);
    let flag22 = l.has(b::F22);
    let h = ans.ok_or(NPC_ERR_BAD_STATE)?.int_value;
    let mut keep3 = h & 1 != 0;
    let mut avoid3 = h & 2 != 0;
    let (num24, num25) = (l.t[1], l.t[2]);
    let num26 = 180.0f32;
    let mut flag24 = false;
    let mut flag25 = false;
    if r.wet != 0 && !flag12(t) && like_town(r) && {
        flag25 = flag22;
        flag25
    } && r.local_ai[3] <= 0.0
    {
        avoid3 = true;
        r.local_ai[3] = num26;
        let mut num27 = 0;
        let mut num28 = 0;
        while num28 <= 10 && tile_safely(num24 - r.direction, num25 - num28)?.liquid != 0 {
            num27 += 1;
            num28 += 1;
        }
        let num29 = 0.3f32;
        let mut num30 = (((num27 * 16 + 16) as f32 * 2.0 * num29) as f64).sqrt() as f32;
        if num30 > 26.0 {
            num30 = 26.0;
        }
        r.velocity_y = -num30;
        r.local_ai[3] = r.position_x;
        flag24 = true;
    }
    if avoid3 && !flag24 {
        let num31 = ((r.position_x + (r.width / 2) as f32) / 16.0) as i32;
        let mut num32 = 0;
        for dx in -1..=1 {
            let c = tile_safely(num31 + dx, num25 + 1)?;
            if c.nactive && c.solid {
                num32 += 1;
            }
        }
        if num32 <= 2 {
            if r.velocity_x != 0.0 {
                r.net_update = 1;
            }
            keep3 = false;
            avoid3 = false;
            r.ai[0] = 0.0;
            r.ai[1] = (50 + next_max(rng, 50)?) as f32;
            r.ai[2] = 0.0;
            r.local_ai[3] = 40.0;
        }
    }
    if r.position_x == r.local_ai[3] && !flag24 {
        r.direction *= -1;
        r.net_update = 1;
        r.local_ai[3] = num26;
    }
    if flag22 && !flag24 {
        if r.local_ai[3] > num26 {
            r.local_ai[3] = num26;
        }
        if r.local_ai[3] > 0.0 {
            r.local_ai[3] -= 1.0;
        }
    } else {
        r.local_ai[3] = -1.0;
    }
    let t3 = tile_safely(num24, num25)?;
    let t4 = tile_safely(num24, num25 - 1)?;
    let t5 = tile_safely(num24, num25 - 2)?;
    let flag26 = r.height / 16 < 3;
    if r.town_npc != 0 && t5.nactive && (t5.tile_type == 10 || t5.tile_type == 388) && ((next_max(rng, 10)? == 0) | flag) {
        if net != 1 {
            return Ok(Flow::Yield(ph::WALK_DOOR, svc(S_OPEN_DOOR, &[num24, num25 - 2], &[])));
        }
        return Ok(Flow::Go(ph::WALK_STUCK));
    }
    let dir = r.direction;
    if (r.velocity_x < 0.0 && dir == -1) || (r.velocity_x > 0.0 && dir == 1) {
        let mut flag27 = false;
        let mut flag28 = false;
        let solid = |c: &crate::tile_grid::GolfCell| c.nactive && c.solid && !c.solid_top;
        if solid(&t5) && (!flag26 || solid(&t4)) {
            if !solid_tiles_versatile(&input, num24 - dir * 2, num24 - dir, num25 - 5, num25 - 1)? && !solid_tiles(&input, num24, num24, num25 - 5, num25 - 3)? {
                r.velocity_y = -6.0;
                r.net_update = 1;
            } else if flag8(t) {
                let (cx, cy) = r.center();
                if crate::tile_grid::projectile_worldgen_solid_tile((cx / 16.0) as i32 + dir, (cy / 16.0) as i32)? {
                    r.direction *= -1;
                    r.velocity_x *= 0.0;
                    r.net_update = 1;
                }
            } else if flag17 {
                flag28 = true;
                flag27 = true;
            } else if !flag25 {
                flag27 = true;
            }
        } else if solid(&t4) {
            if !solid_tiles_versatile(&input, num24 - dir * 2, num24 - dir, num25 - 4, num25 - 1)? && !solid_tiles(&input, num24, num24, num25 - 4, num25 - 2)? {
                r.velocity_y = -5.0;
                r.net_update = 1;
            } else if flag17 {
                flag28 = true;
                flag27 = true;
            } else {
                flag27 = true;
            }
        } else if r.position_y + r.height as f32 - (num25 * 16) as f32 > 20.0 && t3.nactive && t3.solid && !(t3.slope == 1 || t3.slope == 2) {
            if !solid_tiles_versatile(&input, num24 - dir * 2, num24, num25 - 3, num25 - 1)? {
                r.velocity_y = -4.4;
                r.net_update = 1;
            } else if flag17 {
                flag28 = true;
                flag27 = true;
            } else {
                flag27 = true;
            }
        } else if avoid3 {
            if !flag25 {
                flag27 = true;
            }
            if flag17 {
                flag28 = true;
            }
        } else if is_town_slime(t) && !solid_tiles_versatile(&input, num24 - dir * 2, num24 - dir, num25 - 2, num25 - 1)? {
            r.velocity_y = -5.0;
            r.net_update = 1;
        }
        if flag28 {
            keep3 = false;
            r.velocity_x = 0.0;
            r.ai[0] = 8.0;
            r.ai[1] = 240.0;
            r.net_update = 1;
        }
        if flag27 {
            r.direction *= -1;
            r.velocity_x *= -1.0;
            r.net_update = 1;
        }
        if keep3 {
            r.ai[1] = 90.0;
            r.net_update = 1;
        }
        if r.velocity_y < 0.0 {
            r.local_ai[3] = r.position_x;
        }
    }
    if r.velocity_y < 0.0 && r.wet != 0 {
        r.velocity_y *= 1.2;
    }
    if r.velocity_y < 0.0 && town_critter(t) && !flag8(t) {
        r.velocity_y *= 1.2;
    }
    let _ = avoid3;
    Ok(Flow::Go(ph::WALK_STUCK))
}
