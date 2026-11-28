//! NPC AI style 38: the snowman gangsters (pristine NPC.cs, `aiStyle == 38` block of `AI()`, ~29197): Mister Stabby
//! (144), Snowman Gangsta (143) and Snow Balla (145).
//!
//! Phases:
//!   0  the whole block natively up to the first host call: type 143's 120-tick shot (service 3800) -> 1, or type
//!      145's `ai[2] == 8` shot (service 3801) -> 2; otherwise the tail and done.
//!   1  after the 143 shot: `netUpdate`, then the type branches (which may still yield the 145 shot -> 2) and the tail.
//!   2  after the 145 shot: `netUpdate`, the tail, done.
//!
//! Ids:
//!   service 3800  type 143: `NewProjectile(110)` at (f0, f1) with speed (f2, 0), damage 25, then `ai[0] = 2`,
//!                 `timeLeft = 300`, `friendly = false`, `SendData(27)`.
//!   service 3801  type 145: the `ai[2] == 8` snowball (projectile 109, damage 35) verbatim, aimed at
//!                 `Main.player[target]`, with the same post-spawn writes and `SendData(27)`.
//! No native draws. A target outside the player table (255) counts as an inactive player (Main.player[255] is the
//! server dummy).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const S_SHOT_143: i32 = npc_family_id(38, 0);
pub const S_SHOT_145: i32 = npc_family_id(38, 1);

const PH_START: u16 = 0;
const PH_AFTER_143: u16 = 1;
const PH_AFTER_145: u16 = 2;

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

/// `NPC.AI_GlobalFiringDistanceCheck`: the shooter inside the max world view (1920 x 1200) centred on the target
/// (`ToPoint` truncates), shrunk by 50 on every side.
pub(crate) fn firing_distance_ok(shoot: (f32, f32), target: (f32, f32)) -> bool {
    let (tx, ty) = (target.0 as i32, target.1 as i32);
    let (x, y, w, h) = (tx - 1920 / 2 + 50, ty - 1200 / 2 + 50, 1920 - 100, 1200 - 100);
    let (px, py) = (shoot.0 as i32, shoot.1 as i32);
    x <= px && px < x + w && y <= py && py < y + h
}

fn target_in_range(r: &NpcRecord, ctx: &NpcContext) -> bool {
    match ctx.player(r.target) {
        Some(p) => p.active != 0 && p.dead == 0 && firing_distance_ok(r.center(), p.center()),
        None => false,
    }
}

fn speeds(t: i32) -> (f32, f32) {
    match t {
        143 => (3.0, 0.7),
        145 => (3.5, 0.8),
        _ => (4.0, 1.0),
    }
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let input = state.input;
    match state.phase {
        PH_START => {
            let r = &mut state.record;
            if r.npc_type == 143 {
                r.ai[2] += 1.0;
                if r.confused != 0 {
                    r.ai[2] = 0.0;
                }
                if r.ai[2] >= 120.0 {
                    r.ai[2] = 0.0;
                    let flag43 = target_in_range(r, ctx);
                    if input.net_mode != 1 && flag43 {
                        let x = r.position_x + r.width as f32 * 0.5 - (r.direction * 12) as f32;
                        let y = r.position_y + r.height as f32 * 0.5;
                        let mut c = NpcCommand::new(NPC_CMD_SERVICE);
                        c.ints[0] = S_SHOT_143;
                        c.floats[0] = x;
                        c.floats[1] = y;
                        c.floats[2] = (12 * r.sprite_direction) as f32;
                        return wait(state, PH_AFTER_143, c);
                    }
                }
            }
            branches(state, ctx)
        }
        PH_AFTER_143 => {
            state.record.net_update = 1;
            branches(state, ctx)
        }
        PH_AFTER_145 => {
            state.record.net_update = 1;
            tail(state)
        }
        _ => Err(NPC_ERR_BAD_STATE),
    }
}

fn branches(state: &mut NpcAiState, ctx: &NpcContext) -> Result<NpcCommand, i32> {
    let input = state.input;
    let (_, num587) = speeds(state.record.npc_type);
    let t = state.record.npc_type;
    if t == 144 && state.record.ai[1] >= 3.0 {
        target_closest(&mut state.record, ctx, true)?;
        let r = &mut state.record;
        r.sprite_direction = r.direction;
        if r.velocity_y == 0.0 {
            r.velocity_x *= 0.9;
            r.ai[2] += 1.0;
            if (r.velocity_x as f64) > -0.3 && (r.velocity_x as f64) < 0.3 {
                r.velocity_x = 0.0;
            }
            if input.net_mode != 1 && r.ai[2] >= 200.0 {
                r.ai[2] = 0.0;
                r.ai[1] = 0.0;
                r.net_update = 1;
            }
        }
    } else if t == 145 && state.record.ai[1] >= 3.0 {
        target_closest(&mut state.record, ctx, true)?;
        let flag44 = target_in_range(&state.record, ctx);
        let r = &mut state.record;
        r.sprite_direction = r.direction;
        if r.velocity_y == 0.0 && r.ai[2] == 0.0 && !flag44 {
            r.ai[1] = 0.0;
            r.net_update = 1;
        } else if r.velocity_y == 0.0 {
            r.ai[2] += 1.0;
            r.velocity_x *= 0.9;
            if r.velocity_x > -0.3 && r.velocity_x < 0.3 {
                r.velocity_x = 0.0;
            }
            if input.net_mode != 1 && r.ai[2] >= 16.0 {
                r.ai[2] = 0.0;
                r.ai[1] = 0.0;
                r.net_update = 1;
            }
        }
        if input.net_mode != 1 && r.ai[2] == 8.0 {
            let mut c = NpcCommand::new(NPC_CMD_SERVICE);
            c.ints[0] = S_SHOT_145;
            return wait(state, PH_AFTER_145, c);
        }
    } else {
        let mut retarget = false;
        {
            let r = &mut state.record;
            if r.velocity_y == 0.0 {
                if r.local_ai[2] == r.position_x {
                    r.direction *= -1;
                    r.ai[3] = 60.0;
                    r.net_update = 1;
                }
                r.local_ai[2] = r.position_x;
                retarget = r.ai[3] == 0.0;
            }
        }
        if state.record.velocity_y == 0.0 {
            if retarget {
                target_closest(&mut state.record, ctx, true)?;
            }
            let r = &mut state.record;
            r.ai[0] += 1.0;
            if r.ai[0] > 2.0 {
                r.ai[0] = 0.0;
                r.ai[1] += 1.0;
                r.velocity_y = -8.2;
                r.velocity_x += r.direction as f32 * num587 * 1.1;
            } else {
                r.velocity_y = -6.0;
                r.velocity_x += r.direction as f32 * num587 * 0.9;
            }
            r.sprite_direction = r.direction;
            if r.confused != 0 {
                r.ai[0] = 0.0;
                r.ai[1] = 0.0;
                r.net_update = 1;
            }
        }
        let r = &mut state.record;
        r.velocity_x += r.direction as f32 * num587 * 0.01;
    }
    tail(state)
}

fn tail(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    let (num586, _) = speeds(state.record.npc_type);
    let r = &mut state.record;
    if r.ai[3] > 0.0 {
        r.ai[3] -= 1.0;
    }
    if r.velocity_x > num586 && r.direction > 0 {
        r.velocity_x = num586;
    }
    if r.velocity_x < -num586 && r.direction < 0 {
        r.velocity_x = -num586;
    }
    done(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 1300.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn gangster(ty: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: ty, ai_style: 38, position_x: 1000.0, position_y: 1000.0, width: 34, height: 46, direction: 1, sprite_direction: 1, target: 0, old_target: 0, life: 200, life_max: 200, ..NpcRecord::default() }
    }

    fn run(record: NpcRecord) -> (NpcRecord, Vec<NpcCommand>) {
        let (ps, ns) = tables();
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 38, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 8);
            let h = NpcHostResult { record: state.record, record_changed: 1, ..NpcHostResult::default() };
            state.record = h.record;
            c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    #[test]
    fn grounded_hop_and_cap() {
        let (r, cs) = run(gangster(144));
        assert!(cs.is_empty());
        assert_eq!({ r.velocity_y }, -6.0);
        assert_eq!({ r.ai }[0], 1.0);
        assert!({ r.velocity_x } > 0.0 && { r.velocity_x } <= 4.0);
        assert_eq!({ r.local_ai }[2], 1000.0);
    }

    #[test]
    fn gangsta_shoots_every_120_ticks() {
        let mut g = gangster(143);
        g.ai[2] = 119.0;
        let (r, cs) = run(g);
        assert_eq!(cs.len(), 1);
        assert_eq!(({ cs[0].kind }, { cs[0].ints }[0]), (NPC_CMD_SERVICE, S_SHOT_143));
        assert_eq!({ cs[0].floats }[2], 12.0);
        assert_eq!({ r.ai }[2], 0.0);
        assert_eq!({ r.net_update }, 1);
    }

    #[test]
    fn balla_shoots_on_tick_8() {
        let mut g = gangster(145);
        g.ai = [0.0, 3.0, 7.0, 0.0];
        let (r, cs) = run(g);
        assert_eq!(cs.len(), 1);
        assert_eq!({ cs[0].ints }[0], S_SHOT_145);
        assert_eq!({ r.ai }[2], 8.0);
    }

    #[test]
    fn firing_box() {
        assert!(firing_distance_ok((100.0 + 909.0, 100.0), (100.0, 100.0)));
        assert!(!firing_distance_ok((100.0 + 910.0, 100.0), (100.0, 100.0)));
    }
}
