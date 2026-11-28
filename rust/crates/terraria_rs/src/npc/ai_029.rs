//! NPC AI style 29, The Hungry (pristine NPC.cs 26381, `aiStyle == 29`), as a phase machine over the shared pump.
//!
//! Native: the leash to the wall, the expert multipliers and the movement. Host (NpcStyle29.cs): services 2900 / 2901
//! answer the wall's index (refreshing its context row) and the draw area as in style 28, service 2902 the damage scaled
//! by difficulty, presentation 2900 the light.
//!
//! Locals that survive a yield: extra[0] the wall's index, extra[1] / extra[2] the draw area top / bottom,
//! scratch_f[0] `num414` (acceleration), scratch_f[1] `num415` (leash).

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_LIGHT: i32 = npc_family_id(29, 0); // Lighting.AddLight(i1, i2, 0.3, 0.2, 0.1)
pub const S_WOF: i32 = npc_family_id(29, 0); // int = Main.wofNPCIndex; refreshes that NPC's peer row
pub const S_WOF_AREA: i32 = npc_family_id(29, 1); // int = Main.wofDrawAreaTop, float = Main.wofDrawAreaBottom
pub const S_DAMAGE: i32 = npc_family_id(29, 2); // int = GetAttackDamage_ScaledByDifficulty(f0)

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            if state.record.just_hit != 0 {
                state.record.ai[1] = 10.0;
            }
            yield_cmd(state, 1, service(S_WOF, &[], &[]))
        }
        1 => {
            let idx = answer(host)?.int_value;
            if idx < 0 {
                state.record.active = 0;
                return finish(state);
            }
            state.extra[0] = idx;
            yield_cmd(state, 2, service(S_WOF_AREA, &[], &[]))
        }
        2 => {
            let h = answer(host)?;
            state.extra[1] = h.int_value;
            state.extra[2] = h.float_value as i32;
            let wof = *ctx.npc(state.extra[0]).ok_or(NPC_ERR_TABLE)?;
            let r = &mut state.record;
            target_closest(r, ctx, true)?;
            let mut num414 = 0.1f32;
            let mut num415 = 300.0f32;
            r.damage = r.def_damage;
            let mut num416 = 0;
            let (wl, wm) = (wof.life as f64, wof.life_max as f64);
            if wl < wm * 0.5 {
                num416 = 60;
                r.defense = 30;
                if input.expert_mode == 0 {
                    num415 = 700.0;
                } else {
                    num414 += 0.066;
                }
            } else if wl < wm * 0.75 {
                num416 = 45;
                r.defense = 20;
                if input.expert_mode == 0 {
                    num415 = 500.0;
                } else {
                    num414 += 0.033;
                }
            }
            state.scratch_f[0] = num414;
            state.scratch_f[1] = num415;
            if num416 > 0 {
                return yield_cmd(state, 3, service(S_DAMAGE, &[], &[num416 as f32]));
            }
            state.phase = 3;
            Ok(None)
        }
        3 => {
            if let Some(h) = host.take() {
                state.record.damage = h.int_value;
            }
            let wof = *ctx.npc(state.extra[0]).ok_or(NPC_ERR_TABLE)?;
            let (area_top, area_bottom) = (state.extra[1], state.extra[2]);
            let num414 = state.scratch_f[0];
            let mut num415 = state.scratch_f[1];
            let p = *player(ctx, state.record.target)?;
            let r = &mut state.record;
            let expert = input.expert_mode != 0;
            if expert {
                r.defense = r.def_defense;
                let who = r.who_am_i;
                if who % 4 == 0 {
                    num415 *= 1.75;
                }
                if who % 4 == 1 {
                    num415 *= 1.5;
                }
                if who % 4 == 2 {
                    num415 *= 1.25;
                }
                if who % 3 == 0 {
                    num415 *= 1.5;
                }
                if who % 3 == 1 {
                    num415 *= 1.25;
                }
                num415 *= 0.75;
            }
            let num417 = wof.position_x + (wof.width / 2) as f32;
            let num418 = (area_bottom - area_top) as f32;
            let y2 = area_top as f32 + num418 * r.ai[0];
            r.ai[2] += 1.0;
            if r.ai[2] > 100.0 {
                num415 = ((num415 * 1.3) as i32) as f32;
                if r.ai[2] > 200.0 {
                    r.ai[2] = 0.0;
                }
            }
            let mut num419 = p.position_x + (p.width / 2) as f32 - (r.width / 2) as f32 - num417;
            let mut num420 = p.position_y + (p.height / 2) as f32 - (r.height / 2) as f32 - y2;
            let mut num421 = ((num419 * num419 + num420 * num420) as f64).sqrt() as f32;
            if r.ai[1] == 0.0 {
                if num421 > num415 {
                    num421 = num415 / num421;
                    num419 *= num421;
                    num420 *= num421;
                }
                if r.position_x < num417 + num419 {
                    r.velocity_x += num414;
                    if r.velocity_x < 0.0 && num419 > 0.0 {
                        r.velocity_x += num414 * 2.5;
                    }
                } else if r.position_x > num417 + num419 {
                    r.velocity_x -= num414;
                    if r.velocity_x > 0.0 && num419 < 0.0 {
                        r.velocity_x -= num414 * 2.5;
                    }
                }
                if r.position_y < y2 + num420 {
                    r.velocity_y += num414;
                    if r.velocity_y < 0.0 && num420 > 0.0 {
                        r.velocity_y += num414 * 2.5;
                    }
                } else if r.position_y > y2 + num420 {
                    r.velocity_y -= num414;
                    if r.velocity_y > 0.0 && num420 < 0.0 {
                        r.velocity_y -= num414 * 2.5;
                    }
                }
                let mut num422 = 4.0f32;
                if expert {
                    let mut num423 = 1.5f32;
                    let num424 = if wof.life_max != 0 { (wof.life / wof.life_max) as f32 } else { return Err(NPC_ERR_BAD_STATE) };
                    if (num424 as f64) < 0.75 {
                        num423 += 0.7;
                    }
                    if (num424 as f64) < 0.5 {
                        num423 += 0.7;
                    }
                    if (num424 as f64) < 0.25 {
                        num423 += 0.9;
                    }
                    if (num424 as f64) < 0.1 {
                        num423 += 0.9;
                    }
                    num423 *= 1.25;
                    num423 += 0.3;
                    num422 += num423 * 0.35;
                    let (cx, _) = r.center();
                    let (wcx, _) = wof.center();
                    if cx < wcx && wof.velocity_x > 0.0 {
                        num422 += 6.0;
                    }
                    if cx > wcx && wof.velocity_x < 0.0 {
                        num422 += 6.0;
                    }
                }
                if r.velocity_x > num422 {
                    r.velocity_x = num422;
                }
                if r.velocity_x < -num422 {
                    r.velocity_x = -num422;
                }
                if r.velocity_y > num422 {
                    r.velocity_y = num422;
                }
                if r.velocity_y < -num422 {
                    r.velocity_y = -num422;
                }
            } else if r.ai[1] > 0.0 {
                r.ai[1] -= 1.0;
            } else {
                r.ai[1] = 0.0;
            }
            if num419 > 0.0 {
                r.sprite_direction = 1;
                r.rotation = (num420 as f64).atan2(num419 as f64) as f32;
            }
            if num419 < 0.0 {
                r.sprite_direction = -1;
                r.rotation = (num420 as f64).atan2(num419 as f64) as f32 + 3.14;
            }
            let lx = (r.position_x + (r.width / 2) as f32) as i32 / 16;
            let ly = (r.position_y + (r.height / 2) as f32) as i32 / 16;
            yield_cmd(state, 4, presentation(P_LIGHT, &[lx, ly], &[]))
        }
        4 => {
            host.take();
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_015::kit::testing::*;
    use super::*;

    #[test]
    fn leashes_toward_the_player() {
        let mut w = world(600.0, 300.0);
        w.input.expert_mode = 1;
        w.npcs[5] = NpcPeer { active: 1, npc_type: 113, position_x: 200.0, position_y: 100.0, width: 100, height: 400, direction: 1, life: 3000, life_max: 8000, velocity_x: 1.0, ..w.npcs[5] };
        let mut r = npc(115, 29, 260.0, 300.0, 30, 30);
        r.ai[0] = 0.5;
        r.who_am_i = 7;
        let (out, cmds) = run(29, r, &w, 1, |c, _| match { c.ints }[0] {
            S_WOF => (5, 0.0, false),
            S_WOF_AREA => (100, 500.0, false),
            S_DAMAGE => (120, 0.0, false),
            _ => (0, 0.0, false),
        })
        .unwrap();
        assert_eq!(kinds(&cmds), vec![(NPC_CMD_SERVICE, S_WOF), (NPC_CMD_SERVICE, S_WOF_AREA), (NPC_CMD_SERVICE, S_DAMAGE), (NPC_CMD_PRESENTATION, P_LIGHT)]);
        assert_eq!({ out.damage }, 120);
        assert!({ out.velocity_x } > 0.0);
        assert_eq!({ out.sprite_direction }, 1);
    }
}
