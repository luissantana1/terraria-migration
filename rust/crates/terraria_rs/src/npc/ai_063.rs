//! NPC AI style 63 (pristine NPC.cs 34324, the `aiStyle == 63` block of `AI()`): the flying skull that keeps its
//! distance from the target (it flees in daylight).
//!
//! Phases: 0 is the whole block (TargetClosest, the aim, the orbit / approach); it never needs the host and ends DONE.
//! No presentation or service ids.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_some() || state.phase != 0 {
        return Err(NPC_ERR_BAD_STATE);
    }
    let input = state.input;
    let r = &mut state.record;
    target_closest(r, ctx, true)?;
    let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    let num1017 = 11.0f32;
    let (cx, cy) = r.center();
    let vx = cx + (r.direction * 20) as f32;
    let vy = cy + 6.0;
    let mut num1018 = p.position_x + p.width as f32 * 0.5 - vx;
    let mut num1019 = p.center().1 - vy;
    let num1020 = ((num1018 * num1018 + num1019 * num1019) as f64).sqrt() as f32;
    let num1021 = num1017 / num1020;
    num1018 *= num1021;
    num1019 *= num1021;
    if input.day_time != 0 {
        num1018 = -num1018;
        num1019 = -num1019;
    }
    r.ai[0] -= 1.0;
    if num1020 < 200.0 || r.ai[0] > 0.0 {
        if num1020 < 200.0 {
            r.ai[0] = 20.0;
        }
        r.direction = if r.velocity_x < 0.0 { -1 } else { 1 };
        r.rotation += r.direction as f32 * 0.3;
    } else {
        r.velocity_x = (r.velocity_x * 50.0 + num1018) / 51.0;
        r.velocity_y = (r.velocity_y * 50.0 + num1019) / 51.0;
        if num1020 < 350.0 {
            r.velocity_x = (r.velocity_x * 10.0 + num1018) / 11.0;
            r.velocity_y = (r.velocity_y * 10.0 + num1019) / 11.0;
        }
        if num1020 < 300.0 {
            r.velocity_x = (r.velocity_x * 7.0 + num1018) / 8.0;
            r.velocity_y = (r.velocity_y * 7.0 + num1019) / 8.0;
        }
        r.rotation = r.velocity_x * 0.15;
    }
    state.phase = 1;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(record: NpcRecord, input: NpcAiInput, px: f32) -> NpcRecord {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: px, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 63, input, record, ..NpcAiState::default() };
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        state.record
    }

    fn skull() -> NpcRecord {
        NpcRecord { active: 1, ai_style: 63, position_x: 1000.0, position_y: 1000.0, width: 30, height: 30, direction: 1, target: 255, old_target: 255, ..NpcRecord::default() }
    }

    #[test]
    fn far_target_is_approached_at_night_and_fled_by_day() {
        let r = run(skull(), NpcAiInput::default(), 1600.0);
        assert!({ r.velocity_x } > 0.0);
        assert_eq!({ r.ai }[0], -1.0);
        let r = run(skull(), NpcAiInput { day_time: 1, ..NpcAiInput::default() }, 1600.0);
        assert!({ r.velocity_x } < 0.0);
    }

    #[test]
    fn near_target_resets_the_timer_and_spins() {
        let r = run(skull(), NpcAiInput::default(), 1050.0);
        assert_eq!({ r.ai }[0], 20.0);
        assert_eq!({ r.rotation }, 0.3);
    }
}
