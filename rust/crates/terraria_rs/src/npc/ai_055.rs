//! NPC AI style 55: the Creeper orbiting the Brain of Cthulhu (pristine NPC.cs 32939).
//!
//! Phases:
//!   0  service 5500: `NPC.crimsonBoss`, with the boss's peer row repacked -> 1.
//!   1  the whole body on the record and the context tables; done.
//!
//! Ids: service 5500  int = `NPC.crimsonBoss`; when it is 0..200 the host repacks that NPC's peer row first.

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_BOSS: i32 = npc_family_id(55, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => wait(state, 1, svc(S_BOSS, &[], &[])),
        1 => {
            let boss = answer(host)?.int_value;
            body(state, ctx, rng, boss)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn body(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, boss: i32) -> Result<(), i32> {
    let input = state.input;
    let r = &mut state.record;
    if boss < 0 {
        r.active = 0;
        r.net_update = 1;
        return Ok(());
    }
    let b = peer_at(ctx, boss)?;
    if r.ai[0] == 0.0 {
        r.ai[1] = 0.0;
        let (vx, vy) = r.center();
        let (bx, by) = b.center();
        let mut num880 = bx - vx;
        let mut num881 = by - vy;
        let mut num882 = len(num880, num881);
        if num882 > 90.0 {
            num882 = 8.0 / num882;
            num880 *= num882;
            num881 *= num882;
            r.velocity_x = (r.velocity_x * 15.0 + num880) / 16.0;
            r.velocity_y = (r.velocity_y * 15.0 + num881) / 16.0;
            return Ok(());
        }
        if r.velocity_x.abs() + r.velocity_y.abs() < 8.0 {
            r.velocity_y *= 1.05;
            r.velocity_x *= 1.05;
        }
        if input.net_mode != 1 && ((input.expert_mode != 0 && draw_max(rng, 100)? == 0) || draw_max(rng, 200)? == 0) {
            target_closest(r, ctx, true)?;
            let (vx, vy) = r.center();
            let (px, py) = player_at(ctx, r.target).center();
            let num880 = px - vx;
            let num881 = py - vy;
            let mut num882 = len(num880, num881);
            num882 = 8.0 / num882;
            r.velocity_x = num880 * num882;
            r.velocity_y = num881 * num882;
            r.ai[0] = 1.0;
            r.net_update = 1;
        }
        return Ok(());
    }
    if input.expert_mode != 0 {
        let (px, py) = player_at(ctx, r.target).center();
        let (cx, cy) = r.center();
        let (nx, ny) = normalize(px - cx, py - cy);
        if input.get_good_world != 0 {
            let (sx, sy) = (nx * 12.0, ny * 12.0);
            r.velocity_x = fna_div(r.velocity_x * 49.0 + sx, 50.0);
            r.velocity_y = fna_div(r.velocity_y * 49.0 + sy, 50.0);
        } else {
            let (sx, sy) = (nx * 9.0, ny * 9.0);
            r.velocity_x = fna_div(r.velocity_x * 99.0 + sx, 100.0);
            r.velocity_y = fna_div(r.velocity_y * 99.0 + sy, 100.0);
        }
    }
    let (vx, vy) = r.center();
    let (bx, by) = b.center();
    let num885 = len(bx - vx, by - vy);
    if num885 > 700.0 {
        r.ai[0] = 0.0;
    } else {
        if r.just_hit == 0 {
            return Ok(());
        }
        if r.knock_back_resist == 0.0 {
            r.ai[1] += 1.0;
            if r.ai[1] > 5.0 {
                r.ai[0] = 0.0;
            }
        } else {
            r.ai[0] = 0.0;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_016::kit::testing::*;
    use super::*;

    #[test]
    fn follows_the_brain_and_despawns_without_it() {
        let (ps, mut ns) = world();
        ns[3] = NpcPeer { active: 1, npc_type: 266, position_x: 1000.0, position_y: 400.0, width: 160, height: 110, ..ns[3] };
        let n = npc(55, 267);
        let (r, cs) = run(advance, n, input(), &ps, &ns, 1, |_, _| NpcHostResult { int_value: 3, ..NpcHostResult::default() }).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_BOSS)]);
        assert!({ r.velocity_x } > 0.0, "pulled toward the brain");
        let (r, _) = run(advance, n, input(), &ps, &ns, 1, |_, _| NpcHostResult { int_value: -1, ..NpcHostResult::default() }).unwrap();
        assert_eq!({ r.active }, 0);
    }
}
