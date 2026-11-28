//! NPC AI style 10 (pristine NPC.cs 21671, the inline `aiStyle == 10` block): the cursed skull (34), the dragon skull
//! (289, shoots projectile 299) and type 694 (summons NPC 33).
//!
//! Phases:
//!   0  targeting, the hover/rest states and the steering natively. Type 289's bolt (SPAWN_PROJECTILE 299) -> 1;
//!      type 694 continues at 1 too.
//!   1  type 694's attack timers (`Main.rand.Next(3)` native); at the summon tick presentation 1000 (Item8 sound)
//!      -> 2.
//!   2  on a non-client SPAWN_NPC 33 (ProjectileNPC source) -> 3, else done.
//!   3  done.
//!
//! Ids:
//!   presentation 1000  `SoundEngine.PlaySound(SoundID.Item8, position)`.
//! Scratch: scratch_f[0..2] = `center4` of the 694 block (the spawn point).

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_ITEM8: i32 = npc_family_id(10, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| {
        let input = state.input;
        match state.phase {
            0 => main(state, ctx),
            1 => attack_694(state, ctx, rng),
            2 => {
                if input.net_mode != 1 {
                    let c = spawn_npc(state.scratch_f[0] as i32, state.scratch_f[1] as i32, 33, 0, 1);
                    return yield_to(state, 3, c);
                }
                finish(state)
            }
            3 => finish(state),
            _ => Err(NPC_ERR_BAD_STATE),
        }
    })
}

fn main(state: &mut NpcAiState, ctx: &NpcContext) -> Step {
    let input = state.input;
    let r = &mut state.record;
    let flag10 = r.npc_type == 694;
    let flag11 = flag10;
    let flag12 = !flag10;
    let flag13 = flag10;
    let mut num145 = 1.0f32;
    let mut num146 = 0.011f32;
    let num147 = 600;
    let num148 = num147 + 50;
    let num149 = 80;
    if flag12 || {
        let p0 = player_at(ctx, r.target)?;
        p0.active == 0 || p0.dead != 0
    } {
        target_closest(r, ctx, true)?;
    }
    let p = player_at(ctx, r.target)?;
    let (c4x, c4y) = r.center();
    let (pcx, pcy) = p.center();
    let mut num150 = pcx - c4x;
    let mut num151 = pcy - c4y;
    let mut num152 = len(num150, num151);
    let num153 = num152;
    if r.ai[3] != 3.0 {
        r.ai[1] += 1.0;
    }
    let flag14 = r.ai[2] >= 0.0 && r.ai[3] == 2.0;
    let flag15 = r.ai[2] >= 0.0 && r.ai[3] == 1.0;
    let flag16 = r.ai[1] > num147 as f32;
    let flag17 = r.ai[1] < -30.0;
    let flag18 = (flag11 && !flag14 && !flag15 && !flag16) & flag17;
    if r.ai[3] == 3.0 {
        r.sprite_direction = 1;
        r.rotation = 0.0;
        r.velocity_x = 0.0;
        r.velocity_y = 0.0;
        r.knock_back_resist = 0.0;
        if r.just_hit != 0 {
            r.ai[3] = 4.0;
            r.net_update = 1;
        }
        return finish(state);
    }
    if r.ai[3] == 4.0 {
        r.sprite_direction = 1;
        r.rotation = 0.0;
        r.velocity_x = 0.0;
        r.velocity_y = 0.0;
        r.knock_back_resist = 1.0;
        if r.ai[1] > num149 as f32 {
            r.ai[1] = 0.0;
            r.ai[3] = 0.0;
            r.net_update = 1;
        }
        return finish(state);
    }
    if flag10 {
        r.knock_back_resist = 0.2;
        r.dont_take_damage = (r.ai[3] == 4.0) as u8;
    }
    if !flag14 {
        if flag16 {
            num146 *= 8.0;
            num145 = 4.0;
            if r.ai[1] > num148 as f32 {
                r.ai[1] = 0.0;
            }
            r.net_update = 1;
        } else if flag11 && num153 < 100.0 && r.ai[1] >= 0.0 {
            if r.ai[1] != -59.0 {
                r.net_update = 1;
            }
            r.ai[1] = -60.0;
        } else if num153 < 250.0 {
            r.ai[0] += 0.9;
            if r.ai[0] > 0.0 {
                r.velocity_y += 0.019;
            } else {
                r.velocity_y -= 0.019;
            }
            if r.ai[0] < -100.0 || r.ai[0] > 100.0 {
                r.velocity_x += 0.019;
            } else {
                r.velocity_x -= 0.019;
            }
            if r.ai[0] > 200.0 {
                r.ai[0] = -200.0;
                r.net_update = 1;
            }
        }
    }
    if flag18 {
        num145 = 8.0;
        num146 = 0.25;
    } else if num153 > 350.0 {
        num145 = 5.0;
        num146 = 0.3;
    } else if num153 > 300.0 {
        num145 = 3.0;
        num146 = 0.2;
    } else if num153 > 250.0 {
        num145 = 1.5;
        num146 = 0.1;
    }
    num152 = num145 / num152;
    num150 *= num152;
    num151 *= num152;
    let num154 = num150;
    let num155 = num151;
    if flag18 {
        num150 *= -1.0;
        num151 *= -1.0;
    }
    if p.active == 0 || p.dead != 0 {
        num150 = r.direction as f32 * num145 / 2.0;
        num151 = -num145 / 2.0;
    }
    if flag14 {
        let num156 = r.ai[2];
        if num156 < 10.0 {
            r.velocity_x *= 0.5;
            r.velocity_y *= 0.5;
            if num156 >= 18.0 {
                r.velocity_x = 0.0;
                r.velocity_y = 0.0;
            }
        } else {
            num146 = 14.0;
            let (vx, vy) = if len(r.velocity_x, r.velocity_y) < 0.1 { (pcx - c4x, pcy - c4y) } else { (r.velocity_x, r.velocity_y) };
            let (nx, ny) = safe_normalize(vx, vy, 0.0, 1.0);
            r.velocity_x = nx * num146;
            r.velocity_y = ny * num146;
        }
    } else {
        if r.velocity_x < num150 {
            r.velocity_x += num146;
        } else if r.velocity_x > num150 {
            r.velocity_x -= num146;
        }
        if r.velocity_y < num151 {
            r.velocity_y += num146;
        } else if r.velocity_y > num151 {
            r.velocity_y -= num146;
        }
    }
    if !flag14 {
        if num154 > 0.0 {
            r.sprite_direction = -1;
            r.rotation = to_rotation(num154, num155);
        }
        if num154 < 0.0 {
            r.sprite_direction = 1;
            r.rotation = to_rotation(num154, num155) + std::f32::consts::PI;
        }
        if flag13 {
            r.sprite_direction *= -1;
        }
    }
    if r.npc_type == 289 {
        if r.just_hit != 0 {
            r.ai[2] = 0.0;
            r.ai[3] = 0.0;
        }
        let (c4x, c4y) = r.center();
        let mut num150 = pcx - c4x;
        let mut num151 = pcy - c4y;
        let mut num152 = len(num150, num151);
        let num157 = 500;
        let num158 = 120;
        let num159 = 40;
        let num160 = 20;
        if num152 <= num157 as f32 {
            r.ai[2] += 1.0;
            if r.ai[3] == 0.0 {
                if r.ai[2] > num158 as f32 {
                    r.ai[2] = 0.0;
                    r.ai[3] = 1.0;
                    r.net_update = 1;
                }
            } else {
                if r.ai[2] > num159 as f32 {
                    if r.ai[3] != 0.0 {
                        r.net_update = 1;
                    }
                    r.ai[3] = 0.0;
                }
                if input.net_mode != 1 && r.ai[2] == num160 as f32 {
                    let num161 = 6;
                    let num162 = 25;
                    let num163 = 299;
                    num152 = num161 as f32 / num152;
                    num150 *= num152;
                    num151 *= num152;
                    let c = proj(c4x, c4y, num150, num151, num163, num162, 0.0, input.my_player);
                    return yield_to(state, 1, c);
                }
            }
        } else {
            if r.ai[2] != 0.0 || r.ai[3] != 0.0 {
                r.net_update = 1;
            }
            r.ai[2] = 0.0;
            r.ai[3] = 0.0;
        }
    }
    go(state, 1)
}

fn attack_694(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let r = &mut state.record;
    if r.npc_type != 694 {
        return finish(state);
    }
    if r.just_hit != 0 {
        r.ai[2] = 0.0;
        r.ai[3] = 0.0;
    }
    let p = player_at(ctx, r.target)?;
    let (cx, cy) = r.center();
    let (c4x, c4y) = (cx + 0.0, cy + 10.0);
    let (pcx, pcy) = p.center();
    let num150 = pcx - c4x;
    let num151 = pcy - c4y;
    let num152 = len(num150, num151);
    let num164 = 500;
    let num165 = 100;
    let num166 = 300;
    let num167 = 120;
    let num168 = 30;
    let num169 = 60;
    let num170 = 17;
    let num171 = 300;
    let flag19 = num152 >= num165 as f32 && num152 <= num166 as f32 && r.ai[2] >= 0.0 && (r.ai[3] == 0.0 || r.ai[3] == 2.0);
    let flag20 = num152 <= num164 as f32 && r.ai[2] >= 0.0 && (r.ai[3] == 0.0 || r.ai[3] == 1.0);
    if input.net_mode == 1 {
        return finish(state);
    }
    if flag19 && (!flag20 || d_max(rng, 3)? == 0) {
        r.ai[2] += 1.0;
        if r.ai[3] == 0.0 {
            if r.ai[2] > num167 as f32 {
                r.ai[2] = 0.0;
                r.ai[3] = 2.0;
                r.net_update = 1;
            }
        } else if r.ai[3] == 2.0 && r.ai[2] > num169 as f32 {
            r.ai[2] = -num171 as f32;
            r.ai[3] = 0.0;
            r.net_update = 1;
        }
    } else if flag20 {
        r.ai[2] += 1.0;
        if r.ai[3] == 0.0 {
            if r.ai[2] > num167 as f32 {
                r.ai[2] = 0.0;
                r.ai[3] = 1.0;
                r.net_update = 1;
            }
        } else {
            if r.ai[3] != 1.0 {
                return finish(state);
            }
            if r.ai[2] > num168 as f32 {
                r.ai[2] = 0.0;
                r.ai[3] = 0.0;
                r.net_update = 1;
            }
            if r.ai[2] == num170 as f32 {
                state.scratch_f[0] = c4x;
                state.scratch_f[1] = c4y;
                return yield_to(state, 2, pres(P_ITEM8));
            }
        }
    } else {
        r.ai[2] += 1.0;
        if r.ai[2] > 0.0 {
            r.ai[2] = 0.0;
        }
        if r.ai[3] != 0.0 {
            r.net_update = 1;
        }
        r.ai[3] = 0.0;
    }
    finish(state)
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn skull_steers_toward_the_player() {
        let t = world();
        let mut r = npc(10, 34);
        r.position_x = 600.0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert!(cs.is_empty());
        assert_eq!({ out.target }, 0);
        assert_eq!({ out.ai }[1], 1.0);
        assert!({ out.velocity_x } > 0.0 && { out.velocity_y } < 0.0);
        assert_eq!({ out.sprite_direction }, -1);
    }

    #[test]
    fn dragon_skull_fires_and_694_summons() {
        let t = world();
        let mut r = npc(10, 289);
        r.target = 0;
        r.ai = [0.0, 0.0, 19.0, 1.0];
        r.position_x = 1100.0;
        r.position_y = 850.0;
        let (out, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SPAWN_PROJECTILE, 299)]);
        assert_eq!({ out.ai }[2], 20.0);
        let mut r = npc(10, 694);
        r.target = 0;
        r.ai = [0.0, 0.0, 16.0, 1.0];
        r.position_x = 1000.0;
        r.position_y = 850.0;
        let (_, cs) = run(advance, r, NpcAiInput::default(), &t, 1, ok);
        assert_eq!(cs.iter().map(|c| c.kind).collect::<Vec<_>>(), vec![NPC_CMD_PRESENTATION, NPC_CMD_SPAWN_NPC]);
        assert_eq!(({ cs[1].ints }[2], { cs[1].ints }[5]), (33, 1));
    }
}
