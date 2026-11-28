//! NPC AI style 97 (pristine NPC.cs 39895, the `aiStyle == 97` block of `AI()`): the Nebula Floater (420). It spits
//! three brain-sucker orbs (projectile 574) while it spawns, drifts toward its target, and every 480 ticks teleports
//! next to it (the orbs that are waiting are told to hurry up).
//!
//! Phases:
//!   0  spawn orbs: the `RotatedByRandom` retry loop natively, then SPAWN_PROJECTILE 574 -> 1.
//!   1  the localAI[1] roll, TargetClosest, the dead-target reset, aim, CanHit; the despawn poof (ai[1] == 1:
//!      presentation 9700 -> 2 or straight to 2); movement; the teleport (presentation 9700, move, presentation 9700:
//!      -> 3 -> 4); the teleport search (service 9700) -> 5; done.
//!   2  despawn countdown; done.
//!   3  move to the chosen tile, second poof -> 4.
//!   4  the timer; the search (service 9700) -> 5; done.
//!   5  done after the search (the slow-down counter).
//!
//! Ids:
//!   presentation 9700  `SoundID.Item8` at the Center and 20 x dust 242 (draws in C#).
//!   service 9700       the `ai[0] >= 480` block body after `ai[0] = 0`: `AI_AttemptToFindTeleportSpot` (draws in C#)
//!                      around the target's tile, writes ai[1..3] and hurries the waiting orbs; `netUpdate = true`.
//!
//! Locals across yields: extra[0] = flag107 (slowing down near the target).

use super::*;

/// In production (the route table reads this).
pub const ADMITTED: bool = true;

pub const P_POOF: i32 = npc_family_id(97, 0);
pub const S_TELEPORT: i32 = npc_family_id(97, 0);

const PH_START: u16 = 0;
const PH_MAIN: u16 = 1;
const PH_DESPAWN: u16 = 2;
const PH_TELEPORT_MOVE: u16 = 3;
const PH_TIMER: u16 = 4;
const PH_TAIL: u16 = 5;
const PH_DONE: u16 = 6;

fn wait(state: &mut NpcAiState, phase: u16, c: NpcCommand) -> Result<NpcCommand, i32> {
    state.phase = phase;
    state.waiting = c.kind;
    Ok(c)
}

fn done(state: &mut NpcAiState) -> Result<NpcCommand, i32> {
    state.phase = PH_DONE;
    state.waiting = NPC_CMD_DONE;
    Ok(NpcCommand::new(NPC_CMD_DONE))
}

fn poof() -> NpcCommand {
    let mut c = NpcCommand::new(NPC_CMD_PRESENTATION);
    c.ints[0] = P_POOF;
    c
}

fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

pub fn advance(state: &mut NpcAiState, host: Option<&NpcHostResult>, ctx: &NpcContext, rng: &mut UnifiedRandom) -> Result<NpcCommand, i32> {
    if host.is_none() != (state.phase == PH_START) {
        return Err(NPC_ERR_BAD_STATE);
    }
    if host.is_some_and(|h| h.status != 0) {
        return Err(NPC_ERR_BAD_HOST);
    }
    let net_mode = state.input.net_mode;
    let mut phase = state.phase;
    loop {
        match phase {
            PH_START => {
                let r = &mut state.record;
                if r.local_ai[2] < 180.0 {
                    r.local_ai[2] += 1.0;
                    if net_mode != 1 && r.local_ai[2] % 60.0 == 0.0 {
                        let (mut vx, mut vy) = (0.0f32, 0.0f32);
                        let mut guard = 0;
                        while vx.abs() < 1.5 {
                            guard += 1;
                            if guard > 100_000 {
                                return Err(NPC_ERR_BAD_STATE);
                            }
                            let a = rng.next_double() * 1.5707963705062866;
                            let b = rng.next_double() * 1.5707963705062866;
                            let (x, y) = rotated_by(0.0, 1.0, a - b);
                            vx = x * 4.0;
                            vy = y * 2.5;
                        }
                        let (cx, cy) = r.center();
                        let mut c = NpcCommand::new(NPC_CMD_SPAWN_PROJECTILE);
                        c.floats[0] = cx;
                        c.floats[1] = cy;
                        c.floats[2] = vx;
                        c.floats[3] = vy;
                        c.floats[6] = r.who_am_i as f32;
                        c.ints[0] = 574;
                        c.ints[1] = 0;
                        c.ints[2] = state.input.my_player;
                        return wait(state, PH_MAIN, c);
                    }
                }
                phase = PH_MAIN;
            }
            PH_MAIN => {
                let r = &mut state.record;
                if r.local_ai[1] == 1.0 {
                    r.local_ai[1] = 0.0;
                    if rng.next_max(6).map_err(|_| NPC_ERR_RNG)? == 0 {
                        r.ai[0] = 480.0;
                    }
                }
                target_closest(r, ctx, true)?;
                let p = ctx.player(r.target).ok_or(NPC_ERR_TABLE)?;
                if net_mode != 1 && (p.active == 0 || p.dead != 0) {
                    r.ai = [0.0, 1.0, 0.0, 0.0];
                    r.net_update = 1;
                }
                r.rotation = r.velocity_x.abs() * r.direction as f32 * 0.1;
                r.sprite_direction = -r.direction;
                let (cx, cy) = r.center();
                let (px, py) = p.center();
                let (ox, oy) = (cx + (r.direction * 20) as f32, cy + 6.0);
                let (dx, dy) = (px - ox, py - oy);
                let can_hit = can_hit_points(cx, cy, 1, 1, px, py, 1, 1)?;
                if r.ai[1] == 1.0 {
                    if r.local_ai[3] == 0.0 {
                        r.local_ai[3] = 1.0;
                        r.ai[3] = 3.0;
                        return wait(state, PH_DESPAWN, poof());
                    }
                    phase = PH_DESPAWN;
                    continue;
                }
                let mut slowing = false;
                if length(dx, dy) > 400.0 || !can_hit {
                    let (mut mx, mut my) = (dx, dy);
                    if length(mx, my) > 7.0 {
                        let (nx, ny) = xna_normalize(mx, my);
                        mx = nx * 7.0;
                        my = ny * 7.0;
                    }
                    r.velocity_x = fna_div(r.velocity_x * 29.0 + mx, 30.0);
                    r.velocity_y = fna_div(r.velocity_y * 29.0 + my, 30.0);
                } else {
                    r.velocity_x *= 0.98;
                    r.velocity_y *= 0.98;
                    slowing = true;
                }
                state.extra[0] = slowing as i32;
                if r.ai[2] != 0.0 && r.ai[3] != 0.0 {
                    return wait(state, PH_TELEPORT_MOVE, poof());
                }
                phase = PH_TIMER;
            }
            PH_DESPAWN => {
                let r = &mut state.record;
                r.ai[3] -= 1.0;
                if r.ai[3] <= 0.0 {
                    r.active = 0;
                    r.net_update = 1;
                }
                return done(state);
            }
            PH_TELEPORT_MOVE => {
                let r = &mut state.record;
                let (x, y) = (r.ai[2] * 16.0, r.ai[3] * 16.0);
                r.position_x = x - r.width as f32 / 2.0;
                r.position_y = y - r.height as f32 / 2.0;
                r.velocity_x = 0.0;
                r.velocity_y = 0.0;
                r.ai[2] = 0.0;
                r.ai[3] = 0.0;
                return wait(state, PH_TIMER, poof());
            }
            PH_TIMER => {
                let r = &mut state.record;
                r.ai[0] += 1.0;
                if r.ai[0] >= 480.0 && net_mode != 1 {
                    r.ai[0] = 0.0;
                    let mut c = NpcCommand::new(NPC_CMD_SERVICE);
                    c.ints[0] = S_TELEPORT;
                    return wait(state, PH_TAIL, c);
                }
                phase = PH_TAIL;
            }
            PH_TAIL => {
                let r = &mut state.record;
                if state.extra[0] != 0 && length(r.velocity_x, r.velocity_y) < 2.0 && net_mode != 1 {
                    r.local_ai[0] += 1.0;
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

    fn run(r: NpcRecord) -> (NpcRecord, Vec<NpcCommand>) {
        let mut ps = vec![NpcPlayer { tank_pet: -1, ..NpcPlayer::default() }; PLAYER_SLOTS];
        ps[0] = NpcPlayer { active: 1, position_x: 1600.0, position_y: 1000.0, width: 20, height: 42, tank_pet: -1, grav_dir: 1.0, ..NpcPlayer::default() };
        let ns = vec![NpcPeer::default(); NPC_SLOTS];
        let input = NpcAiInput { max_tiles_x: 64, max_tiles_y: 64, ..NpcAiInput::default() };
        let ctx = NpcContext { input: &input, players: &ps, npcs: &ns };
        let mut rng = UnifiedRandom::new(11);
        let mut state = NpcAiState { version: NPC_AI_STATE_VERSION, ai_style: 97, input, record: r, ..NpcAiState::default() };
        let mut out = Vec::new();
        let mut c = advance(&mut state, None, &ctx, &mut rng).expect("start");
        while c.kind != NPC_CMD_DONE {
            out.push(c);
            assert!(out.len() < 8);
            c = advance(&mut state, Some(&NpcHostResult::default()), &ctx, &mut rng).expect("resume");
        }
        (state.record, out)
    }

    fn floater() -> NpcRecord {
        NpcRecord { active: 1, npc_type: 420, ai_style: 97, who_am_i: 9, position_x: 300.0, position_y: 300.0, width: 40, height: 40, target: 255, old_target: 255, ..NpcRecord::default() }
    }

    #[test]
    fn spits_an_orb_drifts_and_teleports() {
        let _g = super::super::ai_118::tests::grid(64, 64, |_, _| 0);
        let mut f = floater();
        f.local_ai[2] = 59.0;
        f.ai = [479.0, 0.0, 0.0, 0.0];
        let (r, cs) = run(f);
        assert_eq!(cs.iter().map(|c| (c.kind, c.ints[0])).collect::<Vec<_>>(), vec![(NPC_CMD_SPAWN_PROJECTILE, 574), (NPC_CMD_SERVICE, S_TELEPORT)]);
        assert!({ cs[0].floats }[2].abs() >= 1.5 && { cs[0].floats }[6] == 9.0);
        assert_eq!({ r.ai }[0], 0.0);
        assert!({ r.velocity_x } > 0.0, "drifts toward the far target");
        let mut f = floater();
        f.ai = [10.0, 0.0, 5.0, 6.0];
        let (r, cs) = run(f);
        assert_eq!(cs.iter().map(|c| c.ints[0]).collect::<Vec<_>>(), vec![P_POOF, P_POOF]);
        assert_eq!(({ r.position_x }, { r.position_y }, { r.ai }[2]), (60.0, 76.0, 0.0));
    }

    #[test]
    fn despawns_after_the_poof() {
        let _g = super::super::ai_118::tests::grid(64, 64, |_, _| 0);
        let mut f = floater();
        f.ai[1] = 1.0;
        let (r, cs) = run(f);
        assert_eq!(cs.len(), 1);
        assert_eq!(({ r.ai }[3], { r.active }), (2.0, 1));
        let mut f = r;
        let (r, cs) = run(f);
        assert!(cs.is_empty());
        assert_eq!({ r.ai }[3], 1.0);
        f = r;
        let (r, _) = run(f);
        assert_eq!({ r.active }, 0);
    }
}
