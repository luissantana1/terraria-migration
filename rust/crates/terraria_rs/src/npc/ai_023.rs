//! NPC AI style 23 (pristine NPC.cs 25398, the `aiStyle == 23` block of `AI()`): the flying weapons (enchanted /
//! cursed / crimson sword: types 83, 84, 179): dash at the target, coast, spin, repeat.
//!
//! Phases:
//!   0  noGravity / noTileCollide, then the light (presentation 2300) -> 1.
//!   1  the rest of the block, natively; done.
//! Ids: presentation 2300 `Lighting.AddLight` at the NPC's centre tile with the colour of its type.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_LIGHT: i32 = npc_family_id(23, 0);

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if let Some(h) = host {
        if h.status != 0 {
            return Err(NPC_ERR_BAD_HOST);
        }
    }
    match (state.phase, host.is_some()) {
        (0, false) => {
            state.record.no_gravity = 1;
            state.record.no_tile_collide = 1;
            state.phase = 1;
            state.waiting = NPC_CMD_PRESENTATION;
            let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
            c.ints[0] = P_LIGHT;
            Ok(c)
        }
        (1, true) => {
            body(&mut state.record, ctx)?;
            state.phase = 2;
            state.waiting = NPC_CMD_DONE;
            Ok(NpcCommand::new(NPC_CMD_DONE))
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn body(r: &mut NpcRecord, ctx: &NpcContext) -> Result<(), i32> {
    let t = r.target;
    if t < 0 || t == 255 || ctx.player(t).ok_or(NPC_ERR_TABLE)?.dead != 0 {
        target_closest(r, ctx, true)?;
    }
    if r.ai[0] == 0.0 {
        let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
        let num346 = 9.0f32;
        let vx = r.position_x + r.width as f32 * 0.5;
        let vy = r.position_y + r.height as f32 * 0.5;
        let mut num347 = p.position_x + (p.width / 2) as f32 - vx;
        let mut num348 = p.position_y + (p.height / 2) as f32 - vy;
        let mut num349 = ((num347 * num347 + num348 * num348) as f64).sqrt() as f32;
        num349 = num346 / num349;
        num347 *= num349;
        num348 *= num349;
        r.velocity_x = num347;
        r.velocity_y = num348;
        r.rotation = to_rotation(r.velocity_x, r.velocity_y) + 0.785;
        r.ai[0] = 1.0;
        r.ai[1] = 0.0;
        r.net_update = 1;
    } else if r.ai[0] == 1.0 {
        if r.just_hit != 0 {
            r.ai[0] = 2.0;
            r.ai[1] = 0.0;
        }
        r.velocity_x *= 0.99;
        r.velocity_y *= 0.99;
        r.ai[1] += 1.0;
        if r.ai[1] >= 100.0 {
            r.net_update = 1;
            r.ai[0] = 2.0;
            r.ai[1] = 0.0;
            r.velocity_x = 0.0;
            r.velocity_y = 0.0;
        } else {
            r.rotation = to_rotation(r.velocity_x, r.velocity_y) + 0.785;
        }
    } else {
        if r.just_hit != 0 {
            r.ai[0] = 2.0;
            r.ai[1] = 0.0;
        }
        r.velocity_x *= 0.96;
        r.velocity_y *= 0.96;
        r.ai[1] += 1.0;
        let mut num351 = r.ai[1] / 120.0;
        num351 = 0.1 + num351 * 0.4;
        r.rotation += num351 * r.direction as f32;
        if r.ai[1] >= 120.0 {
            r.net_update = 1;
            r.ai[0] = 0.0;
            r.ai[1] = 0.0;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(record: NpcRecord) -> (NpcRecord, Vec<NpcCommand>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 1400.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 23, input, record, ..NpcAiState::default() };
        let mut out = vec![];
        let mut c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 8);
            c = advance(&mut state, Some(&NpcHostResult::default()), &ctx, &mut rng).unwrap();
        }
        (state.record, out)
    }

    fn sword() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 83, ai_style: 23, position_x: 1000.0, position_y: 1000.0, width: 40, height: 40, direction: 1, target: 255, old_target: 255, ..NpcRecord::default() }
    }

    #[test]
    fn dash_then_coast_then_spin() {
        let (r, cs) = run(sword());
        assert_eq!(cs.len(), 1);
        assert_eq!({ cs[0].ints }[0], P_LIGHT);
        assert_eq!({ r.ai }[0], 1.0);
        assert!(({ r.velocity_x } - 9.0).abs() < 0.2 && { r.no_gravity } == 1);
        let mut s = r;
        s.ai = [1.0, 99.0, 0.0, 0.0];
        let (r, _) = run(s);
        assert_eq!(({ r.ai }[0], { r.velocity_x }), (2.0, 0.0));
        let mut s = r;
        s.ai = [2.0, 119.0, 0.0, 0.0];
        let (r, _) = run(s);
        assert_eq!({ r.ai }[0], 0.0);
    }
}
