//! NPC AI style 124, `NPC.AI_124_ElderSlimeChest` (pristine NPC.cs 44176): fall at 0.2 per tick. Fully native, no host
//! commands.

use super::ai_015::kit::*;
use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    drive(state, host, ctx, rng, step)
}

fn step(state: &mut NpcAiState, _host: &mut Option<NpcHostResult>, _ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<Option<NpcCommand>, i32> {
    match state.phase {
        0 => {
            state.record.velocity_y += 0.2;
            finish(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls() {
        let ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 124, ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(1);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        assert_eq!({ state.record.velocity_y }, 0.2);
    }
}
