//! NPC AI style 82, the Moon Leech Clot (pristine `NPC.AI()` inline block, NPC.cs 37018), as a phase machine.
//!
//! Native: the owner check (peer table) and the timer. Host: the heal distribution over the Moon Lord parts, the
//! position on the leech projectile (`ProjectileKey`), dust and HitEffect.

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

// Presentation ids (style 82 block).
pub const P_HIT_EFFECT: i32 = npc_family_id(82, 0); // HitEffect()
pub const P_DUST: i32 = npc_family_id(82, 1); // the two dust 229 rings around Center
// Service ids.
pub const S_HEAL: i32 = npc_family_id(82, 0); // the 1000-point heal over core / hands / head, pristine body (i1 = owner)
pub const S_ANCHOR: i32 = npc_family_id(82, 1); // Center = lerp(leech projectile center, owner center + (0, 216), ai[2] / 90)

const PH_DIE: u16 = 1;
const PH_DEAD: u16 = 2;
const PH_DUST: u16 = 3;
const PH_DONE: u16 = 4;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Step {
    let input = state.input;
    let phase = state.phase;
    match phase {
        0 => {
            let num1212 = 90.0f32;
            let r = &mut state.record;
            let owner = r.ai[0].abs() as i32 - 1;
            let alive = ctx.npc(owner).is_some_and(|n| n.active != 0 && n.npc_type == 396);
            if !alive {
                return goto(state, PH_DIE);
            }
            r.ai[2] += 1.0;
            if r.ai[2] >= num1212 {
                if input.net_mode != 1 {
                    return yld(state, PH_DIE, svc(S_HEAL, &[owner], &[]));
                }
                return goto(state, PH_DIE);
            }
            r.velocity_x = 0.0;
            r.velocity_y = 0.0;
            yld(state, PH_DUST, svc(S_ANCHOR, &[owner], &[]))
        }
        PH_DIE => {
            state.record.life = 0;
            yld(state, PH_DEAD, pres(P_HIT_EFFECT, &[], &[]))
        }
        PH_DEAD => {
            state.record.active = 0;
            done(state)
        }
        PH_DUST => yld(state, PH_DONE, pres(P_DUST, &[], &[])),
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_011::kit::testkit::*;
    use super::*;

    #[test]
    fn clot_rides_then_dies_without_an_owner() {
        let (ps, mut ns) = world(1500.0, 1000.0);
        ns[4] = NpcPeer { active: 1, index: 4, npc_type: 396, ..NpcPeer::default() };
        let mut r = npc(82, 452, 1000.0, 1000.0, 20, 20);
        r.ai[0] = 5.0;
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, ..NpcAiInput::default() };
        let (r2, cs) = run(82, r, input, &ps, &ns, 1, ok);
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SERVICE, S_ANCHOR), (NPC_CMD_PRESENTATION, P_DUST)]);
        assert_eq!({ r2.ai }[2], 1.0);
        r.ai[0] = 9.0;
        let (r3, cs) = run(82, r, input, &ps, &ns, 1, ok);
        assert_eq!(kinds(&cs), vec![(NPC_CMD_PRESENTATION, P_HIT_EFFECT)]);
        assert_eq!(({ r3.life }, { r3.active }), (0, 0));
    }
}
