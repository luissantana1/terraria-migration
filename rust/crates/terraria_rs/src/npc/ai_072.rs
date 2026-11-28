//! NPC AI style 72: the Martian saucer's turret shield bubble (type 384 riding type 383; pristine NPC.cs 35438).
//!
//! Phases:
//!   0  type 384 only: service 7200 refreshes the parent's peer row (index `ai[0]`) and answers its `gfxOffY` -> 1.
//!   1  parent alive: snap to its centre, take its gfxOffY, presentation 7200 (the light) -> done;
//!      otherwise `life = 0`, service 7201 (`HitEffect()`) -> 2.
//!   2  `active = false`; done.
//!
//! Ids:
//!   service 7200       i1 = parent index: repack Main.npc[i1] into the peer table (0..200), float = its gfxOffY.
//!   service 7201       `HitEffect()`.
//!   presentation 7200  `Lighting.AddLight(i1, i2, 0.1f, 0.5f, 0.7f)`.

use super::ai_016::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_PARENT: i32 = npc_family_id(72, 0);
pub const S_HIT_EFFECT: i32 = npc_family_id(72, 1);
pub const P_LIGHT: i32 = npc_family_id(72, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => {
            if state.record.npc_type != 384 {
                return finish(state);
            }
            let idx = state.record.ai[0] as i32;
            wait(state, 1, svc(S_PARENT, &[idx], &[]))
        }
        1 => {
            let h = answer(host)?;
            let idx = state.record.ai[0] as i32;
            let parent = ctx.npc(idx).copied();
            let r = &mut state.record;
            match parent {
                Some(p) if p.active != 0 && p.npc_type == 383 => {
                    r.velocity_x = 0.0;
                    r.velocity_y = 0.0;
                    let (cx, cy) = p.center();
                    r.position_x = cx;
                    r.position_y = cy;
                    r.position_x -= (r.width / 2) as f32;
                    r.position_y -= (r.height / 2) as f32;
                    r.gfx_off_y = h.float_value;
                    let (cx, cy) = r.center();
                    let c = pres(P_LIGHT, &[cx as i32 / 16, cy as i32 / 16], &[]);
                    wait(state, 3, c)
                }
                _ => {
                    r.life = 0;
                    wait(state, 2, svc(S_HIT_EFFECT, &[], &[]))
                }
            }
        }
        2 => {
            answer(host)?;
            state.record.active = 0;
            finish(state)
        }
        3 => {
            answer(host)?;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_016::kit::testing::*;
    use super::*;

    #[test]
    fn rides_the_parent_or_dies() {
        let (ps, mut ns) = world();
        ns[7] = NpcPeer { active: 1, npc_type: 383, position_x: 100.0, position_y: 200.0, width: 40, height: 40, ..ns[7] };
        let mut n = npc(72, 384);
        n.ai[0] = 7.0;
        let (r, cs) = run(advance, n, input(), &ps, &ns, 1, |_, _| NpcHostResult { float_value: 2.5, ..NpcHostResult::default() }).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_PARENT), (NPC_CMD_PRESENTATION, P_LIGHT)]);
        assert_eq!(({ r.position_x }, { r.position_y }, { r.gfx_off_y }), (105.0, 205.0, 2.5));
        n.ai[0] = 8.0;
        let (r, cs) = run(advance, n, input(), &ps, &ns, 1, ok).unwrap();
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_PARENT), (NPC_CMD_SERVICE, S_HIT_EFFECT)]);
        assert_eq!(({ r.active }, { r.life }), (0, 0));
    }
}
