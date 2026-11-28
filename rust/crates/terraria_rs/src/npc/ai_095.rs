//! NPC AI style 95, the Stardust cell's growth (pristine NPC.cs `else if (aiStyle == 95)`, ~39804), as a phase machine
//! over the shared pump (npc.rs).
//!
//! Native: drag, growth, spin. Host: `Transform(405)` when grown, and the gathering dust (its draws in C#). C# side:
//! csharp/common/PortDiag/NpcStyle95.cs.

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation: the gathering dust loop (draws in C#).
pub const P_DUST: i32 = npc_family_id(95, 0);
/// Service: `Transform(i1)`.
pub const S_TRANSFORM: i32 = npc_family_id(95, 0);

const PH_DONE: u16 = 1;
const GROW: f32 = 300.0;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, _ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => {
            let net_mode = state.input.net_mode;
            let r = &mut state.record;
            if len(r.velocity_x, r.velocity_y) > 4.0 {
                r.velocity_x *= 0.95;
                r.velocity_y *= 0.95;
            }
            r.velocity_x *= 0.99;
            r.velocity_y *= 0.99;
            r.ai[0] += 1.0;
            let t = clamp(r.ai[0] / GROW, 0.0, 1.0);
            r.scale = 1.0 + 0.3 * t;
            if r.ai[0] >= GROW {
                if net_mode != 1 {
                    return yld(state, PH_DONE, svc(S_TRANSFORM, &[405], &[]));
                }
                return done(state);
            }
            r.rotation += r.velocity_x * 0.1;
            if !(r.ai[0] > 20.0) {
                return done(state);
            }
            yld(state, PH_DONE, pres(P_DUST, &[], &[]))
        }
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_012::kit::test_support::*;
    use super::*;

    #[test]
    fn cell_grows_then_transforms() {
        let (ps, ns) = kit_tables();
        let mut r = record(95, 406);
        r.ai[0] = 149.0;
        let (out, cs) = run(95, r, NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_PRESENTATION, P_DUST)]);
        assert_eq!({ out.scale }, 1.0 + 0.3 * 0.5);
        r.ai[0] = 299.0;
        let (_, cs) = run(95, r, NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_TRANSFORM)]);
    }
}
