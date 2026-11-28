//! Style 7, from the top of `AI_007_TownEntities` to the `ai[0]` dispatch: the prelude, the home bookkeeping, the
//! special-case NPCs, the rest teleport, the danger scan and the flee decision. Also the shimmer state (`ai[0] == 25`).

use super::*;

/// `NPC.sWidth` / `sHeight` and the safe ranges derived from them.
const S_WIDTH: i32 = 1920;
const S_HEIGHT: i32 = 1200;
const SAFE_RANGE_X: i32 = 62; // (int)((double)(1920 / 16) * 0.52)
const SAFE_RANGE_Y: i32 = 39; // (int)((double)(1200 / 16) * 0.52)

fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0 + a.2 && a.0 < b.0 + b.2 && b.1 < a.1 + a.3 && a.1 < b.1 + b.3
}

/// `Utils.Remap(value, fromMin, fromMax, toMin, toMax)` (clamped).
pub(super) fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = if from_min < from_max {
        if v < from_min {
            0.0
        } else if v > from_max {
            1.0
        } else {
            (v - from_min) / (from_max - from_min)
        }
    } else if v < from_max {
        1.0
    } else if v > from_min {
        0.0
    } else {
        (v - from_min) / (from_max - from_min)
    };
    to_min + (to_max - to_min) * t
}

pub(super) fn step(phase: u16, state: &mut NpcAiState, l: &mut L, ans: Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Flow, i32> {
    let input = state.input;
    let net = input.net_mode;
    let r = &mut state.record;
    let t = r.npc_type;
    match phase {
        ph::START => Ok(Flow::Yield(ph::PRELUDE, svc(S_PRELUDE, &[], &[]))),
        ph::PRELUDE => {
            let h = ans.ok_or(NPC_ERR_BAD_STATE)?;
            let bits = h.int_value;
            if bits & PRE_STOP != 0 {
                return Ok(Flow::Done);
            }
            l.set(b::FLAG, bits & PRE_FLAG != 0);
            l.set(b::FLAG2, bits & PRE_FLAG2 != 0);
            l.set(b::PARTY, bits & PRE_PARTY != 0);
            l.num3 = h.float_value;
            if (t == 148 || t == 149) && r.local_ai[0] == 0.0 {
                r.local_ai[0] = next_range(rng, 1, 5)? as f32;
            }
            r.dont_take_damage = 0;
            if r.ai[0] == 25.0 {
                return Ok(Flow::Go(ph::SHIM));
            }
            if town_critter(t) && r.target == 255 {
                target_closest(r, ctx, true)?;
                let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
                if r.position_x < p.position_x {
                    r.direction = 1;
                    r.sprite_direction = r.direction;
                }
                if r.position_x > p.position_x {
                    r.direction = -1;
                    r.sprite_direction = r.direction;
                }
                if r.home_tile_x == -1 {
                    let x = ((r.position_x + (r.width / 2) as f32) / 16.0) as i32;
                    return Ok(Flow::Yield(ph::SETUP, svc(S_HOME, &[r.homeless as i32, x, r.home_tile_y], &[])));
                }
            } else if r.home_tile_x == -1 && r.home_tile_y == -1 && r.velocity_y == 0.0 && r.shimmering == 0 {
                let x = r.center().0 as i32 / 16;
                let y = (r.position_y + r.height as f32 + 4.0) as i32 / 16;
                return Ok(Flow::Yield(ph::SETUP, svc(S_HOME, &[r.homeless as i32, x, y], &[])));
            }
            Ok(Flow::Go(ph::SETUP))
        }
        ph::SETUP => {
            l.num6 = (r.position_x + (r.width / 2) as f32) as i32 / 16;
            l.num7 = (r.position_y + r.height as f32 + 1.0) as i32 / 16;
            r.direction_y = -1;
            if r.direction == 0 {
                r.direction = 1;
            }
            let flag6 = r.ai[0] == 24.0;
            Ok(Flow::Yield(ph::AFTER_SETUP, svc(S_SETUP, &[l.num6, l.num7, flag6 as i32], &[])))
        }
        ph::AFTER_SETUP => {
            let h = ans.ok_or(NPC_ERR_BAD_STATE)?;
            l.floor_x = (h.int_value & 0x7fff) - 1;
            l.floor_y = ((h.int_value >> 15) & 0x7fff) - 1;
            l.num8 = h.float_value as i32;
            let bb = h.bool_value;
            l.set(b::FLAG5, bb & 1 != 0);
            l.set(b::LOADED, bb & 2 != 0);
            l.set(b::TILE666, bb & 4 != 0);
            l.set(b::DUNGEON, bb & 8 != 0);
            if r.ai[3] == 1.0 {
                r.life = -1;
                return Ok(Flow::Yield(ph::DIE_END, svc(S_DIE, &[], &[])));
            }
            Ok(Flow::Go(ph::OLD_MAN))
        }
        ph::DIE_END => {
            r.active = 0;
            r.net_update = 1;
            Ok(Flow::Done)
        }
        ph::OLD_MAN => {
            if t == 37 && net != 1 {
                return Ok(Flow::Yield(ph::OLD_MAN_B, svc(S_OLD_MAN, &[], &[])));
            }
            Ok(Flow::Go(ph::MERCHANT))
        }
        ph::OLD_MAN_B => {
            if ans.ok_or(NPC_ERR_BAD_STATE)?.bool_value != 0 {
                r.ai[3] = 1.0;
                r.net_update = 1;
            }
            Ok(Flow::Go(ph::MERCHANT))
        }
        ph::MERCHANT => {
            if t != 368 {
                return Ok(Flow::Go(ph::ANGLER));
            }
            r.homeless = 1;
            if input.day_time != 0 {
                return Ok(Flow::Go(ph::ANGLER));
            }
            if r.shimmering == 0 {
                let x = (r.center().0 / 16.0) as i32;
                let y = (r.position_y + r.height as f32 + 2.0) as i32 / 16;
                return Ok(Flow::Yield(ph::MERCHANT_B, svc(S_HOME, &[1, x, y], &[])));
            }
            Ok(Flow::Go(ph::MERCHANT_B))
        }
        ph::MERCHANT_B => {
            if !l.has(b::FLAG5) && r.ai[0] == 0.0 {
                r.ai[0] = 1.0;
                r.ai[1] = 200.0;
            }
            l.set(b::FLAG, false);
            Ok(Flow::Go(ph::ANGLER))
        }
        ph::ANGLER => {
            l.t[0] = 0;
            if t == 369 && r.homeless != 0 && r.wet != 0 {
                let cx = r.center().0;
                if cx / 16.0 < 380.0 || cx / 16.0 > (input.max_tiles_x - 380) as f32 {
                    l.t[0] = 1;
                    return Ok(Flow::Yield(ph::ANGLER_B, svc(S_HOME, &[r.homeless as i32, input.spawn_tile_x, input.spawn_tile_y], &[])));
                }
                return Ok(Flow::Go(ph::ANGLER_B));
            }
            Ok(Flow::Go(ph::CRITTER))
        }
        ph::ANGLER_B => {
            if l.t[0] == 1 {
                r.ai[0] = 1.0;
                r.ai[1] = 200.0;
            }
            if r.position_x / 16.0 < 300.0 {
                r.direction = 1;
            } else if r.position_x / 16.0 > (input.max_tiles_x - 300) as f32 {
                r.direction = -1;
            }
            Ok(Flow::Go(ph::CRITTER))
        }
        ph::CRITTER => {
            if critter_can_turn(t) {
                if net != 1 {
                    return Ok(Flow::Yield(ph::CRITTER_B, svc(S_CRITTER_TURN, &[], &[])));
                }
                return Ok(Flow::Go(ph::CRITTER_B));
            }
            Ok(Flow::Go(ph::LOADED))
        }
        ph::CRITTER_B => {
            if ans.is_some_and(|h| h.bool_value != 0) {
                r.ai[3] = 2.0;
                r.net_update = 1;
            }
            if r.ai[3] != 0.0 {
                if r.life_max == 5 {
                    r.life_max = 25;
                    r.life = 25;
                    r.defense = r.def_defense + 6;
                    r.damage = 20;
                }
                r.ai_style = 3;
            }
            Ok(Flow::Go(ph::LOADED))
        }
        ph::LOADED => {
            if !l.has(b::LOADED) {
                return Ok(Flow::Done);
            }
            if l.has(b::TILE666) && net != 1 {
                return Ok(Flow::Yield(ph::REST, svc(S_BUFF_666, &[], &[])));
            }
            Ok(Flow::Go(ph::REST))
        }
        ph::REST => {
            let flag = l.has(b::FLAG);
            if r.homeless == 0
                && net != 1
                && r.town_npc != 0
                && (flag || (t == 37 && l.has(b::DUNGEON)))
                && !good_resting_spot(r, &input, l.num6, l.num7, l.floor_x, l.floor_y)
            {
                let mut flag7 = true;
                for k in 0..2 {
                    if !flag7 {
                        break;
                    }
                    let mut rect = (
                        (r.position_x + (r.width / 2) as f32 - (S_WIDTH / 2) as f32 - SAFE_RANGE_X as f32) as i32,
                        (r.position_y + (r.height / 2) as f32 - (S_HEIGHT / 2) as f32 - SAFE_RANGE_Y as f32) as i32,
                        S_WIDTH + SAFE_RANGE_X * 2,
                        S_HEIGHT + SAFE_RANGE_Y * 2,
                    );
                    if k == 1 {
                        rect = (
                            l.floor_x * 16 + 8 - S_WIDTH / 2 - SAFE_RANGE_X,
                            l.floor_y * 16 + 8 - S_HEIGHT / 2 - SAFE_RANGE_Y,
                            S_WIDTH + SAFE_RANGE_X * 2,
                            S_HEIGHT + SAFE_RANGE_Y * 2,
                        );
                    }
                    for p in ctx.players.iter().take(255) {
                        if p.active != 0 && intersects((p.position_x as i32, p.position_y as i32, p.width, p.height), rect) {
                            flag7 = false;
                            break;
                        }
                    }
                }
                if flag7 {
                    return Ok(Flow::Yield(ph::DANGER, svc(S_TELEPORT_HOME, &[l.floor_x, l.floor_y], &[])));
                }
            }
            Ok(Flow::Go(ph::DANGER))
        }
        ph::DANGER => {
            let flag9 = t == 616 || t == 617 || t == 625;
            let mut num10 = 200.0f32;
            if danger_detect_range(t) != -1 {
                num10 = danger_detect_range(t) as f32;
            }
            let mut num11 = num10;
            if l.has(b::FLAG5) && attack_type(t) == 3 && num11 < 250.0 {
                num11 = 250.0;
            }
            l.set(b::F16, false);
            l.set(b::F17, false);
            l.set(b::F18, false);
            l.set(b::N14_POS, true);
            l.num15 = -1;
            l.num16 = -1;
            l.num19 = 0.0;
            if !flag9 && net != 1 {
                return Ok(Flow::Yield(ph::DANGER_B, svc(S_DANGER, &[l.has(b::FLAG5) as i32], &[num11, num10])));
            }
            Ok(Flow::Go(ph::FLEE))
        }
        ph::DANGER_B => {
            let h = ans.ok_or(NPC_ERR_BAD_STATE)?;
            let v = h.int_value;
            l.set(b::F16, v & 1 != 0);
            l.set(b::F17, v & 2 != 0);
            l.set(b::F18, v & 4 != 0);
            l.num15 = ((v >> 3) & 0x1ff) - 1;
            l.num16 = ((v >> 12) & 0x1ff) - 1;
            l.set(b::N14_POS, v & (1 << 21) != 0);
            l.num19 = h.float_value;
            Ok(Flow::Go(ph::FLEE))
        }
        ph::FLEE => {
            l.num14 = 0;
            if l.has(b::F17) && !l.has(b::FLAG5) {
                l.num14 = if l.has(b::N14_POS) { 1 } else { -1 };
                let num14 = l.num14;
                let a0 = r.ai[0];
                if a0 == 8.0 {
                    if r.direction == -num14 {
                        r.ai[0] = 1.0;
                        r.ai[1] = (300 + next_max(rng, 300)?) as f32;
                        r.ai[2] = 0.0;
                        r.local_ai[3] = 0.0;
                        r.net_update = 1;
                    }
                } else if a0 != 10.0 && a0 != 12.0 && a0 != 13.0 && a0 != 14.0 && a0 != 15.0 {
                    let ps = pretty_safe(t);
                    if ps != -1 && (ps as f32) < l.num19 {
                        l.set(b::F17, false);
                    } else if a0 != 1.0 {
                        let (tx, ty) = probe_tile(r);
                        let flag12 = matches!(t, 616 | 617 | 625 | 361 | 445 | 687);
                        let drowning = r.wet != 0 && !flag12;
                        let flags = flag12 as i32 | (drowning as i32) << 1;
                        return Ok(Flow::Yield(ph::FLEE_WALK, svc(S_WALK_PREDICT, &[l.num6, l.floor_x, flags, tx, ty], &[])));
                    } else if !l.has(b::FLAG2) && a0 == 1.0 && r.direction != -num14 {
                        r.direction = -num14;
                        r.net_update = 1;
                    }
                }
            }
            Ok(Flow::Go(ph::STATE))
        }
        ph::FLEE_WALK => {
            let h = ans.ok_or(NPC_ERR_BAD_STATE)?;
            let avoid = h.int_value & 2 != 0;
            if !avoid {
                let a0 = r.ai[0];
                if a0 == 3.0 || a0 == 4.0 || a0 == 16.0 || a0 == 17.0 {
                    return Ok(Flow::Yield(ph::FLEE_SET, svc(S_PARTNER_RELEASE, &[r.ai[2] as i32, -l.num14], &[])));
                }
                return Ok(Flow::Go(ph::FLEE_SET));
            }
            Ok(Flow::Go(ph::STATE))
        }
        ph::FLEE_SET => {
            r.ai[0] = 1.0;
            r.ai[1] = (120 + next_max(rng, 120)?) as f32;
            r.ai[2] = 0.0;
            r.local_ai[3] = 0.0;
            r.direction = if l.has(b::FLAG2) { l.num14 } else { -l.num14 };
            r.net_update = 1;
            Ok(Flow::Go(ph::STATE))
        }
        ph::STATE => states::dispatch(state, l, ctx, rng),
        ph::SHIM => {
            r.dont_take_damage = 1;
            if r.ai[1] == 0.0 {
                r.velocity_x = 0.0;
            }
            r.shimmer_wet = 0;
            r.wet = 0;
            r.lava_wet = 0;
            r.honey_wet = 0;
            if r.ai[1] == 0.0 && net == 1 {
                return Ok(Flow::Done);
            }
            if r.ai[1] == 0.0 && r.ai[2] < 1.0 {
                return Ok(Flow::Yield(ph::SHIM_B, svc(S_SHIMMER_LAND, &[], &[])));
            }
            Ok(Flow::Go(ph::SHIM_B))
        }
        ph::SHIM_B => {
            if r.ai[2] > 0.0 {
                r.ai[2] -= 1.0;
                if r.ai[2] <= 0.0 {
                    r.ai[1] = 1.0;
                }
                return Ok(Flow::Done);
            }
            r.ai[1] += 1.0;
            if r.ai[1] >= 30.0 {
                if !wet_collision(r, &input)?.0 {
                    r.shimmer_transparency = (r.shimmer_transparency - 1.0 / 60.0).clamp(0.0, 1.0);
                } else {
                    r.ai[1] = 30.0;
                }
                r.velocity_x = 0.0;
                r.velocity_y = -4.0 * r.shimmer_transparency;
            }
            let num5 = next_float(rng) * 2.0 - 1.0;
            let dust = next_float(rng) > remap(r.ai[1], 30.0, 60.0, 1.0, 0.5);
            Ok(Flow::Yield(ph::SHIM_C, pres(P_SHIMMER_FX, &[dust as i32], &[num5])))
        }
        ph::SHIM_C => {
            if r.ai[1] > 60.0 && next_max(rng, 15)? == 0 {
                return Ok(Flow::Yield(ph::SHIM_D, pres(P_SHIMMER_PARTICLES, &[], &[])));
            }
            Ok(Flow::Go(ph::SHIM_D))
        }
        ph::SHIM_D => {
            target_closest(r, ctx, true)?;
            if r.ai[1] >= 75.0 && r.shimmer_transparency <= 0.0 && net != 1 {
                r.ai = [0.0; 4];
                r.velocity_x = 0.0;
                r.velocity_y = -4.0;
                r.local_ai = [0.0; 4];
                r.net_update = 1;
                r.town_npc_variation_index = if r.town_npc_variation_index != 1 { 1 } else { 0 };
                return Ok(Flow::Yield(ph::END, svc(S_SHIMMER_DONE, &[], &[])));
            }
            Ok(Flow::Done)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}
