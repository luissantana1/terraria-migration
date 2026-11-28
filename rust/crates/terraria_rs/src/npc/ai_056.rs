//! NPC AI style 56, homing souls (pristine `NPC.AI()` inline block, NPC.cs 33026): steer at the target at speed 12.
//! Native: targeting and steering. Host: the trail dust.

use super::*;
use super::ai_011::kit::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation (style 56 block): the dust 180 trail, drawn at position + netOffset.
pub const P_DUST: i32 = npc_family_id(56, 0);

const PH_DONE: u16 = 1;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Step {
    let phase = state.phase;
    match phase {
        0 => {
            let r = &mut state.record;
            target_closest(r, ctx, true)?;
            let p = player(ctx, r.target);
            let (cx, cy) = r.center();
            let (pcx, pcy) = p.center();
            let mut n886 = pcx - cx;
            let mut n887 = pcy - cy;
            let mut n888 = len(n886, n887);
            let num889 = 12.0f32;
            n888 = num889 / n888;
            n886 *= n888;
            n887 *= n888;
            r.velocity_x = (r.velocity_x * 100.0 + n886) / 101.0;
            r.velocity_y = (r.velocity_y * 100.0 + n887) / 101.0;
            r.rotation = ((n887 as f64).atan2(n886 as f64)) as f32 - 1.57;
            yld(state, PH_DONE, pres(P_DUST, &[], &[]))
        }
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_011::kit::testkit::*;
    use super::*;

    #[test]
    fn steers_toward_the_target() {
        let (ps, ns) = world(1500.0, 1000.0);
        let r = npc(56, 288, 1000.0, 1000.0, 20, 20);
        let input = NpcAiInput { max_tiles_x: 4200, max_tiles_y: 1200, ..NpcAiInput::default() };
        let (r2, cs) = run(56, r, input, &ps, &ns, 1, ok);
        assert_eq!(kinds(&cs), vec![(NPC_CMD_PRESENTATION, P_DUST)]);
        assert!({ r2.velocity_x } > 0.1);
    }
}
