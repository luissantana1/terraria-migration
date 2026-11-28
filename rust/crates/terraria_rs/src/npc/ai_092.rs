//! NPC AI style 92: the target dummy (pristine NPC.cs, the `aiStyle == 92` block of `AI()`, line 39228), type 488.
//!
//! Phases:
//!   0  the 1-in-20 hit sound pick (both draws native; presentation 9200 sets `HitSound`) -> 1.
//!   1  `defDefense = defense = 0`; off-client: the tile at (ai[0], ai[1]) must be an active 378, the target within
//!      4800 (TargetClosest(false) once); otherwise `life = 0` and the host kill (service 9200); done.
//!
//! Ids (style 92 block):
//!   presentation 9200  `HitSound = SoundID.NPCHit<i1>` (i1 in 15..=17).
//!   service 9200  `HitEffect()`, `active = false`, and `TETrainingDummy.Deactivate` at (ai[0], ai[1]).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_HIT_SOUND: i32 = npc_family_id(92, 0);
pub const S_KILL: i32 = npc_family_id(92, 0);

const PH_START: u16 = 0;
const PH_BODY: u16 = 1;
const PH_KILLED: u16 = 2;
const PH_DONE: u16 = 99;

fn far(r: &NpcRecord, ctx: &NpcContext) -> Result<bool, i32> {
    if r.target == 255 {
        return Ok(true);
    }
    let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
    if p.dead != 0 {
        return Ok(true);
    }
    let (cx, cy) = r.center();
    let (px, py) = p.center();
    let (dx, dy) = (cx - px, cy - py);
    Ok(((dx * dx + dy * dy) as f64).sqrt() as f32 > 4800.0)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    match state.phase {
        PH_START => {
            if rng.next_max(20).map_err(|_| NPC_ERR_RNG)? == 0 {
                let s = rng.next_range(15, 18).map_err(|_| NPC_ERR_RNG)?;
                state.phase = PH_BODY;
                state.waiting = NPC_CMD_PRESENTATION;
                let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
                c.ints[0] = P_HIT_SOUND;
                c.ints[1] = s;
                return Ok(c);
            }
            if let Some(c) = body(state, ctx)? {
                return Ok(c);
            }
        }
        PH_BODY => {
            if let Some(c) = body(state, ctx)? {
                return Ok(c);
            }
        }
        PH_KILLED => {}
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

fn body(state: &mut NpcAiState, ctx: &NpcContext) -> Result<Option<NpcCommand>, i32> {
    let input = state.input;
    let r = &mut state.record;
    r.defense = 0;
    r.def_defense = 0;
    if input.net_mode == 1 {
        return Ok(None);
    }
    let (active, ty) = crate::tile_grid::projectile_tile_active_type(r.ai[0] as i32, r.ai[1] as i32)?;
    let mut flag100 = !active || ty != 378;
    if !flag100 && far(r, ctx)? {
        target_closest(r, ctx, false)?;
        if far(r, ctx)? {
            flag100 = true;
        }
    }
    if flag100 {
        r.life = 0;
        state.phase = PH_KILLED;
        state.waiting = NPC_CMD_SERVICE;
        let mut c = NpcCommand::new(NPC_CMD_SERVICE);
        c.ints[0] = S_KILL;
        return Ok(Some(c));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_dummy_only_draws_and_clears_defense() {
        let ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = NpcAiInput { net_mode: 1, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let record = NpcRecord { active: 1, npc_type: 488, ai_style: 92, defense: 5, def_defense: 5, target: 255, life: 100, life_max: 100, ..NpcRecord::default() };
        // Find a seed whose first Next(20) is 0, to see the hit-sound presentation too.
        let seed = (0..1000).find(|s| UnifiedRandom::new(*s).next_max(20).unwrap() == 0).unwrap();
        let mut reference = UnifiedRandom::new(seed);
        reference.next_max(20).unwrap();
        let expected = reference.next_range(15, 18).unwrap();
        let mut rng = UnifiedRandom::new(seed);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 92, input, record, ..NpcAiState::default() };
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (NPC_CMD_PRESENTATION, P_HIT_SOUND, expected));
        let c = advance(&mut state, Some(&NpcHostResult::default()), &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        assert_eq!(({ state.record.defense }, { state.record.def_defense }), (0, 0));
        assert_eq!(rng.export_state(), reference.export_state());
    }
}
