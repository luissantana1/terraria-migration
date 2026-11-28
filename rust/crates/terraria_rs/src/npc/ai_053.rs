//! NPC AI style 53: Plantera's tentacles (pristine NPC.cs 32517).
//!
//! Phases:
//!   0  the getGoodWorld reflect roll; service 5300: `NPC.plantBoss` with the anchor peer rows repacked -> 1.
//!   1  no boss: STRIKE_NPC (StrikeNPCNoInteraction(9999, 0, 0)) -> 2; else the body on the record; done.
//!   2  `netUpdate = true`; done.
//!
//! Ids: service 5300  i1 = the `ai[3]` anchor index or -1: int = `NPC.plantBoss`; the host repacks the peer rows of the
//!                    boss and of i1 (when in 0..200) first.

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_BOSS: i32 = npc_family_id(53, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => {
            if state.input.get_good_world != 0 {
                state.record.reflects_projectiles = (draw_max(rng, 10)? == 0) as u8;
            }
            let anchor = if state.record.ai[3] > 0.0 { state.record.ai[3] as i32 - 1 } else { -1 };
            wait(state, 1, svc(S_BOSS, &[anchor], &[]))
        }
        1 => {
            let boss = answer(host)?.int_value;
            if boss < 0 {
                let c = strike_self(&state.record, 9999, 0.0, 0);
                return wait(state, 2, c);
            }
            body(state, ctx, rng, boss)?;
            finish(state)
        }
        2 => {
            answer(host)?;
            state.record.net_update = 1;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn body(state: &mut NpcAiState, ctx: &NpcContext, rng: &mut UnifiedRandom, boss: i32) -> Result<(), i32> {
    let input = state.input;
    let r = &mut state.record;
    let mut num840 = boss;
    if r.ai[3] > 0.0 {
        num840 = r.ai[3] as i32 - 1;
    }
    if input.net_mode != 1 {
        r.local_ai[0] -= 1.0;
        if r.local_ai[0] <= 0.0 {
            r.local_ai[0] = draw_range(rng, 120, 480)? as f32;
            r.ai[0] = draw_range(rng, -100, 101)? as f32;
            r.ai[1] = draw_range(rng, -100, 101)? as f32;
            r.net_update = 1;
        }
    }
    target_closest(r, ctx, true)?;
    let b = peer_at(ctx, boss)?;
    let mut num841 = 0.2f32;
    let mut num842 = 200.0f32;
    if (b.life as f64) < b.life_max as f64 * 0.25 {
        num842 += 100.0;
    }
    if (b.life as f64) < b.life_max as f64 * 0.1 {
        num842 += 100.0;
    }
    if input.expert_mode != 0 {
        let num843 = 1.0 - r.life as f32 / r.life_max as f32;
        num842 += num843 * 300.0;
        num841 += 0.3;
    }
    if input.get_good_world != 0 {
        num841 += 4.0;
    }
    let a = peer_at(ctx, num840)?;
    if a.active == 0 {
        r.active = 0;
        return Ok(());
    }
    let num844 = a.position_x + (a.width / 2) as f32;
    let num845 = a.position_y + (a.height / 2) as f32;
    let num846 = num844 + r.ai[0];
    let num847 = num845 + r.ai[1];
    let mut num848 = num846 - num844;
    let mut num849 = num847 - num845;
    let mut num850 = len(num848, num849);
    num850 = num842 / num850;
    num848 *= num850;
    num849 *= num850;
    if r.position_x < num844 + num848 {
        r.velocity_x += num841;
        if r.velocity_x < 0.0 && num848 > 0.0 {
            r.velocity_x *= 0.9;
        }
    } else if r.position_x > num844 + num848 {
        r.velocity_x -= num841;
        if r.velocity_x > 0.0 && num848 < 0.0 {
            r.velocity_x *= 0.9;
        }
    }
    if r.position_y < num845 + num849 {
        r.velocity_y += num841;
        if r.velocity_y < 0.0 && num849 > 0.0 {
            r.velocity_y *= 0.9;
        }
    } else if r.position_y > num845 + num849 {
        r.velocity_y -= num841;
        if r.velocity_y > 0.0 && num849 < 0.0 {
            r.velocity_y *= 0.9;
        }
    }
    r.velocity_x = r.velocity_x.clamp(-8.0, 8.0);
    r.velocity_y = r.velocity_y.clamp(-8.0, 8.0);
    if num848 > 0.0 {
        r.sprite_direction = 1;
        r.rotation = (num849 as f64).atan2(num848 as f64) as f32;
    }
    if num848 < 0.0 {
        r.sprite_direction = -1;
        r.rotation = (num849 as f64).atan2(num848 as f64) as f32 + 3.14;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ai_016::kit::testing::*;
    use super::*;

    #[test]
    fn steers_around_the_anchor_or_dies() {
        let (ps, mut ns) = world();
        ns[2] = NpcPeer { active: 1, npc_type: 262, position_x: 300.0, position_y: 300.0, width: 80, height: 80, life: 100, life_max: 100, ..ns[2] };
        let (r, cs) = run(advance, npc(53, 264), input(), &ps, &ns, 4, |_, _| NpcHostResult { int_value: 2, ..NpcHostResult::default() }).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_BOSS)]);
        assert!({ r.local_ai }[0] >= 120.0);
        assert!({ r.velocity_x }.abs() > 0.0);
        let (r, cs) = run(advance, npc(53, 264), input(), &ps, &ns, 4, |_, _| NpcHostResult { int_value: -1, ..NpcHostResult::default() }).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_BOSS), (NPC_CMD_STRIKE_NPC, 5)]);
        assert_eq!({ r.net_update }, 1);
    }
}
