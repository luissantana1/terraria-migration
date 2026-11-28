//! NPC AI style 39 (pristine NPC.cs 29356, the inline `aiStyle == 39` block): the tortoises (153, 154), type 417
//! (rolls) and 496/497 (slower variants): walk, then spin into a dash.
//!
//! Phases:
//!   0  retarget, the step-up probe (native tiles), justHit; type 154 `Next(10)` dust (presentation 3900) -> 1.
//!   1  the state switch. ai[0] 3: type 154 `Next(3) < 2` dust (presentation 3900) -> 3; ai[0] 6: `Next(3) < 2`
//!      dust (presentation 3901) -> 6; the other states natively -> 9.
//!   3  the spin dash natively -> 9.
//!   6  the 417 roll: ai[3] > 0 blast/dust (presentation 3902) -> 7, else 7.
//!   7  the rest of the roll natively -> 9.
//!   9  deferred difficulty scaling: service 3900 (knockBackResist) -> 10.
//!   10 service 3901 (damage) -> 11.
//!   11 done.
//! The two services only set a field nothing later in the tick reads and draw nothing, so they run at the end.
//!
//! Ids:
//!   presentation 3900  dust 67 (tortoise 154), with the netOffset shift.
//!   presentation 3901  the 417 trail dust 6 around Center, with the netOffset shift.
//!   presentation 3902  the 417 roll effects: on ai[3] == 1 the dust/gore blast, then five dust 31 (draws in C#).
//!   service 3900       `knockBackResist = GetKnockbackMultiplier_ScaledByDifficulty(f0)`.
//!   service 3901       `damage = GetAttackDamage_LerpBetweenFinalValues(f0, f1)`.
//! Scratch: extra[0] knockback pending (scratch_f[0] factor), extra[1] damage pending (scratch_f[1..3]),
//!          extra[2] the 417 effect block ran.

use super::ai_008::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_DUST_154: i32 = npc_family_id(39, 0);
pub const P_DUST_417: i32 = npc_family_id(39, 1);
pub const P_ROLL_FX: i32 = npc_family_id(39, 2);
pub const S_KNOCKBACK: i32 = npc_family_id(39, 0);
pub const S_DAMAGE: i32 = npc_family_id(39, 1);

fn is_small(ty: i32) -> bool {
    (496..=497).contains(&ty)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, |state, _host| {
        let input = state.input;
        match state.phase {
            0 => {
                state.extra[0] = 0;
                state.extra[1] = 0;
                state.extra[2] = 0;
                let r = &mut state.record;
                let retarget = r.target < 0 || player_at(ctx, r.target)?.dead != 0 || r.direction == 0;
                if retarget {
                    target_closest(r, ctx, true)?;
                }
                step_up(r)?;
                if r.just_hit != 0 && r.npc_type != 417 {
                    r.ai[0] = 0.0;
                    r.ai[1] = 0.0;
                    target_closest(r, ctx, true)?;
                }
                if r.npc_type == 154 && d_max(rng, 10)? == 0 {
                    return yield_to(state, 1, pres(P_DUST_154));
                }
                go(state, 1)
            }
            1 => {
                let a0 = state.record.ai[0];
                if a0 == 0.0 {
                    walk(state, ctx)?;
                    go(state, 9)
                } else if a0 == 1.0 {
                    let r = &mut state.record;
                    r.velocity_x *= 0.5;
                    if is_small(r.npc_type) {
                        r.ai[1] += 0.5;
                    } else {
                        r.ai[1] += 1.0;
                    }
                    if r.ai[1] >= 30.0 {
                        r.net_update = 1;
                        target_closest(r, ctx, true)?;
                        r.ai[1] = 0.0;
                        r.ai[2] = 0.0;
                        r.ai[0] = 3.0;
                        if r.npc_type == 417 {
                            r.position_y += r.height as f32;
                            r.height = 32;
                            r.position_y -= r.height as f32;
                            r.ai[0] = 6.0;
                            r.ai[2] = d_range(rng, 2, 5)? as f32;
                        }
                    }
                    go(state, 9)
                } else if a0 == 3.0 {
                    if state.record.npc_type == 154 && d_max(rng, 3)? < 2 {
                        return yield_to(state, 3, pres(P_DUST_154));
                    }
                    go(state, 3)
                } else if a0 == 4.0 {
                    let r = &mut state.record;
                    if r.wet != 0 && r.direction_y < 0 {
                        r.velocity_y -= 0.3;
                    }
                    r.velocity_x *= 0.96;
                    if r.ai[2] > 0.0 {
                        r.ai[2] -= 0.01;
                        r.rotation += r.ai[2] * r.direction as f32;
                    } else if r.velocity_y >= 0.0 {
                        r.rotation = 0.0;
                    }
                    if r.ai[2] <= 0.0 && (r.velocity_y == 0.0 || r.wet != 0) {
                        r.net_update = 1;
                        r.rotation = 0.0;
                        r.ai[2] = 0.0;
                        r.ai[1] = 0.0;
                        r.ai[0] = 5.0;
                    }
                    go(state, 9)
                } else if a0 == 6.0 {
                    let r = &state.record;
                    state.extra[1] = 1;
                    state.scratch_f[1] = r.def_damage as f32 * 1.8;
                    state.scratch_f[2] = r.def_damage as f32 * 1.4;
                    let r = &mut state.record;
                    r.defense = r.def_defense * 2;
                    r.knock_back_resist = 0.0;
                    if d_max(rng, 3)? < 2 {
                        return yield_to(state, 6, pres(P_DUST_417));
                    }
                    go(state, 6)
                } else if a0 == 5.0 {
                    let r = &mut state.record;
                    if r.npc_type == 417 {
                        r.position_y += r.height as f32;
                        r.height = 52;
                        r.position_y -= r.height as f32;
                    }
                    r.rotation = 0.0;
                    r.velocity_x = 0.0;
                    if is_small(r.npc_type) {
                        r.ai[1] += 0.5;
                    } else {
                        r.ai[1] += 1.0;
                    }
                    if r.ai[1] >= 30.0 {
                        target_closest(r, ctx, true)?;
                        r.net_update = 1;
                        r.ai[1] = 0.0;
                        r.ai[0] = 0.0;
                    }
                    if r.wet != 0 {
                        r.ai[0] = 3.0;
                        r.ai[1] = 0.0;
                    }
                    go(state, 9)
                } else {
                    go(state, 9)
                }
            }
            3 => {
                spin(state, ctx)?;
                go(state, 9)
            }
            6 => {
                let r = &mut state.record;
                r.ai[1] += 1.0;
                if r.ai[3] > 0.0 {
                    state.extra[2] = 1;
                    return yield_to(state, 7, pres(P_ROLL_FX));
                }
                go(state, 7)
            }
            7 => {
                roll(state, ctx)?;
                go(state, 9)
            }
            9 => {
                if state.extra[0] != 0 {
                    let f = state.scratch_f[0];
                    return yield_to(state, 10, svc(S_KNOCKBACK).f(0, f));
                }
                go(state, 10)
            }
            10 => {
                if state.extra[1] != 0 {
                    let (a, b) = (state.scratch_f[1], state.scratch_f[2]);
                    return yield_to(state, 11, svc(S_DAMAGE).f(0, a).f(1, b));
                }
                go(state, 11)
            }
            11 => {
                let _ = input;
                finish(state)
            }
            _ => Err(NPC_ERR_BAD_STATE),
        }
    })
}

fn solid(t: &crate::tile_grid::GolfCell) -> bool {
    t.solid
}

/// The step-up probe at the top of the block.
fn step_up(r: &mut NpcRecord) -> Result<(), i32> {
    let flag45 = true;
    let mut num598 = 0;
    if r.velocity_x < 0.0 {
        num598 = -1;
    }
    if r.velocity_x > 0.0 {
        num598 = 1;
    }
    let v65x = r.position_x + r.velocity_x;
    let v65y = r.position_y;
    let num599 = ((v65x + (r.width / 2) as f32 + ((r.width / 2 + 1) * num598) as f32) / 16.0) as i32;
    let num600 = ((v65y + r.height as f32 - 1.0) / 16.0) as i32;
    if ((num599 * 16) as f32) < v65x + r.width as f32 && ((num599 * 16 + 16) as f32) > v65x {
        let t1 = tile(num599, num600 - 4)?;
        let t2 = tile(num599 - num598, num600 - 3)?;
        let t3 = tile(num599, num600 - 3)?;
        let t4 = tile(num599, num600 - 2)?;
        let t5 = tile(num599, num600 - 1)?;
        let t6 = tile(num599, num600)?;
        let top_slope = |t: &crate::tile_grid::GolfCell| t.slope == 1 || t.slope == 2;
        let open = |t: &crate::tile_grid::GolfCell| !t.nactive || !solid(t) || t.solid_top;
        let cond_a = (t6.nactive
            && !top_slope(&t6)
            && !top_slope(&t5)
            && ((solid(&t6) && !t6.solid_top) || (flag45 && t6.solid_top && (!solid(&t5) || !t5.nactive) && t6.tile_type != 16 && t6.tile_type != 18 && t6.tile_type != 134)))
            || (t5.half && t5.nactive);
        let cond_b = !t5.nactive || !solid(&t5) || t5.solid_top || (t5.half && open(&t1));
        if cond_a && cond_b && open(&t4) && open(&t3) && open(&t2) {
            let mut num601 = (num600 * 16) as f32;
            if t6.half {
                num601 += 8.0;
            }
            if t5.half {
                num601 -= 8.0;
            }
            if num601 < v65y + r.height as f32 {
                let num602 = v65y + r.height as f32 - num601;
                if (num602 as f64) <= 16.1 {
                    r.gfx_off_y += r.position_y + r.height as f32 - num601;
                    r.position_y = num601 - r.height as f32;
                    r.step_speed = if num602 < 9.0 { 0.75 } else { 1.5 };
                }
            }
        }
    }
    Ok(())
}

fn walk(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let r = &mut state.record;
    if r.velocity_x < 0.0 {
        r.direction = -1;
    } else if r.velocity_x > 0.0 {
        r.direction = 1;
    }
    r.sprite_direction = r.direction;
    let p = player_at(ctx, r.target)?;
    let vx = r.position_x + r.width as f32 * 0.5;
    let vy = r.position_y + r.height as f32 * 0.5;
    let num604 = p.position_x + p.width as f32 * 0.5 - vx;
    let num605 = p.position_y - vy;
    let num606 = len(num604, num605);
    let flag46 = can_hit_player(r, &p)?;
    let ty = r.npc_type;
    if is_small(ty) {
        if (num606 > 200.0) & flag46 {
            r.ai[1] += 2.0;
        }
        if num606 > 600.0 && (flag46 || r.position_y + r.height as f32 > p.position_y - 200.0) {
            r.ai[1] += 4.0;
        }
    } else {
        if (num606 > 200.0) & flag46 {
            r.ai[1] += 4.0;
        }
        if num606 > 600.0 && (flag46 || r.position_y + r.height as f32 > p.position_y - 200.0) {
            r.ai[1] += 10.0;
        }
        if r.wet != 0 {
            r.ai[1] = 1000.0;
        }
    }
    r.defense = r.def_defense;
    r.damage = r.def_damage;
    state.extra[0] = 1;
    state.scratch_f[0] = if is_small(ty) { 0.75 } else { 0.3 };
    r.ai[1] += 1.0;
    if r.ai[1] >= 400.0 {
        r.ai[1] = 0.0;
        r.ai[0] = 1.0;
    }
    if r.just_hit == 0 && r.velocity_x != r.old_velocity_x {
        r.direction *= -1;
    }
    if r.velocity_y == 0.0 && p.position_y < r.position_y + r.height as f32 {
        let (num607, num608) = if r.direction > 0 {
            let a = ((r.position_x as f64 + r.width as f64 * 0.5) / 16.0) as i32;
            (a, a + 3)
        } else {
            let b = ((r.position_x as f64 + r.width as f64 * 0.5) / 16.0) as i32;
            (b - 3, b)
        };
        let num609 = ((r.position_y + r.height as f32 + 2.0) / 16.0) as i32 - 1;
        let num610 = num609 + 4;
        let mut flag47 = false;
        for x in num607..=num608 {
            for y in num609..=num610 {
                if let Some(t) = crate::tile_grid::projectile_golf_cell(x, y)? {
                    if t.nactive && t.solid {
                        flag47 = true;
                    }
                }
            }
        }
        if !flag47 {
            r.direction *= -1;
            r.velocity_x = 0.1 * r.direction as f32;
        }
    }
    let speed_toward = |r: &mut NpcRecord, num: f32| {
        if r.velocity_x < -num || r.velocity_x > num {
            if r.velocity_y == 0.0 {
                r.velocity_x *= 0.8;
                r.velocity_y *= 0.8;
            }
        } else if r.velocity_x < num && r.direction == 1 {
            r.velocity_x += 0.07;
            if r.velocity_x > num {
                r.velocity_x = num;
            }
        } else if r.velocity_x > -num && r.direction == -1 {
            r.velocity_x -= 0.07;
            if r.velocity_x < -num {
                r.velocity_x = -num;
            }
        }
    };
    if is_small(ty) {
        speed_toward(r, 0.5);
        return Ok(());
    }
    if num606 < 400.0 {
        speed_toward(r, 1.0);
    } else {
        speed_toward(r, 1.5);
    }
    Ok(())
}

fn spin(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let r = &mut state.record;
    let num616 = if is_small(r.npc_type) { 1.5f32 } else { 2.0 };
    state.extra[1] = 1;
    state.scratch_f[1] = r.def_damage as f32 * num616;
    state.scratch_f[2] = r.def_damage as f32 * num616 * 0.9;
    r.defense = r.def_defense * 2;
    r.ai[1] += 1.0;
    if r.ai[1] == 1.0 {
        r.net_update = 1;
        target_closest(r, ctx, true)?;
        r.ai[2] += 0.3;
        r.rotation += r.ai[2] * r.direction as f32;
        r.ai[1] += 1.0;
        let p = player_at(ctx, r.target)?;
        let flag48 = can_hit_player(r, &p)?;
        let mut num617 = 10.0f32;
        if !flag48 {
            num617 = 6.0;
        }
        if is_small(r.npc_type) {
            num617 *= 0.75;
        }
        let vx = r.position_x + r.width as f32 * 0.5;
        let vy = r.position_y + r.height as f32 * 0.5;
        let mut num618 = p.position_x + p.width as f32 * 0.5 - vx;
        let mut num619 = num618.abs() * 0.2;
        if r.direction_y > 0 {
            num619 = 0.0;
        }
        let mut num620 = p.position_y - vy - num619;
        let mut num621 = len(num618, num620);
        r.net_update = 1;
        num621 = num617 / num621;
        num618 *= num621;
        num620 *= num621;
        if !flag48 {
            num620 = -10.0;
        }
        r.velocity_x = num618;
        r.velocity_y = num620;
        r.ai[3] = r.velocity_x;
    } else {
        let p = player_at(ctx, r.target)?;
        if r.position_x + r.width as f32 > p.position_x && r.position_x < p.position_x + p.width as f32 && r.position_y < p.position_y + p.height as f32 {
            r.velocity_x *= 0.8;
            r.ai[3] = 0.0;
            if r.velocity_y < 0.0 {
                r.velocity_y += 0.2;
            }
        }
        if r.ai[3] != 0.0 {
            r.velocity_x = r.ai[3];
            r.velocity_y -= 0.22;
        }
        if r.ai[1] >= 90.0 {
            r.no_gravity = 0;
            r.ai[1] = 0.0;
            r.ai[0] = 4.0;
        }
    }
    if r.wet != 0 && r.direction_y < 0 {
        r.velocity_y -= 0.3;
    }
    r.rotation += r.ai[2] * r.direction as f32;
    Ok(())
}

fn roll(state: &mut NpcAiState, ctx: &NpcContext) -> Result<(), i32> {
    let ran = state.extra[2] != 0;
    let r = &mut state.record;
    if ran {
        r.ai[3] += 1.0;
        if r.ai[3] >= 10.0 {
            r.ai[3] = 0.0;
        }
    }
    if r.ai[1] == 1.0 {
        r.net_update = 1;
        target_closest(r, ctx, true)?;
        let p = player_at(ctx, r.target)?;
        let flag49 = can_hit_player(r, &p)?;
        let mut num629 = 16.0f32;
        if !flag49 {
            num629 = 10.0;
        }
        let vx = r.position_x + r.width as f32 * 0.5;
        let vy = r.position_y + r.height as f32 * 0.5;
        let mut num630 = p.position_x + p.width as f32 * 0.5 - vx;
        let mut num631 = num630.abs() * 0.2;
        if r.direction_y > 0 {
            num631 = 0.0;
        }
        let mut num632 = p.position_y - vy - num631;
        let mut num633 = len(num630, num632);
        r.net_update = 1;
        num633 = num629 / num633;
        num630 *= num633;
        num632 *= num633;
        if !flag49 {
            num632 = -12.0;
        }
        r.velocity_x = num630;
        r.velocity_y = num632;
    } else {
        let p = player_at(ctx, r.target)?;
        if r.position_x + r.width as f32 > p.position_x && r.position_x < p.position_x + p.width as f32 && r.position_y < p.position_y + p.height as f32 {
            r.velocity_x *= 0.9;
            if r.velocity_y < 0.0 {
                r.velocity_y += 0.2;
            }
        }
        if r.ai[2] == 0.0 || r.ai[1] >= 1200.0 {
            r.ai[1] = 0.0;
            r.ai[0] = 5.0;
        }
    }
    if r.wet != 0 && r.direction_y < 0 {
        r.velocity_y -= 0.3;
    }
    let lim = std::f32::consts::PI / 10.0;
    r.rotation += (r.velocity_x / 10.0 * r.direction as f32).clamp(-lim, lim);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_008::kit::test::*;
    use super::*;

    #[test]
    fn tortoise_walks_then_spins_at_the_player() {
        let t = world();
        let mut r = npc(39, 153);
        r.target = 0;
        r.ai[1] = 398.0;
        let (out, cs) = with_grid(|| run(advance, r, grid_input(), &t, 1, ok));
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_KNOCKBACK)]);
        assert_eq!({ cs[0].floats }[0], 0.3);
        assert_eq!(({ out.ai }[0], { out.ai }[1]), (1.0, 0.0));
        let mut r = out;
        r.ai = [3.0, 0.0, 0.0, 0.0];
        let (out, cs) = with_grid(|| run(advance, r, grid_input(), &t, 1, ok));
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_DAMAGE)]);
        assert_eq!({ out.ai }[1], 2.0);
        assert!(({ out.ai }[2] - 0.3).abs() < 1e-6);
        assert!(len(out.velocity_x, out.velocity_y) > 9.9, "launched at 10");
        assert_eq!({ out.ai }[3], { out.velocity_x });
    }

    #[test]
    fn roller_effects_and_step_up_on_open_ground() {
        let t = world();
        let mut r = npc(39, 417);
        r.target = 0;
        r.ai = [6.0, 5.0, 3.0, 1.0];
        let (out, cs) = with_grid(|| run(advance, r, grid_input(), &t, 2, ok));
        let got = ids(&cs);
        assert!(got.contains(&(NPC_CMD_PRESENTATION, P_ROLL_FX)));
        assert_eq!(*got.last().unwrap(), (NPC_CMD_SERVICE, S_DAMAGE));
        assert_eq!({ out.ai }[3], 2.0);
        assert_eq!({ out.ai }[1], 6.0);
    }
}
