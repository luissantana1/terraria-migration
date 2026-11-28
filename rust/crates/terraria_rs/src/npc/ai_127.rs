//! NPC AI style 127, `NPC.AI_127_Pal` (pristine NPC.cs ~43411): the caged pals (695 Cattiva, 696 Foxparks).
//!
//! Phases:
//!   0  TargetClosest; on the server/single player the one-time spawn (service 12700) -> 1, else 1 inline.
//!   1  `ai[0] == 0`: the TryUnpackNPC check (service 12701) -> 2, else 2 inline.
//!   2  `ai[0] == 1` distance check, the pain sound (`Next(600, 1800)` natively, presentation 12700) -> 3.
//!   3  `ai[0] == 2`: the joy sound (presentation 12701) -> 4.
//!   4  the 120-tick reward (service 12702) -> 5, which dies; else the light (presentation 12702) -> 6.
//!   6  velocity damping, done.
//!
//! Ids:
//!   presentation 12700  `soundDelay` pain sound (PalCattivaPain / PalFoxparksPain at Center, by type).
//!   presentation 12701  joy sound (PalCattivaJoy / PalFoxparksJoy at Center, by type).
//!   presentation 12702  type 696 `Lighting.AddLight(Center, 0.5, 0.3, 0.1)`.
//!   service 12700       `CultistRitual.CheckFloor2` + the two NewNPC(111) spawns (ai[1], ai[2]); on a failed floor
//!                       `life = 0; HitEffect(); active = false`. bool_value = 1 when the NPC lives on.
//!   service 12701       bool_value = both `AI_127_Pal_TryUnpackNPC(ai[1])` and `(ai[2])` are null (fresh lookups, so
//!                       NPCs spawned this tick count).
//!   service 12702       `AI_127_Pal_GiveRewerd` (Item.NewItem 5663 / 5664 at Center).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_PAIN: i32 = npc_family_id(127, 0);
pub const P_JOY: i32 = npc_family_id(127, 1);
pub const P_LIGHT: i32 = npc_family_id(127, 2);
pub const S_SPAWN: i32 = npc_family_id(127, 0);
pub const S_UNPACK: i32 = npc_family_id(127, 1);
pub const S_REWARD: i32 = npc_family_id(127, 2);

/// `NPC.activeTime`.
const ACTIVE_TIME: i32 = 750;

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn cmd(kind: u16, id: i32) -> NpcCommand {
    let mut c = NpcCommand::new(kind);
    c.ints[0] = id;
    c
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = 99;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == 0) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let server = state.input.net_mode != 1;
    let mut phase = state.phase;
    loop {
        match phase {
            0 => {
                target_closest(&mut state.record, ctx, true)?;
                let r = &mut state.record;
                r.sprite_direction = -r.direction;
                if server && r.local_ai[0] == 0.0 {
                    r.local_ai[0] = 1.0;
                    return wait(state, 1, cmd(NPC_CMD_SERVICE, S_SPAWN));
                }
                phase = 10;
            }
            1 => {
                let h = host.ok_or(NPC_ERR_BAD_STATE)?;
                if h.bool_value == 0 {
                    return done(state);
                }
                state.record.net_update = 1;
                phase = 10;
            }
            10 => {
                if server && state.record.ai[0] == 0.0 {
                    return wait(state, 2, cmd(NPC_CMD_SERVICE, S_UNPACK));
                }
                phase = 11;
            }
            2 => {
                let h = host.ok_or(NPC_ERR_BAD_STATE)?;
                let r = &mut state.record;
                if h.bool_value != 0 {
                    r.ai[0] = 1.0;
                    r.net_update = 1;
                } else {
                    r.time_left = ACTIVE_TIME;
                }
                phase = 11;
            }
            11 => {
                if server && state.record.ai[0] == 1.0 {
                    let p = ctx.player(state.record.target).ok_or(NPC_ERR_TABLE)?;
                    let (cx, cy) = state.record.center();
                    let (px, py) = p.center();
                    let (dx, dy) = (cx - px, cy - py);
                    let dist = ((dx * dx + dy * dy) as f64).sqrt() as f32;
                    if dist < 100.0 {
                        let r = &mut state.record;
                        r.ai[0] = 2.0;
                        r.ai[1] = 0.0;
                        r.ai[2] = 0.0;
                        r.net_update = 1;
                    }
                }
                if state.record.ai[0] == 0.0 && state.record.sound_delay == 0 {
                    state.record.sound_delay = rng.next_range(600, 1800).map_err(|_| NPC_ERR_RNG)?;
                    let t = state.record.npc_type;
                    if t == 695 || t == 696 {
                        return wait(state, 3, cmd(NPC_CMD_PRESENTATION, P_PAIN));
                    }
                }
                phase = 3;
            }
            3 => {
                if state.record.ai[0] == 2.0 {
                    if state.record.sound_delay != -2 {
                        state.record.sound_delay = -2;
                        let t = state.record.npc_type;
                        if t == 695 || t == 696 {
                            return wait(state, 4, cmd(NPC_CMD_PRESENTATION, P_JOY));
                        }
                    }
                }
                phase = 4;
            }
            4 => {
                if state.record.ai[0] == 2.0 {
                    state.record.ai[1] += 1.0;
                    if state.record.ai[1] >= 120.0 {
                        if server {
                            return wait(state, 5, cmd(NPC_CMD_SERVICE, S_REWARD));
                        }
                        phase = 5;
                        continue;
                    }
                }
                if state.record.npc_type == 696 {
                    return wait(state, 6, cmd(NPC_CMD_PRESENTATION, P_LIGHT));
                }
                phase = 6;
            }
            5 => {
                let r = &mut state.record;
                r.life = 0;
                r.active = 0;
                return done(state);
            }
            6 => {
                let r = &mut state.record;
                r.velocity_x *= 0.93;
                if (r.velocity_x as f64) > -0.1 && (r.velocity_x as f64) < 0.1 {
                    r.velocity_x = 0.0;
                }
                return done(state);
            }
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> (Vec<NpcPlayer>, Vec<NpcPeer>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, index: 0, position_x: 1050.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        (ps, vec![NpcPeer::default(); NPC_SLOTS])
    }

    fn pal(ty: i32) -> NpcRecord {
        NpcRecord { active: 1, npc_type: ty, ai_style: 127, position_x: 1000.0, position_y: 1000.0, width: 30, height: 30, direction: 1, target: 0, life: 100, life_max: 100, velocity_x: 0.5, ..NpcRecord::default() }
    }

    fn run(record: NpcRecord, mut answer: impl FnMut(&NpcCommand) -> NpcHostResult) -> (NpcRecord, Vec<(u16, i32)>) {
        let (ps, ns) = tables();
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(3);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 127, input, record, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push((c.kind, c.ints[0]));
            assert!(out.len() < 10);
            let h = answer(&c);
            c = advance(&mut state, Some(&h), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    #[test]
    fn first_tick_spawns_and_waits() {
        let (r, cs) = run(pal(696), |c| NpcHostResult { bool_value: (c.ints[0] == S_SPAWN) as u8, ..NpcHostResult::default() });
        assert_eq!(cs, vec![(NPC_CMD_SERVICE, S_SPAWN), (NPC_CMD_SERVICE, S_UNPACK), (NPC_CMD_PRESENTATION, P_PAIN), (NPC_CMD_PRESENTATION, P_LIGHT)]);
        assert_eq!({ r.time_left }, ACTIVE_TIME);
        assert!((600..1800).contains(&{ r.sound_delay }));
        assert_eq!({ r.sprite_direction }, -1);
        assert_eq!({ r.velocity_x }, 0.5 * 0.93);
    }

    #[test]
    fn failed_floor_kills() {
        let (_, cs) = run(pal(695), |_| NpcHostResult::default());
        assert_eq!(cs, vec![(NPC_CMD_SERVICE, S_SPAWN)]);
    }

    #[test]
    fn freed_pal_rewards_after_120() {
        let mut p = pal(695);
        p.local_ai[0] = 1.0;
        p.ai = [2.0, 119.0, 0.0, 0.0];
        p.sound_delay = -2;
        let (r, cs) = run(p, |_| NpcHostResult::default());
        assert_eq!(cs, vec![(NPC_CMD_SERVICE, S_REWARD)]);
        assert_eq!(({ r.life }, { r.active }), (0, 0));
    }

    #[test]
    fn near_player_frees() {
        let mut p = pal(695);
        p.local_ai[0] = 1.0;
        p.ai[0] = 1.0;
        let (r, cs) = run(p, |_| NpcHostResult::default());
        assert_eq!(cs, vec![(NPC_CMD_PRESENTATION, P_JOY)]);
        assert_eq!({ r.ai }[0], 2.0);
        assert_eq!({ r.ai }[1], 1.0);
    }
}
