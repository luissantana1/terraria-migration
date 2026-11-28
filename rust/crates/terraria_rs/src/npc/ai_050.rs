//! NPC AI style 50, floating spores (pristine `NPC.AI()` inline block, NPC.cs 31918): drift down toward the target.
//! Native: everything but the type 261 pop (HitEffect + checkDead, a host service).

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Service (style 50 block): `life = 0; HitEffect(0, 100.0); checkDead();`.
pub const S_POP: i32 = npc_family_id(50, 0);

const PH_POPPED: u16 = 1;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Step {
    let expert = state.input.expert_mode != 0;
    let phase = state.phase;
    match phase {
        0 => {
            let r = &mut state.record;
            encourage_despawn(r, 5);
            if r.npc_type == 261 {
                r.no_tile_collide = 0;
                if r.collide_x != 0 || r.collide_y != 0 {
                    r.life = 0;
                    return yld(state, PH_POPPED, svc(S_POP, &[], &[]));
                }
            } else {
                r.no_tile_collide = 1;
            }
            r.velocity_y += 0.02;
            target_closest(r, ctx, true)?;
            let p = player(ctx, r.target);
            if r.velocity_y < 0.0 && p.position_y > r.position_y + 100.0 {
                r.velocity_y *= 0.95;
            }
            if r.velocity_y > 1.0 {
                r.velocity_y = 1.0;
            }
            if r.position_x + (r.width as f32) < p.position_x {
                if r.velocity_x < 0.0 {
                    r.velocity_x *= 0.98;
                }
                if expert && r.velocity_x < 0.0 {
                    r.velocity_x *= 0.98;
                }
                r.velocity_x += 0.1;
                if expert {
                    r.velocity_x += 0.1;
                }
            } else if r.position_x > p.position_x + p.width as f32 {
                if r.velocity_x > 0.0 {
                    r.velocity_x *= 0.98;
                }
                if expert && r.velocity_x > 0.0 {
                    r.velocity_x *= 0.98;
                }
                r.velocity_x -= 0.1;
                if expert {
                    r.velocity_x -= 0.1;
                }
            }
            if r.velocity_x > 5.0 || r.velocity_x < -5.0 {
                r.velocity_x *= 0.97;
            }
            r.rotation = r.velocity_x * 0.2;
            done(state)
        }
        PH_POPPED => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_011::kit::testkit::*;
    use super::*;

    #[test]
    fn drifts_toward_the_target_and_pops_on_contact() {
        let (ps, ns) = world(1500.0, 1200.0);
        let r = npc(50, 260, 1000.0, 1000.0, 20, 20);
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, ..NpcAiInput::default() };
        let (r2, cs) = run(50, r, input, &ps, &ns, 1, ok);
        assert!(cs.is_empty());
        assert!({ r2.velocity_x } > 0.0 && { r2.velocity_y } > 0.0);
        assert_eq!({ r2.no_tile_collide }, 1);
        let mut s = npc(50, 261, 1000.0, 1000.0, 20, 20);
        s.collide_y = 1;
        let (r3, cs) = run(50, s, input, &ps, &ns, 1, ok);
        assert_eq!(kinds(&cs), vec![(NPC_CMD_SERVICE, S_POP)]);
        assert_eq!({ r3.life }, 0);
    }
}
