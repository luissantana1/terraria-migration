//! NPC AI style 93, the Flying Dutchman (pristine NPC.cs `else if (aiStyle == 93)`, ~39277), as a phase machine over
//! the shared pump (npc.rs).
//!
//! Native: the cannon bookkeeping, the hover height probe (native tile grid), the drift, targeting and the pirate drop
//! roll. Host: the cannon spawns (they also refresh their peer rows, which the bookkeeping reads in the same call), the
//! self-strike when every cannon is gone, the pirate drop itself (its position, type and velocity draws in C#) and the
//! hull dust loop (all its draws in C#, at the end of the AI). C# side: csharp/common/PortDiag/NpcStyle93.cs.

use super::ai_012::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

/// Presentation: the two-try hull dust loop (draws in C#).
pub const P_DUST: i32 = npc_family_id(93, 0);
/// Service: spawn the four cannons (NPC 492), writing `ai[0..4]`, and refresh their peer rows.
pub const S_CANNONS: i32 = npc_family_id(93, 0);
/// Service: drop a pirate (draws in C#).
pub const S_PIRATE: i32 = npc_family_id(93, 1);

const PH_CANNONS: u16 = 1;
const PH_MOVE: u16 = 2;
const PH_DUST: u16 = 3;
const PH_DONE: u16 = 4;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn solid_not_top(x: i32, y: i32) -> Result<bool, i32> {
    Ok(crate::tile_grid::projectile_tile_solid_not_top(x, y)?.unwrap_or(false))
}

fn sign(v: f32) -> i32 {
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    match state.phase {
        0 => {
            let r = &mut state.record;
            if input.net_mode != 1 && r.local_ai[0] == 0.0 {
                r.local_ai[0] = 1.0;
                r.net_update = 1;
                return yld(state, PH_CANNONS, svc(S_CANNONS, &[], &[]));
            }
            goto(state, PH_CANNONS)
        }
        PH_CANNONS => {
            let r = &mut state.record;
            let mut flag101 = true;
            for k in 0..4 {
                if r.ai[k] >= 0.0 {
                    let n = peer(ctx, r.ai[k] as i32);
                    if n.active == 0 || n.npc_type != 492 {
                        r.ai[k] = -1.0;
                        r.net_update = 1;
                    } else {
                        flag101 = false;
                    }
                }
            }
            if flag101 {
                let me = r.who_am_i;
                return yld(state, PH_DONE, strike_no_interaction(me, 9999, 0.0, 0));
            }
            if input.net_mode != 1 && next_max(rng, 300)? == 0 {
                return yld(state, PH_MOVE, svc(S_PIRATE, &[], &[]));
            }
            goto(state, PH_MOVE)
        }
        PH_MOVE => {
            let r = &mut state.record;
            r.local_ai[3] += 1.0;
            if r.local_ai[3] >= 64.0 {
                r.local_ai[3] = 0.0;
            }
            target_closest(r, ctx, true)?;
            let (cx, _) = r.center();
            let tx = cx as i32 / 16 + sign(r.velocity_x) * 10;
            let ty = (r.position_y + r.height as f32) as i32 / 16;
            let mut n = 0i32;
            if solid_not_top(tx, ty)? {
                n = 1;
            } else {
                while n < 150 && ty + n < input.max_tiles_y {
                    if solid_not_top(tx, ty + n)? {
                        n -= 1;
                        break;
                    }
                    n += 1;
                }
            }
            let height = (n * 16) as f32;
            if height < 350.0 {
                let mut t = height - 350.0;
                if t < -4.0 {
                    t = -4.0;
                }
                r.velocity_y = lerp(r.velocity_y, t, 0.05);
            } else if height > 450.0 {
                let mut t = height - 350.0;
                if t > 4.0 {
                    t = 4.0;
                }
                r.velocity_y = lerp(r.velocity_y, t, 0.05);
            } else {
                r.velocity_y *= 0.95;
            }
            let (pcx, _) = player(ctx, r.target).center();
            let (cx, _) = r.center();
            let dx = pcx - cx;
            if dx.abs() >= 300.0 && (r.velocity_x.abs() < 6.0 || sign(r.velocity_x) != r.direction) {
                r.velocity_x += r.direction as f32 * 0.06;
            }
            r.rotation = r.velocity_x * 0.025;
            r.sprite_direction = -sign(r.velocity_x);
            goto(state, PH_DUST)
        }
        PH_DUST => yld(state, PH_DONE, pres(P_DUST, &[], &[])),
        PH_DONE => done(state),
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_012::kit::test_support::*;
    use super::*;

    #[test]
    fn dutchman_spawns_cannons_then_strikes_itself_without_them() {
        let (ps, ns) = kit_tables();
        let (_, cs) = run(93, record(93, 491), NpcAiInput::default(), &ps, &ns, 1, advance, ok);
        assert_eq!(ids(&cs), vec![(NPC_CMD_SERVICE, S_CANNONS), (NPC_CMD_STRIKE_NPC, 5)]);
    }

    #[test]
    fn dutchman_bookkeeping_drops_dead_cannons() {
        let (ps, mut ns) = kit_tables();
        ns[11] = NpcPeer { active: 1, npc_type: 492, ..ns[11] };
        let mut r = record(93, 491);
        r.local_ai[0] = 1.0;
        r.ai = [11.0, 12.0, -1.0, -1.0];
        let input = NpcAiInput { net_mode: 1, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 93, input, record: r, ..NpcAiState::default() };
        // The hover probe needs the native grid; without one the call errors (managed fallback in production).
        let _ = advance(&mut state, None, &ctx, &mut rng);
        assert_eq!({ state.record.ai }, [11.0, -1.0, -1.0, -1.0]);
    }
}
