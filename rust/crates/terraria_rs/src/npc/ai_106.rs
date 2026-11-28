//! NPC AI style 106: the Old One's Army Eternia crystal gates / mysterious portal (548's lanes, type 549), the inline
//! `aiStyle == 106` block of pristine `NPC.AI()` (NPC.cs 41418).
//!
//! Phases:
//!   0  start: `alpha == 0` -> presentation 10600 (light) -> 1.
//!   1  `ai[1] == 0`: the open sound (10601, localAI[0] == 0) -> 2.            `ai[1] == 1`: -> 10.
//!   2  the idle loop (10602, localAI[0] > 150) -> 3.
//!   3  ask the DD2 state (service 10600) -> 4.
//!   4  the lane timer; a spawn (service 10601) -> 5, else 5 inline.
//!   5  localAI[0] clamp; the AnyNPCs(548) check (service 10602) -> 6, else done.
//!   6  apply the AnyNPCs answer; done.
//!   10 fade: scale, the tracked sound volume (10603) -> 11.
//!   11 `ai[0] >= 550`: life = 0, checkDead + stop the sound (service 10603) -> 12; else done.
//!   12 netUpdate; done.
//!
//! Ids:
//!   presentation 10600  `Lighting.AddLight(Center, 0.5f, 0.1f, 0.3f)`.
//!   presentation 10601  `PlayTrackedSound(DD2_EtherianPortalOpen, Center)`, localAI[3] = SlotId.Invalid.ToFloat().
//!   presentation 10602  the idle loop: when `GetActiveSound(localAI[3])` is null, play DD2_EtherianPortalIdleLoop and
//!                       store its slot in localAI[3].
//!   presentation 10603  the fading loop: the same restart, then `Volume = scale` on the active sound.
//!   service 10600       int = DD2Event.LaneSpawnRate, bool = DD2Event.EnemySpawningIsOnHold.
//!   service 10601       `DD2Event.SpawnMonsterFromGate(Bottom, i1 != 0)`; bool = EnemySpawningIsOnHold afterwards.
//!   service 10602       bool = AnyNPCs(548).
//!   service 10603       `checkDead()`, then stop the tracked sound.
//! Locals that survive a yield: scratch[0] = LaneSpawnRate, scratch[1] = on hold.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_LIGHT: i32 = npc_family_id(106, 0);
pub const P_OPEN_SOUND: i32 = npc_family_id(106, 1);
pub const P_IDLE_LOOP: i32 = npc_family_id(106, 2);
pub const P_FADE_LOOP: i32 = npc_family_id(106, 3);
pub const S_DD2_STATE: i32 = npc_family_id(106, 0);
pub const S_SPAWN_FROM_GATE: i32 = npc_family_id(106, 1);
pub const S_ANY_548: i32 = npc_family_id(106, 2);
pub const S_CHECK_DEAD: i32 = npc_family_id(106, 3);

fn cmd(kind: u16, id: i32, i1: i32) -> NpcCommand {
    let mut c = NpcCommand::new(kind);
    c.ints[0] = id;
    c.ints[1] = i1;
    c
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<Option<NpcCommand>, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(Some(c))
}

fn done(state: &mut NpcAiState) -> Result<Option<NpcCommand>, i32> {
    state.phase = 99;
    state.waiting = NPC_CMD_DONE;
    Ok(Some(NpcCommand::new(NPC_CMD_DONE)))
}

/// `Utils.GetLerpValue(from, to, t, clamped: true)`.
fn get_lerp_value_clamped(from: f32, to: f32, t: f32) -> f32 {
    if from < to {
        if t < from {
            return 0.0;
        }
        if t > to {
            return 1.0;
        }
    } else {
        if t < to {
            return 1.0;
        }
        if t > from {
            return 0.0;
        }
    }
    (t - from) / (to - from)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, _ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == 0) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let mut host = host.copied();
    loop {
        if let Some(c) = step(state, &mut host)? {
            return Ok(c);
        }
    }
}

fn step(state: &mut NpcAiState, host: &mut Option<NpcHostResult>) -> Result<Option<NpcCommand>, i32> {
    let net_mode = state.input.net_mode;
    match state.phase {
        0 => {
            if state.record.alpha == 0 {
                return wait(state, 1, cmd(NPC_CMD_PRESENTATION, P_LIGHT, 0));
            }
            state.phase = 1;
        }
        1 => {
            host.take();
            let r = &state.record;
            if r.ai[1] == 0.0 {
                if r.local_ai[0] == 0.0 {
                    return wait(state, 2, cmd(NPC_CMD_PRESENTATION, P_OPEN_SOUND, 0));
                }
                state.phase = 2;
            } else if r.ai[1] == 1.0 {
                state.phase = 10;
            } else {
                return done(state);
            }
        }
        2 => {
            host.take();
            if state.record.local_ai[0] > 150.0 {
                return wait(state, 3, cmd(NPC_CMD_PRESENTATION, P_IDLE_LOOP, 0));
            }
            state.phase = 3;
        }
        3 => {
            host.take();
            return wait(state, 4, cmd(NPC_CMD_SERVICE, S_DD2_STATE, 0));
        }
        4 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            let rate = h.int_value;
            let on_hold = h.bool_value != 0;
            state.scratch[0] = rate;
            let left_gate = state.record.ai[2] == 0.0;
            let r = &mut state.record;
            if !on_hold {
                r.ai[0] += 1.0;
            }
            if r.ai[0] >= rate as f32 {
                if r.ai[0] >= rate.wrapping_mul(3) as f32 {
                    r.ai[0] = 0.0;
                }
                r.net_update = 1;
                if net_mode != 1 {
                    if rate == 0 {
                        return Err(NPC_ERR_BAD_HOST); // C# would divide by zero
                    }
                    if (r.ai[0] as i32).wrapping_rem(rate) == 0 {
                        return wait(state, 5, cmd(NPC_CMD_SERVICE, S_SPAWN_FROM_GATE, left_gate as i32));
                    }
                }
            }
            state.phase = 5;
        }
        5 => {
            if let Some(h) = host.take() {
                if h.bool_value != 0 {
                    state.record.ai[0] += 1.0;
                }
            }
            let r = &mut state.record;
            r.local_ai[0] += 1.0;
            if r.local_ai[0] > 180.0 {
                r.local_ai[0] = 180.0;
            }
            if net_mode != 1 && r.local_ai[0] >= 180.0 {
                return wait(state, 6, cmd(NPC_CMD_SERVICE, S_ANY_548, 0));
            }
            return done(state);
        }
        6 => {
            let h = host.take().ok_or(NPC_ERR_BAD_STATE)?;
            let r = &mut state.record;
            if h.bool_value != 0 {
                r.dont_take_damage = 1;
                return done(state);
            }
            r.ai[1] = 1.0;
            r.ai[0] = 0.0;
            r.dont_take_damage = 1;
            return done(state);
        }
        10 => {
            let r = &mut state.record;
            r.ai[0] += 1.0;
            r.scale = 1.0 + (0.05 - 1.0) * get_lerp_value_clamped(500.0, 600.0, r.ai[0]);
            return wait(state, 11, cmd(NPC_CMD_PRESENTATION, P_FADE_LOOP, 0));
        }
        11 => {
            host.take();
            let r = &mut state.record;
            if r.ai[0] >= 550.0 {
                r.dont_take_damage = 0;
                r.life = 0;
                return wait(state, 12, cmd(NPC_CMD_SERVICE, S_CHECK_DEAD, 0));
            }
            return done(state);
        }
        12 => {
            host.take();
            state.record.net_update = 1;
            return done(state);
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(record: NpcRecord, input: NpcAiInput, mut host: impl FnMut(&NpcCommand, &mut NpcRecord) -> NpcHostResult) -> (NpcRecord, Vec<(u16, i32)>) {
        let ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(5);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 106, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push((c.kind, c.ints[0]));
            assert!(out.len() < 32);
            let h = host(&c, &mut state.record);
            c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    fn gate() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 549, ai_style: 106, width: 130, height: 160, scale: 1.0, life: 1, life_max: 1, ..NpcRecord::default() }
    }

    #[test]
    fn opening_tick_counts_and_spawns_on_the_lane_rate() {
        let mut g = gate();
        g.ai[0] = 59.0;
        let (r, cs) = run(g, NpcAiInput::default(), |c, _| NpcHostResult { int_value: if c.ints[0] == S_DD2_STATE { 60 } else { 0 }, ..NpcHostResult::default() });
        assert_eq!(
            cs,
            vec![(NPC_CMD_PRESENTATION, P_LIGHT), (NPC_CMD_PRESENTATION, P_OPEN_SOUND), (NPC_CMD_SERVICE, S_DD2_STATE), (NPC_CMD_SERVICE, S_SPAWN_FROM_GATE)]
        );
        assert_eq!({ r.ai }[0], 60.0);
        assert_eq!({ r.local_ai }[0], 1.0);
        assert_eq!({ r.net_update }, 1);
    }

    #[test]
    fn full_charge_without_548_starts_the_fade_and_the_fade_kills() {
        let mut g = gate();
        g.local_ai[0] = 180.0;
        g.alpha = 255;
        let (r, cs) = run(g, NpcAiInput::default(), |c, _| NpcHostResult { int_value: if c.ints[0] == S_DD2_STATE { 60 } else { 0 }, bool_value: 0, ..NpcHostResult::default() });
        assert_eq!(cs.last(), Some(&(NPC_CMD_SERVICE, S_ANY_548)));
        assert_eq!(({ r.ai }[1], { r.ai }[0], r.dont_take_damage), (1.0, 0.0, 1));
        let mut g = r;
        g.ai[0] = 549.0;
        let (r, cs) = run(g, NpcAiInput::default(), |_, _| NpcHostResult::default());
        assert_eq!(cs, vec![(NPC_CMD_PRESENTATION, P_FADE_LOOP), (NPC_CMD_SERVICE, S_CHECK_DEAD)]);
        assert_eq!(({ r.life }, r.dont_take_damage, r.net_update), (0, 0, 1));
        assert!(({ r.scale } - (1.0 - 0.95 * 0.5)).abs() < 1e-6);
    }
}
