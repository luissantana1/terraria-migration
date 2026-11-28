//! NPC AI style 0 (N28-004): the inline `aiStyle == 0` block of `NPC.AI()` (pristine NPC.cs 19878): bound town NPCs
//! and the other "no AI" NPCs (they face the closest player and coast to a stop); the sleeping angler (376) and the bound
//! golfer (579) float in water.
//!
//! Phases:
//!   0  start: `homeless` for `NPCID.Sets.BoundTownNPCs`; on a server/single player a bound NPC that can transform asks
//!      the host to run the `talkNPC` loop (service 50) -> 1, else straight to 1.
//!   1  after the transform (the type may have changed): targeting, then for 376/579 the water probe (service 51) -> 2,
//!      or the ground slow-down and done.
//!   2  water movement with the probe's answer; done.
//!
//! Ids (style 0's block is 0..=99, but 0..=49 is the shared block, so style 0 uses 50..):
//!   service 50  bound transform: for every active player talking to this NPC, `AI_000_TransformBoundNPC(i, to)`.
//!   service 51  water probe: int_value bit 0 = `wet || Main.tile[(int)(Center.X / 16f), (int)(position.Y - 4f) / 16]
//!               .liquid > 0`, bit 1 = the 12-tile `WorldGen.SolidTile` scan towards the world centre found a tile (only
//!               computed when bit 0 is set).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const SERVICE_BOUND_TRANSFORM: i32 = npc_family_id(0, 50);
pub const SERVICE_WATER_PROBE: i32 = npc_family_id(0, 51);

/// `NPCID.Sets.BoundTownNPCs`.
const BOUND_TOWN_NPCS: [i32; 10] = [105, 123, 106, 685, 686, 687, 354, 376, 579, 589];
/// The bound types with an `AI_000_TransformBoundNPC` arm.
const TRANSFORMS: [i32; 7] = [589, 105, 106, 123, 354, 376, 579];

fn service(id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
    c.ints[0] = id;
    c
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = 99;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let r = &mut state.record;
            let t = r.npc_type;
            if t >= 0 && BOUND_TOWN_NPCS.contains(&t) {
                r.homeless = 1;
            }
            if ctx.input.net_mode != 1 && TRANSFORMS.contains(&t) {
                return wait(state, 1, service(SERVICE_BOUND_TRANSFORM));
            }
            after_transform(state, ctx)
        }
        (1, Some(h)) => {
            if h.status != 0 {
                return Err(NPC_ERR_BAD_HOST);
            }
            after_transform(state, ctx)
        }
        (2, Some(h)) => {
            if h.status != 0 {
                return Err(NPC_ERR_BAD_HOST);
            }
            water(state, h.int_value);
            done(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn after_transform(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let t = state.record.npc_type;
    let floats = t == 376 || t == 579;
    if !floats {
        target_closest(&mut state.record, ctx, true)?;
        state.record.sprite_direction = state.record.direction;
        slow_down(&mut state.record, 0.1);
        return done(state);
    }
    wait(state, 2, service(SERVICE_WATER_PROBE))
}

fn slow_down(r: &mut NpcRecord, limit: f64) {
    r.velocity_x *= 0.93f32;
    if (r.velocity_x as f64) > -limit && (r.velocity_x as f64) < limit {
        r.velocity_x = 0.0;
    }
}

/// The 376/579 branch after the probe (bit 0: in water, bit 1: solid tiles ahead).
fn water(state: &mut NpcAiState, probe: i32) {
    let max_tiles_x = state.input.max_tiles_x;
    let r = &mut state.record;
    if probe & 1 == 0 {
        slow_down(r, 0.1);
        return;
    }
    r.velocity_y = -0.4;
    let mut num = 1i32;
    let (cx, _) = r.center();
    if cx / 16.0 > (max_tiles_x / 2) as f32 {
        num = -1;
    }
    let mut flag = probe & 2 != 0;
    if r.npc_type == 579 {
        flag = true;
    }
    if flag {
        r.velocity_x *= 0.99f32;
        if (r.velocity_x as f64) > -0.01 && (r.velocity_x as f64) < 0.01 {
            r.velocity_x = 0.0;
        }
        return;
    }
    r.velocity_x += num as f32 * 0.01f32;
    if r.velocity_x > 0.2 {
        r.velocity_x *= 0.95f32;
    }
    if r.velocity_x < -0.2 {
        r.velocity_x *= 0.95f32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_start(r: NpcRecord, input: NpcAiInput) -> (NpcAiState, NpcCommand) {
        let ps = vec![NpcPlayer { active: 1, width: 20, height: 42, tank_pet: -1, position_x: 50.0, ..NpcPlayer::default() }; PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 0, input, record: r, ..NpcAiState::default() };
        let mut rng = UnifiedRandom::new(1);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        (state, c)
    }

    #[test]
    fn plain_style0_faces_the_player_and_stops() {
        let r = NpcRecord { active: 1, npc_type: 22, width: 18, height: 40, position_x: 500.0, velocity_x: 0.1, ..NpcRecord::default() };
        let (state, c) = run_start(r, NpcAiInput { net_mode: 2, ..NpcAiInput::default() });
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        assert_eq!({ state.record.velocity_x }, 0.0);
        assert_eq!({ state.record.sprite_direction }, -1);
    }

    #[test]
    fn bound_npc_asks_for_the_transform_then_finishes() {
        let r = NpcRecord { active: 1, npc_type: 105, width: 18, height: 40, velocity_x: 3.0, ..NpcRecord::default() };
        let (mut state, c) = run_start(r, NpcAiInput { net_mode: 2, ..NpcAiInput::default() });
        assert_eq!(({ c.kind }, { c.ints }[0]), (NPC_CMD_SERVICE, SERVICE_BOUND_TRANSFORM));
        assert_eq!({ state.record.homeless }, 1);
        let ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let h = NpcHostResult::default();
        let mut rng = UnifiedRandom::new(1);
        let c = advance(&mut state, Some(&h), &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, NPC_CMD_DONE);
        assert_eq!({ state.record.velocity_x }, 3.0f32 * 0.93);
    }

    #[test]
    fn bound_angler_floats_in_water() {
        let r = NpcRecord { active: 1, npc_type: 376, width: 18, height: 40, position_x: 100.0, ..NpcRecord::default() };
        let (mut state, c) = run_start(r, NpcAiInput { net_mode: 1, max_tiles_x: 4200, ..NpcAiInput::default() });
        assert_eq!({ c.ints }[0], SERVICE_WATER_PROBE, "a client skips the transform");
        let ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = state.input;
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let h = NpcHostResult { int_value: 1, ..NpcHostResult::default() };
        let mut rng = UnifiedRandom::new(1);
        assert_eq!({ advance(&mut state, Some(&h), &ctx, &mut rng).unwrap().kind }, NPC_CMD_DONE);
        assert_eq!({ state.record.velocity_y }, -0.4);
        assert_eq!({ state.record.velocity_x }, 0.01);
    }
}
