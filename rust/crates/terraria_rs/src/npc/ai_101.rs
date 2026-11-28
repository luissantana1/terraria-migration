//! NPC AI style 101 (pristine NPC.cs 40502, the `aiStyle == 101` block of `AI()`): the Lunatic Cultist's Ancient Doom
//! (523): it grows over 120 ticks (faster when the cultist `ai[0]` is hurt), and at 420 bursts into four Ancient Doom
//! projectiles (593) and dies.
//!
//! Phases:
//!   0  growth, scale/alpha, the swirl dust (presentation 10100) -> 1.
//!   1  the spin locals, the burst (SPAWN_PROJECTILE 593, extra[0] = next shot) -> 1 ... -> 2; or the death -> 2.
//!   2  death: HitEffect(0, 9999) (service 10100) -> 3.
//!   3  `active = false`; done.
//!
//! Ids:
//!   presentation 10100  the three `Main.rand.Next(6) == 0` dust blocks (dusts 27, 240, 240; all draws in C#).
//!   service 10100       `HitEffect(i1, f0)`.
//!
//! The cultist's row is read from the peer table: its type, life and lifeMax only change from damage, which lands
//! outside the NPC loop.

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_DUST: i32 = npc_family_id(101, 0);
pub const S_HIT_EFFECT: i32 = npc_family_id(101, 0);

const PH_START: u16 = 0;
const PH_BURST: u16 = 1;
const PH_DEATH: u16 = 2;
const PH_KILL: u16 = 3;
const PH_DONE: u16 = 4;

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, _rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let mut phase = state.phase;
    loop {
        match phase {
            PH_START => {
                let r = &mut state.record;
                let owner = r.ai[0] as i32;
                // `Main.npc[(int)ai[0]]` past the array throws in pristine; 200 is the inactive dummy.
                if !(0..=200).contains(&owner) {
                    return Err(NPC_ERR_BAD_STATE);
                }
                let cultist = ctx.npc(owner).copied().unwrap_or_default();
                let mut dead = !(r.ai[1] >= 0.0) || cultist.active == 0;
                let mut rate = 1;
                if cultist.npc_type == 439 {
                    if cultist.life < cultist.life_max / 2 {
                        rate = 2;
                    }
                    if cultist.life < cultist.life_max / 4 {
                        rate = 3;
                    }
                } else {
                    dead = true;
                }
                r.ai[1] += rate as f32;
                let t = (r.ai[1] / 120.0).clamp(0.0, 1.0);
                let (cx, cy) = r.center();
                r.position_x = cx;
                r.position_y = cy;
                r.scale = 0.0 + (1.0 - 0.0) * t;
                r.position_x -= r.width as f32 / 2.0;
                r.position_y -= r.height as f32 / 2.0;
                r.alpha = (255.0 - t * 255.0) as i32;
                state.extra[1] = dead as i32;
                let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
                c.ints[0] = P_DUST;
                return wait(state, PH_BURST, c);
            }
            PH_BURST => {
                let r = &mut state.record;
                if state.extra[0] == 0 {
                    r.local_ai[0] += std::f32::consts::PI / 60.0;
                    let rad = (r.ai[1] * (std::f32::consts::PI * 2.0) / 60.0) as f64;
                    let (_, y) = rotated_by(0.0, 1.0, rad);
                    r.local_ai[1] = 0.25 + y * 0.25;
                    if r.ai[1] >= 420.0 {
                        state.extra[1] = 1;
                        if state.input.net_mode != 1 {
                            state.extra[0] = 1;
                        }
                    }
                }
                let shot = state.extra[0];
                if (1..=4).contains(&shot) {
                    state.extra[0] += 1;
                    let rad = (std::f32::consts::PI / 2.0 * (shot - 1) as f32) as f64;
                    let (vx, vy) = rotated_by(0.0, -4.0, rad);
                    let (cx, cy) = r.center();
                    let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
                    c.floats[0] = cx;
                    c.floats[1] = cy;
                    c.floats[2] = vx;
                    c.floats[3] = vy;
                    c.ints[0] = 593;
                    c.ints[1] = r.damage;
                    c.ints[2] = state.input.my_player;
                    return wait(state, PH_BURST, c);
                }
                phase = PH_DEATH;
            }
            PH_DEATH => {
                if state.extra[1] != 0 {
                    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
                    c.ints[0] = S_HIT_EFFECT;
                    c.ints[1] = 0;
                    c.floats[0] = 9999.0;
                    return wait(state, PH_KILL, c);
                }
                phase = PH_DONE;
            }
            PH_KILL => {
                state.record.active = 0;
                phase = PH_DONE;
            }
            PH_DONE => {
                state.phase = PH_DONE;
                state.waiting = NPC_CMD_DONE;
                return Ok(NpcCommand::new(NPC_CMD_DONE));
            }
            _ => return Err(NPC_ERR_BAD_STATE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(r: NpcRecord, cultist_life: i32) -> (NpcRecord, Vec<NpcCommand>) {
        let ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        let mut ns = vec![NpcPeer::default(); NPC_SLOTS];
        ns[2] = NpcPeer { active: 1, npc_type: 439, life: cultist_life, life_max: 1000, ..NpcPeer::default() };
        let input = NpcAiInput::default();
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(1);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 101, input, record: r, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 10);
            c = advance(&mut state, Some(&NpcHostResult::default()), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    fn doom() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 523, ai_style: 101, position_x: 100.0, position_y: 100.0, width: 40, height: 40, damage: 60, ai: [2.0, 0.0, 0.0, 0.0], ..NpcRecord::default() }
    }

    #[test]
    fn grows_faster_when_the_cultist_is_hurt() {
        let (r, cs) = run(doom(), 200);
        assert_eq!(cs.iter().map(|c| c.ints[0]).collect::<Vec<_>>(), vec![P_DUST]);
        assert_eq!({ r.ai }[1], 3.0);
        assert_eq!({ r.scale }, 3.0 / 120.0);
        assert_eq!(({ r.position_x }, { r.alpha }), (100.0, 248));
    }

    #[test]
    fn bursts_into_four_and_dies() {
        let mut d = doom();
        d.ai[1] = 419.0;
        let (r, cs) = run(d, 1000);
        let kinds: Vec<_> = cs.iter().map(|c| (c.kind, c.ints[0])).collect();
        assert_eq!(kinds.len(), 6);
        assert_eq!(kinds[1..5], [(NPC_CMD_SPAWN_PROJECTILE, 593); 4]);
        assert_eq!(kinds[5], (NPC_CMD_SERVICE, S_HIT_EFFECT));
        assert!(({ cs[2].floats }[2] - 4.0).abs() < 1e-5, "second shot points right");
        assert_eq!({ r.active }, 0);
    }
}
