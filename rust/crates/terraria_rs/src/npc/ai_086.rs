//! NPC AI style 86 (pristine NPC.cs 37618, the `aiStyle == 86` block of `AI()`): the flying sweepers -- 472 (Shadowflame
//! Apparition) and 521 (Ancient Cultist Squidhead): fade in, push apart from their own kind, then the four-state swoop
//! machine in `ai[0]`.
//!
//! Phases:
//!   0  fade, flags; the separation loop runs in C# (service 8600) when the peer table shows a same-type NPC close
//!      enough that it could be within 50 px (a 150 px screen, since earlier rows are pre-movement) -> 1.
//!   1  472 spawn: TargetClosest and the side kick, then the burst and trail dust (presentation 8600) -> 2.
//!   2  521 spawn kick; the swoop machine; 521's dust (presentation 8601) -> 3; done.
//!   3  done.
//!
//! Ids:
//!   service 8600       the pristine separation loop over `Main.npc` (writes this NPC's and the others' velocity).
//!   presentation 8600  472: i1 = 1 the `SoundID.Item8` + 20-dust burst (`position += netOffset` around it), then the
//!                      trail: f0 = `num1276` iterations of `Main.rand.Next(5) == 0` -> dust 27 (all draws in C#).
//!   presentation 8601  521: i1 bit0 the `SoundID.Item8`, bit1 the two spawn-phase dusts 228, then the per-tick dust 228.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_SEPARATE: i32 = npc_family_id(86, 0);
pub const P_472: i32 = npc_family_id(86, 0);
pub const P_521: i32 = npc_family_id(86, 1);

const PH_START: u16 = 0;
const PH_472: u16 = 1;
const PH_MAIN: u16 = 2;
const PH_DONE: u16 = 3;

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let mut phase = state.phase;
    loop {
        match phase {
            PH_START => {
                let r = &mut state.record;
                if r.alpha > 0 {
                    r.alpha -= 30;
                    if r.alpha < 0 {
                        r.alpha = 0;
                    }
                }
                r.no_gravity = 1;
                r.no_tile_collide = 1;
                r.knock_back_resist = 0.0;
                let (cx, cy) = r.center();
                let me = r.who_am_i;
                let t = r.npc_type;
                let near = ctx.npcs.iter().enumerate().any(|(i, n)| {
                    let (nx, ny) = n.center();
                    i as i32 != me && n.active != 0 && n.npc_type == t && length(nx - cx, ny - cy) < 150.0
                });
                if near {
                    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
                    c.ints[0] = S_SEPARATE;
                    return wait(state, PH_472, c);
                }
                phase = PH_472;
            }
            PH_472 => {
                let r = &mut state.record;
                if r.npc_type == 472 && r.local_ai[0] < 120.0 {
                    let first = r.local_ai[0] == 0.0;
                    if first {
                        target_closest(r, ctx, true)?;
                        if r.direction > 0 {
                            r.velocity_x += 2.0;
                        } else {
                            r.velocity_x -= 2.0;
                        }
                    }
                    r.local_ai[0] += 1.0;
                    let n = (1.0 - r.local_ai[0] / 120.0) * 20.0;
                    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
                    c.ints[0] = P_472;
                    c.ints[1] = first as i32;
                    c.floats[0] = n;
                    return wait(state, PH_MAIN, c);
                }
                phase = PH_MAIN;
            }
            PH_MAIN => return main(state, ctx),
            PH_DONE => return done(state),
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
}

fn main(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let r = &mut state.record;
    let is521 = r.npc_type == 521;
    let mut bits = 0;
    if is521 && r.local_ai[0] < 120.0 {
        if r.local_ai[0] == 0.0 {
            bits |= 1;
            target_closest(r, ctx, true)?;
            if r.direction > 0 {
                r.velocity_x += 2.0;
            } else {
                r.velocity_x -= 2.0;
            }
        }
        r.local_ai[0] += 1.0;
        bits |= 2;
    }
    if r.ai[0] == 0.0 {
        target_closest(r, ctx, true)?;
        r.ai[0] = 1.0;
        r.ai[1] = r.direction as f32;
    } else if r.ai[0] == 1.0 {
        target_closest(r, ctx, true)?;
        let (mut acc, mut max_x, mut dy_cap, mut turn, mut smooth) = (0.3f32, 7.0f32, 4.0f32, 660.0f32, 4.0f32);
        if is521 {
            acc = 0.7;
            max_x = 14.0;
            turn = 500.0;
            dy_cap = 6.0;
            smooth = 3.0;
        }
        r.velocity_x += r.ai[1] * acc;
        if r.velocity_x > max_x {
            r.velocity_x = max_x;
        }
        if r.velocity_x < -max_x {
            r.velocity_x = -max_x;
        }
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        let (px, py) = p.center();
        let (cx, cy) = r.center();
        let mut dy = py - cy;
        if dy.abs() > dy_cap {
            smooth = 15.0;
        }
        if dy > dy_cap {
            dy = dy_cap;
        } else if dy < -dy_cap {
            dy = -dy_cap;
        }
        r.velocity_y = (r.velocity_y * (smooth - 1.0) + dy) / smooth;
        if (r.ai[1] > 0.0 && px - cx < -turn) || (r.ai[1] < 0.0 && px - cx > turn) {
            r.ai[0] = 2.0;
            r.ai[1] = 0.0;
            r.ai[1] = if cy + 20.0 > py { -1.0 } else { 1.0 };
        }
    } else if r.ai[0] == 2.0 {
        let (mut acc, mut damp, mut max) = (0.4f32, 0.95f32, 5.0f32);
        if is521 {
            acc = 0.3;
            max = 7.0;
            damp = 0.9;
        }
        r.velocity_y += r.ai[1] * acc;
        if length(r.velocity_x, r.velocity_y) > max {
            r.velocity_x *= damp;
            r.velocity_y *= damp;
        }
        if r.velocity_x > -1.0 && r.velocity_x < 1.0 {
            target_closest(r, ctx, true)?;
            r.ai[0] = 3.0;
            r.ai[1] = r.direction as f32;
        }
    } else if r.ai[0] == 3.0 {
        let (mut acc, mut lift, mut max, mut damp) = (0.4f32, 0.2f32, 5.0f32, 0.95f32);
        if is521 {
            acc = 0.6;
            lift = 0.3;
            max = 7.0;
            damp = 0.9;
        }
        r.velocity_x += r.ai[1] * acc;
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        if r.center().1 > p.center().1 {
            r.velocity_y -= lift;
        } else {
            r.velocity_y += lift;
        }
        if length(r.velocity_x, r.velocity_y) > max {
            r.velocity_x *= damp;
            r.velocity_y *= damp;
        }
        if r.velocity_y > -1.0 && r.velocity_y < 1.0 {
            target_closest(r, ctx, true)?;
            r.ai[0] = 0.0;
            r.ai[1] = r.direction as f32;
        }
    }
    if is521 {
        let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
        c.ints[0] = P_521;
        c.ints[1] = bits;
        return wait(state, PH_DONE, c);
    }
    done(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(r: NpcRecord, ns: &[NpcPeer]) -> (NpcRecord, Vec<NpcCommand>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 1300.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: ns };
        let mut rng = UnifiedRandom::new(9);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 86, input, record: r, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 8);
            c = advance(&mut state, Some(&NpcHostResult::default()), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    fn spirit(t: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: t, ai_style: 86, who_am_i: 4, position_x: 1000.0, position_y: 1000.0, width: 40, height: 40, alpha: 255, target: 255, old_target: 255, ..NpcRecord::default() }
    }

    #[test]
    fn spawn_kicks_and_dusts() {
        let mut ns = vec![NpcPeer::default(); NPC_SLOTS];
        let (r, cs) = run(spirit(472), &ns);
        assert_eq!(cs.iter().map(|c| (c.kind, c.ints[0], c.ints[1])).collect::<Vec<_>>(), vec![(NPC_CMD_PRESENTATION, P_472, 1)]);
        assert_eq!(({ r.alpha }, { r.local_ai }[0], { r.ai }[0]), (225, 1.0, 1.0));
        assert_eq!({ r.velocity_x }, 2.0);
        ns[7] = NpcPeer { active: 1, npc_type: 521, position_x: 1010.0, position_y: 1000.0, width: 40, height: 40, ..NpcPeer::default() };
        let (_, cs) = run(spirit(521), &ns);
        assert_eq!(cs.iter().map(|c| (c.kind, c.ints[0], c.ints[1])).collect::<Vec<_>>(), vec![(NPC_CMD_SERVICE, S_SEPARATE, 0), (NPC_CMD_PRESENTATION, P_521, 3)]);
    }

    #[test]
    fn swoop_machine_turns() {
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let mut s = spirit(472);
        s.local_ai[0] = 200.0;
        s.ai = [1.0, 1.0, 0.0, 0.0];
        s.position_x = 2100.0;
        let (r, cs) = run(s, &ns);
        assert!(cs.is_empty());
        assert_eq!({ r.ai }[0], 2.0, "passed the player by more than 660 px");
    }
}
