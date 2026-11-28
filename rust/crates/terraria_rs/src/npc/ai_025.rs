//! NPC AI style 25: mimics (pristine NPC.cs, the `aiStyle == 25` block of `AI()`, line 25703): 85 and the biome
//! variants, 341 present mimic (calm outside the Frost Moon), 629 ice mimic.
//!
//! Phases:
//!   0  type 341 asks `Main.snowMoon` (service 2500) -> 1.
//!   1  the whole block natively (layer pick, wake test, hop timer); done.
//!
//! Ids (style 25 block):
//!   service 2500  `Main.snowMoon` -> bool_value.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_SNOW_MOON: i32 = npc_family_id(25, 0);

const PH_START: u16 = 0;
const PH_BODY: u16 = 1;
const PH_DONE: u16 = 99;

fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0 + a.2 && a.0 < b.0 + b.2 && b.1 < a.1 + a.3 && a.1 < b.1 + b.3
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    let _ = rng;
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    match (state.phase, host) {
        (PH_START, None) => {
            if state.record.npc_type == 341 {
                state.phase = PH_BODY;
                state.waiting = NPC_CMD_SERVICE;
                let mut c = NpcCommand::new(NPC_CMD_SERVICE);
                c.ints[0] = S_SNOW_MOON;
                return Ok(c);
            }
            body(state, ctx, false)?;
        }
        (PH_BODY, Some(h)) => {
            if h.status != 0 {
                return Err(NPC_ERR_BAD_HOST);
            }
            body(state, ctx, h.bool_value != 0)?;
        }
        _ => return Err(NPC_ERR_BAD_STATE),
    }
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

fn body(state: &mut NpcAiState, ctx: &NpcContext, snow_moon: bool) -> Result<(), i32> {
    let input = state.input;
    let r = &mut state.record;
    let flag40 = r.npc_type == 341 && !snow_moon;
    if r.ai[3] == 0.0 {
        r.position_x += 8.0;
        if r.position_y / 16.0 > (input.max_tiles_y - 200) as f32 {
            r.ai[3] = 3.0;
        } else if ((r.position_y / 16.0) as f64) > input.world_surface {
            target_closest(r, ctx, true)?;
            r.ai[3] = 2.0;
        } else {
            r.ai[3] = 1.0;
        }
    }
    if r.npc_type == 341 || r.npc_type == 629 {
        r.ai[3] = 1.0;
    }
    if r.ai[0] == 0.0 {
        if !flag40 {
            target_closest(r, ctx, true)?;
        }
        if input.net_mode == 1 {
            return Ok(());
        }
        if r.velocity_x != 0.0 || r.velocity_y < 0.0 || (r.velocity_y as f64) > 0.3 {
            r.ai[0] = 1.0;
            r.net_update = 1;
            return Ok(());
        }
        // `Main.player[255]` (a server with no players) is the inactive dummy player at the origin.
        let dummy = NpcPlayer { width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, index: 255, ..NpcPlayer::default() };
        let p = match ctx.player(r.target) { Some(p) => p, None if r.target == 255 => &dummy, None => return Err(NPC_ERR_TABLE) };
        let pr = (p.position_x as i32, p.position_y as i32, p.width, p.height);
        let me = (r.position_x as i32 - 100, r.position_y as i32 - 100, r.width + 200, r.height + 200);
        if intersects(me, pr) || r.life < r.life_max {
            r.ai[0] = 1.0;
            r.net_update = 1;
        }
    } else if r.velocity_y == 0.0 {
        r.ai[2] += 1.0;
        let num361 = if r.ai[1] == 0.0 { 12 } else { 20 };
        if r.ai[2] < num361 as f32 {
            r.velocity_x *= 0.9;
            return Ok(());
        }
        r.ai[2] = 0.0;
        if !flag40 {
            target_closest(r, ctx, true)?;
        }
        if r.direction == 0 {
            r.direction = -1;
        }
        r.sprite_direction = r.direction;
        r.ai[1] += 1.0;
        if r.ai[1] == 2.0 {
            r.velocity_x = r.direction as f32 * 2.5;
            r.velocity_y = -8.0;
            r.ai[1] = 0.0;
        } else {
            r.velocity_x = r.direction as f32 * 3.5;
            r.velocity_y = -4.0;
        }
        r.net_update = 1;
    } else if r.direction == 1 && r.velocity_x < 1.0 {
        r.velocity_x += 0.1;
    } else if r.direction == -1 && r.velocity_x > -1.0 {
        r.velocity_x -= 0.1;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 4000.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn mimic(ty: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: ty, ai_style: 25, position_x: 1000.0, position_y: 1000.0, width: 24, height: 24, direction: 1, target: 0, life: 500, life_max: 500, ..NpcRecord::default() }
    }

    fn run(record: NpcRecord, input: NpcAiInput, snow: bool) -> (NpcRecord, usize) {
        let (ps, ns) = tables();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 25, input, record, ..NpcAiState::default() };
        let mut n = 0;
        let mut c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        while c.kind != NPC_CMD_DONE {
            assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_SERVICE, S_SNOW_MOON));
            n += 1;
            let h = NpcHostResult { bool_value: snow as u8, ..NpcHostResult::default() };
            c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        }
        (state.record, n)
    }

    #[test]
    fn first_tick_picks_the_layer_and_wakes_when_hurt() {
        let input = NpcAiInput { max_tiles_y: 1200, world_surface: 300.0, ..NpcAiInput::default() };
        let (r, n) = run(mimic(85), input, false);
        assert_eq!(n, 0);
        assert_eq!({ r.position_x }, 1008.0);
        assert_eq!(({ r.ai }[3], { r.ai }[0]), (1.0, 0.0));
        let mut m = mimic(85);
        m.life = 499;
        let (r, _) = run(m, input, false);
        assert_eq!({ r.ai }[0], 1.0);
    }

    #[test]
    fn awake_mimic_hops_and_present_mimic_asks_for_the_moon() {
        let mut m = mimic(85);
        m.ai = [1.0, 1.0, 19.0, 1.0];
        m.target = 0;
        let (r, _) = run(m, NpcAiInput::default(), false);
        assert_eq!(({ r.velocity_x }, { r.velocity_y }, { r.ai }[1]), (2.5, -8.0, 0.0));
        let mut p = mimic(341);
        p.ai[3] = 1.0;
        let (_, n) = run(p, NpcAiInput::default(), true);
        assert_eq!(n, 1);
    }
}
