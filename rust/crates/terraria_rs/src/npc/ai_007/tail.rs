//! Style 7, after the `ai[0]` machine: town slimes and swimming critters in water, the social / attack selection
//! (chat pairs, party dances, listening, sitting, interacting, the nurse, the attack starts) and the per-type lights.

use super::*;

pub(super) fn step(phase: u16, state: &mut NpcAiState, l: &mut L, ans: Option<NpcHostResult>, _ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Flow, i32> {
    let input = state.input;
    let net = input.net_mode;
    let r = &mut state.record;
    let t = r.npc_type;
    let flag5 = l.has(b::FLAG5);
    let flag17 = l.has(b::F17);
    match phase {
        ph::TAIL => {
            let flag10 = t == 361 || t == 445 || t == 687;
            let flag13 = matches!(t, 616 | 617 | 625) || flag10;
            if is_town_slime(t) && r.wet != 0 {
                let num89 = (r.center().0 / 16.0) as i32;
                let num90 = 5;
                if r.collide_x != 0 || (num89 < num90 && r.direction == -1) || (num89 > input.max_tiles_x - num90 && r.direction == 1) {
                    r.direction *= -1;
                    r.velocity_x *= -0.25;
                    r.net_update = 1;
                }
                r.velocity_y *= 0.9;
                r.velocity_y -= 0.5;
                if r.velocity_y < -15.0 {
                    r.velocity_y = -15.0;
                }
            }
            if flag13 && r.wet != 0 {
                if flag10 {
                    r.ai[1] = 50.0;
                }
                let num91 = (r.center().0 / 16.0) as i32;
                let num92 = 5;
                if r.collide_x != 0 || (num91 < num92 && r.direction == -1) || (num91 > input.max_tiles_x - num92 && r.direction == 1) {
                    r.direction *= -1;
                    r.velocity_x *= -0.25;
                    r.net_update = 1;
                }
                let (cx, cy) = r.center();
                match get_water_line(&input, (cx as i32) >> 4, (cy as i32) >> 4)? {
                    Some(h) => {
                        let num93 = cy + 1.0;
                        if cy > h {
                            r.velocity_y -= 0.8;
                            if r.velocity_y < -4.0 {
                                r.velocity_y = -4.0;
                            }
                            if num93 + r.velocity_y < h {
                                r.velocity_y = h - num93;
                            }
                        } else {
                            r.velocity_y = r.velocity_y.min(h - num93);
                        }
                    }
                    None => r.velocity_y -= 0.2,
                }
            }
            if net != 1 && like_town(r) && (!flag5 | flag17) {
                if flag5 {
                    l.num3 *= 0.8;
                    l.num14 = if l.has(b::N14_POS) { 1 } else { -1 };
                }
                let flag31 = r.ai[0] < 2.0 && !flag17 && r.wet == 0;
                let mut flag32 = (r.ai[0] < 2.0 || r.ai[0] == 8.0) && flag17 && !l.has(b::F18);
                if r.local_ai[1] > 0.0 {
                    r.local_ai[1] -= 1.0;
                }
                if r.local_ai[1] > 0.0 {
                    flag32 = false;
                }
                if flag32 && t == 124 && r.local_ai[0] == 1.0 {
                    flag32 = false;
                }
                l.set(b::F31, flag31);
                l.set(b::F32, flag32);
                if flag32 && t == 20 {
                    return Ok(Flow::Yield(ph::SOCIAL, svc(S_DRYAD_SCAN, &[], &[])));
                }
                return Ok(Flow::Go(ph::SOCIAL));
            }
            Ok(Flow::Go(ph::LIGHTS))
        }
        ph::SOCIAL => {
            if let Some(h) = ans {
                l.set(b::F32, h.bool_value != 0);
            }
            let f31 = l.has(b::F31);
            let pet = is_town_pet(t);
            let can_talk = like_town(r) && r.ai_style == 7 && r.velocity_y == 0.0 && !pet;
            let a0 = r.ai[0] == 0.0;
            let a1 = r.ai[0] == 1.0;
            let vy0 = r.velocity_y == 0.0;
            let num = if t == 638 || t == 656 || is_town_slime(t) { 0 } else { 300 };
            if (can_talk & f31) && a0 && vy0 && next_max(rng, 300)? == 0 {
                let n = chat_length(rng)?;
                return Ok(Flow::Yield(ph::NURSE, svc(S_CHAT_PARTNER, &[3, n], &[])));
            } else if (can_talk & f31) && a0 && vy0 && next_max(rng, 1800)? == 0 {
                let n = chat_length(rng)?;
                return Ok(Flow::Yield(ph::NURSE, svc(S_CHAT_PARTNER, &[16, n], &[])));
            } else if (!pet & f31) && a0 && vy0 && next_max(rng, 1200)? == 0 && (t == 208 || (l.has(b::PARTY) && attack_type(t) == attack_type(208))) {
                return Ok(Flow::Yield(ph::NURSE, svc(S_PLAYER_PICK, &[6, 300, 150], &[])));
            } else if f31 && a0 && vy0 && next_max(rng, 600)? == 0 && t == 550 {
                return Ok(Flow::Yield(ph::NURSE, svc(S_PLAYER_PICK, &[18, 300, 150], &[])));
            } else if (!pet & f31) && a0 && vy0 && next_max(rng, 1800)? == 0 {
                r.ai[0] = 2.0;
                r.ai[1] = (45 * next_range(rng, 1, 2)?) as f32;
                r.net_update = 1;
            } else if f31 && a0 && vy0 && next_max(rng, 600)? == 0 && t == 229 {
                r.ai[0] = 11.0;
                r.ai[1] = (30 * next_range(rng, 1, 4)?) as f32;
                r.net_update = 1;
            } else if f31 && a0 && vy0 && next_max(rng, 1200)? == 0 {
                return Ok(Flow::Yield(ph::NURSE, svc(S_PLAYER_PICK, &[7, 220, 150], &[])));
            } else if f31 && a1 && vy0 && num > 0 && next_max(rng, num)? == 0 {
                let bx = r.position_x + r.width as f32 / 2.0;
                let by = r.position_y + r.height as f32 - 2.0;
                l.t[1] = (bx as i32) >> 4;
                l.t[2] = (by as i32) >> 4;
                return Ok(Flow::Yield(ph::SIT_B, svc(S_SIT_CHECK, &[l.t[1], l.t[2]], &[])));
            } else if f31 && a1 && vy0 && next_max(rng, 600)? == 0 {
                return Ok(Flow::Yield(ph::PLOT_B, svc(S_PLOT_AVOIDED, &[], &[])));
            }
            Ok(Flow::Go(ph::NURSE))
        }
        ph::SIT_B => {
            let h = ans.ok_or(NPC_ERR_BAD_STATE)?;
            if h.bool_value != 0 {
                r.ai[0] = 5.0;
                r.ai[1] = (900 + next_max(rng, 10800)?) as f32;
                r.direction = if h.int_value != 0 { 1 } else { -1 };
                let x = (l.t[1] * 16 + 8 + 2 * r.direction) as f32;
                let y = (l.t[2] * 16 + 16) as f32;
                r.position_x = x - r.width as f32 / 2.0;
                r.position_y = y - r.height as f32;
                r.velocity_x = 0.0;
                r.velocity_y = 0.0;
                r.local_ai[3] = 0.0;
                r.net_update = 1;
            }
            Ok(Flow::Go(ph::NURSE))
        }
        ph::PLOT_B => {
            let v = ans.ok_or(NPC_ERR_BAD_STATE)?.int_value;
            if v & 1 != 0 && v & 2 != 0 {
                r.ai[0] = 9.0;
                r.ai[1] = (40 + next_max(rng, 90)?) as f32;
                r.velocity_x = 0.0;
                r.velocity_y = 0.0;
                r.local_ai[3] = 0.0;
                r.net_update = 1;
            }
            Ok(Flow::Go(ph::NURSE))
        }
        ph::NURSE => {
            if net != 1 && r.ai[0] < 2.0 && r.velocity_y == 0.0 && t == 18 && r.breath > 0 {
                return Ok(Flow::Yield(ph::NURSE_B, svc(S_NURSE_SCAN, &[], &[])));
            }
            Ok(Flow::Go(ph::ATTACK))
        }
        ph::NURSE_B => {
            let h = ans.ok_or(NPC_ERR_BAD_STATE)?;
            if h.int_value != -1 {
                r.ai[0] = 13.0;
                r.ai[1] = 34.0;
                r.ai[2] = h.int_value as f32;
                r.local_ai[3] = 0.0;
                r.direction = dir_int(h.bool_value != 0);
                r.net_update = 1;
            }
            Ok(Flow::Go(ph::ATTACK))
        }
        ph::ATTACK => {
            if !(net != 1 && like_town(r) && (!flag5 | flag17)) {
                return Ok(Flow::Go(ph::LIGHTS));
            }
            let chance = attack_average_chance(t);
            let mut num121 = (chance as f32 * l.num3) as i32;
            if num121 < 1 {
                num121 = 1;
            }
            let at = attack_type(t);
            if l.has(b::F32) && r.velocity_y == 0.0 && (0..=3).contains(&at) && chance > 0 && next_max(rng, num121)? == 0 {
                l.t[0] = at;
                let mode = if at == 0 || at == 3 { 0 } else { 1 };
                return Ok(Flow::Yield(ph::ATTACK_SET, svc(S_PICK_TARGET, &[mode, l.num14, l.num15, l.num16, (t == 633) as i32], &[])));
            }
            Ok(Flow::Go(ph::LIGHTS))
        }
        ph::ATTACK_SET => {
            let h = ans.ok_or(NPC_ERR_BAD_STATE)?;
            let idx = h.int_value;
            let dir = dir_int(h.bool_value != 0);
            let time = attack_time(t) as f32;
            let start = |r: &mut NpcRecord, state: f32, ai2: f32, face: bool| {
                r.local_ai[2] = r.ai[0];
                r.ai[0] = state;
                r.ai[1] = time;
                r.ai[2] = ai2;
                r.local_ai[3] = 0.0;
                if face {
                    r.direction = dir;
                }
                r.net_update = 1;
            };
            match l.t[0] {
                0 if idx != -1 => start(r, 10.0, 0.0, true),
                1 if idx != -1 => {
                    let y = h.float_value;
                    if y <= 0.5 && y >= -0.5 {
                        start(r, 12.0, y, true);
                    }
                }
                2 => {
                    if idx != -1 {
                        start(r, 14.0, 0.0, true);
                    } else if t == 20 {
                        start(r, 14.0, 0.0, false);
                    }
                }
                3 if idx != -1 => start(r, 15.0, 0.0, true),
                _ => {}
            }
            Ok(Flow::Go(ph::LIGHTS))
        }
        ph::LIGHTS => {
            if t == 681 || t == 683 || t == 687 {
                return Ok(Flow::Yield(ph::END, pres(P_LIGHTS, &[], &[])));
            }
            Ok(Flow::Done)
        }
        ph::END => Ok(Flow::Done),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// `420 * (Next(2) != 0 ? Next(1, 3) : Next(1, 4))`.
fn chat_length(rng: &mut UnifiedRandom) -> Result<i32, i32> {
    let n = 420;
    Ok(if next_max(rng, 2)? != 0 { n * next_range(rng, 1, 3)? } else { n * next_range(rng, 1, 4)? })
}
