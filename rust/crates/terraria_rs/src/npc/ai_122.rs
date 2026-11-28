//! NPC AI style 122, `NPC.AI_122_PirateGhost` (pristine NPC.cs 45361), as a phase machine over the shared pump.
//!
//! Native: targeting, the fade, the homing and the separation from other ghosts (context table). Host
//! (NpcStyle122.cs): presentation 12200 (SoundID.NPCHit6 at spawn); the self-kill is a STRIKE_NPC command.

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_SPAWN_SOUND: i32 = npc_family_id(122, 0); // SoundEngine.PlaySound(SoundID.NPCHit6, position)

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => {
            if state.record.local_ai[0] == 0.0 {
                state.record.local_ai[0] = 1.0;
                return yield_cmd(state, 1, presentation(P_SPAWN_SOUND, &[], &[]));
            }
            state.phase = 1;
            Ok(None)
        }
        1 => {
            host.take();
            let r = &mut state.record;
            let mut t = target_data(r, ctx);
            if t.is_none() {
                target_closest(r, ctx, true)?;
                t = target_data(r, ctx);
            }
            let Some(t) = t else {
                r.velocity_x *= 0.9;
                r.velocity_y *= 0.9;
                r.alpha = (r.alpha + 5).clamp(0, 255);
                if r.alpha >= 255 {
                    let me = r.who_am_i;
                    return yield_cmd(state, 2, strike_no_interaction(me, 9999, 0.0, 0));
                }
                return finish(state);
            };
            r.alpha = (r.alpha - 5).clamp(0, 255);
            let (cx, cy) = r.center();
            let (tx, ty) = t.center();
            let (gx, gy) = move_towards(0.0, 0.0, tx - cx, ty - cy, 4.0);
            let (vx, vy) = move_towards(r.velocity_x, r.velocity_y, gx, gy, 2.0 / 15.0);
            r.velocity_x = vx;
            r.velocity_y = vy;
            for (i, n) in ctx.npcs.iter().enumerate() {
                if n.active != 0 && n.npc_type == r.npc_type && i as i32 != r.who_am_i {
                    let (nx, ny) = n.center();
                    let (cx, cy) = r.center();
                    let (mut vx, mut vy) = (nx - cx, ny - cy);
                    if len(vx, vy) < 50.0 {
                        (vx, vy) = normalize(vx, vy);
                        vx *= 0.1;
                        vy *= 0.1;
                        r.velocity_x -= vx;
                        r.velocity_y -= vy;
                        r.velocity_x -= vx * 1.0;
                    }
                }
            }
            finish(state)
        }
        2 => {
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
    fn homes_and_separates() {
        let mut w = world(400.0, 100.0);
        w.npcs[3] = NpcPeer { active: 1, npc_type: 620, position_x: 110.0, position_y: 100.0, width: 30, height: 30, ..w.npcs[3] };
        let mut r = npc(620, 122, 100.0, 100.0, 30, 30);
        r.who_am_i = 2;
        r.alpha = 100;
        let (out, cmds) = run(122, r, &w, 1, quiet).unwrap();
        assert_eq!(kinds(&cmds), vec![(NPC_CMD_PRESENTATION, P_SPAWN_SOUND)]);
        assert_eq!({ out.alpha }, 95);
        assert!({ out.velocity_x } < 0.0, "pushed away from the neighbour on the right");
    }

    #[test]
    fn fades_out_without_a_target() {
        let mut w = world(0.0, 0.0);
        w.players[0].active = 0;
        let mut r = npc(620, 122, 100.0, 100.0, 30, 30);
        r.local_ai[0] = 1.0;
        r.alpha = 252;
        r.target = 255;
        let (out, cmds) = run(122, r, &w, 1, quiet).unwrap();
        assert_eq!({ out.alpha }, 255);
        assert_eq!({ cmds[0].kind }, NPC_CMD_STRIKE_NPC);
    }
}
