//! NPC AI style 100 (pristine NPC.cs 40423, inline in `AI()`): the Ancient Light / lunar bolt NPCs (522 and the other
//! style 100 types) that fly, curve by ai[1] per tick after 60 ticks, and pop when they stop.
//!
//! Phases:
//!   0  start: landing (`velocity.Y == 0`), the pop countdown (HitEffect via presentation 10002, then `active = false`
//!      -> 3), the rotation; type 522's first-tick burst (presentation 10000) -> 1, else 1 inline.
//!   1  the trail loop, `scratch[0]` = iteration (0..2): `Next(10 - (int)Math.Min(7, |v|))` natively, < 1 yields the
//!      trail dust (presentation 10001, its draws in C#) and resumes in 1; then the steering; done.
//!   3  after HitEffect: `active = false`; done.
//!
//! Ids:
//!   presentation 10000  the 13-dust burst (dust 261) of type 522's first tick.
//!   presentation 10001  one trail dust (dust 261; `Main.rand.Next(6)` in C#).
//!   presentation 10002  `HitEffect(0, 9999.0)`.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_BURST: i32 = npc_family_id(100, 0);
pub const P_TRAIL: i32 = npc_family_id(100, 1);
pub const P_HIT_EFFECT: i32 = npc_family_id(100, 2);

const PH_START: u16 = 0;
const PH_TRAIL: u16 = 1;
const PH_KILLED: u16 = 3;

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = 99;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

fn presentation(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
    c.ints[0] = id;
    c
}

fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, _ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    match (state.phase, host) {
        (PH_START, None) => {}
        (PH_TRAIL, Some(_)) => return trail(state, rng),
        (PH_KILLED, Some(_)) => {
            state.record.active = 0;
            return done(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    let r = &mut state.record;
    if r.velocity_y == 0.0 && r.ai[0] >= 0.0 {
        r.ai[0] = -1.0;
        r.ai[1] = 0.0;
        r.net_update = 1;
        return done(state);
    }
    if r.ai[0] == -1.0 {
        r.velocity_x = 0.0;
        r.velocity_y = 0.0;
        r.position_x = r.old_position_x;
        r.position_y = r.old_position_y;
        r.ai[1] += 1.0;
        if r.ai[1] >= 5.0 {
            return wait(state, PH_KILLED, presentation(P_HIT_EFFECT));
        }
        return done(state);
    }
    r.rotation = to_rotation(r.velocity_x, r.velocity_y) - std::f32::consts::PI / 2.0;
    if r.npc_type != 522 {
        return done(state);
    }
    state.scratch[0] = 0;
    if r.local_ai[0] == 0.0 {
        r.local_ai[0] = 1.0;
        r.velocity_x = r.ai[2];
        r.velocity_y = r.ai[3];
        return wait(state, PH_TRAIL, presentation(P_BURST));
    }
    trail(state, rng)
}

fn trail(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    while state.scratch[0] < 2 {
        state.scratch[0] += 1;
        let r = &state.record;
        let speed = 7.0f32.min(len(r.velocity_x, r.velocity_y));
        if rng.next_max(10 - speed as i32).map_err(|_| NPC_ERR_RNG)? < 1 {
            return wait(state, PH_TRAIL, presentation(P_TRAIL));
        }
    }
    let r = &mut state.record;
    if r.ai[0] >= 0.0 {
        r.ai[0] += 1.0;
        if r.ai[0] > 60.0 {
            (r.velocity_x, r.velocity_y) = rotated_by(r.velocity_x, r.velocity_y, r.ai[1] as f64);
        }
        if r.ai[0] > 120.0 {
            r.velocity_x *= 0.98f32;
            r.velocity_y *= 0.98f32;
        }
        if len(r.velocity_x, r.velocity_y) < 0.2 {
            r.velocity_x = 0.0;
            r.velocity_y = 0.0;
        }
    }
    done(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bolt() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 522, ai_style: 100, width: 20, height: 20, scale: 1.0, position_x: 600.0, position_y: 300.0, ai: [70.0, 0.05, 3.0, 4.0], local_ai: [1.0, 0.0, 0.0, 0.0], velocity_x: 3.0, velocity_y: 4.0, ..NpcRecord::default() }
    }

    fn drive(state: &mut NpcAiState, rng: &mut UnifiedRandom) -> Vec<i32> {
        let ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut seen = vec![];
        let mut c = advance(state, None, &ctx, rng).unwrap();
        while c.kind != NPC_CMD_DONE {
            seen.push(c.ints[0]);
            let h = NpcHostResult { record: state.record, record_changed: 1, ..NpcHostResult::default() };
            c = advance(state, Some(&h), &ctx, rng).unwrap();
            assert!(seen.len() < 10);
        }
        seen
    }

    #[test]
    fn bolt_curves_and_trails() {
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 100, record: bolt(), ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(11);
        let seen = drive(&mut state, &mut rng);
        assert!(seen.iter().all(|&id| id == P_TRAIL));
        let r = state.record;
        assert_eq!({ r.ai }[0], 71.0);
        let (vx, vy) = rotated_by(3.0, 4.0, 0.05f32 as f64);
        assert_eq!(({ r.velocity_x }, { r.velocity_y }), (vx, vy));
    }

    #[test]
    fn first_tick_bursts_and_landing_pops() {
        let mut rec = bolt();
        rec.local_ai[0] = 0.0;
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 100, record: rec, ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(11);
        let seen = drive(&mut state, &mut rng);
        assert_eq!(seen[0], P_BURST);
        assert_eq!({ state.record.local_ai }[0], 1.0);

        let mut rec = bolt();
        rec.ai[0] = -1.0;
        rec.ai[1] = 4.0;
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 100, record: rec, ..NpcAiState::default() };
        let seen = drive(&mut state, &mut rng);
        assert_eq!(seen, vec![P_HIT_EFFECT]);
        assert_eq!({ state.record.active }, 0);
    }
}
