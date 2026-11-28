//! NPC AI style 104 (pristine NPC.cs 41166): `active = false`, a plain field write. One phase, no host ids.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, _ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_some() || state.phase != 0 {
        return Err(NPC_ERR_BAD_STATE);
    }
    state.record.active = 0;
    state.phase = 99;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deactivates() {
        let ps = vec![NpcPlayer::default(); PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 104, record: NpcRecord { active: 1, ..NpcRecord::default() }, ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(1);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        assert_eq!({ state.record.active }, 0);
    }
}
