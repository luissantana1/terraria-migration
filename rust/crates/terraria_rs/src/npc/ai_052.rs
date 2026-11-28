//! NPC AI style 52: Plantera's hooks (pristine NPC.cs 32349).
//!
//! Phases:
//!   0  service 5200: `NPC.plantBoss`, the boss's peer row repacked, and the boss target's `ZoneJungle` -> 1.
//!   1  no boss: STRIKE_NPC (StrikeNPCNoInteraction(9999, 0, 0)) -> 2. Otherwise the body (the anchor search draws
//!      natively, the tile probes read the native grid); in getGoodWorld the thorn burst is service 5201 -> 3; done.
//!   2  `netUpdate = true`; done.
//!   3  done (the thorn burst only reads the centre it was handed; the velocity and rotation were set before it).
//!
//! Ids:
//!   service 5200  int = `NPC.plantBoss`; when it is 0..200 the host repacks its peer row and answers
//!                 bool = `Main.player[Main.npc[plantBoss].target].ZoneJungle`.
//!   service 5201  `WorldGen.SpawnPlanteraThorns(new Vector2(f0, f1))`.

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_BOSS: i32 = npc_family_id(52, 0);
pub const S_THORNS: i32 = npc_family_id(52, 1);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => wait(state, 1, svc(S_BOSS, &[], &[])),
        1 => {
            let h = answer(host)?;
            let boss = h.int_value;
            if boss < 0 {
                let c = strike_self(&state.record, 9999, 0.0, 0);
                return wait(state, 2, c);
            }
            match body(state, ctx, rng, boss, h.bool_value != 0)? {
                Some((x, y)) => wait(state, 3, svc(S_THORNS, &[], &[x, y])),
                None => finish(state),
            }
        }
        2 => {
            answer(host)?;
            state.record.net_update = 1;
            finish(state)
        }
        3 => {
            answer(host)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

/// The body after the boss check; answers the centre for the thorn burst when it fires.
fn body(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, boss: i32, zone_jungle: bool) -> Result<Option<(f32, f32)>, i32> {
    let input = state.input;
    let r = &mut state.record;
    let b = peer_at(ctx, boss)?;
    let bt = player_at(ctx, b.target);
    let underworld = input.max_tiles_y - 200;
    let mut flag59 = false;
    let flag60 = bt.dead != 0;
    if (!zone_jungle || (bt.position_y as f64) < input.world_surface * 16.0 || bt.position_y > (underworld * 16) as f32) | flag60 {
        r.local_ai[0] -= 4.0;
        flag59 = true;
    }
    if input.net_mode == 1 {
        if r.ai[0] == 0.0 {
            r.ai[0] = (r.center().0 / 16.0) as i32 as f32;
        }
        if r.ai[1] == 0.0 {
            r.ai[1] = (r.center().0 / 16.0) as i32 as f32;
        }
    }
    if input.net_mode != 1 {
        if r.ai[0] == 0.0 || r.ai[1] == 0.0 {
            r.local_ai[0] = 0.0;
        }
        r.local_ai[0] -= 1.0;
        if b.life < b.life_max / 2 {
            r.local_ai[0] -= 2.0;
        }
        if b.life < b.life_max / 4 {
            r.local_ai[0] -= 2.0;
        }
        if flag59 {
            r.local_ai[0] -= 6.0;
        }
        if !flag60 && r.local_ai[0] <= 0.0 && r.ai[0] != 0.0 {
            for n in ctx.npcs.iter().take(NPC_SLOTS) {
                if n.index != r.who_am_i && n.active != 0 && n.npc_type == r.npc_type && (n.velocity_x != 0.0 || n.velocity_y != 0.0) {
                    r.local_ai[0] = draw_range(rng, 60, 300)? as f32;
                }
            }
        }
        if r.local_ai[0] <= 0.0 {
            r.local_ai[0] = draw_range(rng, 300, 600)? as f32;
            let mut found = false;
            let mut num826 = 0;
            while !found && num826 <= 1000 {
                num826 += 1;
                let (btx, bty) = bt.center();
                let mut num827 = (btx / 16.0) as i32;
                let mut num828 = (bty / 16.0) as i32;
                if r.ai[0] == 0.0 {
                    let (bcx, bcy) = b.center();
                    num827 = ((btx + bcx) / 32.0) as i32;
                    num828 = ((bty + bcy) / 32.0) as i32;
                }
                if flag60 {
                    num827 = b.position_x as i32 / 16;
                    num828 = (b.position_y + 400.0) as i32 / 16;
                }
                let mut num829 = 20;
                num829 += (100.0 * (num826 as f32 / 1000.0)) as i32;
                let mut num830 = num827 + draw_range(rng, -num829, num829 + 1)?;
                let mut num831 = num828 + draw_range(rng, -num829, num829 + 1)?;
                if b.life < b.life_max / 2 && draw_max(rng, 6)? == 0 {
                    target_closest(r, ctx, true)?;
                    let (tx, ty) = player_at(ctx, r.target).center();
                    let num832 = (tx / 16.0) as i32;
                    let num833 = (ty / 16.0) as i32;
                    if crate::tile_grid::projectile_tile_presence_wall(num832, num833)?.1 > 0 {
                        num830 = num832;
                        num831 = num833;
                    }
                }
                if in_world(&input, num830, num831, 0)
                    && (solid_tile(num830, num831)? || (crate::tile_grid::projectile_tile_presence_wall(num830, num831)?.1 > 0 && (num826 > 500 || b.life < b.life_max / 2)))
                {
                    found = true;
                    r.ai[0] = num830 as f32;
                    r.ai[1] = num831 as f32;
                    r.net_update = 1;
                }
            }
        }
    }
    if !(r.ai[0] > 0.0) || !(r.ai[1] > 0.0) {
        return Ok(None);
    }
    let mut num834 = 6.0f32;
    if b.life < b.life_max / 2 {
        num834 = 8.0;
    }
    if b.life < b.life_max / 4 {
        num834 = 10.0;
    }
    if input.expert_mode != 0 {
        num834 += 1.0;
    }
    if input.expert_mode != 0 && b.life < b.life_max / 2 {
        num834 += 1.0;
    }
    if flag59 {
        num834 *= 2.0;
    }
    if flag60 {
        num834 *= 2.0;
    }
    let (vx, vy) = r.center();
    let num835 = r.ai[0] * 16.0 - 8.0 - vx;
    let num836 = r.ai[1] * 16.0 - 8.0 - vy;
    let mut num837 = len(num835, num836);
    let mut thorns = None;
    if num837 < 12.0 + num834 {
        if input.net_mode != 1 && input.get_good_world != 0 && r.local_ai[3] == 1.0 {
            r.local_ai[3] = 0.0;
            thorns = Some(r.center());
        }
        r.velocity_x = num835;
        r.velocity_y = num836;
    } else {
        if input.net_mode != 1 && input.get_good_world != 0 {
            r.local_ai[3] = 1.0;
        }
        num837 = num834 / num837;
        r.velocity_x = num835 * num837;
        r.velocity_y = num836 * num837;
    }
    let (vx, vy) = r.center();
    let (bx, by) = b.center();
    r.rotation = ((by - vy) as f64).atan2((bx - vx) as f64) as f32 - 1.57;
    Ok(thorns)
}

#[cfg(test)]
mod tests {
    use super::super::ai_016::kit::testing::*;
    use super::*;

    #[test]
    fn hooks_search_an_anchor_and_move() {
        with_grid(|| {
            let (ps, mut ns) = world();
            ns[2] = NpcPeer { active: 1, npc_type: 262, position_x: 500.0, position_y: 400.0, width: 80, height: 80, life: 100, life_max: 100, target: 0, ..ns[2] };
            let mut input = input();
            input.world_surface = 10.0;
            // An empty grid: no solid tile or wall, the 1001-try search gives up.
            let (r, cs) = run(advance, npc(52, 263), input, &ps, &ns, 4, |_, _| NpcHostResult { int_value: 2, bool_value: 1, ..NpcHostResult::default() }).unwrap();
            assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_BOSS)]);
            assert!({ r.local_ai }[0] >= 300.0);
            let mut n = npc(52, 263);
            n.ai = [30.0, 30.0, 0.0, 0.0];
            n.local_ai[0] = 50.0;
            let (r, _) = run(advance, n, input, &ps, &ns, 4, |_, _| NpcHostResult { int_value: 2, bool_value: 1, ..NpcHostResult::default() }).unwrap();
            // Below the underworld line of a 64-tile world: flag59 doubles the speed (6 * 2 toward (472, 472)).
            assert!(({ r.velocity_x } - 8.485).abs() < 0.01, "{}", { r.velocity_x });
        });
    }
}
