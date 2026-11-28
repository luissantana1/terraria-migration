//! NPC AI style 87: the biome mimics (pristine NPC.cs 37877).
//!
//! Phases:
//!   0  service 8700 (knockback scaling and `Main.tenthAnniversaryWorld`) -> 1.
//!   1  the state machine on the record. The two host-only effects end the call: state 3 in expert mode reflects
//!      projectiles (service 8701) -> 2, state 8 fires the stuff cannon burst (service 8702) -> 3.
//!   2  `reflectsProjectiles = true`; done.
//!   3  done.
//!
//! Ids:
//!   service 8700  float = `GetKnockbackMultiplier_ScaledByDifficulty(0.2f)`, bool = `Main.tenthAnniversaryWorld`.
//!   service 8701  `ReflectProjectiles(Hitbox)`.
//!   service 8702  `AI_87_BigMimic_FireStuffCannonBurst()`.

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_INFO: i32 = npc_family_id(87, 0);
pub const S_REFLECT: i32 = npc_family_id(87, 1);
pub const S_CANNON: i32 = npc_family_id(87, 2);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => wait(state, 1, svc(S_INFO, &[], &[])),
        1 => {
            let h = answer(host)?;
            match body(state, ctx, rng, h.float_value, h.bool_value != 0)? {
                Some(2) => wait(state, 2, svc(S_REFLECT, &[], &[])),
                Some(_) => wait(state, 3, svc(S_CANNON, &[], &[])),
                None => finish(state),
            }
        }
        2 => {
            answer(host)?;
            state.record.reflects_projectiles = 1;
            finish(state)
        }
        3 => {
            answer(host)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn to_player(r: &NpcRecord, p: &NpcPlayer) -> (f32, f32) {
    let (px, py) = p.center();
    let (cx, cy) = r.center();
    (px - cx, py - cy)
}

fn reset(r: &mut NpcRecord, state: f32) {
    r.ai = [state, 0.0, 0.0, 0.0];
    r.net_update = 1;
}

/// The body; answers Some(2) for the reflect service, Some(3) for the cannon burst.
fn body(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, knockback: f32, tenth: bool) -> Result<Option<u16>, i32> {
    let input = state.input;
    let server = input.net_mode != 1;
    let r = &mut state.record;
    r.knock_back_resist = knockback;
    r.dont_take_damage = 0;
    r.no_tile_collide = 0;
    r.no_gravity = 0;
    r.reflects_projectiles = 0;
    if r.ai[0] != 7.0 && player_at(ctx, r.target).dead != 0 {
        target_closest(r, ctx, true)?;
        if player_at(ctx, r.target).dead != 0 {
            reset(r, 7.0);
        }
    }
    let a0 = r.ai[0];
    if a0 == 0.0 {
        target_closest(r, ctx, true)?;
        let (dx, dy) = to_player(r, &player_at(ctx, r.target));
        if server && (r.velocity_x != 0.0 || r.velocity_y > 100.0 || r.just_hit != 0 || len(dx, dy) < 80.0) {
            r.ai[0] = 1.0;
            r.ai[1] = 0.0;
            r.net_update = 1;
        }
    } else if a0 == 1.0 {
        r.ai[1] += 1.0;
        if server && r.ai[1] > 36.0 {
            r.ai[0] = 2.0;
            r.ai[1] = 0.0;
            r.net_update = 1;
        }
    } else if a0 == 2.0 {
        let (dx, dy) = to_player(r, &player_at(ctx, r.target));
        if server && len(dx, dy) > 600.0 {
            reset(r, 5.0);
        }
        if r.velocity_y == 0.0 {
            target_closest(r, ctx, true)?;
            r.velocity_x *= 0.85;
            r.ai[1] += 1.0;
            let num1299 = 15.0 + 30.0 * (r.life as f32 / r.life_max as f32);
            let mut num1300 = 3.0 + 4.0 * (1.0 - r.life as f32 / r.life_max as f32);
            let mut num1301 = 4.0f32;
            let p = player_at(ctx, r.target);
            let (cx, cy) = r.center();
            let (px, py) = p.center();
            if !can_hit(cx, cy, 1, 1, px, py, 1, 1)? {
                num1301 += 2.0;
            }
            if server && r.ai[1] > num1299 {
                r.ai[3] += 1.0;
                if r.ai[3] >= 3.0 {
                    r.ai[3] = 0.0;
                    num1301 *= 2.0;
                    num1300 /= 2.0;
                }
                r.ai[1] = 0.0;
                r.velocity_y -= num1301;
                r.velocity_x = num1300 * r.direction as f32;
                r.net_update = 1;
            }
        } else {
            r.knock_back_resist = 0.0;
            r.velocity_x *= 0.99;
            if r.direction < 0 && r.velocity_x > -1.0 {
                r.velocity_x = -1.0;
            }
            if r.direction > 0 && r.velocity_x < 1.0 {
                r.velocity_x = 1.0;
            }
        }
        r.ai[2] += 1.0;
        if (r.ai[2] as f64) > 210.0 && r.velocity_y == 0.0 && server {
            match draw_max(rng, 3)? {
                0 => r.ai[0] = 3.0,
                1 => {
                    r.ai[0] = 4.0;
                    r.no_tile_collide = 1;
                    r.velocity_y = -8.0;
                }
                2 => r.ai[0] = 6.0,
                _ => r.ai[0] = 2.0,
            }
            if tenth && r.npc_type == 476 && r.ai[0] == 3.0 && draw_max(rng, 2)? == 0 {
                r.ai[0] = 8.0;
            }
            r.ai[1] = 0.0;
            r.ai[2] = 0.0;
            r.ai[3] = 0.0;
            r.net_update = 1;
        }
    } else if a0 == 3.0 {
        r.velocity_x *= 0.85;
        r.dont_take_damage = 1;
        r.ai[1] += 1.0;
        if server && r.ai[1] >= 180.0 {
            r.ai[0] = 2.0;
            r.ai[1] = 0.0;
            r.net_update = 1;
        }
        if input.expert_mode != 0 {
            return Ok(Some(2));
        }
    } else if a0 == 4.0 {
        r.no_tile_collide = 1;
        r.no_gravity = 1;
        r.knock_back_resist = 0.0;
        r.direction = if r.velocity_x < 0.0 { -1 } else { 1 };
        r.sprite_direction = r.direction;
        target_closest(r, ctx, true)?;
        let p = player_at(ctx, r.target);
        let (px, py) = p.center();
        let (cx, cy) = r.center();
        let mut v = (px - cx, py - 350.0 - cy);
        if r.ai[2] == 1.0 {
            r.ai[1] += 1.0;
            v = normalize(px - cx, py - cy);
            v = (v.0 * 8.0, v.1 * 8.0);
            r.velocity_x = fna_div(r.velocity_x * 4.0 + v.0, 5.0);
            r.velocity_y = fna_div(r.velocity_y * 4.0 + v.1, 5.0);
            if server && r.ai[1] > 6.0 {
                r.ai[1] = 0.0;
                r.ai[0] = 4.1;
                r.ai[2] = 0.0;
                r.velocity_x = v.0;
                r.velocity_y = v.1;
                r.net_update = 1;
            }
        } else if (cx - px).abs() < 40.0 && cy < py - 300.0 {
            if server {
                r.ai[1] = 0.0;
                r.ai[2] = 1.0;
                r.net_update = 1;
            }
        } else {
            v = normalize(v.0, v.1);
            v = (v.0 * 12.0, v.1 * 12.0);
            r.velocity_x = fna_div(r.velocity_x * 5.0 + v.0, 6.0);
            r.velocity_y = fna_div(r.velocity_y * 5.0 + v.1, 6.0);
        }
    } else if a0 == 4.1 {
        r.knock_back_resist = 0.0;
        let p = player_at(ctx, r.target);
        if r.ai[2] == 0.0 {
            let (cx, cy) = r.center();
            let (px, py) = p.center();
            if can_hit(cx, cy, 1, 1, px, py, 1, 1)? && !solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
                r.ai[2] = 1.0;
            }
        }
        if r.position_y + r.height as f32 >= p.position_y || r.velocity_y <= 0.0 {
            r.ai[1] += 1.0;
            if server && r.ai[1] > 10.0 {
                reset(r, 2.0);
                if solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
                    r.ai[0] = 5.0;
                }
            }
        } else if r.ai[2] == 0.0 {
            r.no_tile_collide = 1;
            r.no_gravity = 1;
            r.knock_back_resist = 0.0;
        }
        r.velocity_y += 0.2;
        if r.velocity_y > 16.0 {
            r.velocity_y = 16.0;
        }
    } else if a0 == 5.0 {
        r.direction = if r.velocity_x > 0.0 { 1 } else { -1 };
        r.sprite_direction = r.direction;
        r.no_tile_collide = 1;
        r.no_gravity = 1;
        r.knock_back_resist = 0.0;
        let (mut dx, mut dy) = to_player(r, &player_at(ctx, r.target));
        dy -= 4.0;
        if server && len(dx, dy) < 200.0 && !solid_collision(r.position_x, r.position_y, r.width, r.height, false, &input)? {
            reset(r, 2.0);
        }
        if len(dx, dy) > 10.0 {
            let n = normalize(dx, dy);
            dx = n.0 * 10.0;
            dy = n.1 * 10.0;
        }
        r.velocity_x = fna_div(r.velocity_x * 4.0 + dx, 5.0);
        r.velocity_y = fna_div(r.velocity_y * 4.0 + dy, 5.0);
    } else if a0 == 6.0 {
        r.knock_back_resist = 0.0;
        if r.velocity_y == 0.0 {
            target_closest(r, ctx, true)?;
            r.velocity_x *= 0.8;
            r.ai[1] += 1.0;
            if r.ai[1] > 5.0 {
                r.ai[1] = 0.0;
                r.velocity_y -= 4.0;
                let p = player_at(ctx, r.target);
                let feet = p.position_y + p.height as f32;
                let cy = r.center().1;
                for (off, add) in [(0.0f32, 1.25f32), (40.0, 1.5), (80.0, 1.75), (120.0, 2.0), (160.0, 2.25), (200.0, 2.5)] {
                    let lim = if off == 0.0 { cy } else { cy - off };
                    if feet < lim {
                        r.velocity_y -= add;
                    }
                }
                let (cx, cy) = r.center();
                let (px, py) = p.center();
                if !can_hit(cx, cy, 1, 1, px, py, 1, 1)? {
                    r.velocity_y -= 2.0;
                }
                r.velocity_x = (12 * r.direction) as f32;
                r.ai[2] += 1.0;
                r.net_update = 1;
            }
        } else {
            r.velocity_x *= 0.98;
            if r.direction < 0 && r.velocity_x > -8.0 {
                r.velocity_x = -8.0;
            }
            if r.direction > 0 && r.velocity_x < 8.0 {
                r.velocity_x = 8.0;
            }
        }
        if server && r.ai[2] >= 3.0 && r.velocity_y == 0.0 {
            reset(r, 2.0);
        }
    } else if a0 == 7.0 {
        r.damage = 0;
        r.life = r.life_max;
        r.defense = 9999;
        r.no_tile_collide = 1;
        r.alpha += 7;
        if r.alpha > 255 {
            r.alpha = 255;
        }
        r.velocity_x *= 0.98;
    } else if a0 == 8.0 {
        r.velocity_x *= 0.85;
        r.ai[1] += 1.0;
        if server {
            if !tenth || r.ai[1] >= 180.0 {
                r.ai[0] = 2.0;
                r.ai[1] = 0.0;
                r.net_update = 1;
            } else if r.ai[1] % 20.0 == 0.0 {
                return Ok(Some(3));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::super::ai_016::kit::testing::*;
    use super::*;

    fn info(c: &NpcCommand, _: &mut NpcRecord) -> NpcHostResult {
        NpcHostResult { float_value: if c.ints[0] == S_INFO { 0.2 } else { 0.0 }, ..NpcHostResult::default() }
    }

    #[test]
    fn mimic_wakes_and_hops() {
        with_grid(|| {
            let (ps, ns) = world();
            let mut n = npc(87, 473);
            n.just_hit = 1;
            let (r, cs) = run(advance, n, input(), &ps, &ns, 1, info).unwrap();
            assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_INFO)]);
            assert_eq!(({ r.ai }[0], { r.knock_back_resist }), (1.0, 0.2));
            let mut n = npc(87, 473);
            n.ai = [2.0, 60.0, 0.0, 0.0];
            let (r, _) = run(advance, n, input(), &ps, &ns, 1, info).unwrap();
            assert!({ r.velocity_y } < 0.0 && { r.velocity_x } > 0.0, "jumps at the player");
        });
    }

    #[test]
    fn expert_spin_reflects() {
        with_grid(|| {
            let (ps, ns) = world();
            let mut n = npc(87, 473);
            n.ai = [3.0, 0.0, 0.0, 0.0];
            let input = NpcAiInput { expert_mode: 1, ..input() };
            let (r, cs) = run(advance, n, input, &ps, &ns, 1, info).unwrap();
            assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_INFO), (NPC_CMD_SERVICE, S_REFLECT)]);
            assert_eq!(({ r.reflects_projectiles }, { r.dont_take_damage }), (1, 1));
        });
    }
}
